//! What a crash leaves behind: `crash log.txt` with everything known about
//! why the program stopped, and on Windows a dialog with a short error code,
//! a button that copies it and a button that opens the log.
//!
//! [Rewrite] The installed game has nothing like this; the codes, the file
//! and the dialog are the rewrite's own.
//!
//! [`install`] runs first in `main`. It keeps a copy of the last lines the
//! program printed (stdout and stderr still reach wherever they went
//! before), records every panic (where, which thread, the backtrace) and on
//! Windows catches native faults such as access violations. [`run`] wraps
//! the program: a panic that ends it writes the log and shows the dialog.
//! Panics a part catches itself (a load thread, the early GPU device) are
//! only listed in a later crash's log as earlier panics.
//!
//! The log goes beside the executable, else in the fallback folder `install`
//! is given (the game's data folder), else in the temporary folder; the
//! dialog and the last output line name the file. A newer crash overwrites
//! it. The error code is a hash of where the crash happened and its message
//! without digits, so the same fault gives the same code on every run of a
//! build.

use std::backtrace::Backtrace;
use std::collections::{BTreeMap, VecDeque};
use std::panic::{self, AssertUnwindSafe, PanicHookInfo};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, MutexGuard, OnceLock};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

#[cfg(test)]
mod tests;
#[cfg(windows)]
mod windows;

/// The log's file name.
pub const FILE_NAME: &str = "crash log.txt";
/// Panics kept for the log: the one that ended the run and the ones before.
const KEPT_PANICS: usize = 8;
/// Output lines kept for the log.
const KEPT_LINES: usize = 200;
/// A Rust panic's own exit code, kept for whoever reads it.
const PANIC_EXIT: u8 = 101;
/// The longest message the dialog shows; the log has all of it.
const DIALOG_MESSAGE: usize = 600;

/// Which build is running: the dialog's name and the log's build section.
#[derive(Clone, Copy, Debug)]
pub struct Build {
    /// The program's name for people, such as "KH2 Re:Written".
    pub name: &'static str,
    pub version: &'static str,
    /// The commit the build was made from, when the build recorded it.
    pub commit: Option<&'static str>,
}

struct Setup {
    build: Build,
    started: Instant,
    fallback_dir: Option<PathBuf>,
}

static SETUP: OnceLock<Setup> = OnceLock::new();
static PANICS: Mutex<VecDeque<PanicRecord>> = Mutex::new(VecDeque::new());
static DETAILS: Mutex<BTreeMap<&'static str, String>> = Mutex::new(BTreeMap::new());
static OUTPUT: Mutex<VecDeque<String>> = Mutex::new(VecDeque::new());
static DIALOG: AtomicBool = AtomicBool::new(true);
static REPORTED: AtomicBool = AtomicBool::new(false);
/// The error codes' first part (`set_code_prefix`).
static CODE_PREFIX: Mutex<&'static str> = Mutex::new("KH2");
/// The heading of the `set_detail` lines (`set_state_section`).
static STATE_SECTION: Mutex<&'static str> = Mutex::new("Game state");

/// A lock that a panic while it was held does not spoil.
fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

struct PanicRecord {
    message: String,
    location: String,
    thread: String,
    after: Duration,
    backtrace: Backtrace,
    /// Return addresses as module + offset (Windows), for builds without
    /// symbols.
    frames: Vec<String>,
}

/// Starts recording. Call once, first thing in `main`; later calls do
/// nothing. `fallback_dir` takes the log when the executable's folder
/// cannot.
pub fn install(build: Build, fallback_dir: Option<PathBuf>) {
    let setup = Setup {
        build,
        started: Instant::now(),
        fallback_dir,
    };
    if SETUP.set(setup).is_err() {
        return;
    }
    #[cfg(windows)]
    {
        windows::capture_output();
        windows::catch_faults();
    }
    let previous = panic::take_hook();
    panic::set_hook(Box::new(move |info| {
        record_panic(info);
        previous(info);
        // Nothing unwinds to `run` in an aborting build: report here.
        if cfg!(panic = "abort") {
            report(&panic_crash());
        }
    }));
}

/// Whether a crash shows the dialog (default yes). Unattended runs turn it
/// off so nothing waits for a click; the log is written either way.
pub fn set_dialog(shown: bool) {
    DIALOG.store(shown, Ordering::Relaxed);
}

/// The error codes' first part, such as "MS" for `MS-XXXX-XXXX` (another
/// program on this crate, such as Mythril Studio). Default "KH2".
pub fn set_code_prefix(prefix: &'static str) {
    *lock(&CODE_PREFIX) = prefix;
}

/// The heading of the section the `set_detail` lines go in. Default
/// "Game state".
pub fn set_state_section(name: &'static str) {
    *lock(&STATE_SECTION) = name;
}

/// The error code a crash by a panic at `location` ("file:line:column")
/// with `message` gets, for a program that tells of a panic it lives
/// through (one on a thread of its own) under the same code.
pub fn code_for(location: &str, message: &str) -> String {
    error_code(&format!("{location}|{message}"))
}

/// `text` with the user's own folder written `%USERPROFILE%`: the log and
/// the dialog's copy get shared, and that folder's name is the account's.
pub fn private(text: &str) -> String {
    let Some(home) = std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME")) else {
        return text.to_owned();
    };
    let home = home.to_string_lossy();
    let home = home.trim_end_matches(['\\', '/']);
    // (Not a bare drive or root.)
    if home.len() < 4 {
        return text.to_owned();
    }
    // As written, with forward slashes, and escaped as `{:?}` writes it.
    [
        home.to_owned(),
        home.replace('\\', "/"),
        home.replace('\\', "\\\\"),
    ]
    .iter()
    .fold(text.to_owned(), |text, form| {
        replace_any_case(&text, form, "%USERPROFILE%")
    })
}

/// `text` with every `from` (in any ASCII case) replaced by `to`.
fn replace_any_case(text: &str, from: &str, to: &str) -> String {
    // ASCII lowercasing keeps every byte where it was.
    let (hay, needle) = (text.to_ascii_lowercase(), from.to_ascii_lowercase());
    if needle.is_empty() {
        return text.to_owned();
    }
    let mut out = String::with_capacity(text.len());
    let mut at = 0;
    while let Some(found) = hay[at..].find(&needle) {
        out += &text[at..at + found];
        out += to;
        at += found + needle.len();
    }
    out += &text[at..];
    out
}

/// A line for the log's "Game state" section (the part running, the GPU);
/// the latest value of each name is kept.
pub fn set_detail(name: &'static str, value: impl Into<String>) {
    lock(&DETAILS).insert(name, value.into());
}

/// Runs the program. A panic that reaches here writes the log, shows the
/// dialog and exits with 101 as an uncaught panic would. With
/// `report_error_exit`, a failure exit code is reported too (as an error,
/// not a crash).
pub fn run(report_error_exit: bool, program: impl FnOnce() -> ExitCode) -> ExitCode {
    match panic::catch_unwind(AssertUnwindSafe(program)) {
        Ok(code) => {
            if report_error_exit && code != ExitCode::SUCCESS {
                report(&error_exit());
            } else {
                finish_output();
            }
            code
        }
        Err(_) => {
            report(&panic_crash());
            ExitCode::from(PANIC_EXIT)
        }
    }
}

/// A crash on purpose, to see the log and the dialog: `KH2RW_TEST_CRASH`
/// set to `panic` panics, `native` raises an access violation (Windows).
pub fn test_crash_from_env() {
    match std::env::var("KH2RW_TEST_CRASH").as_deref() {
        Ok("panic") => panic!("test crash requested by KH2RW_TEST_CRASH=panic"),
        #[cfg(windows)]
        Ok("native") => windows::raise_test_fault(),
        _ => {}
    }
}

/// Stops copying output and lets what was printed reach its destination.
fn finish_output() {
    #[cfg(windows)]
    windows::finish_output();
}

/// One line the program printed (the output copy's lines).
#[cfg_attr(not(windows), allow(dead_code))]
fn push_line(bytes: &[u8]) {
    let line = strip_ansi(&String::from_utf8_lossy(bytes));
    let line = line.trim_end_matches('\r');
    let mut output = lock(&OUTPUT);
    if output.len() == KEPT_LINES {
        output.pop_front();
    }
    output.push_back(line.to_owned());
}

/// `text` without terminal colour codes (`ESC [ ... letter`).
fn strip_ansi(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        if c == '\u{1b}' {
            if chars.clone().next() == Some('[') {
                chars.next();
                for c in chars.by_ref() {
                    if c.is_ascii_alphabetic() {
                        break;
                    }
                }
            }
            continue;
        }
        out.push(c);
    }
    out
}

fn payload_text(payload: &(dyn std::any::Any + Send)) -> String {
    if let Some(s) = payload.downcast_ref::<&str>() {
        (*s).to_owned()
    } else if let Some(s) = payload.downcast_ref::<String>() {
        s.clone()
    } else {
        "(the panic carried no text)".to_owned()
    }
}

fn thread_name() -> String {
    let t = std::thread::current();
    format!("{} ({:?})", t.name().unwrap_or("unnamed"), t.id())
}

fn since_start() -> Duration {
    SETUP.get().map(|s| s.started.elapsed()).unwrap_or_default()
}

fn record_panic(info: &PanicHookInfo<'_>) {
    let record = PanicRecord {
        message: payload_text(info.payload()),
        location: info
            .location()
            .map(|l| format!("{}:{}:{}", l.file(), l.line(), l.column()))
            .unwrap_or_else(|| "unknown".to_owned()),
        thread: thread_name(),
        after: since_start(),
        backtrace: Backtrace::force_capture(),
        #[cfg(windows)]
        frames: windows::stack_frames(),
        #[cfg(not(windows))]
        frames: Vec::new(),
    };
    let mut panics = lock(&PANICS);
    if panics.len() == KEPT_PANICS {
        panics.pop_front();
    }
    panics.push_back(record);
}

/// What ended the run.
#[derive(Debug, Clone, PartialEq)]
enum Kind {
    Panic,
    /// A native fault, by name and code.
    Fault(String),
    ErrorExit,
}

/// One crash, ready for the log and the dialog.
#[derive(Debug, Clone)]
struct Crash {
    kind: Kind,
    message: String,
    location: String,
    thread: String,
    /// What the error code is the hash of.
    code_seed: String,
    backtrace: Vec<String>,
    frames: Vec<String>,
}

impl Crash {
    fn code(&self) -> String {
        error_code(&self.code_seed)
    }

    fn headline(&self, name: &str) -> String {
        match self.kind {
            Kind::ErrorExit => format!("{name} stopped with an error"),
            _ => format!("{name} crashed"),
        }
    }

    fn what(&self) -> String {
        match &self.kind {
            Kind::Panic => "a Rust panic: the code reached a state it cannot go on from".to_owned(),
            Kind::Fault(name) => format!("a native fault, {name}"),
            Kind::ErrorExit => "the program ended with a failure exit code".to_owned(),
        }
    }
}

/// The latest recorded panic as the crash; the ones before stay listed.
fn panic_crash() -> Crash {
    let panics = lock(&PANICS);
    let Some(last) = panics.back() else {
        return Crash {
            kind: Kind::Panic,
            message: "a panic reached main without passing the panic hook".to_owned(),
            location: "unknown".to_owned(),
            thread: thread_name(),
            code_seed: "panic|unknown".to_owned(),
            backtrace: Vec::new(),
            frames: Vec::new(),
        };
    };
    Crash {
        kind: Kind::Panic,
        message: last.message.clone(),
        location: last.location.clone(),
        thread: last.thread.clone(),
        code_seed: format!("{}|{}", last.location, last.message),
        backtrace: from_panic_site(&last.backtrace.to_string()),
        frames: last.frames.clone(),
    }
}

/// A panic's backtrace from the code that panicked: the frames of the
/// panic machinery and this hook above it are left out.
fn from_panic_site(backtrace: &str) -> Vec<String> {
    let lines: Vec<&str> = backtrace.lines().collect();
    let is_frame = |l: &str| {
        l.trim_start()
            .split(':')
            .next()
            .is_some_and(|n| n.parse::<u32>().is_ok())
    };
    let machinery = lines.iter().take(80).rposition(|l| {
        is_frame(l)
            && (l.contains("core::panicking::") || l.contains("std::panicking::begin_panic"))
    });
    let start = machinery.map_or(0, |at| {
        lines[at + 1..]
            .iter()
            .position(|l| is_frame(l))
            .map_or(lines.len(), |next| at + 1 + next)
    });
    lines[start..].iter().map(|l| (*l).to_owned()).collect()
}

/// The run's last own message (not the engine's INFO/WARN lines) as the
/// error.
fn error_exit() -> Crash {
    finish_output();
    let message = lock(&OUTPUT)
        .iter()
        .rev()
        .find(|l| !l.trim().is_empty() && !l.contains(" INFO ") && !l.contains(" WARN "))
        .cloned()
        .unwrap_or_else(|| "(nothing was printed)".to_owned());
    Crash {
        kind: Kind::ErrorExit,
        code_seed: format!("exit|{message}"),
        message,
        location: "the program's own exit".to_owned(),
        thread: thread_name(),
        backtrace: Vec::new(),
        frames: Vec::new(),
    }
}

/// A native fault caught by the Windows exception filter.
#[cfg_attr(not(windows), allow(dead_code))]
fn fault_crash(
    name: String,
    detail: String,
    at: String,
    thread: String,
    frames: Vec<String>,
) -> Crash {
    Crash {
        code_seed: format!("fault|{name}|{at}"),
        kind: Kind::Fault(name),
        message: detail,
        location: at,
        thread,
        backtrace: Vec::new(),
        frames,
    }
}

/// `KH2-XXXX-XXXX` (the prefix as set): FNV-1a over `seed` with its digits
/// left out (counts and addresses in a message do not change the code).
fn error_code(seed: &str) -> String {
    let mut hash: u32 = 0x811c_9dc5;
    for b in seed.bytes().filter(|b| !b.is_ascii_digit()) {
        hash ^= u32::from(b);
        hash = hash.wrapping_mul(0x0100_0193);
    }
    format!(
        "{}-{:04X}-{:04X}",
        lock(&CODE_PREFIX),
        hash >> 16,
        hash & 0xffff
    )
}

/// Writes the log, prints where, and shows the dialog. Only the first
/// report of a run counts.
fn report(crash: &Crash) {
    if REPORTED.swap(true, Ordering::SeqCst) {
        return;
    }
    finish_output();
    let build = SETUP.get().map(|s| s.build).unwrap_or(Build {
        name: "KH2 Re:Written",
        version: "unknown",
        commit: None,
    });
    let text = private(&report_text(crash, &build, &sections(crash)));
    let written = write_log(&text);
    let code = crash.code();
    match &written {
        Some(path) => eprintln!(
            "{} ({code}). Crash log: {}",
            crash.headline(build.name),
            private(&path.display().to_string())
        ),
        None => eprintln!(
            "{} ({code}). The crash log could not be written:\n{text}",
            crash.headline(build.name)
        ),
    }
    if DIALOG.load(Ordering::Relaxed) {
        show_dialog(crash, &build, written.as_deref());
    }
}

#[cfg_attr(not(windows), allow(unused_variables))]
fn show_dialog(crash: &Crash, build: &Build, log: Option<&Path>) {
    #[cfg(windows)]
    {
        let code = crash.code();
        let message: String = crash.message.chars().take(DIALOG_MESSAGE).collect();
        let saved = match log {
            Some(path) => format!("Everything about it was saved to:\n{}", path.display()),
            None => "The crash log could not be written.".to_owned(),
        };
        let content = private(&format!(
            "Error code: {code}\n\n{message}\n({})\n\n{saved}",
            crash.location
        ));
        let first_line = crash.message.lines().next().unwrap_or_default();
        let first_line: String = first_line.chars().take(300).collect();
        let clip = private(&format!(
            "{code} | {} {} ({}) | {first_line} | {}",
            build.name,
            build.version,
            build.commit.unwrap_or("commit not recorded"),
            crash.location
        ));
        windows::show_dialog(&windows::Dialog {
            title: build.name,
            instruction: &crash.headline(build.name),
            content: &content,
            clip: &clip,
            log,
        });
    }
}

/// The log's text: the crash first, then each section.
fn report_text(crash: &Crash, build: &Build, sections: &[(String, Vec<String>)]) -> String {
    let title = format!("{} crash log", build.name);
    let mut out = format!("{title}\n{}\n\n", "=".repeat(title.len()));
    let rows = [
        ("Error code", crash.code()),
        ("What happened", crash.what()),
        ("Message", crash.message.clone()),
        ("Where", crash.location.clone()),
        ("Thread", crash.thread.clone()),
    ];
    for (name, value) in rows {
        let mut lines = value.lines();
        out += &format!("{name}: {}\n", lines.next().unwrap_or_default());
        for line in lines {
            out += &format!("    {line}\n");
        }
    }
    for (name, lines) in sections {
        out += &format!("\n-- {name} --\n");
        if lines.is_empty() {
            out += "(none)\n";
        }
        for line in lines {
            out += line;
            out.push('\n');
        }
    }
    out
}

/// Everything else the log holds, by section.
fn sections(crash: &Crash) -> Vec<(String, Vec<String>)> {
    let setup = SETUP.get();
    let mut out = Vec::new();

    let now = SystemTime::now();
    let mut when = Vec::new();
    #[cfg(windows)]
    if let Some(local) = windows::local_time() {
        when.push(format!("Local time: {local}"));
    }
    when.push(format!("UTC: {}", utc_text(now)));
    when.push(format!("Running for: {}", duration_text(since_start())));
    out.push(("When".to_owned(), when));

    let mut build = Vec::new();
    if let Some(s) = setup {
        build.push(format!("Version: {}", s.build.version));
        build.push(format!(
            "Commit built from: {}",
            s.build.commit.unwrap_or("not recorded by this build")
        ));
    }
    let exe = std::env::current_exe().ok();
    if let Some(head) = exe.as_deref().and_then(checkout_head) {
        build.push(format!("Checkout the executable sits in, now: {head}"));
    }
    build.push(format!(
        "Profile: {}",
        if cfg!(debug_assertions) {
            "debug"
        } else {
            "release"
        }
    ));
    build.push(format!(
        "Target: {}-{}",
        std::env::consts::ARCH,
        std::env::consts::OS
    ));
    if let Some(exe) = &exe {
        build.push(format!("Executable: {}", exe.display()));
        if let Ok(meta) = std::fs::metadata(exe) {
            let modified = meta.modified().map(utc_text).unwrap_or_default();
            build.push(format!(
                "Executable written: {modified}, {} bytes",
                meta.len()
            ));
        }
    }
    out.push(("Build".to_owned(), build));

    let mut program = vec![
        format!(
            "Arguments: {:?}",
            std::env::args().skip(1).collect::<Vec<_>>()
        ),
        format!("Process id: {}", std::process::id()),
    ];
    if let Ok(dir) = std::env::current_dir() {
        program.push(format!("Working folder: {}", dir.display()));
    }
    for name in [
        "WGPU_BACKEND",
        "KH2RW_SETTINGS_FILE",
        "KH2RW_UNDER_LAUNCHER",
        "RUST_LOG",
    ] {
        if let Ok(value) = std::env::var(name) {
            program.push(format!("{name}={value}"));
        }
    }
    out.push(("Program".to_owned(), program));

    let details = lock(&DETAILS)
        .iter()
        .map(|(k, v)| format!("{k}: {v}"))
        .collect();
    out.push(((*lock(&STATE_SECTION)).to_owned(), details));

    #[cfg(windows)]
    out.push(("System".to_owned(), windows::system_lines()));
    #[cfg(not(windows))]
    out.push((
        "System".to_owned(),
        vec![
            format!("OS: {}", std::env::consts::OS),
            format!(
                "Threads: {}",
                std::thread::available_parallelism().map_or(0, |n| n.get())
            ),
        ],
    ));

    out.push(("Backtrace".to_owned(), crash.backtrace.clone()));
    out.push((
        "Return addresses (module + offset)".to_owned(),
        crash.frames.clone(),
    ));

    // The ending panic is the crash itself; list the others.
    let panics = lock(&PANICS);
    let skip_last = usize::from(crash.kind == Kind::Panic);
    let earlier = panics
        .iter()
        .take(panics.len().saturating_sub(skip_last))
        .map(|p| {
            format!(
                "after {}, thread {}: {} ({})",
                duration_text(p.after),
                p.thread,
                p.message.lines().next().unwrap_or_default(),
                p.location
            )
        })
        .collect();
    drop(panics);
    out.push(("Earlier panics this run (caught)".to_owned(), earlier));

    out.push((
        format!("Last {KEPT_LINES} output lines (newest last)"),
        lock(&OUTPUT).iter().cloned().collect(),
    ));
    out
}

/// The first folder that takes the log: the executable's, the fallback,
/// the temporary folder.
fn write_log(text: &str) -> Option<PathBuf> {
    let mut dirs = Vec::new();
    if let Some(dir) = std::env::current_exe()
        .ok()
        .and_then(|e| e.parent().map(Path::to_path_buf))
    {
        dirs.push(dir);
    }
    if let Some(dir) = SETUP.get().and_then(|s| s.fallback_dir.clone()) {
        dirs.push(dir);
    }
    dirs.push(std::env::temp_dir());
    dirs.into_iter().find_map(|dir| {
        let _ = std::fs::create_dir_all(&dir);
        let path = dir.join(FILE_NAME);
        std::fs::write(&path, text).ok().map(|_| path)
    })
}

/// The commit checked out in the Git folder above `exe`, if any: a build
/// from `cargo build` records no commit, and this is the nearest thing.
fn checkout_head(exe: &Path) -> Option<String> {
    let root = exe
        .ancestors()
        .skip(1)
        .take(8)
        .find(|d| d.join(".git").exists())?;
    let mut git = root.join(".git");
    if git.is_file() {
        let text = std::fs::read_to_string(&git).ok()?;
        git = root.join(text.strip_prefix("gitdir:")?.trim());
    }
    let common = std::fs::read_to_string(git.join("commondir"))
        .ok()
        .map(|c| git.join(c.trim()))
        .unwrap_or_else(|| git.clone());
    let head = std::fs::read_to_string(git.join("HEAD")).ok()?;
    let head = head.trim();
    let Some(name) = head.strip_prefix("ref: ") else {
        return Some(format!("{head} (detached)"));
    };
    let commit = [&git, &common]
        .iter()
        .find_map(|dir| std::fs::read_to_string(dir.join(name)).ok())
        .map(|c| c.trim().to_owned())
        .or_else(|| {
            let packed = std::fs::read_to_string(common.join("packed-refs")).ok()?;
            packed.lines().find_map(|l| {
                let (hash, r) = l.split_once(' ')?;
                (r == name).then(|| hash.to_owned())
            })
        })?;
    let branch = name.strip_prefix("refs/heads/").unwrap_or(name);
    Some(format!("{commit} ({branch})"))
}

fn duration_text(d: Duration) -> String {
    let s = d.as_secs();
    if s >= 3600 {
        format!("{} h {} min {} s", s / 3600, s / 60 % 60, s % 60)
    } else if s >= 60 {
        format!("{} min {} s", s / 60, s % 60)
    } else {
        format!("{:.1} s", d.as_secs_f32())
    }
}

/// `YYYY-MM-DD HH:MM:SS UTC`.
fn utc_text(t: SystemTime) -> String {
    let secs = t.duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs());
    let (days, rest) = (secs / 86_400, secs % 86_400);
    let (y, m, d) = civil_date(days as i64);
    format!(
        "{y:04}-{m:02}-{d:02} {:02}:{:02}:{:02} UTC",
        rest / 3600,
        rest / 60 % 60,
        rest % 60
    )
}

/// The calendar date `days` after 1970-01-01 (Howard Hinnant's
/// civil_from_days).
fn civil_date(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (yoe + era * 400 + i64::from(m <= 2), m, d)
}

/// Seconds the PC's clock is ahead of UTC now, to the quarter hour; 0 where
/// the system does not say. [rewrite design: the game shows save dates]
pub fn utc_offset_seconds() -> i64 {
    #[cfg(windows)]
    if let Some(local) = windows::local_time().as_deref().and_then(time_of) {
        let utc = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_secs() as i64);
        return ((local - utc) as f64 / 900.).round() as i64 * 900;
    }
    0
}

/// `YYYY-MM-DD HH:MM:SS` as seconds since 1970-01-01 00:00 on that clock.
#[cfg_attr(not(windows), allow(dead_code))]
fn time_of(text: &str) -> Option<i64> {
    let n: Vec<i64> = text
        .split(|c: char| !c.is_ascii_digit())
        .filter(|p| !p.is_empty())
        .map(|p| p.parse().ok())
        .collect::<Option<_>>()?;
    let &[y, m, d, h, mi, s] = n.as_slice() else {
        return None;
    };
    // Howard Hinnant's days_from_civil.
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * (m + if m > 2 { -3 } else { 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146_097 + doe - 719_468;
    Some(days * 86_400 + h * 3600 + mi * 60 + s)
}

/// Where Steam is installed, as its registry entries say (Windows; none
/// elsewhere). Places to look, not evidence of anything.
pub fn steam_folders() -> Vec<PathBuf> {
    #[cfg(windows)]
    {
        windows::steam_folders()
    }
    #[cfg(not(windows))]
    {
        Vec::new()
    }
}

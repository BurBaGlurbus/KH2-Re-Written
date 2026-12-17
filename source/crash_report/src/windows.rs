//! The Windows side: the output copy, native faults, return addresses,
//! system details and the dialog.
#![allow(unsafe_code)]

use std::ffi::c_void;
use std::path::{Path, PathBuf};
use std::ptr::{null, null_mut};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use windows_sys::Win32::Foundation::{
    CloseHandle, GlobalFree, HANDLE, HMODULE, HWND, INVALID_HANDLE_VALUE, LPARAM, S_FALSE, S_OK,
    SYSTEMTIME, WPARAM,
};
use windows_sys::Win32::Storage::FileSystem::{ReadFile, WriteFile};
use windows_sys::Win32::System::ApplicationInstallationAndServicing::{
    ACTCTXW, ActivateActCtx, CreateActCtxW, DeactivateActCtx, ReleaseActCtx,
};
use windows_sys::Win32::System::Console::{
    GetConsoleMode, GetStdHandle, STD_ERROR_HANDLE, STD_HANDLE, STD_OUTPUT_HANDLE, SetStdHandle,
    WriteConsoleW,
};
use windows_sys::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, OpenClipboard, SetClipboardData,
};
use windows_sys::Win32::System::Diagnostics::Debug::{
    EXCEPTION_POINTERS, RaiseException, RtlCaptureStackBackTrace, SetUnhandledExceptionFilter,
};
use windows_sys::Win32::System::LibraryLoader::{
    GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS, GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT,
    GetModuleFileNameW, GetModuleHandleExW, GetProcAddress, LoadLibraryW,
};
use windows_sys::Win32::System::Memory::{GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalUnlock};
use windows_sys::Win32::System::Pipes::CreatePipe;
use windows_sys::Win32::System::ProcessStatus::{K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS};
use windows_sys::Win32::System::Registry::{
    HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, RRF_RT_REG_DWORD, RRF_RT_REG_SZ, RegGetValueW,
};
use windows_sys::Win32::System::SystemInformation::{
    GetLocalTime, GlobalMemoryStatusEx, MEMORYSTATUSEX,
};
use windows_sys::Win32::System::Threading::{GetCurrentProcess, GetCurrentThreadId};
use windows_sys::Win32::UI::Controls::{
    TASKDIALOG_BUTTON, TASKDIALOGCONFIG, TASKDIALOGCONFIG_0, TD_ERROR_ICON, TDCBF_CLOSE_BUTTON,
    TDE_FOOTER, TDF_ALLOW_DIALOG_CANCELLATION, TDM_SET_ELEMENT_TEXT, TDN_BUTTON_CLICKED,
    TDN_CREATED,
};
use windows_sys::Win32::UI::Shell::ShellExecuteW;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    HWND_TOPMOST, IDOK, MB_ICONERROR, MB_ICONINFORMATION, MB_OK, MB_OKCANCEL, MB_SETFOREGROUND,
    MB_TOPMOST, MessageBoxW, SW_SHOWNORMAL, SWP_NOMOVE, SWP_NOSIZE, SendMessageW,
    SetForegroundWindow, SetWindowPos,
};

/// UTF-16 with the closing zero.
fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

fn wide_path(path: &Path) -> Vec<u16> {
    use std::os::windows::ffi::OsStrExt;
    path.as_os_str()
        .encode_wide()
        .chain(std::iter::once(0))
        .collect()
}

fn usable(handle: HANDLE) -> bool {
    !handle.is_null() && handle != INVALID_HANDLE_VALUE
}

// ---- The output copy ----

/// One standard stream copied: the handle it had, the pipe's write end and
/// whether the copy thread has passed the drain marker.
struct Stream {
    id: STD_HANDLE,
    original: usize,
    write: usize,
    drained: Arc<AtomicBool>,
}

static STREAMS: Mutex<Vec<Stream>> = Mutex::new(Vec::new());

/// Written into a pipe when the copy ends: once the copy thread reads it,
/// everything printed before has been passed on. (Asking the pipe how much
/// it holds waits behind the thread's own pending read.)
const DRAIN_MARKER: &[u8] = b"\0KH2RW-OUTPUT-DRAINED\0";

/// Points stdout and stderr at pipes whose threads pass every byte on to
/// the old handles (a console, the launcher's pipe, a file, or nowhere for a
/// double-clicked window) and keep the lines for the log. Rust's own output
/// looks the standard handle up on every write, so it follows.
pub fn capture_output() {
    let mut streams = crate::lock(&STREAMS);
    for id in [STD_OUTPUT_HANDLE, STD_ERROR_HANDLE] {
        // SAFETY: reads the process's standard handle table.
        let original = unsafe { GetStdHandle(id) };
        let (mut read, mut write): (HANDLE, HANDLE) = (null_mut(), null_mut());
        // SAFETY: both out-pointers are valid; no security attributes, so
        // neither end is inherited.
        if unsafe { CreatePipe(&mut read, &mut write, null(), 1 << 18) } == 0 {
            continue;
        }
        let console = usable(original) && {
            let mut mode = 0;
            // SAFETY: `original` is an open handle and `mode` a valid out-pointer.
            unsafe { GetConsoleMode(original, &mut mode) != 0 }
        };
        let drained = Arc::new(AtomicBool::new(false));
        let (r, o, flag) = (read as usize, original as usize, drained.clone());
        let started = std::thread::Builder::new()
            .name("output copy".into())
            .spawn(move || copy(r, o, console, &flag));
        // SAFETY: `write` is the pipe's open write end; the copy thread reads
        // the other end, so writes never wait on nobody.
        if started.is_err() || unsafe { SetStdHandle(id, write) } == 0 {
            // SAFETY: the write end was made above and nothing else has it.
            // (A started thread keeps the read end; it never gets data.)
            unsafe { CloseHandle(write) };
            if started.is_err() {
                // SAFETY: as above, for the read end no thread took.
                unsafe { CloseHandle(read) };
            }
            continue;
        }
        streams.push(Stream {
            id,
            original: o,
            write: write as usize,
            drained,
        });
    }
}

/// The copy thread: pipe to old handle, and complete lines to the log.
fn copy(read: usize, original: usize, console: bool, drained: &AtomicBool) {
    let original = original as HANDLE;
    let mut forward = usable(original);
    let mut buf = vec![0u8; 8192];
    let mut clean = Vec::with_capacity(buf.len());
    let mut line = Vec::new();
    let mut pending = Vec::new();
    // How much of the drain marker the last bytes matched.
    let mut matched = 0;
    loop {
        let mut n = 0u32;
        // SAFETY: `buf` has room for the bytes asked for; `read` stays open.
        let ok = unsafe {
            ReadFile(
                read as HANDLE,
                buf.as_mut_ptr(),
                buf.len() as u32,
                &mut n,
                null_mut(),
            )
        };
        if ok == 0 || n == 0 {
            break;
        }
        clean.clear();
        let mut marker_seen = false;
        for &b in &buf[..n as usize] {
            if b == DRAIN_MARKER[matched] {
                matched += 1;
                if matched == DRAIN_MARKER.len() {
                    matched = 0;
                    marker_seen = true;
                }
                continue;
            }
            // Only the marker's first byte starts it again.
            clean.extend_from_slice(&DRAIN_MARKER[..matched]);
            matched = usize::from(b == DRAIN_MARKER[0]);
            if matched == 0 {
                clean.push(b);
            }
        }
        if forward && !clean.is_empty() {
            forward = pass_on(original, console, &clean, &mut pending);
        }
        for &b in &clean {
            if b == b'\n' {
                crate::push_line(&line);
                line.clear();
            } else if line.len() < 4096 {
                line.push(b);
            }
        }
        if marker_seen {
            drained.store(true, Ordering::SeqCst);
        }
    }
}

/// Writes `bytes` to the old handle: as UTF-16 to a console (as Rust does),
/// as they are elsewhere. False once the handle stops taking them.
fn pass_on(handle: HANDLE, console: bool, bytes: &[u8], pending: &mut Vec<u8>) -> bool {
    if console {
        pending.extend_from_slice(bytes);
        let whole = match std::str::from_utf8(pending) {
            Ok(_) => pending.len(),
            // Keep a character cut at the end of the chunk for the next one.
            Err(e) if e.error_len().is_none() => e.valid_up_to(),
            Err(_) => pending.len(),
        };
        let text: Vec<u16> = String::from_utf8_lossy(&pending[..whole])
            .encode_utf16()
            .collect();
        pending.drain(..whole);
        let mut done = 0;
        while done < text.len() {
            let mut wrote = 0u32;
            // SAFETY: the slice is live for the call; `wrote` is a valid out-pointer.
            let ok = unsafe {
                WriteConsoleW(
                    handle,
                    text[done..].as_ptr(),
                    (text.len() - done) as u32,
                    &mut wrote,
                    null(),
                )
            };
            if ok == 0 || wrote == 0 {
                return false;
            }
            done += wrote as usize;
        }
        return true;
    }
    write_all(handle, bytes)
}

fn write_all(handle: HANDLE, bytes: &[u8]) -> bool {
    let mut done = 0;
    while done < bytes.len() {
        let mut wrote = 0u32;
        // SAFETY: the slice is live for the call; `wrote` is a valid out-pointer.
        let ok = unsafe {
            WriteFile(
                handle,
                bytes[done..].as_ptr(),
                (bytes.len() - done) as u32,
                &mut wrote,
                null_mut(),
            )
        };
        if ok == 0 || wrote == 0 {
            return false;
        }
        done += wrote as usize;
    }
    true
}

/// Gives stdout and stderr their old handles back and waits (half a second
/// at most) until the copy threads have passed on what was in the pipes.
/// The pipes stay open: a thread that looked the handle up just before may
/// still write to one.
pub fn finish_output() {
    let streams = std::mem::take(&mut *crate::lock(&STREAMS));
    if streams.is_empty() {
        return;
    }
    for s in &streams {
        // SAFETY: puts back the handle the process had before.
        unsafe { SetStdHandle(s.id, s.original as HANDLE) };
        // Behind everything printed so far.
        write_all(s.write as HANDLE, DRAIN_MARKER);
    }
    let deadline = Instant::now() + Duration::from_millis(500);
    while Instant::now() < deadline && !streams.iter().all(|s| s.drained.load(Ordering::SeqCst)) {
        std::thread::sleep(Duration::from_millis(2));
    }
}

// ---- Return addresses ----

/// The calling thread's return addresses as module + offset.
pub fn stack_frames() -> Vec<String> {
    raw_frames()
        .into_iter()
        .enumerate()
        .map(|(i, ip)| format!("{i:3}: {}", module_offset(ip)))
        .collect()
}

fn raw_frames() -> Vec<usize> {
    let mut ips = [null_mut::<c_void>(); 62];
    // SAFETY: `ips` has room for the 62 frames asked for.
    let n = unsafe { RtlCaptureStackBackTrace(1, 62, ips.as_mut_ptr(), null_mut()) };
    ips[..usize::from(n)]
        .iter()
        .map(|&ip| ip as usize)
        .collect()
}

/// `module.dll+0x1234` for an address in a loaded module.
fn module_offset(address: usize) -> String {
    let mut module: HMODULE = null_mut();
    // SAFETY: with FROM_ADDRESS the "name" is an address; the module's
    // reference count is left alone.
    let found = unsafe {
        GetModuleHandleExW(
            GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS | GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT,
            address as *const u16,
            &mut module,
        )
    };
    if found == 0 {
        return format!("0x{address:x}");
    }
    let mut name = [0u16; 520];
    // SAFETY: `name` has room for the length passed.
    let len = unsafe { GetModuleFileNameW(module, name.as_mut_ptr(), name.len() as u32) };
    let path = String::from_utf16_lossy(&name[..len as usize]);
    let file = path.rsplit('\\').next().unwrap_or(&path);
    format!("{file}+0x{:x}", address - module as usize)
}

// ---- Native faults ----

/// Reports faults nothing else handles (access violations, illegal
/// instructions). A Rust panic never comes here; neither do aborts
/// (Windows ends those without asking).
pub fn catch_faults() {
    // SAFETY: installs a filter that is a plain function for the whole run.
    unsafe { SetUnhandledExceptionFilter(Some(on_fault)) };
}

unsafe extern "system" fn on_fault(info: *const EXCEPTION_POINTERS) -> i32 {
    const EXCEPTION_EXECUTE_HANDLER: i32 = 1;
    const STACK_OVERFLOW: u32 = 0xC000_00FD;
    // SAFETY: Windows passes the record of the fault being dispatched.
    let (code, address, access) = unsafe {
        let record = &*(*info).ExceptionRecord;
        let access = (record.NumberParameters >= 2).then(|| {
            (
                record.ExceptionInformation[0],
                record.ExceptionInformation[1],
            )
        });
        (
            record.ExceptionCode as u32,
            record.ExceptionAddress as usize,
            access,
        )
    };
    // SAFETY: no arguments.
    let thread = unsafe { GetCurrentThreadId() };
    // A thread out of stack has no room to walk it.
    let ips = if code == STACK_OVERFLOW {
        Vec::new()
    } else {
        raw_frames()
    };
    // The report runs on a thread of its own: this one may be short of stack.
    let job = std::thread::Builder::new()
        .name("crash report".into())
        .spawn(move || {
            let name = fault_name(code);
            let at = module_offset(address);
            let detail = match (code, access) {
                (0xC000_0005, Some((kind, target))) => {
                    let what = match kind {
                        0 => "read from",
                        1 => "write to",
                        8 => "run code at",
                        _ => "use",
                    };
                    format!("Tried to {what} address 0x{target:x}, which it may not.")
                }
                _ => format!("Windows raised {name} (0x{code:08X})."),
            };
            let frames = ips
                .iter()
                .enumerate()
                .map(|(i, &ip)| format!("{i:3}: {}", module_offset(ip)))
                .collect();
            let crash = crate::fault_crash(
                format!("{name} (0x{code:08X})"),
                detail,
                at,
                format!("Windows thread {thread}"),
                frames,
            );
            crate::report(&crash);
        });
    if let Ok(job) = job {
        let _ = job.join();
    }
    // The process ends with the fault's code, as it would have.
    EXCEPTION_EXECUTE_HANDLER
}

fn fault_name(code: u32) -> &'static str {
    match code {
        0xC000_0005 => "ACCESS_VIOLATION",
        0xC000_0006 => "IN_PAGE_ERROR",
        0xC000_0008 => "INVALID_HANDLE",
        0xC000_001D => "ILLEGAL_INSTRUCTION",
        0xC000_0025 => "NONCONTINUABLE_EXCEPTION",
        0xC000_008C => "ARRAY_BOUNDS_EXCEEDED",
        0xC000_008E => "FLOAT_DIVIDE_BY_ZERO",
        0xC000_0094 => "INTEGER_DIVIDE_BY_ZERO",
        0xC000_0095 => "INTEGER_OVERFLOW",
        0xC000_0096 => "PRIVILEGED_INSTRUCTION",
        0xC000_00FD => "STACK_OVERFLOW",
        0xC000_0374 => "HEAP_CORRUPTION",
        0xC000_0409 => "STACK_BUFFER_OVERRUN",
        0xE06D_7363 => "C++ exception",
        0x8000_0003 => "BREAKPOINT",
        _ => "an exception",
    }
}

/// `KH2RW_TEST_CRASH=native`: an access violation, as if code wrote to
/// address 0x10.
pub fn raise_test_fault() {
    let args = [1usize, 0x10];
    // SAFETY: raises a fault with two arguments from a live array; nothing
    // handles it, so the filter reports it and the process ends.
    unsafe { RaiseException(0xC000_0005, 0, 2, args.as_ptr()) };
}

// ---- System details ----

const CURRENT_VERSION: &str = r"SOFTWARE\Microsoft\Windows NT\CurrentVersion";

fn registry_text(key: &str, value: &str) -> Option<String> {
    registry_text_in(HKEY_LOCAL_MACHINE, key, value)
}

fn registry_text_in(root: HKEY, key: &str, value: &str) -> Option<String> {
    let (key, value) = (wide(key), wide(value));
    let mut buf = [0u16; 512];
    let mut size = (buf.len() * 2) as u32;
    // SAFETY: the names are zero-ended and `buf` holds `size` bytes.
    let status = unsafe {
        RegGetValueW(
            root,
            key.as_ptr(),
            value.as_ptr(),
            RRF_RT_REG_SZ,
            null_mut(),
            buf.as_mut_ptr().cast(),
            &mut size,
        )
    };
    if status != 0 {
        return None;
    }
    let len = (size as usize / 2).saturating_sub(1).min(buf.len());
    Some(String::from_utf16_lossy(&buf[..len]).trim().to_owned())
}

fn registry_number(key: &str, value: &str) -> Option<u32> {
    let (key, value) = (wide(key), wide(value));
    let mut number = 0u32;
    let mut size = 4u32;
    // SAFETY: the names are zero-ended and `number` holds the 4 bytes.
    let status = unsafe {
        RegGetValueW(
            HKEY_LOCAL_MACHINE,
            key.as_ptr(),
            value.as_ptr(),
            RRF_RT_REG_DWORD,
            null_mut(),
            (&mut number as *mut u32).cast(),
            &mut size,
        )
    };
    (status == 0).then_some(number)
}

/// Where Steam is installed, as Steam itself wrote it: the user's
/// `SteamPath`, then the machine's `InstallPath` (32-bit view, then 64-bit).
pub fn steam_folders() -> Vec<PathBuf> {
    [
        (HKEY_CURRENT_USER, r"Software\Valve\Steam", "SteamPath"),
        (
            HKEY_LOCAL_MACHINE,
            r"SOFTWARE\WOW6432Node\Valve\Steam",
            "InstallPath",
        ),
        (HKEY_LOCAL_MACHINE, r"SOFTWARE\Valve\Steam", "InstallPath"),
    ]
    .into_iter()
    .filter_map(|(root, key, value)| registry_text_in(root, key, value))
    .filter(|t| !t.is_empty())
    .map(PathBuf::from)
    .collect()
}

/// Windows' edition and build, the processor, memory.
pub fn system_lines() -> Vec<String> {
    let mut lines = Vec::new();
    let build = registry_text(CURRENT_VERSION, "CurrentBuildNumber").unwrap_or_default();
    let mut product =
        registry_text(CURRENT_VERSION, "ProductName").unwrap_or_else(|| "Windows".into());
    // Windows 11 still calls itself Windows 10 here.
    if build.parse::<u32>().is_ok_and(|b| b >= 22_000) {
        product = product.replace("Windows 10", "Windows 11");
    }
    let release = registry_text(CURRENT_VERSION, "DisplayVersion").unwrap_or_default();
    let patch = registry_number(CURRENT_VERSION, "UBR")
        .map(|u| format!(".{u}"))
        .unwrap_or_default();
    lines.push(format!("OS: {product} {release} (build {build}{patch})"));
    let cpu = registry_text(
        r"HARDWARE\DESCRIPTION\System\CentralProcessor\0",
        "ProcessorNameString",
    )
    .unwrap_or_else(|| "unknown".into());
    let threads = std::thread::available_parallelism().map_or(0, |n| n.get());
    lines.push(format!("CPU: {cpu}, {threads} threads"));

    const GIB: f64 = (1u64 << 30) as f64;
    const MIB: f64 = (1u64 << 20) as f64;
    let mut memory = MEMORYSTATUSEX {
        dwLength: size_of::<MEMORYSTATUSEX>() as u32,
        ..Default::default()
    };
    // SAFETY: `memory` is sized as dwLength says.
    if unsafe { GlobalMemoryStatusEx(&mut memory) } != 0 {
        lines.push(format!(
            "Memory: {:.1} GiB, {:.1} GiB free; commit limit {:.1} GiB, {:.1} GiB free",
            memory.ullTotalPhys as f64 / GIB,
            memory.ullAvailPhys as f64 / GIB,
            memory.ullTotalPageFile as f64 / GIB,
            memory.ullAvailPageFile as f64 / GIB,
        ));
    }
    let mut counters = PROCESS_MEMORY_COUNTERS {
        cb: size_of::<PROCESS_MEMORY_COUNTERS>() as u32,
        ..Default::default()
    };
    // SAFETY: the pseudo handle of this process; `counters` is sized as cb says.
    if unsafe { K32GetProcessMemoryInfo(GetCurrentProcess(), &mut counters, counters.cb) } != 0 {
        lines.push(format!(
            "This program: {:.0} MiB in use (peak {:.0} MiB), {:.0} MiB committed (peak {:.0} MiB)",
            counters.WorkingSetSize as f64 / MIB,
            counters.PeakWorkingSetSize as f64 / MIB,
            counters.PagefileUsage as f64 / MIB,
            counters.PeakPagefileUsage as f64 / MIB,
        ));
    }
    lines
}

/// `YYYY-MM-DD HH:MM:SS` on the PC's clock.
pub fn local_time() -> Option<String> {
    let mut t = SYSTEMTIME::default();
    // SAFETY: `t` is a valid out-pointer.
    unsafe { GetLocalTime(&mut t) };
    (t.wYear > 0).then(|| {
        format!(
            "{:04}-{:02}-{:02} {:02}:{:02}:{:02}",
            t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond
        )
    })
}

// ---- The dialog ----

pub struct Dialog<'a> {
    pub title: &'a str,
    pub instruction: &'a str,
    pub content: &'a str,
    /// What Copy error code puts on the clipboard.
    pub clip: &'a str,
    pub log: Option<&'a Path>,
}

const COPY: i32 = 100;
const OPEN: i32 = 101;

/// What the dialog's callback reads.
struct Shared {
    clip: String,
    log: Option<Vec<u16>>,
    copied: Vec<u16>,
    not_copied: Vec<u16>,
}

/// The common-controls 6 task dialog (buttons sized to their words), or a
/// plain message box when it cannot be had.
pub fn show_dialog(d: &Dialog<'_>) {
    if !task_dialog(d) {
        message_box(d);
    }
}

/// The executable has no manifest asking for common controls 6, where the
/// task dialog lives, so the dialog borrows one for its own call.
const MANIFEST: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<assembly xmlns="urn:schemas-microsoft-com:asm.v1" manifestVersion="1.0">
  <dependency>
    <dependentAssembly>
      <assemblyIdentity type="win32" name="Microsoft.Windows.Common-Controls" version="6.0.0.0" processorArchitecture="*" publicKeyToken="6595b64144ccf1df" language="*"/>
    </dependentAssembly>
  </dependency>
</assembly>
"#;

fn task_dialog(d: &Dialog<'_>) -> bool {
    let manifest = std::env::temp_dir().join("KH2RW crash dialog.manifest");
    if std::fs::write(&manifest, MANIFEST).is_err() {
        return false;
    }
    let source = wide_path(&manifest);
    let context = ACTCTXW {
        cbSize: size_of::<ACTCTXW>() as u32,
        lpSource: source.as_ptr(),
        ..Default::default()
    };
    // SAFETY: `context` names a readable manifest file by a zero-ended path.
    let handle = unsafe { CreateActCtxW(&context) };
    if handle == INVALID_HANDLE_VALUE {
        return false;
    }
    let mut cookie = 0usize;
    // SAFETY: `handle` is the context just made.
    let shown = if unsafe { ActivateActCtx(handle, &mut cookie) } != 0 {
        let shown = run_task_dialog(d);
        // SAFETY: undoes the activation above with its cookie.
        unsafe { DeactivateActCtx(0, cookie) };
        shown
    } else {
        false
    };
    // SAFETY: the context is no longer active.
    unsafe { ReleaseActCtx(handle) };
    shown
}

type TaskDialogIndirect = unsafe extern "system" fn(
    *const TASKDIALOGCONFIG,
    *mut i32,
    *mut i32,
    *mut windows_sys::core::BOOL,
) -> windows_sys::core::HRESULT;

fn run_task_dialog(d: &Dialog<'_>) -> bool {
    let library = wide("comctl32.dll");
    // SAFETY: a zero-ended name; with the context active this is version 6.
    let comctl = unsafe { LoadLibraryW(library.as_ptr()) };
    if comctl.is_null() {
        return false;
    }
    // SAFETY: a zero-ended export name in a loaded module.
    let Some(proc) = (unsafe { GetProcAddress(comctl, c"TaskDialogIndirect".as_ptr().cast()) })
    else {
        return false;
    };
    // SAFETY: TaskDialogIndirect has this signature (CommCtrl.h).
    let task_dialog: TaskDialogIndirect = unsafe { std::mem::transmute(proc) };

    let (title, instruction, content) = (wide(d.title), wide(d.instruction), wide(d.content));
    let footer = wide("Copy error code puts the code and the message on the clipboard.");
    let (copy_text, open_text) = (wide("Copy error code"), wide("Open crash log"));
    let shared = Shared {
        clip: d.clip.to_owned(),
        log: d.log.map(wide_path),
        copied: wide("The error code and message were copied to the clipboard."),
        not_copied: wide("The clipboard was busy; try Copy error code again."),
    };
    let mut buttons = vec![TASKDIALOG_BUTTON {
        nButtonID: COPY,
        pszButtonText: copy_text.as_ptr(),
    }];
    if shared.log.is_some() {
        buttons.push(TASKDIALOG_BUTTON {
            nButtonID: OPEN,
            pszButtonText: open_text.as_ptr(),
        });
    }
    let config = TASKDIALOGCONFIG {
        cbSize: size_of::<TASKDIALOGCONFIG>() as u32,
        dwFlags: TDF_ALLOW_DIALOG_CANCELLATION,
        dwCommonButtons: TDCBF_CLOSE_BUTTON,
        pszWindowTitle: title.as_ptr(),
        Anonymous1: TASKDIALOGCONFIG_0 {
            pszMainIcon: TD_ERROR_ICON,
        },
        pszMainInstruction: instruction.as_ptr(),
        pszContent: content.as_ptr(),
        cButtons: buttons.len() as u32,
        pButtons: buttons.as_ptr(),
        nDefaultButton: COPY,
        // Dialog units: wide enough for the log's path on one line.
        cxWidth: 320,
        pszFooter: footer.as_ptr(),
        pfCallback: Some(on_dialog),
        lpCallbackData: &shared as *const Shared as isize,
        ..Default::default()
    };
    // SAFETY: every string, the buttons and `shared` outlive the call,
    // which returns when the dialog closes.
    let result = unsafe { task_dialog(&config, null_mut(), null_mut(), null_mut()) };
    result >= 0
}

unsafe extern "system" fn on_dialog(
    hwnd: HWND,
    message: u32,
    wparam: WPARAM,
    _lparam: LPARAM,
    data: isize,
) -> windows_sys::core::HRESULT {
    // SAFETY: `data` is the `Shared` that `run_task_dialog` keeps alive
    // while the dialog is open.
    let shared = unsafe { &*(data as *const Shared) };
    match message as i32 {
        TDN_CREATED => {
            // The game's window may still cover the screen (a native fault).
            // SAFETY: `hwnd` is the dialog's own window.
            unsafe {
                SetWindowPos(hwnd, HWND_TOPMOST, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE);
                SetForegroundWindow(hwnd);
            }
        }
        TDN_BUTTON_CLICKED if wparam as i32 == COPY => {
            let footer = if set_clipboard(hwnd, &shared.clip) {
                &shared.copied
            } else {
                &shared.not_copied
            };
            // SAFETY: the footer text lives in `shared`, which outlives the dialog.
            unsafe {
                SendMessageW(
                    hwnd,
                    TDM_SET_ELEMENT_TEXT as u32,
                    TDE_FOOTER as usize,
                    footer.as_ptr() as isize,
                )
            };
            // S_FALSE keeps the dialog open.
            return S_FALSE;
        }
        TDN_BUTTON_CLICKED if wparam as i32 == OPEN => {
            if let Some(log) = &shared.log {
                open(log);
            }
            return S_FALSE;
        }
        _ => {}
    }
    S_OK
}

/// Opens the log in the program that opens .txt files.
fn open(path: &[u16]) {
    let verb = wide("open");
    // SAFETY: zero-ended strings that live for the call.
    unsafe {
        ShellExecuteW(
            null_mut(),
            verb.as_ptr(),
            path.as_ptr(),
            null(),
            null(),
            SW_SHOWNORMAL,
        )
    };
}

/// The fallback: a message box whose OK copies.
fn message_box(d: &Dialog<'_>) {
    let text = wide(&format!(
        "{}\n\n{}\n\nOK copies the error code and message to the clipboard.",
        d.instruction, d.content
    ));
    let title = wide(d.title);
    // SAFETY: zero-ended strings that live for the call.
    let answer = unsafe {
        MessageBoxW(
            null_mut(),
            text.as_ptr(),
            title.as_ptr(),
            MB_OKCANCEL | MB_ICONERROR | MB_TOPMOST | MB_SETFOREGROUND,
        )
    };
    if answer == IDOK && set_clipboard(null_mut(), d.clip) {
        let done = wide("The error code and message were copied to the clipboard.");
        // SAFETY: as above.
        unsafe {
            MessageBoxW(
                null_mut(),
                done.as_ptr(),
                title.as_ptr(),
                MB_OK | MB_ICONINFORMATION | MB_TOPMOST,
            )
        };
    }
}

/// Puts `text` on the clipboard as Unicode text.
fn set_clipboard(owner: HWND, text: &str) -> bool {
    const CF_UNICODETEXT: u32 = 13;
    let text = wide(text);
    // Another program may hold the clipboard for a moment.
    // SAFETY: `owner` is the dialog's window or null.
    let opened = (0..10).any(|_| {
        let ok = unsafe { OpenClipboard(owner) } != 0;
        if !ok {
            std::thread::sleep(Duration::from_millis(10));
        }
        ok
    });
    if !opened {
        return false;
    }
    // SAFETY: the clipboard is open; the memory is sized for `text`, filled
    // while locked, and given to the clipboard (or freed when it refuses).
    let set = unsafe {
        EmptyClipboard();
        let memory = GlobalAlloc(GMEM_MOVEABLE, text.len() * 2);
        if memory.is_null() {
            false
        } else {
            let target = GlobalLock(memory).cast::<u16>();
            if target.is_null() {
                GlobalFree(memory);
                false
            } else {
                std::ptr::copy_nonoverlapping(text.as_ptr(), target, text.len());
                GlobalUnlock(memory);
                if SetClipboardData(CF_UNICODETEXT, memory).is_null() {
                    GlobalFree(memory);
                    false
                } else {
                    true
                }
            }
        }
    };
    // SAFETY: closes the clipboard opened above.
    unsafe { CloseClipboard() };
    set
}

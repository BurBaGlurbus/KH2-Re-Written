//! What the Workshop's clicks, keys and palette do: moving between places,
//! the Library's changes (each after a restore point), profiles, starting
//! and stopping the game, templates, the Studio's history, Share's fields
//! and export, and the small notes and problem cards that answer them.
use super::workshop::{self, Store};
use super::{
    Act, Choice, Chooser, ErrorCard, Field, GameRun, Kit, Place, Purpose, Sel, Template, Toast,
    Tool, Typing, Ui, Undo, pages, recipe, select, setup, tables, theme::Icon,
};
use creator::kit;
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};

pub fn toast(k: &mut Kit, text: impl Into<String>, undo: Option<Undo>) {
    k.toast = Some(Toast {
        text: text.into(),
        undo,
        at: k.now,
    });
}

pub fn fail(k: &mut Kit, what: &str, why: impl Into<String>, fix: Option<(String, Ui)>) {
    let why = why.into();
    k.error = Some(ErrorCard {
        what: what.into(),
        details: format!("{what}\n{why}"),
        why,
        fix,
    });
}

/// The Library read again from the mods folder (the profile learns new
/// mods), and the Workshop's file saved.
pub fn reload_library(k: &mut Kit) {
    k.library = Some(workshop::read_library(&k.mods_dir, &mut k.store));
    let _ = k.store.save(&k.state_dir);
}

/// A restore point before a Library change; changes close together share
/// one. Its file, for Undo.
fn point(k: &mut Kit, why: &str) -> Option<PathBuf> {
    let newest = workshop::points(&k.state_dir).into_iter().next();
    if let Some((file, p)) = &newest
        && p.why == why
        && workshop::now_secs().saturating_sub(p.when) < 60
    {
        return Some(file.clone());
    }
    match workshop::make_point(&k.state_dir, &k.mods_dir, &k.store, why) {
        Ok(()) => workshop::points(&k.state_dir)
            .into_iter()
            .next()
            .map(|(f, _)| f),
        Err(e) => {
            fail(k, "A restore point could not be made.", e, None);
            None
        }
    }
}

/// The profile saved and carried to the game (`mods.json`).
fn commit(k: &mut Kit) {
    if let Err(e) = k.store.save(&k.state_dir) {
        fail(k, "Your Library could not be saved.", e, None);
        return;
    }
    if let Err(e) = workshop::apply_profile(&k.store, &k.state_dir) {
        fail(
            k,
            "The game's list of mods could not be written.",
            format!("{e} (in {})", k.state_dir.display()),
            None,
        );
    }
    reload_library(k);
}

fn card_name(k: &Kit, id: &str) -> String {
    k.library
        .as_ref()
        .and_then(|l| l.cards.iter().find(|c| c.id == id))
        .map_or_else(|| id.to_owned(), |c| c.name.clone())
}

/// A soft sound, when sound is on: `chime` for a finished build, else a
/// tick. Played by Windows' own player, in the background.
pub fn sound(k: &Kit, chime: bool) {
    if !k.store.sound {
        return;
    }
    let file = std::env::temp_dir().join(if chime {
        "mythril-chime.wav"
    } else {
        "mythril-tick.wav"
    });
    if !file.is_file() {
        let _ = std::fs::write(&file, wave(chime));
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let line = format!(
            "(New-Object Media.SoundPlayer '{}').PlaySync()",
            file.display()
        );
        let _ = std::process::Command::new("powershell")
            .args(["-NoProfile", "-Command", &line])
            .creation_flags(0x0800_0000)
            .spawn();
    }
}

/// A short sound made here: two soft rising notes, or a 15 ms tick.
fn wave(chime: bool) -> Vec<u8> {
    let rate = 22_050u32;
    let mut samples: Vec<i16> = Vec::new();
    let notes: &[(f32, f32)] = if chime {
        &[(880., 0.22), (1318.5, 0.38)]
    } else {
        &[(2000., 0.015)]
    };
    for (freq, secs) in notes {
        let n = (rate as f32 * secs) as usize;
        for i in 0..n {
            let t = i as f32 / rate as f32;
            let fade = (1. - i as f32 / n as f32).powi(2) * (i as f32 / 60.).min(1.);
            let v =
                (t * freq * std::f32::consts::TAU).sin() * fade * if chime { 0.18 } else { 0.12 };
            samples.push((v * i16::MAX as f32) as i16);
        }
    }
    let data_len = samples.len() as u32 * 2;
    let mut out = Vec::new();
    out.extend(b"RIFF");
    out.extend((36 + data_len).to_le_bytes());
    out.extend(b"WAVEfmt ");
    out.extend(16u32.to_le_bytes());
    out.extend(1u16.to_le_bytes());
    out.extend(1u16.to_le_bytes());
    out.extend(rate.to_le_bytes());
    out.extend((rate * 2).to_le_bytes());
    out.extend(2u16.to_le_bytes());
    out.extend(16u16.to_le_bytes());
    out.extend(b"data");
    out.extend(data_len.to_le_bytes());
    for s in samples {
        out.extend(s.to_le_bytes());
    }
    out
}

/// Text onto the system's clipboard.
pub fn copy_text(text: &str) -> bool {
    #[cfg(windows)]
    {
        use std::io::Write;
        use std::os::windows::process::CommandExt;
        let child = std::process::Command::new("powershell")
            .args([
                "-NoProfile",
                "-Command",
                "$input | Out-String | ForEach-Object { Set-Clipboard -Value $_.TrimEnd() }",
            ])
            .stdin(std::process::Stdio::piped())
            .creation_flags(0x0800_0000)
            .spawn();
        if let Ok(mut child) = child {
            if let Some(mut stdin) = child.stdin.take() {
                let _ = stdin.write_all(text.as_bytes());
            }
            return child.wait().is_ok_and(|s| s.success());
        }
        false
    }
    #[cfg(not(windows))]
    {
        let _ = text;
        false
    }
}

fn open_folder(path: &Path) {
    let program = if cfg!(windows) {
        "explorer"
    } else {
        "xdg-open"
    };
    let _ = std::process::Command::new(program).arg(path).spawn();
}

/// Starts the game: with `project` as its only mod (a copy, so editing
/// goes on), or with the active profile's mods. Its output is kept for the
/// Studio's log.
pub fn start_game(
    k: &mut Kit,
    project: Option<&Path>,
    args: &[std::ffi::OsString],
    what: String,
) -> Result<(), String> {
    let program = kit::game_program()?;
    let mut command = std::process::Command::new(&program);
    if let Some(folder) = project {
        let mods = std::env::temp_dir().join("mythril-workshop-play");
        let _ = std::fs::remove_dir_all(&mods);
        workshop::copy_folder(folder, &mods.join("project"))
            .map_err(|e| format!("{}: {e}", mods.display()))?;
        command
            .env(crate::mods::DIR_ENV, &mods)
            .env("KH2RW_EQUIP_CREATED", "1");
    }
    command
        .args(args)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped());
    if let Some(home) = program.parent() {
        command.current_dir(home);
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x0800_0000);
    }
    let mut child = command
        .spawn()
        .map_err(|e| format!("{}: {e}", program.display()))?;
    let log = Arc::new(Mutex::new(std::collections::VecDeque::new()));
    let pipes: [Option<Box<dyn std::io::Read + Send>>; 2] = [
        child
            .stdout
            .take()
            .map(|p| Box::new(p) as Box<dyn std::io::Read + Send>),
        child
            .stderr
            .take()
            .map(|p| Box::new(p) as Box<dyn std::io::Read + Send>),
    ];
    for pipe in pipes.into_iter().flatten() {
        let log = log.clone();
        std::thread::spawn(move || {
            use std::io::BufRead;
            for line in std::io::BufReader::new(pipe).lines().map_while(Result::ok) {
                if let Ok(mut l) = log.lock() {
                    if l.len() >= 600 {
                        l.pop_front();
                    }
                    l.push_back(line);
                }
            }
        });
    }
    k.run = Some(GameRun {
        child,
        what,
        project: project.map(Path::to_path_buf),
        log,
        started: k.now,
        card: true,
        args: args.to_vec(),
    });
    Ok(())
}

pub fn stop_game(k: &mut Kit) {
    if let Some(mut run) = k.run.take() {
        let _ = run.child.kill();
        let _ = run.child.wait();
        k.last_log = run
            .log
            .lock()
            .map(|l| l.iter().cloned().collect())
            .unwrap_or_default();
    }
}

/// Play outside the Studio: the game's title with the active profile's
/// mods on (the launcher's own start where the game cannot be checked).
fn play_profile(k: &mut Kit) {
    commit(k);
    let dir = crate::launcher::install::data_dir();
    let settings = crate::launcher::install::load_settings(&dir);
    let args: Vec<std::ffi::OsString> = settings
        .game_folder
        .as_deref()
        .and_then(|folder| {
            crate::launcher::install::quick_check(&dir, folder, settings.manifest.as_deref()).ok()
        })
        .and_then(|b| crate::launcher::install::test_args(&dir, "title", &b).ok())
        .map(|args| args.into_iter().map(Into::into).collect())
        .unwrap_or_default();
    let what = format!(
        "the game with \"{}\"{}",
        k.store.active,
        if args.is_empty() {
            " (from the launcher)"
        } else {
            ""
        }
    );
    if let Err(why) = start_game(k, None, &args, what) {
        fail(
            k,
            "The game could not be started.",
            why,
            Some(("Check the game again".into(), Ui::RerunSetup)),
        );
    } else {
        toast(
            k,
            format!("Starting the game with the profile \"{}\".", k.store.active),
            None,
        );
    }
}

/// The program's steady work each frame: the game started by Play, open
/// file dialogs, the first run's check, saves to flash, notes to fade.
pub fn tick(k: &mut Kit) {
    let saves = super::SAVES.load(Ordering::Relaxed);
    if saves != k.saves_seen {
        k.saves_seen = saves;
        k.saved_at = Some((k.now, std::time::SystemTime::now()));
    }
    if let Some(run) = k.run.as_mut()
        && let Ok(Some(status)) = run.child.try_wait()
    {
        let run = k.run.take().expect("run");
        let lines: Vec<String> = run
            .log
            .lock()
            .map(|l| l.iter().cloned().collect())
            .unwrap_or_default();
        k.last_log = lines.clone();
        if status.success() || k.now - run.started < 0.5 {
            toast(k, "The game closed.", None);
        } else {
            let last = lines
                .iter()
                .rev()
                .find(|l| super::tools::severity(l) > 0)
                .or_else(|| lines.last())
                .cloned()
                .unwrap_or_else(|| "It wrote nothing before it closed.".into());
            k.error = Some(ErrorCard {
                what: "The game closed unexpectedly.".into(),
                why: format!("Its last word: {last}"),
                fix: Some(("Read the log".into(), Ui::Tool(Tool::Log))),
                details: format!(
                    "{} ({status})\n{}",
                    run.what,
                    lines
                        .iter()
                        .rev()
                        .take(60)
                        .rev()
                        .cloned()
                        .collect::<Vec<_>>()
                        .join("\n")
                ),
            });
        }
    }
    if let Some((purpose, picker)) = &k.dialog
        && let Some(answer) = picker.take()
    {
        let purpose = purpose.clone();
        k.dialog = None;
        if let Some(path) = answer {
            chosen_file(k, purpose, path);
        }
    }
    setup::tick(k);
    if k.toast.as_ref().is_some_and(|t| k.now - t.at > 6.) {
        k.toast = None;
    }
}

/// What a system file dialog answered.
fn chosen_file(k: &mut Kit, purpose: Ui, path: PathBuf) {
    match purpose {
        Ui::SetupBrowse => setup::chosen(k, path),
        Ui::LibInstall => dropped(k, &path),
        Ui::ShareCover => {
            if let Some(folder) = k.share_project.clone() {
                let target = folder.join("logo.png");
                super::remember(&target);
                match std::fs::copy(&path, &target) {
                    Ok(_) => {
                        write_manifest(k, &folder, "logo", Some(json!("logo.png")));
                        k.pictures.remove(&target);
                        toast(k, "Cover added.", Some(Undo::Studio));
                    }
                    Err(e) => fail(k, "The cover could not be copied.", e.to_string(), None),
                }
            }
        }
        Ui::ShareShots => {
            if let Some(folder) = k.share_project.clone() {
                let dir = folder.join("screenshots");
                let _ = std::fs::create_dir_all(&dir);
                let n = (1..)
                    .find(|n| !dir.join(format!("shot-{n}.png")).exists())
                    .unwrap_or(1);
                let name = format!("screenshots/shot-{n}.png");
                match std::fs::copy(&path, folder.join(&name)) {
                    Ok(_) => {
                        let mut shots = manifest_list(&folder, "screenshots");
                        shots.push(name);
                        write_manifest(k, &folder, "screenshots", Some(json!(shots)));
                    }
                    Err(e) => fail(
                        k,
                        "The screenshot could not be copied.",
                        e.to_string(),
                        None,
                    ),
                }
            }
        }
        _ => {}
    }
}

/// A file dropped on the window (or chosen, or given when the program was
/// opened): read for its preview card, which asks one question.
pub fn dropped(k: &mut Kit, path: &Path) {
    match workshop::take_in(&k.mods_dir, path) {
        Ok(incoming) => {
            k.incoming = Some(incoming);
            k.chooser = None;
        }
        Err(why) => fail(
            k,
            "That file could not be added.",
            why,
            Some(("Choose another file".into(), Ui::LibInstall)),
        ),
    }
}

pub fn close_overlay(k: &mut Kit) {
    if k.chooser.is_some() {
        k.chooser = None;
    } else if k.pick.is_some() {
        k.pick = None;
    } else if k.incoming.is_some() {
        run(k, Ui::InstallNo);
    } else if k.error.is_some() {
        k.error = None;
    } else if k.history_open {
        k.history_open = false;
    } else if k.typing.is_some() {
        k.typing = None;
    }
}

pub fn chooser_move(k: &mut Kit, by: i32) {
    if let Some(ch) = k.chooser.as_mut() {
        let count = ch.shown().len();
        if count > 0 {
            ch.cursor = (ch.cursor as i32 + by).clamp(0, count as i32 - 1) as usize;
            let rows = super::shell::CHOICES;
            if ch.cursor < ch.scroll {
                ch.scroll = ch.cursor;
            }
            if ch.cursor >= ch.scroll + rows {
                ch.scroll = ch.cursor + 1 - rows;
            }
        }
    }
}

pub fn chooser_take(k: &mut Kit) {
    let act = k
        .chooser
        .as_ref()
        .and_then(|ch| ch.shown().get(ch.cursor).map(|c| c.act.clone()));
    k.chooser = None;
    if let Some(act) = act {
        run(k, act);
    }
}

fn choice(label: impl Into<String>, detail: impl Into<String>, icon: Icon, act: Ui) -> Choice {
    Choice {
        label: label.into(),
        detail: detail.into(),
        icon,
        act,
    }
}

/// Everything the palette (Ctrl+K) reaches by name.
fn palette(k: &Kit) -> Vec<Choice> {
    let mut all = vec![
        choice("Home", "Go to", Icon::Home, Ui::Go(Place::Home)),
        choice("Library", "Go to", Icon::Library, Ui::Go(Place::Library)),
        choice("Studio", "Go to", Icon::Studio, Ui::Go(Place::Studio)),
        choice("Share", "Go to", Icon::Share, Ui::Go(Place::Share)),
        choice("Settings", "Go to", Icon::Settings, Ui::Go(Place::Settings)),
        choice("Play", "Start the game (F5)", Icon::Play, Ui::Play),
        choice(
            "New project",
            "Start from nothing",
            Icon::Plus,
            Ui::Use(Template::Blank),
        ),
        choice(
            "New attack project",
            "Template",
            Icon::Attack,
            Ui::Use(Template::Attack),
        ),
        choice(
            "New spell project",
            "Template",
            Icon::Spell,
            Ui::Use(Template::Spell),
        ),
        choice(
            "Keyblade tweak project",
            "Template",
            Icon::Keyblade,
            Ui::Use(Template::Keyblade),
        ),
        choice(
            "Menu text project",
            "Template",
            Icon::Text,
            Ui::Use(Template::Text),
        ),
        choice(
            "Install a mod from a file",
            "Library",
            Icon::Export,
            Ui::LibInstall,
        ),
        choice(
            "Asset browser",
            "Studio tool",
            Icon::Search,
            Ui::Tool(Tool::Assets),
        ),
        choice("Play log", "Studio tool", Icon::Log, Ui::Tool(Tool::Log)),
        choice("Undo", "Studio (Ctrl+Z)", Icon::Undo, Ui::Undo),
        choice("History", "Studio", Icon::History, Ui::History),
        choice(
            "Restore points",
            "Library safety net",
            Icon::Restore,
            Ui::Points,
        ),
        choice(
            "Verify and repair",
            "Library safety net",
            Icon::Shield,
            Ui::Verify,
        ),
        choice("New profile", "Profiles", Icon::Profile, Ui::ProfileNew),
        choice(
            "Copy this profile as a code",
            "Profiles",
            Icon::Copy,
            Ui::ProfileExport,
        ),
        choice(
            "Add a profile from a code",
            "Profiles",
            Icon::Profile,
            Ui::ProfileImport,
        ),
        choice(
            if k.store.motion == workshop::Motion::Reduced {
                "Allow motion"
            } else {
                "Reduce motion"
            },
            "Settings",
            Icon::Settings,
            Ui::Motion(if k.store.motion == workshop::Motion::Reduced {
                workshop::Motion::System
            } else {
                workshop::Motion::Reduced
            }),
        ),
        choice(
            if k.store.sound {
                "Sound off"
            } else {
                "Sound on"
            },
            "Settings",
            Icon::Audio,
            Ui::Sound(!k.store.sound),
        ),
        choice(
            if k.store.advanced {
                "Advanced mode off"
            } else {
                "Advanced mode on"
            },
            "Settings: raw data and recipe text",
            Icon::Code,
            Ui::Advanced(!k.store.advanced),
        ),
        choice(
            "Open the mods folder",
            "Settings",
            Icon::Folder,
            Ui::OpenModsFolder,
        ),
    ];
    for p in &k.store.profiles {
        if p.name != k.store.active {
            all.push(choice(
                format!("Switch to \"{}\"", p.name),
                "Profiles",
                Icon::Profile,
                Ui::ProfileSwitch(p.name.clone()),
            ));
        }
    }
    if let Some(lib) = &k.library {
        for c in &lib.cards {
            all.push(choice(
                c.name.clone(),
                "Mod in your Library",
                Icon::Library,
                Ui::LibSelect(c.id.clone()),
            ));
        }
    }
    for node in &k.tree {
        if let super::NodeKind::Open(sel) = &node.kind {
            all.push(choice(
                node.label.clone(),
                "In this project",
                Icon::Studio,
                Ui::Select(sel.clone()),
            ));
        }
    }
    all
}

fn open_chooser(
    k: &mut Kit,
    title: &str,
    choices: Vec<Choice>,
    search: bool,
    at: Option<[f32; 2]>,
) {
    k.chooser = Some(Chooser {
        title: title.into(),
        filter: String::new(),
        choices,
        cursor: 0,
        scroll: 0,
        search,
        at,
    });
}

/// Starts typing into one of the Workshop's fields, with what it holds.
pub fn start_field(k: &mut Kit, field: Field) {
    let project = k.share_project.clone();
    let manifest = project
        .as_ref()
        .map(|p| pages::load(&p.join("mod.json")))
        .unwrap_or_default();
    let text = |key: &str| {
        manifest
            .get(key)
            .map(|v| match v {
                Value::String(s) => s.clone(),
                other => other.to_string(),
            })
            .unwrap_or_default()
    };
    let (now, most) = match field {
        Field::LibrarySearch => (k.lib_search.clone(), 40),
        Field::AssetSearch => (k.asset_filter.clone(), 40),
        Field::ShareTitle => (text("name"), 48),
        Field::ShareDescription => (text("description"), 600),
        Field::ShareVersion => (text("version"), 16),
        Field::ShareAuthor => (text("author"), 40),
        Field::ProfileRename => (k.store.active.clone(), 32),
        Field::ProfileName | Field::ShareTag | Field::ShareDependency | Field::ProjectName => {
            (String::new(), 40)
        }
        Field::ShareChangelog => (String::new(), 120),
        Field::ProfileCode => (String::new(), 8000),
    };
    k.typing = Some(Typing {
        text: now,
        most,
        purpose: Purpose::Ws(field),
    });
}

/// While a search is typed, the list narrows at once.
pub fn live_field(k: &mut Kit, field: Field) {
    let text = k
        .typing
        .as_ref()
        .map(|t| t.text.clone())
        .unwrap_or_default();
    match field {
        Field::LibrarySearch => {
            k.lib_search = text;
            k.lib_scroll = 0.;
        }
        Field::AssetSearch => {
            k.asset_filter = text;
            k.asset_cursor = 0;
            k.asset_scroll = 0;
        }
        _ => {}
    }
}

fn manifest_list(folder: &Path, key: &str) -> Vec<String> {
    pages::load(&folder.join("mod.json"))
        .get(key)
        .and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .filter_map(|v| v.as_str().map(str::to_owned))
                .collect()
        })
        .unwrap_or_default()
}

/// One field of a project's `mod.json` written (the fields the game reads
/// past, such as `tags`, are kept there too).
fn write_manifest(k: &mut Kit, folder: &Path, key: &'static str, value: Option<Value>) {
    let file = folder.join("mod.json");
    let mut m = pages::load(&file);
    pages::set(&mut m, &[super::Seg::Key(key)], value);
    if let Err(e) = pages::save(&file, &m) {
        fail(k, "The project's details could not be saved.", e, None);
    }
    reload_library(k);
}

/// The version after `v`: its last number one higher ("1.0" to "1.1").
pub fn next_version(v: &str) -> String {
    let v = v.trim();
    if v.is_empty() {
        return "1.0".into();
    }
    let mut parts: Vec<String> = v.split('.').map(str::to_owned).collect();
    match parts.last().and_then(|p| p.parse::<u32>().ok()) {
        Some(n) => {
            let last = parts.len() - 1;
            parts[last] = (n + 1).to_string();
            parts.join(".")
        }
        None => format!("{v}.1"),
    }
}

/// Enter in one of the Workshop's fields.
pub fn typed_field(k: &mut Kit, field: Field, text: String) {
    let text = text.trim().to_owned();
    let project = k.share_project.clone();
    match field {
        Field::LibrarySearch => k.lib_search = text,
        Field::AssetSearch => k.asset_filter = text,
        Field::ShareTitle | Field::ShareDescription | Field::ShareVersion | Field::ShareAuthor => {
            let key = match field {
                Field::ShareTitle => "name",
                Field::ShareDescription => "description",
                Field::ShareVersion => "version",
                _ => "author",
            };
            if let Some(folder) = project {
                let value = (!text.is_empty()).then(|| json!(text));
                write_manifest(k, &folder, key, value);
            }
        }
        Field::ShareTag => {
            if let (Some(folder), false) = (project, text.is_empty()) {
                let mut tags = manifest_list(&folder, "tags");
                if !tags.iter().any(|t| t.eq_ignore_ascii_case(&text)) {
                    tags.push(text.chars().take(24).collect());
                }
                write_manifest(k, &folder, "tags", Some(json!(tags)));
            }
        }
        Field::ShareDependency => {
            if let (Some(folder), false) = (project, text.is_empty()) {
                let mut list = manifest_list(&folder, "dependencies");
                list.push(text);
                write_manifest(k, &folder, "dependencies", Some(json!(list)));
            }
        }
        Field::ShareChangelog => {
            if let (Some(folder), false) = (project, text.is_empty()) {
                let file = folder.join("mod.json");
                let mut m = pages::load(&file);
                let version = m
                    .get("version")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_owned();
                let has_log = m
                    .get("changelog")
                    .and_then(Value::as_array)
                    .is_some_and(|a| !a.is_empty());
                // The first note belongs to the version there is; later
                // ones start a new version.
                let version = if has_log || version.is_empty() {
                    next_version(&version)
                } else {
                    version
                };
                let mut log = m
                    .get("changelog")
                    .and_then(Value::as_array)
                    .cloned()
                    .unwrap_or_default();
                log.insert(0, json!({"version": version, "note": text}));
                pages::set(&mut m, &[super::Seg::Key("version")], Some(json!(version)));
                pages::set(
                    &mut m,
                    &[super::Seg::Key("changelog")],
                    Some(Value::Array(log)),
                );
                match pages::save(&file, &m) {
                    Ok(()) => toast(k, format!("Version {version}, noted."), Some(Undo::Studio)),
                    Err(e) => fail(k, "The version could not be saved.", e, None),
                }
                reload_library(k);
            }
        }
        Field::ProfileName => {
            if !text.is_empty() {
                let at = point(k, "New profile");
                let name = k.store.free_name(&text);
                let order = k.store.profile().order.clone();
                // A new profile starts with every mod off: a clean start.
                let enabled = order.iter().map(|id| (id.clone(), false)).collect();
                k.store.profiles.push(workshop::Profile {
                    name: name.clone(),
                    enabled,
                    order,
                    settled: Vec::new(),
                });
                k.store.active = name.clone();
                commit(k);
                toast(
                    k,
                    format!("Made the profile \"{name}\", every mod off."),
                    at.map(Undo::Point),
                );
            }
        }
        Field::ProfileRename => {
            if !text.is_empty() && text != k.store.active {
                let name = k.store.free_name(&text);
                k.store.profile_mut().name = name.clone();
                k.store.active = name;
                commit(k);
            }
        }
        Field::ProfileCode => match workshop::read_code(&text) {
            Ok(mut p) => {
                let at = point(k, "Add a profile from a code");
                p.name = k.store.free_name(&p.name);
                let missing = p
                    .order
                    .iter()
                    .filter(|id| p.enabled.get(*id) == Some(&true))
                    .filter(|id| {
                        !k.library
                            .as_ref()
                            .is_some_and(|l| l.cards.iter().any(|c| &c.id == *id))
                    })
                    .count();
                let name = p.name.clone();
                k.store.profiles.push(p);
                k.store.active = name.clone();
                commit(k);
                let note = if missing > 0 {
                    format!(
                        " {missing} of its mods are not in your Library; get them from your friend."
                    )
                } else {
                    String::new()
                };
                toast(
                    k,
                    format!("Added the profile \"{name}\".{note}"),
                    at.map(Undo::Point),
                );
            }
            Err(why) => fail(
                k,
                "That code could not be read.",
                why,
                Some(("Paste it again".into(), Ui::ProfileImport)),
            ),
        },
        Field::ProjectName => {
            if !text.is_empty() {
                new_project(k, &text, Template::Blank);
            }
        }
    }
}

/// A folder name in the mods folder no mod has.
fn free_folder(k: &Kit, name: &str) -> PathBuf {
    let base = kit::slug(name);
    let mut folder = k.mods_dir.join(&base);
    let mut n = 2;
    while folder.exists() {
        folder = k.mods_dir.join(format!("{base}-{n}"));
        n += 1;
    }
    folder
}

/// A new project, named at once and saved, from a template; it opens in
/// the Studio.
fn new_project(k: &mut Kit, name: &str, template: Template) {
    let folder = free_folder(k, name);
    super::remember(&folder.join("mod.json"));
    if let Err(why) = kit::new(&folder, Some(name)) {
        fail(k, "The project could not be made.", why, None);
        return;
    }
    k.place = Place::Studio;
    k.tool = Tool::Project;
    select(k, Sel::Mod(folder.clone()));
    match template {
        Template::Attack => super::add_recipe(k, &folder, recipe::ATTACKS, "Sky Breaker"),
        Template::Spell => super::add_recipe(k, &folder, recipe::SPELLS, "Dark Fire"),
        Template::Keyblade => {
            let first = k
                .game
                .items
                .iter()
                .find(|i| i.kind == 2 && i.row.is_some())
                .cloned();
            match first {
                Some(item) => {
                    super::act(
                        k,
                        Act::Choose(
                            super::Target::Create(folder.clone(), tables::ITEMS),
                            pages::item_recipe(&item),
                        ),
                    );
                }
                None => {
                    k.said =
                        "The game's items are not read yet; choose + Change an item when they are."
                            .into()
                }
            }
        }
        Template::Text => super::act(k, Act::NewText(folder.clone())),
        Template::Blank => {}
    }
    reload_library(k);
    toast(
        k,
        format!("Made the project \"{name}\". It is saved as you go."),
        None,
    );
}

fn template_name(t: Template) -> &'static str {
    match t {
        Template::Attack => "My first attack",
        Template::Spell => "My first spell",
        Template::Keyblade => "Keyblade tweak",
        Template::Text => "Menu wording",
        Template::Blank => "New project",
    }
}

/// The project Share works on: the one chosen there, else the Studio's.
pub fn share_project(k: &Kit) -> Option<PathBuf> {
    k.share_project
        .clone()
        .filter(|p| p.join("mod.json").is_file())
        .or_else(|| super::mod_of(&k.sel))
        .or_else(|| k.store.last_project.clone())
        .filter(|p| p.join("mod.json").is_file())
}

/// Files of the project that are the game's own, unchanged: a shared mod
/// must hold only its maker's changes.
fn game_files_inside(folder: &Path) -> Result<Vec<String>, String> {
    let files_dir = folder.join(crate::mods::FILES);
    if !files_dir.is_dir() {
        return Ok(Vec::new());
    }
    let game = creator::game::Game::find()?;
    let mut found = Vec::new();
    let mut stack = vec![files_dir.clone()];
    while let Some(dir) = stack.pop() {
        for e in std::fs::read_dir(&dir).into_iter().flatten().flatten() {
            let path = e.path();
            if path.is_dir() {
                stack.push(path);
                continue;
            }
            let rel = path
                .strip_prefix(&files_dir)
                .map(|r| r.to_string_lossy().replace('\\', "/"))
                .unwrap_or_default();
            if let (Ok(ours), Ok(theirs)) = (std::fs::read(&path), game.read(&rel))
                && ours == theirs
            {
                found.push(rel);
            }
        }
    }
    Ok(found)
}

fn export(k: &mut Kit) {
    let Some(folder) = share_project(k) else {
        return;
    };
    let left = super::share::left_to_do(k, &folder);
    if let Some(first) = left.first() {
        fail(
            k,
            "Not ready to export yet.",
            format!("Still to do: {first}."),
            None,
        );
        return;
    }
    match game_files_inside(&folder) {
        Ok(found) if !found.is_empty() => {
            fail(
                k,
                "This mod holds files of the game itself.",
                format!(
                    "{} is the game's own file, unchanged{}. A shared mod holds only your changes; take such files out of the project's files folder.",
                    found[0],
                    if found.len() > 1 {
                        format!(" (and {} more)", found.len() - 1)
                    } else {
                        String::new()
                    }
                ),
                Some((
                    "Open the project folder".into(),
                    Ui::Kit(Act::OpenFolder(folder.clone())),
                )),
            );
            return;
        }
        _ => {}
    }
    let name = pages::mod_name(&folder);
    let name = if name.is_empty() {
        pages::stem(&folder)
    } else {
        name
    };
    let out = k.mods_dir.join(crate::mods::EXPORTED);
    match crate::mods::export(&folder, &name, &out) {
        Ok(file) => {
            k.exported = Some(file.clone());
            sound(k, true);
            toast(
                k,
                format!(
                    "Exported {}",
                    file.file_name()
                        .map(|n| n.to_string_lossy().into_owned())
                        .unwrap_or_default()
                ),
                None,
            );
        }
        Err(why) => fail(k, "The mod could not be exported.", why, None),
    }
}

fn undo_studio(k: &mut Kit) -> bool {
    let last = super::HISTORY.lock().ok().and_then(|mut h| h.pop());
    let Some(change) = last else {
        k.said = "Nothing to undo.".into();
        return false;
    };
    let now = std::fs::read(&change.file).ok();
    super::REPLAYING.store(true, Ordering::Relaxed);
    let done = match &change.before {
        Some(bytes) => std::fs::write(&change.file, bytes),
        None => std::fs::remove_file(&change.file).or_else(|e| {
            if change.file.ends_with("mod.json") {
                // A whole project made: it goes back as it was, set aside.
                let folder = change.file.parent().unwrap_or(Path::new(".")).to_path_buf();
                let aside = k
                    .mods_dir
                    .join(workshop::SET_ASIDE)
                    .join(workshop::now_secs().to_string());
                std::fs::create_dir_all(&aside).and_then(|()| {
                    std::fs::rename(&folder, aside.join(folder.file_name().unwrap_or_default()))
                })
            } else {
                Err(e)
            }
        }),
    };
    super::SAVES.fetch_add(1, Ordering::Relaxed);
    super::REPLAYING.store(false, Ordering::Relaxed);
    if let Err(e) = done {
        fail(k, "That change could not be undone.", e.to_string(), None);
        return false;
    }
    if change.file.ends_with("mod.json") && change.before.is_none() {
        // The project folder went aside; it comes back as a whole on redo
        // no more, so nothing is kept to redo.
    } else {
        k.redo.push(super::Change {
            file: change.file.clone(),
            before: now,
            at: change.at,
        });
    }
    k.said = format!(
        "Undid a change to {}.",
        change
            .file
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default()
    );
    k.pictures.remove(&change.file);
    super::refresh(k);
    reload_library(k);
    true
}

fn redo_studio(k: &mut Kit) {
    let Some(change) = k.redo.pop() else {
        k.said = "Nothing to redo.".into();
        return;
    };
    super::remember(&change.file);
    let done = match &change.before {
        Some(bytes) => std::fs::write(&change.file, bytes),
        None => std::fs::remove_file(&change.file),
    };
    if let Err(e) = done {
        fail(
            k,
            "That change could not be made again.",
            e.to_string(),
            None,
        );
    }
    k.said = "Made the change again.".into();
    super::refresh(k);
    reload_library(k);
}

/// Does what a click, Enter or a palette choice asked.
pub fn run(k: &mut Kit, ui: Ui) {
    match ui {
        Ui::Go(place) => {
            k.chooser = None;
            k.history_open = false;
            if place == Place::Library {
                reload_library(k);
            }
            if place == Place::Share {
                k.share_project = share_project(k);
            }
            if place != k.place {
                k.focus = None;
                k.focus_visible = false;
            }
            k.place = place;
        }
        Ui::Play => {
            if k.run.is_some() {
                if let Some(run) = k.run.as_mut() {
                    run.card = true;
                }
                toast(
                    k,
                    "The game is running. Use Reload changes on its card, or Stop.",
                    None,
                );
                return;
            }
            if k.place == Place::Studio
                && let Some(folder) = super::mod_of(&k.sel)
            {
                super::test_in_game(k, &folder);
            } else {
                play_profile(k);
            }
        }
        Ui::StopGame => {
            stop_game(k);
            toast(k, "The game is closed.", None);
        }
        Ui::ReloadGame => {
            let again = k
                .run
                .as_ref()
                .map(|r| (r.project.clone(), r.args.clone(), r.what.clone()));
            stop_game(k);
            if let Some((project, args, what)) = again {
                if let Some(folder) = &project {
                    let found = kit::check(folder);
                    if let Some((file, problem)) = found.problems.first() {
                        fail(
                            k,
                            "The project cannot be played yet.",
                            format!("In {file}: {}", problem.sentence()),
                            None,
                        );
                        return;
                    }
                }
                match start_game(k, project.as_deref(), &args, what) {
                    Ok(()) => toast(
                        k,
                        "Restarted with your latest changes (the game reads mods as it starts).",
                        None,
                    ),
                    Err(why) => fail(k, "The game could not be started again.", why, None),
                }
            }
        }
        Ui::HideGameCard => {
            if let Some(run) = k.run.as_mut() {
                run.card = false;
            }
        }
        Ui::Palette => {
            let choices = palette(k);
            open_chooser(k, "Search the Workshop", choices, true, None);
        }
        Ui::ProfileMenu => {
            let mut choices: Vec<Choice> = k
                .store
                .profiles
                .iter()
                .map(|p| {
                    let on = p.enabled.values().filter(|v| **v).count();
                    choice(
                        p.name.clone(),
                        if p.name == k.store.active {
                            "In use".to_owned()
                        } else {
                            format!("{on} mods on")
                        },
                        if p.name == k.store.active {
                            Icon::Check
                        } else {
                            Icon::Profile
                        },
                        Ui::ProfileSwitch(p.name.clone()),
                    )
                })
                .collect();
            choices.push(choice(
                "New profile",
                "Every mod off",
                Icon::Plus,
                Ui::ProfileNew,
            ));
            choices.push(choice(
                "Duplicate this profile",
                "",
                Icon::Copy,
                Ui::ProfileDuplicate,
            ));
            choices.push(choice(
                "Rename this profile",
                "",
                Icon::Text,
                Ui::ProfileRename,
            ));
            choices.push(choice(
                "Copy as a code",
                "To give a friend",
                Icon::Export,
                Ui::ProfileExport,
            ));
            choices.push(choice(
                "Add from a code",
                "From a friend",
                Icon::Profile,
                Ui::ProfileImport,
            ));
            if k.store.profiles.len() > 1 {
                choices.push(choice(
                    "Delete this profile",
                    "Undo is offered",
                    Icon::Close,
                    Ui::ProfileDelete,
                ));
            }
            open_chooser(
                k,
                "Profiles",
                choices,
                false,
                Some([super::shell::PROFILE.0, super::TOP_H - 4.]),
            );
        }
        Ui::Choice(i) => {
            if let Some(ch) = k.chooser.as_mut() {
                ch.cursor = i;
            }
            chooser_take(k);
        }
        Ui::CloseOverlay => close_overlay(k),
        Ui::Type(field) => start_field(k, field),
        Ui::SetupUse(i) => setup::use_found(k, i),
        Ui::SetupBrowse => {
            let start = k.setup.chosen.clone();
            k.dialog = Some((
                Ui::SetupBrowse,
                crate::launcher::folder_dialog::open(
                    "Find the KINGDOM HEARTS HD 1.5+2.5 folder",
                    start.as_deref(),
                ),
            ));
        }
        Ui::SetupCheck => setup::check(k),
        Ui::SetupNext => k.setup.step = (k.setup.step + 1).min(2),
        Ui::SetupBack => k.setup.step = k.setup.step.saturating_sub(1),
        Ui::SetupFirstMod => {
            setup::finish(k);
            new_project(k, template_name(Template::Attack), Template::Attack);
        }
        Ui::SetupLibrary => {
            setup::finish(k);
            run(k, Ui::Go(Place::Library));
        }
        Ui::Resume => {
            if let Some(folder) = k
                .store
                .last_project
                .clone()
                .filter(|p| p.join("mod.json").is_file())
            {
                if super::mod_of(&k.sel).as_ref() != Some(&folder) {
                    select(k, Sel::Mod(folder));
                }
                k.tool = Tool::Project;
                run(k, Ui::Go(Place::Studio));
            }
        }
        Ui::Use(template) => {
            if template == Template::Blank {
                start_field(k, Field::ProjectName);
            } else {
                new_project(k, template_name(template), template);
            }
        }
        Ui::DismissTip(id) => {
            k.store.tips_dismissed.push(id);
            let _ = k.store.save(&k.state_dir);
        }
        Ui::LibSelect(id) => {
            k.place = Place::Library;
            k.lib_sel = if k.lib_sel.as_deref() == Some(id.as_str()) && k.chooser.is_none() {
                None
            } else {
                Some(id)
            };
        }
        Ui::LibGrab(id) => {
            let y = k.mouse.at.map_or(0., |m| m[1]);
            k.lib_drag = Some((id, y));
        }
        Ui::LibToggle(id) => {
            let Some(lib) = &k.library else { return };
            let Some(card) = lib.cards.iter().find(|c| c.id == id) else {
                return;
            };
            if card.broken.is_some() {
                fail(
                    k,
                    "This mod cannot be turned on.",
                    card.broken.clone().unwrap_or_default(),
                    Some(("Remove it".into(), Ui::LibRemove(id))),
                );
                return;
            }
            let on = !lib.on(card, k.store.profile());
            let name = card.name.clone();
            let at = point(k, "Library changes");
            k.store.profile_mut().enabled.insert(id, on);
            commit(k);
            sound(k, false);
            toast(
                k,
                format!(
                    "{name} is {}. It takes effect the next time you press Play.",
                    if on { "on" } else { "off" }
                ),
                at.map(Undo::Point),
            );
        }
        Ui::LibMove(id, by) => {
            let order = &mut k.store.profile_mut().order;
            if let Some(i) = order.iter().position(|x| *x == id) {
                let j = (i as i32 + by).clamp(0, order.len() as i32 - 1) as usize;
                if i != j {
                    let at = point(k, "Library changes");
                    let order = &mut k.store.profile_mut().order;
                    let item = order.remove(i);
                    order.insert(j, item);
                    commit(k);
                    let _ = at;
                    k.focus = Some(Ui::LibMove(id, by));
                }
            }
        }
        Ui::LibGrid(grid) => {
            k.store.library_grid = grid;
            k.lib_scroll = 0.;
            let _ = k.store.save(&k.state_dir);
        }
        Ui::LibFilter(tag) => {
            k.lib_filter = tag;
            k.lib_scroll = 0.;
        }
        Ui::LibInstall => {
            let start = dirs_downloads();
            k.dialog = Some((
                Ui::LibInstall,
                crate::launcher::folder_dialog::open_file_named(
                    "Install a mod",
                    start.as_deref(),
                    "Mods (.kh2mod, .zip)",
                    &["kh2mod", "zip"],
                ),
            ));
        }
        Ui::LibRemove(id) => {
            let Some(card) = k
                .library
                .as_ref()
                .and_then(|l| l.cards.iter().find(|c| c.id == id))
                .cloned()
            else {
                return;
            };
            let at = point(k, &format!("Remove {}", card.name));
            match workshop::set_aside(&k.mods_dir, &card) {
                Ok(_) => {
                    k.lib_sel = None;
                    reload_library(k);
                    toast(
                        k,
                        format!(
                            "Removed {}. It is kept aside, so Undo brings it back.",
                            card.name
                        ),
                        at.map(Undo::Point),
                    );
                }
                Err(e) => fail(k, "The mod could not be removed.", e, None),
            }
        }
        Ui::LibOpen(folder) => {
            select(k, Sel::Mod(folder));
            k.tool = Tool::Project;
            run(k, Ui::Go(Place::Studio));
        }
        Ui::LibLetWin(winner_now, loser) => {
            let at = point(k, "Library changes");
            let p = k.store.profile_mut();
            if let (Some(w), Some(l)) = (
                p.order.iter().position(|x| *x == winner_now),
                p.order.iter().position(|x| *x == loser),
            ) {
                let item = p.order.remove(l);
                let w = if l < w { w - 1 } else { w };
                p.order.insert(w, item);
            }
            p.settled
                .retain(|[a, b]| !(a == &winner_now && b == &loser));
            p.settled.push([loser.clone(), winner_now.clone()]);
            commit(k);
            let name = card_name(k, &loser);
            toast(
                k,
                format!("{name} wins now. This profile remembers it."),
                at.map(Undo::Point),
            );
        }
        Ui::LibKeep(winner, loser) => {
            let p = k.store.profile_mut();
            p.settled.push([winner.clone(), loser]);
            commit(k);
            let name = card_name(k, &winner);
            toast(
                k,
                format!("{name} keeps winning. This profile remembers it."),
                None,
            );
        }
        Ui::InstallYes(add) => {
            let Some(incoming) = k.incoming.take() else {
                return;
            };
            let at = point(k, &format!("Install {}", incoming.card.name));
            match workshop::install(&k.mods_dir, &incoming) {
                Ok(id) => {
                    let p = k.store.profile_mut();
                    p.enabled.insert(id.clone(), add);
                    p.order.retain(|x| *x != id);
                    p.order.push(id.clone());
                    commit(k);
                    k.lib_sel = Some(id);
                    k.place = Place::Library;
                    sound(k, false);
                    toast(
                        k,
                        format!(
                            "Installed {}{}.",
                            incoming.card.name,
                            if add {
                                ", on in this profile"
                            } else {
                                ", off for now"
                            }
                        ),
                        at.map(Undo::Point),
                    );
                }
                Err(e) => fail(k, "The mod could not be installed.", e, None),
            }
        }
        Ui::InstallNo => {
            k.incoming = None;
            let _ = std::fs::remove_dir_all(k.mods_dir.join(workshop::INCOMING));
        }
        Ui::ProfileSwitch(name) => {
            if name != k.store.active {
                let at = point(k, "Switch profile");
                k.store.active = name.clone();
                commit(k);
                toast(
                    k,
                    format!("Using the profile \"{name}\"."),
                    at.map(Undo::Point),
                );
            }
        }
        Ui::ProfileNew => start_field(k, Field::ProfileName),
        Ui::ProfileDuplicate => {
            let at = point(k, "Duplicate profile");
            let mut p = k.store.profile().clone();
            p.name = k.store.free_name(&format!("{} copy", p.name));
            let name = p.name.clone();
            k.store.profiles.push(p);
            k.store.active = name.clone();
            commit(k);
            toast(k, format!("Made \"{name}\", a copy."), at.map(Undo::Point));
        }
        Ui::ProfileRename => start_field(k, Field::ProfileRename),
        Ui::ProfileDelete => {
            if k.store.profiles.len() > 1 {
                let at = point(k, "Delete profile");
                let gone = k.store.active.clone();
                k.store.profiles.retain(|p| p.name != gone);
                k.store.active = k.store.profiles[0].name.clone();
                commit(k);
                toast(k, format!("Deleted \"{gone}\"."), at.map(Undo::Point));
            }
        }
        Ui::ProfileExport => {
            let code = workshop::profile_code(k.store.profile());
            if copy_text(&code) {
                toast(
                    k,
                    "Profile code copied. Paste it to a friend; they add it with Add from a code.",
                    None,
                );
            } else {
                fail(k, "The code could not be copied.", code, None);
            }
        }
        Ui::ProfileImport => start_field(k, Field::ProfileCode),
        Ui::RestorePoint(file) => {
            let point = std::fs::read(&file)
                .ok()
                .and_then(|b| serde_json::from_slice::<workshop::Point>(&b).ok());
            match point.map(|p| workshop::restore(&k.state_dir, &k.mods_dir, &p)) {
                Some(Ok(said)) => {
                    k.store = Store::load(&k.state_dir);
                    reload_library(k);
                    toast(k, said, None);
                }
                Some(Err(e)) => fail(k, "That restore point could not be used.", e, None),
                None => fail(
                    k,
                    "That restore point could not be read.",
                    file.display().to_string(),
                    None,
                ),
            }
        }
        Ui::Points => {
            let choices: Vec<Choice> = workshop::points(&k.state_dir)
                .into_iter()
                .map(|(file, p)| {
                    let when = std::time::UNIX_EPOCH + std::time::Duration::from_secs(p.when);
                    choice(
                        format!("Before \"{}\"", p.why),
                        workshop::ago(when),
                        Icon::Restore,
                        Ui::RestorePoint(file),
                    )
                })
                .collect();
            if choices.is_empty() {
                toast(
                    k,
                    "No restore points yet. One is made before every change in the Library.",
                    None,
                );
            } else {
                open_chooser(k, "Go back to a restore point", choices, false, None);
            }
        }
        Ui::Verify => verify(k),
        Ui::Repair => repair(k),
        Ui::Tool(tool) => {
            k.tool = tool;
            k.place = Place::Studio;
            k.error = None;
        }
        Ui::StudioNew => {
            let mut choices = Vec::new();
            if let Some(folder) = super::mod_of(&k.sel) {
                choices.push(choice(
                    "Attack",
                    "A new move for Sora",
                    Icon::Attack,
                    Ui::Kit(Act::NewAttack(folder.clone())),
                ));
                choices.push(choice(
                    "Spell",
                    "A new entry of the Magic menu",
                    Icon::Spell,
                    Ui::Kit(Act::NewSpell(folder.clone())),
                ));
                choices.push(choice(
                    "Keyblade or item change",
                    "Name, numbers, ability",
                    Icon::Keyblade,
                    Ui::Kit(Act::NewItem(folder.clone())),
                ));
                choices.push(choice(
                    "Text change",
                    "Item names, menus, any text",
                    Icon::Text,
                    Ui::Kit(Act::NewText(folder)),
                ));
            }
            choices.push(choice(
                "Project",
                "A new mod of your own",
                Icon::Box,
                Ui::Use(Template::Blank),
            ));
            open_chooser(
                k,
                "New",
                choices,
                false,
                Some([super::shell::NEW_X, super::STUDIO_Y - 6.]),
            );
        }
        Ui::Before(b) => k.before = b,
        Ui::Undo => {
            if undo_studio(k) {
                toast(k, k.said.clone(), None);
            }
        }
        Ui::Redo => redo_studio(k),
        Ui::History => k.history_open = !k.history_open,
        Ui::RevertTo(n) => {
            while super::HISTORY.lock().map(|h| h.len()).unwrap_or(0) > n {
                if !undo_studio(k) {
                    break;
                }
            }
            k.history_open = false;
            toast(
                k,
                "Back to that point. Redo (Ctrl+Y) brings the changes back.",
                None,
            );
        }
        Ui::Raw(raw) => k.raw = raw,
        Ui::Kit(a) => {
            k.place = Place::Studio;
            super::act(k, a);
        }
        Ui::Select(sel) => {
            k.place = Place::Studio;
            k.tool = Tool::Project;
            select(k, sel);
        }
        Ui::AssetPick(i) => k.asset_cursor = i,
        Ui::AssetUse(i) => super::tools::use_asset(k, i),
        Ui::AssetKind(kind) => {
            k.asset_kind = kind;
            k.asset_cursor = 0;
            k.asset_scroll = 0;
        }
        Ui::CopyLog => {
            let lines = super::tools::log_lines(k).join("\n");
            if copy_text(&lines) {
                toast(k, "The log is copied.", None);
            }
        }
        Ui::ShareProject(folder) => k.share_project = Some(folder),
        Ui::ShareChooseProject => {
            let choices: Vec<Choice> = pages::mod_folders(&k.mods_dir)
                .into_iter()
                .map(|(name, folder)| {
                    choice(
                        name,
                        pages::stem(&folder),
                        Icon::Box,
                        Ui::ShareProject(folder),
                    )
                })
                .collect();
            if choices.is_empty() {
                toast(k, "Make a project first: Home, Start something new.", None);
            } else {
                open_chooser(k, "Which project to share?", choices, true, None);
            }
        }
        Ui::ShareCover => {
            k.share_project = share_project(k);
            k.dialog = Some((
                Ui::ShareCover,
                crate::launcher::folder_dialog::open_file_named(
                    "Choose a cover picture",
                    None,
                    "PNG picture",
                    &["png"],
                ),
            ));
        }
        Ui::ShareShots => {
            k.share_project = share_project(k);
            k.dialog = Some((
                Ui::ShareShots,
                crate::launcher::folder_dialog::open_file_named(
                    "Add a screenshot",
                    None,
                    "PNG picture",
                    &["png"],
                ),
            ));
        }
        Ui::ShareShotRemove(i) => {
            if let Some(folder) = share_project(k) {
                let mut shots = manifest_list(&folder, "screenshots");
                if i < shots.len() {
                    shots.remove(i);
                    write_manifest(k, &folder, "screenshots", Some(json!(shots)));
                }
            }
        }
        Ui::ShareTagToggle(tag) => {
            if let Some(folder) = share_project(k) {
                let mut tags = manifest_list(&folder, "tags");
                match tags.iter().position(|t| *t == tag) {
                    Some(i) => {
                        tags.remove(i);
                    }
                    None => tags.push(tag),
                }
                write_manifest(k, &folder, "tags", Some(json!(tags)));
            }
        }
        Ui::ShareDependencyRemove(i) => {
            if let Some(folder) = share_project(k) {
                let mut list = manifest_list(&folder, "dependencies");
                if i < list.len() {
                    list.remove(i);
                    write_manifest(k, &folder, "dependencies", Some(json!(list)));
                }
            }
        }
        Ui::ShareVisibility(public) => {
            if let Some(folder) = share_project(k) {
                write_manifest(
                    k,
                    &folder,
                    "visibility",
                    Some(json!(if public { "public" } else { "private" })),
                );
            }
        }
        Ui::ShareBump => {
            k.share_project = share_project(k);
            start_field(k, Field::ShareChangelog);
        }
        Ui::ShareExport => {
            k.share_project = share_project(k);
            export(k);
        }
        Ui::ShareOpenExport => {
            if let Some(file) = &k.exported {
                let folder = file.parent().unwrap_or(Path::new(".")).to_path_buf();
                open_folder(&folder);
            }
        }
        Ui::Motion(m) => {
            k.store.motion = m;
            let _ = k.store.save(&k.state_dir);
        }
        Ui::Sound(on) => {
            k.store.sound = on;
            let _ = k.store.save(&k.state_dir);
            sound(k, true);
        }
        Ui::Advanced(on) => {
            k.store.advanced = on;
            if !on {
                k.raw = false;
            }
            let _ = k.store.save(&k.state_dir);
        }
        Ui::TextSize(by) => {
            k.store.text_scale = (k.store.text_scale as i32 + by).clamp(90, 130) as u32;
            let _ = k.store.save(&k.state_dir);
        }
        Ui::OpenModsFolder => open_folder(&k.mods_dir.clone()),
        Ui::RerunSetup => {
            k.setup = setup::start();
            k.place = Place::Setup;
            k.error = None;
        }
        Ui::ToastUndo => {
            let undo = k.toast.take().and_then(|t| t.undo);
            match undo {
                Some(Undo::Point(file)) => run(k, Ui::RestorePoint(file)),
                Some(Undo::Studio) => {
                    undo_studio(k);
                }
                None => {}
            }
        }
        Ui::ErrorCopy => {
            let details = k
                .error
                .as_ref()
                .map(|e| e.details.clone())
                .unwrap_or_default();
            if copy_text(&details) {
                toast(k, "The details are copied, ready for a bug report.", None);
            }
        }
        Ui::ErrorFix(fix) => {
            k.error = None;
            run(k, *fix);
        }
    }
}

fn dirs_downloads() -> Option<PathBuf> {
    std::env::home_dir()
        .map(|h| h.join("Downloads"))
        .filter(|p| p.is_dir())
}

/// Checks the game and the mods: whether the game's files are the build
/// checked before, whether every mod reads, whether the game's list of mods
/// is this profile's.
fn verify(k: &mut Kit) {
    reload_library(k);
    let mut problems = Vec::new();
    let dir = crate::launcher::install::data_dir();
    let settings = crate::launcher::install::load_settings(&dir);
    match settings.game_folder.as_deref() {
        None => problems.push("The game has not been found yet.".to_owned()),
        Some(folder) => {
            if let Err(e) =
                crate::launcher::install::quick_check(&dir, folder, settings.manifest.as_deref())
            {
                problems.push(match e {
                    crate::launcher::install::CheckError::NeedsScan => {
                        "The game's files changed since they were last checked (an update?)."
                            .to_owned()
                    }
                    crate::launcher::install::CheckError::Rejected(why) => why,
                });
            }
        }
    }
    let broken: Vec<String> = k
        .library
        .as_ref()
        .map(|l| {
            l.cards
                .iter()
                .filter(|c| c.broken.is_some())
                .map(|c| c.name.clone())
                .collect()
        })
        .unwrap_or_default();
    if !broken.is_empty() {
        problems.push(format!("{} cannot be read as a mod.", broken.join(", ")));
    }
    let state = crate::mods::load_state(&k.state_dir);
    let p = k.store.profile();
    if state.enabled != p.enabled || state.order != p.order {
        problems.push("The game's list of mods is not this profile's.".into());
    }
    if problems.is_empty() {
        toast(
            k,
            "All good: the game's files are the ones checked, and every mod reads.",
            None,
        );
    } else {
        k.error = Some(ErrorCard {
            what: "Verify found something to fix.".into(),
            why: problems.join(" "),
            fix: Some(("Repair".into(), Ui::Repair)),
            details: problems.join("\n"),
        });
    }
}

/// Puts things back in a clean state without touching the game's files
/// (they are never written): the game's list of mods from this profile,
/// unreadable mods set aside, half-written files cleared. A restore point
/// first.
fn repair(k: &mut Kit) {
    let at = point(k, "Repair");
    let mut done = Vec::new();
    let broken: Vec<workshop::Card> = k
        .library
        .as_ref()
        .map(|l| {
            l.cards
                .iter()
                .filter(|c| c.broken.is_some())
                .cloned()
                .collect()
        })
        .unwrap_or_default();
    for card in &broken {
        if workshop::set_aside(&k.mods_dir, card).is_ok() {
            done.push(format!("set {} aside", card.name));
        }
    }
    let _ = std::fs::remove_dir_all(k.mods_dir.join(workshop::INCOMING));
    for dir in [k.mods_dir.clone(), k.mods_dir.join(crate::mods::EXPORTED)] {
        for e in std::fs::read_dir(&dir).into_iter().flatten().flatten() {
            if e.file_name().to_string_lossy().ends_with(".part")
                && std::fs::remove_file(e.path()).is_ok()
            {
                done.push("cleared a half-written file".into());
            }
        }
    }
    commit(k);
    done.push("wrote the game's list of mods from this profile".into());
    let dir = crate::launcher::install::data_dir();
    let settings = crate::launcher::install::load_settings(&dir);
    let needs_check = settings.game_folder.as_deref().is_none_or(|folder| {
        crate::launcher::install::quick_check(&dir, folder, settings.manifest.as_deref()).is_err()
    });
    let mut said = format!("Repaired: {}.", done.join(", "));
    if needs_check {
        said.push_str(" The game itself needs checking again: Settings, Find the game again.");
    }
    toast(k, said, at.map(Undo::Point));
}

//! What the Studio's clicks, keys, ribbon and palette do: moving between
//! places, projects (new, open, duplicate, rename, delete), starting and
//! stopping the game with the open project, templates, the editor's
//! history, the panels and the Output, Share's fields and export, and the
//! small notes and problem cards that answer them.
use super::output::{self, From, Level};
use super::workshop;
use super::{
    Act, Choice, Chooser, ErrorCard, Field, GameRun, Kit, Panel, Place, Purpose, Sel, Template,
    Toast, Tool, Typing, Ui, Undo, pages, select, setup, tables, theme::Icon,
};
use creator::kit;
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};

pub fn toast(k: &mut Kit, text: impl Into<String>, undo: Option<Undo>) {
    let text = text.into();
    output::say(k, Level::Info, From::Studio, text.clone());
    k.toast = Some(Toast {
        text,
        undo,
        at: k.now,
    });
}

pub fn fail(k: &mut Kit, what: &str, why: impl Into<String>, fix: Option<(String, Ui)>) {
    let why = why.into();
    output::say(k, Level::Error, From::Studio, format!("{what} {why}"));
    k.error = Some(ErrorCard {
        what: what.into(),
        details: format!("{what}\n{why}"),
        why,
        fix,
    });
}

/// The project list read again from the mods folder, and the Studio's
/// file saved.
pub fn reload_projects(k: &mut Kit) {
    k.projects = workshop::projects(&k.mods_dir);
    k.recent = workshop::recent(&k.store.recent, &k.projects);
    let _ = k.store.save(&k.state_dir);
}

/// Reads the game's packages once into the system's file cache, in the
/// background (the launcher's own preload), so the models, effects and
/// sounds the Studio reads while building come from memory.
pub fn start_preload(k: &mut Kit, folder: &Path) {
    if k.preload.is_some() {
        return;
    }
    match crate::preload::start(folder) {
        Ok(job) => {
            let gb = job.total_bytes as f64 / (1u64 << 30) as f64;
            super::output::say(
                k,
                super::output::Level::Info,
                super::output::From::Studio,
                format!("Reading the game's files ahead ({gb:.1} GB)."),
            );
            k.preload = Some(job);
        }
        Err(why) => super::output::say(
            k,
            super::output::Level::Warn,
            super::output::From::Studio,
            format!("The game's files were not read ahead: {why}"),
        ),
    }
}

/// The preload under way: how far it is (0 to 1) and its line.
pub fn preloading(k: &Kit) -> Option<(f32, String)> {
    let job = k.preload.as_ref().filter(|p| !p.is_finished())?;
    let done = job.progress().clamp(0., 1.);
    Some((
        done,
        format!("Preloading the game's files {:.0}%", done * 100.),
    ))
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

/// Starts the game with `project` as its only mod (a copy, so editing goes
/// on). What it says goes to the Output.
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
            .env("KH2RW_EQUIP_CREATED", "1")
            // The test room's Shadow cannot be defeated.
            .env("KH2RW_ENDLESS_SHADOW", "1");
        // Donald and Goofy as the project's test room has them.
        if let Some(party) = super::room_view::party_env(folder) {
            command.env("KH2RW_PARTY", party);
        }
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
        lines: Vec::new(),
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
        k.last_log = run.lines;
    }
}

/// Play from the game's title (the launcher's own start) with only the
/// open project on.
fn play_title(k: &mut Kit, folder: &Path) {
    let found = kit::check(folder);
    if let Some((file, problem)) = found.problems.first() {
        if super::builder::stop_at(k, folder, file, problem) {
            return;
        }
        let why = super::builder::plain_in(folder, file, problem);
        fail(k, "The project cannot be played yet.", why, None);
        return;
    }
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
    let what = format!("{} from the title", pages::mod_name(folder));
    match start_game(k, Some(folder), &args, what) {
        Ok(()) => toast(
            k,
            "Starting the game from its title with only this project on.",
            None,
        ),
        Err(why) => fail(
            k,
            "The game could not be started.",
            why,
            Some(("Check the game again".into(), Ui::RerunSetup)),
        ),
    }
}

/// The program's steady work each frame: the game started by Play, open
/// file dialogs, the first run's check, saves to flash, notes to fade.
pub fn tick(k: &mut Kit) {
    output::follow(k);
    let saves = super::SAVES.load(Ordering::Relaxed);
    if saves != k.saves_seen {
        k.saves_seen = saves;
        k.saved_at = Some((k.now, std::time::SystemTime::now()));
    }
    // The open projects written into their `.msp` files: soon after a change
    // is saved, and every few seconds for changes made another way.
    let changed = k
        .saved_at
        .is_some_and(|(at, _)| k.now - at > 0.3 && at > k.msp_written);
    if changed || k.now - k.msp_written > 3. {
        k.msp_written = k.now;
        save_project_files(k);
    }
    if let Some(run) = k.run.as_mut()
        && let Ok(Some(status)) = run.child.try_wait()
    {
        output::follow(k);
        let run = k.run.take().expect("run");
        let lines = run.lines.clone();
        k.last_log = lines.clone();
        if status.success() || k.now - run.started < 0.5 {
            toast(k, "The game closed.", None);
        } else {
            output::say(k, Level::Error, From::Game, "The game closed unexpectedly.");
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
                fix: Some(("Show the Output".into(), Ui::Panel(Panel::Output))),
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

/// The open projects written into their `.msp` files where they changed.
pub fn save_project_files(k: &mut Kit) {
    let mut folders = k.open.clone();
    folders.extend(super::current_project(k));
    folders.sort();
    folders.dedup();
    for folder in folders {
        if let Err(why) = super::project_file::save_if_changed(&folder) {
            k.said = format!("The project file could not be written: {why}");
        }
    }
}

/// What a system file dialog answered.
fn chosen_file(k: &mut Kit, purpose: Ui, path: PathBuf) {
    match purpose {
        Ui::SetupBrowse => setup::chosen(k, path),
        Ui::SetupProjectsBrowse => setup::folder_chosen(k, false, path),
        Ui::SetupExportsBrowse => setup::folder_chosen(k, true, path),
        Ui::ProjectsFolderBrowse => {
            use_projects_folder(k, path);
            let _ = k.store.save(&k.state_dir);
            toast(k, "Projects are saved in the new folder now.", None);
        }
        Ui::ExportsFolderBrowse => {
            k.store.exports_dir = Some(path);
            let _ = k.store.save(&k.state_dir);
            toast(k, "Exports go to the new folder now.", None);
        }
        Ui::OpenProjectBrowse => {
            if super::project_file::is_msp(&path) || path.join("mod.json").is_file() {
                open_project(k, path);
            } else {
                fail(
                    k,
                    "That is not a project.",
                    format!(
                        "{} is not a Mythril Studio project. Choose a .msp file.",
                        path.display()
                    ),
                    Some(("Choose again".into(), Ui::OpenProjectBrowse)),
                );
            }
        }
        Ui::FlowOpen(file) => super::flow::chosen_file(k, &file, &path),
        Ui::ImportModelFor(file) => super::flow::import_model(k, &file, &path),
        Ui::ImportAnimationFor(file) => super::flow::import_animation(k, &file, &path),
        Ui::ImportLookFor(file) => super::flow::import_look(k, &file, &path),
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

pub fn close_overlay(k: &mut Kit) {
    if k.chooser.is_some() {
        k.chooser = None;
    } else if k.pick.is_some() {
        k.pick = None;
    } else if k.error.is_some() {
        k.error = None;
    } else if k.new_ability.is_some() {
        k.new_ability = None;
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

pub fn choice(label: impl Into<String>, detail: impl Into<String>, icon: Icon, act: Ui) -> Choice {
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
        choice(
            "Projects",
            "Open a project",
            Icon::Folder,
            Ui::Go(Place::Projects),
        ),
        choice("Editor", "Go to", Icon::Studio, Ui::Go(Place::Studio)),
        choice(
            "Package & export",
            "Go to",
            Icon::Export,
            Ui::Go(Place::Share),
        ),
        choice("Settings", "Go to", Icon::Settings, Ui::Go(Place::Settings)),
        choice("Tutorials", "Help", Icon::Play, Ui::Go(Place::Tutorials)),
        choice("Plugins", "Go to", Icon::Box, Ui::Go(Place::Plugins)),
        choice("About", "Help", Icon::Info, Ui::Go(Place::About)),
        choice(
            "Play",
            "Test the project in the game (F5)",
            Icon::Play,
            Ui::Play,
        ),
        choice("Play from the title", "Test", Icon::Play, Ui::PlayTitle),
        choice("Check the project", "Test", Icon::Shield, Ui::CheckProject),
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
            "Asset Explorer",
            "Every model, animation, effect, sound, map of the game",
            Icon::Search,
            Ui::Browse(None),
        ),
        choice(
            "What do you want to make?",
            "Add a thing to the project",
            Icon::Plus,
            Ui::FlowPick,
        ),
        choice(
            "Things in this mod",
            "The project's list",
            Icon::List,
            Ui::FlowList,
        ),
        choice(
            if k.store.classic {
                "Step-by-step flow"
            } else {
                "Classic editor"
            },
            "View",
            Icon::Grid,
            Ui::Classic,
        ),
        choice("Undo", "Editor (Ctrl+Z)", Icon::Undo, Ui::Undo),
        choice("History", "Editor", Icon::History, Ui::History),
        choice(
            "Explorer",
            "Show or hide the panel",
            Icon::List,
            Ui::Panel(Panel::Explorer),
        ),
        choice(
            "Properties",
            "Show or hide the panel",
            Icon::Grid,
            Ui::Panel(Panel::Properties),
        ),
        choice(
            "Output",
            "Show or hide the panel",
            Icon::Log,
            Ui::Panel(Panel::Output),
        ),
        choice("Reset the layout", "View", Icon::Restore, Ui::ResetLayout),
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
            "Open the mods folder",
            "Settings",
            Icon::Folder,
            Ui::OpenModsFolder,
        ),
    ];
    for make in super::flow::ALL {
        all.push(choice(
            format!("Make: {}", make.title()),
            make.one(),
            make.icon(),
            Ui::FlowNew(make),
        ));
    }
    for p in &k.projects {
        all.push(choice(
            p.name.clone(),
            "Project",
            Icon::Box,
            Ui::ProjOpen(p.folder.clone()),
        ));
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

pub fn open_chooser(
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
        menu: None,
    });
}

/// The menu bar's menus: their words and where each opens.
pub const MENUS: [&str; 4] = ["File", "Edit", "View", "Help"];

/// A menu's left edge on the menu bar.
pub fn menu_x(i: u8) -> f32 {
    8. + f32::from(i) * 52.
}

/// One of the menu bar's menus, as a drop-down under its word.
fn open_menu(k: &mut Kit, i: u8) {
    use super::builder::Do;
    let builder = super::builder::active(k);
    let has = super::current_project(k).is_some();
    let history = super::HISTORY.lock().map(|h| h.len()).unwrap_or(0);
    let on = |b: bool| if b { "On" } else { "" };
    let mut c: Vec<Choice> = Vec::new();
    let mut add = |label: &str, detail: &str, icon: Icon, act: Ui| {
        c.push(choice(label, detail, icon, act));
    };
    match i {
        0 => {
            add(
                "New Project",
                "Ctrl+N",
                Icon::Plus,
                Ui::Use(Template::Blank),
            );
            add(
                "Open Project...",
                "Ctrl+O",
                Icon::Folder,
                Ui::OpenProjectBrowse,
            );
            add("Recent Projects", "", Icon::History, Ui::Recent);
            add("All Projects", "", Icon::Grid, Ui::Go(Place::Projects));
            add("Home", "", Icon::Home, Ui::Go(Place::Home));
            if has {
                add("Save", "Ctrl+S", Icon::Check, Ui::Build(Do::Save));
                if let Some(folder) = super::current_project(k) {
                    let at = super::project_file::file_of(&folder)
                        .and_then(|f| f.parent().map(Path::to_path_buf))
                        .unwrap_or(folder);
                    add(
                        "Show Project File",
                        "",
                        Icon::Box,
                        Ui::Kit(Act::OpenFolder(at)),
                    );
                }
                add("Publish / Export", "", Icon::Export, Ui::Go(Place::Share));
            }
            add("Settings", "", Icon::Settings, Ui::Go(Place::Settings));
            add("Exit", "Alt+F4", Icon::Close, Ui::Quit);
        }
        1 => {
            if history > 0 {
                add("Undo", "Ctrl+Z", Icon::Undo, Ui::Undo);
            }
            if !k.redo.is_empty() {
                add("Redo", "Ctrl+Y", Icon::Redo, Ui::Redo);
            }
            add("History", "", Icon::History, Ui::History);
            if builder {
                add("Cut", "Ctrl+X", Icon::Copy, Ui::Build(Do::Cut));
                add("Copy", "Ctrl+C", Icon::Copy, Ui::Build(Do::Copy));
                add("Paste", "Ctrl+V", Icon::Copy, Ui::Build(Do::Paste));
                add("Duplicate", "Ctrl+D", Icon::Copy, Ui::Build(Do::Duplicate));
                add("Delete", "Del", Icon::Cross, Ui::Build(Do::DeleteChosen));
                add(
                    "Select All",
                    "Ctrl+A",
                    Icon::Check,
                    Ui::Build(Do::SelectAll),
                );
            }
            if has {
                add("Add...", "", Icon::Plus, Ui::AddMenu);
            }
            add("Search the Studio", "Ctrl+K", Icon::Search, Ui::Palette);
        }
        2 => {
            let st = &k.store;
            add(
                "Sidebar",
                on(!st.sidebar_hidden),
                Icon::List,
                Ui::ToggleSidebar,
            );
            add(
                "Explorer",
                on(st.show_explorer),
                Icon::List,
                Ui::Panel(Panel::Explorer),
            );
            add(
                "Properties",
                on(st.show_properties),
                Icon::Grid,
                Ui::Panel(Panel::Properties),
            );
            add(
                "Output",
                on(st.show_output),
                Icon::Log,
                Ui::Panel(Panel::Output),
            );
            add("Reset Layout", "", Icon::Restore, Ui::ResetLayout);
            if has {
                add("Test Room", "", Icon::Map, Ui::FlowList);
                add("Things", "", Icon::List, Ui::Things);
            }
            add("Game Assets", "", Icon::Search, Ui::Browse(None));
            add("Classic Editor", on(st.classic), Icon::Studio, Ui::Classic);
            add(
                "Sound While Scrubbing",
                on(st.scrub_sound),
                Icon::Audio,
                Ui::ToggleScrubSound,
            );
            let fps = match st.view_fps {
                0 => format!("Display ({} Hz)", super::display_hz()),
                n => format!("{n} fps"),
            };
            add("3D View Frame Rate", &fps, Icon::Eye, Ui::ViewFpsMenu);
            add("Larger Text", "", Icon::Up, Ui::TextSize(10));
            add("Smaller Text", "", Icon::Down, Ui::TextSize(-10));
            let reduced = st.motion == workshop::Motion::Reduced;
            add(
                "Less Motion",
                on(reduced),
                Icon::Eye,
                Ui::Motion(if reduced {
                    workshop::Motion::System
                } else {
                    workshop::Motion::Reduced
                }),
            );
            add("Raw Data", on(k.raw), Icon::Code, Ui::Raw(!k.raw));
        }
        _ => {
            if builder {
                add("Keys", "", Icon::Info, Ui::Build(Do::Keys));
            }
            add("Tutorials", "", Icon::Play, Ui::Go(Place::Tutorials));
            add("Documentation", "", Icon::Text, Ui::Docs);
            add("Community", "", Icon::Info, Ui::Community);
            add("Plugins", "", Icon::Box, Ui::Go(Place::Plugins));
            add("About Mythril Studio", "", Icon::Info, Ui::Go(Place::About));
        }
    }
    let title = MENUS.get(usize::from(i)).copied().unwrap_or("Menu");
    open_chooser(k, title, c, false, Some([menu_x(i), super::TABS_H]));
    if let Some(ch) = k.chooser.as_mut() {
        ch.menu = Some(i);
    }
}

/// Starts typing into one of the Studio's fields, with what it holds.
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
        Field::AssetSearch => (k.asset_filter.clone(), 40),
        Field::BuilderSearch => (k.builder.search.clone(), 40),
        Field::ExplorerFilter => (k.explorer_filter.clone(), 40),
        Field::PropsFilter => (k.props_filter.clone(), 40),
        Field::OutputFilter => (k.output.filter.clone(), 60),
        Field::ProjectRename => (
            k.renaming
                .as_deref()
                .map(pages::mod_name)
                .unwrap_or_default(),
            48,
        ),
        Field::ShareTitle => (text("name"), 48),
        Field::ShareDescription => (text("description"), 600),
        Field::ShareVersion => (text("version"), 16),
        Field::ShareAuthor => (text("author"), 40),
        Field::ShareTag | Field::ShareDependency | Field::ProjectName => (String::new(), 40),
        Field::ShareChangelog => (String::new(), 120),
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
        Field::ExplorerFilter => {
            k.explorer_filter = text;
            k.tree_scroll = 0;
            super::refresh(k);
        }
        Field::PropsFilter => {
            k.props_filter = text;
            k.scroll = 0;
        }
        Field::OutputFilter => {
            k.output.filter = text;
            k.output.back = 0;
        }
        Field::AssetSearch => {
            k.asset_filter = text;
            k.asset_cursor = 0;
            k.asset_scroll = 0;
        }
        Field::BuilderSearch => {
            k.builder.search = text;
            k.builder.palette_scroll = 0.;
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
    reload_projects(k);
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

/// Enter in one of the Studio's fields.
pub fn typed_field(k: &mut Kit, field: Field, text: String) {
    let text = text.trim().to_owned();
    let project = k.share_project.clone();
    match field {
        Field::AssetSearch => k.asset_filter = text,
        Field::BuilderSearch => k.builder.search = text,
        Field::ExplorerFilter | Field::PropsFilter | Field::OutputFilter => {
            live_field(k, field);
        }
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
                reload_projects(k);
            }
        }
        Field::ProjectRename => {
            if let Some(folder) = k.renaming.take()
                && !text.is_empty()
            {
                super::remember(&folder.join("mod.json"));
                match workshop::rename(&folder, &text) {
                    Ok(()) => {
                        reload_projects(k);
                        super::refresh(k);
                        toast(k, format!("Renamed to \"{text}\"."), Some(Undo::Studio));
                    }
                    Err(e) => fail(k, "The project could not be renamed.", e, None),
                }
            }
        }
        Field::ProjectName => {
            if !text.is_empty() {
                new_project(k, &text, Template::Blank);
            }
        }
    }
}

/// A new project, named at once and saved, from a template; it opens in
/// the Studio.
fn new_project(k: &mut Kit, name: &str, template: Template) {
    // A project file in the projects folder, worked on in its copy.
    let (folder, file) = if super::project_file::ready() {
        let file = super::project_file::free_file(&k.mods_dir, name);
        match super::project_file::work_of(&file) {
            Some(work) => {
                let _ = std::fs::remove_dir_all(&work);
                (work, Some(file))
            }
            None => (workshop::free_folder(&k.mods_dir, name), None),
        }
    } else {
        (workshop::free_folder(&k.mods_dir, name), None)
    };
    super::remember(&folder.join("mod.json"));
    if let Err(why) = kit::new(&folder, Some(name)) {
        fail(k, "The project could not be made.", why, None);
        return;
    }
    // The command's example attack is for a mod made by hand; a project of
    // the Studio starts with only what is chosen for it.
    let _ = std::fs::remove_file(folder.join("create/attacks/example-attack.json"));
    if let Some(file) = &file
        && let Err(why) = super::project_file::adopt(&folder, file)
    {
        fail(k, "The project file could not be written.", why, None);
        return;
    }
    k.place = Place::Studio;
    k.tool = Tool::Project;
    k.store.opened(file.as_deref().unwrap_or(&folder));
    if !k.open.contains(&folder) {
        k.open.push(folder.clone());
    }
    select(k, Sel::Mod(folder.clone()));
    match template {
        Template::Attack => super::flow::create(k, super::flow::Make::Ability),
        Template::Spell => super::flow::create(k, super::flow::Make::Magic),
        Template::Keyblade if !k.game.tables.items.is_empty() => {
            super::flow::create(k, super::flow::Make::Keyblade)
        }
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
        // A blank project opens in its test room.
        Template::Blank => {}
    }
    reload_projects(k);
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
    // A part the game cannot take is fixed before it is shared.
    if let Some((file, problem)) = kit::check(&folder).problems.first() {
        let why = super::builder::plain_in(&folder, file, problem);
        fail(
            k,
            "Not ready to export yet.",
            why,
            Some(("Show it in the Studio".into(), Ui::Go(Place::Studio))),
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
    let out = exports_dir(k);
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
                    .join(workshop::DELETED)
                    .join(workshop::now_secs().to_string());
                let file = super::project_file::file_of(&folder);
                std::fs::create_dir_all(&aside)
                    .and_then(|()| {
                        std::fs::rename(&folder, aside.join(folder.file_name().unwrap_or_default()))
                    })
                    .and_then(|()| match &file {
                        Some(f) => {
                            std::fs::rename(f, aside.join(f.file_name().unwrap_or_default()))
                        }
                        None => Ok(()),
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
    reload_projects(k);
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
    reload_projects(k);
}

/// One line of the Add menu's Items list: its name and line, the kind of
/// thing it is made as, and the game's item it starts from.
type AddItem = (
    &'static str,
    &'static str,
    super::flow::Make,
    super::flow::ItemStart,
);

/// The Items list: a new item of each kind the game has to use or wear,
/// each started from one of the game's own.
pub const ADD_ITEMS: [AddItem; 6] = {
    use super::flow::{ItemStart, Make};
    const fn start(kind: u8, like: &'static str, title: &'static str) -> ItemStart {
        ItemStart { kind, like, title }
    }
    [
        (
            "Field item",
            "Potions, Ethers",
            Make::Item,
            start(0, "Potion", "New Item"),
        ),
        (
            "Keyblade",
            "For Sora",
            Make::Keyblade,
            start(2, "Kingdom Key", "New Keyblade"),
        ),
        (
            "Staff",
            "For Donald",
            Make::Item,
            start(3, "Mage´s Staff", "New Staff"),
        ),
        (
            "Shield",
            "For Goofy",
            Make::Item,
            start(4, "Knight´s Shield", "New Shield"),
        ),
        (
            "Armor",
            "Defense",
            Make::Item,
            start(14, "Elven Bandanna", "New Armor"),
        ),
        (
            "Accessory",
            "AP and power",
            Make::Item,
            start(15, "Ability Ring", "New Accessory"),
        ),
    ]
};

/// Where a menu opened from the top bar goes: under the mouse.
fn menu_at(k: &Kit) -> Option<[f32; 2]> {
    k.mouse
        .at
        .map(|at| [(at[0] - 24.).max(8.), super::TOP_H - 6.])
}

/// The top bar's Add: everything that can be made (for now items,
/// abilities and magic).
fn add_menu(k: &mut Kit) {
    use super::flow::Make;
    if super::current_project(k).is_none() {
        fail(
            k,
            "There is no project to add to.",
            "Create a blank project or open one first.",
            Some(("Create blank project".into(), Ui::Use(Template::Blank))),
        );
        return;
    }
    let choices = vec![
        choice("Items", "Gear, potions", Make::Item.icon(), Ui::AddItems),
        choice(
            "Abilities",
            "A move for Sora",
            Make::Ability.icon(),
            Ui::FlowNew(Make::Ability),
        ),
        choice(
            "Magic",
            "A new spell",
            Make::Magic.icon(),
            Ui::FlowNew(Make::Magic),
        ),
    ];
    let at = menu_at(k);
    open_chooser(k, "Add", choices, false, at);
}

/// Where exported projects go: the folder chosen, else `exported` in the
/// projects folder.
pub fn exports_dir(k: &Kit) -> PathBuf {
    k.store
        .exports_dir
        .clone()
        .unwrap_or_else(|| k.mods_dir.join(crate::mods::EXPORTED))
}

/// Projects are made in and listed from `folder` from now on (kept in the
/// Studio's settings; the caller saves them).
pub fn use_projects_folder(k: &mut Kit, folder: PathBuf) {
    let _ = std::fs::create_dir_all(&folder);
    k.store.projects_dir = (folder != crate::mods::mods_dir()).then(|| folder.clone());
    k.mods_dir = folder;
    reload_projects(k);
    super::refresh(k);
}

/// The templates New Project offers.
fn new_project_menu(k: &mut Kit) {
    let choices = vec![
        choice(
            "Blank project",
            "Start from nothing",
            Icon::Plus,
            Ui::Use(Template::Blank),
        ),
        choice(
            "Attack",
            "A new move for Sora",
            Icon::Attack,
            Ui::Use(Template::Attack),
        ),
        choice(
            "Spell",
            "A new entry of the Magic menu",
            Icon::Spell,
            Ui::Use(Template::Spell),
        ),
        choice(
            "Keyblade tweak",
            "Numbers, ability, name",
            Icon::Keyblade,
            Ui::Use(Template::Keyblade),
        ),
        choice(
            "Menu text",
            "New words anywhere",
            Icon::Text,
            Ui::Use(Template::Text),
        ),
    ];
    open_chooser(k, "New Project", choices, false, None);
}

/// Opens a project in the editor.
fn open_project(k: &mut Kit, folder: PathBuf) {
    // A project file opens as its copy; a folder made before project files
    // gets its file beside it first.
    let folder = if super::project_file::ready() {
        let file = if super::project_file::is_msp(&folder) {
            Ok(folder.clone())
        } else if super::project_file::file_of(&folder).is_some() {
            Err(folder.clone())
        } else if folder.join("mod.json").is_file() {
            super::project_file::convert(&folder).map_err(|_| folder.clone())
        } else {
            Err(folder.clone())
        };
        match file.map(|f| super::project_file::unpack(&f)) {
            Ok(Ok(work)) => work,
            Ok(Err(why)) => {
                fail(k, "That project could not be opened.", why, None);
                return;
            }
            Err(folder) => folder,
        }
    } else {
        folder
    };
    if !folder.join("mod.json").is_file() {
        reload_projects(k);
        fail(
            k,
            "That project is not there any more.",
            folder.display().to_string(),
            None,
        );
        return;
    }
    if !k.open.contains(&folder) {
        k.open.push(folder.clone());
    }
    k.tool = Tool::Project;
    k.place = Place::Studio;
    let key = super::project_file::file_of(&folder).unwrap_or_else(|| folder.clone());
    if k.store.opened(&key) {
        k.recent = workshop::recent(&k.store.recent, &k.projects);
        let _ = k.store.save(&k.state_dir);
    }
    select(k, Sel::Mod(folder));
}

/// Opens a page or file in the system's own program.
fn open_link(what: &str) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let _ = std::process::Command::new("cmd")
            .args(["/C", "start", "", what])
            .creation_flags(0x0800_0000)
            .spawn();
    }
    #[cfg(not(windows))]
    {
        let _ = std::process::Command::new("xdg-open").arg(what).spawn();
    }
}

/// The Studio's documentation: docs/creator-kit.md beside the program or
/// in the checkout it was built in; the project's page where none is
/// found.
fn docs_file() -> Option<PathBuf> {
    let starts = [
        std::env::current_exe().ok(),
        std::env::current_dir().ok().map(|d| d.join("x")),
    ];
    starts.into_iter().flatten().find_map(|start| {
        start
            .ancestors()
            .skip(1)
            .take(5)
            .map(|up| up.join("docs").join("creator-kit.md"))
            .find(|f| f.is_file())
    })
}

/// Does what a click, Enter or a palette choice asked.
pub fn run(k: &mut Kit, ui: Ui) {
    match ui {
        Ui::Go(place) => {
            k.chooser = None;
            k.history_open = false;
            if matches!(place, Place::Projects | Place::Home) {
                reload_projects(k);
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
        Ui::Tab(tab) => k.ribbon = tab,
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
            match super::current_project(k) {
                Some(folder) => super::test_in_game(k, &folder),
                None => fail(
                    k,
                    "There is no project to play.",
                    "Play tests the open project in the game. Make or open a project first.",
                    Some(("New Project".into(), Ui::NewProject)),
                ),
            }
        }
        Ui::PlayTitle => {
            if k.run.is_none()
                && let Some(folder) = super::current_project(k)
            {
                play_title(k, &folder);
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
                        if !super::builder::stop_at(k, folder, file, problem) {
                            let why = super::builder::plain_in(folder, file, problem);
                            fail(k, "The project cannot be played yet.", why, None);
                        }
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
            open_chooser(k, "Search the Studio", choices, true, None);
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
        Ui::SetupNext => setup::next(k),
        Ui::SetupBack => k.setup.step = k.setup.step.saturating_sub(1),
        Ui::SetupSkipCheck => k.setup.step = 1,
        Ui::SetupProjectsBrowse | Ui::ProjectsFolderBrowse => {
            let start = if ui == Ui::SetupProjectsBrowse {
                k.setup.projects.clone()
            } else {
                k.mods_dir.clone()
            };
            k.dialog = Some((
                ui,
                crate::launcher::folder_dialog::open(
                    "Choose where projects are saved",
                    Some(&start),
                ),
            ));
        }
        Ui::SetupExportsBrowse | Ui::ExportsFolderBrowse => {
            let start = if ui == Ui::SetupExportsBrowse {
                k.setup.exports.clone()
            } else {
                exports_dir(k)
            };
            let start = if start.is_dir() {
                start
            } else {
                k.mods_dir.clone()
            };
            k.dialog = Some((
                ui,
                crate::launcher::folder_dialog::open(
                    "Choose where exported projects go",
                    Some(&start),
                ),
            ));
        }
        Ui::OpenProjectBrowse => {
            let start = k.mods_dir.clone();
            k.dialog = Some((
                Ui::OpenProjectBrowse,
                crate::launcher::folder_dialog::open_file_named(
                    "Open a project",
                    Some(&start),
                    "Mythril Studio project",
                    &[super::project_file::EXT],
                ),
            ));
        }
        Ui::RoomSelect(who) => {
            k.room.selected = (k.room.selected != Some(who)).then_some(who);
        }
        Ui::RoomParty(member) => super::room_view::toggle(k, member),
        Ui::AddMenu => add_menu(k),
        Ui::AddItems => {
            let back = choice("Back", "All kinds", Icon::Undo, Ui::AddMenu);
            let mut choices: Vec<Choice> = ADD_ITEMS
                .iter()
                .enumerate()
                .map(|(i, (name, line, make, _))| choice(*name, *line, make.icon(), Ui::AddItem(i)))
                .collect();
            choices.push(back);
            let at = k.chooser.as_ref().and_then(|c| c.at).or_else(|| menu_at(k));
            open_chooser(k, "Add an item", choices, false, at);
        }
        Ui::AddItem(i) => {
            if let Some((_, _, make, start)) = ADD_ITEMS.get(i).copied() {
                k.chooser = None;
                k.place = Place::Studio;
                k.tool = Tool::Project;
                super::flow::create_like(k, make, Some(start));
            }
        }
        Ui::Menu(i) => {
            let same = k.chooser.as_ref().and_then(|c| c.menu) == Some(i);
            k.chooser = None;
            if !same {
                open_menu(k, i);
            }
        }
        Ui::ToggleSidebar => {
            k.store.sidebar_hidden = !k.store.sidebar_hidden;
            super::sizes::set(&k.store);
            let _ = k.store.save(&k.state_dir);
        }
        Ui::ToggleScrubSound => {
            k.store.scrub_sound = !k.store.scrub_sound;
            let _ = k.store.save(&k.state_dir);
            toast(
                k,
                if k.store.scrub_sound {
                    "Sounds play while the timeline is scrubbed."
                } else {
                    "Scrubbing is quiet."
                },
                None,
            );
        }
        Ui::ViewFps(fps) => {
            k.store.view_fps = fps;
            let _ = k.store.save(&k.state_dir);
        }
        Ui::ViewFpsMenu => {
            let hz = super::display_hz();
            let mut c = vec![choice(
                "Match the display",
                format!("{hz} Hz"),
                Icon::Eye,
                Ui::ViewFps(0),
            )];
            for fps in [30, 60, 120, 144, 165, 240] {
                c.push(choice(
                    format!("{fps} fps"),
                    "",
                    Icon::Eye,
                    Ui::ViewFps(fps),
                ));
            }
            open_chooser(
                k,
                "3D view frame rate",
                c,
                false,
                Some([menu_x(2), super::TABS_H]),
            );
            if let Some(ch) = k.chooser.as_mut() {
                ch.menu = Some(2);
            }
        }
        Ui::RoomPanel => k.room.panel_hidden = !k.room.panel_hidden,
        Ui::Quit => k.quit = true,
        Ui::Things => {
            k.flow = None;
            k.picker = false;
            k.things_open = true;
            k.place = Place::Studio;
            k.tool = Tool::Project;
        }
        Ui::Resume => {
            if let Some(folder) = k
                .store
                .last_project
                .clone()
                .filter(|p| p.join("mod.json").is_file())
            {
                open_project(k, folder);
            }
        }
        Ui::NewProject => new_project_menu(k),
        Ui::Recent => {
            reload_projects(k);
            let choices: Vec<Choice> = k
                .recent
                .iter()
                .take(8)
                .map(|p| {
                    choice(
                        p.name.clone(),
                        p.edited.map(workshop::ago).unwrap_or_default(),
                        Icon::Box,
                        Ui::ProjOpen(p.folder.clone()),
                    )
                })
                .collect();
            if choices.is_empty() {
                toast(k, "No projects yet: New Project starts one.", None);
            } else {
                open_chooser(
                    k,
                    "Recent Projects",
                    choices,
                    false,
                    Some([super::side_w() + 4., 260.]),
                );
            }
        }
        Ui::Use(template) => {
            if template == Template::Blank {
                start_field(k, Field::ProjectName);
            } else {
                new_project(k, template_name(template), template);
            }
        }
        Ui::Docs => match docs_file() {
            Some(file) => open_link(&file.display().to_string()),
            None => open_link(super::home::COMMUNITY),
        },
        Ui::Community => open_link(super::home::COMMUNITY),
        Ui::Tutorial(i) => {
            k.tutorial = i;
            k.place = Place::Tutorials;
        }
        Ui::ProjOpen(folder) => open_project(k, folder),
        Ui::ProjDuplicate(folder) => {
            let Some(p) = k.projects.iter().find(|p| p.folder == folder).cloned() else {
                return;
            };
            match workshop::duplicate(&k.mods_dir, &p) {
                Ok(to) => {
                    reload_projects(k);
                    toast(
                        k,
                        format!("Made \"{} copy\" in {}.", p.name, pages::stem(&to)),
                        None,
                    );
                }
                Err(e) => fail(k, "The project could not be copied.", e, None),
            }
        }
        Ui::ProjRename(folder) => {
            k.renaming = Some(folder);
            start_field(k, Field::ProjectRename);
        }
        Ui::ProjDelete(folder) => {
            let name = pages::mod_name(&folder);
            k.error = Some(ErrorCard {
                what: format!("Delete \"{name}\"?"),
                why: format!(
                    "Its project file leaves the projects folder and is kept in {} there, so it can be brought back by hand. Exported .kh2mod files stay.",
                    workshop::DELETED
                ),
                fix: Some(("Delete".into(), Ui::ProjDeleteYes(folder))),
                details: String::new(),
            });
        }
        Ui::ProjDeleteYes(folder) => {
            let name = pages::mod_name(&folder);
            match workshop::delete(&k.mods_dir, &folder) {
                Ok(_) => {
                    if super::mod_of(&k.sel).as_ref() == Some(&folder) {
                        k.sel = Sel::None;
                    }
                    if k.store.last_project.as_ref() == Some(&folder) {
                        k.store.last_project = None;
                    }
                    k.open.retain(|f| *f != folder);
                    reload_projects(k);
                    super::refresh(k);
                    toast(k, format!("Deleted \"{name}\"."), None);
                }
                Err(e) => fail(k, "The project could not be deleted.", e, None),
            }
        }
        Ui::Tool(tool) => {
            k.tool = tool;
            k.place = Place::Studio;
            k.error = None;
        }
        Ui::StudioNew => {
            let mut choices = Vec::new();
            if let Some(folder) = super::current_project(k) {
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
        Ui::Raw(raw) => {
            k.raw = raw;
            if raw && !k.store.advanced {
                k.store.advanced = true;
                let _ = k.store.save(&k.state_dir);
            }
        }
        Ui::Kit(a) => {
            k.place = Place::Studio;
            k.tool = Tool::Project;
            super::act(k, a);
        }
        Ui::Select(sel) => {
            k.place = Place::Studio;
            k.tool = Tool::Project;
            let file = super::recipe_of(&sel).map(|(f, _)| f.to_path_buf());
            match file.and_then(|f| super::flow::make_of(&f).map(|m| (m, f))) {
                Some((make, file)) if !k.store.classic => super::flow::open(k, make, file, 0),
                _ => select(k, sel),
            }
        }
        Ui::Duplicate => {
            let Some((file, kind)) =
                super::recipe_of(&k.sel).map(|(f, kind)| (f.to_path_buf(), kind))
            else {
                return;
            };
            let mut v = pages::load(&file);
            let name = v
                .get("name")
                .and_then(serde_json::Value::as_str)
                .map_or_else(|| pages::stem(&file), str::to_owned);
            if let Some(map) = v.as_object_mut() {
                map.insert("name".into(), json!(format!("{name} copy")));
            }
            let folder = pages::mod_of(&file);
            super::act(k, Act::Choose(super::Target::Create(folder, kind), v));
            toast(k, format!("Made a copy of {name}."), Some(Undo::Studio));
        }
        Ui::DeleteSel => {
            if let Some((file, _)) =
                super::recipe_of(&k.sel).map(|(f, kind)| (f.to_path_buf(), kind))
            {
                k.armed = Some(file.clone());
                super::act(k, Act::DeleteFile(file));
                toast(k, "Deleted. Undo brings it back.", Some(Undo::Studio));
            }
        }
        Ui::CheckProject => {
            let Some(folder) = super::current_project(k) else {
                return;
            };
            let found = kit::check(&folder);
            let name = pages::mod_name(&folder);
            if found.problems.is_empty() {
                output::say(
                    k,
                    Level::Good,
                    From::Check,
                    format!("{name}: every part reads right."),
                );
            } else {
                for (file, problem) in &found.problems {
                    let line = super::builder::plain_in(&folder, file, problem);
                    output::say(k, Level::Warn, From::Check, format!("{name}: {line}"));
                }
                if let Some((file, problem)) = found.problems.first() {
                    super::builder::stop_at(k, &folder, file, problem);
                }
            }
            if !k.store.show_output {
                k.store.show_output = true;
                let _ = k.store.save(&k.state_dir);
            }
        }
        Ui::AssetPick(i) => k.asset_cursor = i,
        Ui::AssetUse(i) => super::tools::use_asset(k, i),
        Ui::AssetPlay(i) => super::tools::play(k, i),
        Ui::AssetKind(kind) => {
            k.asset_kind = kind;
            k.asset_cursor = 0;
            k.asset_scroll = 0;
        }
        Ui::Browse(kind) => {
            k.asset_kind = kind;
            k.asset_cursor = 0;
            k.asset_scroll = 0;
            k.tool = Tool::Assets;
            k.place = Place::Studio;
            k.chooser = None;
        }
        Ui::ExplorerOpen(folder) => {
            match folder {
                Some(f) => {
                    if k.open.contains(&f) {
                        k.open.retain(|x| *x != f);
                    } else {
                        k.open.push(f);
                    }
                }
                None => k.assets_open = !k.assets_open,
            }
            super::refresh(k);
        }
        Ui::Panel(panel) => {
            let s = &mut k.store;
            match panel {
                Panel::Explorer => s.show_explorer = !s.show_explorer,
                Panel::Properties => s.show_properties = !s.show_properties,
                Panel::Output => s.show_output = !s.show_output,
            }
            let _ = k.store.save(&k.state_dir);
            super::refresh(k);
        }
        Ui::ResetLayout => {
            k.store.reset_layout();
            let _ = k.store.save(&k.state_dir);
            super::refresh(k);
        }
        Ui::OutLevelMenu => output::level_menu(k),
        Ui::OutFromMenu => output::from_menu(k),
        Ui::OutLevel(level) => {
            k.output.level = level;
            k.output.back = 0;
        }
        Ui::OutFrom(from) => {
            k.output.from = from;
            k.output.back = 0;
        }
        Ui::OutClear => {
            k.output.lines.clear();
            k.output.back = 0;
        }
        Ui::OutCopy => {
            let text = output::text(k);
            if copy_text(&text) {
                toast(k, "The Output's lines are copied.", None);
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
                toast(k, "Make a project first: New Project.", None);
            } else {
                open_chooser(k, "Which project to export?", choices, true, None);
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
            k.setup = setup::start(&k.store, &k.mods_dir);
            k.place = Place::Setup;
            k.error = None;
        }
        Ui::ToastUndo => {
            let undo = k.toast.take().and_then(|t| t.undo);
            if let Some(Undo::Studio) = undo {
                undo_studio(k);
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
        Ui::Build(d) => super::builder::run(k, d),
        Ui::PreviewPlay => {
            k.preview.playing = !k.preview.playing;
        }
        Ui::ImportModelFor(_) | Ui::ImportAnimationFor(_) | Ui::ImportLookFor(_) => {}
        Ui::DropImport(path, make) => super::carry::import_as(k, path, make),
        Ui::FlowPick => {
            k.flow = None;
            k.picker = true;
            k.place = Place::Studio;
            k.tool = Tool::Project;
            if let Some(folder) = super::current_project(k) {
                select(k, Sel::Mod(folder));
            }
            k.picker = true;
        }
        // A new ability starts with its question: ground, air, finisher.
        Ui::FlowNew(super::flow::Make::Ability) if super::current_project(k).is_some() => {
            k.chooser = None;
            k.new_ability = Some(super::NewAbility {
                ground: true,
                air: false,
                finisher: false,
            });
        }
        Ui::FlowNew(make) => {
            k.place = Place::Studio;
            k.tool = Tool::Project;
            super::flow::create(k, make);
        }
        Ui::AbilityKind(which) => {
            if let Some(a) = k.new_ability.as_mut() {
                match which {
                    0 => a.ground = !a.ground,
                    1 => a.air = !a.air,
                    _ => a.finisher = !a.finisher,
                }
            }
        }
        Ui::AbilityCreate => {
            if let Some(a) = k.new_ability.take().filter(|a| a.ground || a.air) {
                k.place = Place::Studio;
                k.tool = Tool::Project;
                super::flow::create(k, super::flow::Make::Ability);
                super::builder::shape_new(k, a);
            }
        }
        Ui::FlowOpen(file) => match super::flow::make_of(&file) {
            Some(make) => super::flow::open(k, make, file, 0),
            None => fail(
                k,
                "That is not a thing the Studio knows.",
                file.display().to_string(),
                None,
            ),
        },
        Ui::FlowStep(step) => super::flow::go(k, step),
        Ui::FlowMore => {
            if let Some(f) = k.flow.as_mut() {
                f.more = !f.more;
            }
            super::refresh(k);
        }
        Ui::FlowList => super::flow::leave(k),
        Ui::Row(i) => {
            if k.rows.get(i).is_some_and(|r| r.kind != super::Kind::Head) {
                k.cursor = i;
                super::decide(k);
            }
        }
        Ui::RowStep(i, by) => {
            if k.rows.get(i).is_some() {
                k.cursor = i;
                super::step(k, by);
            }
        }
        Ui::Classic => {
            // The classic editor needs its panels; the flow does without.
            let classic = !k.store.classic;
            k.store.classic = classic;
            k.store.show_explorer = classic;
            k.store.show_properties = classic;
            let _ = k.store.save(&k.state_dir);
            super::refresh(k);
        }
    }
}

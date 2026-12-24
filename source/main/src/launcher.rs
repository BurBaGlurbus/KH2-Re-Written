//! The launcher window `kh2fm` opens without arguments: pick the game
//! folder (found in Steam's libraries, chosen in File Explorer's folder
//! picker, or dropped on the window), check it against the supported build,
//! then start the game. The choice is remembered, so later launches start
//! the game at once.
//!
//! The first launch opens on a quick start: the game folder, then whether
//! to preload every asset (`crate::preload`). Holding Shift while the game
//! starts opens the settings instead (game folder, preloading, the update
//! check, the quick start and the controls guide); F1 opens the controls
//! guide. A newer release is offered before the game starts (`update`).
//!
//! The menus are drawn in KINGDOM HEARTS HD 1.5+2.5 ReMIX's own launcher
//! style, its art, font and sounds read from the chosen install
//! (`collection_menu`). Before a folder is chosen there are no game files,
//! so the same layout is drawn from plain shapes and a system font. A
//! developer test runs as a child `kh2fm <program> ...` process; this window
//! waits hidden and comes back when the test closes.
pub(crate) mod collection_menu;
pub mod folder_dialog;
pub mod install;
mod menu_screens;
pub mod paint;
mod test_configs;
pub mod update;

use bevy::app::AppExit;
use bevy::ecs::system::SystemParam;
use bevy::input::mouse::{MouseScrollUnit, MouseWheel};
use bevy::prelude::*;
use bevy::window::{FileDragAndDrop, PrimaryWindow};
use bevy::winit::{UpdateMode, WinitSettings};
use install::{BOSS_FIGHTS, BOSSES, Bound, CheckError, Settings, TESTS};
use paint::{Face, Paint, Rgba, rgba};
use std::collections::VecDeque;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use visual::overlay::Ui2dFrame;

pub use install::{
    data_dir, field_args, field_start, landing_room_config, play_args, save_start, saved_start,
    set_data_dir,
};

// Palette: the plain look's, and the 1.5+2.5 menus' ink.
pub const TEXT: u32 = 0xf2f5fb;
pub const MUTED: u32 = 0x9aa6bd;
pub const FAINT: u32 = 0x8a8474;
pub const ACCENT: u32 = 0x2f63d6;
pub const ACCENT_DEEP: u32 = 0x1c3f99;
pub const GOLD: u32 = 0xe9c45f;
const INK: u32 = 0xe8e2d0;
const INK_DIM: u32 = 0x8a8474;

/// The name the game's runs go by on the loading screen.
const GAME_NAME: &str = "Kingdom Hearts II";

/// Layout in the 1280x720 design space.
const BANNER: [f32; 4] = [0., 34., 560., 40.];
const BANNER_TEXT: f32 = 24.;
const ROW_X: f32 = 96.;
const ROW_TOP: f32 = 120.;
const ROW_W: f32 = 420.;
const ROW_H: f32 = 40.;
const ROW_GAP: f32 = 8.;
const ROW_TEXT: f32 = 20.;
const ROW_BOTTOM: f32 = 600.;
const VALUE_X: f32 = ROW_X + ROW_W + 40.;
const DESCRIPTION_Y: f32 = 622.;
const HINTS_Y: f32 = 684.;
const GUIDE_LIST_TOP: f32 = 540.;
#[derive(Clone, Debug, PartialEq)]
enum Action {
    UseFolder(PathBuf),
    /// Browse into a folder (None: the drive list).
    Browse(Option<PathBuf>),
    Pick,
    Run(usize),
    /// The boss list, and one of its fights.
    Bosses,
    RunBoss(usize),
    /// A developer viewer (index into `Launcher::viewers`).
    View(usize),
    /// Open the controls guide.
    Guide,
    /// Leave the guide.
    CloseGuide,
    /// File Explorer's folder picker (the in-window browser where there is
    /// none).
    PickFolder,
    /// The quick start's answer to "Preload all assets?".
    SetPreload(bool),
    /// The settings' Preload row.
    TogglePreload,
    /// The settings' "Preload nearby rooms" row.
    ToggleNearby,
    /// The settings' "Check for updates" row.
    ToggleUpdates,
    /// Download the newer release and start it.
    Update,
    /// Go on with this version: the offer declined, the download stopped,
    /// or an update that failed.
    SkipUpdate,
    /// A settings row of the phone's own (`visual::touch_settings::rows`):
    /// Touch controls, layout, size, camera speeds. Confirm steps forward.
    TouchRow(usize),
    Settings,
    /// The quick start again, from its first step.
    QuickStart,
    StartGame,
    /// Stop preloading and start the game.
    SkipPreload,
    /// The storage screen's Allow: Android's All files access page.
    AllowStorage,
    /// Leave the storage screen for the usual start.
    ContinueStart,
    /// A code mod's file asked for as the game starts: File Explorer's
    /// picker (the in-window browser where there is none).
    LocateNeed,
    /// Go on without that file.
    SkipNeed,
    /// Settings: choose the file of `Launcher::needs[i]` again.
    ChangeNeed(usize),
    /// Browse for a mod's file (None: the drive list).
    BrowseNeed(Option<PathBuf>),
    /// Remember this file or folder for the mod.
    UseNeed(PathBuf),
    /// Out of the browser, back to the question or Settings.
    NeedBack,
    Quit,
}

/// Where the controls guide goes back to.
#[derive(Clone)]
enum Back {
    Tests(Bound),
    Settings(Bound),
    /// The quick start's or the folder list's first step.
    Pick,
}

#[derive(Clone)]
struct Item {
    label: String,
    detail: Option<String>,
    /// A gold tag on the right ("Steam", "KH2FM here").
    tag: Option<String>,
    action: Option<Action>,
}

impl Item {
    fn new(label: impl Into<String>, action: Action) -> Self {
        Self {
            label: label.into(),
            detail: None,
            tag: None,
            action: Some(action),
        }
    }
    fn detail(mut self, d: impl Into<String>) -> Self {
        self.detail = Some(d.into());
        self
    }
    fn tag(mut self, t: impl Into<String>) -> Self {
        self.tag = Some(t.into());
        self
    }
    fn disabled(mut self) -> Self {
        self.action = None;
        self
    }
}

/// A folder check or scan running on its own thread.
pub struct Job {
    pub folder: PathBuf,
    pub progress: Arc<AtomicU64>,
    pub total: Arc<AtomicU64>,
    pub scanning: Arc<AtomicBool>,
    pub done: Arc<Mutex<Option<Result<Bound, String>>>>,
}

/// A test running as a child process.
pub struct Running {
    pub child: Child,
    pub name: String,
    pub output: Arc<Mutex<VecDeque<String>>>,
    pub window_open: Arc<AtomicBool>,
    pub since_window: Option<f32>,
    pub hidden: bool,
}

enum Screen {
    Boot,
    /// The controls guide, and where it goes back to.
    Guide(Back),
    /// The game folder: the quick start's first step, or "Change game
    /// folder".
    Pick,
    /// The quick start's second step: preload or not.
    Ask(Bound),
    /// As the game starts: a file an enabled code mod needs (another
    /// game's disc or install), located or skipped, one at a time.
    AskNeed(Bound, crate::mods::ModNeed),
    /// Browsing for that file; `true` when opened from Settings.
    BrowseNeed(Option<PathBuf>, Bound, crate::mods::ModNeed, bool),
    Settings(Bound),
    /// A newer release is out: update now or not.
    Update(Bound, update::Release),
    /// Downloading it.
    Updating(update::Download, Bound),
    /// The update did not go in, and why. This version is still in place.
    UpdateFailed(Bound, String),
    /// Reading the game files before the game starts.
    Preloading(crate::preload::Preload, Bound),
    Browse(Option<PathBuf>),
    Check(Job),
    Tests(Bound),
    Bosses(Bound),
    Loading(Running, Bound),
    Problem {
        title: String,
        lines: Vec<String>,
        retry: Option<Bound>,
    },
    /// Where the Android app keeps the game files (`StorageNotice`): the
    /// system's dialog while `up` (the window draws only its background),
    /// else these lines and rows.
    Storage {
        lines: Vec<String>,
        allow: Option<fn()>,
        dialog: Option<StorageDialog>,
        up: bool,
    },
}

/// What the Android app has to say about where it keeps the game files,
/// settings and saves (`crate::app_storage`): shown once, before the
/// launcher's first screen. `allow` opens Android's All files access page.
/// With a `dialog` it asks in the system's own popup, and the lines and rows
/// are the fallback if the popup cannot be shown.
pub struct StorageNotice {
    pub lines: Vec<String>,
    pub allow: Option<fn()>,
    pub dialog: Option<StorageDialog>,
}

/// A system popup: `show(title, message, yes, no)` puts it up and says
/// whether it did; `answer` is 0 while it is up, 1 for `yes`, 2 for `no`.
#[derive(Clone)]
pub struct StorageDialog {
    pub title: String,
    pub message: String,
    pub yes: String,
    pub no: Option<String>,
    pub show: fn(&str, &str, &str, Option<&str>) -> bool,
    pub answer: fn() -> u8,
}

static STORAGE_NOTICE: Mutex<Option<StorageNotice>> = Mutex::new(None);

/// Set before the launcher starts; taken by its first screen.
pub fn set_storage_notice(notice: StorageNotice) {
    if let Ok(mut slot) = STORAGE_NOTICE.lock() {
        *slot = Some(notice);
    }
}

#[derive(Resource)]
struct Launcher {
    dir: PathBuf,
    settings: Settings,
    supported: Option<String>,
    detected: Vec<PathBuf>,
    viewers: Vec<install::Viewer>,
    screen: Screen,
    items: Vec<Item>,
    cursor: usize,
    scroll: usize,
    /// Per-row highlight, eased towards the cursor.
    glow: Vec<f32>,
    entered: f32,
    now: f32,
    fade: f32,
    hover_drop: bool,
    repeat: Option<(i32, f32)>,
    /// The same for left and right.
    repeat_x: Option<(i32, f32)>,
    /// The quiet check of the folder found or remembered, before the quick
    /// start's first step (so that step has the install's own menus).
    probe: Option<Probe>,
    /// `scripted_press`: presses made and when the last was.
    presses: usize,
    pressed_at: f32,
    mouse: Option<Vec2>,
    paint: Option<Paint>,
    auto_run: Option<String>,
    /// Anything of the launcher drawn yet (the game starts on black).
    shown: bool,
    auto_started: bool,
    /// The developer launcher (`kh2fm --tests`): the test list after the
    /// folder check. Otherwise the game starts on the title (the sandbox).
    debug: bool,
    /// In the quick start (its steps lead on to the next).
    quick: bool,
    /// The settings were asked for (Shift held as the game started).
    to_settings: bool,
    /// File Explorer's folder picker, while it is open.
    picker: Option<folder_dialog::Picker>,
    /// The open picker is for a mod's file (not the game folder), and
    /// whether it was opened from Settings.
    picking_need: Option<(crate::mods::ModNeed, bool)>,
    /// The enabled code mods' files, for Settings' rows.
    needs: Vec<crate::mods::ModNeed>,
    /// The check for a newer release, until its answer is used.
    update: Option<update::Check>,
    /// The 1.5+2.5 menus' art and sounds.
    menu: collection_menu::CollectionMenu,
}

impl Launcher {
    fn go(&mut self, screen: Screen) {
        self.screen = screen;
        if matches!(self.screen, Screen::Settings(_)) {
            self.needs = crate::mods::current_needs();
        }
        self.items = self.build_items();
        self.cursor = self
            .items
            .iter()
            .position(|i| i.action.is_some())
            .unwrap_or(0);
        self.scroll = 0;
        self.glow = vec![0.; self.items.len()];
        self.entered = self.now;
        self.repeat = None;
        self.menu.new_screen();
    }

    fn build_items(&self) -> Vec<Item> {
        match &self.screen {
            Screen::Pick => {
                let mut items: Vec<Item> = self
                    .detected
                    .iter()
                    .map(|p| {
                        let current = self.settings.game_folder.as_ref() == Some(p);
                        Item::new(
                            if self.quick {
                                "Use the folder found"
                            } else if current {
                                "Steam install (current)"
                            } else {
                                "Steam install"
                            },
                            Action::UseFolder(p.clone()),
                        )
                        .detail(plain(p))
                        .tag("STEAM")
                    })
                    .collect();
                if let Some(remembered) = &self.settings.game_folder
                    && !self.detected.contains(remembered)
                {
                    let label = if self.quick {
                        "Use the folder found"
                    } else {
                        "Current folder"
                    };
                    items.push(
                        Item::new(label, Action::UseFolder(remembered.clone()))
                            .detail(plain(remembered)),
                    );
                }
                items.push(if folder_dialog::AVAILABLE {
                    Item::new("Choose a folder", Action::PickFolder)
                        .detail("Opens File Explorer to find the folder yourself")
                } else {
                    Item::new("Browse for the folder", Action::Browse(None))
                });
                if !self.quick {
                    items.push(Item::new("Controls", Action::Guide));
                }
                items.push(Item::new("Quit", Action::Quit));
                items
            }
            Screen::Ask(_) => vec![
                Item::new("Yes", Action::SetPreload(true)).detail(
                    "The game files are read once before the game starts, and the rooms next door and sounds are made ready ahead. Starting takes longer and uses more memory",
                ),
                Item::new("No", Action::SetPreload(false))
                    .detail("Files are read when they are first needed"),
            ],
            Screen::AskNeed(_, n) => vec![
                // The mod's name leads its reason (the step above names
                // only the file, which a long mod name would push out).
                Item::new("Locate", Action::LocateNeed).detail(match &n.chosen {
                    Some(p) => format!("Now: {}", plain(p)),
                    None => format!("{}: {}", n.mod_name, n.need.why),
                }),
                Item::new("Skip", Action::SkipNeed).detail(
                    "Go on without it. Choose it later in Settings (hold Shift as the game starts)",
                ),
            ],
            Screen::BrowseNeed(path, _, n, _) => browse_need_items(path.as_deref(), n.need.folder),
            Screen::Settings(b) => vec![
                Item::new("Start the game", Action::StartGame),
                Item::new("Game folder", Action::Pick).detail(plain(&b.folder)),
                Item::new("Preload all assets", Action::TogglePreload)
                    .detail(if self.settings.preload == Some(true) {
                        "The game files are read once before the game starts. Starting takes longer"
                    } else {
                        "Files are read when they are first needed"
                    })
                    .tag(if self.settings.preload == Some(true) {
                        "ON"
                    } else {
                        "OFF"
                    }),
                Item::new("Preload nearby rooms", Action::ToggleNearby)
                    .detail(if self.settings.nearby_on() {
                        "The rooms next door and their sounds are made ready ahead during play"
                    } else {
                        "A room is read when Sora walks through its door"
                    })
                    .tag(if self.settings.nearby_on() { "ON" } else { "OFF" }),
            ]
            .into_iter()
            .chain(update::AVAILABLE.then(|| {
                let on = self.settings.updates_on();
                Item::new("Check for updates", Action::ToggleUpdates)
                    .detail(if on {
                        "Asks GitHub for a newer version as the game starts. Nothing is downloaded without asking"
                    } else {
                        "New versions are not looked for"
                    })
                    .tag(if on { "ON" } else { "OFF" })
            }))
            .chain(self.needs.iter().enumerate().map(|(i, n)| {
                let state = match (&n.chosen, n.skipped) {
                    (Some(p), _) => plain(p),
                    (None, true) => format!("Skipped. {}", n.need.why),
                    (None, false) => format!("Asked for as the game starts. {}", n.need.why),
                };
                // The title without its last bracket ("(.iso)") on the row;
                // all of it in the description.
                let short = n.need.title.split(" (").next().unwrap_or_default();
                Item::new(short, Action::ChangeNeed(i))
                    .detail(format!("{} needs {}: {state}", n.mod_name, n.need.title))
                    .tag(if n.chosen.is_some() { "SET" } else { "OFF" })
            }))
            .chain([Item::new("Controls", Action::Guide)])
            .chain(touch_items(&self.settings))
            .chain([
                Item::new("Quick start", Action::QuickStart),
                Item::new("Quit", Action::Quit),
            ])
            .collect(),
            Screen::Preloading(..) => vec![Item::new("Skip", Action::SkipPreload)],
            Screen::Update(_, release) => vec![
                Item::new("Update", Action::Update).detail(format!(
                    "Downloads {:.0} MB, then the game starts again. Your saves and settings are kept",
                    mb(release.size)
                )),
                Item::new("Not now", Action::SkipUpdate).detail(
                    "Goes on with this version. Settings (hold Shift as the game starts) turn this question off",
                ),
            ],
            Screen::Updating(..) => vec![Item::new("Cancel", Action::SkipUpdate)],
            Screen::UpdateFailed(..) => vec![
                Item::new("Start the game", Action::SkipUpdate),
                Item::new("Quit", Action::Quit),
            ],
            Screen::Browse(path) => browse_items(path.as_deref()),
            Screen::Tests(_) => {
                let mut items: Vec<Item> = TESTS
                    .iter()
                    .enumerate()
                    .map(|(i, t)| {
                        let action = if t.program == BOSSES {
                            Action::Bosses
                        } else {
                            Action::Run(i)
                        };
                        Item::new(t.name, action).detail(t.blurb)
                    })
                    .collect();
                items.extend(self.viewers.iter().enumerate().map(|(i, v)| {
                    Item::new(v.label.clone(), Action::View(i))
                        .detail("Developer tool, slow to start")
                }));
                items.push(Item::new("Settings", Action::Settings));
                items.push(Item::new("Change game folder", Action::Pick));
                items.push(Item::new("Controls", Action::Guide));
                items.push(Item::new("Quit", Action::Quit));
                items
            }
            Screen::Bosses(_) => BOSS_FIGHTS
                .iter()
                .enumerate()
                .map(|(i, f)| Item::new(f.name, Action::RunBoss(i)).detail(f.blurb))
                .collect(),
            Screen::Problem { retry, .. } => {
                let mut items = Vec::new();
                if let Some(b) = retry {
                    let label = if self.debug {
                        "Back to the tests"
                    } else {
                        "Try again"
                    };
                    items.push(Item::new(label, Action::UseFolder(b.folder.clone())));
                }
                items.push(Item::new("Choose another folder", Action::Pick));
                items.push(Item::new("Quit", Action::Quit));
                items
            }
            Screen::Guide(_) => vec![Item::new("Back", Action::CloseGuide)],
            Screen::Storage { up: true, .. } => Vec::new(),
            Screen::Storage { allow, .. } => {
                let mut items = Vec::new();
                if allow.is_some() {
                    items.push(Item::new("Allow", Action::AllowStorage));
                }
                items.push(Item::new("Continue", Action::ContinueStart));
                items.push(Item::new("Quit", Action::Quit));
                items
            }
            Screen::Boot | Screen::Check(_) | Screen::Loading(..) => Vec::new(),
        }
    }
}

/// A path as people type it (no `\\?\` prefix).
pub fn plain(p: &Path) -> String {
    let s = p.display().to_string();
    s.strip_prefix(r"\\?\").map(str::to_owned).unwrap_or(s)
}

/// Where browsing starts: the drives, or off Windows the home folder, the
/// root and where other disks are usually mounted.
fn browse_roots() -> Vec<PathBuf> {
    let roots: Vec<PathBuf> = if cfg!(windows) {
        ('A'..='Z')
            .map(|d| PathBuf::from(format!("{d}:\\")))
            .collect()
    } else {
        // An app's own game folder first (Android, where little else is
        // readable).
        validation::host::app_folders()
            .map(|app| app.games.clone())
            .into_iter()
            .chain(std::env::home_dir())
            .chain(["/", "/mnt", "/media", "/run/media"].map(PathBuf::from))
            .collect()
    };
    roots.into_iter().filter(|p| p.is_dir()).collect()
}

fn browse_heading() -> &'static str {
    if cfg!(windows) {
        "Choose a drive"
    } else {
        "Choose where to look"
    }
}

fn browse_items(path: Option<&Path>) -> Vec<Item> {
    let Some(path) = path else {
        let mut items: Vec<Item> = browse_roots()
            .into_iter()
            .map(|p| Item::new(plain(&p), Action::Browse(Some(p))))
            .collect();
        items.push(Item::new("Back", Action::Pick));
        return items;
    };
    let mut items = Vec::new();
    let here = Item::new("Use this folder", Action::UseFolder(path.to_path_buf()));
    items.push(if install::has_executable(path) {
        here.detail("The game is here").tag("KH2FM")
    } else {
        here.detail("The game is not in this folder").disabled()
    });
    items.push(Item::new(
        "Up one level",
        Action::Browse(path.parent().map(Path::to_path_buf)),
    ));
    let mut dirs: Vec<PathBuf> = std::fs::read_dir(path)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
        .map(|e| e.path())
        .collect();
    dirs.sort_by_key(|p| p.file_name().map(|n| n.to_string_lossy().to_lowercase()));
    for d in dirs {
        let name = d
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        let item = Item::new(name, Action::Browse(Some(d.clone())));
        items.push(if install::has_executable(&d) {
            item.tag("KH2FM")
        } else {
            item
        });
    }
    items
}

/// Drives and folders, and (for a file) the files in them, for a mod's
/// file; a folder is chosen with "Use this folder".
fn browse_need_items(path: Option<&Path>, folder: bool) -> Vec<Item> {
    let Some(path) = path else {
        let mut items: Vec<Item> = browse_roots()
            .into_iter()
            .map(|p| Item::new(plain(&p), Action::BrowseNeed(Some(p))))
            .collect();
        items.push(Item::new("Back", Action::NeedBack));
        return items;
    };
    let mut items = Vec::new();
    if folder {
        items.push(Item::new(
            "Use this folder",
            Action::UseNeed(path.to_path_buf()),
        ));
    }
    items.push(Item::new(
        "Up one level",
        Action::BrowseNeed(path.parent().map(Path::to_path_buf)),
    ));
    let mut entries: Vec<(bool, PathBuf)> = std::fs::read_dir(path)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let dir = e.file_type().ok()?.is_dir();
            (dir || !folder).then(|| (dir, e.path()))
        })
        .collect();
    entries.sort_by_key(|(dir, p)| {
        (
            !*dir,
            p.file_name().map(|n| n.to_string_lossy().to_lowercase()),
        )
    });
    for (dir, p) in entries {
        let name = p
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        items.push(if dir {
            Item::new(name, Action::BrowseNeed(Some(p)))
        } else {
            Item::new(name, Action::UseNeed(p))
        });
    }
    items
}

/// Words wrapped to `width`.
pub fn wrap(paint: &mut Paint, face: Face, size: f32, text: &str, width: f32) -> Vec<String> {
    let mut lines = Vec::new();
    for para in text.split('\n') {
        let mut line = String::new();
        for word in para.split_whitespace() {
            let next = if line.is_empty() {
                word.to_owned()
            } else {
                format!("{line} {word}")
            };
            if !line.is_empty() && paint.measure(face, size, &next) > width {
                lines.push(std::mem::replace(&mut line, word.to_owned()));
            } else {
                line = next;
            }
        }
        lines.push(line);
    }
    lines
}

pub fn start_check(folder: PathBuf, dir: PathBuf, hint: Option<PathBuf>) -> Job {
    let done = Arc::new(Mutex::new(None));
    let progress = Arc::new(AtomicU64::new(0));
    let total = Arc::new(AtomicU64::new(0));
    let scanning = Arc::new(AtomicBool::new(false));
    let (p, t, s, f, tx) = (
        progress.clone(),
        total.clone(),
        scanning.clone(),
        folder.clone(),
        done.clone(),
    );
    std::thread::spawn(move || {
        let result = match install::quick_check(&dir, &f, hint.as_deref()) {
            Ok(b) => Ok(b),
            Err(CheckError::Rejected(why)) => Err(why),
            Err(CheckError::NeedsScan) => {
                t.store(validation::required_bytes(&f), Ordering::Relaxed);
                s.store(true, Ordering::Relaxed);
                install::full_scan(&dir, &f, &p)
            }
        };
        if let Ok(mut slot) = tx.lock() {
            *slot = Some(result);
        }
    });
    Job {
        folder,
        progress,
        total,
        scanning,
        done,
    }
}

fn start_test(index: usize, dir: &Path, b: &Bound) -> Result<Running, String> {
    let test = &TESTS[index];
    let args = install::test_args(dir, test.program, b)?;
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    spawn(test.name.into(), exe, args)
}

/// The room started on the file the title's Load chose.
fn start_loaded(dir: &Path, b: &Bound) -> Result<Running, String> {
    let (args, at_map) = loaded_args(dir, b)?;
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let name = if at_map { "World map" } else { "Test room" };
    spawn(name.into(), exe, args)
}

/// The arguments of the part a loaded file starts, and whether that is the
/// world map.
fn loaded_args(dir: &Path, b: &Bound) -> Result<(Vec<String>, bool), String> {
    let at_map = crate::save_files::handoff_world() == Some(::area::world_state::WORLD_MAP);
    let args = if at_map {
        // A file saved on the world map starts there, with what it holds.
        let mut args = install::test_args(dir, "wm", b)?;
        args.retain(|a| a != "--all-worlds");
        args.push("--load-image".into());
        args.push(
            crate::save_files::handoff_path()
                .to_string_lossy()
                .into_owned(),
        );
        args
    } else {
        install::test_args(dir, "load", b)?
    };
    Ok((args, at_map))
}

/// The part a loaded file starts in this window (as `loaded_args`).
fn loaded_request(dir: &Path, b: &Bound) -> Result<crate::host::Request, String> {
    if crate::save_files::handoff_world() == Some(::area::world_state::WORLD_MAP) {
        // A file saved on the world map starts there, with what it holds.
        let mut next = install::test_request(dir, "wm", b)?;
        if let crate::host::Request::WorldMap(wm) = &mut next {
            wm.all_worlds = false;
            wm.load_image = Some(crate::save_files::handoff_path());
        }
        Ok(next)
    } else {
        install::test_request(dir, "load", b)
    }
}

fn start_boss(index: usize, dir: &Path, b: &Bound) -> Result<Running, String> {
    let args = install::test_args(dir, &format!("boss:{index}"), b)?;
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    spawn(BOSS_FIGHTS[index].name.into(), exe, args)
}

/// A viewer runs inside the launcher executable like a test: its program
/// name, then folder, manifest, selection and a new log.
fn start_viewer(v: &install::Viewer, b: &Bound) -> Result<Running, String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let log = install::viewer_log(v.program)?;
    let mut args = vec![v.program.to_owned()];
    args.extend(
        [&b.folder, &b.manifest, &v.selection, &log].map(|p| p.to_string_lossy().into_owned()),
    );
    spawn(v.label.clone(), exe, args)
}

pub fn spawn(name: String, exe: PathBuf, args: Vec<String>) -> Result<Running, String> {
    crate::load_timer::trace(&format!(
        "spawn {}",
        args.first().map_or("", String::as_str)
    ));
    let extra = args
        .first()
        .map(|p| crate::save_files::chain_args(p))
        .unwrap_or_default();
    let mut command = Command::new(exe);
    crate::sandbox::mark(&mut command);
    command
        .args(&args)
        .args(extra)
        .env(crate::save_files::UNDER_LAUNCHER, "1")
        .envs(crate::preload::wanted().then_some((crate::preload::ENV, "1")))
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    // A child run gets no console window.
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    let mut child = command
        .spawn()
        .map_err(|e| format!("{name} could not start: {e}"))?;
    let output = Arc::new(Mutex::new(VecDeque::new()));
    let window_open = Arc::new(AtomicBool::new(false));
    let pipes: [Box<dyn std::io::Read + Send>; 2] = [
        Box::new(child.stdout.take().ok_or("no test output")?),
        Box::new(child.stderr.take().ok_or("no test output")?),
    ];
    for pipe in pipes {
        let (output, window_open) = (output.clone(), window_open.clone());
        std::thread::spawn(move || {
            for line in BufReader::new(pipe).lines().map_while(Result::ok) {
                if line.contains("Creating new window") {
                    window_open.store(true, Ordering::Relaxed);
                }
                if let Ok(mut o) = output.lock() {
                    if o.len() >= 80 {
                        o.pop_front();
                    }
                    o.push_back(line);
                }
            }
        });
    }
    Ok(Running {
        child,
        name,
        output,
        window_open,
        since_window: None,
        hidden: false,
    })
}

/// The lines worth showing from a failed test's output: its own messages,
/// not the engine's log.
pub fn failure_lines(output: &VecDeque<String>) -> Vec<String> {
    let own: Vec<String> = output
        .iter()
        .filter(|l| !l.contains(" INFO ") && !l.contains(" WARN ") && !l.trim().is_empty())
        // (Steam's own library writes the player's account number.)
        .filter(|l| !l.starts_with("SteamInternal_"))
        .cloned()
        .collect();
    let tail = own.len().saturating_sub(6);
    own[tail..].to_vec()
}

#[derive(Default)]
struct Pressed {
    up: bool,
    down: bool,
    page: i32,
    accept: bool,
    back: bool,
    change: bool,
    guide: bool,
    /// Left (-1) or right (+1), with its repeat, and whether it is a new
    /// press.
    side: i32,
    side_fresh: bool,
    /// The move is a new press, not a repeat: only it wraps past the list's
    /// ends (0x140164710).
    fresh: bool,
}

fn read_input(
    l: &mut Launcher,
    keys: &ButtonInput<KeyCode>,
    pads: &Query<&Gamepad>,
    wheel: f32,
) -> Pressed {
    let mut p = Pressed {
        accept: keys.any_just_pressed([KeyCode::Enter, KeyCode::NumpadEnter, KeyCode::Space]),
        back: keys.any_just_pressed([KeyCode::Escape, KeyCode::Backspace]),
        change: keys.just_pressed(KeyCode::F2),
        guide: keys.just_pressed(KeyCode::F1),
        page: keys.just_pressed(KeyCode::PageDown) as i32
            - keys.just_pressed(KeyCode::PageUp) as i32,
        ..default()
    };
    let mut held = keys.any_pressed([KeyCode::ArrowDown, KeyCode::KeyS]) as i32
        - keys.any_pressed([KeyCode::ArrowUp, KeyCode::KeyW]) as i32;
    for g in pads.iter() {
        p.accept |= g.just_pressed(GamepadButton::South);
        p.back |= g.just_pressed(GamepadButton::East);
        p.change |= g.just_pressed(GamepadButton::North);
        p.guide |= g.just_pressed(GamepadButton::Select);
        let stick = g.left_stick().y;
        let dir = g.pressed(GamepadButton::DPadDown) as i32
            - g.pressed(GamepadButton::DPadUp) as i32
            + (stick < -0.5) as i32
            - (stick > 0.5) as i32;
        if held == 0 {
            held = dir.signum();
        }
        p.page += g.just_pressed(GamepadButton::RightTrigger) as i32
            - g.just_pressed(GamepadButton::LeftTrigger) as i32;
    }
    // Held directions repeat after 20 updates, then every 4 (the settings
    // menu's pad, 0x140177450, at 60 updates a second).
    let mut fresh = false;
    let step = match (held, l.repeat) {
        (0, _) => {
            l.repeat = None;
            0
        }
        (d, Some((was, at))) if was == d => {
            if l.now >= at {
                l.repeat = Some((d, l.now + REPEAT_EVERY));
                d
            } else {
                0
            }
        }
        (d, _) => {
            l.repeat = Some((d, l.now + REPEAT_AFTER));
            fresh = true;
            d
        }
    };
    // A tap shorter than a frame still moves once.
    let tap = keys.any_just_pressed([KeyCode::ArrowDown, KeyCode::KeyS]) as i32
        - keys.any_just_pressed([KeyCode::ArrowUp, KeyCode::KeyW]) as i32;
    let step = if step == 0 {
        fresh |= tap != 0;
        tap
    } else {
        step
    };
    let wheel_step = if wheel > 0. {
        -1
    } else if wheel < 0. {
        1
    } else {
        0
    };
    p.up = step < 0 || wheel_step < 0;
    p.down = step > 0 || wheel_step > 0;
    p.fresh = fresh || wheel_step != 0;
    // Left and right: arrows, A / D, the d-pad and the left stick.
    let mut side = keys.any_pressed([KeyCode::ArrowRight, KeyCode::KeyD]) as i32
        - keys.any_pressed([KeyCode::ArrowLeft, KeyCode::KeyA]) as i32;
    for g in pads.iter() {
        let x = g.left_stick().x;
        let d = g.pressed(GamepadButton::DPadRight) as i32
            - g.pressed(GamepadButton::DPadLeft) as i32
            + (x > 0.5) as i32
            - (x < -0.5) as i32;
        if side == 0 {
            side = d.signum();
        }
    }
    let (side, side_fresh) = match (side, l.repeat_x) {
        (0, _) => {
            l.repeat_x = None;
            (0, false)
        }
        (d, Some((was, at))) if was == d => {
            if l.now >= at {
                l.repeat_x = Some((d, l.now + REPEAT_EVERY));
                (d, false)
            } else {
                (0, false)
            }
        }
        (d, _) => {
            l.repeat_x = Some((d, l.now + REPEAT_AFTER));
            (d, true)
        }
    };
    let tap = keys.any_just_pressed([KeyCode::ArrowRight, KeyCode::KeyD]) as i32
        - keys.any_just_pressed([KeyCode::ArrowLeft, KeyCode::KeyA]) as i32;
    (p.side, p.side_fresh) = if side == 0 && tap != 0 {
        (tap, true)
    } else {
        (side, side_fresh)
    };
    p
}

/// The longest a screen waits on black for the install's menus.
const ART_WAIT: f32 = 2.;

const REPEAT_AFTER: f32 = 20. / 60.;
const REPEAT_EVERY: f32 = 4. / 60.;

fn visible_rows(l: &Launcher) -> usize {
    if l.menu.art.is_some() {
        return menu_screens::slots(l).0.len().max(1);
    }
    (((ROW_BOTTOM - list_top(l) + ROW_GAP) / (ROW_H + ROW_GAP)) as usize).max(1)
}

fn row_rect(l: &Launcher, i: usize) -> [f32; 4] {
    if l.menu.art.is_some() {
        return i
            .checked_sub(l.scroll)
            .and_then(|k| menu_screens::slot_rect(l, k))
            .unwrap_or([-1.; 4]);
    }
    let k = i as f32 - l.scroll as f32;
    [ROW_X, list_top(l) + k * (ROW_H + ROW_GAP), ROW_W, ROW_H]
}

fn move_cursor(l: &mut Launcher, by: i32, wrap: bool) {
    let n = l.items.len() as i32;
    if n == 0 {
        return;
    }
    let mut c = l.cursor as i32;
    for _ in 0..n {
        let next = c + by.signum();
        if !wrap && !(0..n).contains(&next) {
            return;
        }
        c = next.rem_euclid(n);
        if l.items[c as usize].action.is_some() {
            break;
        }
    }
    l.cursor = c as usize;
    keep_visible(l);
}

fn keep_visible(l: &mut Launcher) {
    let rows = visible_rows(l);
    if l.cursor < l.scroll {
        l.scroll = l.cursor;
    } else if l.cursor >= l.scroll + rows {
        l.scroll = l.cursor + 1 - rows;
    }
}

fn act(l: &mut Launcher, action: Action, exit: &mut MessageWriter<AppExit>) {
    match action {
        Action::Quit => {
            exit.write(AppExit::Success);
        }
        Action::Pick => l.go(Screen::Pick),
        Action::AllowStorage => {
            // Android shows its page over the app, which closes (it closes
            // whenever it leaves the screen) and checks again when started.
            if let Screen::Storage {
                allow: Some(open), ..
            } = &l.screen
            {
                open();
            }
        }
        Action::ContinueStart => l.go(Screen::Boot),
        Action::LocateNeed => {
            if let Screen::AskNeed(b, n) = &l.screen {
                let (b, n) = (b.clone(), n.clone());
                locate_need(l, b, n, false);
            }
        }
        Action::SkipNeed => {
            if let Screen::AskNeed(b, n) = &l.screen {
                let (b, n) = (b.clone(), n.clone());
                need_answered(l, b, n, None, false);
            }
        }
        Action::ChangeNeed(i) => {
            if let Screen::Settings(b) = &l.screen
                && let Some(n) = l.needs.get(i)
            {
                let (b, n) = (b.clone(), n.clone());
                locate_need(l, b, n, true);
            }
        }
        Action::BrowseNeed(path) => {
            if let Some((b, n, settings)) = need_origin(&l.screen) {
                let from = match &l.screen {
                    Screen::BrowseNeed(Some(p), ..) => Some(p.clone()),
                    _ => None,
                };
                l.go(Screen::BrowseNeed(path, b, n, settings));
                // Going up lands on the folder just left.
                if let Some(from) = from
                    && let Some(i) = l
                        .items
                        .iter()
                        .position(|it| it.action == Some(Action::BrowseNeed(Some(from.clone()))))
                {
                    l.cursor = i;
                    keep_visible(l);
                }
            }
        }
        Action::UseNeed(path) => {
            if let Some((b, n, settings)) = need_origin(&l.screen) {
                need_answered(l, b, n, Some(path), settings);
            }
        }
        Action::NeedBack => {
            if let Some((b, n, settings)) = need_origin(&l.screen) {
                need_screen(l, b, n, settings);
            }
        }
        Action::Guide => {
            let back = match &l.screen {
                Screen::Tests(b) => Back::Tests(b.clone()),
                Screen::Settings(b) => Back::Settings(b.clone()),
                _ => Back::Pick,
            };
            l.go(Screen::Guide(back));
        }
        Action::CloseGuide => {
            let Screen::Guide(back) = &l.screen else {
                return;
            };
            match back.clone() {
                Back::Tests(b) => l.go(Screen::Tests(b)),
                Back::Settings(b) => l.go(Screen::Settings(b)),
                Back::Pick => l.go(Screen::Pick),
            }
        }
        Action::PickFolder => {
            if !folder_dialog::AVAILABLE {
                return act(l, Action::Browse(None), exit);
            }
            if l.picker.is_none() {
                let start = l
                    .settings
                    .game_folder
                    .clone()
                    .or_else(|| l.detected.first().cloned());
                l.picker = Some(folder_dialog::open(
                    "Select the KINGDOM HEARTS HD 1.5+2.5 ReMIX folder",
                    start.as_deref(),
                ));
            }
        }
        Action::SetPreload(on) => {
            let Screen::Ask(b) = &l.screen else { return };
            let b = b.clone();
            l.settings.preload = Some(on);
            l.settings.guide_seen = true;
            // The last step: the quick start ends and the game starts.
            l.settings.quick_start = install::QUICK_START;
            l.quick = false;
            save(l);
            begin(l, b);
        }
        Action::TogglePreload => {
            // Turning the sweep off keeps the rooms next door read ahead:
            // an unset nearby setting followed this one until now.
            if l.settings.nearby.is_none() {
                l.settings.nearby = Some(l.settings.nearby_on());
            }
            l.settings.preload = Some(l.settings.preload != Some(true));
            save(l);
            let cursor = l.cursor;
            l.items = l.build_items();
            l.cursor = cursor;
        }
        Action::ToggleNearby => {
            l.settings.nearby = Some(!l.settings.nearby_on());
            save(l);
            let cursor = l.cursor;
            l.items = l.build_items();
            l.cursor = cursor;
        }
        Action::ToggleUpdates => {
            l.settings.check_updates = Some(!l.settings.updates_on());
            if !l.settings.updates_on() {
                l.update = None;
            }
            save(l);
            let cursor = l.cursor;
            l.items = l.build_items();
            l.cursor = cursor;
        }
        Action::Update => {
            if let Screen::Update(b, release) = &l.screen {
                let job = update::Download::start(release.clone());
                let b = b.clone();
                l.go(Screen::Updating(job, b));
            }
        }
        Action::SkipUpdate => {
            if let Screen::Updating(job, _) = &l.screen {
                job.cancel();
            }
            if let Screen::Update(b, _) | Screen::Updating(_, b) | Screen::UpdateFailed(b, _) =
                &l.screen
            {
                let b = b.clone();
                begin(l, b);
            }
        }
        Action::TouchRow(row) => {
            step_touch(l, row, true);
            let cursor = l.cursor;
            l.items = l.build_items();
            l.cursor = cursor;
        }
        Action::Settings => {
            if let Screen::Tests(b) | Screen::Problem { retry: Some(b), .. } = &l.screen {
                let b = b.clone();
                l.go(Screen::Settings(b));
            }
        }
        Action::QuickStart => {
            l.quick = true;
            l.go(Screen::Pick);
        }
        Action::StartGame => {
            if let Screen::Settings(b) = &l.screen {
                let b = b.clone();
                l.to_settings = false;
                begin(l, b);
            }
        }
        Action::SkipPreload => {
            if let Screen::Preloading(job, b) = &l.screen {
                job.cancel();
                let b = b.clone();
                start_game(l, b);
            }
        }
        Action::Browse(path) => {
            let from = match &l.screen {
                Screen::Browse(Some(p)) => Some(p.clone()),
                _ => None,
            };
            l.go(Screen::Browse(path));
            // Going up lands on the folder just left.
            if let Some(from) = from
                && let Some(i) = l
                    .items
                    .iter()
                    .position(|it| it.action == Some(Action::Browse(Some(from.clone()))))
            {
                l.cursor = i;
                keep_visible(l);
            }
        }
        Action::UseFolder(folder) => {
            // A library or `common` folder picked by mistake: use the game
            // folder inside it.
            let folder = if install::has_executable(&folder) {
                folder
            } else {
                install::find_game_below(&folder).unwrap_or(folder)
            };
            let hint = (l.settings.game_folder.as_deref() == Some(folder.as_path()))
                .then(|| l.settings.manifest.clone())
                .flatten();
            let job = start_check(folder, l.dir.clone(), hint);
            l.go(Screen::Check(job));
        }
        Action::Run(_) | Action::View(_) => {
            if let Screen::Tests(b) = &l.screen {
                let b = b.clone();
                launch(l, &action, b);
            }
        }
        Action::Bosses => {
            if let Screen::Tests(b) = &l.screen {
                let b = b.clone();
                l.go(Screen::Bosses(b));
            }
        }
        Action::RunBoss(_) => {
            if let Screen::Bosses(b) = &l.screen {
                let b = b.clone();
                launch(l, &action, b);
            }
        }
    }
}

/// Starts a test or viewer on `b` and waits on the loading screen.
fn launch(l: &mut Launcher, which: &Action, b: Bound) {
    let (name, started) = match which {
        Action::Run(i) => (TESTS[*i].name.to_owned(), start_test(*i, &l.dir, &b)),
        Action::RunBoss(i) => (BOSS_FIGHTS[*i].name.to_owned(), start_boss(*i, &l.dir, &b)),
        Action::View(i) => (
            l.viewers[*i].label.clone(),
            start_viewer(&l.viewers[*i], &b),
        ),
        _ => return,
    };
    match started {
        Ok(running) => l.go(Screen::Loading(running, b)),
        Err(why) => l.go(Screen::Problem {
            title: format!("{name} could not start"),
            lines: vec![why],
            retry: Some(b),
        }),
    }
}

fn back(l: &mut Launcher, exit: &mut MessageWriter<AppExit>) {
    let to = match &l.screen {
        Screen::Browse(Some(p)) => Some(Action::Browse(p.parent().map(Path::to_path_buf))),
        Screen::Browse(None) => Some(Action::Pick),
        Screen::Pick => l.settings.game_folder.clone().map(Action::UseFolder),
        Screen::Problem { retry: Some(b), .. } => Some(Action::UseFolder(b.folder.clone())),
        Screen::Tests(_) => Some(Action::Quit),
        Screen::Bosses(b) => Some(Action::UseFolder(b.folder.clone())),
        Screen::Guide(_) => Some(Action::CloseGuide),
        Screen::Ask(_) => Some(Action::Pick),
        Screen::AskNeed(..) => Some(Action::SkipNeed),
        Screen::BrowseNeed(Some(p), ..) => {
            Some(Action::BrowseNeed(p.parent().map(Path::to_path_buf)))
        }
        Screen::BrowseNeed(None, ..) => Some(Action::NeedBack),
        Screen::Settings(b) if l.debug => Some(Action::UseFolder(b.folder.clone())),
        Screen::Settings(_) => Some(Action::StartGame),
        Screen::Preloading(..) => Some(Action::SkipPreload),
        Screen::Update(..) | Screen::Updating(..) | Screen::UpdateFailed(..) => {
            Some(Action::SkipUpdate)
        }
        Screen::Storage { .. } => Some(Action::ContinueStart),
        _ => None,
    };
    if let Some(a) = to {
        act(l, a, exit);
    }
}

/// The storage notice's system popup: put up once, then its answer polled
/// each frame. Yes runs `allow` (Android's settings page, after which the
/// app closes and starts again) or goes on; No goes on with the app's own
/// folders. A popup that cannot be shown leaves the in-window screen.
fn storage_dialog(l: &mut Launcher, exit: &mut MessageWriter<AppExit>) {
    let Screen::Storage {
        dialog, up, allow, ..
    } = &mut l.screen
    else {
        return;
    };
    let Some(d) = dialog.clone() else { return };
    if !*up {
        *up = (d.show)(&d.title, &d.message, &d.yes, d.no.as_deref());
        if !*up {
            *dialog = None;
        }
        l.items = l.build_items();
        l.cursor = 0;
        return;
    }
    match (d.answer)() {
        1 => {
            if let Some(open) = *allow {
                // Back to the rows, in case Android's page does not open.
                *dialog = None;
                *up = false;
                l.items = l.build_items();
                l.cursor = 0;
                open();
            } else {
                act(l, Action::ContinueStart, exit);
            }
        }
        2 => act(l, Action::ContinueStart, exit),
        _ => {}
    }
}

/// A finished check: keep the folder if it is the supported build.
fn checked(l: &mut Launcher, result: Result<Bound, String>, folder: &Path) {
    let b = match result {
        Ok(b) => b,
        Err(why) => {
            return l.go(Screen::Problem {
                title: "This folder can't be used".into(),
                lines: vec![plain(folder), why],
                retry: None,
            });
        }
    };
    if let Some(want) = &l.supported
        && *want != b.identity
    {
        return l.go(Screen::Problem {
            title: "Unsupported game version".into(),
            lines: vec![
                plain(&b.folder),
                format!(
                    "The tests only run on the supported Steam version ({}…). This folder has {}….",
                    &want[..12.min(want.len())],
                    &b.identity[..12.min(b.identity.len())]
                ),
            ],
            retry: None,
        });
    }
    l.settings.game_folder = Some(b.folder.clone());
    l.settings.manifest = Some(b.manifest.clone());
    save(l);
    // The viewers' selections are made from the install with the tests'
    // configs, so a new data folder lists them too.
    if let Err(e) = install::make_configs(&l.dir, &b) {
        eprintln!("Viewer selections not made: {e}");
    }
    l.viewers = install::viewers(&l.dir);
    // The menus take the install's own look from here on.
    l.menu.load(&b.folder, b.language.as_deref());
    if l.quick || l.settings.preload.is_none() {
        // The quick start's next step (asked once of a folder chosen before
        // preloading was a setting).
        l.go(Screen::Ask(b));
    } else if l.to_settings {
        l.go(Screen::Settings(b));
    } else {
        begin(l, b);
    }
}

/// The phone's own rows (none on the desktop without the touch preview).
fn touch_items(settings: &install::Settings) -> Vec<Item> {
    if !crate::touch_controls::available() {
        return Vec::new();
    }
    visual::touch_settings::set_mode(settings.touch_controls);
    visual::touch_settings::set(settings.touch);
    visual::touch_settings::rows()
        .into_iter()
        .enumerate()
        .map(|(i, (label, choices, chosen, help))| {
            // Sentence case, as the launcher's other rows.
            let mut label = label.to_lowercase();
            if let Some(first) = label.get(..1) {
                label = first.to_uppercase() + &label[1..];
            }
            for axis in [" x", " y"] {
                if label.ends_with(axis) {
                    let n = label.len();
                    label.replace_range(n - 1.., &axis[1..].to_uppercase());
                }
            }
            let detail = if i == 0 {
                settings.touch_controls.detail()
            } else {
                help
            };
            Item::new(label, Action::TouchRow(i)).detail(detail).tag(
                choices
                    .get(chosen)
                    .cloned()
                    .unwrap_or_default()
                    .to_uppercase(),
            )
        })
        .collect()
}

/// Steps one of the phone's rows and saves.
fn step_touch(l: &mut Launcher, row: usize, forward: bool) {
    visual::touch_settings::set_mode(l.settings.touch_controls);
    visual::touch_settings::set(l.settings.touch);
    visual::touch_settings::step(row, forward);
    // Saved here, not by the in-game saver.
    visual::touch_settings::take_unsaved();
    l.settings.touch_controls = visual::touch_settings::mode();
    l.settings.touch = visual::touch_settings::current();
    save(l);
}

fn save(l: &Launcher) {
    if let Err(e) = install::save_settings(&l.dir, &l.settings) {
        eprintln!("Launcher settings not saved: {e}");
    }
}

/// Past the folder and the quick start: the test list for a developer,
/// otherwise the game, after preloading when that is on. A newer release is
/// offered first, once a run.
fn begin(l: &mut Launcher, b: Bound) {
    if let Some(release) = l.update.take().and_then(update::Check::wait) {
        return l.go(Screen::Update(b, release));
    }
    // The enabled code mods' files: found by the game where the mod says
    // where to look (its Steam install), else one question each, then the
    // mods start (`crate::mods::start_code_mods`).
    if crate::mods::code_mods_wait() {
        crate::mods::find_needs(Some(&b.folder));
    }
    if crate::mods::code_mods_wait()
        && let Some(n) = crate::mods::current_needs()
            .into_iter()
            .find(|n| !n.answered())
    {
        return l.go(Screen::AskNeed(b, n));
    }
    crate::mods::start_code_mods();
    let preload = l.settings.preload == Some(true);
    crate::preload::set_wanted(l.settings.nearby_on());
    if l.debug {
        return l.go(Screen::Tests(b));
    }
    if preload && !PRELOADED.swap(true, std::sync::atomic::Ordering::Relaxed) {
        match crate::preload::start(&b.folder) {
            Ok(job) => return l.go(Screen::Preloading(job, b)),
            Err(e) => eprintln!("Preload not started: {e}"),
        }
    }
    start_game(l, b);
}

/// The file of `n` chosen in File Explorer's picker, or the in-window
/// browser where there is none; `settings`: asked from Settings.
fn locate_need(l: &mut Launcher, b: Bound, n: crate::mods::ModNeed, settings: bool) {
    if !folder_dialog::AVAILABLE {
        return l.go(Screen::BrowseNeed(None, b, n, settings));
    }
    if l.picker.is_some() {
        return;
    }
    let start = n.chosen.as_deref().and_then(|p| {
        if n.need.folder {
            Some(p.to_path_buf())
        } else {
            p.parent().map(Path::to_path_buf)
        }
    });
    let title = format!("{}: {}", n.mod_name, n.need.title);
    l.picker = Some(if n.need.folder {
        folder_dialog::open(&title, start.as_deref())
    } else {
        folder_dialog::open_file_named(&title, start.as_deref(), "All files", &["*"])
    });
    l.picking_need = Some((n, settings));
}

/// The question or Settings row a mod's file is asked from.
fn need_screen(l: &mut Launcher, b: Bound, n: crate::mods::ModNeed, settings: bool) {
    if settings {
        l.go(Screen::Settings(b));
        if let Some(i) = l
            .needs
            .iter()
            .position(|m| m.mod_id == n.mod_id && m.need.id == n.need.id)
            && let Some(row) = l
                .items
                .iter()
                .position(|it| it.action == Some(Action::ChangeNeed(i)))
        {
            l.cursor = row;
            keep_visible(l);
        }
    } else {
        l.go(Screen::AskNeed(b, n));
    }
}

/// Where a mod's file is being chosen: the question as the game starts or
/// Settings (`true`), kept while browsing.
fn need_origin(screen: &Screen) -> Option<(Bound, crate::mods::ModNeed, bool)> {
    match screen {
        Screen::AskNeed(b, n) => Some((b.clone(), n.clone(), false)),
        Screen::BrowseNeed(_, b, n, settings) => Some((b.clone(), n.clone(), *settings)),
        _ => None,
    }
}

/// A mod's file chosen (or skipped: None) and saved; then the next
/// question, or the start goes on, or back to Settings.
fn need_answered(
    l: &mut Launcher,
    b: Bound,
    n: crate::mods::ModNeed,
    path: Option<PathBuf>,
    settings: bool,
) {
    // The game's folder chosen for a folder inside it is taken as that one.
    let path = match path {
        Some(p) => match crate::mods::fit_need(&n.need, &p) {
            Some(fits) => Some(fits),
            None => {
                l.menu.play(collection_menu::Cue::Refused);
                return need_screen(l, b, n, settings);
            }
        },
        None => None,
    };
    if let Err(e) = crate::mods::answer_need(&n.mod_id, &n.need.id, path) {
        eprintln!("The mod's file was not saved: {e}");
    }
    if settings {
        need_screen(l, b, n, true);
    } else {
        begin(l, b);
    }
}

/// Preloading runs once a run (the launcher comes back after a problem).
static PRELOADED: AtomicBool = AtomicBool::new(false);

/// The game: the title, whose Continue goes on to the world map. It loads
/// in this window (`crate::host`); the hand-overs after it follow
/// `game_flow`.
fn start_game(l: &mut Launcher, b: Bound) {
    match install::test_request(&l.dir, "title", &b) {
        Ok(title) => {
            game_flow(&l.dir, &b);
            crate::host::switch(title);
        }
        Err(why) => l.go(Screen::Problem {
            title: "The game could not start".into(),
            lines: vec![why],
            retry: Some(b),
        }),
    }
}

/// What the game's hand-overs start, as the launcher chose for a child
/// program before: the title's Continue opens the world map, its Load the
/// file's part, the attract demo and the save point's Title Screen the
/// title again. A part that cannot load brings the launcher back with the
/// reason.
fn game_flow(dir: &Path, b: &Bound) {
    let (dir, b) = (dir.to_path_buf(), b.clone());
    crate::host::set_flow(move |action| {
        if let Some(why) = action.strip_prefix(crate::host::FAILED) {
            return Some(LauncherOptions::problem(why));
        }
        let next = match action {
            "Continue" => install::test_request(&dir, "wm", &b),
            "Demo" | "Title" => install::test_request(&dir, "title", &b),
            "Load" => loaded_request(&dir, &b),
            // New Game: the room at the fresh image's place (tt01) with the
            // story events on (crate::story).
            "NewGame" => install::test_request(&dir, "load", &b),
            _ => return None,
        };
        Some(next.unwrap_or_else(|why| LauncherOptions::problem(&why)))
    });
}

/// The world map with every world open (the title's Continue).
fn start_world_map(l: &mut Launcher, b: Bound) {
    let started = install::test_args(&l.dir, "wm", &b).and_then(|args| {
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        spawn(GAME_NAME.into(), exe, args)
    });
    match started {
        Ok(running) => l.go(Screen::Loading(running, b)),
        Err(why) => l.go(Screen::Problem {
            title: "The world map could not start".into(),
            lines: vec![why],
            retry: Some(b),
        }),
    }
}

/// Developer check: `KH2RW_LAUNCHER_PRESS=enter,right,...` presses those
/// (enter, back, up, down, left, right) one at a time, each once its screen
/// has shown a second, for unattended captures of later screens.
fn scripted_press(l: &mut Launcher, p: &mut Pressed) {
    if l.pressed_at + 1. > l.now || l.now - l.entered < 1. || !l.shown {
        return;
    }
    let Ok(list) = std::env::var("KH2RW_LAUNCHER_PRESS") else {
        return;
    };
    let Some(key) = list.split(',').nth(l.presses) else {
        return;
    };
    match key.trim() {
        "enter" => p.accept = true,
        "back" => p.back = true,
        "up" => (p.up, p.fresh) = (true, true),
        "down" => (p.down, p.fresh) = (true, true),
        "left" => (p.side, p.side_fresh) = (-1, true),
        "right" => (p.side, p.side_fresh) = (1, true),
        _ => {}
    }
    l.presses += 1;
    l.pressed_at = l.now;
}

/// A quiet folder check's result.
type Probe = Arc<Mutex<Option<Result<Bound, CheckError>>>>;

/// Checks `folder` on a thread without a full scan: a folder that needs one
/// is left to the quick start's own step.
fn probe(folder: PathBuf, dir: PathBuf, hint: Option<PathBuf>) -> Probe {
    let slot: Probe = Arc::new(Mutex::new(None));
    let out = slot.clone();
    std::thread::spawn(move || {
        let got = install::quick_check(&dir, &folder, hint.as_deref());
        if let Ok(mut s) = out.lock() {
            *s = Some(got);
        }
    });
    slot
}

/// Shift held as the game starts (asked of the system: a key held before
/// the window had the keyboard sends no key event), or `KH2RW_SETTINGS`.
fn settings_key_held() -> bool {
    // A phone has no Shift to hold: its launcher always opens on the
    // settings, whose first row starts the game.
    if cfg!(target_os = "android") || visual::env::is_set("KH2RW_SETTINGS") {
        return true;
    }
    audio::memory::shift_held()
}

/// Developer check: with `KH2RW_LAUNCHER_SHOT` naming a PNG, F12 saves a
/// picture of the launcher there (a window capture of the GPU surface comes
/// out black). `KH2RW_LAUNCHER_SHOT_AT=<seconds>` saves one by itself after
/// that long on the current screen, then closes the launcher.
fn screenshot(
    mut commands: Commands,
    keys: Res<ButtonInput<KeyCode>>,
    l: Res<Launcher>,
    mut taken: Local<u8>,
    mut exit: MessageWriter<AppExit>,
) {
    let at: Option<f32> = visual::env::var("KH2RW_LAUNCHER_SHOT_AT")
        .map(str::to_owned)
        .and_then(|s| s.parse().ok());
    if let Some(at) = at
        && l.shown
        && l.now - l.entered > at
    {
        if *taken == 0 {
            *taken = 1;
        } else {
            *taken += 1;
            // A few frames after the request: the picture is written.
            if *taken > 30 {
                exit.write(AppExit::Success);
            }
            return;
        }
    } else if !keys.just_pressed(KeyCode::F12) {
        return;
    }
    if let Some(path) = std::env::var_os("KH2RW_LAUNCHER_SHOT") {
        commands
            .spawn(bevy::render::view::screenshot::Screenshot::primary_window())
            .observe(bevy::render::view::screenshot::save_to_disk(PathBuf::from(
                path,
            )));
    }
}

/// The first frame: the installs found, then the quick start, the
/// remembered folder or the folder picker.
fn boot(l: &mut Launcher, exit: &mut MessageWriter<AppExit>) {
    if matches!(l.screen, Screen::Boot) && l.probe.is_none() {
        l.supported = install::supported_identity(&l.dir);
        l.detected = install::detect_installs();
        l.viewers = install::viewers(&l.dir);
        l.to_settings |= settings_key_held();
        match l.settings.game_folder.clone() {
            // The first launch (or a quick start of an older version): the
            // quick start, from the game folder, even with one remembered.
            // The folder found is checked quietly first, so the step shows
            // the install's own menus and sounds.
            _ if l.settings.quick_start < install::QUICK_START => {
                l.quick = true;
                let candidate = l
                    .settings
                    .game_folder
                    .clone()
                    .or_else(|| l.detected.first().cloned());
                match candidate {
                    Some(folder) => {
                        let hint = (l.settings.game_folder.as_ref() == Some(&folder))
                            .then(|| l.settings.manifest.clone())
                            .flatten();
                        l.probe = Some(probe(folder, l.dir.clone(), hint));
                    }
                    None => l.go(Screen::Pick),
                }
            }
            Some(folder) => act(l, Action::UseFolder(folder), exit),
            None => {
                l.quick = true;
                l.go(Screen::Pick);
            }
        }
    }
}

/// A folder (or a file in one) dropped on the window is used as the game
/// folder on the screens that pick one.
fn dropped_files(
    l: &mut Launcher,
    drops: &mut MessageReader<FileDragAndDrop>,
    exit: &mut MessageWriter<AppExit>,
) {
    for d in drops.read() {
        match d {
            FileDragAndDrop::HoveredFile { .. } => l.hover_drop = true,
            FileDragAndDrop::HoveredFileCanceled { .. } => l.hover_drop = false,
            FileDragAndDrop::DroppedFile { path_buf, .. } => {
                l.hover_drop = false;
                // A file (or folder) dropped on a mod's question is its answer.
                if let Screen::AskNeed(..) | Screen::BrowseNeed(..) = l.screen {
                    act(l, Action::UseNeed(path_buf.clone()), exit);
                    continue;
                }
                let folder = if path_buf.is_dir() {
                    path_buf.clone()
                } else {
                    path_buf.parent().map(Path::to_path_buf).unwrap_or_default()
                };
                if matches!(
                    l.screen,
                    Screen::Pick
                        | Screen::Browse(_)
                        | Screen::Problem { .. }
                        | Screen::Tests(_)
                        | Screen::Bosses(_)
                        | Screen::Guide(_)
                ) {
                    act(l, Action::UseFolder(folder), exit);
                }
            }
        }
    }
}

/// The folder check and the running part: a check's result, the part's
/// window shown and hidden, and what comes after it ends. `true` when the
/// launcher closes.
fn background_work(
    l: &mut Launcher,
    window: &mut Mut<Window>,
    winit: &mut ResMut<WinitSettings>,
    exit: &mut MessageWriter<AppExit>,
) -> bool {
    // Background work.
    let (mut finished, mut ended) = (None, None);
    match &mut l.screen {
        Screen::Check(job) => {
            if let Some(result) = job.done.lock().ok().and_then(|mut d| d.take()) {
                finished = Some((result, job.folder.clone()));
            }
        }
        Screen::Loading(run, b) => {
            if run.window_open.load(Ordering::Relaxed) && run.since_window.is_none() {
                run.since_window = Some(l.now);
            }
            // Hide once the test's window has had a moment to draw.
            if !run.hidden && run.since_window.is_some_and(|t| l.now - t > 0.6) {
                run.hidden = true;
                window.visible = false;
                audio::memory::trim_working_set();
                winit.unfocused_mode = UpdateMode::reactive_low_power(Duration::from_millis(100));
            }
            if let Ok(Some(status)) = run.child.try_wait() {
                let (lines, next, chained) = run
                    .output
                    .lock()
                    .map(|o| {
                        let next = o
                            .iter()
                            .rev()
                            .find_map(|l| l.trim().strip_prefix("kh2fm-handoff "))
                            .map(str::to_owned);
                        let chained = o.iter().rev().find_map(|l| {
                            let args = l.trim().strip_prefix(crate::save_files::NEXT_PROGRAM)?;
                            serde_json::from_str::<Vec<String>>(args).ok()
                        });
                        (failure_lines(&o), next, chained)
                    })
                    .unwrap_or_default();
                ended = Some((status, b.clone(), run.name.clone(), lines, next, chained));
            }
        }
        _ => {}
    }
    if let Some((status, b, name, lines, next, chained)) = ended {
        let next = next.as_deref().filter(|_| status.success());
        let run_of = |program: &str| TESTS.iter().position(|t| t.program == program);
        if let Some(args) = chained.filter(|_| status.success()) {
            // The room's world map row, a landing, a door, an event's end: the
            // game goes on, so the launcher stays hidden.
            let started = std::env::current_exe()
                .map_err(|e| e.to_string())
                .and_then(|exe| spawn(name.clone(), exe, args));
            match started {
                Ok(running) => l.go(Screen::Loading(running, b)),
                Err(why) => l.go(Screen::Problem {
                    title: "The next part could not start".into(),
                    lines: vec![why],
                    retry: Some(b),
                }),
            }
        } else if next == Some("Continue") {
            start_world_map(l, b);
        } else if !l.debug && matches!(next, Some("Demo" | "Title")) {
            // The attract demo is not built: the title starts again.
            start_game(l, b);
        } else if !l.debug && status.success() {
            // The game was closed.
            exit.write(AppExit::Success);
            return true;
        } else if let (Some("NewGame"), Some(room)) = (next, run_of("play")) {
            // New Game on the title continues straight into the test room.
            launch(l, &Action::Run(room), b);
        } else if next == Some("Load") {
            match start_loaded(&l.dir, &b) {
                Ok(running) => l.go(Screen::Loading(running, b)),
                Err(why) => l.go(Screen::Problem {
                    title: "The file could not start".into(),
                    lines: vec![why],
                    retry: Some(b),
                }),
            }
        } else if let (Some("Title"), Some(title)) = (next, run_of("title")) {
            // The save point's Title Screen.
            launch(l, &Action::Run(title), b);
        } else if status.success() {
            let cursor = l.cursor;
            l.go(Screen::Tests(b));
            l.cursor = cursor;
        } else {
            l.go(Screen::Problem {
                title: format!("{name} stopped with an error"),
                lines: if lines.is_empty() {
                    vec![format!("Exit status: {status}")]
                } else {
                    lines
                },
                retry: Some(b),
            });
        }
        if !matches!(l.screen, Screen::Loading(..)) {
            l.shown = true;
            window.visible = true;
            window.focused = true;
            winit.unfocused_mode =
                UpdateMode::reactive_low_power(Duration::from_secs_f64(1. / 60.));
            l.fade = 1.;
        }
    }
    if let Some((result, folder)) = finished {
        checked(l, result, &folder);
    }
    false
}

/// Keys, pads, the wheel and the mouse on the screen's rows: moving the
/// cursor, changing a setting, deciding and going back.
fn list_input(
    l: &mut Launcher,
    keys: &ButtonInput<KeyCode>,
    mouse: &ButtonInput<MouseButton>,
    pads: &Query<&Gamepad>,
    lines: f32,
    window: &mut Mut<Window>,
    exit: &mut MessageWriter<AppExit>,
) {
    // Input on lists (none while File Explorer's picker is open).
    if l.items.is_empty() || l.picker.is_some() {
        return;
    }
    let mut p = read_input(l, keys, pads, lines);
    scripted_press(l, &mut p);
    let was = l.cursor;
    if menu_screens::across(l) {
        // Choices side by side (Yes / No): left and right move between them.
        if p.side != 0 {
            move_cursor(l, p.side, p.side_fresh);
        }
    } else {
        if p.up {
            move_cursor(l, -1, p.fresh);
        }
        if p.down {
            move_cursor(l, 1, p.fresh);
        }
        // A setting's value changes with left and right, as in the
        // settings menu's rows.
        if p.side != 0
            && let Some(
                toggle @ (Action::TogglePreload | Action::ToggleNearby | Action::ToggleUpdates),
            ) = l.items.get(l.cursor).and_then(|i| i.action.clone())
        {
            l.menu.play(collection_menu::Cue::Cursor);
            act(l, toggle, exit);
        }
        if p.side != 0
            && p.side_fresh
            && let Some(Action::TouchRow(row)) =
                l.items.get(l.cursor).and_then(|i| i.action.clone())
        {
            l.menu.play(collection_menu::Cue::Cursor);
            step_touch(l, row, p.side > 0);
            let cursor = l.cursor;
            l.items = l.build_items();
            l.cursor = cursor;
        }
    }
    if p.page != 0 {
        let rows = visible_rows(l) as i32;
        let n = l.items.len() as i32;
        l.cursor = (l.cursor as i32 + p.page * rows).clamp(0, n - 1) as usize;
        keep_visible(l);
    }
    // Mouse: hover picks (only while it moves, so keys win otherwise),
    // click decides.
    let mut clicked = false;
    let touch = cfg!(target_os = "android");
    let pos = window.physical_cursor_position();
    let moved = l.mouse.is_some() && pos.is_some() && pos != l.mouse;
    l.mouse = pos;
    // The 16:9 picture within the window (bars beside it on other shapes).
    if let Some(pos) = pos
        && let Some(picture) = visual::overlay::picture_rect(window.physical_size())
    {
        let at = pos - picture.min.as_vec2();
        let size = picture.size().as_vec2();
        let (x, y) = (at.x * paint::W / size.x, at.y * paint::H / size.y);
        let rows = visible_rows(l);
        for i in l.scroll..(l.scroll + rows).min(l.items.len()) {
            let [rx, ry, rw, rh] = row_rect(l, i);
            let inside = x >= rx && x <= rx + rw + 20. && y >= ry && y <= ry + rh;
            if inside && l.items[i].action.is_some() {
                if moved && !touch {
                    l.cursor = i;
                }
                if mouse.just_pressed(MouseButton::Left) {
                    // On a phone the first tap picks the row and a second
                    // decides, so a stray tap never starts or quits.
                    clicked = !touch || l.cursor == i;
                    l.cursor = i;
                }
            }
        }
    }
    if l.cursor != was {
        l.menu.play(collection_menu::Cue::Cursor);
    }
    if mouse.just_pressed(MouseButton::Right) {
        l.menu.play(collection_menu::Cue::Back);
        back(l, exit);
        return;
    }
    if p.accept || clicked {
        match l.items.get(l.cursor).and_then(|i| i.action.clone()) {
            Some(a) => {
                let cue = match a {
                    Action::CloseGuide
                    | Action::SetPreload(false)
                    | Action::SkipNeed
                    | Action::SkipUpdate => collection_menu::Cue::Back,
                    Action::PickFolder | Action::LocateNeed | Action::ChangeNeed(_) => {
                        collection_menu::Cue::Open
                    }
                    _ => collection_menu::Cue::Decide,
                };
                l.menu.play(cue);
                act(l, a, exit);
            }
            None => l.menu.play(collection_menu::Cue::Refused),
        }
    } else if p.back {
        l.menu.play(collection_menu::Cue::Back);
        back(l, exit);
    } else if p.change && matches!(l.screen, Screen::Tests(_)) {
        l.menu.play(collection_menu::Cue::Decide);
        act(l, Action::Pick, exit);
    } else if p.guide
        && matches!(
            l.screen,
            Screen::Tests(_) | Screen::Pick | Screen::Settings(_)
        )
    {
        l.menu.play(collection_menu::Cue::Decide);
        act(l, Action::Guide, exit);
    }
}

/// `update`'s system parameters.
#[derive(SystemParam)]
struct UpdateParams<'w, 's> {
    l: ResMut<'w, Launcher>,
    time: Res<'w, Time>,
    keys: Res<'w, ButtonInput<KeyCode>>,
    mouse: Res<'w, ButtonInput<MouseButton>>,
    pads: Query<'w, 's, &'static Gamepad>,
    wheel: MessageReader<'w, 's, MouseWheel>,
    drops: MessageReader<'w, 's, FileDragAndDrop>,
    windows: Query<'w, 's, &'static mut Window, With<PrimaryWindow>>,
    winit: ResMut<'w, WinitSettings>,
    exit: MessageWriter<'w, AppExit>,
}

fn update(params: UpdateParams) {
    let UpdateParams {
        mut l,
        time,
        keys,
        mouse,
        pads,
        mut wheel,
        mut drops,
        mut windows,
        mut winit,
        mut exit,
    } = params;
    let l = &mut *l;
    let dt = time.delta_secs().min(0.1);
    l.now += dt;
    let Ok(mut window) = windows.single_mut() else {
        return;
    };
    storage_dialog(l, &mut exit);
    boot(l, &mut exit);
    if let Some(done) = l.probe.as_ref().and_then(|p| p.lock().ok()?.take()) {
        l.probe = None;
        if let Ok(b) = done {
            l.menu.load(&b.folder, b.language.as_deref());
        }
        l.go(Screen::Pick);
    }
    // File Explorer's answer.
    if let Some(answer) = l.picker.as_ref().and_then(folder_dialog::Picker::take) {
        l.picker = None;
        window.focused = true;
        match (answer, l.picking_need.take()) {
            (Some(path), Some((n, settings))) => {
                let b = match &l.screen {
                    Screen::AskNeed(b, _) | Screen::Settings(b) => Some(b.clone()),
                    _ => None,
                };
                if let Some(b) = b {
                    need_answered(l, b, n, Some(path), settings);
                }
            }
            (Some(folder), None) => act(l, Action::UseFolder(folder), &mut exit),
            (None, _) => l.menu.play(collection_menu::Cue::Back),
        }
    }
    if let Screen::Preloading(job, b) = &l.screen
        && job.is_finished()
    {
        let b = b.clone();
        start_game(l, b);
    }
    if let Screen::Updating(job, b) = &l.screen
        && let Some(result) = job.take()
    {
        let b = b.clone();
        match result.and_then(|()| update::install()) {
            // The new version is starting: this one makes room for it.
            Ok(()) => {
                exit.write(AppExit::Success);
                return;
            }
            Err(why) => l.go(Screen::UpdateFailed(b, why)),
        }
    }
    // The game opens with no launcher window: it shows only for a choice to
    // make, a problem, or a folder scan long enough to need its progress.
    // The window is the game's own and stays open (black: the loading
    // screen), so it keeps drawing frames; the launcher draws nothing on it
    // until then.
    if !l.debug && !l.shown {
        let quiet = match &l.screen {
            Screen::Boot | Screen::Loading(..) => true,
            Screen::Check(job) => !job.scanning.load(Ordering::Relaxed),
            _ => false,
        };
        if !quiet {
            l.shown = true;
            window.visible = true;
            window.focused = true;
        }
    }
    let mut lines = 0.;
    for w in wheel.read() {
        lines += match w.unit {
            MouseScrollUnit::Line => w.y,
            MouseScrollUnit::Pixel => w.y / 40.,
        };
    }
    dropped_files(l, &mut drops, &mut exit);

    if background_work(l, &mut window, &mut winit, &mut exit) {
        return;
    }
    // A test of the launcher's own chain (`KH2RW_LAUNCHER_RUN=<program>`): start
    // that entry on reaching the tests screen, close on coming back to it.
    if let Screen::Tests(b) = &l.screen
        && let Some(program) = &l.auto_run
    {
        if l.auto_started {
            exit.write(AppExit::Success);
            return;
        }
        let run = TESTS.iter().position(|t| t.program == program);
        if let Some(i) = run {
            let b = b.clone();
            l.auto_started = true;
            launch(l, &Action::Run(i), b);
        }
    }

    list_input(l, &keys, &mouse, &pads, lines, &mut window, &mut exit);
}

fn draw(
    mut l: ResMut<Launcher>,
    mut frame: ResMut<Ui2dFrame>,
    mut images: ResMut<Assets<Image>>,
    time: Res<Time>,
) {
    let l = &mut *l;
    if !l.shown {
        return;
    }
    if l.paint.is_none() {
        match Paint::new(&mut images, &mut frame) {
            Ok(p) => l.paint = Some(p),
            Err(e) => {
                eprintln!("Launcher drawing unavailable: {e}");
                return;
            }
        }
    }
    let dt = time.delta_secs().min(0.1);
    l.fade = (l.fade - dt * 4.).max(0.);
    for (i, g) in l.glow.iter_mut().enumerate() {
        let want = (i == l.cursor) as u8 as f32;
        *g += (want - *g) * (1. - (-dt * 18.).exp());
    }
    let mut paint = l.paint.take().expect("paint");
    let (p, f) = (&mut paint, &mut *frame);
    if l.menu.ready(&mut images, f) {
        menu_screens::draw(l, p, f, dt);
    } else if l.menu.waiting() && l.now - l.entered < ART_WAIT {
        // Black for the moment the install's menus take to read.
        l.fade = 1.;
    } else {
        draw_plain(l, p, f);
    }
    overlays(l, p, f);
    p.flush(&mut images, f);
    l.paint = Some(paint);
}

/// The plain look: before the install's own menus are read.
fn draw_plain(l: &mut Launcher, p: &mut Paint, f: &mut Ui2dFrame) {
    let (top, bottom) = (rgba(0x0b0f1a, 1.), rgba(0x05070c, 1.));
    p.rect(
        f,
        [0., 0., paint::W, paint::H],
        [top, top, bottom, bottom],
        false,
    );
    let heading = match &l.screen {
        Screen::Boot => String::new(),
        Screen::Guide(_) => "CONTROLS".into(),
        Screen::Pick if l.quick => "QUICK START".into(),
        Screen::Browse(None) => browse_heading().to_uppercase(),
        Screen::Pick | Screen::Browse(_) => "GAME FOLDER".into(),
        Screen::Ask(_) => "QUICK START".into(),
        Screen::AskNeed(..) => "MOD FILES".into(),
        Screen::BrowseNeed(None, ..) => browse_heading().to_uppercase(),
        Screen::BrowseNeed(_, _, n, _) => n.need.title.to_uppercase(),
        Screen::Settings(_) => "SETTINGS".into(),
        Screen::Preloading(..) => "PRELOADING".into(),
        Screen::Update(..) => "UPDATE".into(),
        Screen::Updating(..) => "UPDATING".into(),
        Screen::UpdateFailed(..) => UPDATE_FAILED.to_uppercase(),
        Screen::Check(_) => "CHECKING THE GAME".into(),
        Screen::Tests(_) => "TESTS".into(),
        Screen::Bosses(_) => "BOSSES".into(),
        Screen::Loading(..) => "LOADING".into(),
        Screen::Problem { title, .. } => title.to_uppercase(),
        Screen::Storage { up: true, .. } => String::new(),
        Screen::Storage { .. } => "GAME FILES".into(),
    };
    if !heading.is_empty() {
        let heading = p.fit(Face::Heading, BANNER_TEXT, &heading, 900.);
        let [x, y, w, h] = BANNER;
        let w = w.max(p.measure(Face::Heading, BANNER_TEXT, &heading) + 150.);
        p.plate(
            f,
            [x - 40., y, w + 40., h],
            h / 2.,
            0.,
            [rgba(ACCENT, 1.); 4],
            false,
        );
        let ink = TEXT;
        p.text(
            f,
            Face::Heading,
            BANNER_TEXT,
            [x + 96., y + (h - BANNER_TEXT * 1.3) / 2.],
            0.,
            &heading,
            [rgba(ink, 1.); 2],
            0.,
        );
    }
    let ink = |c: u32| [rgba(c, 1.); 2];
    let mut y = ROW_TOP;
    // What a screen says above its list.
    let mut say = |p: &mut Paint, f: &mut Ui2dFrame, text: &str, color: u32| {
        for line in wrap(p, Face::Body, 19., text, paint::W - 2. * ROW_X) {
            p.text(f, Face::Body, 19., [ROW_X, y], 0., &line, ink(color), 0.);
            y += 27.;
        }
        y += 6.;
    };
    match &l.screen {
        Screen::Pick if l.quick => say(
            p,
            f,
            "Step 1 of 2. Select the folder KINGDOM HEARTS -HD 1.5+2.5 ReMIX- is installed in.",
            INK,
        ),
        Screen::Browse(Some(path)) | Screen::BrowseNeed(Some(path), ..) => {
            say(p, f, &plain(path), MUTED)
        }
        Screen::AskNeed(_, n) => say(
            p,
            f,
            &format!("{} needs {}. Locate it or skip.", n.mod_name, n.need.title),
            INK,
        ),
        Screen::Ask(_) => {
            say(p, f, "Step 2 of 2. Preload all assets for less lag?", INK);
        }
        Screen::Update(_, release) => say(p, f, &update_question(release), INK),
        Screen::Updating(job, _) => {
            let (t, line) = update_progress(job);
            progress(p, f, ROW_TOP, t, &line);
        }
        Screen::UpdateFailed(_, why) => {
            for line in [why, UPDATE_FAILED_HELP] {
                say(p, f, line, INK);
            }
        }
        Screen::Problem { lines, .. }
        | Screen::Storage {
            lines, up: false, ..
        } => {
            for line in lines {
                say(p, f, line, INK);
            }
        }
        Screen::Check(job) => check_screen(job, p, f),
        Screen::Preloading(job, _) => preload_screen(job, p, f),
        Screen::Loading(..) => {
            let dots = ".".repeat(1 + (l.now * 3.) as usize % 3);
            p.text(
                f,
                Face::Body,
                20.,
                [ROW_X, ROW_TOP],
                0.,
                &dots,
                ink(INK),
                0.,
            );
        }
        Screen::Guide(_) => guide(p, f),
        _ => {}
    }
    if !matches!(
        l.screen,
        Screen::Boot | Screen::Check(_) | Screen::Loading(..) | Screen::Storage { up: true, .. }
    ) {
        list(l, p, f);
        footer(l, p, f);
    }
}

/// What covers any screen: the folder picker's note, a drop, the fade.
fn overlays(l: &Launcher, p: &mut Paint, f: &mut Ui2dFrame) {
    let ink = |c: u32| [rgba(c, 1.); 2];
    if l.picker.is_some() {
        p.rect(
            f,
            [0., 0., paint::W, paint::H],
            [rgba(0x000000, 0.7); 4],
            false,
        );
        p.text(
            f,
            Face::Body,
            22.,
            [paint::W / 2., 340.],
            0.5,
            if l.picking_need.is_some() {
                "Choose the file in the window that opened"
            } else {
                "Choose the game folder in the window that opened"
            },
            ink(TEXT),
            0.,
        );
    }
    if l.hover_drop {
        p.rect(
            f,
            [0., 0., paint::W, paint::H],
            [rgba(0x000000, 0.7); 4],
            false,
        );
        p.text(
            f,
            Face::Heading,
            30.,
            [paint::W / 2., 340.],
            0.5,
            "Drop to use this game folder",
            ink(TEXT),
            0.,
        );
    }
    if l.fade > 0. {
        p.rect(
            f,
            [0., 0., paint::W, paint::H],
            [rgba(0x000000, l.fade); 4],
            false,
        );
    }
}

/// The lines a screen writes above its list.
fn said_lines(l: &Launcher) -> usize {
    match &l.screen {
        Screen::Pick if l.quick => 2,
        Screen::Browse(Some(_))
        | Screen::BrowseNeed(Some(_), ..)
        | Screen::Ask(_)
        | Screen::Update(..) => 1,
        Screen::Updating(..) => 2,
        Screen::UpdateFailed(_, why) => 3 + why.len() / 90,
        Screen::AskNeed(..) => 2,
        Screen::Problem { lines, .. } => {
            lines.len() + lines.iter().filter(|s| s.len() > 90).count()
        }
        Screen::Storage { up: true, .. } => 0,
        Screen::Storage { lines, .. } => lines.iter().map(|s| s.len() / 90 + 1).sum(),
        Screen::Preloading(..) => 3,
        _ => 0,
    }
}

fn list_top(l: &Launcher) -> f32 {
    match &l.screen {
        Screen::Guide(_) => GUIDE_LIST_TOP,
        _ => ROW_TOP + 33. * said_lines(l) as f32 + if said_lines(l) > 0 { 12. } else { 0. },
    }
}

/// The bars and their labels, each row's setting right of its bar, the
/// pointing hand at the cursor's.
fn list(l: &Launcher, p: &mut Paint, f: &mut Ui2dFrame) {
    let rows = visible_rows(l);
    for i in l.scroll..(l.scroll + rows).min(l.items.len()) {
        let item = &l.items[i];
        let on = i == l.cursor;
        let enabled = item.action.is_some();
        let [x, y, w, h] = row_rect(l, i);
        let alpha = if enabled { 1. } else { 0.55 };
        let (edge, fill) = if on {
            (ACCENT, ACCENT_DEEP)
        } else {
            (0x1a2234, 0x121826)
        };
        p.plate(f, [x, y, w, h], 8., 0., [rgba(edge, alpha); 4], false);
        p.plate(
            f,
            [x + 2., y + 2., w - 4., h - 4.],
            6.,
            0.,
            [rgba(fill, alpha); 4],
            false,
        );
        let color = match (enabled, on) {
            (false, _) => INK_DIM,
            (true, true) => TEXT,
            (true, false) => INK,
        };
        let label = p.fit(Face::Body, ROW_TEXT, &item.label, w - 56.);
        p.text(
            f,
            Face::Body,
            ROW_TEXT,
            [x + 30., y + (h - ROW_TEXT * 1.33) / 2.],
            0.,
            &label,
            [rgba(color, 1.); 2],
            0.,
        );
        if let Some(tag) = item.tag.as_deref() {
            p.text(
                f,
                Face::Body,
                ROW_TEXT,
                [VALUE_X, y + (h - ROW_TEXT * 1.33) / 2.],
                0.,
                tag,
                [rgba(if on { GOLD } else { INK }, 1.); 2],
                0.,
            );
        }
        if on {
            let (px, py) = (x + 8., y + h / 2.);
            triangle(
                f,
                p,
                [[px - 18., py - 8.], [px - 18., py + 8.], [px, py]],
                rgba(TEXT, 1.),
            );
        }
    }
    let c = rgba(INK, 0.8);
    let mid = ROW_X + ROW_W / 2.;
    if l.scroll > 0 {
        let y = list_top(l) - 12.;
        triangle(
            f,
            p,
            [[mid - 9., y + 4.], [mid + 9., y + 4.], [mid, y - 5.]],
            c,
        );
    }
    if l.scroll + rows < l.items.len() {
        let y = ROW_BOTTOM + 8.;
        triangle(
            f,
            p,
            [[mid - 9., y - 4.], [mid + 9., y - 4.], [mid, y + 5.]],
            c,
        );
    }
}

pub fn triangle(f: &mut Ui2dFrame, p: &Paint, pts: [[f32; 2]; 3], c: Rgba) {
    let at = |[x, y]: [f32; 2]| paint::to_layout(x, y);
    f.draws.push((
        p.white,
        vec![data::sprite_sequence::Quad {
            corners: [at(pts[0]), at(pts[1]), at(pts[2]), at(pts[1])],
            uv: [1, 1, 3, 3],
            colors: [c; 4],
            blend: 0,
        }],
    ));
}

/// The cursor's description under a gold rule, and the keys.
fn footer(l: &Launcher, p: &mut Paint, f: &mut Ui2dFrame) {
    p.rect(
        f,
        [ROW_X, DESCRIPTION_Y - 12., paint::W - 2. * ROW_X, 1.],
        [rgba(0x5d6880, 1.); 4],
        false,
    );
    let description = l
        .items
        .get(l.cursor)
        .and_then(|i| i.detail.clone())
        .unwrap_or_default();
    let mut y = DESCRIPTION_Y;
    for line in wrap(p, Face::Body, 18., &description, paint::W - 2. * ROW_X)
        .into_iter()
        .take(2)
    {
        p.text(
            f,
            Face::Body,
            18.,
            [ROW_X, y],
            0.,
            &line,
            [rgba(INK, 1.); 2],
            0.,
        );
        y += 24.;
    }
    let hints = match l.screen {
        Screen::Tests(_) => {
            "Enter / A  start      F2 / Y  change folder      F1  controls      Esc / B  quit"
        }
        Screen::Pick | Screen::Settings(_) => {
            "Enter / A  decide      F1  controls      Esc / B  back"
        }
        Screen::Preloading(..) => "Enter / A  skip",
        Screen::Updating(..) => "Enter / A  cancel",
        _ => "Enter / A  decide      Esc / B  back",
    };
    p.text(
        f,
        Face::Body,
        15.,
        [paint::W - ROW_X, HINTS_Y],
        1.,
        hints,
        [rgba(FAINT, 1.); 2],
        0.,
    );
    if let Screen::Tests(b) | Screen::Settings(b) = &l.screen {
        let build = b
            .build_id
            .as_deref()
            .map_or_else(String::new, |id| format!("build {id}"));
        p.text(
            f,
            Face::Body,
            15.,
            [ROW_X, HINTS_Y],
            0.,
            &build,
            [rgba(FAINT, 1.); 2],
            0.,
        );
    }
}

/// Action, keyboard, controller (the room's bindings, `input::read_devices`).
const GUIDE_CONTROLS: [[&str; 3]; 10] = [
    ["Move", "WASD", "Left stick"],
    ["Walk", "Hold Left Alt", "Tilt slightly"],
    ["Camera", "Mouse", "Right stick"],
    ["Attack", "Enter, left click", "A"],
    ["Jump", "Space", "B"],
    ["Guard", "Right Shift, right click", "X"],
    ["Talk", "F", "Y"],
    ["Shortcuts", "Hold Left Shift", "LB"],
    ["Pause", "Esc", "Start"],
    ["Settings", "Hold Shift as the game starts", ""],
];

fn guide(p: &mut Paint, f: &mut Ui2dFrame) {
    let columns = [ROW_X + 30., ROW_X + 250., ROW_X + 580.];
    for (x, head) in columns.iter().zip(["", "Keyboard", "Controller"]) {
        p.text(
            f,
            Face::Body,
            16.,
            [*x, ROW_TOP],
            0.,
            head,
            [rgba(MUTED, 1.); 2],
            0.,
        );
    }
    for (row, cells) in GUIDE_CONTROLS.iter().enumerate() {
        let y = ROW_TOP + 32. + row as f32 * 32.;
        for ((x, cell), color) in columns.iter().zip(cells).zip([TEXT, INK, INK]) {
            p.text(
                f,
                Face::Body,
                18.,
                [*x, y],
                0.,
                cell,
                [rgba(color, 1.); 2],
                0.,
            );
        }
    }
}

/// A progress bar under `line`, at `y`.
fn progress(p: &mut Paint, f: &mut Ui2dFrame, y: f32, t: f32, line: &str) {
    let bar = [ROW_X, y, paint::W - 2. * ROW_X, 6.];
    p.rect(f, bar, [rgba(0x1a1a1a, 0.9); 4], false);
    p.rect(
        f,
        [bar[0], bar[1], bar[2] * t.clamp(0., 1.), bar[3]],
        [rgba(GOLD, 1.); 4],
        false,
    );
    p.text(
        f,
        Face::Body,
        18.,
        [ROW_X, y + 18.],
        0.,
        line,
        [rgba(INK, 1.); 2],
        0.,
    );
}

fn gb(b: u64) -> f64 {
    b as f64 / (1u64 << 30) as f64
}

fn mb(b: u64) -> f64 {
    b as f64 / 1e6
}

const UPDATE_FAILED: &str = "The update did not go in";
const UPDATE_FAILED_HELP: &str = "This version still works, and the update is offered again another time. It can also be downloaded from the project's Releases page on GitHub.";

fn update_question(release: &update::Release) -> String {
    format!(
        "Version {} is out (this is {}). Update now?",
        release.version(),
        env!("CARGO_PKG_VERSION")
    )
}

/// How far the update's download is, and in words.
fn update_progress(job: &update::Download) -> (f32, String) {
    let done = job.done_bytes.load(Ordering::Relaxed);
    let t = done as f32 / job.total_bytes.max(1) as f32;
    let line = format!(
        "Downloading the new version: {:.0}%  ({:.0} of {:.0} MB)",
        t * 100.,
        mb(done),
        mb(job.total_bytes)
    );
    (t, line)
}

pub fn check_screen(job: &Job, p: &mut Paint, f: &mut Ui2dFrame) {
    let path = p.fit(Face::Body, 18., &plain(&job.folder), paint::W - 2. * ROW_X);
    p.text(
        f,
        Face::Body,
        18.,
        [ROW_X, ROW_TOP],
        0.,
        &path,
        [rgba(INK, 1.); 2],
        0.,
    );
    if !job.scanning.load(Ordering::Relaxed) {
        return;
    }
    let (done, total) = (
        job.progress.load(Ordering::Relaxed),
        job.total.load(Ordering::Relaxed).max(1),
    );
    let t = done as f32 / total as f32;
    let line = format!(
        "Reading the game files once: {:.0}%  ({:.1} of {:.1} GB)",
        t * 100.,
        gb(done),
        gb(total)
    );
    progress(p, f, ROW_TOP + 50., t, &line);
}

fn preload_screen(job: &crate::preload::Preload, p: &mut Paint, f: &mut Ui2dFrame) {
    p.text(
        f,
        Face::Body,
        19.,
        [ROW_X, ROW_TOP],
        0.,
        "Reading the game files so they load without a pause.",
        [rgba(INK, 1.); 2],
        0.,
    );
    let done = job.done_bytes.load(Ordering::Relaxed);
    let mut line = format!(
        "{:.0}%  ({:.1} of {:.1} GB)",
        job.progress() * 100.,
        gb(done),
        gb(job.total_bytes)
    );
    if job.skipped_bytes > 0 {
        line.push_str(&format!(
            "   {:.1} GB left out to fit this PC's memory",
            gb(job.skipped_bytes)
        ));
    }
    progress(p, f, ROW_TOP + 44., job.progress(), &line);
}

/// Opens the launcher window. Returns when it closes.
pub fn landing_room_config_named(
    arena: &std::path::Path,
    world: &str,
    start: (u8, u8),
    programs: Option<[i16; 3]>,
    story: &[[u32; 2]],
    name: &str,
) -> Result<std::path::PathBuf, String> {
    install::landing_room_config_named(arena, world, start, programs, story, name)
}

/// Started without arguments: the game (`KH2RW_TESTS`: the test list).
pub fn main() -> std::process::ExitCode {
    // The launcher's own chain test (`KH2RW_LAUNCHER_RUN`) runs from the list.
    main_with(visual::env::is_set("KH2RW_TESTS") || visual::env::is_set("KH2RW_LAUNCHER_RUN"))
}

/// The launcher; `debug` keeps the test list (`kh2fm --tests`). It is the
/// first part of the game's one window (`crate::host`).
pub fn main_with(debug: bool) -> std::process::ExitCode {
    crate::host::exit_code(crate::host::run(
        crate::host::Request::Launcher(LauncherOptions {
            tests: debug,
            problem: None,
        }),
        crate::host::Boot {
            visible: true,
            // The whole-flow chain test stays behind the owner's windows.
            unattended: crate::save_files::chain_test(),
            prepare: crate::host::prepare,
        },
    ))
}

/// The launcher's options: the test list, or the reason the game came back.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LauncherOptions {
    /// `--tests`: the developer test list.
    pub tests: bool,
    /// `--problem <why>`: the game came back because a part could not load.
    pub problem: Option<String>,
}

impl LauncherOptions {
    /// The launcher back with the reason a part could not load.
    pub fn problem(why: &str) -> crate::host::Request {
        crate::host::Request::Launcher(Self {
            tests: false,
            problem: Some(why.to_owned()),
        })
    }

    /// `launcher`'s command line (other arguments are left alone, as
    /// before).
    pub fn from_args(args: &[PathBuf]) -> Self {
        Self {
            tests: args.iter().any(|a| a == "--tests"),
            problem: args
                .iter()
                .position(|a| a == "--problem")
                .and_then(|i| args.get(i + 1))
                .map(|why| why.to_string_lossy().into_owned()),
        }
    }
}

/// The launcher as a part: the test list, or the reason the game came back
/// (`LauncherOptions`).
pub fn prepare(options: LauncherOptions) -> Result<crate::host::Part, Box<dyn std::error::Error>> {
    let LauncherOptions {
        tests: debug,
        problem,
    } = options;
    let dir = install::data_dir();
    // The first open makes the folders and files the game keeps.
    static FIRST_FILES: std::sync::Once = std::sync::Once::new();
    FIRST_FILES.call_once(|| {
        for made in install::make_first_files(&dir) {
            eprintln!("Made {made}");
        }
    });
    let settings = install::load_settings(&dir);
    // Once a run (the launcher comes back after a problem), and not for the
    // developer's test list or an unattended run.
    static CHECKED: AtomicBool = AtomicBool::new(false);
    let mut check = None;
    if !CHECKED.swap(true, Ordering::Relaxed) {
        update::clean_up();
        if settings.updates_on() && !debug && !crate::save_files::chain_test() {
            check = update::Check::start(&dir);
        }
    }
    crate::touch_controls::set_mode(settings.touch_controls);
    visual::touch_settings::set(settings.touch);
    let quiet_settings = settings.guide_seen && settings.game_folder.is_some() && problem.is_none();
    if !debug {
        crate::sandbox::enable();
    }
    let screen = match problem {
        Some(why) => {
            let mut lines = vec![why];
            // A mod's file may be what a part could not read.
            let mods = crate::mods::applied();
            if !mods.is_empty() {
                let names: Vec<&str> = mods.iter().map(|(_, name)| name.as_str()).collect();
                lines.push(format!(
                    "Mods are on: {}. If this keeps happening, turn them off on the title's Mods screen, or take them out of {}.",
                    names.join(", "),
                    crate::mods::mods_dir().display()
                ));
            }
            Screen::Problem {
                title: "The game could not go on".into(),
                lines,
                retry: None,
            }
        }
        None => match STORAGE_NOTICE.lock().ok().and_then(|mut n| n.take()) {
            Some(n) => Screen::Storage {
                lines: n.lines,
                allow: n.allow,
                dialog: n.dialog,
                up: false,
            },
            None => Screen::Boot,
        },
    };
    let launcher = Launcher {
        dir,
        settings,
        supported: None,
        detected: Vec::new(),
        viewers: Vec::new(),
        screen,
        items: Vec::new(),
        cursor: 0,
        scroll: 0,
        glow: Vec::new(),
        entered: 0.,
        now: 0.,
        fade: 1.,
        hover_drop: false,
        repeat: None,
        repeat_x: None,
        probe: None,
        presses: 0,
        pressed_at: 0.,
        mouse: None,
        paint: None,
        auto_run: visual::env::var("KH2RW_LAUNCHER_RUN").map(str::to_owned),
        auto_started: false,
        // A remembered folder past the guide starts the game with nothing
        // of the launcher drawn.
        shown: debug || !(quiet_settings),
        debug,
        quick: false,
        to_settings: false,
        picker: None,
        picking_need: None,
        needs: Vec::new(),
        update: check,
        menu: collection_menu::CollectionMenu::default(),
    };
    Ok(crate::host::Part::new(
        format!("Kingdom Hearts II Re:Written {}", env!("CARGO_PKG_VERSION")),
        move |app| {
            app.insert_resource(launcher)
                .insert_resource(ClearColor(Color::BLACK))
                .insert_resource(WinitSettings::game())
                .insert_resource(visual::frame_limit::FrameLimit::new(
                    visual::frame_limit::ORIGINAL_FPS,
                ))
                .add_systems(Update, ((update, draw).chain(), screenshot, close));
        },
    ))
}

/// The window's close button ends the launcher.
fn close(
    mut closed: MessageReader<bevy::window::WindowCloseRequested>,
    mut exit: MessageWriter<AppExit>,
) {
    if closed.read().count() > 0 {
        exit.write(AppExit::Success);
    }
}

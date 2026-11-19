//! The Mythril Workshop (a working title; docs/creator-kit.md): one window
//! to make, test, manage and share mods for the game. Four places, Home,
//! Library, Studio and Share, with Settings, behind one shell: a sidebar, a
//! top bar with the project, the profile, search (Ctrl+K) and Play, and a
//! status bar. The Studio is the Creator Kit's workspace: the project's
//! things on the left, a preview and an attack's timeline in the middle,
//! the selected thing's properties on the right. Pick-lists are read from
//! the installed game; every change is written to the recipe file at once,
//! kept in the history and checked against the game. Play starts the game
//! with the project (in the Studio) or the active profile. It draws with
//! the launcher's painter (the system's fonts, no game picture) and runs
//! nothing from a mod. [rewrite design: the original has no such tool]
mod actions;
mod draw;
mod home;
mod library;
mod pages;
mod settings;
mod setup;
mod share;
mod shell;
mod theme;
mod tools;
mod workshop;

use crate::launcher::paint::{self, Paint};
use bevy::app::AppExit;
use bevy::input::ButtonState;
use bevy::input::keyboard::{Key, KeyboardInput};
use bevy::input::mouse::{MouseScrollUnit, MouseWheel};
use bevy::prelude::*;
use bevy::window::PrimaryWindow;
use creator::game::{AnimationInfo, AttackInfo, Game, SpellInfo};
use creator::{kit, recipe, tables};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::mpsc::{Receiver, Sender, channel};
use visual::overlay::Ui2dFrame;

/// A step into a recipe's block: a key, or a place in a list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Seg {
    Key(&'static str),
    At(usize),
}

/// Where a row's value goes: one place in a file, or (a pick of several
/// values at once) keys laid over the file's block.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Target {
    Key(PathBuf, Vec<Seg>),
    Merge(PathBuf),
    /// The whole recipe, replaced (a new item picked for an item recipe).
    Whole(PathBuf),
    /// A list in the recipe, added to.
    Push(PathBuf, &'static str),
    /// A new recipe of this kind in this mod, made from the choice.
    Create(PathBuf, &'static str),
}

impl Target {
    fn file(&self) -> &Path {
        match self {
            Target::Key(file, _)
            | Target::Merge(file)
            | Target::Whole(file)
            | Target::Push(file, _)
            | Target::Create(file, _) => file,
        }
    }
}

/// One choice of a pick-list.
#[derive(Clone, Debug, PartialEq)]
pub struct Opt {
    pub label: String,
    pub detail: String,
    pub value: Value,
}

/// What is selected: its properties are shown.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Sel {
    None,
    Mod(PathBuf),
    Attack(PathBuf),
    Hit(PathBuf, usize),
    Spell(PathBuf),
    Item(PathBuf),
    Text(PathBuf),
}

#[derive(Clone, Debug, PartialEq)]
pub enum Act {
    NewMod,
    NewAttack(PathBuf),
    NewSpell(PathBuf),
    NewItem(PathBuf),
    NewText(PathBuf),
    Test(PathBuf),
    Pack(PathBuf),
    OpenFolder(PathBuf),
    AddHit(PathBuf),
    DeleteHit(PathBuf, usize),
    DeleteFile(PathBuf),
    ToggleUnlock(PathBuf),
    /// Another of the game's texts into a text recipe.
    AddText(PathBuf),
    /// A pick-list's choice.
    Choose(Target, Value),
}

#[derive(Clone, Debug, PartialEq)]
pub enum Kind {
    /// A heading; the cursor passes over it.
    Head,
    Go(Sel),
    Do(Act),
    /// Typed text of at most so many characters; with the flag, text that
    /// is a whole number is kept as a number.
    Text(Target, usize, bool),
    Number {
        target: Target,
        step: f64,
        range: [f64; 2],
        whole: bool,
        /// The value Left and Right start from when the file has none.
        base: f64,
        /// Delete takes the value out of the file.
        clear: bool,
        /// A list the value sits in, made with this content when missing.
        parent: Option<(Vec<Seg>, Value)>,
    },
    /// Not set, yes or no.
    Tri(Target),
    Pick {
        title: String,
        options: Vec<Opt>,
        target: Target,
    },
}

#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub label: String,
    pub value: String,
    pub help: String,
    pub kind: Kind,
}

/// What the installed game has to build from.
#[derive(Default)]
pub struct GameData {
    pub attacks: Vec<AttackInfo>,
    pub animations: Vec<AnimationInfo>,
    pub spells: Vec<SpellInfo>,
    pub abilities: Vec<creator::game::AbilityInfo>,
    pub items: Vec<creator::game::ItemInfo>,
    pub texts: Vec<(u16, String)>,
}

/// One line of the explorer.
struct Node {
    depth: u8,
    label: String,
    kind: NodeKind,
    /// The recipe does not read right as written.
    mistake: bool,
}

enum NodeKind {
    /// A mod, open or shut.
    Mod(PathBuf, bool),
    Group,
    Open(Sel),
    Do(Act),
}

/// An open pick-list.
struct Pick {
    title: String,
    options: Vec<Opt>,
    target: Target,
    filter: String,
    cursor: usize,
    scroll: usize,
}

impl Pick {
    /// The choices the typed text leaves.
    fn shown(&self) -> Vec<&Opt> {
        let wanted = self.filter.to_lowercase();
        self.options
            .iter()
            .filter(|o| {
                wanted.is_empty()
                    || o.label.to_lowercase().contains(&wanted)
                    || o.detail.to_lowercase().contains(&wanted)
            })
            .collect()
    }
}

/// What is being typed, and for what.
struct Typing {
    text: String,
    most: usize,
    purpose: Purpose,
}

enum Purpose {
    Field(Target, bool),
    Number(usize),
    NewMod,
    NewAttack(PathBuf),
    NewSpell(PathBuf),
    /// One of the Workshop's own fields (search, Share, profiles).
    Ws(Field),
}

/// The Workshop's own fields typed into.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Field {
    LibrarySearch,
    AssetSearch,
    ShareTitle,
    ShareDescription,
    ShareVersion,
    ShareChangelog,
    ShareTag,
    ShareDependency,
    ShareAuthor,
    ProfileName,
    ProfileRename,
    ProfileCode,
    ProjectName,
}

impl Purpose {
    /// The question a new thing's name is asked with (none: the text goes
    /// into the row or field it belongs to).
    fn asks(&self) -> Option<&'static str> {
        match self {
            Purpose::NewMod => Some("Name of the new project"),
            Purpose::NewAttack(_) => Some("Name of the new attack"),
            Purpose::NewSpell(_) => Some("Name of the new spell"),
            Purpose::Ws(Field::ProfileName) => Some("Name of the new profile"),
            Purpose::Ws(Field::ProfileRename) => Some("New name of this profile"),
            Purpose::Ws(Field::ProfileCode) => Some("Paste a profile code (Ctrl+V)"),
            Purpose::Ws(Field::ProjectName) => Some("Name of the new project"),
            Purpose::Ws(Field::ShareChangelog) => Some("What changed in this version? (one line)"),
            _ => None,
        }
    }
}

/// A hit's bar held by the mouse on the timeline: its start, its end or
/// the whole bar.
struct Drag {
    file: PathBuf,
    index: usize,
    part: u8,
    /// Frames from the bar's start to where it was taken.
    grab: f32,
    frames: [i32; 2],
    moved: bool,
}

/// The mouse this frame, in the 1280x720 design space.
#[derive(Clone, Copy, Default)]
struct Mouse {
    at: Option<[f32; 2]>,
    pressed: bool,
    down: bool,
    released: bool,
    right: bool,
    wheel: f32,
}

/// A recipe for the worker to check against the game: its number (the
/// newest asked wins), kind, mod name, file stem and text.
type CheckJob = (u64, &'static str, String, String, Vec<u8>);

enum FromWorker {
    Game(Result<GameData, String>),
    Checked(u64, Option<String>),
}

/// The Workshop's places.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    Setup,
    Home,
    Library,
    Studio,
    Share,
    Settings,
}

/// The Studio's tools.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tool {
    Project,
    Assets,
    Log,
    Models,
}

/// A start from a template.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Template {
    Attack,
    Spell,
    Keyblade,
    Text,
    Blank,
}

/// Everything a click, Enter or the palette can do outside the Studio's
/// own rows.
#[derive(Clone, Debug, PartialEq)]
pub enum Ui {
    Go(Place),
    Play,
    StopGame,
    ReloadGame,
    HideGameCard,
    Palette,
    ProfileMenu,
    Choice(usize),
    CloseOverlay,
    /// Start typing into one of the Workshop's fields.
    Type(Field),
    // First run.
    SetupUse(usize),
    SetupBrowse,
    SetupCheck,
    SetupNext,
    SetupBack,
    SetupFirstMod,
    SetupLibrary,
    // Home.
    Resume,
    Use(Template),
    DismissTip(String),
    // Library.
    LibSelect(String),
    /// A card's handle taken to reorder it.
    LibGrab(String),
    LibToggle(String),
    LibMove(String, i32),
    LibGrid(bool),
    LibFilter(Option<String>),
    LibInstall,
    LibRemove(String),
    LibOpen(PathBuf),
    LibLetWin(String, String),
    LibKeep(String, String),
    InstallYes(bool),
    InstallNo,
    ProfileSwitch(String),
    ProfileNew,
    ProfileDuplicate,
    ProfileRename,
    ProfileDelete,
    ProfileExport,
    ProfileImport,
    RestorePoint(PathBuf),
    Points,
    Verify,
    Repair,
    // Studio.
    Tool(Tool),
    StudioNew,
    Before(bool),
    Undo,
    Redo,
    History,
    RevertTo(usize),
    Raw(bool),
    Kit(Act),
    Select(Sel),
    AssetPick(usize),
    AssetUse(usize),
    AssetKind(Option<u8>),
    CopyLog,
    // Share.
    ShareProject(PathBuf),
    ShareChooseProject,
    ShareCover,
    ShareShots,
    ShareShotRemove(usize),
    ShareTagToggle(String),
    ShareDependencyRemove(usize),
    ShareVisibility(bool),
    ShareBump,
    ShareExport,
    ShareOpenExport,
    // Settings.
    Motion(workshop::Motion),
    Sound(bool),
    Advanced(bool),
    TextSize(i32),
    OpenModsFolder,
    RerunSetup,
    // Overlays.
    ToastUndo,
    ErrorCopy,
    ErrorFix(Box<Ui>),
}

/// One choice of the palette or a menu.
#[derive(Clone)]
pub struct Choice {
    pub label: String,
    pub detail: String,
    pub icon: theme::Icon,
    pub act: Ui,
}

/// The palette (Ctrl+K) or a small menu.
pub struct Chooser {
    pub title: String,
    pub filter: String,
    pub choices: Vec<Choice>,
    pub cursor: usize,
    pub scroll: usize,
    /// Typing narrows it.
    pub search: bool,
    /// Where it opens (a menu under its button); None: the palette's place.
    pub at: Option<[f32; 2]>,
}

impl Chooser {
    pub fn shown(&self) -> Vec<&Choice> {
        let wanted = self.filter.to_lowercase();
        self.choices
            .iter()
            .filter(|c| {
                wanted.is_empty()
                    || c.label.to_lowercase().contains(&wanted)
                    || c.detail.to_lowercase().contains(&wanted)
            })
            .collect()
    }
}

/// A brief note at the bottom right, with Undo where it can be undone.
pub struct Toast {
    pub text: String,
    pub undo: Option<Undo>,
    pub at: f32,
}

#[derive(Clone)]
pub enum Undo {
    /// Back to a restore point.
    Point(PathBuf),
    /// The Studio's last change.
    Studio,
}

/// A problem in three lines: what happened, why, and a fix.
pub struct ErrorCard {
    pub what: String,
    pub why: String,
    pub fix: Option<(String, Ui)>,
    pub details: String,
}

/// The game, started by Play.
pub struct GameRun {
    pub child: std::process::Child,
    /// What was started, in words.
    pub what: String,
    /// The project it was started with (none: the profile).
    pub project: Option<PathBuf>,
    pub log: std::sync::Arc<Mutex<std::collections::VecDeque<String>>>,
    pub started: f32,
    pub card: bool,
    /// The game's arguments, to start it again (Reload changes).
    pub args: Vec<std::ffi::OsString>,
}

/// One change in the Studio's history: the file and what it held before
/// (none: it was not there).
pub struct Change {
    pub file: PathBuf,
    pub before: Option<Vec<u8>>,
    pub at: std::time::SystemTime,
}

/// The first run's three steps.
pub struct Setup {
    pub step: u8,
    pub found: Vec<PathBuf>,
    pub chosen: Option<PathBuf>,
    pub job: Option<crate::launcher::Job>,
    /// The check's result: the game's build, or why not.
    pub result: Option<Result<String, String>>,
}

#[derive(Resource)]
struct Kit {
    mods_dir: PathBuf,
    /// Where `mods.json` and the Workshop's own file are kept.
    state_dir: PathBuf,
    /// The mods shown open in the explorer.
    open: Vec<PathBuf>,
    sel: Sel,
    tree: Vec<Node>,
    tree_scroll: usize,
    /// The selected thing's properties, and the cursor among them.
    rows: Vec<Row>,
    cursor: usize,
    scroll: usize,
    pick: Option<Pick>,
    typing: Option<Typing>,
    drag: Option<Drag>,
    /// What the last action said.
    said: String,
    /// The game's lists, or why there are none (yet).
    game: GameData,
    game_note: String,
    to_worker: Mutex<Sender<CheckJob>>,
    from_worker: Mutex<Receiver<FromWorker>>,
    /// The shown recipe's check: its number, and the problem found.
    asked: u64,
    problem: Option<String>,
    checking: bool,
    /// A delete pressed once.
    armed: Option<PathBuf>,
    now: f32,
    dt: f32,
    repeat: Option<(i32, i32, f32)>,
    mouse: Mouse,
    paint: Option<Paint>,
    /// [Test] Keys and clicks played by themselves (`KH2RW_CREATOR_KEYS`),
    /// and when the next is due.
    script: Vec<String>,
    script_at: f32,
    // The Workshop.
    place: Place,
    store: workshop::Store,
    library: Option<workshop::Library>,
    lib_sel: Option<String>,
    lib_filter: Option<String>,
    lib_search: String,
    lib_scroll: f32,
    /// A card held to reorder: its id and the pointer's height then.
    lib_drag: Option<(String, f32)>,
    incoming: Option<workshop::Incoming>,
    setup: Setup,
    /// A system file or folder dialog that is open, and what it is for.
    dialog: Option<(Ui, crate::launcher::folder_dialog::Picker)>,
    chooser: Option<Chooser>,
    toast: Option<Toast>,
    error: Option<ErrorCard>,
    run: Option<GameRun>,
    /// The last run's log, kept after it closes.
    last_log: Vec<String>,
    regions: Vec<(Rect, Ui)>,
    focus: Option<Ui>,
    focus_visible: bool,
    anims: std::collections::HashMap<u64, f32>,
    /// Windows asks for less motion.
    os_reduce: std::sync::Arc<std::sync::atomic::AtomicBool>,
    tool: Tool,
    before: bool,
    raw: bool,
    history_open: bool,
    redo: Vec<Change>,
    /// Saves seen, and when the newest was (the status bar's flash).
    saves_seen: u64,
    saved_at: Option<(f32, std::time::SystemTime)>,
    asset_filter: String,
    asset_kind: Option<u8>,
    asset_cursor: usize,
    asset_scroll: usize,
    share_project: Option<PathBuf>,
    /// Pictures shown (logos, covers, screenshots): sheet and size, or
    /// None when it cannot be shown.
    pictures: std::collections::HashMap<PathBuf, Option<(usize, [u32; 2])>>,
    /// The last export written.
    exported: Option<PathBuf>,
}

/// The Studio's history (every save of a recipe or `mod.json`, newest
/// last), shared with `pages::save`.
static HISTORY: Mutex<Vec<Change>> = Mutex::new(Vec::new());
/// Set while an undo writes, so it does not record itself.
static REPLAYING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// Saves since the window opened (the status bar's "saved").
static SAVES: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// Called before a file is written: what it held goes into the history.
pub fn remember(file: &Path) {
    SAVES.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    if REPLAYING.load(std::sync::atomic::Ordering::Relaxed) {
        return;
    }
    if let Ok(mut h) = HISTORY.lock() {
        h.push(Change {
            file: file.to_path_buf(),
            before: std::fs::read(file).ok(),
            at: std::time::SystemTime::now(),
        });
        if h.len() > 200 {
            h.remove(0);
        }
    }
}

pub type Rect = [f32; 4];

fn inside(r: Rect, at: [f32; 2]) -> bool {
    theme::inside(r, at)
}

// The shell, in the 1280x720 design space.
pub const SIDE_W: f32 = 92.;
pub const TOP_H: f32 = 56.;
pub const STATUS_Y: f32 = 694.;
// The Studio.
pub const STRIP_H: f32 = 44.;
pub const STUDIO_Y: f32 = TOP_H + STRIP_H;
pub const EXPLORER_X: f32 = SIDE_W;
pub const EXPLORER_W: f32 = 232.;
pub const PROPS_X: f32 = 930.;
pub const TREE_TOP: f32 = STUDIO_Y + 34.;
pub const TREE_ROW: f32 = 26.;
pub const TREE_ROWS: usize = 21;
pub const PROP_TOP: f32 = STUDIO_Y + 34.;
pub const PROP_ROW: f32 = 28.;
pub const PROP_ROWS: usize = 14;
pub const PROP_VALUE_X: f32 = PROPS_X + 140.;
pub const HELP_Y: f32 = PROP_TOP + PROP_ROWS as f32 * PROP_ROW + 12.;
pub const CARD_H: f32 = 214.;
pub const TIMELINE_Y: f32 = STUDIO_Y + CARD_H;
pub const MIDDLE_X: f32 = EXPLORER_X + EXPLORER_W;
pub const BARS_X: f32 = MIDDLE_X + 120.;
pub const BARS_W: f32 = PROPS_X - BARS_X - 18.;
pub const TRACK_TOP: f32 = TIMELINE_Y + 62.;
pub const TRACK_STEP: f32 = 28.;
pub const TRACK_H: f32 = 20.;
pub const PICK: Rect = [330., 100., 620., 520.];
pub const PICK_TOP: f32 = PICK[1] + 74.;
pub const PICK_ROW: f32 = 26.;
pub const PICK_ROWS: usize = 16;

/// The mod a selection belongs to.
fn mod_of(sel: &Sel) -> Option<PathBuf> {
    match sel {
        Sel::None => None,
        Sel::Mod(folder) => Some(folder.clone()),
        Sel::Attack(file)
        | Sel::Hit(file, _)
        | Sel::Spell(file)
        | Sel::Item(file)
        | Sel::Text(file) => Some(pages::mod_of(file)),
    }
}

/// The recipe file a selection edits, and its kind.
fn recipe_of(sel: &Sel) -> Option<(&Path, &'static str)> {
    match sel {
        Sel::Attack(file) | Sel::Hit(file, _) => Some((file, recipe::ATTACKS)),
        Sel::Spell(file) => Some((file, recipe::SPELLS)),
        Sel::Item(file) => Some((file, tables::ITEMS)),
        Sel::Text(file) => Some((file, tables::TEXTS)),
        _ => None,
    }
}

/// The timeline of the selected attack: how many frames it shows, and each
/// track's name, bars (first and last frame) and what it is.
struct Timeline {
    frames: f32,
    /// The animation's own length, when the game's lists give it.
    length: Option<u32>,
    speed: f32,
    tracks: Vec<Track>,
}

struct Track {
    label: String,
    bars: Vec<[f32; 2]>,
    /// The hit of the recipe this track is (none: a track for reference).
    hit: Option<usize>,
    /// The animation's own bar.
    whole: bool,
}

impl Timeline {
    fn x(&self, frame: f32) -> f32 {
        BARS_X + frame / self.frames * BARS_W
    }

    fn frame(&self, x: f32) -> f32 {
        (x - BARS_X) / BARS_W * self.frames
    }

    fn bar(&self, track: usize, bar: [f32; 2]) -> Rect {
        let y = TRACK_TOP + track as f32 * TRACK_STEP;
        let (a, b) = (self.x(bar[0]), self.x(bar[1].max(bar[0])));
        [a, y, (b - a).max(4.), TRACK_H]
    }
}

fn timeline(k: &Kit) -> Option<Timeline> {
    let (file, kind) = recipe_of(&k.sel)?;
    if kind != recipe::ATTACKS {
        return None;
    }
    let v = pages::load(file);
    let animation = pages::animation_of(v.get("animation"), &k.game);
    let mut hits: Vec<[f32; 2]> = v
        .get("hits")
        .and_then(Value::as_array)
        .map(|hits| {
            hits.iter()
                .map(|hit| {
                    let frame = |i: usize| {
                        pages::get(hit, &[Seg::Key("frames"), Seg::At(i)])
                            .and_then(Value::as_f64)
                            .unwrap_or(0.) as f32
                    };
                    [frame(0), frame(1)]
                })
                .collect()
        })
        .unwrap_or_default();
    if let Some(d) = k.drag.as_ref().filter(|d| d.file == file)
        && let Some(hit) = hits.get_mut(d.index)
    {
        *hit = [d.frames[0] as f32, d.frames[1] as f32];
    }
    let length = animation.map(|a| a.frames);
    let last = hits.iter().map(|h| h[1]).fold(0., f32::max);
    let frames = (length.unwrap_or(0) as f32).max(last + 4.).max(40.);
    let mut tracks = Vec::new();
    if let Some(length) = length {
        tracks.push(Track {
            label: "Animation".into(),
            bars: vec![[0., length as f32]],
            hit: None,
            whole: true,
        });
    }
    // The copied animation's own windows, for reference (left out when the
    // attack's own hits need the room).
    if let Some(a) = animation {
        let ghosts = [
            ("Game's hits", &a.hits, 9),
            ("Next press", &a.combo, 7),
            ("Can act again", &a.free, 6),
        ];
        for (label, windows, room) in ghosts {
            if !windows.is_empty() && hits.len() < room {
                tracks.push(Track {
                    label: label.into(),
                    bars: windows.iter().map(|w| [w[0] as f32, w[1] as f32]).collect(),
                    hit: None,
                    whole: false,
                });
            }
        }
    }
    for (i, hit) in hits.iter().enumerate() {
        tracks.push(Track {
            label: format!("Hit {}", i + 1),
            bars: vec![*hit],
            hit: Some(i),
            whole: false,
        });
    }
    Some(Timeline {
        frames,
        length,
        speed: v.get("speed").and_then(Value::as_f64).unwrap_or(1.) as f32,
        tracks,
    })
}

/// Builds the explorer and the selected thing's rows again, keeps the
/// cursor on a row it can rest on, and asks for the shown recipe's check.
fn refresh(k: &mut Kit) {
    // A selection whose file is gone is no selection.
    let gone = match &k.sel {
        Sel::None => false,
        Sel::Mod(folder) => !folder.join("mod.json").is_file(),
        Sel::Attack(file)
        | Sel::Hit(file, _)
        | Sel::Spell(file)
        | Sel::Item(file)
        | Sel::Text(file) => !file.is_file(),
    };
    if gone {
        k.sel = mod_of(&k.sel)
            .filter(|folder| folder.join("mod.json").is_file())
            .map_or(Sel::None, Sel::Mod);
    }
    let mut tree = Vec::new();
    for (name, folder) in pages::mod_folders(&k.mods_dir) {
        let open = k.open.contains(&folder);
        tree.push(Node {
            depth: 0,
            label: name,
            kind: NodeKind::Mod(folder.clone(), open),
            mistake: false,
        });
        if !open {
            continue;
        }
        let groups = [
            (
                "Attacks",
                recipe::ATTACKS,
                "+ New attack",
                Act::NewAttack(folder.clone()),
            ),
            (
                "Spells",
                recipe::SPELLS,
                "+ New spell",
                Act::NewSpell(folder.clone()),
            ),
            (
                "Keyblades & items",
                tables::ITEMS,
                "+ Change an item",
                Act::NewItem(folder.clone()),
            ),
            (
                "Text",
                tables::TEXTS,
                "+ Change text",
                Act::NewText(folder.clone()),
            ),
        ];
        for (group, kind, add, act) in groups {
            tree.push(Node {
                depth: 1,
                label: group.into(),
                kind: NodeKind::Group,
                mistake: false,
            });
            for file in pages::recipes(&folder, kind) {
                tree.push(Node {
                    depth: 2,
                    label: pages::title(&file),
                    mistake: !pages::reads_right(&file, kind),
                    kind: NodeKind::Open(match kind {
                        recipe::ATTACKS => Sel::Attack(file),
                        recipe::SPELLS => Sel::Spell(file),
                        tables::ITEMS => Sel::Item(file),
                        _ => Sel::Text(file),
                    }),
                });
            }
            tree.push(Node {
                depth: 2,
                label: add.into(),
                kind: NodeKind::Do(act),
                mistake: false,
            });
        }
    }
    tree.push(Node {
        depth: 0,
        label: "+ New project".into(),
        kind: NodeKind::Do(Act::NewMod),
        mistake: false,
    });
    k.tree = tree;
    k.tree_scroll = k.tree_scroll.min(k.tree.len().saturating_sub(TREE_ROWS));
    k.rows = match &k.sel {
        Sel::None => Vec::new(),
        Sel::Mod(folder) => pages::one_mod(folder),
        Sel::Attack(file) => pages::attack(file, &k.game),
        Sel::Hit(file, index) => pages::hit(file, *index, &k.game),
        Sel::Spell(file) => pages::spell(file, &k.game),
        Sel::Item(file) => pages::item(file, &k.game),
        Sel::Text(file) => pages::text(file, &k.game),
    };
    if let Some(folder) = mod_of(&k.sel)
        && k.store.last_project.as_ref() != Some(&folder)
    {
        k.store.last_project = Some(folder);
        let _ = k.store.save(&k.state_dir);
    }
    let last = k.rows.len().saturating_sub(1);
    let mut at = k.cursor.min(last);
    if k.rows.get(at).is_some_and(|r| r.kind == Kind::Head) {
        at = (at..=last)
            .chain((0..at).rev())
            .find(|&i| k.rows[i].kind != Kind::Head)
            .unwrap_or(at);
    }
    k.cursor = at;
    keep_visible(k);
    check(k);
}

fn keep_visible(k: &mut Kit) {
    let at = k.cursor;
    // A heading just above the cursor stays in view with it.
    let first = if at > 0 && k.rows.get(at - 1).is_some_and(|r| r.kind == Kind::Head) {
        at - 1
    } else {
        at
    };
    if first < k.scroll {
        k.scroll = first;
    }
    if at >= k.scroll + PROP_ROWS {
        k.scroll = at + 1 - PROP_ROWS;
    }
    k.scroll = k.scroll.min(k.rows.len().saturating_sub(PROP_ROWS));
}

/// Selects something: its mod opens in the explorer.
fn select(k: &mut Kit, sel: Sel) {
    if let Some(folder) = mod_of(&sel)
        && !k.open.contains(&folder)
    {
        k.open.push(folder);
    }
    if k.sel != sel {
        k.cursor = 0;
        k.scroll = 0;
    }
    k.sel = sel;
    k.armed = None;
    refresh(k);
}

/// The shown recipe as written; when that is right, the worker builds it
/// against the game.
fn check(k: &mut Kit) {
    k.asked += 1;
    k.checking = false;
    k.problem = None;
    let Some((file, kind)) = recipe_of(&k.sel) else {
        return;
    };
    let text = std::fs::read(file).unwrap_or_default();
    let name = pages::mod_name(&pages::mod_of(file));
    let stem = pages::stem(file);
    let written = match kind {
        recipe::ATTACKS => recipe::attack(&name, &stem, &text).err(),
        recipe::SPELLS => recipe::spell(&name, &stem, &text).err(),
        tables::ITEMS => tables::item(&text).err(),
        _ => tables::text(&text).err(),
    };
    if let Some(problem) = written {
        k.problem = Some(problem.sentence());
        return;
    }
    // Item and text recipes change rows the game has: as written is all
    // there is to check.
    if kind == tables::ITEMS || kind == tables::TEXTS {
        return;
    }
    if let Ok(to) = k.to_worker.lock()
        && to.send((k.asked, kind, name, stem, text)).is_ok()
    {
        k.checking = true;
    }
}

/// The worker: reads the game's lists once, then checks recipes against
/// the game as they are asked for, the newest only.
fn worker(jobs: Receiver<CheckJob>, out: Sender<FromWorker>) {
    let game = match Game::find() {
        Ok(game) => game,
        Err(why) => {
            let _ = out.send(FromWorker::Game(Err(why)));
            // Recipes are still checked as written; nothing more here.
            for (asked, ..) in jobs {
                let _ = out.send(FromWorker::Checked(asked, None));
            }
            return;
        }
    };
    let character = &recipe::CHARACTERS[0];
    let lists = (|| -> std::io::Result<GameData> {
        Ok(GameData {
            attacks: creator::game::attacks(&game, character)?,
            animations: creator::game::animations(&game, character)?,
            spells: creator::game::spells(&game)?,
            abilities: creator::game::abilities(&game)?,
            items: creator::game::items(&game)?,
            texts: creator::game::texts(&game)?,
        })
    })();
    let _ = out.send(FromWorker::Game(lists.map_err(|e| e.to_string())));
    // The game's files, read once each.
    let files: Mutex<std::collections::HashMap<String, Vec<u8>>> = Mutex::default();
    let read = |path: &str| -> std::io::Result<Vec<u8>> {
        if let Some(bytes) = files.lock().ok().and_then(|f| f.get(path).cloned()) {
            return Ok(bytes);
        }
        let bytes = game.read(path)?;
        if let Ok(mut f) = files.lock() {
            f.insert(path.to_owned(), bytes.clone());
        }
        Ok(bytes)
    };
    while let Ok(mut job) = jobs.recv() {
        while let Ok(newer) = jobs.try_recv() {
            job = newer;
        }
        let (asked, kind, name, stem, text) = job;
        let found = kit::recipe_problem(kind, &name, &stem, &text, Some(&read));
        let _ = out.send(FromWorker::Checked(asked, found.map(|p| p.sentence())));
    }
}

/// Writes one value into a recipe file.
fn put(target: &Target, value: Option<Value>) -> Result<(), String> {
    if let Target::Create(folder, kind) = target {
        let value = value.unwrap_or_default();
        let name = value
            .get("name")
            .and_then(Value::as_str)
            .unwrap_or("change")
            .to_owned();
        let dir = folder.join(kind);
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        let mut file = dir.join(format!("{}.json", kit::slug(&name)));
        let mut n = 2;
        while file.exists() {
            file = dir.join(format!("{}-{n}.json", kit::slug(&name)));
            n += 1;
        }
        return pages::save(&file, &value);
    }
    let mut block = pages::load(target.file());
    match target {
        Target::Create(..) => {}
        Target::Whole(_) => {
            if let Some(value) = value {
                block = value;
            }
        }
        Target::Push(_, list) => {
            if let (Some(map), Some(value)) = (block.as_object_mut(), value)
                && let Value::Array(items) = map.entry(*list).or_insert_with(|| json!([]))
            {
                items.push(value);
            }
        }
        Target::Key(_, path) => pages::set(&mut block, path, value),
        Target::Merge(_) => {
            if let (Some(map), Some(Value::Object(new))) = (block.as_object_mut(), value) {
                for (key, value) in new {
                    map.insert(key, value);
                }
                // The numbers named belong to the spell it was like.
                map.remove("numbers");
            }
        }
    }
    pages::save(target.file(), &block)
}

fn say(k: &mut Kit, result: Result<String, String>) {
    k.said = result.unwrap_or_else(|why| format!("That did not work: {why}"));
}

/// A new recipe of `kind` named `name` in the mod, selected.
fn add_recipe(k: &mut Kit, folder: &Path, kind: &'static str, name: &str) {
    let name = name.trim();
    if name.is_empty() {
        return;
    }
    let starter = if kind == recipe::ATTACKS {
        recipe::starter_attack(name)
    } else {
        recipe::starter_spell(name)
    };
    remember(&folder.join(kind).join(format!("{}.json", kit::slug(name))));
    match kit::add(folder, kind, name, &starter) {
        Ok(_) => {
            let file = folder.join(kind).join(format!("{}.json", kit::slug(name)));
            k.said = format!("Made {name}.");
            select(
                k,
                if kind == recipe::ATTACKS {
                    Sel::Attack(file)
                } else {
                    Sel::Spell(file)
                },
            );
        }
        Err(why) => k.said = format!("That did not work: {why}"),
    }
}

/// The game's arguments for the test room (the arena with an enemy, as the
/// launcher's own tests set it up) on the game folder the launcher uses.
fn room_args() -> Result<Vec<std::ffi::OsString>, String> {
    use crate::launcher::install;
    let dir = install::data_dir();
    let settings = install::load_settings(&dir);
    let folder = settings
        .game_folder
        .ok_or("the launcher has not found the game yet")?;
    let bound =
        install::quick_check(&dir, &folder, settings.manifest.as_deref()).map_err(|e| match e {
            install::CheckError::NeedsScan => {
                "the game's files changed since the launcher last checked them".to_owned()
            }
            install::CheckError::Rejected(why) => why,
        })?;
    let config = install::made_config(&dir, &bound, "room")?;
    Ok(vec![
        "room".into(),
        bound.folder.into(),
        bound.manifest.into(),
        config.into(),
    ])
}

/// Play in the Studio: the game in a test room with an enemy, only this
/// project on and its new abilities turned on. A game still running is
/// closed first; pressed while one runs, it only closes it.
fn test_in_game(k: &mut Kit, folder: &Path) {
    if k.run.is_some() {
        actions::stop_game(k);
        k.said = "The game is closed.".into();
        return;
    }
    // [Test] A scripted run starts the game only as a run with nobody
    // there (its own arguments given), never as a window for the owner.
    let flags = std::env::var("KH2RW_CREATOR_TEST_FLAGS").ok();
    if !k.script.is_empty() && flags.is_none() {
        k.said = "A scripted run does not start the game.".into();
        return;
    }
    let found = kit::check(folder);
    if let Some((file, problem)) = found.problems.first() {
        k.error = Some(ErrorCard {
            what: "The project cannot be played yet.".into(),
            why: format!("In {file}: {}", problem.sentence()),
            fix: Some(("Show it in the Studio".into(), Ui::Go(Place::Studio))),
            details: format!("{file}: {}", problem.sentence()),
        });
        return;
    }
    // The test room; where it cannot be set up, the game from its start.
    let room = room_args();
    let mut args = room.clone().unwrap_or_default();
    // [Test] More arguments for the game, for a run with nobody there.
    if let Some(more) = flags {
        args.extend(more.split('|').map(Into::into));
    }
    let what = match &room {
        Ok(_) => format!("{} in the test room", pages::mod_name(folder)),
        Err(_) => format!("{} from the title", pages::mod_name(folder)),
    };
    match actions::start_game(k, Some(folder), &args, what) {
        Ok(()) => {
            k.said = match room {
                Ok(_) => "The game is starting in the test room with only this project on.".into(),
                Err(why) => format!(
                    "The game is starting from its title with only this project on (no test room: {why})."
                ),
            };
        }
        Err(why) => {
            k.error = Some(ErrorCard {
                what: "The game could not be started.".into(),
                why,
                fix: None,
                details: String::new(),
            });
        }
    }
}

/// A pick-list of the game's items that have numbers (Keyblades, staffs,
/// shields, armor, accessories) or of its texts, for item and text
/// recipes. None, with a note, while the game's lists are missing.
fn item_options(k: &mut Kit) -> Option<Vec<Opt>> {
    if k.game.items.is_empty() {
        k.said = "The game's item list is not read yet (or the game was not found).".into();
        return None;
    }
    Some(
        k.game
            .items
            .iter()
            .filter(|i| i.row.is_some() && !i.name.is_empty())
            .map(|i| Opt {
                label: i.name.clone(),
                detail: format!(
                    "{}, strength {}, magic {}",
                    creator::game::item_kind(i.kind),
                    i.row.as_ref().map_or(0, |r| r[2]),
                    i.row.as_ref().map_or(0, |r| r[3])
                ),
                value: pages::item_recipe(i),
            })
            .collect(),
    )
}

fn text_options(k: &mut Kit) -> Option<Vec<Opt>> {
    if k.game.texts.is_empty() {
        k.said = "The game's texts are not read yet (or the game was not found).".into();
        return None;
    }
    Some(
        k.game
            .texts
            .iter()
            .map(|(id, text)| Opt {
                label: text.lines().next().unwrap_or("").to_owned(),
                detail: format!("text {id}"),
                value: json!({"id": id, "text": text, "was": text}),
            })
            .collect(),
    )
}

fn open_pick(k: &mut Kit, title: &str, options: Vec<Opt>, target: Target) {
    k.pick = Some(Pick {
        title: title.into(),
        options,
        target,
        filter: String::new(),
        cursor: 0,
        scroll: 0,
    });
}

fn act(k: &mut Kit, act: Act) {
    if !matches!(&act, Act::DeleteFile(file) if k.armed.as_ref() == Some(file)) {
        k.armed = None;
    }
    match act {
        Act::NewMod => start_typing(k, "", 40, Purpose::NewMod),
        Act::NewAttack(folder) => start_typing(k, "", 24, Purpose::NewAttack(folder)),
        Act::NewSpell(folder) => start_typing(k, "", 16, Purpose::NewSpell(folder)),
        Act::NewItem(folder) => {
            if let Some(options) = item_options(k) {
                open_pick(
                    k,
                    "Which item to change?",
                    options,
                    Target::Create(folder, tables::ITEMS),
                );
            }
            return;
        }
        Act::NewText(folder) => {
            if let Some(options) = text_options(k) {
                let options = options
                    .into_iter()
                    .map(|o| Opt {
                        value: json!({"name": format!("Text: {}", o.label.chars().take(40).collect::<String>()),
                            "file": "sys", "texts": [o.value]}),
                        ..o
                    })
                    .collect();
                open_pick(
                    k,
                    "Search all of the game's text",
                    options,
                    Target::Create(folder, tables::TEXTS),
                );
            }
            return;
        }
        Act::AddText(file) => {
            if let Some(options) = text_options(k) {
                open_pick(
                    k,
                    "Search all of the game's text",
                    options,
                    Target::Push(file, "texts"),
                );
            }
            return;
        }
        Act::Test(folder) => test_in_game(k, &folder),
        Act::Pack(folder) => {
            let result = kit::pack(&folder, None);
            say(k, result);
        }
        Act::OpenFolder(folder) => {
            let program = if cfg!(windows) {
                "explorer"
            } else {
                "xdg-open"
            };
            let opened = std::process::Command::new(program).arg(&folder).spawn();
            say(
                k,
                opened
                    .map(|_| format!("Opened {}.", folder.display()))
                    .map_err(|e| e.to_string()),
            );
        }
        Act::AddHit(file) => {
            let mut block = pages::load(&file);
            let like = block.get("like").cloned().unwrap_or(json!(0));
            let hits = block
                .as_object_mut()
                .map(|map| map.entry("hits").or_insert_with(|| json!([])));
            if let Some(Value::Array(hits)) = hits {
                if hits.len() >= 8 {
                    k.said = "An attack has at most eight hits.".into();
                    return;
                }
                let new = hits
                    .last()
                    .cloned()
                    .unwrap_or_else(|| json!({"frames": [10, 20], "like": like}));
                hits.push(new);
                let index = hits.len() - 1;
                let saved = pages::save(&file, &block);
                say(k, saved.map(|()| format!("Added hit {}.", index + 1)));
                select(k, Sel::Hit(file, index));
                return;
            }
        }
        Act::DeleteHit(file, index) => {
            let done = put(
                &Target::Key(file.clone(), vec![Seg::Key("hits"), Seg::At(index)]),
                None,
            );
            say(k, done.map(|()| format!("Hit {} is gone.", index + 1)));
            select(k, Sel::Attack(file));
            return;
        }
        Act::DeleteFile(file) => {
            if k.armed.as_ref() == Some(&file) {
                remember(&file);
                let done = std::fs::remove_file(&file).map_err(|e| e.to_string());
                say(k, done.map(|()| "Deleted.".to_owned()));
                k.armed = None;
                select(k, Sel::Mod(pages::mod_of(&file)));
                return;
            }
            k.said = "Press it once more to delete. Anything else keeps it.".into();
            k.armed = Some(file);
        }
        Act::ToggleUnlock(file) => {
            let block = pages::load(&file);
            let target = Target::Key(file, vec![Seg::Key("unlock")]);
            let new = match block.get("unlock") {
                Some(_) => None,
                None => {
                    let name = block
                        .get("name")
                        .and_then(Value::as_str)
                        .unwrap_or("New Ability");
                    Some(json!({"ability": name, "help": "", "ap": 1}))
                }
            };
            let done = put(&target, new);
            say(k, done.map(|()| String::new()));
        }
        Act::Choose(Target::Create(folder, kind), value) => {
            k.pick = None;
            let before = pages::recipes(&folder, kind);
            let done = put(&Target::Create(folder.clone(), kind), Some(value));
            say(
                k,
                done.map(|()| "Made. Change what you like on the right.".to_owned()),
            );
            let made = pages::recipes(&folder, kind)
                .into_iter()
                .find(|f| !before.contains(f));
            if let Some(file) = made {
                select(
                    k,
                    match kind {
                        recipe::ATTACKS => Sel::Attack(file),
                        recipe::SPELLS => Sel::Spell(file),
                        tables::ITEMS => Sel::Item(file),
                        _ => Sel::Text(file),
                    },
                );
                return;
            }
        }
        Act::Choose(target, value) => {
            let done = put(&target, Some(value));
            say(k, done.map(|()| String::new()));
            k.pick = None;
        }
    }
    refresh(k);
}

fn start_typing(k: &mut Kit, text: &str, most: usize, purpose: Purpose) {
    k.typing = Some(Typing {
        text: text.to_owned(),
        most,
        purpose,
    });
}

/// Enter, or a click, on the properties row under the cursor.
fn decide(k: &mut Kit) {
    let Some(row) = k.rows.get(k.cursor).cloned() else {
        return;
    };
    match row.kind {
        Kind::Head => {}
        Kind::Go(sel) => {
            k.said.clear();
            select(k, sel);
        }
        Kind::Do(action) => act(k, action),
        Kind::Text(target, most, numbers) => {
            let now = match &target {
                Target::Key(file, path) => pages::get(&pages::load(file), path)
                    .map(|v| match v {
                        Value::String(text) => text.clone(),
                        other => other.to_string(),
                    })
                    .unwrap_or_default(),
                _ => String::new(),
            };
            start_typing(k, &now, most, Purpose::Field(target, numbers));
        }
        Kind::Number { .. } => start_typing(k, "", 12, Purpose::Number(k.cursor)),
        Kind::Tri(_) => step(k, 1),
        Kind::Pick {
            title,
            options,
            target,
        } => {
            k.pick = Some(Pick {
                title,
                options,
                target,
                filter: String::new(),
                cursor: 0,
                scroll: 0,
            });
        }
    }
}

/// A number row's value set to `wanted` (held to its range).
fn set_number(k: &mut Kit, at: usize, wanted: f64) {
    let Some(Kind::Number {
        target,
        range,
        whole,
        parent,
        ..
    }) = k.rows.get(at).map(|r| r.kind.clone())
    else {
        return;
    };
    let value = wanted.clamp(range[0], range[1]);
    let value = if whole {
        json!(value.round() as i64)
    } else {
        json!((value * 100.).round() / 100.)
    };
    let mut done = Ok(());
    if let (Some((path, content)), Target::Key(file, _)) = (parent, &target)
        && pages::get(&pages::load(file), &path).is_none()
    {
        done = put(&Target::Key(file.clone(), path), Some(content));
    }
    let done = done.and_then(|()| put(&target, Some(value)));
    say(k, done.map(|()| String::new()));
    refresh(k);
}

/// Left (-1) or Right (+1) on the row under the cursor.
fn step(k: &mut Kit, by: i32) {
    let at = k.cursor;
    match k.rows.get(at).map(|r| r.kind.clone()) {
        Some(Kind::Number {
            target, step, base, ..
        }) => {
            let now = match &target {
                Target::Key(file, path) => {
                    pages::get(&pages::load(file), path).and_then(Value::as_f64)
                }
                _ => None,
            };
            set_number(k, at, now.unwrap_or(base) + step * f64::from(by));
        }
        Some(Kind::Tri(target)) => {
            let Target::Key(file, path) = &target else {
                return;
            };
            let now = pages::get(&pages::load(file), path).and_then(Value::as_bool);
            let order = [None, Some(true), Some(false)];
            let place = order.iter().position(|o| *o == now).unwrap_or(0) as i32;
            let next = order[(place + by).rem_euclid(3) as usize];
            let done = put(&target, next.map(Value::Bool));
            say(k, done.map(|()| String::new()));
            refresh(k);
        }
        _ => {}
    }
}

/// Delete on the row under the cursor: back to what the game has.
fn clear(k: &mut Kit) {
    match k.rows.get(k.cursor).map(|r| r.kind.clone()) {
        Some(Kind::Text(Target::Key(file, path), ..))
            if path.len() == 3 && path[0] == Seg::Key("texts") =>
        {
            let done = put(&Target::Key(file, path[..2].to_vec()), None);
            say(
                k,
                done.map(|()| "That text is back to the game's own.".to_owned()),
            );
            refresh(k);
        }
        Some(Kind::Number {
            target,
            clear: true,
            parent,
            ..
        }) => {
            // A value in a list goes with its list.
            let target = match (parent, &target) {
                (Some((path, _)), Target::Key(file, _)) => Target::Key(file.clone(), path),
                _ => target,
            };
            let done = put(&target, None);
            say(k, done.map(|()| String::new()));
            refresh(k);
        }
        Some(Kind::Tri(target)) => {
            let done = put(&target, None);
            say(k, done.map(|()| String::new()));
            refresh(k);
        }
        _ => {}
    }
}

/// Esc: out of a hit to its attack, out of a creation to its mod.
fn back(k: &mut Kit) {
    k.armed = None;
    let up = match &k.sel {
        Sel::Hit(file, _) => Some(Sel::Attack(file.clone())),
        Sel::Attack(file) | Sel::Spell(file) | Sel::Item(file) | Sel::Text(file) => {
            Some(Sel::Mod(pages::mod_of(file)))
        }
        _ => None,
    };
    if let Some(up) = up {
        k.said.clear();
        select(k, up);
    }
}

fn move_cursor(k: &mut Kit, by: i32) {
    let count = k.rows.len() as i32;
    if count == 0 {
        return;
    }
    let mut at = k.cursor as i32;
    for _ in 0..count {
        at = (at + by).clamp(0, count - 1);
        if k.rows[at as usize].kind != Kind::Head {
            k.cursor = at as usize;
            break;
        }
        if at == 0 || at == count - 1 {
            break;
        }
    }
    keep_visible(k);
}

/// What was typed is done: Enter keeps it.
fn typed(k: &mut Kit) {
    let Some(typing) = k.typing.take() else {
        return;
    };
    let text = typing.text.trim().to_owned();
    match typing.purpose {
        Purpose::Field(target, numbers) => {
            let value = match text.parse::<u32>() {
                Ok(n) if numbers => json!(n),
                _ => json!(text),
            };
            let done = put(&target, Some(value));
            say(k, done.map(|()| String::new()));
        }
        Purpose::Number(at) => {
            if let Ok(value) = text.replace(',', ".").parse::<f64>() {
                set_number(k, at, value);
            } else if !text.is_empty() {
                k.said = format!("\"{text}\" is not a number.");
            }
        }
        Purpose::NewMod => {
            if !text.is_empty() {
                let folder = k.mods_dir.join(kit::slug(&text));
                remember(&folder.join("mod.json"));
                let made = kit::new(&folder, Some(&text));
                let good = made.is_ok();
                say(k, made.map(|_| format!("Made the mod {text}.")));
                if good {
                    select(k, Sel::Mod(folder));
                }
            }
        }
        Purpose::NewAttack(folder) => add_recipe(k, &folder, recipe::ATTACKS, &text),
        Purpose::NewSpell(folder) => add_recipe(k, &folder, recipe::SPELLS, &text),
        Purpose::Ws(field) => actions::typed_field(k, field, typing.text.clone()),
    }
    refresh(k);
}

/// The pick-list's keys: Up and Down, Enter takes the choice.
fn pick_move(k: &mut Kit, by: i32) {
    if let Some(pick) = k.pick.as_mut() {
        let count = pick.shown().len();
        if count > 0 {
            pick.cursor = (pick.cursor as i32 + by).clamp(0, count as i32 - 1) as usize;
            if pick.cursor < pick.scroll {
                pick.scroll = pick.cursor;
            }
            if pick.cursor >= pick.scroll + PICK_ROWS {
                pick.scroll = pick.cursor + 1 - PICK_ROWS;
            }
        }
    }
}

fn pick_take(k: &mut Kit) {
    let chosen = k.pick.as_ref().and_then(|pick| {
        pick.shown()
            .get(pick.cursor)
            .map(|o| (pick.target.clone(), o.value.clone()))
    });
    if let Some((target, value)) = chosen {
        act(k, Act::Choose(target, value));
    }
}

/// The mouse on the workspace: the pick-list when one is open, else the
/// toolbar, the explorer, the properties and the timeline.
fn pointer(k: &mut Kit, m: Mouse) {
    let Some(at) = m.at else {
        return;
    };
    // A name being asked for takes everything until Enter or Esc.
    if k.typing
        .as_ref()
        .is_some_and(|t| t.purpose.asks().is_some())
    {
        return;
    }
    if let Some(pick) = k.pick.as_mut() {
        let count = pick.shown().len();
        if m.wheel != 0. {
            let by = if m.wheel > 0. { -3 } else { 3 };
            pick.scroll =
                (pick.scroll as i32 + by).clamp(0, count.saturating_sub(PICK_ROWS) as i32) as usize;
        }
        let row = ((at[1] - PICK_TOP) / PICK_ROW).floor();
        let over = (inside(PICK, at) && row >= 0. && row < PICK_ROWS as f32)
            .then(|| pick.scroll + row as usize)
            .filter(|&i| i < count);
        if let Some(i) = over {
            pick.cursor = i;
            if m.pressed {
                pick_take(k);
            }
        } else if (m.pressed && !inside(PICK, at)) || m.right {
            k.pick = None;
        }
        return;
    }
    // A hit's bar held on the timeline follows the mouse until let go.
    if let Some(mut d) = k.drag.take() {
        if let Some(t) = timeline(k) {
            let frame = t.frame(at[0]);
            let most = t.frames.max(d.frames[1] as f32).round() as i32 + 600;
            let was = d.frames;
            match d.part {
                0 => d.frames[0] = (frame.round() as i32).clamp(0, d.frames[1]),
                1 => d.frames[1] = (frame.round() as i32).clamp(d.frames[0], most),
                _ => {
                    let long = d.frames[1] - d.frames[0];
                    let start = ((frame - d.grab).round() as i32).clamp(0, most - long);
                    d.frames = [start, start + long];
                }
            }
            d.moved |= d.frames != was;
        }
        if m.down && !m.released {
            k.drag = Some(d);
        } else {
            if d.moved {
                let target = Target::Key(
                    d.file.clone(),
                    vec![Seg::Key("hits"), Seg::At(d.index), Seg::Key("frames")],
                );
                let done = put(&target, Some(json!(d.frames)));
                say(
                    k,
                    done.map(|()| {
                        format!(
                            "Hit {} is on frames {} to {}.",
                            d.index + 1,
                            d.frames[0],
                            d.frames[1]
                        )
                    }),
                );
            }
            refresh(k);
        }
        return;
    }
    if m.right {
        back(k);
        return;
    }
    // The shell's bars and the other tools answer as places to click.
    if at[1] < STUDIO_Y || at[1] >= STATUS_Y || at[0] < SIDE_W || k.tool != Tool::Project {
        return;
    }
    // The explorer.
    if at[0] < EXPLORER_X + EXPLORER_W {
        if m.wheel != 0. {
            let by = if m.wheel > 0. { -3 } else { 3 };
            k.tree_scroll = (k.tree_scroll as i32 + by)
                .clamp(0, k.tree.len().saturating_sub(TREE_ROWS) as i32)
                as usize;
        }
        let row = ((at[1] - TREE_TOP) / TREE_ROW).floor();
        if m.pressed && row >= 0. && row < TREE_ROWS as f32 {
            let i = k.tree_scroll + row as usize;
            match k.tree.get(i).map(|n| &n.kind) {
                Some(NodeKind::Mod(folder, open)) => {
                    let folder = folder.clone();
                    // A click on the selected mod shuts or opens it.
                    if k.sel == Sel::Mod(folder.clone()) && *open {
                        k.open.retain(|f| *f != folder);
                        refresh(k);
                    } else {
                        k.said.clear();
                        select(k, Sel::Mod(folder));
                    }
                }
                Some(NodeKind::Open(sel)) => {
                    let sel = sel.clone();
                    k.said.clear();
                    select(k, sel);
                }
                Some(NodeKind::Do(action)) => {
                    let action = action.clone();
                    act(k, action);
                }
                _ => {}
            }
        }
        return;
    }
    // The properties.
    if at[0] >= PROPS_X {
        if m.wheel != 0. {
            let by = if m.wheel > 0. { -1 } else { 1 };
            for _ in 0..3 {
                move_cursor(k, by);
            }
        }
        let row = ((at[1] - PROP_TOP) / PROP_ROW).floor();
        if m.pressed && row >= 0. && row < PROP_ROWS as f32 {
            let i = k.scroll + row as usize;
            if k.rows.get(i).is_some_and(|r| r.kind != Kind::Head) {
                k.cursor = i;
                decide(k);
            }
        }
        return;
    }
    // The timeline: a press on a hit's bar selects the hit and takes the
    // bar by an end (the outer 7 points) or by its middle.
    if m.pressed
        && let Some(t) = timeline(k)
        && let Some((file, _)) = recipe_of(&k.sel).map(|(f, kind)| (f.to_path_buf(), kind))
    {
        for (row, track) in t.tracks.iter().enumerate() {
            let Some(index) = track.hit else { continue };
            let bar = track.bars[0];
            let r = t.bar(row, bar);
            if !inside([r[0] - 4., r[1], r[2] + 8., r[3]], at) {
                continue;
            }
            let part = if at[0] < r[0] + 7. && r[2] > 18. {
                0
            } else if at[0] > r[0] + r[2] - 7. {
                1
            } else {
                2
            };
            select(k, Sel::Hit(file.clone(), index));
            k.drag = Some(Drag {
                file,
                index,
                part,
                grab: t.frame(at[0]) - bar[0],
                frames: [bar[0] as i32, bar[1] as i32],
                moved: false,
            });
            return;
        }
    }
}

/// Something covers the page: the palette or a menu, a dropped mod's
/// question, a problem card, the history, a Studio pick-list or a question.
fn covered(k: &Kit) -> bool {
    k.chooser.is_some()
        || k.incoming.is_some()
        || k.error.is_some()
        || k.history_open
        || k.pick.is_some()
        || asking(k)
}

/// A name or code is being asked for in a box over the page.
fn asking(k: &Kit) -> bool {
    k.typing
        .as_ref()
        .is_some_and(|t| t.purpose.asks().is_some())
}

/// The mouse: places to click first (the last drawn is on top), then the
/// Studio's own rows, explorer and timeline.
fn mouse_input(k: &mut Kit, m: Mouse) {
    if k.pick.is_some() || k.drag.is_some() || asking(k) {
        pointer(k, m);
        return;
    }
    if k.lib_drag.is_some() {
        library::drag(k, m);
        return;
    }
    let Some(at) = m.at else {
        return;
    };
    if m.pressed {
        let hit = k
            .regions
            .iter()
            .rev()
            .find(|(r, _)| inside(*r, at))
            .map(|(_, ui)| ui.clone());
        if let Some(ui) = hit {
            k.focus_visible = false;
            k.focus = Some(ui.clone());
            actions::run(k, ui);
            return;
        }
        if covered(k) {
            actions::close_overlay(k);
            return;
        }
    }
    if m.right && covered(k) {
        actions::close_overlay(k);
        return;
    }
    if m.wheel != 0. {
        if let Some(ch) = k.chooser.as_mut() {
            let count = ch.shown().len();
            let by = if m.wheel > 0. { -3 } else { 3 };
            ch.scroll = (ch.scroll as i32 + by)
                .clamp(0, count.saturating_sub(shell::CHOICES) as i32)
                as usize;
            return;
        }
        if covered(k) {
            return;
        }
        match (k.place, k.tool) {
            (Place::Library, _) => library::wheel(k, m.wheel),
            (Place::Studio, Tool::Assets) => tools::wheel(k, m.wheel),
            _ => {}
        }
    }
    if k.place == Place::Studio && !covered(k) {
        pointer(k, m);
    }
}

/// Tab and Shift+Tab (and the arrows outside the Studio's rows): the next
/// or previous place to click gets the focus ring.
fn move_focus(k: &mut Kit, by: i32) {
    let count = k.regions.len() as i32;
    if count == 0 {
        return;
    }
    let at = k
        .focus
        .as_ref()
        .and_then(|f| k.regions.iter().position(|(_, ui)| ui == f))
        .map_or(if by > 0 { -1 } else { 0 }, |i| i as i32);
    let next = (at + by).rem_euclid(count) as usize;
    k.focus = Some(k.regions[next].1.clone());
    k.focus_visible = true;
}

/// The focused place, pressed with Enter or Space.
fn press_focus(k: &mut Kit) -> bool {
    let Some(focus) = k.focus.clone().filter(|_| k.focus_visible) else {
        return false;
    };
    if !k.regions.iter().any(|(_, ui)| *ui == focus) {
        return false;
    }
    actions::run(k, focus);
    true
}

/// One step of the unattended script (`KH2RW_CREATOR_KEYS`): `up`, `down`,
/// `left`, `right`, `enter`, `esc`, `del`, `tab`, `f5`, `palette`,
/// `type:<text>`, `shot:<file>`, `click:<x>;<y>`, `drag:<x>;<y>;<x>;<y>`
/// (design space), `go:<home|library|studio|share|settings|setup>` and
/// `drop:<file>` (a file dropped on the window).
fn scripted(k: &mut Kit, key: &str, commands: &mut Commands) {
    let point = |text: &str| -> Vec<f32> {
        text.split(';')
            .filter_map(|n| n.trim().parse().ok())
            .collect()
    };
    match key.split_once(':') {
        Some(("type", text)) => {
            if let Some(t) = k.typing.as_mut() {
                t.text.push_str(text);
                if let Purpose::Ws(field) = t.purpose {
                    actions::live_field(k, field);
                }
            } else if let Some(pick) = k.pick.as_mut() {
                pick.filter.push_str(text);
                pick.cursor = 0;
                pick.scroll = 0;
            } else if let Some(ch) = k.chooser.as_mut() {
                ch.filter.push_str(text);
                ch.cursor = 0;
                ch.scroll = 0;
            }
        }
        Some(("shot", file)) => {
            commands
                .spawn(bevy::render::view::screenshot::Screenshot::primary_window())
                .observe(bevy::render::view::screenshot::save_to_disk(PathBuf::from(
                    file,
                )));
        }
        Some(("go", place)) => {
            let place = match place {
                "home" => Place::Home,
                "library" => Place::Library,
                "studio" => Place::Studio,
                "share" => Place::Share,
                "settings" => Place::Settings,
                _ => Place::Setup,
            };
            actions::run(k, Ui::Go(place));
        }
        Some(("drop", file)) => actions::dropped(k, Path::new(file)),
        Some(("click", at)) => {
            if let [x, y] = point(at)[..] {
                let m = Mouse {
                    at: Some([x, y]),
                    pressed: true,
                    down: true,
                    ..default()
                };
                k.mouse = m;
                mouse_input(k, m);
                k.mouse.pressed = false;
                k.mouse.down = false;
                k.mouse.released = true;
                let m = k.mouse;
                mouse_input(k, m);
            }
        }
        Some(("drag", ends)) => {
            if let [x, y, to_x, to_y] = point(ends)[..] {
                let m = Mouse {
                    at: Some([x, y]),
                    pressed: true,
                    down: true,
                    ..default()
                };
                k.mouse = m;
                mouse_input(k, m);
                let m = Mouse {
                    at: Some([to_x, to_y]),
                    down: true,
                    ..default()
                };
                k.mouse = m;
                mouse_input(k, m);
                k.mouse.down = false;
                k.mouse.released = true;
                let m = k.mouse;
                mouse_input(k, m);
            }
        }
        _ => match key {
            "up" if k.pick.is_some() => pick_move(k, -1),
            "down" if k.pick.is_some() => pick_move(k, 1),
            "up" if k.chooser.is_some() => actions::chooser_move(k, -1),
            "down" if k.chooser.is_some() => actions::chooser_move(k, 1),
            "up" => move_cursor(k, -1),
            "down" => move_cursor(k, 1),
            "left" => step(k, -1),
            "right" => step(k, 1),
            "del" => clear(k),
            "tab" => move_focus(k, 1),
            "clear" => {
                if let Some(t) = k.typing.as_mut() {
                    t.text.clear();
                }
            }
            "undo" => actions::run(k, Ui::Undo),
            "palette" => actions::run(k, Ui::Palette),
            "f5" => actions::run(k, Ui::Play),
            "esc" if k.typing.is_some() => k.typing = None,
            "esc" if covered(k) => actions::close_overlay(k),
            "esc" => back(k),
            "enter" if k.typing.is_some() => typed(k),
            "enter" if k.pick.is_some() => pick_take(k),
            "enter" if k.chooser.is_some() => actions::chooser_take(k),
            "enter" if !press_focus(k) => decide(k),
            _ => {}
        },
    }
}

/// Text on the system's clipboard (Ctrl+V into a field).
fn clipboard() -> String {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        std::process::Command::new("powershell")
            .args(["-NoProfile", "-Command", "Get-Clipboard -Raw"])
            .creation_flags(0x0800_0000)
            .output()
            .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_owned())
            .unwrap_or_default()
    }
    #[cfg(not(windows))]
    String::new()
}

#[allow(clippy::too_many_arguments)]
fn update(
    mut k: ResMut<Kit>,
    time: Res<Time>,
    keys: Res<ButtonInput<KeyCode>>,
    buttons: Res<ButtonInput<MouseButton>>,
    mut key_events: MessageReader<KeyboardInput>,
    mut wheel: MessageReader<MouseWheel>,
    mut drops: MessageReader<bevy::window::FileDragAndDrop>,
    windows: Query<&Window, With<PrimaryWindow>>,
    mut commands: Commands,
    mut exit: MessageWriter<AppExit>,
) {
    let k = &mut *k;
    k.dt = time.delta_secs().min(0.1);
    k.now += k.dt;
    // The worker's answers.
    let answers: Vec<FromWorker> = k
        .from_worker
        .lock()
        .map(|from| from.try_iter().collect())
        .unwrap_or_default();
    for answer in answers {
        match answer {
            FromWorker::Game(Ok(lists)) => {
                k.game = lists;
                k.game_note.clear();
                refresh(k);
            }
            FromWorker::Game(Err(why)) => {
                k.game_note = format!(
                    "The game's lists are missing ({why}), so names and numbers are typed by hand."
                );
            }
            FromWorker::Checked(asked, problem) if asked == k.asked => {
                k.checking = false;
                k.problem = problem;
            }
            FromWorker::Checked(..) => {}
        }
    }
    actions::tick(k);
    for drop in drops.read() {
        if let bevy::window::FileDragAndDrop::DroppedFile { path_buf, .. } = drop {
            let path = path_buf.clone();
            actions::dropped(k, &path);
        }
    }
    // [Test] The script plays a step every quarter second, once the game's
    // lists are in (or known to be missing), and closes the window after.
    // The owner's own keys and mouse are left alone meanwhile.
    if !k.script.is_empty() {
        let waiting = k.game.attacks.is_empty() && k.game_note.is_empty() && k.now < 20.;
        if k.now >= k.script_at && !waiting && !k.checking {
            let key = k.script.remove(0);
            if key == "quit" {
                // A test started by the script ends with it.
                if let Some(mut run) = k.run.take() {
                    let _ = run.child.wait();
                }
                exit.write(AppExit::Success);
                return;
            }
            scripted(k, &key, &mut commands);
            k.script_at = k.now + 0.3;
            // After the last step the window stays a moment (a picture
            // asked for is written), then closes.
            if k.script.is_empty() {
                k.script_at = k.now + 1.5;
                k.script.push("quit".into());
            }
        }
        return;
    }
    let typed_chars: Vec<char> = key_events
        .read()
        .filter(|e| e.state == ButtonState::Pressed)
        .filter_map(|e| match &e.logical_key {
            Key::Character(text) => Some(text.chars().collect::<Vec<_>>()),
            Key::Space => Some(vec![' ']),
            _ => None,
        })
        .flatten()
        .filter(|c| !c.is_control())
        .collect();
    let ctrl = keys.any_pressed([KeyCode::ControlLeft, KeyCode::ControlRight]);
    let shift = keys.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight]);
    let enter = keys.any_just_pressed([KeyCode::Enter, KeyCode::NumpadEnter]);
    // The mouse, in the design space of the 16:9 picture.
    let mut m = Mouse {
        pressed: buttons.just_pressed(MouseButton::Left),
        down: buttons.pressed(MouseButton::Left),
        released: buttons.just_released(MouseButton::Left),
        right: buttons.just_pressed(MouseButton::Right),
        ..default()
    };
    for w in wheel.read() {
        m.wheel += match w.unit {
            MouseScrollUnit::Line => w.y,
            MouseScrollUnit::Pixel => w.y / 40.,
        };
    }
    if let Ok(window) = windows.single()
        && let Some(pos) = window.physical_cursor_position()
        && let Some(picture) = visual::overlay::picture_rect(window.physical_size())
    {
        let at = pos - picture.min.as_vec2();
        let size = picture.size().as_vec2();
        m.at = Some([at.x * paint::W / size.x, at.y * paint::H / size.y]);
    }
    k.mouse = m;
    // Typing takes the keyboard.
    if let Some(typing) = k.typing.as_mut() {
        let chars: Vec<char> = if ctrl { Vec::new() } else { typed_chars };
        for c in chars {
            if typing.text.chars().count() < typing.most {
                typing.text.push(c);
            }
        }
        if ctrl && keys.just_pressed(KeyCode::KeyV) {
            let pasted = clipboard();
            let room = typing.most.saturating_sub(typing.text.chars().count());
            typing
                .text
                .extend(pasted.chars().filter(|c| !c.is_control()).take(room));
        }
        if keys.just_pressed(KeyCode::Backspace) {
            typing.text.pop();
        }
        let live = match typing.purpose {
            Purpose::Ws(field) => Some(field),
            _ => None,
        };
        if keys.just_pressed(KeyCode::Escape) {
            k.typing = None;
            if let Some(field) = live {
                actions::live_field(k, field);
            }
        } else if enter || keys.just_pressed(KeyCode::Tab) {
            typed(k);
        } else {
            if let Some(field) = live {
                actions::live_field(k, field);
            }
            // A click elsewhere keeps what was typed.
            if m.pressed && !asking(k) {
                typed(k);
                mouse_input(k, m);
            }
        }
        return;
    }
    // Keys that work everywhere.
    if ctrl && keys.just_pressed(KeyCode::KeyK) {
        actions::run(k, Ui::Palette);
        return;
    }
    if ctrl && keys.just_pressed(KeyCode::KeyZ) {
        actions::run(k, if shift { Ui::Redo } else { Ui::Undo });
        return;
    }
    if ctrl && keys.just_pressed(KeyCode::KeyY) {
        actions::run(k, Ui::Redo);
        return;
    }
    let places = [
        (KeyCode::Digit1, Place::Home),
        (KeyCode::Digit2, Place::Library),
        (KeyCode::Digit3, Place::Studio),
        (KeyCode::Digit4, Place::Share),
    ];
    if ctrl
        && let Some((_, place)) = places.iter().find(|(key, _)| keys.just_pressed(*key))
        && k.place != Place::Setup
    {
        actions::run(k, Ui::Go(*place));
        return;
    }
    if keys.just_pressed(KeyCode::F5) {
        actions::run(k, Ui::Play);
        return;
    }
    if keys.just_pressed(KeyCode::Tab) && k.pick.is_none() {
        move_focus(k, if shift { -1 } else { 1 });
        return;
    }
    let up_down = keys.just_pressed(KeyCode::ArrowDown) as i32
        - keys.just_pressed(KeyCode::ArrowUp) as i32
        + (keys.just_pressed(KeyCode::PageDown) as i32 - keys.just_pressed(KeyCode::PageUp) as i32)
            * 10;
    // The palette or a menu.
    if let Some(ch) = k.chooser.as_mut() {
        if ch.search {
            let before = ch.filter.len();
            ch.filter
                .extend(typed_chars.iter().filter(|c| **c != ' ' || before > 0));
            if keys.just_pressed(KeyCode::Backspace) {
                ch.filter.pop();
            }
            if ch.filter.len() != before {
                ch.cursor = 0;
                ch.scroll = 0;
            }
        }
        if up_down != 0 {
            actions::chooser_move(k, up_down);
        }
        if keys.just_pressed(KeyCode::Escape) {
            k.chooser = None;
        } else if enter {
            actions::chooser_take(k);
        } else {
            mouse_input(k, m);
        }
        return;
    }
    // A Studio pick-list narrows as its name is typed.
    if let Some(pick) = k.pick.as_mut() {
        let before = pick.filter.len();
        pick.filter
            .extend(typed_chars.iter().filter(|c| **c != ' ' || before > 0));
        if keys.just_pressed(KeyCode::Backspace) {
            pick.filter.pop();
        }
        if pick.filter.len() != before {
            pick.cursor = 0;
            pick.scroll = 0;
        }
        if up_down != 0 {
            pick_move(k, up_down);
        }
        if keys.just_pressed(KeyCode::Escape) {
            k.pick = None;
        } else if enter {
            pick_take(k);
        } else {
            pointer(k, m);
        }
        return;
    }
    if keys.just_pressed(KeyCode::Escape) {
        if covered(k) {
            actions::close_overlay(k);
        } else if k.place == Place::Studio {
            back(k);
        } else {
            k.focus_visible = false;
        }
        return;
    }
    let activate = enter || (keys.just_pressed(KeyCode::Space) && k.focus_visible);
    // The Studio's rows take the arrows unless a place to click has the
    // keyboard's focus.
    let studio_rows =
        k.place == Place::Studio && k.tool == Tool::Project && !covered(k) && !k.focus_visible;
    if !studio_rows {
        let by = keys.just_pressed(KeyCode::ArrowDown) as i32
            + keys.just_pressed(KeyCode::ArrowRight) as i32
            - keys.just_pressed(KeyCode::ArrowUp) as i32
            - keys.just_pressed(KeyCode::ArrowLeft) as i32;
        if by != 0 {
            if k.place == Place::Studio && k.tool == Tool::Assets && !covered(k) {
                tools::move_asset(k, by);
            } else {
                move_focus(k, by);
            }
        }
        if activate && !press_focus(k) && k.place == Place::Studio && k.tool == Tool::Assets {
            let at = k.asset_cursor;
            actions::run(k, Ui::AssetUse(at));
        }
        mouse_input(k, m);
        return;
    }
    if activate && press_focus(k) {
        return;
    }
    // Up and Down, Left and Right: once, then repeating while held.
    let held = (
        keys.pressed(KeyCode::ArrowDown) as i32 - keys.pressed(KeyCode::ArrowUp) as i32,
        keys.pressed(KeyCode::ArrowRight) as i32 - keys.pressed(KeyCode::ArrowLeft) as i32,
    );
    let moved = match (held, k.repeat) {
        ((0, 0), _) => {
            k.repeat = None;
            (0, 0)
        }
        (h, Some((y, x, at))) if (y, x) == h => {
            if k.now >= at {
                k.repeat = Some((y, x, k.now + 0.06));
                h
            } else {
                (0, 0)
            }
        }
        (h, _) => {
            k.repeat = Some((h.0, h.1, k.now + 0.35));
            h
        }
    };
    let by = moved.0
        + (keys.just_pressed(KeyCode::PageDown) as i32 - keys.just_pressed(KeyCode::PageUp) as i32)
            * PROP_ROWS as i32;
    for _ in 0..by.abs() {
        move_cursor(k, by.signum());
    }
    if moved.1 != 0 {
        step(k, moved.1);
    }
    if keys.just_pressed(KeyCode::Delete) {
        clear(k);
    }
    if enter {
        decide(k);
    } else {
        mouse_input(k, m);
    }
}

fn draw_system(
    mut k: ResMut<Kit>,
    mut frame: ResMut<Ui2dFrame>,
    mut images: ResMut<Assets<Image>>,
) {
    let k = &mut *k;
    if k.paint.is_none() {
        match Paint::new(&mut images, &mut frame) {
            Ok(p) => k.paint = Some(p),
            Err(e) => {
                eprintln!("Mythril Workshop drawing unavailable: {e}");
                return;
            }
        }
    }
    shell::load_pictures(k, &mut images, &mut frame);
    let mut paint = k.paint.take().expect("paint");
    let reduce = match k.store.motion {
        workshop::Motion::Reduced => true,
        workshop::Motion::Full => false,
        workshop::Motion::System => k.os_reduce.load(std::sync::atomic::Ordering::Relaxed),
    };
    let mut c = theme::Ctx {
        p: &mut paint,
        f: &mut frame,
        regions: Vec::new(),
        mouse: k.mouse.at,
        focus: k.focus.clone(),
        focus_visible: k.focus_visible,
        anims: std::mem::take(&mut k.anims),
        dt: k.dt,
        reduce,
        now: k.now,
        scale: k.store.text_scale as f32 / 100.,
    };
    shell::draw(k, &mut c);
    k.regions = std::mem::take(&mut c.regions);
    k.anims = std::mem::take(&mut c.anims);
    paint.flush(&mut images, &mut frame);
    k.paint = Some(paint);
}

/// The window's close button ends the program (and a game it started).
fn close(
    mut k: ResMut<Kit>,
    mut closed: MessageReader<bevy::window::WindowCloseRequested>,
    mut exit: MessageWriter<AppExit>,
) {
    if closed.read().count() > 0 {
        if let Some(mut run) = k.run.take() {
            let _ = run.child.kill();
        }
        exit.write(AppExit::Success);
    }
}

/// Whether Windows is set to show fewer animations ("Animation effects"
/// off), read once in the background.
fn read_os_motion(flag: std::sync::Arc<std::sync::atomic::AtomicBool>) {
    #[cfg(windows)]
    std::thread::spawn(move || {
        use std::os::windows::process::CommandExt;
        let out = std::process::Command::new("reg")
            .args([
                "query",
                r"HKCU\Control Panel\Desktop\WindowMetrics",
                "/v",
                "MinAnimate",
            ])
            .creation_flags(0x0800_0000)
            .output();
        if let Ok(out) = out {
            let text = String::from_utf8_lossy(&out.stdout);
            let off = text
                .lines()
                .find(|l| l.contains("MinAnimate"))
                .and_then(|l| l.split_whitespace().last())
                .is_some_and(|v| v.trim() == "0");
            flag.store(off, std::sync::atomic::Ordering::Relaxed);
        }
    });
    #[cfg(not(windows))]
    let _ = flag;
}

fn part() -> crate::host::Part {
    // The launcher's own folder, where its settings were found.
    if let Some(dir) = creator::game::settings_folder() {
        crate::launcher::set_data_dir(dir);
    }
    let mods_dir = crate::mods::mods_dir();
    let state_dir = crate::mods::state_dir();
    let _ = std::fs::create_dir_all(&mods_dir);
    let (to_worker, jobs) = channel();
    let (answers, from_worker) = channel();
    std::thread::Builder::new()
        .name("mythril workshop".into())
        .spawn(move || worker(jobs, answers))
        .expect("the workshop's worker thread");
    let script: Vec<String> = std::env::var("KH2RW_CREATOR_KEYS")
        .map(|keys| keys.split(',').map(str::to_owned).collect())
        .unwrap_or_default();
    let store = workshop::Store::load(&state_dir);
    let os_reduce = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    read_os_motion(os_reduce.clone());
    let place = if store.first_run_done {
        Place::Home
    } else {
        Place::Setup
    };
    let mut kit = Kit {
        mods_dir,
        state_dir,
        open: Vec::new(),
        sel: Sel::None,
        tree: Vec::new(),
        tree_scroll: 0,
        rows: Vec::new(),
        cursor: 0,
        scroll: 0,
        pick: None,
        typing: None,
        drag: None,
        said: String::new(),
        game: GameData::default(),
        game_note: String::new(),
        to_worker: Mutex::new(to_worker),
        from_worker: Mutex::new(from_worker),
        asked: 0,
        problem: None,
        checking: false,
        armed: None,
        now: 0.,
        dt: 0.,
        repeat: None,
        mouse: Mouse::default(),
        paint: None,
        script,
        script_at: 1.,
        place,
        store,
        library: None,
        lib_sel: None,
        lib_filter: None,
        lib_search: String::new(),
        lib_scroll: 0.,
        lib_drag: None,
        incoming: None,
        setup: setup::start(),
        dialog: None,
        chooser: None,
        toast: None,
        error: None,
        run: None,
        last_log: Vec::new(),
        regions: Vec::new(),
        focus: None,
        focus_visible: false,
        anims: std::collections::HashMap::new(),
        os_reduce,
        tool: Tool::Project,
        before: false,
        raw: false,
        history_open: false,
        redo: Vec::new(),
        saves_seen: 0,
        saved_at: None,
        asset_filter: String::new(),
        asset_kind: None,
        asset_cursor: 0,
        asset_scroll: 0,
        share_project: None,
        pictures: std::collections::HashMap::new(),
        exported: None,
    };
    // The last project opens (else the first), so the Studio does not start
    // empty.
    let folders = pages::mod_folders(&kit.mods_dir);
    let last = kit
        .store
        .last_project
        .clone()
        .filter(|p| folders.iter().any(|(_, f)| f == p));
    match last.or_else(|| folders.first().map(|(_, f)| f.clone())) {
        Some(folder) => select(&mut kit, Sel::Mod(folder)),
        None => refresh(&mut kit),
    }
    actions::reload_library(&mut kit);
    // A mod file the program was opened with (Windows' "Open with").
    if let Some(file) = std::env::args_os()
        .skip(1)
        .map(PathBuf::from)
        .find(|p| p.is_file() || p.is_dir())
    {
        actions::dropped(&mut kit, &file);
    }
    crate::host::Part::new(
        format!("Mythril Workshop {}", env!("CARGO_PKG_VERSION")),
        move |app| {
            app.insert_resource(kit)
                .insert_resource(ClearColor(Color::srgb_u8(0x0a, 0x0f, 0x22)))
                .insert_resource(visual::frame_limit::FrameLimit::new(
                    visual::frame_limit::ORIGINAL_FPS,
                ))
                .add_systems(Update, ((update, draw_system).chain(), close));
        },
    )
}

fn no_other_part(request: crate::host::Request) -> crate::host::Prepared {
    Err(format!(
        "{} is not a part of the Mythril Workshop",
        request.program
    ))
}

/// The Mythril Workshop's window. With `KH2RW_CREATOR_KEYS` it plays those
/// keys by itself behind the owner's windows and closes.
pub fn main() -> std::process::ExitCode {
    let unattended = std::env::var_os("KH2RW_CREATOR_KEYS").is_some();
    crate::host::exit_code(crate::host::run_prepared(
        part(),
        "creator",
        crate::host::Boot {
            visible: true,
            unattended,
            prepare: no_other_part,
        },
        |_| {},
    ))
}

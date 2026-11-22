//! Mythril Studio (docs/creator-kit.md): one window to make mods for the
//! game, laid out like a game-making studio. A ribbon of tabs (Home, Model,
//! Test, View, Plugins) along the top; on the left a sidebar (Home, New,
//! Open and Recent projects, Plugins, Settings, About, and the open
//! project's parts); in the middle the landing page or the editor; on the
//! right the Explorer (the project's parts and the game's assets) over the
//! Properties of what is selected; along the bottom the Output (the
//! Studio's notes, checks and the game's log). Pick-lists are read from the
//! installed game; every change is written to the recipe file at once,
//! kept in the history and checked against the game. Play starts the game
//! in a test room with only the open project on. It makes mods; it does not
//! install or manage them. It draws with the launcher's painter (the
//! system's fonts; the KH2 logo and art are read from the user's own
//! install when it is found) and runs nothing from a mod.
//! [rewrite design: the original has no such tool]
mod actions;
mod art;
mod builder;
mod carry;
mod draw;
mod edges;
mod flow;
mod fx_index;
mod home;
mod info_pages;
mod output;
mod pages;
mod presets;
mod preview;
mod project_file;
mod projects;
mod room_view;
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
use theme::Icon;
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
    /// Keys laid over the block at a place in the file (a pick that sets
    /// several fields of one record).
    MergeAt(PathBuf, Vec<Seg>),
    /// An item recipe's ability: a number (one of the game's) or
    /// `{"made": name}` (one an attack of the mod makes).
    Ability(PathBuf),
}

impl Target {
    fn file(&self) -> &Path {
        match self {
            Target::Key(file, _)
            | Target::Merge(file)
            | Target::Whole(file)
            | Target::Push(file, _)
            | Target::Create(file, _)
            | Target::MergeAt(file, _)
            | Target::Ability(file) => file,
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
    /// A thing of one of the flow's other kinds (enemies, characters,
    /// Drives, limits, summons, maps, sounds, cutscenes).
    Made(PathBuf),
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
    /// A new thing of a kind, in the open project's flow.
    Make(flow::Make),
    /// A file of the user's own for a map or sound recipe.
    PickFile(PathBuf),
    /// The type picker.
    Pick,
    /// A user's own model for an item recipe (a file dialog).
    ImportModel(PathBuf),
    /// A user's own animation for an attack recipe (a file dialog).
    ImportAnimation(PathBuf),
    /// Sora's rig written out for 3D programs.
    ExportRig,
    /// A game model's rig (`obj/NAME.mdlx`) written out for 3D programs.
    ExportRigOf(String),
    /// A user's skinned model as a character's or enemy's look (a file
    /// dialog).
    ImportLook(PathBuf),
    /// The move builder's own (an inspector row's).
    Move(builder::Do),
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
    /// The records and files the flow's table kinds start from.
    pub tables: creator::game::TableRows,
    /// Sora's other bodies (the Drive forms, KH1 Sora): the same skeleton,
    /// so their animations play on him as they are.
    pub borrowed: Vec<Borrowed>,
}

/// A motion set of another body with Sora's skeleton: whose it is, and
/// each motion's number and length in sixtieths of a second.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Borrowed {
    pub set: String,
    pub owner: &'static str,
    pub motions: Vec<(u16, u32)>,
}

/// The bodies whose skeleton is Sora's own, bone for bone (T759: a probe of
/// the installed models).
pub const SORA_BODIES: [(&str, &str); 6] = [
    ("obj/P_EX100_BTLF.mset", "Valor Form"),
    ("obj/P_EX100_MAGF.mset", "Wisdom Form"),
    ("obj/P_EX100_TRIF.mset", "Master Form"),
    ("obj/P_EX100_ULTF.mset", "Final Form"),
    ("obj/P_EX100_HTLF.mset", "Antiform"),
    ("obj/P_EX100_KH1F.mset", "Limit Form"),
];

/// One line of the explorer.
struct Node {
    depth: u8,
    label: String,
    kind: NodeKind,
    /// The recipe does not read right as written.
    mistake: bool,
}

enum NodeKind {
    /// The open project, open or shut.
    Mod(PathBuf, bool),
    /// A heading of the project's parts.
    Group(Icon),
    Open(Sel),
    Do(Act),
    /// "Game assets", open or shut.
    Assets(bool),
    /// One kind of the game's assets: the browser shows it.
    Asset(u8, Icon, usize),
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
    /// One of the Studio's own fields (filters, Share, project names).
    Ws(Field),
}

/// The Studio's own fields typed into.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Field {
    AssetSearch,
    /// The Ability Builder's library search.
    BuilderSearch,
    ExplorerFilter,
    PropsFilter,
    OutputFilter,
    ShareTitle,
    ShareDescription,
    ShareVersion,
    ShareChangelog,
    ShareTag,
    ShareDependency,
    ShareAuthor,
    ProjectName,
    /// The project in `Kit::renaming`.
    ProjectRename,
}

impl Purpose {
    /// The question a new thing's name is asked with (none: the text goes
    /// into the row or field it belongs to).
    fn asks(&self) -> Option<&'static str> {
        match self {
            Purpose::NewMod => Some("Name of the new project"),
            Purpose::NewAttack(_) => Some("Name of the new attack"),
            Purpose::NewSpell(_) => Some("Name of the new spell"),
            Purpose::Ws(Field::ProjectName) => Some("Name of the new project"),
            Purpose::Ws(Field::ProjectRename) => Some("New name of this project"),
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
    /// The keys held with it.
    ctrl: bool,
    shift: bool,
    alt: bool,
}

/// A recipe for the worker to check against the game: its number (the
/// newest asked wins), kind, mod name, file stem, text and mod folder.
type CheckJob = (u64, &'static str, String, String, Vec<u8>, PathBuf);

enum FromWorker {
    Game(Box<Result<GameData, String>>),
    Checked(u64, Option<recipe::Problem>),
}

/// The Studio's places (the centre of the window).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    Setup,
    /// The landing page.
    Home,
    Projects,
    Studio,
    Share,
    Settings,
    Plugins,
    About,
    Tutorials,
}

/// What the centre of the Studio shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tool {
    /// The open project's editor.
    Project,
    /// The game's assets.
    Assets,
}

/// The ribbon's tabs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ribbon {
    Home,
    View,
    Help,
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

/// The panels the View menu shows and hides.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Panel {
    Explorer,
    Properties,
    Output,
}

/// Everything a click, Enter or the palette can do outside the editor's
/// own rows.
#[derive(Clone, Debug, PartialEq)]
pub enum Ui {
    Go(Place),
    Tab(Ribbon),
    Play,
    /// Play from the game's title instead of the test room.
    PlayTitle,
    StopGame,
    ReloadGame,
    HideGameCard,
    Palette,
    Choice(usize),
    CloseOverlay,
    /// Start typing into one of the Studio's own fields.
    Type(Field),
    // First run.
    SetupUse(usize),
    SetupBrowse,
    SetupNext,
    SetupBack,
    /// Past a game check that did not pass.
    SetupSkipCheck,
    /// A folder dialog for the projects (or exports) folder.
    SetupProjectsBrowse,
    SetupExportsBrowse,
    /// Settings' folder dialogs.
    ProjectsFolderBrowse,
    ExportsFolderBrowse,
    /// A project folder chosen with a dialog.
    OpenProjectBrowse,
    // The test room view.
    RoomSelect(room_view::Who),
    /// Donald (0) or Goofy (1) in or out.
    RoomParty(usize),
    /// The Add menu, its Items list, and a new item of one of the list's
    /// kinds.
    AddMenu,
    AddItems,
    /// A place in the Items list (`actions::ADD_ITEMS`).
    AddItem(usize),
    /// The list of the project's things in place of the test room.
    Things,
    /// One of the menu bar's menus (File, Edit, View, Help).
    Menu(u8),
    /// The sidebar folded away or back.
    ToggleSidebar,
    /// Sounds while the timeline is scrubbed, on or off.
    ToggleScrubSound,
    /// The 3D views' frames a second (0: the display's).
    ViewFps(u32),
    /// The 3D views' frame rates offered (a menu).
    ViewFpsMenu,
    /// The test room's panel closed or opened.
    RoomPanel,
    /// The Studio closed (File, Exit).
    Quit,
    /// A new ability's start question: one of its checkmarks (0 ground,
    /// 1 air, 2 finisher), and Create.
    AbilityKind(u8),
    AbilityCreate,
    // Landing page and projects.
    Resume,
    NewProject,
    Recent,
    Use(Template),
    Docs,
    Community,
    Tutorial(usize),
    ProjOpen(PathBuf),
    ProjDuplicate(PathBuf),
    ProjRename(PathBuf),
    ProjDelete(PathBuf),
    ProjDeleteYes(PathBuf),
    // The editor.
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
    Duplicate,
    DeleteSel,
    CheckProject,
    AssetPick(usize),
    AssetUse(usize),
    AssetKind(Option<u8>),
    /// The asset browser on one kind.
    Browse(Option<u8>),
    /// The Explorer's project or "Game assets" opened or shut.
    ExplorerOpen(Option<PathBuf>),
    // Panels and the Output.
    Panel(Panel),
    ResetLayout,
    OutLevelMenu,
    OutFromMenu,
    OutLevel(Option<output::Level>),
    OutFrom(Option<output::From>),
    OutClear,
    OutCopy,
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
    // The creation flow.
    /// "What do you want to make?"
    FlowPick,
    FlowNew(flow::Make),
    FlowOpen(PathBuf),
    FlowStep(usize),
    FlowMore,
    /// Back to the list of the project's things.
    FlowList,
    /// A step's row: the cursor goes there and it is pressed.
    Row(usize),
    /// A number row's minus or plus.
    RowStep(usize, i32),
    /// The many-panel editor in place of the flow (View).
    Classic,
    /// The preview's Play or Pause.
    PreviewPlay,
    /// A file dialog's answer: the user's model for this recipe.
    ImportModelFor(PathBuf),
    /// A file dialog's answer: the user's animation for this recipe.
    ImportAnimationFor(PathBuf),
    /// A file dialog's answer: the user's look for this recipe.
    ImportLookFor(PathBuf),
    /// The Explorer's sound, voice or music line played (the next sound of
    /// a bank each press).
    AssetPlay(usize),
    /// A file dropped on the window, imported into a thing of this kind.
    DropImport(PathBuf, flow::Make),
    /// The move builder's buttons.
    Build(builder::Do),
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
    /// A menu of the menu bar (its place there): drawn as a drop-down.
    pub menu: Option<u8>,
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

/// A brief note at the bottom, with Undo where it can be undone.
pub struct Toast {
    pub text: String,
    pub undo: Option<Undo>,
    pub at: f32,
}

#[derive(Clone)]
pub enum Undo {
    /// The editor's last change.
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
    /// The project it was started with.
    pub project: Option<PathBuf>,
    pub log: std::sync::Arc<Mutex<std::collections::VecDeque<String>>>,
    /// What it has said so far (moved out of `log` into the Output too).
    pub lines: Vec<String>,
    pub started: f32,
    pub card: bool,
    /// The game's arguments, to start it again (Reload changes).
    pub args: Vec<std::ffi::OsString>,
}

/// One change in the editor's history: the file and what it held before
/// (none: it was not there).
pub struct Change {
    pub file: PathBuf,
    pub before: Option<Vec<u8>>,
    pub at: std::time::SystemTime,
}

/// A new ability's start question: how it is used.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NewAbility {
    pub ground: bool,
    pub air: bool,
    pub finisher: bool,
}

/// The first run's three steps.
pub struct Setup {
    pub step: u8,
    pub found: Vec<PathBuf>,
    pub chosen: Option<PathBuf>,
    pub job: Option<crate::launcher::Job>,
    /// The check's result: the game's build, or why not.
    pub result: Option<Result<String, String>>,
    /// Next was pressed: the check's pass goes on to the next step.
    pub go_on: bool,
    /// Where projects are saved and exports written.
    pub projects: PathBuf,
    pub exports: PathBuf,
}

#[derive(Resource)]
struct Kit {
    mods_dir: PathBuf,
    /// Where `mods.json` and the Studio's own file are kept.
    state_dir: PathBuf,
    /// The project and asset folders shown open in the Explorer.
    open: Vec<PathBuf>,
    assets_open: bool,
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
    /// In the Studio's words (`builder::plain`).
    problem: Option<String>,
    /// The recipe the problem is in and its part (`hits[0].like`; empty:
    /// the whole recipe), for the move builder to mark the clip.
    problem_at: Option<(PathBuf, String)>,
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
    /// [Test] Key presses and wheel turns the script hands to the window's
    /// own input (`key:`, `wheel:`), written as the OS's input messages by
    /// `inject`; while one is under way the window takes input as it does
    /// from a person, the mouse held at `script_mouse`.
    inject: Vec<Inject>,
    script_mouse: Option<[f32; 2]>,
    place: Place,
    ribbon: Ribbon,
    store: workshop::Store,
    /// The user's projects, read again when the list is shown.
    projects: Vec<workshop::Project>,
    /// Home's list: the projects opened last, then the rest.
    recent: Vec<workshop::Project>,
    /// The game's files being read ahead (the launcher's preload).
    preload: Option<crate::preload::Preload>,
    /// The project being renamed.
    renaming: Option<PathBuf>,
    /// How far the Projects page is scrolled.
    projects_scroll: f32,
    /// The guide shown on the Tutorials page.
    tutorial: usize,
    setup: Setup,
    /// A system file or folder dialog that is open, and what it is for.
    dialog: Option<(Ui, crate::launcher::folder_dialog::Picker)>,
    chooser: Option<Chooser>,
    toast: Option<Toast>,
    error: Option<ErrorCard>,
    run: Option<GameRun>,
    /// The last run's log, kept after it closes.
    last_log: Vec<String>,
    output: output::Output,
    explorer_filter: String,
    props_filter: String,
    regions: Vec<(Rect, Ui)>,
    focus: Option<Ui>,
    focus_visible: bool,
    anims: std::collections::HashMap<u64, f32>,
    /// [Debug] How fast the Studio's clock runs (`KH2RW_STUDIO_TIME_SCALE`,
    /// script `timescale:`): 0.25 shows every animation at quarter speed.
    time_scale: f32,
    /// The last input was a key: what it changes does not animate.
    keyed: bool,
    /// Timed changes in progress (press feedback, the builder's settles).
    tweens: std::collections::HashMap<u64, theme::Tween>,
    /// Until when a tooltip opens at once (one was just shown nearby).
    tip_warm: f32,
    /// Windows asks for less motion.
    os_reduce: std::sync::Arc<std::sync::atomic::AtomicBool>,
    tool: Tool,
    before: bool,
    raw: bool,
    history_open: bool,
    redo: Vec<Change>,
    /// Saves seen, and when the newest was (the status bar's flash).
    saves_seen: u64,
    /// When the open projects were last written into their `.msp` files.
    msp_written: f32,
    saved_at: Option<(f32, std::time::SystemTime)>,
    asset_filter: String,
    asset_kind: Option<u8>,
    asset_cursor: usize,
    asset_scroll: usize,
    share_project: Option<PathBuf>,
    /// Pictures shown (covers, screenshots): sheet and size, or None when
    /// it cannot be shown.
    pictures: std::collections::HashMap<PathBuf, Option<(usize, [u32; 2])>>,
    /// The KH2 logo and art from the user's install.
    art: art::Art,
    /// The last export written.
    exported: Option<PathBuf>,
    /// The creation flow open on one thing of the project.
    flow: Option<flow::Flow>,
    /// A new ability is being asked about (its start question is shown).
    new_ability: Option<NewAbility>,
    /// File, Exit was chosen.
    quit: bool,
    /// The project's test room in 3D (its view when nothing is open).
    room: room_view::View,
    /// The list of the project's things is shown in place of the room.
    things_open: bool,
    /// The type picker is shown, and how many rows it is scrolled.
    picker: bool,
    picker_scroll: usize,
    /// How far Settings is scrolled (design pixels).
    settings_scroll: f32,
    /// How far the list of the project's things is scrolled.
    list_scroll: usize,
    /// The live 3D preview's state.
    preview: preview::View,
    /// Window pixels per design pixel (the monitor's scale).
    px: f32,
    /// [Test] A window size asked for by the script (`size:WxH`, physical).
    want_size: Option<[u32; 2]>,
    /// [Test] A display scale asked for by the script (`scale:1.5`).
    want_scale: Option<f32>,
    /// The window's place last seen, and when it last changed (saved once
    /// it holds still a moment).
    window_seen: Option<workshop::WindowPlace>,
    window_changed: Option<f32>,
    /// A panel edge being dragged.
    resizing: Option<Edge>,
    /// The text cut short under the mouse, and since when (its tooltip).
    tip: Option<(String, f32)>,
    /// Something on screen was still moving at the last drawing.
    busy: bool,
    /// An Explorer line held by the mouse (dragged onto a step's field).
    carry: Option<carry::Carry>,
    /// A file from Windows held over the window.
    file_over: Option<PathBuf>,
    /// The move builder (an ability's or a spell's Move step).
    builder: builder::State,
}

/// A panel edge the mouse can drag.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Edge {
    Side,
    Dock,
    DockSplit,
    Output,
    Preview,
    AssetList,
}

/// Where Blender is, when the owner chose it (Settings); else it is
/// looked for in the usual places.
static BLENDER: Mutex<Option<PathBuf>> = Mutex::new(None);

pub fn blender_path() -> Option<PathBuf> {
    let chosen = BLENDER.lock().ok().and_then(|b| b.clone());
    creator::import::find_blender(chosen.as_deref())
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
    pages::forget(file);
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

fn grow_rect(r: Rect, by: f32) -> Rect {
    theme::grow(r, by)
}

// The shell, in the design canvas (the window in logical pixels,
// `theme::cw` x `theme::ch`).
pub const TABS_H: f32 = 28.;
pub const TOP_H: f32 = 72.;
/// The status bar's height along the bottom.
pub const STATUS_H: f32 = 20.;

/// The sizes the owner drags panels to (kept in the store), and the
/// limits they keep to.
pub mod sizes {
    use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
    static SIDE: AtomicU32 = AtomicU32::new(188);
    static DOCK: AtomicU32 = AtomicU32::new(360);
    static OUTPUT: AtomicU32 = AtomicU32::new(136);
    /// The Explorer's share of the right dock over the Properties, in %.
    static SPLIT: AtomicU32 = AtomicU32::new(46);
    static FOLDED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

    pub fn set(store: &super::workshop::Store) {
        FOLDED.store(store.sidebar_hidden, Relaxed);
        SIDE.store(store.side_w, Relaxed);
        DOCK.store(store.dock_w, Relaxed);
        OUTPUT.store(store.output_h, Relaxed);
        SPLIT.store(store.dock_split, Relaxed);
    }

    /// The sidebar's width, kept to 150-320 and a fifth of the window.
    pub fn side_w() -> f32 {
        if FOLDED.load(Relaxed) {
            return 0.;
        }
        let most = (super::theme::cw() * 0.22).max(150.);
        (SIDE.load(Relaxed) as f32).clamp(150., 320f32.min(most))
    }

    /// The right dock's width.
    pub fn dock_w() -> f32 {
        let most = (super::theme::cw() * 0.36).max(220.);
        (DOCK.load(Relaxed) as f32).clamp(220., 640f32.min(most))
    }

    /// The Output's height.
    pub fn output_h() -> f32 {
        let most = (super::theme::ch() * 0.45).max(90.);
        (OUTPUT.load(Relaxed) as f32).clamp(90., most)
    }

    /// The Explorer's share of the dock over the Properties.
    pub fn dock_split() -> f32 {
        (SPLIT.load(Relaxed) as f32 / 100.).clamp(0.15, 0.85)
    }
}

pub use sizes::{dock_w, output_h, side_w};

/// The status bar's top.
pub fn status_y() -> f32 {
    theme::ch() - STATUS_H
}
/// A panel's title bar.
pub const PANEL_HEAD: f32 = 26.;
// The editor.
pub const STUDIO_Y: f32 = TOP_H;
pub const TREE_ROW: f32 = 22.;
pub const PROP_ROW: f32 = 32.;
pub const CARD_H: f32 = 196.;
pub const TRACK_STEP: f32 = 26.;
pub const TRACK_H: f32 = 19.;
pub const PICK_ROW: f32 = 26.;

/// The list a choice is picked from, in the middle of the window, as many
/// rows tall as fit (up to 20).
pub fn pick_rect() -> Rect {
    let w = 620f32.min(theme::cw() - 40.);
    let h = (pick_rows() as f32 * PICK_ROW + 104.).min(theme::ch() - 40.);
    [
        ((theme::cw() - w) / 2.).round(),
        ((theme::ch() - h) / 2.).round().max(20.),
        w,
        h,
    ]
}

pub fn pick_top() -> f32 {
    pick_rect()[1] + 74.
}

pub fn pick_rows() -> usize {
    (((theme::ch() - 40. - 104.) / PICK_ROW) as usize).clamp(6, 20)
}

/// Where the centre and the panels are this frame, from the View menu's
/// choices: the Explorer over the Properties on the right, the Output
/// along the bottom of the centre.
#[derive(Clone, Copy, Debug)]
pub struct Layout {
    pub center: Rect,
    pub explorer: Option<Rect>,
    pub props: Option<Rect>,
    pub output: Option<Rect>,
}

impl Layout {
    /// Share and Settings are whole pages: the panels step aside for them.
    fn of(k: &Kit) -> Self {
        let page = matches!(
            k.place,
            Place::Share | Place::Settings | Place::Setup | Place::Home
        ) || builder::active(k);
        let mut store = k.store.clone();
        if page {
            store.show_explorer = false;
            store.show_properties = false;
            store.show_output = false;
        }
        Self::of_store(&store)
    }

    fn of_store(store: &workshop::Store) -> Self {
        let dock = store.show_explorer || store.show_properties;
        let right = if dock {
            theme::cw() - dock_w()
        } else {
            theme::cw()
        };
        let bottom = if store.show_output {
            status_y() - output_h()
        } else {
            status_y()
        };
        let full = status_y() - TOP_H;
        let (explorer, props) = match (store.show_explorer, store.show_properties) {
            (true, true) => {
                let h = (full * sizes::dock_split()).round();
                (
                    Some([right, TOP_H, dock_w(), h]),
                    Some([right, TOP_H + h, dock_w(), full - h]),
                )
            }
            (true, false) => (Some([right, TOP_H, dock_w(), full]), None),
            (false, true) => (None, Some([right, TOP_H, dock_w(), full])),
            (false, false) => (None, None),
        };
        Self {
            center: [side_w(), TOP_H, right - side_w(), bottom - TOP_H],
            explorer,
            props,
            output: store.show_output.then_some([
                side_w(),
                bottom,
                right - side_w(),
                status_y() - bottom,
            ]),
        }
    }

    /// The Explorer's first row, and how many rows it shows.
    pub fn tree(&self) -> (f32, usize) {
        self.explorer.map_or((0., 0), |r| {
            let top = r[1] + PANEL_HEAD + 34.;
            (top, ((r[1] + r[3] - top - 4.) / TREE_ROW).max(0.) as usize)
        })
    }

    /// The Properties' first row, how many rows it shows, and where the
    /// help under them starts.
    pub fn prop_rows(&self) -> (f32, usize, f32) {
        self.props.map_or((0., 0, 0.), |r| {
            let top = r[1] + PANEL_HEAD + 34.;
            let help = r[1] + r[3] - 70.;
            (top, ((help - top - 6.) / PROP_ROW).max(0.) as usize, help)
        })
    }
}

/// The mod a selection belongs to.
fn mod_of(sel: &Sel) -> Option<PathBuf> {
    match sel {
        Sel::None => None,
        Sel::Mod(folder) => Some(folder.clone()),
        Sel::Attack(file)
        | Sel::Hit(file, _)
        | Sel::Spell(file)
        | Sel::Item(file)
        | Sel::Text(file)
        | Sel::Made(file) => Some(pages::mod_of(file)),
    }
}

/// The recipe file a selection edits, and its kind.
fn recipe_of(sel: &Sel) -> Option<(&Path, &'static str)> {
    match sel {
        Sel::Attack(file) | Sel::Hit(file, _) => Some((file, recipe::ATTACKS)),
        Sel::Spell(file) => Some((file, recipe::SPELLS)),
        Sel::Item(file) => Some((file, tables::ITEMS)),
        Sel::Text(file) => Some((file, tables::TEXTS)),
        Sel::Made(file) => flow::kind_of(file).map(|kind| (file.as_path(), kind)),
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
    /// Where it is drawn: the left of the bars, their width, the first
    /// track's top and the top of the whole timeline.
    bars_x: f32,
    bars_w: f32,
    track_top: f32,
}

/// The editor's middle: the centre's rectangle.
fn middle_rect(k: &Kit) -> Rect {
    flow::timeline_frame(k).unwrap_or_else(|| Layout::of(k).center)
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
        self.bars_x + frame / self.frames * self.bars_w
    }

    fn frame(&self, x: f32) -> f32 {
        (x - self.bars_x) / self.bars_w * self.frames
    }

    fn bar(&self, track: usize, bar: [f32; 2]) -> Rect {
        let y = self.track_top + track as f32 * TRACK_STEP;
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
    let m = middle_rect(k);
    let top = m[1] + CARD_H;
    Some(Timeline {
        bars_x: m[0] + 120.,
        bars_w: m[2] - 120. - 18.,
        track_top: top + 58.,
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
        | Sel::Text(file)
        | Sel::Made(file) => !file.is_file(),
    };
    if gone {
        k.flow = None;
        k.sel = mod_of(&k.sel)
            .filter(|folder| folder.join("mod.json").is_file())
            .map_or(Sel::None, Sel::Mod);
    }
    k.tree = explorer_tree(k);
    let rows = Layout::of(k).tree().1.max(1);
    k.tree_scroll = k.tree_scroll.min(k.tree.len().saturating_sub(rows));
    // The flow keeps to the selected thing.
    if let Some(f) = &k.flow
        && recipe_of(&k.sel).map(|(file, _)| file) != Some(f.file.as_path())
    {
        k.flow = None;
    }
    k.rows = match &k.sel {
        _ if k.flow.is_some() && !k.store.classic => flow::rows(k),
        Sel::None => Vec::new(),
        Sel::Mod(folder) => pages::one_mod(folder),
        Sel::Attack(file) => pages::attack(file, &k.game),
        Sel::Hit(file, index) => pages::hit(file, *index, &k.game),
        Sel::Spell(file) => pages::spell(file, &k.game),
        Sel::Item(file) => pages::item(file, &k.game),
        Sel::Text(file) => pages::text(file, &k.game),
        Sel::Made(file) => match flow::make_of(file) {
            Some(make) => flow::step_rows(make, flow::Step::Basics, file, &k.game).0,
            None => Vec::new(),
        },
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
    let rows = prop_rows(k);
    if at >= k.scroll + rows {
        k.scroll = at + 1 - rows;
    }
    k.scroll = k.scroll.min(k.rows.len().saturating_sub(rows));
}

/// How many property rows the Properties panel shows now.
fn prop_rows(k: &Kit) -> usize {
    if flow_rows(k) {
        return flow::page(k).rows.max(1);
    }
    Layout::of(k).prop_rows().1.max(1)
}

/// The rows are a flow step's, laid out in the centre.
fn flow_rows(k: &Kit) -> bool {
    k.flow.is_some() && !k.store.classic && k.place == Place::Studio && k.tool == Tool::Project
}

/// The project the Explorer and the sidebar show: the selection's, else the
/// last one opened.
fn current_project(k: &Kit) -> Option<PathBuf> {
    mod_of(&k.sel)
        .or_else(|| k.store.last_project.clone())
        .filter(|p| p.join("mod.json").is_file())
}

/// The Explorer: the open project with its parts (the ones the Studio can
/// make, then those coming later), then the game's assets by kind. The
/// filter keeps the lines whose name has its letters (and their headings).
fn explorer_tree(k: &Kit) -> Vec<Node> {
    let node = |depth: u8, label: &str, kind: NodeKind| Node {
        depth,
        label: label.to_owned(),
        kind,
        mistake: false,
    };
    let mut tree = Vec::new();
    match current_project(k) {
        Some(folder) => {
            let open = k.open.contains(&folder);
            tree.push(node(
                0,
                &pages::mod_name(&folder),
                NodeKind::Mod(folder.clone(), open),
            ));
            if open {
                let groups = [
                    (
                        "Attacks & movesets",
                        recipe::ATTACKS,
                        "+ New attack",
                        Act::NewAttack(folder.clone()),
                        Icon::Attack,
                    ),
                    (
                        "Spells",
                        recipe::SPELLS,
                        "+ New spell",
                        Act::NewSpell(folder.clone()),
                        Icon::Spell,
                    ),
                    (
                        "Items & weapons",
                        tables::ITEMS,
                        "+ Change an item",
                        Act::NewItem(folder.clone()),
                        Icon::Keyblade,
                    ),
                    (
                        "Text",
                        tables::TEXTS,
                        "+ Change text",
                        Act::NewText(folder.clone()),
                        Icon::Text,
                    ),
                ];
                for (group, kind, add, act, icon) in groups {
                    tree.push(node(1, group, NodeKind::Group(icon)));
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
                    tree.push(node(2, add, NodeKind::Do(act)));
                }
                // Enemies, characters, Drives, limits, summons, maps,
                // sounds and cutscene plans.
                tree.push(node(1, "Other things", NodeKind::Group(Icon::Box)));
                for (make, file) in flow::things(&folder) {
                    if !matches!(flow::sel_of(make, file.clone()), Sel::Made(_)) {
                        continue;
                    }
                    tree.push(Node {
                        depth: 2,
                        label: format!("{} ({})", pages::title(&file), make.one()),
                        mistake: !flow::reads_right(make, &file),
                        kind: NodeKind::Open(Sel::Made(file)),
                    });
                }
                tree.push(node(2, "+ Add another", NodeKind::Do(Act::Pick)));
            }
        }
        None => tree.push(node(0, "+ New project", NodeKind::Do(Act::NewMod))),
    }
    tree.push(node(0, "Game assets", NodeKind::Assets(k.assets_open)));
    if k.assets_open {
        let g = &k.game;
        let kinds = [
            (0, "Attacks", Icon::Attack, g.attacks.len()),
            (1, "Animations", Icon::Studio, g.animations.len()),
            (2, "Spells", Icon::Spell, g.spells.len()),
            (3, "Abilities", Icon::Star, g.abilities.len()),
            (4, "Items & weapons", Icon::Keyblade, g.items.len()),
            (5, "Text", Icon::Text, g.texts.len()),
        ];
        for (kind, label, icon, count) in kinds {
            tree.push(node(1, label, NodeKind::Asset(kind, icon, count)));
        }
    }
    let wanted = k.explorer_filter.to_lowercase();
    if wanted.is_empty() {
        return tree;
    }
    // Lines that match, the project and asset roots, and a heading only
    // when something under it matches.
    let matches = |n: &Node| n.label.to_lowercase().contains(&wanted);
    let mut kept: Vec<Node> = Vec::new();
    let mut heading: Option<Node> = None;
    for n in tree {
        match n.kind {
            NodeKind::Mod(..) | NodeKind::Assets(_) => {
                heading = None;
                kept.push(n);
            }
            NodeKind::Group(_) => {
                if matches(&n) {
                    kept.push(n);
                    heading = None;
                } else {
                    heading = Some(n);
                }
            }
            NodeKind::Do(_) => {}
            _ if matches(&n) => {
                if let Some(h) = heading.take() {
                    kept.push(h);
                }
                kept.push(n);
            }
            _ => {}
        }
    }
    kept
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
    k.problem_at = None;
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
        tables::TEXTS => tables::text(&text).err(),
        kind if tables::TABLE_KINDS.contains(&kind) => tables::table(&text).err(),
        _ => {
            // Maps, sounds and cutscene plans: a block with a name.
            k.problem = flow::plain_problem(&text);
            return;
        }
    };
    if let Some(problem) = written {
        k.problem = Some(builder::plain(&problem));
        k.problem_at = Some((file.to_path_buf(), problem.field));
        return;
    }
    // Text recipes change words the game has: as written is all there is
    // to check. Item recipes are made into the game's item table.
    if kind == tables::TEXTS {
        return;
    }
    if let Ok(to) = k.to_worker.lock()
        && to
            .send((k.asked, kind, name, stem, text, pages::mod_of(file)))
            .is_ok()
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
            let _ = out.send(FromWorker::Game(Box::new(Err(why))));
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
            tables: creator::game::table_rows(&game).unwrap_or_default(),
            borrowed: SORA_BODIES
                .iter()
                .filter_map(|&(set, owner)| {
                    let motions = creator::game::set_motions(&game, set).ok()?;
                    Some(Borrowed {
                        set: set.to_owned(),
                        owner,
                        motions,
                    })
                })
                .collect(),
        })
    })();
    let _ = out.send(FromWorker::Game(Box::new(lists.map_err(|e| e.to_string()))));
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
        let (asked, kind, name, stem, text, folder) = job;
        let found = kit::recipe_problem(kind, &name, &stem, &text, Some(&folder), Some(&read));
        let _ = out.send(FromWorker::Checked(asked, found));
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
        Target::Ability(_) => {
            if let Some(map) = block.as_object_mut() {
                let made = value.as_ref().and_then(|v| v.get("made")).cloned();
                match (made, value) {
                    (Some(name), _) => {
                        map.insert("ability_made".into(), name);
                        if let Some(Value::Object(stats)) = map.get_mut("stats") {
                            stats.remove("ability");
                        }
                    }
                    (None, Some(id)) => {
                        map.remove("ability_made");
                        if let Value::Object(stats) =
                            map.entry("stats").or_insert_with(|| json!({}))
                        {
                            stats.insert("ability".into(), id);
                        }
                    }
                    (None, None) => {}
                }
            }
        }
        Target::MergeAt(_, path) => {
            let mut at = pages::get(&block, path)
                .cloned()
                .unwrap_or_else(|| json!({}));
            if let (Some(map), Some(Value::Object(new))) = (at.as_object_mut(), value) {
                for (key, value) in new {
                    map.insert(key, value);
                }
            }
            pages::set(&mut block, path, Some(at));
        }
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
        if builder::stop_at(k, folder, file, problem) {
            return;
        }
        k.error = Some(ErrorCard {
            what: "The project cannot be played yet.".into(),
            why: builder::plain_in(folder, file, problem),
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
                match flow::make_of(&file) {
                    Some(make) if !k.store.classic => flow::open(k, make, file, 0),
                    _ => select(
                        k,
                        match kind {
                            recipe::ATTACKS => Sel::Attack(file),
                            recipe::SPELLS => Sel::Spell(file),
                            tables::ITEMS => Sel::Item(file),
                            _ => Sel::Text(file),
                        },
                    ),
                }
                return;
            }
        }
        Act::Choose(target, value) => {
            let done = put(&target, Some(value));
            say(k, done.map(|()| String::new()));
            k.pick = None;
        }
        Act::Make(make) => {
            flow::create(k, make);
            return;
        }
        Act::Pick => {
            actions::run(k, Ui::FlowPick);
            return;
        }
        Act::ImportModel(file) => {
            k.dialog = Some((
                Ui::ImportModelFor(file),
                crate::launcher::folder_dialog::open_file_named(
                    "Choose your model",
                    None,
                    "3D model (.glb .gltf .obj .fbx .blend)",
                    &["glb", "gltf", "obj", "fbx", "blend"],
                ),
            ));
            return;
        }
        Act::ImportAnimation(file) => {
            k.dialog = Some((
                Ui::ImportAnimationFor(file),
                crate::launcher::folder_dialog::open_file_named(
                    "Choose your animation",
                    None,
                    "Animation (.glb .gltf .fbx .blend)",
                    &["glb", "gltf", "fbx", "blend"],
                ),
            ));
            return;
        }
        Act::ExportRig => {
            flow::export_rig(k, "P_EX100");
            return;
        }
        Act::ExportRigOf(model) => {
            flow::export_rig(k, &model);
            return;
        }
        Act::Move(d) => builder::run(k, d),
        Act::ImportLook(file) => {
            k.dialog = Some((
                Ui::ImportLookFor(file),
                crate::launcher::folder_dialog::open_file_named(
                    "Choose your model",
                    None,
                    "Skinned 3D model (.glb .gltf .fbx .blend)",
                    &["glb", "gltf", "fbx", "blend"],
                ),
            ));
            return;
        }
        Act::PickFile(file) => {
            let map = pages::load(&file)
                .get("replaces")
                .and_then(Value::as_str)
                .is_some_and(|r| r.ends_with(".map"));
            let (title, label, kind) = if map {
                ("Choose your map file", "KH2 map", "map")
            } else {
                ("Choose your sound file", "PC sound (.scd)", "scd")
            };
            k.dialog = Some((
                Ui::FlowOpen(file),
                crate::launcher::folder_dialog::open_file_named(title, None, label, &[kind]),
            ));
            return;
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
    if k.flow.is_some() || k.picker {
        flow::leave(k);
        return;
    }
    let up = match &k.sel {
        Sel::Hit(file, _) => Some(Sel::Attack(file.clone())),
        Sel::Attack(file)
        | Sel::Spell(file)
        | Sel::Item(file)
        | Sel::Text(file)
        | Sel::Made(file) => Some(Sel::Mod(pages::mod_of(file))),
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
            if pick.cursor >= pick.scroll + pick_rows() {
                pick.scroll = pick.cursor + 1 - pick_rows();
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
            pick.scroll = (pick.scroll as i32 + by)
                .clamp(0, count.saturating_sub(pick_rows()) as i32)
                as usize;
        }
        let row = ((at[1] - pick_top()) / PICK_ROW).floor();
        let over = (inside(pick_rect(), at) && row >= 0. && row < pick_rows() as f32)
            .then(|| pick.scroll + row as usize)
            .filter(|&i| i < count);
        if let Some(i) = over {
            pick.cursor = i;
            if m.pressed {
                pick_take(k);
            }
        } else if (m.pressed && !inside(pick_rect(), at)) || m.right {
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
    if let Some(r) = flow::preview_rect(k).filter(|r| inside(*r, at) || k.preview.drag.is_some()) {
        let bar = flow::scrub_rect(r);
        if m.wheel != 0. {
            k.preview.zoom =
                (k.preview.zoom * if m.wheel > 0. { 1.15 } else { 1. / 1.15 }).clamp(0.2, 8.);
        }
        if m.pressed && inside(grow_rect(bar, 6.), at) && k.preview.ticks > 0. {
            k.preview.playing = false;
            k.preview.tick = ((at[0] - bar[0]) / bar[2]).clamp(0., 1.) * k.preview.ticks;
            return;
        }
        if m.pressed && inside(flow::picture_rect(r), at) {
            k.preview.drag = Some(at);
        }
        if let Some(from) = k.preview.drag {
            if m.down {
                k.preview.yaw -= (at[0] - from[0]) * 0.012;
                k.preview.pitch = (k.preview.pitch + (at[1] - from[1]) * 0.01).clamp(-1.2, 1.4);
                k.preview.drag = Some(at);
            } else {
                k.preview.drag = None;
            }
        }
        return;
    }
    if m.right {
        back(k);
        return;
    }
    let l = Layout::of(k);
    // The Explorer.
    if let Some(r) = l.explorer.filter(|r| inside(*r, at)) {
        let (top, rows) = l.tree();
        if m.wheel != 0. {
            let by = if m.wheel > 0. { -3 } else { 3 };
            k.tree_scroll = (k.tree_scroll as i32 + by)
                .clamp(0, k.tree.len().saturating_sub(rows) as i32)
                as usize;
        }
        let row = ((at[1] - top) / TREE_ROW).floor();
        if m.pressed && at[1] < r[1] + r[3] && row >= 0. && row < rows as f32 {
            explorer_click(k, k.tree_scroll + row as usize);
        }
        return;
    }
    // The Properties.
    if let Some(r) = l.props.filter(|r| inside(*r, at)) {
        let (top, rows, _) = l.prop_rows();
        if m.wheel != 0. {
            let by = if m.wheel > 0. { -1 } else { 1 };
            for _ in 0..3 {
                move_cursor(k, by);
            }
        }
        let row = ((at[1] - top) / PROP_ROW).floor();
        if m.pressed && at[1] < r[1] + r[3] && row >= 0. && row < rows as f32 {
            let shown = shown_props(k);
            if let Some(&i) = shown.get(k.scroll.min(shown.len()) + row as usize)
                && k.rows.get(i).is_some_and(|r| r.kind != Kind::Head)
            {
                k.cursor = i;
                decide(k);
            }
        }
        return;
    }
    if k.place != Place::Studio || k.tool != Tool::Project || !inside(l.center, at) {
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

/// The property rows the filter leaves, by their place in `rows` (all of
/// them, headings too, when nothing is typed).
fn shown_props(k: &Kit) -> Vec<usize> {
    let wanted = k.props_filter.to_lowercase();
    (0..k.rows.len())
        .filter(|&i| {
            let r = &k.rows[i];
            wanted.is_empty()
                || (r.kind != Kind::Head
                    && (r.label.to_lowercase().contains(&wanted)
                        || r.value.to_lowercase().contains(&wanted)))
        })
        .collect()
}

/// A click on the Explorer's line `i`.
fn explorer_click(k: &mut Kit, i: usize) {
    let Some(kind) = k.tree.get(i).map(|n| &n.kind) else {
        return;
    };
    match kind {
        NodeKind::Mod(folder, open) => {
            let folder = folder.clone();
            // A click on the selected project shuts or opens it.
            if k.sel == Sel::Mod(folder.clone()) && *open {
                k.open.retain(|f| *f != folder);
                refresh(k);
            } else {
                k.said.clear();
                k.place = Place::Studio;
                k.tool = Tool::Project;
                select(k, Sel::Mod(folder));
            }
        }
        NodeKind::Open(sel) => {
            let sel = sel.clone();
            k.said.clear();
            k.place = Place::Studio;
            k.tool = Tool::Project;
            let file = recipe_of(&sel).map(|(f, _)| f.to_path_buf());
            match file.and_then(|f| flow::make_of(&f).map(|m| (m, f))) {
                Some((make, file)) if !k.store.classic => flow::open(k, make, file, 0),
                _ => select(k, sel),
            }
        }
        NodeKind::Do(action) => {
            let action = action.clone();
            k.place = Place::Studio;
            act(k, action);
        }
        NodeKind::Assets(open) => {
            k.assets_open = !*open;
            refresh(k);
        }
        NodeKind::Asset(kind, ..) => {
            let kind = *kind;
            actions::run(k, Ui::Browse(Some(kind)));
        }
        NodeKind::Group(_) => {}
    }
}

/// Something covers the page: the palette or a menu, a problem card, the history, a Studio pick-list or a question.
fn covered(k: &Kit) -> bool {
    k.chooser.is_some()
        || k.error.is_some()
        || k.history_open
        || k.pick.is_some()
        || k.new_ability.is_some()
        || asking(k)
}

/// Less motion is asked for (the Studio's setting, or Windows').
fn reduced(k: &Kit) -> bool {
    match k.store.motion {
        workshop::Motion::Reduced => true,
        workshop::Motion::Full => false,
        workshop::Motion::System => k.os_reduce.load(std::sync::atomic::Ordering::Relaxed),
    }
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
    if carry::pointer(k, m) {
        return;
    }
    if !covered(k) && k.typing.is_none() && builder::pointer(k, m) {
        return;
    }
    if k.pick.is_some() || k.drag.is_some() || asking(k) {
        pointer(k, m);
        return;
    }
    if !covered(k) && edges::pointer(k, m) {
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
            // An Explorer line can be dragged onto a step's field.
            let taken = match ui {
                Ui::AssetPick(i) => Some(i),
                _ => None,
            };
            actions::run(k, ui);
            if let Some(i) = taken {
                carry::take(k, i, at);
            }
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
        let l = Layout::of(k);
        if let Some(r) = l.output
            && inside(r, at)
        {
            output::wheel(k, m.wheel);
            return;
        }
        if k.place == Place::Projects && inside(l.center, at) {
            projects::wheel(k, m.wheel);
            return;
        }
        if k.place == Place::Studio && k.tool == Tool::Assets && inside(l.center, at) {
            tools::wheel(k, m.wheel);
            return;
        }
        let picking = k.place == Place::Studio
            && k.tool == Tool::Project
            && k.flow.is_none()
            && !k.store.classic
            && (k.picker || current_project(k).is_some_and(|p| flow::things(&p).is_empty()));
        if picking && inside(l.center, at) {
            let by: i32 = if m.wheel > 0. { -1 } else { 1 };
            let most = flow::picker_rows_hidden(k) as i32;
            k.picker_scroll = (k.picker_scroll as i32 + by).clamp(0, most) as usize;
            return;
        }
        if k.place == Place::Settings && inside(l.center, at) {
            settings::wheel(k, m.wheel);
            return;
        }
        let listing = k.place == Place::Studio
            && k.tool == Tool::Project
            && k.flow.is_none()
            && !k.picker
            && !k.store.classic;
        if listing && inside(l.center, at) {
            let count = current_project(k).map_or(0, |p| flow::things(&p).len());
            let by: i32 = if m.wheel > 0. { -2 } else { 2 };
            k.list_scroll =
                (k.list_scroll as i32 + by).clamp(0, count.saturating_sub(1) as i32) as usize;
            return;
        }
        if flow_rows(k) && inside(l.center, at) {
            let by = if m.wheel > 0. { -1 } else { 1 };
            for _ in 0..3 {
                move_cursor(k, by);
            }
            return;
        }
    }
    if k.place != Place::Setup && !covered(k) {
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
/// (design space), `go:<home|projects|studio|share|settings|plugins|about|
/// tutorials|later|setup>` and `ribbon:<home|model|test|view|plugins>`.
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
            // (When it was asked for, on the Studio's clock: a slowed
            // animation's place can be read from it.)
            eprintln!(
                "creator: shot {file} at {:.3} (time scale {})",
                k.now, k.time_scale
            );
            commands
                .spawn(bevy::render::view::screenshot::Screenshot::primary_window())
                .observe(bevy::render::view::screenshot::save_to_disk(PathBuf::from(
                    file,
                )));
        }
        Some(("go", place)) => {
            let place = match place {
                "home" => Place::Home,
                "projects" => Place::Projects,
                "studio" => Place::Studio,
                "share" => Place::Share,
                "settings" => Place::Settings,
                "plugins" => Place::Plugins,
                "about" => Place::About,
                "tutorials" => Place::Tutorials,
                _ => Place::Setup,
            };
            actions::run(k, Ui::Go(place));
        }
        Some(("ribbon", tab)) => {
            let tab = match tab {
                "view" => Ribbon::View,
                "help" => Ribbon::Help,
                _ => Ribbon::Home,
            };
            actions::run(k, Ui::Tab(tab));
        }
        Some(("make", kind)) => {
            let wanted = kind.to_lowercase();
            if let Some(make) = flow::ALL
                .iter()
                .find(|m| m.title().to_lowercase().starts_with(&wanted))
            {
                actions::run(k, Ui::FlowNew(*make));
            }
        }
        Some(("import", path)) => {
            if let Some(f) = k.flow.clone() {
                flow::import_model(k, &f.file, Path::new(path));
            }
        }
        Some(("animation", path)) => {
            if let Some(f) = k.flow.clone() {
                flow::import_animation(k, &f.file, Path::new(path));
            }
        }
        Some(("assets", kind)) => {
            actions::run(k, Ui::Browse(kind.parse().ok()));
        }
        Some(("size", wh)) => {
            if let Some((w, h)) = wh.split_once('x')
                && let (Ok(w), Ok(h)) = (w.parse::<u32>(), h.parse::<u32>())
            {
                k.want_size = Some([w.max(200), h.max(200)]);
            }
        }
        // [Test] The window as on a display at that scale (`scale:1.25`;
        // `scale:0` the display's own).
        Some(("scale", s)) => {
            if let Ok(s) = s.parse::<f32>() {
                k.want_scale = Some(s);
            }
        }
        Some(("search", text)) => {
            k.asset_filter = text.to_owned();
            k.asset_cursor = 0;
            k.asset_scroll = 0;
        }
        Some(("use", n)) => {
            if let Ok(n) = n.parse::<usize>() {
                actions::run(k, Ui::AssetUse(n));
            }
        }
        Some(("play", n)) => {
            if let Ok(n) = n.parse::<usize>() {
                actions::run(k, Ui::AssetPlay(n));
            }
        }
        Some(("asset", n)) => {
            if let Ok(n) = n.parse::<usize>() {
                actions::run(k, Ui::AssetPick(n));
            }
        }
        Some(("step", n)) => {
            if let Ok(n) = n.parse::<usize>() {
                actions::run(k, Ui::FlowStep(n));
            }
        }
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
        // [Test] Drag and drop: `carry:<n>` takes the Explorer's line n
        // as a drag does, `hover:target` puts the mouse on the field that
        // takes it, `drop` lets go; `hoverfile:<path>` and `dropfile:<path>`
        // are a file from Windows held over and dropped on the window.
        Some(("carry", n)) => {
            if let Ok(n) = n.parse::<usize>() {
                carry::take(k, n, k.mouse.at.unwrap_or_default());
                carry::begin(k);
            }
        }
        Some(("hover", "target")) => {
            if let Some(at) = carry::target_point(k) {
                k.mouse = Mouse {
                    at: Some(at),
                    down: true,
                    ..default()
                };
            }
        }
        // [Test] The move builder: `build:<what>` (builder::scripted);
        // `hold:<from>;<to>` presses at one place and moves to the other
        // without letting go, each a builder place (`builder::point`) or
        // `x,y`; `release` lets go where the mouse is.
        Some(("build", what)) => builder::scripted(k, what),
        // [Test] Real input: `key:<ctrl+|shift+|alt+>name` (space, left,
        // right, home, end, delete, escape, a letter or digit) is pressed
        // and let go through the window's own keyboard messages;
        // `wheel:<x>/<y>/<lines>[/ctrl]` turns the wheel with the mouse
        // there (a builder place like `lane:hit:20` also works for x/y).
        Some(("key", spec)) => {
            if let Some(i) = Inject::key(spec) {
                k.inject.push(i);
            }
        }
        Some(("timescale", s)) => {
            if let Ok(v) = s.parse::<f32>() {
                k.time_scale = v.clamp(0.05, 4.);
            }
        }
        Some(("wheel", spec)) => {
            let parts: Vec<&str> = spec.split('/').collect();
            let (at, rest) = match parts.as_slice() {
                [x, y, rest @ ..] if x.parse::<f32>().is_ok() => (
                    Some([x.parse().unwrap_or(0.), y.parse().unwrap_or(0.)]),
                    rest,
                ),
                [place, rest @ ..] => (builder::point(k, place), rest),
                [] => (None, &[][..]),
            };
            let lines = rest.first().and_then(|n| n.parse().ok()).unwrap_or(1.);
            let ctrl = rest.contains(&"ctrl");
            k.script_mouse = at;
            k.inject.push(Inject {
                keys: if ctrl {
                    vec![KeyCode::ControlLeft]
                } else {
                    Vec::new()
                },
                wheel: Some(lines),
                stage: 0,
                hold: 0,
            });
        }
        Some(("hold", ends)) => {
            let place = |s: &str| {
                builder::point(k, s).or_else(|| {
                    let n: Vec<f32> = s.split('/').filter_map(|n| n.trim().parse().ok()).collect();
                    (n.len() == 2).then(|| [n[0], n[1]])
                })
            };
            if let Some((a, b)) = ends.split_once(';')
                && let (Some(a), Some(b)) = (place(a), place(b))
            {
                let m = Mouse {
                    at: Some(a),
                    pressed: true,
                    down: true,
                    ..default()
                };
                k.mouse = m;
                mouse_input(k, m);
                let mid = [(a[0] + b[0]) / 2., (a[1] + b[1]) / 2.];
                for at in [mid, b] {
                    let m = Mouse {
                        at: Some(at),
                        down: true,
                        ..default()
                    };
                    k.mouse = m;
                    mouse_input(k, m);
                }
            }
        }
        Some(("hoverfile", path)) => {
            k.file_over = (!path.is_empty()).then(|| PathBuf::from(path));
        }
        Some(("dropfile", path)) => carry::dropped_file(k, PathBuf::from(path)),
        Some(("hover", at)) => {
            if let [x, y] = point(at)[..] {
                k.mouse = Mouse {
                    at: Some([x, y]),
                    ..default()
                };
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
            "pause" => actions::run(k, Ui::PreviewPlay),
            "f5" => actions::run(k, Ui::Play),
            "more" => actions::run(k, Ui::FlowMore),
            "release" => {
                let m = Mouse {
                    at: k.mouse.at,
                    released: true,
                    ..default()
                };
                k.mouse = m;
                mouse_input(k, m);
            }
            "space" => builder::run(k, builder::Do::Play),
            "drop" => {
                let at = k.mouse.at.unwrap_or_default();
                carry::drop_at(k, at);
                k.mouse.down = false;
            }
            "picker" => actions::run(k, Ui::FlowPick),
            "list" => actions::run(k, Ui::FlowList),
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

/// [Test] One scripted press: its keys (modifiers first), a wheel turn,
/// and how far it is (0 to press, 1 the wheel, 2 while the window sees
/// it, 3 to let go).
#[derive(Clone, Debug)]
struct Inject {
    keys: Vec<KeyCode>,
    wheel: Option<f32>,
    stage: u8,
    /// Frames the keys stay held (`key:w*30`).
    hold: u32,
}

impl Inject {
    /// `ctrl+d`, `shift+right`, `space`, `home`... (`*N`: held N frames).
    fn key(spec: &str) -> Option<Self> {
        let (spec, hold) = match spec.split_once('*') {
            Some((s, n)) => (s, n.parse().unwrap_or(0)),
            None => (spec, 0),
        };
        let mut keys = Vec::new();
        for part in spec.to_ascii_lowercase().split('+') {
            let code = match part {
                "ctrl" => KeyCode::ControlLeft,
                "shift" => KeyCode::ShiftLeft,
                "alt" => KeyCode::AltLeft,
                "space" => KeyCode::Space,
                "left" => KeyCode::ArrowLeft,
                "right" => KeyCode::ArrowRight,
                "up" => KeyCode::ArrowUp,
                "down" => KeyCode::ArrowDown,
                "home" => KeyCode::Home,
                "end" => KeyCode::End,
                "delete" | "del" => KeyCode::Delete,
                "backspace" => KeyCode::Backspace,
                "escape" | "esc" => KeyCode::Escape,
                "enter" => KeyCode::Enter,
                "tab" => KeyCode::Tab,
                "a" => KeyCode::KeyA,
                "c" => KeyCode::KeyC,
                "d" => KeyCode::KeyD,
                "v" => KeyCode::KeyV,
                "z" => KeyCode::KeyZ,
                "y" => KeyCode::KeyY,
                "x" => KeyCode::KeyX,
                "s" => KeyCode::KeyS,
                "w" => KeyCode::KeyW,
                "q" => KeyCode::KeyQ,
                "e" => KeyCode::KeyE,
                "n" => KeyCode::KeyN,
                "o" => KeyCode::KeyO,
                "m" => KeyCode::KeyM,
                "l" => KeyCode::KeyL,
                "f" => KeyCode::KeyF,
                "1" => KeyCode::Digit1,
                "2" => KeyCode::Digit2,
                "3" => KeyCode::Digit3,
                "plus" => KeyCode::Equal,
                "minus" => KeyCode::Minus,
                _ => return None,
            };
            keys.push(code);
        }
        Some(Self {
            keys,
            wheel: None,
            stage: 0,
            hold,
        })
    }
}

/// [Test] Writes the script's presses as the OS's keyboard and wheel
/// messages: pressed, seen by the window's input a frame later, then let
/// go in reverse order.
fn inject(
    mut k: ResMut<Kit>,
    mut keys_out: MessageWriter<KeyboardInput>,
    mut wheel_out: MessageWriter<MouseWheel>,
    windows: Query<Entity, With<PrimaryWindow>>,
) {
    let Some(first) = k.inject.first_mut() else {
        return;
    };
    let Ok(window) = windows.single() else {
        return;
    };
    let message = |key_code: KeyCode, state: ButtonState| KeyboardInput {
        key_code,
        logical_key: match key_code {
            KeyCode::Space => Key::Space,
            KeyCode::KeyA => Key::Character("a".into()),
            KeyCode::KeyC => Key::Character("c".into()),
            KeyCode::KeyD => Key::Character("d".into()),
            KeyCode::KeyV => Key::Character("v".into()),
            KeyCode::KeyZ => Key::Character("z".into()),
            KeyCode::KeyY => Key::Character("y".into()),
            _ => Key::Unidentified(bevy::input::keyboard::NativeKey::Unidentified),
        },
        state,
        text: None,
        repeat: false,
        window,
    };
    match first.stage {
        0 => {
            for code in &first.keys {
                keys_out.write(message(*code, ButtonState::Pressed));
            }
            first.stage = 1;
        }
        1 => {
            // The wheel turns once the held keys are seen as held.
            if let Some(lines) = first.wheel {
                wheel_out.write(MouseWheel {
                    unit: MouseScrollUnit::Line,
                    x: 0.,
                    y: lines,
                    window,
                    phase: bevy::input::touch::TouchPhase::Moved,
                });
            }
            first.stage = 2;
        }
        2 if first.hold > 0 => first.hold -= 1,
        2 => first.stage = 3,
        _ => {
            for code in first.keys.iter().rev() {
                keys_out.write(message(*code, ButtonState::Released));
            }
            k.inject.remove(0);
            k.script_at = k.script_at.max(k.now + 0.2);
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn update(
    mut k: ResMut<Kit>,
    time: Res<Time>,
    real: Res<Time<Real>>,
    keys: Res<ButtonInput<KeyCode>>,
    buttons: Res<ButtonInput<MouseButton>>,
    mut key_events: MessageReader<KeyboardInput>,
    mut wheel: MessageReader<MouseWheel>,
    mut files: MessageReader<bevy::window::FileDragAndDrop>,
    windows: Query<&Window, With<PrimaryWindow>>,
    mut commands: Commands,
    mut exit: MessageWriter<AppExit>,
) {
    let k = &mut *k;
    k.dt = time.delta_secs().min(0.1) * k.time_scale;
    // The clock is real time: the window sleeps between events, and a
    // toast, the script or a tooltip still keep their times. [Debug] A
    // time scale slows it (and every animation with it).
    if k.time_scale == 1. {
        k.now = k.now.max(real.elapsed_secs());
    } else {
        k.now += real.delta_secs() * k.time_scale;
    }
    // A key pressed: what it changes shows at once; the mouse moving or
    // pressing gives motion back.
    if keys.get_just_pressed().next().is_some() {
        k.keyed = true;
    } else if buttons.get_just_pressed().next().is_some() {
        k.keyed = false;
    }
    // The worker's answers.
    let answers: Vec<FromWorker> = k
        .from_worker
        .lock()
        .map(|from| from.try_iter().collect())
        .unwrap_or_default();
    for answer in answers {
        match answer {
            FromWorker::Game(lists) => match *lists {
                Ok(lists) => {
                    k.game = lists;
                    k.game_note.clear();
                    refresh(k);
                }
                Err(why) => {
                    k.game_note = format!(
                        "The game's lists are missing ({why}), so names and numbers are typed by hand."
                    );
                }
            },
            FromWorker::Checked(asked, problem) if asked == k.asked => {
                k.checking = false;
                k.problem = problem.as_ref().map(builder::plain);
                k.problem_at = problem
                    .zip(recipe_of(&k.sel))
                    .map(|(p, (file, _))| (file.to_path_buf(), p.field));
            }
            FromWorker::Checked(..) => {}
        }
    }
    // Files dragged onto the window from Windows.
    for e in files.read() {
        match e {
            bevy::window::FileDragAndDrop::HoveredFile { path_buf, .. } => {
                k.file_over = Some(path_buf.clone());
            }
            bevy::window::FileDragAndDrop::HoveredFileCanceled { .. } => k.file_over = None,
            bevy::window::FileDragAndDrop::DroppedFile { path_buf, .. } => {
                carry::dropped_file(k, path_buf.clone());
            }
        }
    }
    if std::mem::take(&mut k.quit) {
        actions::save_project_files(k);
        exit.write(AppExit::Success);
        return;
    }
    actions::tick(k);
    builder::sync(k);
    // What the preview shows, looked at four times a second (the recipe
    // is read from its file).
    if k.now >= k.preview.check_at {
        k.preview.check_at = k.now + 0.25;
        let want = if k.place == Place::Studio && k.tool == Tool::Project {
            flow::preview_want(k)
        } else {
            if k.place == Place::Studio && k.tool == Tool::Assets {
                tools::picked(k).unwrap_or_default()
            } else {
                k.preview.picked.clone().unwrap_or_default()
            }
        };
        if want != k.preview.want {
            k.preview.want = want;
        }
        k.preview.marks = match k.flow.as_ref().filter(|f| f.make == flow::Make::Ability) {
            Some(f) => pages::load(&f.file)
                .get("hits")
                .and_then(Value::as_array)
                .map(|hits| {
                    hits.iter()
                        .filter_map(|h| {
                            let at = |i: usize| h.get("frames")?.get(i)?.as_f64();
                            Some([at(0)? as f32, at(1)? as f32])
                        })
                        .collect()
                })
                .unwrap_or_default(),
            None => Vec::new(),
        };
    }
    // [Test] The script plays a step every quarter second, once the game's
    // lists are in (or known to be missing), and closes the window after.
    // The owner's own keys and mouse are left alone meanwhile.
    if !k.script.is_empty() && k.inject.is_empty() {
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
            // (Steps keep real time under a debug time scale, so a slowed
            // animation is caught part way.)
            k.script_at = k.now + 0.3 * k.time_scale;
            // [Test] `idle:SECONDS` leaves the window alone that long (for
            // measuring what an idle Studio costs).
            if let Some(secs) = key
                .strip_prefix("idle:")
                .and_then(|s| s.parse::<f32>().ok())
            {
                k.script_at = k.now + secs * k.time_scale;
            }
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
    let mut m = Mouse {
        pressed: buttons.just_pressed(MouseButton::Left),
        down: buttons.pressed(MouseButton::Left),
        released: buttons.just_released(MouseButton::Left),
        right: buttons.just_pressed(MouseButton::Right),
        ctrl,
        shift,
        alt: keys.any_pressed([KeyCode::AltLeft, KeyCode::AltRight]),
        ..default()
    };
    for w in wheel.read() {
        m.wheel += match w.unit {
            MouseScrollUnit::Line => w.y,
            MouseScrollUnit::Pixel => w.y / 40.,
        };
    }
    // The mouse in the design canvas: the window's logical pixels.
    if let Ok(window) = windows.single()
        && let Some(pos) = window.cursor_position()
    {
        m.at = Some([pos.x, pos.y]);
    }
    if m.at.is_some() && m.at != k.mouse.at && k.script.is_empty() {
        k.keyed = false;
    }
    // [Test] While the script's keys are pressed the mouse is where it
    // put it.
    if !k.script.is_empty() {
        m.at = k.script_mouse.or(k.mouse.at);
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
    // The test room's view flies with the mouse and keys.
    if room_view::input(k, &keys, &buttons, m) {
        return;
    }
    // Keys that work everywhere.
    if ctrl && keys.just_pressed(KeyCode::KeyK) {
        actions::run(k, Ui::Palette);
        return;
    }
    if ctrl && keys.just_pressed(KeyCode::KeyN) {
        actions::run(k, Ui::Use(Template::Blank));
        return;
    }
    if ctrl && keys.just_pressed(KeyCode::KeyO) {
        actions::run(k, Ui::OpenProjectBrowse);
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
        (KeyCode::Digit2, Place::Projects),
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
    if keys.just_pressed(KeyCode::Escape) && carry::live(k) {
        carry::cancel(k);
        return;
    }
    if !covered(k) && builder::keys(k, &keys, ctrl, shift) {
        mouse_input(k, m);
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
            * prop_rows(k) as i32;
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
                eprintln!("Mythril Studio drawing unavailable: {e}");
                return;
            }
        }
    }
    shell::load_pictures(k, &mut images, &mut frame);
    art::upload(&mut k.art, &mut images, &mut frame);
    let mut paint = k.paint.take().expect("paint");
    paint.set_raster(k.px);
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
        tweens: std::mem::take(&mut k.tweens),
        down: k.mouse.down,
        dt: k.dt,
        reduce,
        keyed: k.keyed,
        now: k.now,
        scale: k.store.text_scale as f32 / 100.,
        px: k.px,
        cuts: Vec::new(),
        last_cut: None,
        busy: false,
    };
    shell::draw(k, &mut c);
    if !covered(k) {
        edges::draw(k, &mut c);
    }
    // The whole text of what was cut short, once the mouse rests on it.
    let under = c.mouse.and_then(|at| c.cut_at(at).map(str::to_owned));
    // The first tooltip waits; moving on to a neighbour's while one was
    // just open shows it at once.
    let warm = k.now < k.tip_warm;
    match (&k.tip, under) {
        (Some((was, _)), Some(now)) if *was == now => {}
        (_, now) => {
            let since = if warm {
                k.now - TIP_DELAY - 0.01
            } else {
                k.now
            };
            k.tip = now.map(|words| (words, since));
        }
    }
    if let (Some((words, since)), Some(at)) = (&k.tip, c.mouse)
        && k.now - since > TIP_DELAY
        && k.resizing.is_none()
        && !k.mouse.down
    {
        c.tooltip(at, words);
        k.tip_warm = k.now + 0.5;
    }
    k.busy = c.busy;
    k.regions = std::mem::take(&mut c.regions);
    k.anims = std::mem::take(&mut c.anims);
    k.tweens = std::mem::take(&mut c.tweens);
    paint.flush(&mut images, &mut frame);
    k.paint = Some(paint);
}

/// The window draws only when something asks: input, a change still
/// easing, the preview moving, the script. Otherwise winit sleeps until an
/// event or `wait` (short while an answer, a caret or a tooltip is due,
/// long when nothing is), and an unfocused or minimized window draws no
/// more than every few seconds.
fn pace(
    k: Res<Kit>,
    windows: Query<&Window, With<PrimaryWindow>>,
    monitors: Query<&bevy::window::Monitor>,
    mut redraw: MessageWriter<bevy::window::RequestRedraw>,
    mut winit: ResMut<bevy::winit::WinitSettings>,
    mut limit: ResMut<visual::frame_limit::FrameLimit>,
) {
    use bevy::winit::UpdateMode;
    use std::time::Duration;
    let Ok(window) = windows.single() else {
        return;
    };
    let unattended = !k.script.is_empty();
    // [Test] An `idle:` step leaves the window alone, as an owner would.
    let idle = unattended && k.script_at > k.now + 0.5;
    let shown = window.physical_size().x > 0 && window.physical_size().y > 0;
    let focused = window.focused || unattended;
    let hands = k.busy
        || k.builder.busy(k.now)
        || k.resizing.is_some()
        || k.drag.is_some()
        || k.carry.is_some()
        || k.file_over.is_some()
        || k.mouse.down
        || k.saved_at.is_some_and(|(t, _)| k.now - t < 1.)
        || room_view::moving(&k);
    let moving = hands || preview::moving(&k);
    // Whatever moves (the 3D views, the mouse, easing) runs at the
    // display's refresh rate, or the rate chosen in Settings.
    let display = monitors
        .iter()
        .filter_map(|m| m.refresh_rate_millihertz)
        .max()
        .map_or(60, |mhz| (mhz + 500) / 1000)
        .clamp(30, 360);
    DISPLAY_HZ.store(display, std::sync::atomic::Ordering::Relaxed);
    let view = view_fps(&k.store);
    preview::set_rate(view as f32);
    let fps = if hands || moving || (unattended && !idle) {
        view as u16
    } else {
        30
    };
    if limit.fps != Some(fps) {
        limit.fps = Some(fps);
    }
    if shown && ((unattended && !idle) || (focused && moving)) {
        redraw.write(bevy::window::RequestRedraw);
    }
    let waiting = k.typing.is_some()
        || k.pick.is_some()
        || k.chooser.is_some()
        || k.toast.is_some()
        || k.checking
        || k.setup.job.is_some()
        || actions::preloading(&k).is_some()
        || (builder::active(&k) && fx_index::working().is_some())
        || k.run.is_some()
        || !k.preview.status.is_empty()
        || k.tip
            .as_ref()
            .is_some_and(|(_, t)| k.now - t < TIP_DELAY + 0.2)
        || (k.game.attacks.is_empty() && k.game_note.is_empty());
    let wait = Duration::from_secs_f32(if waiting { 0.1 } else { 1. });
    let focused_mode = UpdateMode::reactive_low_power(wait);
    let unfocused_mode = if unattended {
        focused_mode
    } else {
        UpdateMode::reactive_low_power(Duration::from_secs(3))
    };
    if winit.focused_mode != focused_mode {
        winit.focused_mode = focused_mode;
    }
    if winit.unfocused_mode != unfocused_mode {
        winit.unfocused_mode = unfocused_mode;
    }
}

/// The display's refresh rate, as the window system last said.
static DISPLAY_HZ: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(60);

/// The display's refresh rate.
pub fn display_hz() -> u32 {
    DISPLAY_HZ.load(std::sync::atomic::Ordering::Relaxed)
}

/// The 3D views' frames a second: the chosen rate, else the display's.
pub fn view_fps(store: &workshop::Store) -> u32 {
    match store.view_fps {
        0 => display_hz(),
        n => n.clamp(30, 360),
    }
}

/// How long the mouse rests on cut text before its tooltip shows.
const TIP_DELAY: f32 = 0.45;

/// The mouse pointer turns into a resize arrow over a panel edge.
fn edge_cursor(
    k: Res<Kit>,
    windows: Query<Entity, With<PrimaryWindow>>,
    mut commands: Commands,
    mut was: Local<Option<bool>>,
) {
    let edge = k.resizing.or_else(|| {
        k.mouse
            .at
            .filter(|_| !covered(&k))
            .and_then(|at| edges::under(&k, at))
    });
    let now = edge.map(edges::across);
    if *was == now {
        return;
    }
    *was = now;
    let Ok(window) = windows.single() else {
        return;
    };
    use bevy::window::{CursorIcon, SystemCursorIcon};
    let icon = match now {
        Some(true) => SystemCursorIcon::RowResize,
        Some(false) => SystemCursorIcon::ColResize,
        None => SystemCursorIcon::Default,
    };
    commands.entity(window).insert(CursorIcon::System(icon));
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
        // The open projects' last changes into their `.msp` files.
        actions::save_project_files(&mut k);
        exit.write(AppExit::Success);
    }
}

/// Mythril Studio's app logo (the owner's, 2026-11-22), as the window's icon.
const APP_ICON: &[u8] = include_bytes!("../assets/mythril-studio-icon.png");

/// The app logo on the window (title bar and taskbar), once the window is
/// there; on the main thread, where winit keeps its windows.
fn window_icon(
    _main: bevy::ecs::system::NonSendMarker,
    windows: Query<Entity, With<PrimaryWindow>>,
    mut done: Local<bool>,
) {
    if *done {
        return;
    }
    let Ok(entity) = windows.single() else {
        return;
    };
    let Some(icon) = image::load_from_memory(APP_ICON).ok().and_then(|img| {
        let img = img.to_rgba8();
        let (w, h) = img.dimensions();
        winit::window::Icon::from_rgba(img.into_raw(), w, h).ok()
    }) else {
        *done = true;
        return;
    };
    bevy::winit::WINIT_WINDOWS.with_borrow(|all| {
        if let Some(window) = all.get_window(entity) {
            #[cfg(windows)]
            {
                use winit::platform::windows::WindowExtWindows;
                window.set_taskbar_icon(Some(icon.clone()));
            }
            window.set_window_icon(Some(icon));
            *done = true;
        }
    });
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
    let state_dir = crate::mods::state_dir();
    project_file::init(&state_dir);
    let mut store = workshop::Store::load(&state_dir);
    // The projects folder chosen in the quickstart (a test's mods folder
    // given by its variable comes first).
    let mods_dir = match &store.projects_dir {
        Some(dir) if std::env::var_os(crate::mods::DIR_ENV).is_none() => dir.clone(),
        _ => crate::mods::mods_dir(),
    };
    let _ = std::fs::create_dir_all(&mods_dir);
    let (to_worker, jobs) = channel();
    let (answers, from_worker) = channel();
    std::thread::Builder::new()
        .name("kh2 mod studio".into())
        .spawn(move || worker(jobs, answers))
        .expect("the workshop's worker thread");
    let script: Vec<String> = std::env::var("KH2RW_CREATOR_KEYS")
        .map(|keys| keys.split(',').map(str::to_owned).collect())
        .unwrap_or_default();
    // The linear flow's layout, once: the panels start hidden (View brings
    // each back).
    if !store.flow_layout {
        store.flow_layout = true;
        store.show_explorer = false;
        store.show_properties = false;
        store.show_output = false;
        let _ = store.save(&state_dir);
    }
    let os_reduce = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    read_os_motion(os_reduce.clone());
    let place = if store.quickstart_done {
        Place::Home
    } else {
        Place::Setup
    };
    let setup = setup::start(&store, &mods_dir);
    let mut kit = Kit {
        mods_dir,
        state_dir,
        open: Vec::new(),
        assets_open: true,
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
        problem_at: None,
        checking: false,
        armed: None,
        now: 0.,
        dt: 0.,
        repeat: None,
        mouse: Mouse::default(),
        paint: None,
        script,
        inject: Vec::new(),
        script_mouse: None,
        script_at: 1.,
        place,
        ribbon: Ribbon::Home,
        store,
        projects: Vec::new(),
        recent: Vec::new(),
        preload: None,
        renaming: None,
        projects_scroll: 0.,
        tutorial: 0,
        setup,
        dialog: None,
        chooser: None,
        toast: None,
        error: None,
        run: None,
        last_log: Vec::new(),
        output: output::Output::default(),
        explorer_filter: String::new(),
        props_filter: String::new(),
        regions: Vec::new(),
        focus: None,
        focus_visible: false,
        anims: std::collections::HashMap::new(),
        time_scale: std::env::var("KH2RW_STUDIO_TIME_SCALE")
            .ok()
            .and_then(|v| v.parse::<f32>().ok())
            .filter(|v| (0.05..=4.).contains(v))
            .unwrap_or(1.),
        keyed: false,
        tweens: std::collections::HashMap::new(),
        tip_warm: 0.,
        os_reduce,
        tool: Tool::Project,
        before: false,
        raw: false,
        history_open: false,
        redo: Vec::new(),
        saves_seen: 0,
        msp_written: 0.,
        saved_at: None,
        asset_filter: String::new(),
        asset_kind: None,
        asset_cursor: 0,
        asset_scroll: 0,
        share_project: None,
        pictures: std::collections::HashMap::new(),
        art: art::Art::default(),
        exported: None,
        flow: None,
        new_ability: None,
        quit: false,
        room: room_view::View::new(),
        things_open: false,
        picker: false,
        picker_scroll: 0,
        settings_scroll: 0.,
        list_scroll: 0,
        preview: preview::View::new(),
        px: 1.,
        want_size: None,
        want_scale: None,
        window_seen: None,
        window_changed: None,
        resizing: None,
        tip: None,
        busy: false,
        carry: None,
        file_over: None,
        builder: builder::State::default(),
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
    kit.projects = workshop::projects(&kit.mods_dir);
    kit.recent = workshop::recent(&kit.store.recent, &kit.projects);
    // The game's files are read ahead in the background, as the launcher
    // does with its Preload setting (not when that was switched off, and
    // not in a scripted run).
    if kit.store.quickstart_done && kit.script.is_empty() {
        let settings =
            crate::launcher::install::load_settings(&crate::launcher::install::data_dir());
        if settings.preload != Some(false)
            && let Some(folder) = settings.game_folder
        {
            actions::start_preload(&mut kit, &folder);
        }
    }
    output::say(
        &mut kit,
        output::Level::Good,
        output::From::Studio,
        "Mythril Studio loaded successfully.",
    );
    output::say(
        &mut kit,
        output::Level::Info,
        output::From::Studio,
        "Ready to build your next mod.",
    );
    crate::host::Part::new(
        format!("Mythril Studio {}", env!("CARGO_PKG_VERSION")),
        move |app| {
            app.insert_resource(kit)
                .insert_resource(ClearColor(Color::srgb_u8(0x25, 0x25, 0x26)))
                .insert_resource(visual::frame_limit::FrameLimit::new(
                    visual::frame_limit::ORIGINAL_FPS,
                ))
                .init_resource::<preview::Preview>()
                .init_resource::<room_view::Scene>()
                .add_systems(
                    Update,
                    (
                        (
                            fit_canvas,
                            inject,
                            update,
                            preview::system,
                            room_view::system,
                            draw_system,
                        )
                            .chain(),
                        close,
                        window_icon,
                        edge_cursor,
                        pace.after(draw_system),
                    ),
                );
        },
    )
}

fn no_other_part(request: crate::host::Request) -> crate::host::Prepared {
    Err(format!(
        "{} is not a part of Mythril Studio",
        request.program
    ))
}

/// Mythril Studio's window. With `KH2RW_CREATOR_KEYS` it plays those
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
        |app| {
            app.add_systems(Startup, smallest_window);
        },
    ))
}

/// The window opens where it was left (its size, place and whether it was
/// maximized), else at 1600 x 900 in the middle; it is not made smaller
/// than 1000 x 640, below which the pages would squeeze.
fn smallest_window(mut windows: Query<&mut Window, With<bevy::window::PrimaryWindow>>) {
    let unattended = std::env::var_os("KH2RW_CREATOR_KEYS").is_some();
    let kept = workshop::Store::load(&crate::mods::state_dir()).window;
    // [Test] `KH2RW_STUDIO_SCALE=1.5`: the window as on a display at that
    // scale, to check the layout at 125% and 150%.
    let scale = std::env::var("KH2RW_STUDIO_SCALE")
        .ok()
        .and_then(|s| s.parse::<f32>().ok())
        .filter(|s| *s > 0.);
    for mut w in &mut windows {
        if let Some(s) = scale {
            w.resolution
                .set_scale_factor_override(Some(s.clamp(0.5, 4.)));
        }
        w.resize_constraints = bevy::window::WindowResizeConstraints {
            min_width: MIN_WINDOW[0],
            min_height: MIN_WINDOW[1],
            ..default()
        };
        w.title = "Mythril Studio".into();
        match kept.filter(|p| p.x > -10_000 && p.y > -10_000 && !unattended) {
            Some(p) => {
                w.resolution.set(
                    (p.w as f32).max(MIN_WINDOW[0]),
                    (p.h as f32).max(MIN_WINDOW[1]),
                );
                w.position = bevy::window::WindowPosition::At(IVec2::new(p.x, p.y));
                if p.maximized {
                    w.set_maximized(true);
                }
            }
            None => {
                w.resolution.set(1600., 900.);
                w.position =
                    bevy::window::WindowPosition::Centered(bevy::window::MonitorSelection::Current);
            }
        }
    }
}

/// The smallest window, in logical pixels.
const MIN_WINDOW: [f32; 2] = [1000., 640.];

/// Every frame: the design canvas follows the window's logical size (so
/// the layout reflows at any shape, at the monitor's own scale), the 2D
/// layer is told to show all of it, and the window's place is remembered
/// once it holds still.
fn fit_canvas(
    mut k: ResMut<Kit>,
    mut windows: Query<(Entity, &mut Window), With<PrimaryWindow>>,
    mut whole: ResMut<visual::overlay::WholeWindow>,
    _main_thread: bevy::ecs::system::NonSendMarker,
) {
    let k = &mut *k;
    let Ok((entity, mut window)) = windows.single_mut() else {
        return;
    };
    if let Some(s) = k.want_scale.take() {
        window
            .resolution
            .set_scale_factor_override((s > 0.).then_some(s.clamp(0.5, 4.)));
    }
    if let Some([w, h]) = k.want_size.take() {
        window.set_maximized(false);
        window.resolution.set_physical_resolution(w, h);
    }
    let size = window.physical_size();
    if size.x == 0 || size.y == 0 {
        return;
    }
    let scale = window.scale_factor().max(0.5);
    let (w, h) = (size.x as f32 / scale, size.y as f32 / scale);
    theme::set_canvas(w, h);
    k.px = scale;
    let rect = Some(paint::layout_rect(w, h));
    if whole.0 != rect {
        whole.0 = rect;
    }
    sizes::set(&k.store);
    if !k.script.is_empty() {
        return;
    }
    // The window's place: its normal size and corner, and whether it is
    // maximized (read from the window system).
    let state = bevy::winit::WINIT_WINDOWS.with_borrow(|ww| {
        let win = ww.get_window(entity)?;
        let at = win.outer_position().ok()?;
        Some((win.is_maximized(), win.is_minimized().unwrap_or(false), at))
    });
    let Some((maximized, minimized, at)) = state else {
        return;
    };
    if minimized {
        return;
    }
    let mut place = k
        .window_seen
        .or(k.store.window)
        .unwrap_or(workshop::WindowPlace {
            x: at.x,
            y: at.y,
            w: w as u32,
            h: h as u32,
            maximized,
        });
    place.maximized = maximized;
    if !maximized {
        place.x = at.x;
        place.y = at.y;
        place.w = w.round() as u32;
        place.h = h.round() as u32;
    }
    if k.window_seen != Some(place) {
        k.window_seen = Some(place);
        k.window_changed = Some(k.now);
    }
    if k.window_changed.is_some_and(|t| k.now - t > 0.8) {
        k.window_changed = None;
        if k.store.window != Some(place) {
            k.store.window = Some(place);
            let _ = k.store.save(&k.state_dir);
        }
    }
}

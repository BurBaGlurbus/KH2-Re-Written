//! The test room's debug menu (F3, or both stick buttons on a controller;
//! F2 opens it on Help): a window on the HUD canvas that can be moved,
//! resized, minimized, filled to the screen and closed with the mouse,
//! and driven with the keyboard or a controller. It opens on Quick, a page
//! of pinned rows (any row with a star can be pinned there), and its tabs
//! sort everything else by what it is for: Player, Party, Enemies, Items,
//! Tools, World, Models, Settings and Help. The game keeps running while it
//! is open (Settings can make it pause). A development aid, not part of
//! the original game; the original team's developer menu (STATUS, CONFIG,
//! MAPJUMP, LOCALSET, PROGRESS, SIGNAL, ITEM, MISSION, OBJENTRY) lives on
//! in its pages, named from the install's `dbg/` files
//! (`crate::dev_names`), with plain names where the game has them.
//!
//! While the menu has the keyboard (it opens with it; a click outside the
//! window gives it back to the game, a click on the window takes it again)
//! the game takes no key or pad press; the mouse over the window never
//! turns the camera or attacks.
mod bodies;
mod config;
mod draw;
mod field;
mod objects;
pub mod overlay;
mod pages;
mod panes;
mod prefs;
pub mod preview;
mod status;
mod theme;
mod tools;
mod tuning;
mod unused;
mod window;

/// With Enemies ignore Sora on, the enemies' AI is told he stands this far
/// above each of them (scene units): out of every reach and search.
pub const IGNORED_HEIGHT: f32 = 50_000.;

pub use draw::{View, WHITE, draws};
pub(crate) use field::story_jump;
pub use tools::FreeCam;
pub use unused::note_failed;
pub use window::set_widen;

use super::camp_load::ELEMENT_ITEMS;
use super::camp_menu::CampRes;
use super::extension::hooks;
use super::room_area::{AreaRes, Transition, start_area_job_with};
use super::room_sound::Audio;
use super::room_state::{Game, Hud};
use super::{
    Stage, drive_room, enemy_catalog, enemy_gallery, enemy_target, enemy_tour, outfit, prize_room,
    unlock_all, world_player_tour,
};
use crate::area;
use bevy::ecs::system::SystemParam;
use bevy::input::{
    ButtonState,
    keyboard::{Key, KeyboardInput},
    mouse::{AccumulatedMouseMotion, AccumulatedMouseScroll, MouseScrollUnit},
};
use bevy::prelude::*;
use bevy::window::{CursorIcon, PrimaryWindow, SystemCursorIcon};
use player::forms;
use prefs::Prefs;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU8, AtomicU16, Ordering::Relaxed};

/// Stop enemy spawns: 0 off, 1 in room `STOP_ROOM` only, 2 everywhere.
static STOP_SPAWNS: AtomicU8 = AtomicU8::new(0);
/// The room (world << 8 | area) spawns stopped in, and the current room.
static STOP_ROOM: AtomicU16 = AtomicU16::new(0);
static HERE: AtomicU16 = AtomicU16::new(0);

/// [Rewrite debug] The debug menu has stopped enemy spawns here: the
/// room's spawn points, scripts' summons and crowds place none.
pub fn spawns_stopped() -> bool {
    match STOP_SPAWNS.load(Relaxed) {
        2 => true,
        1 => STOP_ROOM.load(Relaxed) == HERE.load(Relaxed),
        _ => false,
    }
}

/// The parts of the field HUD Tools > Hide HUD parts can hide: a bit, and
/// the row's name.
pub const HUD_PARTS: [(u16, &str); 10] = [
    (hud_part::COMMANDS, "Command menu"),
    (hud_part::GAUGES, "HP, MP and Drive gauge"),
    (hud_part::FACES, "Party faces"),
    (hud_part::MINIMAP, "Minimap"),
    (hud_part::TARGET, "Lock-on and target marker"),
    (hud_part::REACTION, "Reaction command and prompts"),
    (hud_part::MISSION, "Mission gauges and timers"),
    (hud_part::MESSAGES, "Room name and tutorial messages"),
    (hud_part::ENEMY_HP, "Enemy and boss HP bars"),
    (hud_part::PICKUPS, "Munny, EXP and item messages"),
];

/// `HUD_PARTS`' bits.
pub mod hud_part {
    pub const COMMANDS: u16 = 1;
    pub const GAUGES: u16 = 1 << 1;
    pub const FACES: u16 = 1 << 2;
    pub const MINIMAP: u16 = 1 << 3;
    pub const TARGET: u16 = 1 << 4;
    pub const REACTION: u16 = 1 << 5;
    pub const MISSION: u16 = 1 << 6;
    pub const MESSAGES: u16 = 1 << 7;
    pub const ENEMY_HP: u16 = 1 << 8;
    pub const PICKUPS: u16 = 1 << 9;
}
use visual::fade::Fade;
use visual::pause_menu::{SOUND_CLOSE, SOUND_CURSOR, SOUND_DECIDE, SOUND_INVALID, SOUND_OPEN};
use visual::{pause_menu, smoothing::TickClock};
use window::{Button, Hit, Layout, RowPart};

/// Effects the menu leaves switched on.
#[derive(Clone, Copy, Debug, Default)]
pub struct Cheats {
    /// Sora takes no damage.
    pub invincible: bool,
    /// The enemy stands still.
    pub enemy_frozen: bool,
    /// The crown the Crown page picked, 0..=3; none follows the Proofs held.
    pub crown: Option<u8>,
    /// Sora's MP stays full.
    pub infinite_mp: bool,
}

/// Motion, in seconds: opening and closing, a page sliding in, and the
/// time constants with which the cursor, the tab bar and the window's
/// place follow. Chosen for a quick feel; the game's own menu timings were
/// not measured.
const OPEN_SECONDS: f32 = 0.14;
const CLOSE_SECONDS: f32 = 0.10;
const SLIDE_SECONDS: f32 = 0.13;
/// The model preview panel sliding out of its window or back (T1302).
const PANEL_SECONDS: f32 = 0.22;
const FOLLOW_SECONDS: f32 = 0.035;
const RECT_SECONDS: f32 = 0.045;
/// Two clicks this close (seconds) on the title bar fill or restore.
const DOUBLE_CLICK: f64 = 0.35;
/// A press on a Quick row that moves this far (layout units) drags it.
const DRAG_START: f32 = 4.;

/// Held arrows repeat after 18 ticks, then every 4 (ticks, so the repeat
/// is as fast at any frame rate).
const REPEAT_DELAY: u32 = 18;
const REPEAT_EVERY: u32 = 4;
/// Spell items hold a level; other stock counts stop at 99.
const MAX_SPELL: u8 = 3;
const MAX_STOCK: u8 = 99;
/// Frames a result line replaces the description.
const NOTICE_FRAMES: u32 = 150;
/// Longest search the menu keeps.
const MAX_SEARCH: usize = 24;
/// A second of preview playback is this many field ticks.
const TICKS_PER_SECOND: f32 = 60.;
/// Wheel lines one notch scrolls.
const WHEEL_ROWS: f32 = 3.;

/// The first tier of each magic type, for a spell with no name in the text.
const SPELLS: [&str; 6] = ["Fire", "Blizzard", "Thunder", "Cure", "Magnet", "Reflect"];

const FORMS: [(u8, &str); 6] = [
    (forms::VALOR, "Valor Form"),
    (forms::WISDOM, "Wisdom Form"),
    (forms::LIMIT, "Limit Form"),
    (forms::MASTER, "Master Form"),
    (forms::FINAL, "Final Form"),
    (forms::ANTI, "Antiform"),
];

/// Where `at` sits in `all`.
fn place<T: Copy + PartialEq>(all: &[T], at: T) -> usize {
    all.iter().position(|&t| t == at).unwrap_or(0)
}

/// The tab `by` places along `all` from `at`, wrapping around.
fn shifted<T: Copy + PartialEq>(all: &[T], at: T, by: i32) -> T {
    let index = place(all, at) as i32;
    all[(index + by).rem_euclid(all.len() as i32) as usize]
}

/// The window's tabs, down its left side.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
enum Tab {
    /// The pinned rows.
    #[default]
    Quick,
    /// Sora: health, level, abilities, forms, body.
    Player,
    /// The party members' bodies and health.
    Party,
    /// Spawn any enemy by name; defeat, revive or remove them.
    Enemies,
    /// Every item by its name.
    Items,
    /// Cheats, time, camera, movement and views.
    Tools,
    /// Rooms, boss fights and the story.
    World,
    /// Objects of every kind and the unused models.
    Models,
    /// How the menu behaves.
    Settings,
    Help,
}

impl Tab {
    const ALL: [Self; 10] = [
        Self::Quick,
        Self::Player,
        Self::Party,
        Self::Enemies,
        Self::Items,
        Self::Tools,
        Self::World,
        Self::Models,
        Self::Settings,
        Self::Help,
    ];

    fn label(self) -> &'static str {
        match self {
            Self::Quick => "Quick",
            Self::Player => "Player",
            Self::Party => "Party",
            Self::Enemies => "Enemies",
            Self::Items => "Items",
            Self::Tools => "Tools",
            Self::World => "World",
            Self::Models => "Models",
            Self::Settings => "Settings",
            Self::Help => "Help",
        }
    }
}

/// The tabs of the enemy animation preview.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
enum PreviewTab {
    /// Play, pause, step, jump to a frame, loop and speed.
    #[default]
    Playback,
    /// Every motion in the enemy's motion set, by name.
    Motions,
    /// The enemy script's named actions and the motions they request.
    Actions,
    /// Skeleton, model and collision overlays.
    View,
    /// AI and combat, defeat, respawn and removal.
    Enemy,
}

impl PreviewTab {
    const ALL: [Self; 5] = [
        Self::Playback,
        Self::Motions,
        Self::Actions,
        Self::View,
        Self::Enemy,
    ];

    fn label(self) -> &'static str {
        match self {
            Self::Playback => "Playback",
            Self::Motions => "Motions",
            Self::Actions => "Actions",
            Self::View => "View",
            Self::Enemy => "Enemy",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Page {
    Tab(Tab),
    /// HP, MP, Drive, level, the motion playing, the place and memory
    /// (the original menu's STATUS).
    Status,
    /// Every bonus level of 00battle `bons`, named by OpenKH's GET BONUS
    /// event list.
    Bonuses,
    /// Each spell's tier (its element item's level).
    Magic,
    Forms,
    Growth,
    /// Sora's bodies: every outfit and every other PLAYER object (the
    /// original menu's CAPTURE).
    Body,
    /// The crown on Sora's model.
    Crown,
    /// The bodies party member `character` can take (the original menu's
    /// FRIEND) and the member's outfits.
    MemberBody(u8),
    /// One world's rooms.
    Rooms(u8),
    /// The sandbox's boss fights (`crate::sandbox::BOSSES`).
    Bosses,
    /// The worlds with event jumps (`dbg/localset-<world>.bin`).
    LocalWorlds,
    LocalSet(u8),
    /// The worlds with named story flags (`dbg/progress-<world>.dbg`).
    ProgressWorlds,
    Progress(u8),
    /// The mission signals (`dbg/signal.bin`).
    Signals,
    /// The worlds with missions (`dbg/mission-<world>.dbg`).
    MissionWorlds,
    Missions(u8),
    /// The story walk's parts (`area::story_chain`).
    StoryParts,
    StoryPart(u16),
    /// Objentry records of one type (`objects::ALL`: every type).
    Objects(u8),
    /// The install's unused models (`unused.rs`).
    Unused,
    /// The spawned enemies and objects.
    Actors,
    /// The animation preview of the selected spawned enemy.
    Preview(PreviewTab),
    /// The live 03system pref values (`tuning.rs`).
    Tuning,
    Tune(tuning::Block),
    /// The world events of `dbg/worldflag.dbg` (the E3 menu's world flags).
    WorldEvents,
    /// The menu flags (the world map and camp's own switches), named by
    /// the developers' list.
    MenuFlags,
    /// The window's colours: presets, light or dark, the five colours.
    Theme,
    /// One of the theme's five colours (`theme::SLOTS`).
    Colour(u8),
    /// Tools > Hide HUD parts: a switch per part of the field HUD.
    HudParts,
}

impl Default for Page {
    fn default() -> Self {
        Self::Tab(Tab::default())
    }
}

impl Page {
    /// Pages whose rows can be narrowed by typing.
    fn searchable(self) -> bool {
        matches!(
            self,
            Self::Tab(Tab::Enemies | Tab::Items | Tab::World | Tab::Tools)
                | Self::Body
                | Self::MemberBody(_)
                | Self::Actors
                | Self::Preview(PreviewTab::Motions | PreviewTab::Actions)
                | Self::Rooms(_)
                | Self::Bosses
                | Self::LocalSet(_)
                | Self::Progress(_)
                | Self::Signals
                | Self::Missions(_)
                | Self::Objects(_)
                | Self::Unused
                | Self::Tuning
                | Self::Bonuses
                | Self::StoryPart(_)
                | Self::WorldEvents
                | Self::MenuFlags
        )
    }

    /// Pages that take typed letters: the searchable ones, and a colour's
    /// page (a hex colour).
    fn types(self) -> bool {
        self.searchable() || matches!(self, Self::Colour(_))
    }

    /// Lines about the playing motion above the preview's rows.
    fn info_lines(self) -> usize {
        if matches!(self, Self::Preview(_)) {
            2
        } else {
            0
        }
    }

    /// The tab the page belongs to.
    fn tab(self) -> Tab {
        let mut at = self;
        while let Some(up) = at.parent() {
            at = up;
        }
        match at {
            Self::Tab(t) => t,
            _ => Tab::Quick,
        }
    }

    /// The page Back returns to; none on the tabs (Back closes).
    fn parent(self) -> Option<Self> {
        Some(match self {
            Self::Tab(_) => return None,
            Self::Status
            | Self::Bonuses
            | Self::Magic
            | Self::Forms
            | Self::Growth
            | Self::Body
            | Self::Crown => Self::Tab(Tab::Player),
            Self::MemberBody(_) => Self::Tab(Tab::Party),
            Self::Actors => Self::Tab(Tab::Enemies),
            Self::Preview(_) => Self::Actors,
            Self::Rooms(_)
            | Self::Bosses
            | Self::LocalWorlds
            | Self::ProgressWorlds
            | Self::Signals
            | Self::MissionWorlds
            | Self::StoryParts
            | Self::WorldEvents
            | Self::MenuFlags => Self::Tab(Tab::World),
            Self::Theme => Self::Tab(Tab::Settings),
            Self::Colour(_) => Self::Theme,
            Self::HudParts => Self::Tab(Tab::Tools),
            Self::StoryPart(_) => Self::StoryParts,
            Self::LocalSet(_) => Self::LocalWorlds,
            Self::Progress(_) => Self::ProgressWorlds,
            Self::Missions(_) => Self::MissionWorlds,
            Self::Objects(_) | Self::Unused => Self::Tab(Tab::Models),
            Self::Tuning => Self::Tab(Tab::Tools),
            Self::Tune(_) => Self::Tuning,
        })
    }

    fn title(self) -> String {
        let world = |w: u8| area::world_name(w).to_string();
        match self {
            Self::Tab(Tab::Quick) => "Quick".into(),
            Self::Tab(t) => t.label().into(),
            Self::Status => "Status".into(),
            Self::Rooms(w) => world(w),
            Self::Bosses => "Boss Fights".into(),
            Self::LocalWorlds => "Event Jumps".into(),
            Self::LocalSet(w) => world(w),
            Self::ProgressWorlds => "Story Flags".into(),
            Self::Progress(w) => world(w),
            Self::Signals => "Mission Signals".into(),
            Self::Magic => "Magic".into(),
            Self::Forms => "Drive Forms".into(),
            Self::Growth => "Growth Abilities".into(),
            Self::MissionWorlds => "Missions".into(),
            Self::Missions(w) => world(w),
            Self::Objects(t) => objects::type_name(t).into(),
            Self::Actors => "Spawned".into(),
            Self::Preview(_) => "Inspector".into(),
            Self::Body => "Change Body".into(),
            Self::Crown => "Crown".into(),
            Self::Unused => "Unused Models".into(),
            Self::Tuning => "Game Values".into(),
            Self::Tune(block) => block.title(),
            Self::Bonuses => "Bonus Levels".into(),
            Self::StoryParts => "Story Chain".into(),
            Self::StoryPart(p) => field::story_part_title(p),
            Self::MemberBody(c) => format!("{}'s Body", bodies::member_name(c)),
            Self::WorldEvents => "World Events".into(),
            Self::MenuFlags => "Menu Flags".into(),
            Self::Theme => "Theme".into(),
            Self::HudParts => "Hide HUD Parts".into(),
            Self::Colour(slot) => theme::SLOTS[usize::from(slot).min(4)].0.into(),
        }
    }

    /// Where the page sits: its tab, then the pages between.
    fn path(self) -> String {
        let mut parts = vec![self.title()];
        let mut at = self;
        while let Some(up) = at.parent() {
            parts.push(up.title());
            at = up;
        }
        parts.reverse();
        parts.join(" > ")
    }

    /// The keys the page takes (the mouse works everywhere).
    fn hints(self) -> &'static str {
        match self {
            Self::Tab(Tab::Quick) => "Enter use   Ctrl+Up/Down reorder   Del unpin   F3 close",
            Self::Tab(Tab::Help) => "Up/Down scroll   Tab next tab   F3 close",
            Self::Tab(_) => "Enter use   Left/Right change   Ctrl+P pin   Tab next tab",
            Self::Preview(_) => "Enter use   Left/Right change   Tab next tab   Esc back",
            Self::Colour(_) => "Left/Right change   type a hex colour, Enter on its row   Esc back",
            _ => "Enter use   Left/Right change   Ctrl+P pin   Esc back",
        }
    }

    /// The simple pages a pin can open, by their debug text.
    fn from_key(key: &str) -> Option<Self> {
        const SIMPLE: [Page; 17] = [
            Page::HudParts,
            Page::Status,
            Page::Bonuses,
            Page::Magic,
            Page::Forms,
            Page::Growth,
            Page::Body,
            Page::Crown,
            Page::Bosses,
            Page::Unused,
            Page::Actors,
            Page::StoryParts,
            Page::Tuning,
            Page::Signals,
            Page::WorldEvents,
            Page::MenuFlags,
            Page::Theme,
        ];
        if let Some(p) = SIMPLE.into_iter().find(|p| format!("{p:?}") == key) {
            return Some(p);
        }
        let n = numbers(key);
        match key.split('(').next()? {
            "Rooms" => Some(Self::Rooms(u8::try_from(*n.first()?).ok()?)),
            "Tab" => Tab::ALL
                .into_iter()
                .find(|t| format!("Tab({t:?})") == key)
                .map(Self::Tab),
            _ => None,
        }
    }
}

/// The settings rows of the Settings tab.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PrefRow {
    PauseGame,
    Opacity,
    Scale,
    Remember,
    OpenLast,
    Sounds,
    ColourMotion,
    WarnSpawns,
    MoveWhileOpen,
}

impl PrefRow {
    const ALL: [Self; 9] = [
        Self::WarnSpawns,
        Self::MoveWhileOpen,
        Self::PauseGame,
        Self::Opacity,
        Self::Scale,
        Self::Remember,
        Self::OpenLast,
        Self::Sounds,
        Self::ColourMotion,
    ];
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Action {
    Page(Page),
    /// A section heading (the cursor passes over it).
    Section,
    /// A row that only shows a value.
    Info,
    Restore,
    RestoreParty,
    KnockOut,
    LevelUp,
    PuzzlePieces,
    UnlockAll,
    BonusLevel,
    /// Takes bonus level `id` (00battle `bons`).
    Bonus(u8),
    ToggleInvincible,
    ToggleInfiniteMp,
    ToggleScan,
    ToggleFreeze,
    /// Every enemy that fights, and the room's own, is defeated.
    DefeatAll,
    /// Every defeated enemy stands again.
    ReviveAll,
    ClearActors,
    /// The last enemy spawned, again.
    SpawnAgain,
    /// Spawns catalog entry `index` in front of Sora, fighting.
    Spawn(usize),
    /// How many a spawn places.
    SpawnCount,
    FillItems,
    Item(u16),
    /// A spell's tier, by magic type (its element item's level).
    Spell(u8),
    Form(u8),
    Growth(usize),
    /// Wears this object; none is base Sora again.
    Outfit(Option<u32>),
    /// Shows this crown, 0..=3; none follows the Proofs held.
    Crown(Option<u8>),
    /// Becomes objentry record `index` (a PLAYER object).
    Capture(u16),
    /// Party member `character` takes objentry record `index`'s body.
    Friend(u8, u16),
    SelectActor(u64),
    /// Plays the motion at this index in the enemy's motion list.
    PlayMotion(usize),
    EnableBattle,
    DefeatSummoned,
    RespawnSummoned,
    PlayPause,
    /// One whole frame forward (`true`) or back.
    StepFrame(bool),
    /// Left and Right move the paused frame.
    GoToFrame,
    /// Pauses this many percent of the way through the motion.
    JumpToPercent(u8),
    Replay,
    ToggleLoop,
    PlaybackSpeed,
    ToggleRootMotion,
    ToggleSkeleton,
    ToggleHideModel,
    RemoveActor,
    ToggleCollisionOverlay,
    TogglePerfOverlay,
    ToggleHideHud,
    ToggleReadout,
    /// An extension's row (`extension.rs`).
    Extra {
        id: u8,
        steps: bool,
        help: &'static str,
    },
    Warp(u8, u8),
    /// A fight of `crate::sandbox::bosses()`, by index.
    BossWarp(usize),
    /// The current room becomes its world's launcher start.
    SaveStart,
    /// The current room from its entrance again.
    ReloadRoom,
    /// Event jump `index` of a world's localset file.
    LocalJump(u8, u16),
    /// Sets or clears a story flag.
    Flag(u32),
    /// Sends a mission signal.
    Signal(u32),
    /// Mission `index` of a world's mission file.
    MissionJump(u8, u16),
    /// Step `index` of the story walk (`area::story_chain`).
    StoryHop(u16),
    /// Spawns objentry record `index` (of `objects::records`).
    SpawnObject(u16),
    /// Unused model `index` (`unused::MODELS`).
    Unused(u8),
    /// A cheat setting kept in `player::debug_config`.
    Setting(config::Setting),
    /// Every tool back to the game's behaviour.
    ResetTools,
    GameSpeed,
    FreezeTime,
    /// One field tick while time is frozen.
    StepTime,
    PlayTime,
    ToggleFreeCamera,
    TeleportToCamera,
    CameraFov,
    JumpHeight,
    /// A game value (`tuning.rs`).
    Tune(tuning::Field),
    /// Every game value back to what the files hold.
    ResetTuning,
    Pref(PrefRow),
    ResetWindow,
    DefaultPins,
    ClearPins,
    /// The debug views drawn over the field (`overlay.rs`).
    ToggleHitboxes,
    ToggleZones,
    ToggleDamageNumbers,
    ToggleEnemyHp,
    ToggleFrameGraph,
    /// Munny, in steps of 1000, and to the cap.
    Munny,
    MaxMunny,
    /// Marks world event `id` (`trap_worldflag_set`).
    WorldEvent(u8),
    /// Sets or clears menu flag `id`.
    MenuFlag(u32),
    /// The theme presets, in turn.
    ThemePreset,
    /// Dark to light and back.
    ThemeMode,
    /// A colour's hue, saturation, brightness, red, green or blue
    /// (`slot`, `part` 0..6).
    ColourPart(u8, u8),
    /// The typed hex colour for `slot`.
    ColourHex(u8),
    ThemeSave(u8),
    ThemeUse(u8),
    ThemeReset,
    /// Hides or shows a part of the field HUD (`HUD_PARTS`' bit).
    HideHudPart(u16),
    /// Every growth ability at MAX, equipped (AP not counted).
    MaxGrowth,
    /// Enemy spawns: on, stopped in this room, stopped everywhere.
    StopSpawns,
    /// The next spawns' options: Infinite health, Doesn't attack back.
    SpawnEndlessHp,
    SpawnHarmless,
}

/// The actions with no data a pin can name.
const PLAIN_ACTIONS: [Action; 54] = [
    Action::SpawnEndlessHp,
    Action::SpawnHarmless,
    Action::MaxGrowth,
    Action::StopSpawns,
    Action::Restore,
    Action::RestoreParty,
    Action::KnockOut,
    Action::LevelUp,
    Action::PuzzlePieces,
    Action::UnlockAll,
    Action::BonusLevel,
    Action::ToggleInvincible,
    Action::ToggleInfiniteMp,
    Action::ToggleScan,
    Action::ToggleFreeze,
    Action::DefeatAll,
    Action::ReviveAll,
    Action::ClearActors,
    Action::SpawnAgain,
    Action::SpawnCount,
    Action::FillItems,
    Action::ToggleCollisionOverlay,
    Action::TogglePerfOverlay,
    Action::ToggleHideHud,
    Action::ToggleReadout,
    Action::SaveStart,
    Action::ReloadRoom,
    Action::ResetTools,
    Action::GameSpeed,
    Action::FreezeTime,
    Action::StepTime,
    Action::PlayTime,
    Action::ToggleFreeCamera,
    Action::TeleportToCamera,
    Action::CameraFov,
    Action::JumpHeight,
    Action::ResetTuning,
    Action::ResetWindow,
    Action::Crown(None),
    Action::Outfit(None),
    Action::Form(0),
    Action::DefaultPins,
    Action::ClearPins,
    Action::ToggleHitboxes,
    Action::ToggleZones,
    Action::ToggleDamageNumbers,
    Action::ToggleEnemyHp,
    Action::ToggleFrameGraph,
    Action::Munny,
    Action::MaxMunny,
    Action::ThemePreset,
    Action::ThemeMode,
    Action::ThemeReset,
    Action::Section,
];

/// The integers in `s`, in order.
fn numbers(s: &str) -> Vec<i64> {
    s.split(|c: char| !(c.is_ascii_digit() || c == '-'))
        .filter_map(|t| t.parse().ok())
        .collect()
}

impl Action {
    /// The text a pin keeps (the action's debug text).
    fn key(self) -> String {
        format!("{self:?}")
    }

    /// The action a pin's text names, if a pin can name it.
    fn from_key(key: &str) -> Option<Self> {
        if let Some(a) = PLAIN_ACTIONS
            .into_iter()
            .find(|a| *a != Self::Section && a.key() == key)
        {
            return Some(a);
        }
        let (name, rest) = key.split_once('(')?;
        let inner = rest.strip_suffix(')')?;
        let n = numbers(inner);
        let first = || n.first().copied();
        Some(match name {
            "Setting" => Self::Setting(
                config::Setting::ALL
                    .into_iter()
                    .find(|s| format!("{s:?}") == inner)?,
            ),
            "Pref" => Self::Pref(
                PrefRow::ALL
                    .into_iter()
                    .find(|p| format!("{p:?}") == inner)?,
            ),
            "Page" => Self::Page(Page::from_key(inner)?),
            "Item" => Self::Item(u16::try_from(first()?).ok()?),
            "Spawn" => Self::Spawn(usize::try_from(first()?).ok()?),
            "Spell" => Self::Spell(u8::try_from(first()?).ok()?),
            "Form" => Self::Form(u8::try_from(first()?).ok()?),
            "Bonus" => Self::Bonus(u8::try_from(first()?).ok()?),
            "BossWarp" => Self::BossWarp(usize::try_from(first()?).ok()?),
            "Unused" => Self::Unused(u8::try_from(first()?).ok()?),
            "Warp" if n.len() == 2 => {
                Self::Warp(u8::try_from(n[0]).ok()?, u8::try_from(n[1]).ok()?)
            }
            "Crown" if inner.starts_with("Some") => Self::Crown(Some(u8::try_from(first()?).ok()?)),
            "HideHudPart" => Self::HideHudPart(u16::try_from(first()?).ok()?),
            _ => return None,
        })
    }

    /// Whether the row can go on the Quick page.
    fn pinnable(self) -> bool {
        Self::from_key(&self.key()) == Some(self) && self.home().is_some()
    }

    /// The page whose rows hold this action (a pin's row is that row).
    fn home(self) -> Option<Page> {
        use Tab::*;
        Some(match self {
            Self::Restore
            | Self::KnockOut
            | Self::LevelUp
            | Self::BonusLevel
            | Self::PuzzlePieces
            | Self::UnlockAll
            | Self::Munny
            | Self::MaxMunny => Page::Tab(Player),
            Self::MaxGrowth => Page::Growth,
            Self::HideHudPart(_) => Page::HudParts,
            Self::RestoreParty => Page::Tab(Party),
            Self::ToggleInvincible
            | Self::ToggleInfiniteMp
            | Self::ToggleScan
            | Self::ToggleFreeze
            | Self::Setting(_)
            | Self::ResetTools
            | Self::GameSpeed
            | Self::FreezeTime
            | Self::StepTime
            | Self::PlayTime
            | Self::ToggleFreeCamera
            | Self::TeleportToCamera
            | Self::CameraFov
            | Self::JumpHeight
            | Self::ToggleCollisionOverlay
            | Self::TogglePerfOverlay
            | Self::ToggleHideHud
            | Self::ToggleReadout
            | Self::ToggleHitboxes
            | Self::ToggleZones
            | Self::ToggleDamageNumbers
            | Self::ToggleEnemyHp
            | Self::ToggleFrameGraph => Page::Tab(Tools),
            Self::ThemePreset | Self::ThemeMode | Self::ThemeReset => Page::Theme,
            Self::DefeatAll
            | Self::ReviveAll
            | Self::ClearActors
            | Self::SpawnAgain
            | Self::Spawn(_)
            | Self::StopSpawns
            | Self::SpawnEndlessHp
            | Self::SpawnHarmless
            | Self::SpawnCount => Page::Tab(Enemies),
            Self::FillItems | Self::Item(_) => Page::Tab(Items),
            Self::Spell(_) => Page::Magic,
            Self::Form(_) => Page::Forms,
            Self::Bonus(_) => Page::Bonuses,
            Self::Outfit(_) | Self::Capture(_) => Page::Body,
            Self::Crown(_) => Page::Crown,
            Self::Warp(w, _) => Page::Rooms(w),
            Self::BossWarp(_) => Page::Bosses,
            Self::SaveStart | Self::ReloadRoom => Page::Tab(World),
            Self::Unused(_) => Page::Unused,
            Self::ResetTuning => Page::Tuning,
            Self::Pref(_) | Self::ResetWindow | Self::DefaultPins | Self::ClearPins => {
                Page::Tab(Settings)
            }
            Self::Page(p) => p.parent()?,
            _ => return None,
        })
    }

    /// Whether Left and Right change this row's value.
    /// A row whose value can be typed: digits, then Enter.
    fn takes_number(self) -> bool {
        matches!(
            self,
            Self::SpawnCount | Self::Munny | Self::Pref(PrefRow::Opacity)
        )
    }

    fn adjustable(self) -> bool {
        match self {
            Self::Setting(s) => s.adjustable(),
            Self::Pref(p) => matches!(p, PrefRow::Opacity | PrefRow::Scale),
            Self::ThemePreset | Self::ColourPart(..) | Self::Munny | Self::StopSpawns => true,
            Self::Item(_)
            | Self::Spell(_)
            | Self::Growth(_)
            | Self::PlaybackSpeed
            | Self::GoToFrame
            | Self::SpawnCount
            | Self::GameSpeed
            | Self::PlayTime
            | Self::CameraFov
            | Self::JumpHeight
            | Self::Tune(_)
            | Self::Extra { steps: true, .. } => true,
            _ => false,
        }
    }

    /// Whether the action plays out on the field (a warp, a form change, a
    /// body to load), which a paused field would hold.
    fn needs_field(self) -> bool {
        matches!(
            self,
            Self::Warp(..)
                | Self::BossWarp(_)
                | Self::ReloadRoom
                | Self::LocalJump(..)
                | Self::MissionJump(..)
                | Self::StoryHop(_)
                | Self::Form(_)
                | Self::Outfit(_)
                | Self::Capture(_)
                | Self::Friend(..)
                | Self::KnockOut
        )
    }

    /// Whether the row opens another page.
    fn opens_page(self) -> bool {
        matches!(self, Self::Page(_) | Self::SelectActor(_))
    }

    /// The row's line in the description bar.
    fn describe(self) -> &'static str {
        match self {
            Self::Section | Self::Info => "",
            Self::Page(page) => match page {
                Page::Tab(_) => "",
                Page::Status => "Sora's gauges, the motion playing, the place and memory.",
                Page::Bonuses => "Every bonus level, named by its GET BONUS event (OpenKH).",
                Page::Magic => "Pick each spell's tier, such as Thunder, Thundara or Thundaga.",
                Page::Forms => "Change into a Drive form, or revert.",
                Page::Growth => "Change the levels of Sora's growth abilities.",
                Page::Body => "Wear any Sora or Roxas model, or become any player object.",
                Page::Crown => "The Final Mix crown: it follows the Proofs Sora holds.",
                Page::MemberBody(_) => "Put this member in any party body the game has.",
                Page::Rooms(_) => "This world's rooms, by their place names.",
                Page::Bosses => "Fight a boss in its own room, placed by its battle program.",
                Page::LocalWorlds => "Event jumps by world, named by the developers' files.",
                Page::LocalSet(_) => "This world's event jumps: missions, story events, scenes.",
                Page::ProgressWorlds => "Set or clear story flags by their developer names.",
                Page::Progress(_) => "This world's story flags.",
                Page::Signals => "Send a mission signal, such as MISSION_COMPLETE.",
                Page::MissionWorlds => "Start a mission by its developer name.",
                Page::Missions(_) => "This world's missions.",
                Page::StoryParts => "Every story step from New Game, walked from the game's data.",
                Page::StoryPart(_) => "This part's story steps, in the walk's order.",
                Page::Objects(_) => "Spawn objects of this kind in front of Sora.",
                Page::Unused => "Models the install has that the game never uses.",
                Page::Actors => "Everything spawned. Pick one to inspect its animations.",
                Page::Preview(_) => "Play, step and inspect the selected enemy's motions.",
                Page::Tuning => "The game's own values: nudge them while playing, then reset.",
                Page::Tune(_) => "Nudge this group's values.",
                Page::WorldEvents => "Mark world events by the developers' names (worldflag.dbg).",
                Page::MenuFlags => "Set or clear the world map's and camp's menu flags.",
                Page::Theme => "The window's colours: presets, light or dark, your own.",
                Page::HudParts => "Hide single parts of the HUD; Hide the HUD hides it all.",
                Page::Colour(_) => "Change this colour by hue, saturation and brightness.",
            },
            Self::Restore => "Fill HP, MP and the Drive gauge. A form's timer keeps running.",
            Self::RestoreParty => "Fill every party member's HP and MP; a fallen one gets up.",
            Self::KnockOut => "Drop Sora's HP to 0: the KO motion and the game over.",
            Self::LevelUp => "Give Sora the EXP for the next level.",
            Self::PuzzlePieces => "Own every puzzle piece; the Journal places them when it opens.",
            Self::UnlockAll => {
                "Every ability, form level, item and weapon for Sora, the forms and the party."
            }
            Self::BonusLevel => "Take the next bonus level Sora has not taken.",
            Self::Bonus(_) => "Take this bonus level now, if Sora has not taken it.",
            Self::ToggleInvincible => "Sora takes no damage.",
            Self::ToggleInfiniteMp => "Sora's MP stays full: cast without waiting.",
            Self::ToggleScan => "Enemy HP bars. Needs Scan in an ability slot.",
            Self::ToggleFreeze => "Every enemy stands still: their AI stops.",
            Self::DefeatAll => "Defeat every enemy in the room. They drop what they would.",
            Self::ReviveAll => "Every defeated enemy stands up again.",
            Self::ClearActors => "Remove every enemy and object spawned from this menu.",
            Self::SpawnAgain => "Spawn the last enemy again, as many as last time.",
            Self::Spawn(_) => "Spawn it in front of Sora, ready to fight.",
            Self::SpawnEndlessHp => {
                "New spawns take hits but their HP never drops. Defeat all still ends them."
            }
            Self::SpawnHarmless => "New spawns never attack: they still move and take hits.",
            Self::SpawnCount => "Left/Right one more or less, or type a number and press Enter.",
            Self::FillItems => "Every item to 99 and every spell to its top tier.",
            Self::Item(_) => "Enter or Right adds one, Left takes one away.",
            Self::Spell(_) => "Left/Right change the tier Sora casts. Tier 0 takes the spell away.",
            Self::Form(0) => "Leave the current form.",
            Self::Form(_) => "Change into this form with a full gauge.",
            Self::Growth(_) => "Left/Right change the level. Equip it in the pause menu.",
            Self::Outfit(None) => "Back to base Sora and the room's own forms.",
            Self::Outfit(Some(_)) => "Wear this model; its HUD icon follows.",
            Self::Capture(_) => "Become this object: a form changes, anything else is worn.",
            Self::Crown(None) => "The game's rule: one Proof copper, two silver, all three gold.",
            Self::Crown(Some(_)) => "Show this crown. World costumes and Roxas have none.",
            Self::Friend(..) => "The member wears this body and keeps its own stats.",
            Self::SelectActor(_) => "Open this one's animation inspector.",
            Self::PlayMotion(_) => "Play this motion.",
            Self::EnableBattle => "Load the enemy's own AI and let it fight.",
            Self::DefeatSummoned => "Defeat this enemy.",
            Self::RespawnSummoned => "Bring this enemy back.",
            Self::PlayPause => "Pause or resume the motion.",
            Self::StepFrame(_) => "Move one whole frame and pause.",
            Self::GoToFrame => "Left/Right move the paused frame.",
            Self::JumpToPercent(_) => "Pause at this point of the motion.",
            Self::Replay => "Play the motion again from its first frame.",
            Self::ToggleLoop => "Repeat the motion when it ends.",
            Self::PlaybackSpeed => "Left/Right step the speed from 0.1x to 4x.",
            Self::ToggleRootMotion => "Move the enemy along the motion's root.",
            Self::ToggleSkeleton => "Draw a line from each bone to its parent.",
            Self::ToggleHideModel => "Hide the model and keep the skeleton.",
            Self::RemoveActor => "Remove this one from the room.",
            Self::ToggleCollisionOverlay => {
                "The room's floors and walls, and every body's push shape. F1 too."
            }
            Self::TogglePerfOverlay => "FPS, frame times, GPU and entities at the top left.",
            Self::ToggleHideHud => "Hide the HUD for screenshots. The menu stays.",
            Self::ToggleReadout => "Sora's position, the room and its code at the top left.",
            Self::Extra { help, .. } => help,
            Self::Warp(..) => "Warp to this room.",
            Self::BossWarp(_) => "Warp to this fight. Its mission starts with the room.",
            Self::SaveStart => "The launcher starts this world in this room next time.",
            Self::ReloadRoom => "Load this room again from the entrance you came in by.",
            Self::LocalJump(..) => {
                "Warp to its room with its program as the map, battle and event programs."
            }
            Self::Flag(_) => {
                "Setting runs the flag's linked rules as the game does; clearing only clears it."
            }
            Self::Signal(_) => "Send this signal to the running mission and the room's scripts.",
            Self::MissionJump(..) => "Warp to the room that starts this mission.",
            Self::StoryHop(_) => "The story replayed from New Game up to this step; warp there.",
            Self::SpawnObject(_) => "Spawn this object in front of Sora, in its bind pose.",
            Self::Unused(_) => {
                "Keyblades go in Sora's hand (again: back); bodies are worn, the rest spawned."
            }
            Self::Setting(s) => s.describe(),
            Self::ResetTools => "Every cheat, time, camera and movement tool back to normal.",
            Self::GameSpeed => "Left/Right change how fast the game runs. Music keeps its pace.",
            Self::FreezeTime => "Stop the game where it stands; Step one frame moves it on.",
            Self::StepTime => "Run one game frame while time is frozen.",
            Self::PlayTime => "Left/Right set the play time the save and the camp show.",
            Self::ToggleFreeCamera => {
                "Fly the camera: WASD, E up, Q down, mouse to look, Shift fast, Ctrl slow."
            }
            Self::TeleportToCamera => "Put Sora where the free camera is.",
            Self::CameraFov => "Left/Right widen or narrow the camera's view.",
            Self::JumpHeight => "Left/Right scale how high Sora jumps.",
            Self::Tune(_) => "Left/Right nudge the value by 5%. The game's files are untouched.",
            Self::ResetTuning => "Every value back to what the game's files hold.",
            Self::Pref(p) => match p {
                PrefRow::PauseGame => "Stop the game while this menu is open.",
                PrefRow::Opacity => "Left/Right 5% more or less, or type 0 to 100 and press Enter.",
                PrefRow::Scale => "Left/Right: the size of the menu's text and rows.",
                PrefRow::Remember => "Open the window where you left it, at its size.",
                PrefRow::OpenLast => "Open on the page and row you left, also after a restart.",
                PrefRow::Sounds => "The menu's cursor and select sounds.",
                PrefRow::WarnSpawns => {
                    "Ask first before a spawn of more than 50, or more than fit."
                }
                PrefRow::MoveWhileOpen => {
                    "Sora moves on WASD / the left stick while the menu is open."
                }
                PrefRow::ColourMotion => {
                    "Glows under the mouse, flashes on use, the cursor's pulse, theme fades."
                }
            },
            Self::ResetWindow => "Put the window back to its first place and size.",
            Self::DefaultPins => "The Quick page's first rows again.",
            Self::ClearPins => "Take every row off the Quick page.",
            Self::ToggleHitboxes => {
                "Attacks orange (enemies' red), Sora's body blue, enemy bodies yellow."
            }
            Self::ToggleZones => "The room's trigger and event zones, drawn in green.",
            Self::ToggleDamageNumbers => {
                "Each hit's damage rises over its target; Sora's own in red."
            }
            Self::ToggleEnemyHp => "Every fighting enemy's HP, as numbers, over its head.",
            Self::ToggleFrameGraph => {
                "A graph of each frame's time, with the FPS, at the top left."
            }
            Self::Munny => "Left/Right: 1000 more or less, or type an amount and press Enter.",
            Self::MaxGrowth => {
                "High Jump, Quick Run, Aerial Dodge, Glide and Dodge Roll at MAX, equipped."
            }
            Self::StopSpawns => {
                "This room only, or everywhere until turned off. Removes the enemies here."
            }
            Self::HideHudPart(_) => "Hide or show this part of the HUD.",
            Self::MaxMunny => "Munny to 999,999, the most the game holds.",
            Self::WorldEvent(_) => "Mark this world event, as the game's scripts do.",
            Self::MenuFlag(_) => "Set or clear this flag. Its linked rules run on setting.",
            Self::ThemePreset => "Left/Right: KH2 Blue, Dark, Light and more.",
            Self::ThemeMode => "Switch between the dark and the light theme.",
            Self::ColourPart(_, part) => match part {
                0 => "Left/Right turn the colour round the colour wheel.",
                1 => "Left/Right: from grey to full colour.",
                2 => "Left/Right: from black to full brightness.",
                _ => "Left/Right step this channel by 8 of 255.",
            },
            Self::ColourHex(_) => "Type a colour such as 4A7BFF, then Enter here to use it.",
            Self::ThemeSave(_) => "Keep the colours you have now in this slot.",
            Self::ThemeUse(_) => "Use the colours kept in this slot.",
            Self::ThemeReset => "Back to KH2 Blue, the menu's first colours.",
        }
    }
}

#[derive(Clone, Debug)]
struct Row {
    label: Vec<u8>,
    value: Vec<u8>,
    action: Action,
    enabled: bool,
    /// A code or id shown small in the footer (model names, room codes).
    detail: String,
    /// A colour shown beside the value.
    swatch: Option<[f32; 3]>,
}

impl Row {
    fn new(label: &str, action: Action, enabled: bool) -> Self {
        Self {
            label: text(label),
            value: Vec::new(),
            action,
            enabled,
            detail: String::new(),
            swatch: None,
        }
    }

    fn swatch(mut self, rgb: [f32; 3]) -> Self {
        self.swatch = Some(rgb);
        self
    }

    /// The original E3 menu's name for the row, after any detail.
    fn e3(mut self, dev: &str) -> Self {
        if !dev.is_empty() {
            self.detail = if self.detail.is_empty() {
                format!("E3 menu: {dev}")
            } else {
                format!("{}   E3 menu: {dev}", self.detail)
            };
        }
        self
    }

    fn value(mut self, value: &str) -> Self {
        self.value = text(value);
        self
    }

    fn detail(mut self, detail: impl Into<String>) -> Self {
        self.detail = detail.into();
        self
    }

    /// Whether the cursor can rest on the row.
    fn selectable(&self) -> bool {
        self.action != Action::Section
    }
}

fn section(label: &str) -> Row {
    Row::new(label, Action::Section, false)
}

fn info(label: &str, value: &str) -> Row {
    Row::new(label, Action::Info, true).value(value)
}

/// What a press is holding.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Press {
    Move {
        from: Vec2,
        rect: [f32; 4],
    },
    Resize {
        edges: u8,
        from: Vec2,
        rect: [f32; 4],
    },
    Button(Button),
    /// A row pressed: its index among the listed rows and where.
    Row {
        index: usize,
        from: Vec2,
        part: RowPart,
    },
    /// A Quick row being dragged to another place.
    Drag {
        index: usize,
        to: usize,
    },
    Scroll,
}

/// The right-click menu of a row.
#[derive(Clone, Debug, PartialEq)]
struct Context {
    at: Vec2,
    action: Action,
    items: Vec<(String, Command)>,
    hover: Option<usize>,
}

impl Context {
    /// A right-click menu of `items` for `action` at the pointer.
    fn new(at: Vec2, action: Action, items: &[(&str, Command)]) -> Self {
        Self {
            at,
            action,
            items: items.iter().map(|&(s, c)| (s.to_owned(), c)).collect(),
            hover: None,
        }
    }

    /// Whether item `i` can be chosen (a note line cannot).
    fn choosable(&self, i: usize) -> bool {
        self.items.get(i).is_some_and(|(_, c)| *c != Command::Note)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Command {
    Use,
    Pin,
    Unpin,
    Up,
    Down,
    Less,
    More,
    /// Runs the action past its warning (a big spawn).
    Confirm,
    /// A row's page opens in a window of its own from now on, or here.
    OpenWindow,
    OpenHere,
    /// The page shown moves into a window of its own, or (in one) back.
    Undock,
    Dock,
    Cancel,
    /// A line of text in the popup.
    Note,
}

#[derive(Resource)]
pub struct DebugMenu {
    pub open: bool,
    /// The menu has the keyboard and the pad (otherwise the game does).
    pub focused: bool,
    page: Page,
    cursor: usize,
    top: usize,
    /// The arrow being held and for how many ticks.
    held: Option<(Dir, u32)>,
    /// The current world's saved launcher start (read on opening World).
    saved: Option<(u8, u8)>,
    notice: Option<(String, u32)>,
    /// Letters typed on a searchable page; only rows containing them stay.
    search: String,
    /// The search line has the letters (with Move while the menu is open
    /// on, WASD move Sora until / or a click on the line).
    searching: bool,
    /// Motion: the window's opening (0..1), the page slide (1..0) and the
    /// side it comes from, the cursor bar's row and the tab bar's tab.
    appear: f32,
    slide: f32,
    slide_from: f32,
    cursor_at: f32,
    tab_at: f32,
    /// The window's place as drawn (it eases toward its target).
    shown: [f32; 4],
    minimized: bool,
    prefs: Prefs,
    prefs_loaded: bool,
    /// The mouse in layout units (none outside the window's picture), what
    /// it is over, and the press it holds.
    pointer: Option<Vec2>,
    hover: Hit,
    press: Option<Press>,
    last_click: Option<(f64, Hit)>,
    context: Option<Context>,
    cursor_icon: Option<SystemCursorIcon>,
    /// The last frame's layout, and the actions of its shown lines (rows
    /// under the mouse are found in these).
    layout: Layout,
    shown_rows: Vec<Action>,
    /// Tools: the game speed (a place in `status::SPEEDS`), the spawn
    /// count (a place in `objects::COUNTS`), the last spawn, time frozen
    /// and frames to step, Sora's jump height and the camera's view.
    game_speed: usize,
    /// How many each spawn places (1 to `enemy_gallery::MAX_ACTORS`).
    spawn_count: u16,
    /// The next run is past its warning (`ask_big_spawn`'s Yes).
    confirmed: bool,
    /// A number being typed on a row that takes one (`Action::takes_number`).
    number: Option<(Action, String)>,
    last_spawn: Option<(usize, u16)>,
    frozen: bool,
    step_frames: u32,
    jump_percent: u32,
    jump: tools::JumpScale,
    /// The free camera and the view's width (read by `camera_control`).
    pub free_camera: FreeCam,
    /// The HUD hides (the menu still draws) and the position readout.
    pub hide_hud: bool,
    /// The menu's windows of their own (`panes.rs`), in drawing order, and
    /// those opened this frame.
    children: Vec<panes::Child>,
    opened: Vec<panes::Child>,
    next_child: u32,
    /// The window being handled (None: the menu) and the page it opened on.
    child_at: Option<u32>,
    child_root: Option<Page>,
    /// The window with the keys (None: the menu), and one to bring to the
    /// front.
    keys_to: Option<u32>,
    raise: Option<u32>,
    /// The menu's place while a window's fields are swapped in.
    main_place: [f32; 4],
    /// The window being handled is closing (a window of its own).
    closing: bool,
    /// A page to show in the menu (a window docked back).
    dock: Option<Page>,
    save_later: std::sync::atomic::AtomicBool,
    /// Parts of the HUD hidden (`HUD_PARTS`' bits).
    pub hud_hidden: u16,
    readout_on: bool,
    pub readout: Vec<u8>,
    /// The Tuning values as the game's files held them.
    tuning: Option<tuning::Snapshot>,
    /// The process memory in GiB, when the diagnostics measure it.
    memory: Option<f64>,
    pub view: View,
    /// The views over the field, their running state and this frame's
    /// marks (drawn by `hud_present`).
    pub views: overlay::Views,
    overlay: overlay::State,
    pub marks: overlay::Marks,
    /// Colour motion: the theme as shown (it fades to `prefs.theme`), the
    /// glow of each shown row, tab and title button under the mouse, each
    /// shown switch's knob, the last used row's flash, the cursor's pulse
    /// clock and the list's offset while it eases to a scroll.
    palette: theme::Palette,
    row_glow: Vec<f32>,
    tab_glow: Vec<f32>,
    button_glow: [f32; 3],
    knobs: Vec<f32>,
    knobs_of: Option<(Page, usize)>,
    flash: Option<(Action, f32)>,
    pulse: f32,
    scroll_shift: f32,
    scrolled: (Page, usize),
    /// The last frame's real time, in seconds.
    dt: f32,
    /// The model preview (one picture, for the panel that shows).
    pub preview: preview::Preview,
    /// The window's model panel (a window of its own has its own).
    panel: ModelPanel,
}

/// The model preview panel beside a window: the model its rows ask for,
/// its name, and how far the panel is out (0..1).
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct ModelPanel {
    subject: Option<preview::Subject>,
    name: Vec<u8>,
    /// The install has its model, as far as the list knows.
    available: bool,
    wanted: bool,
    slide: f32,
}

impl Default for DebugMenu {
    fn default() -> Self {
        let prefs = Prefs::default();
        let rect = prefs.rect;
        Self {
            open: false,
            focused: false,
            page: Page::default(),
            cursor: 0,
            top: 0,
            held: None,
            saved: None,
            notice: None,
            search: String::new(),
            searching: false,
            appear: 0.,
            slide: 0.,
            slide_from: 0.,
            cursor_at: 0.,
            tab_at: 0.,
            shown: rect,
            minimized: false,
            prefs,
            prefs_loaded: false,
            pointer: None,
            hover: Hit::Outside,
            press: None,
            last_click: None,
            context: None,
            cursor_icon: None,
            layout: Layout::new(rect, 1., false, false, 0),
            shown_rows: Vec::new(),
            game_speed: status::NORMAL_SPEED,
            spawn_count: 1,
            confirmed: false,
            number: None,
            last_spawn: None,
            frozen: false,
            step_frames: 0,
            jump_percent: 100,
            jump: tools::JumpScale::default(),
            free_camera: FreeCam::default(),
            hide_hud: false,
            hud_hidden: 0,
            children: Vec::new(),
            opened: Vec::new(),
            next_child: 0,
            child_at: None,
            child_root: None,
            keys_to: None,
            raise: None,
            main_place: rect,
            closing: false,
            dock: None,
            save_later: std::sync::atomic::AtomicBool::new(false),
            readout_on: false,
            readout: Vec::new(),
            tuning: None,
            memory: None,
            view: View::default(),
            views: overlay::Views::default(),
            overlay: overlay::State::default(),
            marks: overlay::Marks::default(),
            palette: theme::Palette::default(),
            row_glow: Vec::new(),
            tab_glow: vec![0.; Tab::ALL.len()],
            button_glow: [0.; 3],
            knobs: Vec::new(),
            knobs_of: None,
            flash: None,
            pulse: 0.,
            scroll_shift: 0.,
            scrolled: (Page::default(), 0),
            dt: 0.,
            preview: preview::Preview::default(),
            panel: ModelPanel::default(),
        }
    }
}

impl DebugMenu {
    pub fn show_enemy_actors(&mut self) {
        self.open = true;
        self.go_to(Page::Actors, 0);
    }

    /// Opens the animation preview on tab number `tab` with `search`
    /// typed (for the unattended tour).
    pub fn show_preview(&mut self, tab: usize, search: &str) {
        self.open = true;
        self.go_to(
            Page::Preview(PreviewTab::ALL[tab % PreviewTab::ALL.len()]),
            0,
        );
        self.search = search.into();
    }

    /// Opens page number `n` for the unattended tour: Quick, Player,
    /// Enemies, World, Help and its end, Items, the preview's Enemy tab, an
    /// Items search, Drive Forms, Growth Abilities, Tools, Settings, Party
    /// and Models.
    pub fn show_tour_page(&mut self, n: usize) {
        self.open = true;
        let (page, cursor, search) = match n {
            0 => (Page::Tab(Tab::Quick), 0, ""),
            1 => (Page::Tab(Tab::Enemies), 0, ""),
            2 => (Page::Tab(Tab::World), 0, ""),
            3 => (Page::Tab(Tab::Help), 0, ""),
            4 => (Page::Tab(Tab::Help), usize::MAX, ""),
            5 => (Page::Tab(Tab::Items), 3, ""),
            6 => (Page::Preview(PreviewTab::Enemy), 0, ""),
            7 => (Page::Tab(Tab::Items), 0, "potion"),
            8 => (Page::Forms, 0, ""),
            9 => (Page::Growth, 0, ""),
            10 => (Page::Tab(Tab::Player), 0, ""),
            12 => (Page::Tab(Tab::Settings), 0, ""),
            13 => (Page::Tab(Tab::Party), 0, ""),
            14 => (Page::Tab(Tab::Models), 0, ""),
            15 => (Page::Theme, 0, ""),
            16 => (Page::Colour(0), 1, ""),
            17 => (Page::Tab(Tab::Tools), 30, ""),
            18 => (Page::WorldEvents, 0, ""),
            19 | 22 => (Page::Tab(Tab::Quick), 0, ""),
            // The model preview panel (T1302): a Heartless, an unused
            // model, a body, a Keyblade.
            23 => (Page::Tab(Tab::Enemies), 12, ""),
            24 => (Page::Unused, 1, ""),
            25 => (Page::Body, 3, ""),
            26 => (Page::Tab(Tab::Items), 0, "oathkeeper"),
            20 => (Page::Tab(Tab::Settings), 0, ""),
            21 => (Page::HudParts, 0, ""),
            _ => (Page::Tab(Tab::Tools), 0, ""),
        };
        self.go_to(page, cursor);
        self.search = search.into();
        // Round 3's looks: a window of its own (19), a see-through window
        // with its right-click menu (20), HUD parts hidden (21), the window
        // past the picture's left edge (22).
        let fresh = Prefs::default();
        self.prefs.opacity = fresh.opacity;
        self.prefs.rect = fresh.rect;
        self.hud_hidden = 0;
        match n {
            19 => {
                if self.children.is_empty() {
                    self.open_child(Page::WorldEvents);
                    let mut opened = std::mem::take(&mut self.opened);
                    self.children.append(&mut opened);
                }
            }
            20 => {
                self.prefs.opacity = 35;
                let r = self.prefs.rect;
                self.context = Some(Context::new(
                    Vec2::new(r[0] + 120., r[1] + 90.),
                    Action::Pref(PrefRow::Opacity),
                    &[
                        ("Use", Command::Use),
                        ("Less", Command::Less),
                        ("More", Command::More),
                        ("This page in its own window", Command::Undock),
                    ],
                ));
            }
            21 => self.hud_hidden = hud_part::COMMANDS | hud_part::MINIMAP | hud_part::GAUGES,
            22 => {
                let w = self.prefs.rect[2] - self.prefs.rect[0];
                let x = window::left() - 100.;
                self.prefs.rect = [x, 40., x + w, 380.];
            }
            _ => {}
        }
        if n != 19 {
            self.children.clear();
        }
    }

    /// Opens page number `n` of the outfit tour: Change Body, its list
    /// further down, a search and Crown.
    pub fn show_outfit_page(&mut self, n: usize) {
        self.open = true;
        let (page, cursor, search) = match n {
            0 => (Page::Body, 0, ""),
            1 => (Page::Body, 40, ""),
            2 => (Page::Body, 0, "roxas"),
            _ => (Page::Crown, 2, ""),
        };
        self.go_to(page, cursor);
        self.search = search.into();
    }

    /// The tools left on that change how Sora plays, shown at the top of
    /// the screen while the menu is closed (Noclip takes his attacks, the
    /// free camera all his input).
    pub fn markers(&self) -> String {
        let mut on = Vec::new();
        if player::debug_config::on(&player::debug_config::NOCLIP) {
            on.push("Noclip on: no attacks");
        }
        if self.free_camera.on {
            on.push("Free camera on: Sora stands");
        }
        if self.frozen {
            on.push("Time frozen");
        }
        if spawns_stopped() {
            on.push("Enemy spawns stopped");
        }
        on.join("    ")
    }

    /// Whether the menu is on screen (open, or still closing).
    pub fn visible(&self) -> bool {
        self.view.visible()
    }

    /// The menu takes the keyboard and the pad: the game takes no press.
    pub fn takes_input(&self) -> bool {
        self.open && self.focused || self.free_camera.on && self.open && !self.focused
    }

    /// Settings' Move while the menu is open: with the menu holding the
    /// keys and the pad, Sora still takes the sticks (WASD among the keys)
    /// and the camera the right stick; no button reaches the game.
    pub fn sora_moves(&self) -> bool {
        self.open && self.focused && self.prefs.move_while_open && !self.free_camera.on
    }

    /// Whether typed letters go to the search line (`searching`).
    fn search_open(&self) -> bool {
        // (The window with the keys: the menu or one of its own.)
        let keyed = self.children.iter().find(|c| Some(c.id) == self.keys_to);
        let (searching, page, number) = match keyed {
            Some(c) => c.pane.typing(),
            None => (self.searching, self.page, self.number.is_some()),
        };
        !self.prefs.move_while_open || searching || number || matches!(page, Page::Colour(_))
    }

    /// Whether the menu uses `key` while it has the keys: the game never
    /// sees it then.
    pub fn takes_key(&self, key: KeyCode) -> bool {
        use KeyCode::*;
        let letters = self.search_open();
        matches!(
            key,
            ArrowUp
                | ArrowDown
                | ArrowLeft
                | ArrowRight
                | Enter
                | NumpadEnter
                | Escape
                | Backspace
                | Tab
                | Delete
                | PageUp
                | PageDown
                | Home
                | End
                | F2
                | F3
                | ControlLeft
                | ControlRight
                | Slash
        ) || letters
            && matches!(
                key,
                KeyA | KeyB
                    | KeyC
                    | KeyD
                    | KeyE
                    | KeyF
                    | KeyG
                    | KeyH
                    | KeyI
                    | KeyJ
                    | KeyK
                    | KeyL
                    | KeyM
                    | KeyN
                    | KeyO
                    | KeyP
                    | KeyQ
                    | KeyR
                    | KeyS
                    | KeyT
                    | KeyU
                    | KeyV
                    | KeyW
                    | KeyX
                    | KeyY
                    | KeyZ
                    | Space
            )
    }

    /// `key` goes to the open window's search line (or its number, or its
    /// text) now, so no code mod reads it either: a letter there is no mod's
    /// shortcut.
    pub fn types(&self, key: KeyCode) -> bool {
        self.open && self.focused && self.search_open() && self.takes_key(key)
    }

    /// The free camera flies: Sora takes no press (the keys move it).
    pub fn holds_sora(&self) -> bool {
        self.takes_input() || self.free_camera.on
    }

    /// The mouse is over the window (or dragging it): no camera turn, no
    /// click for the game.
    pub fn takes_mouse(&self) -> bool {
        self.visible() && (self.hover != Hit::Outside || self.press.is_some())
            || self.children_take_mouse()
            || self.free_camera.on
    }

    /// The field stands still for the menu: open, with Settings' Pause
    /// game while open on (always in an unattended run, whose captured
    /// pages wait for it), but not during the outfit tour.
    pub fn holds_field(&self, game: &Game) -> bool {
        self.open
            && (self.prefs.pause_game || game.unattended.autoplay.is_some())
            && game.outfit_tour.is_none()
    }

    /// Opens `page` with the cursor on row `cursor` and no search.
    fn go_to(&mut self, page: Page, cursor: usize) {
        if page.tab() != self.page.tab() {
            self.tab_at = place(&Tab::ALL, page.tab()) as f32;
        }
        self.page = page;
        self.cursor = cursor;
        self.cursor_at = cursor as f32;
        self.top = 0;
        self.search.clear();
        self.searching = false;
        self.context = None;
    }

    /// `go_to`, with the page sliding in from below (`from` 1, deeper or
    /// the next tab) or above (-1, back or the previous tab).
    fn slide_to(&mut self, page: Page, cursor: usize, from: f32) {
        self.go_to(page, cursor);
        self.slide = 1.;
        self.slide_from = from;
    }

    /// The window's place: filled, or where it was left; a minimized
    /// window is its title chip.
    fn target_rect(&self) -> [f32; 4] {
        let r = if self.prefs.maximized {
            window::filled()
        } else {
            self.prefs.rect
        };
        if self.minimized {
            let l = Layout::new(r, self.scale(), true, false, 0);
            l.title
        } else {
            r
        }
    }

    fn scale(&self) -> f32 {
        f32::from(self.prefs.scale) / 100.
    }

    /// Advances the motion by `dt` seconds.
    fn animate(&mut self, dt: f32) {
        let (target, seconds) = if self.open && !self.closing {
            (1., OPEN_SECONDS)
        } else {
            (0., CLOSE_SECONDS)
        };
        self.appear = toward(self.appear, target, dt / seconds);
        self.slide = (self.slide - dt / SLIDE_SECONDS).max(0.);
        let k = 1. - (-dt / FOLLOW_SECONDS).exp();
        // A jump of more than a page (wrapping round) is not travelled.
        let cursor = self.cursor as f32;
        self.cursor_at = if (cursor - self.cursor_at).abs() > self.layout.rows as f32 {
            cursor
        } else {
            follow(self.cursor_at, cursor, k)
        };
        self.tab_at = follow(self.tab_at, place(&Tab::ALL, self.page.tab()) as f32, k);
        // The window follows its target, except under a drag (at once).
        let target = self.target_rect();
        self.shown = if matches!(self.press, Some(Press::Move { .. } | Press::Resize { .. })) {
            target
        } else {
            window::follow_rect(self.shown, target, 1. - (-dt / RECT_SECONDS).exp())
        };
        self.dt = dt;
        let out = f32::from(u8::from(self.panel.wanted));
        self.panel.slide = toward(self.panel.slide, out, dt / PANEL_SECONDS);
        self.scroll_shift = follow(self.scroll_shift, 0., 1. - (-dt / SCROLL_SECONDS).exp());
        let motion = self.prefs.colour_motion;
        let glow = |at: f32, on: bool| {
            if motion {
                toward(at, f32::from(u8::from(on)), dt / GLOW_SECONDS)
            } else {
                f32::from(u8::from(on))
            }
        };
        for (k, g) in self.tab_glow.iter_mut().enumerate() {
            *g = glow(*g, self.hover == Hit::Tab(k));
        }
        for (b, g) in [Button::Minimize, Button::Maximize, Button::Close]
            .into_iter()
            .zip(&mut self.button_glow)
        {
            *g = glow(*g, self.hover == Hit::Button(b));
        }
        let row = match self.hover {
            Hit::Row(i, _) => Some(i),
            _ => None,
        };
        for (i, g) in self.row_glow.iter_mut().enumerate() {
            *g = glow(*g, row == Some(i));
        }
        if let Some((_, f)) = self.flash.as_mut() {
            *f -= dt / FLASH_SECONDS;
        }
        if self.flash.is_some_and(|(_, f)| f <= 0.) || !motion {
            self.flash = None;
        }
    }

    /// The motion all the windows share: the cursor's pulse, the theme.
    fn animate_shared(&mut self, dt: f32) {
        let motion = self.prefs.colour_motion;
        self.pulse = (self.pulse + dt / PULSE_SECONDS).fract();
        self.palette = if motion {
            self.palette
                .toward(&self.prefs.theme, 1. - (-dt / THEME_SECONDS).exp())
        } else {
            self.prefs.theme
        };
    }

    /// The motion at rest (unattended runs capture still pages).
    fn settle_motion(&mut self) {
        self.appear = if self.open { 1. } else { 0. };
        self.slide = 0.;
        self.cursor_at = self.cursor as f32;
        self.tab_at = place(&Tab::ALL, self.page.tab()) as f32;
        self.shown = self.target_rect();
        self.palette = self.prefs.theme;
        self.scroll_shift = 0.;
        self.flash = None;
        self.knobs_of = None;
        self.panel.slide = f32::from(u8::from(self.panel.wanted));
    }

    /// Whether `action` is on the Quick page.
    fn pinned(&self, action: Action) -> bool {
        let key = action.key();
        self.prefs.pins.contains(&key)
    }

    /// Pins or unpins `action`; returns the notice.
    fn toggle_pin(&mut self, action: Action) -> Option<String> {
        if !action.pinnable() {
            return Some("This row can't go on the Quick page".into());
        }
        let key = action.key();
        let notice = if let Some(i) = self.prefs.pins.iter().position(|k| *k == key) {
            self.prefs.pins.remove(i);
            "Taken off the Quick page"
        } else {
            self.prefs.pins.push(key);
            "Pinned to the Quick page"
        };
        self.save_prefs();
        Some(notice.into())
    }

    /// Moves pin `from` to place `to` on the Quick page.
    fn move_pin(&mut self, from: usize, to: usize) {
        if from < self.prefs.pins.len() && from != to {
            let pin = self.prefs.pins.remove(from);
            let to = to.min(self.prefs.pins.len());
            self.prefs.pins.insert(to, pin);
            self.save_prefs();
        }
    }

    /// Keeps the page, its cursor and its first shown row in the settings
    /// (the nearest page a setting can name, for pages it cannot).
    fn remember_place(&mut self) {
        if !self.prefs.open_last {
            return;
        }
        let mut page = self.page;
        let (mut cursor, mut top) = (self.cursor, self.top);
        while Page::from_key(&format!("{page:?}")).is_none() {
            let Some(up) = page.parent() else { break };
            page = up;
            (cursor, top) = (0, 0);
        }
        self.prefs.page = format!("{page:?}");
        self.prefs.cursor = cursor;
        self.prefs.top = top;
        self.save_prefs();
    }

    /// Opens on the page the settings kept (`remember_place`).
    fn restore_place(&mut self) {
        if !self.prefs.open_last {
            return;
        }
        if let Some(page) = Page::from_key(&self.prefs.page) {
            self.go_to(page, self.prefs.cursor);
            self.top = self.prefs.top;
            self.tab_at = place(&Tab::ALL, page.tab()) as f32;
        }
    }

    /// The options the next spawn takes.
    fn spawn_rules(&self) -> super::enemy_battle::SpawnRules {
        super::enemy_battle::SpawnRules {
            endless_hp: self.prefs.spawn_endless_hp,
            harmless: self.prefs.spawn_harmless,
        }
    }

    /// Where the model picture shows this frame, and the model in it: in
    /// the topmost window's panel that is out, its window grown and not
    /// minimized, and no window or right-click menu drawn after it over the
    /// picture.
    pub fn preview_place(&self, gallery: &enemy_gallery::EnemyGallery) -> Option<preview::Place> {
        let views: Vec<&View> = self.views().filter(|v| v.visible()).collect();
        let at = views.iter().rposition(|v| v.preview.is_some())?;
        let v = views[at];
        let p = v.preview.as_ref()?;
        let pic = p.panel.picture;
        if v.layout.minimized || v.appear < 0.99 || v.content < 0.99 {
            return None;
        }
        let meets = |r: [f32; 4]| r[0] < pic[2] && r[2] > pic[0] && r[1] < pic[3] && r[3] > pic[1];
        if v.context.as_ref().is_some_and(|c| meets(c.rect)) {
            return None;
        }
        if views[at + 1..]
            .iter()
            .any(|w| meets(w.layout.frame()) || w.context.as_ref().is_some_and(|c| meets(c.rect)))
        {
            return None;
        }
        let entry = match p.subject {
            preview::Subject::Catalog(i) => Some(gallery.catalog.entries.get(i)?.clone()),
            _ => None,
        };
        Some(preview::Place {
            subject: p.subject,
            entry,
            picture: pic,
            clip: p.panel.clip,
            alpha: p.alpha,
        })
    }

    fn save_prefs(&self) {
        // (While a window of its own is handled the place fields are its;
        // the save waits until the menu's are back.)
        if self.child_at.is_some() {
            self.save_later.store(true, Relaxed);
        } else if self.prefs_loaded {
            self.prefs.save();
        }
    }
}

/// `at` moved toward `target` by at most `step`.
fn toward(at: f32, target: f32, step: f32) -> f32 {
    if at < target {
        (at + step).min(target)
    } else {
        (at - step).max(target)
    }
}

/// `at` moved the fraction `k` of the way to `target`; close enough lands.
fn follow(at: f32, target: f32, k: f32) -> f32 {
    let next = at + (target - at) * k;
    if (target - next).abs() < 0.01 {
        target
    } else {
        next
    }
}

/// Colour motion: a glow's fade, a used row's flash, the cursor's pulse,
/// the theme's cross-fade and the list's eased scroll.
const GLOW_SECONDS: f32 = 0.12;
const FLASH_SECONDS: f32 = 0.35;
const PULSE_SECONDS: f32 = 1.6;
const THEME_SECONDS: f32 = 0.06;
const SCROLL_SECONDS: f32 = 0.04;
const KNOB_SECONDS: f32 = 0.1;

/// Fast at first, gentle at the end.
fn ease(t: f32) -> f32 {
    1. - (1. - t.clamp(0., 1.)).powi(3)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Dir {
    Up,
    Down,
    Left,
    Right,
}

#[derive(Default)]
struct Input {
    toggle: bool,
    /// F2.
    help: bool,
    confirm: bool,
    back: bool,
    /// Backspace alone (it also counts as `back`).
    erase: bool,
    /// Tabs to move this frame: Tab or RB forward, Shift+Tab or LB back.
    tab: i32,
    /// This frame's arrow step (a press or a repeat).
    step: Option<Dir>,
    ctrl: bool,
    /// The pad's Select / View: the keyboard and pad go to the game or back.
    swap_focus: bool,
}

fn text(s: &str) -> Vec<u8> {
    // `encode_text` leaves these out; the system font has them
    // (message_text's international table).
    s.split_inclusive(|c| "()[]<>;".contains(c))
        .flat_map(|part| {
            let (head, last) = match part.char_indices().last() {
                Some((i, c)) if "()[]<>;".contains(c) => (&part[..i], Some(c)),
                _ => (part, None),
            };
            let mut bytes = pause_menu::encode_text(head);
            bytes.extend(last.map(|c| match c {
                '(' => 0x5a,
                ')' => 0x5b,
                '[' => 0x62,
                ']' => 0x63,
                '<' => 0x64,
                '>' => 0x65,
                _ => 0x51,
            }));
            bytes
        })
        .collect()
}

/// The system font's codes back into lower case ASCII, for searching.
fn plain(bytes: &[u8]) -> String {
    static TABLE: OnceLock<[char; 256]> = OnceLock::new();
    let table = TABLE.get_or_init(|| {
        let mut table = ['\u{fffd}'; 256];
        for c in (0x20u8..0x7f).map(char::from) {
            let code = text(&c.to_string())[0] as usize;
            // Characters the font lacks encode as a space.
            if (code != 0x01 || c == ' ') && table[code] == '\u{fffd}' {
                table[code] = c.to_ascii_lowercase();
            }
        }
        table
    });
    bytes.iter().map(|&b| table[b as usize]).collect()
}

/// Whether typing `c` adds to the search (letters the menu font can show).
fn searchable_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || "-.:/'!?%, ".contains(c)
}

fn read_input(
    keys: &ButtonInput<KeyCode>,
    pads: &Query<(&Gamepad, Option<&Name>)>,
    held: &mut Option<(Dir, u32)>,
    ticks: u64,
) -> Input {
    let pad_pressed = |b: GamepadButton| pads.iter().any(|(p, _)| p.pressed(b));
    let pad_just = |b: GamepadButton| pads.iter().any(|(p, _)| p.just_pressed(b));
    let sticks = pad_pressed(GamepadButton::LeftThumb)
        && pad_pressed(GamepadButton::RightThumb)
        && (pad_just(GamepadButton::LeftThumb) || pad_just(GamepadButton::RightThumb));
    let shift = keys.pressed(KeyCode::ShiftLeft) || keys.pressed(KeyCode::ShiftRight);
    let ctrl = keys.pressed(KeyCode::ControlLeft) || keys.pressed(KeyCode::ControlRight);
    let tab = if pad_just(GamepadButton::RightTrigger) {
        1
    } else if pad_just(GamepadButton::LeftTrigger) {
        -1
    } else if keys.just_pressed(KeyCode::Tab) {
        if shift { -1 } else { 1 }
    } else {
        0
    };
    let mut input = Input {
        toggle: keys.just_pressed(KeyCode::F3) || sticks,
        help: keys.just_pressed(KeyCode::F2),
        confirm: keys.just_pressed(KeyCode::Enter)
            || keys.just_pressed(KeyCode::NumpadEnter)
            || pad_just(GamepadButton::South),
        back: keys.just_pressed(KeyCode::Escape)
            || keys.just_pressed(KeyCode::Backspace)
            || pad_just(GamepadButton::East),
        erase: keys.just_pressed(KeyCode::Backspace),
        tab,
        step: None,
        ctrl,
        swap_focus: pad_just(GamepadButton::Select),
    };
    let down = |d: Dir| {
        let (key, button) = match d {
            Dir::Up => (KeyCode::ArrowUp, GamepadButton::DPadUp),
            Dir::Down => (KeyCode::ArrowDown, GamepadButton::DPadDown),
            Dir::Left => (KeyCode::ArrowLeft, GamepadButton::DPadLeft),
            Dir::Right => (KeyCode::ArrowRight, GamepadButton::DPadRight),
        };
        keys.pressed(key) || pad_pressed(button)
    };
    let current = [Dir::Up, Dir::Down, Dir::Left, Dir::Right]
        .into_iter()
        .find(|&d| down(d));
    *held = match (current, *held) {
        (Some(d), Some((h, held_for))) if d == h => {
            // One repeat when any of this frame's ticks reaches a repeat
            // point (several ticks in one slow frame still step once).
            let repeats = (held_for + 1..=held_for + ticks.max(1) as u32)
                .any(|t| t >= REPEAT_DELAY && (t - REPEAT_DELAY).is_multiple_of(REPEAT_EVERY));
            if repeats {
                input.step = Some(d);
            }
            Some((d, held_for + ticks.max(1) as u32))
        }
        (Some(d), _) => {
            input.step = Some(d);
            Some((d, 0))
        }
        (None, _) => None,
    };
    input
}

/// The items the Items page lists: the item table's named rows (or, with
/// no camp, the stock's ids).
fn item_list(camp: Option<&CampRes>, game: &Game) -> Vec<(u16, Vec<u8>)> {
    if let Some(c) = camp {
        return c
            .source
            .items
            .table
            .iter()
            .filter(|r| matches!(r.kind, 0..=17 | 20) || ELEMENT_ITEMS.contains(&r.id))
            .filter(|r| r.name.iter().any(|&b| b >= 0x20))
            .map(|r| (r.id, r.name.clone()))
            .collect();
    }
    game.items
        .as_ref()
        .map(|it| {
            it.stock
                .keys()
                .map(|&id| (id, text(&format!("Item {id}"))))
                .collect()
        })
        .unwrap_or_default()
}

fn stock_of(game: &Game, camp: Option<&CampRes>, id: u16) -> u8 {
    game.items
        .as_ref()
        .map(|it| &it.stock)
        .or(camp.map(|c| &c.stock))
        .and_then(|s| s.get(&id))
        .copied()
        .unwrap_or(0)
}

fn cap_of(id: u16) -> u8 {
    if ELEMENT_ITEMS.contains(&id) {
        MAX_SPELL
    } else {
        MAX_STOCK
    }
}

/// Sets a stock count in the battle items and the camp (the camp shows the
/// battle's stock while one exists), and a spell's level.
fn set_stock(game: &mut Game, mut camp: Option<&mut CampRes>, id: u16, count: u8) {
    let count = count.min(cap_of(id));
    let set = |stock: &mut std::collections::BTreeMap<u16, u8>| {
        if count == 0 {
            stock.remove(&id);
        } else {
            stock.insert(id, count);
        }
    };
    if let Some(items) = game.items.as_mut() {
        set(&mut items.stock);
    }
    if let Some(camp) = camp.as_deref_mut() {
        set(&mut camp.stock);
    }
    if let Some(element) = ELEMENT_ITEMS.iter().position(|&e| e == id)
        && let Some(magic) = game.magic.as_mut()
    {
        magic.levels[element] = count;
        // FUN_1403f2290: the shortcut slots follow the new tier.
        game.sora_record.shortcuts = magic.current_shortcuts(game.sora_record.shortcuts);
        if let Some(camp) = camp {
            camp.shortcuts = game.sora_record.shortcuts;
        }
    }
}

/// Sets spell `magic_type` to `level` (0 takes it away): its element item's
/// count, which FUN_1403c5dc0 picks the cast record by.
pub fn set_spell_tier(game: &mut Game, camp: Option<&mut CampRes>, magic_type: u8, level: u8) {
    if let Some(&id) = ELEMENT_ITEMS.get(magic_type as usize) {
        set_stock(game, camp, id, level.min(MAX_SPELL));
    }
}

/// [Test aid] `KH2RW_SPELL_TIERS=<fire>,<blizzard>,<thunder>,<cure>,<magnet>,<reflect>`:
/// an unattended run starts with these tiers, set as the Magic page sets
/// them.
pub fn tour_spell_tiers(game: &mut Game) {
    if game.unattended.autoplay.is_none() {
        return;
    }
    let Ok(tiers) = std::env::var("KH2RW_SPELL_TIERS") else {
        return;
    };
    for (t, level) in tiers.split(',').enumerate().take(ELEMENT_ITEMS.len()) {
        if let Ok(level) = level.trim().parse() {
            set_spell_tier(game, None, t as u8, level);
        }
    }
}

/// The next bonus level Sora has a row in and has not taken.
fn next_bonus(game: &Game) -> Option<u8> {
    let battle = game.enemy.as_ref()?;
    let bonus_table = &game.drive.as_ref()?.src.growth.bons;
    let count = u32::from_le_bytes(bonus_table.get(4..8)?.try_into().ok()?) as usize;
    (0..count)
        .filter_map(|k| bonus_table.get(8 + k * 16..8 + k * 16 + 16))
        .filter(|record| record[1] == 1 && !battle.bonus_taken.contains(&record[0]))
        .map(|record| record[0])
        .min()
}

fn on_off(on: bool) -> &'static str {
    if on { "On" } else { "Off" }
}

/// The model a row views, spawns, wears or holds, for the preview panel
/// (T1302): enemies, spawned ones, objentry objects, unused models, bodies
/// and outfits, Keyblades.
fn model_subject(action: Action, ctx: &pages::Ctx) -> Option<preview::Subject> {
    use preview::Subject;
    Some(match action {
        Action::Spawn(i) => Subject::Catalog(i),
        Action::SelectActor(id) => {
            Subject::Catalog(ctx.gallery.actors.iter().find(|a| a.id == id)?.entry)
        }
        Action::SpawnObject(i) | Action::Capture(i) | Action::Friend(_, i) => Subject::Record(i),
        Action::Outfit(Some(id)) => Subject::Object(id),
        Action::Outfit(None) => Subject::Model("P_EX100"),
        Action::Unused(i) => Subject::Model(unused::MODELS.get(usize::from(i))?.0),
        Action::Item(id) => Subject::Model(preview::keyblade_model(&ctx.gallery.source, id)?),
        _ => return None,
    })
}

/// `rows`, narrowed to the ones containing the typed search (section
/// headings go while a search is typed).
fn listed(menu: &DebugMenu, ctx: &pages::Ctx) -> Vec<Row> {
    let mut list = pages::rows(menu.page, menu, ctx);
    if menu.page.searchable() && !menu.search.trim().is_empty() {
        list.retain(|row| {
            let words = format!(
                "{} {} {}",
                plain(&row.label),
                plain(&row.value),
                row.detail.to_ascii_lowercase()
            );
            row.selectable()
                && menu
                    .search
                    .split_whitespace()
                    .all(|word| words.contains(word))
        });
    }
    list
}

/// The nearest row the cursor can rest on: `cursor` itself, the next one
/// down, or failing that the next one up.
fn settle(list: &[Row], cursor: usize) -> usize {
    let cursor = cursor.min(list.len().saturating_sub(1));
    (cursor..list.len())
        .chain((0..cursor).rev())
        .find(|&i| list[i].selectable())
        .unwrap_or(cursor)
}

/// The row `by` selectable rows along from `cursor`, wrapping round.
fn step_cursor(list: &[Row], cursor: usize, by: i32) -> usize {
    let n = list.len() as i32;
    let mut at = cursor as i32;
    for _ in 0..n {
        at = (at + by.signum()).rem_euclid(n);
        if list[at as usize].selectable() {
            return at as usize;
        }
    }
    cursor
}

/// Whether row action `action` leads to `page` (the cursor lands on it
/// when Back returns from `page`).
fn leads_to(action: Action, page: Page, selected: Option<u64>) -> bool {
    match (action, page) {
        (Action::SelectActor(id), Page::Preview(_)) => Some(id) == selected,
        (Action::Page(Page::Preview(_)), Page::Preview(_)) => true,
        (Action::Page(to), page) => to == page,
        _ => false,
    }
}

/// What a newly shown page needs: World reads the world's saved start, and
/// the current world's rooms open on the current room.
fn arrive(menu: &mut DebugMenu, area: Option<&AreaRes>) {
    let Some(area) = area else { return };
    match menu.page {
        Page::Tab(Tab::World) => {
            let code = data::worlds::code_or_zz(area.current.world);
            menu.saved = crate::launcher::saved_start(&crate::launcher::data_dir(), code);
        }
        Page::Rooms(world) if world == area.current.world && menu.cursor == 0 => {
            let rooms = area.source.rooms(world);
            menu.cursor = rooms
                .iter()
                .position(|&room| room == area.current.area)
                .unwrap_or(0);
            menu.cursor_at = menu.cursor as f32;
        }
        _ => {}
    }
}

/// Spawns `count` of catalog entry `entry` in a ring in front of Sora,
/// fighting where they can.
fn spawn_fighters(
    gallery: &mut enemy_gallery::EnemyGallery,
    game: &Game,
    entry: usize,
    count: u16,
    rules: super::enemy_battle::SpawnRules,
) -> usize {
    let room = enemy_gallery::MAX_ACTORS.saturating_sub(gallery.actors.len());
    let n = usize::from(count).min(room);
    let from = Vec3::from_array(game.sora.player.position);
    let yaw = game.sora.player.yaw;
    let centre = from + Quat::from_rotation_y(yaw) * Vec3::new(0., 0., 350.);
    let radius = if n <= 1 {
        0.
    } else {
        60. * n as f32 / std::f32::consts::PI
    };
    for k in 0..n {
        let angle = k as f32 / n.max(1) as f32 * std::f32::consts::TAU;
        let at = centre + Vec3::new(angle.sin() * radius, 0., angle.cos() * radius);
        gallery.queue_fighter(entry, at, yaw + std::f32::consts::PI, rules);
    }
    n
}

/// The most one spawn asks for (the game holds `MAX_ACTORS` at once).
const MAX_SPAWN: u16 = 999;

/// The line after a spawn of `count` that placed `n` (`what` names it).
fn spawn_notice(n: usize, count: u16, what: &str) -> String {
    if n == 0 {
        format!(
            "No room for more: all {} places are taken, remove some first",
            enemy_gallery::MAX_ACTORS
        )
    } else if n < usize::from(count) {
        format!("Only {n} fit: spawning {n} {what}")
    } else if what == "again" {
        format!("Spawning {n} again")
    } else {
        format!("Spawning {n} x {what}")
    }
}

/// A typed number given to its row (`Action::takes_number`); returns the
/// notice.
fn set_number(
    menu: &mut DebugMenu,
    game: &mut Game,
    gallery: &enemy_gallery::EnemyGallery,
    action: Action,
    n: u64,
) -> Option<String> {
    match action {
        Action::SpawnCount => {
            let free = enemy_gallery::MAX_ACTORS.saturating_sub(gallery.actors.len());
            let set = n.clamp(1, u64::from(MAX_SPAWN)) as u16;
            menu.spawn_count = set;
            Some(if usize::from(set) > free {
                format!(
                    "Each spawn asks for {set}; only {free} fit now ({} of {} places taken)",
                    gallery.actors.len(),
                    enemy_gallery::MAX_ACTORS
                )
            } else {
                format!("Each spawn places {set}")
            })
        }
        Action::Pref(PrefRow::Opacity) => {
            menu.prefs.opacity = n.min(100) as u8;
            menu.save_prefs();
            Some(format!("Opacity {}%", menu.prefs.opacity))
        }
        Action::Munny => {
            let rt = game.enemy.as_mut()?;
            rt.munny = n.min(u64::from(enemy::world::MUNNY_CAP)) as u32;
            Some(format!("Munny {}", rt.munny))
        }
        _ => None,
    }
}

/// Runs a row's action; returns a line for the description bar.
#[allow(clippy::too_many_arguments)]
fn act(
    action: Action,
    step: i32,
    menu: &mut DebugMenu,
    game: &mut Game,
    area: Option<&mut AreaRes>,
    mut camp: Option<&mut CampRes>,
    hud: Option<&mut Hud>,
    gallery: &mut enemy_gallery::EnemyGallery,
) -> Option<String> {
    if !matches!(action, Action::Info | Action::Section | Action::Page(_)) {
        menu.flash = Some((action, 1.));
    }
    match action {
        Action::Info | Action::Section => None,
        Action::ToggleScan => {
            let enabled = !game.sora.player.abilities.has(enemy_target::SCAN_BIT);
            Some(match enemy_target::set_scan(game, camp, enabled) {
                Ok(()) => format!("Enemy HP bars {}", if enabled { "on" } else { "off" }),
                Err(e) => e,
            })
        }
        Action::EnableBattle => {
            gallery.queue_battle();
            Some("Loading its AI and combat".into())
        }
        Action::DefeatSummoned => {
            gallery.defeat_selected();
            None
        }
        Action::RespawnSummoned => {
            gallery.respawn_selected();
            None
        }
        Action::Page(page) => {
            if page == Page::Tuning && menu.tuning.is_none() {
                menu.tuning = Some(tuning::Snapshot::take(game, gallery));
            }
            if menu.opens_as_window(page) && menu.child_root != Some(page) {
                menu.open_child(page);
                return None;
            }
            menu.slide_to(page, 0, 1.);
            arrive(menu, area.as_deref());
            None
        }
        Action::SaveStart => {
            let area = area?;
            let code = data::worlds::code_or_zz(area.current.world);
            let (room, entrance) = (area.current.area, area.current.state.entrance);
            match crate::launcher::save_start(code, room, entrance) {
                Ok(_) => {
                    menu.saved = Some((room, entrance));
                    Some(format!("{code}{room:02} is this world's start"))
                }
                Err(e) => Some(format!("Start not saved: {e}")),
            }
        }
        Action::ReloadRoom => {
            let area = area?;
            if area.transition.is_some() || area.pending.is_some() {
                return None;
            }
            let c = &area.current;
            let target = (c.world, c.area, c.state.entrance);
            warp_to(area, target);
            menu.frozen = false;
            Some("Loading the room again".into())
        }
        Action::Restore => {
            if game.enemy.is_some() {
                let vitals = &mut game.sora.vitals;
                vitals.hp = vitals.target.max_hp;
                vitals.ko_ticks = 0;
            } else if let Some(hud) = hud {
                hud.stats.hp = hud.stats.max_hp;
            }
            let mp = &mut game.sora.player.mp;
            (mp.cur, mp.remaining, mp.total) = (mp.max, 0., 0.);
            game.sora.player.mp_charging = false;
            // In a form the gauge is the form's timer; leave it running.
            if game.drive.as_ref().is_none_or(|d| !d.active) {
                game.sora.player.drive.refill();
            }
            Some("HP, MP and Drive restored".into())
        }
        Action::RestoreParty => {
            let mut n = 0;
            for m in &mut game.party {
                if m.stored || m.away {
                    continue;
                }
                super::party_room::heal_member(m, m.max_hp);
                m.hp = m.max_hp;
                m.mp.cur = m.mp.max;
                n += 1;
            }
            Some(format!("{n} party members restored"))
        }
        Action::KnockOut => {
            // Sora's HP reaches 0: the DEAD motion and the game over.
            let Game {
                sora, clips, enemy, ..
            } = game;
            enemy.as_ref()?;
            sora.vitals.hp = 0;
            sora.player.die(clips);
            None
        }
        Action::PuzzlePieces => {
            // The rooms have no piece objects yet (FUN_14041ac80).
            let camp = camp.as_deref_mut()?;
            let pieces = &camp.journal_source.as_ref()?.pieces;
            let all: Vec<(u8, u8)> = pieces.iter().map(|p| (p.puzzle, p.piece)).collect();
            camp.puzzles.owned.extend(all);
            Some(format!("{} pieces owned", camp.puzzles.owned.len()))
        }
        Action::UnlockAll => {
            let g = unlock_all::grant(game, camp.as_deref_mut());
            Some(format!(
                "Added {} Sora abilities, {} party abilities, {} form levels, {} items",
                g.sora, g.members, g.forms, g.items
            ))
        }
        Action::LevelUp => {
            let tick = game.tick;
            let Game {
                enemy, sora, log, ..
            } = game;
            let battle = enemy.as_mut()?;
            let next = battle.sora_levels.get(sora.vitals.level as usize - 1)?.exp;
            let need = next.saturating_sub(battle.exp_total).max(1);
            prize_room::grant_exp(battle, &mut sora.vitals, need, log, tick);
            Some(format!("Level {}", sora.vitals.level))
        }
        Action::BonusLevel => {
            // A battle's bonus level (FUN_1403edca0): the next one Sora has
            // a row in.
            let id = next_bonus(game)?;
            let bonus_table = game.drive.as_ref()?.src.growth.bons.clone();
            let Game { enemy, sora, .. } = game;
            super::level_growth::apply_bonus(enemy.as_mut()?, sora, &bonus_table, id).ok()?;
            Some(status::bonus_title(id))
        }
        Action::Bonus(id) => {
            let bonus_table = game.drive.as_ref()?.src.growth.bons.clone();
            let Game { enemy, sora, .. } = game;
            let new =
                super::level_growth::apply_bonus(enemy.as_mut()?, sora, &bonus_table, id).ok()?;
            Some(if new {
                status::bonus_title(id)
            } else {
                "Already taken".into()
            })
        }
        Action::Capture(index) => {
            let record = objects::records(&gallery.source)
                .get(usize::from(index))?
                .clone();
            bodies::capture(game, &record)
        }
        Action::Friend(character, index) => {
            let record = objects::records(&gallery.source)
                .get(usize::from(index))?
                .clone();
            Some(bodies::befriend(game, character, &record))
        }
        Action::ToggleInvincible => {
            let c = &mut game.unattended.cheats;
            c.invincible = !c.invincible;
            Some(format!(
                "Invincible {}",
                on_off(c.invincible).to_lowercase()
            ))
        }
        Action::ToggleInfiniteMp => {
            let c = &mut game.unattended.cheats;
            c.infinite_mp = !c.infinite_mp;
            Some(format!(
                "Infinite MP {}",
                on_off(c.infinite_mp).to_lowercase()
            ))
        }
        Action::ToggleFreeze => {
            let c = &mut game.unattended.cheats;
            c.enemy_frozen = !c.enemy_frozen;
            Some(format!(
                "Enemies frozen {}",
                on_off(c.enemy_frozen).to_lowercase()
            ))
        }
        Action::DefeatAll => {
            let mut n = gallery.defeat_all();
            if let Some(b) = game.enemy.as_mut()
                && b.enemy.alive()
            {
                b.enemy.defeat();
                n += 1;
            }
            Some(format!("{n} enemies defeated"))
        }
        Action::ReviveAll => {
            game.battle_rules.battle_won = false;
            gallery.respawn_all();
            if let Some(b) = game.enemy.as_mut() {
                b.enemy.respawn();
            }
            Some("Defeated enemies stand again".into())
        }
        Action::FillItems => {
            for (id, _) in item_list(camp.as_deref(), game) {
                set_stock(game, camp.as_deref_mut(), id, cap_of(id));
            }
            // Empty battle slots take their item back.
            if let Some(items) = game.items.as_mut() {
                for (slot, &auto) in items.slots.iter_mut().zip(&items.originals) {
                    if *slot == 0 {
                        *slot = auto;
                    }
                }
            }
            Some("Every item filled".into())
        }
        Action::Item(id) => {
            let count = stock_of(game, camp.as_deref(), id) as i32 + step;
            set_stock(game, camp, id, count.clamp(0, cap_of(id) as i32) as u8);
            None
        }
        // The tier is the element item's count (FUN_1403c5dc0 picks the
        // record by it), so the stock, the camp and the cast all follow.
        Action::Spell(t) => {
            let level = game.magic.as_ref()?.levels.get(t as usize)?;
            let level = (i32::from(*level) + step).clamp(0, i32::from(MAX_SPELL)) as u8;
            set_spell_tier(game, camp, t, level);
            None
        }
        Action::Form(form) => {
            let drive = game.drive.as_ref()?;
            let (active, changing) = (drive.active, drive.change.is_some());
            if changing {
                return None;
            }
            if form == 0 {
                if active {
                    drive_room::start_change(game, 0);
                }
                return None;
            }
            if active {
                return Some("Revert first".into());
            }
            // A full gauge gives the form its full time.
            game.sora.player.drive.refill();
            drive_room::start_change(game, form);
            None
        }
        Action::Growth(family) => {
            game.sora_record.ability_source.inventory.change_growth(
                &mut game.sora_record.ability_slots,
                family,
                step,
            )?;
            if let Some(camp) = camp {
                camp.ability_slots
                    .clone_from(&game.sora_record.ability_slots);
            }
            drive_room::rebuild_abilities(game, None);
            Some("Growth level changed. Equip it in Abilities".into())
        }
        Action::Outfit(chosen) => {
            let outfit = chosen.and_then(|id| {
                let d = game.drive.as_ref()?;
                d.src.outfits.iter().find(|o| o.object_id == id).cloned()
            });
            match outfit {
                Some(outfit) => outfit::wear(game, &outfit),
                None => drive_room::set_outfit(game, None),
            }
            Some("Loading the body".into())
        }
        Action::Crown(level) => {
            game.unattended.cheats.crown = level;
            None
        }
        Action::Spawn(entry) => {
            let count = menu.spawn_count;
            if ask_big_spawn(menu, gallery, action, count) {
                return None;
            }
            // A new fight: a won mission's command lock ends.
            game.battle_rules.battle_won = false;
            let n = spawn_fighters(gallery, game, entry, count, menu.spawn_rules());
            menu.last_spawn = Some((entry, count));
            let name = gallery
                .catalog
                .entries
                .get(entry)
                .map(|e| readable(&pages::entry_name(e)))
                .unwrap_or_default();
            Some(spawn_notice(n, count, &name))
        }
        Action::SpawnAgain => {
            let (entry, count) = menu.last_spawn?;
            if ask_big_spawn(menu, gallery, action, count) {
                return None;
            }
            game.battle_rules.battle_won = false;
            let n = spawn_fighters(gallery, game, entry, count, menu.spawn_rules());
            Some(spawn_notice(n, count, "again"))
        }
        Action::SpawnEndlessHp | Action::SpawnHarmless => {
            let (name, on) = if action == Action::SpawnEndlessHp {
                menu.prefs.spawn_endless_hp = !menu.prefs.spawn_endless_hp;
                ("Infinite health", menu.prefs.spawn_endless_hp)
            } else {
                menu.prefs.spawn_harmless = !menu.prefs.spawn_harmless;
                ("Doesn't attack back", menu.prefs.spawn_harmless)
            };
            menu.save_prefs();
            Some(format!(
                "{name} {} for the next spawns",
                on_off(on).to_lowercase()
            ))
        }
        Action::SelectActor(id) => {
            gallery.select(id);
            menu.slide_to(Page::Preview(PreviewTab::Playback), 0, 1.);
            None
        }
        Action::PlayMotion(index) => {
            gallery.queue_motion(index);
            None
        }
        Action::PlayPause => {
            gallery.toggle_paused();
            None
        }
        Action::StepFrame(forward) => {
            gallery.step_frame(forward);
            None
        }
        Action::GoToFrame => {
            gallery.scrub(step as f32);
            None
        }
        Action::JumpToPercent(percent) => {
            gallery.go_to_fraction(f32::from(percent) / 100.);
            None
        }
        Action::Replay => {
            gallery.restart();
            None
        }
        Action::ToggleLoop => {
            gallery.toggle_loop();
            None
        }
        Action::PlaybackSpeed => {
            gallery.change_speed(step);
            None
        }
        Action::ToggleRootMotion => {
            gallery.toggle_root();
            None
        }
        Action::ToggleSkeleton => {
            let overlays = &mut gallery.overlays;
            overlays.skeleton = !overlays.skeleton;
            // A hidden model needs the skeleton to show anything.
            overlays.hide_model &= overlays.skeleton;
            None
        }
        Action::ToggleHideModel => {
            let overlays = &mut gallery.overlays;
            overlays.hide_model = !overlays.hide_model;
            overlays.skeleton |= overlays.hide_model;
            None
        }
        Action::ToggleCollisionOverlay => {
            game.unattended.show_collision = !game.unattended.show_collision;
            None
        }
        Action::TogglePerfOverlay => {
            game.unattended.perf_overlay = !game.unattended.perf_overlay;
            None
        }
        Action::ToggleHideHud => {
            menu.hide_hud = !menu.hide_hud;
            None
        }
        Action::HideHudPart(bit) => {
            menu.hud_hidden ^= bit;
            None
        }
        Action::MaxGrowth => {
            let n = super::ability_inventory::equip_max_growth(&mut game.sora_record.ability_slots);
            if let Some(camp) = camp {
                camp.ability_slots
                    .clone_from(&game.sora_record.ability_slots);
            }
            drive_room::rebuild_abilities(game, None);
            Some(format!("{n} growth abilities at MAX and equipped"))
        }
        Action::StopSpawns => {
            let mode = (STOP_SPAWNS.load(Relaxed) as i32 + step.signum()).rem_euclid(3) as u8;
            STOP_SPAWNS.store(mode, Relaxed);
            STOP_ROOM.store(HERE.load(Relaxed), Relaxed);
            if mode == 0 {
                return Some("Enemies spawn again".into());
            }
            let n = gallery.remove_fighters();
            Some(format!(
                "Enemy spawns stopped {}; {n} removed",
                if mode == 1 {
                    "in this room"
                } else {
                    "everywhere"
                }
            ))
        }
        Action::ToggleReadout => {
            menu.readout_on = !menu.readout_on;
            if !menu.readout_on {
                menu.readout.clear();
            }
            None
        }
        Action::Extra { id, .. } => {
            let outcome = (hooks().debug_action)(game, id, step);
            if outcome.close {
                menu.open = false;
            }
            outcome.message
        }
        Action::RemoveActor => {
            gallery.remove_selected();
            menu.slide_to(Page::Actors, 0, -1.);
            None
        }
        Action::ClearActors => {
            gallery.clear();
            Some("Everything spawned is gone".into())
        }
        Action::LocalJump(..)
        | Action::MissionJump(..)
        | Action::Flag(_)
        | Action::Signal(_)
        | Action::StoryHop(_) => {
            menu.frozen = false;
            field::act(action, game, area)
        }
        Action::SpawnCount => {
            let at = i32::from(menu.spawn_count) + step.signum();
            menu.spawn_count = at.clamp(1, i32::from(MAX_SPAWN)) as u16;
            None
        }
        Action::SpawnObject(index) => {
            if ask_big_spawn(menu, gallery, action, menu.spawn_count) {
                return None;
            }
            game.battle_rules.battle_won = false;
            let record = objects::records(&gallery.source)
                .get(usize::from(index))?
                .clone();
            let model = objects::model(&record);
            unused::retry(&model);
            let entry = match objects::entry_index(gallery, &record) {
                Ok(entry) => entry,
                Err(e) => return Some(format!("{model} did not load: {e}")),
            };
            let (from, yaw) = (
                Vec3::from_array(game.sora.player.position),
                game.sora.player.yaw,
            );
            let n = objects::spawn(gallery, entry, menu.spawn_count, from, yaw);
            Some(spawn_notice(n, menu.spawn_count, &objects::label(&record)))
        }
        Action::Unused(index) => unused::use_model(index, game, gallery),
        Action::Setting(setting) => {
            setting.change(step);
            if setting == config::Setting::FreeAbility {
                drive_room::rebuild_abilities(game, None);
            }
            None
        }
        Action::ResetTools => {
            tools::reset(menu, game);
            Some("Every tool back to normal".into())
        }
        Action::GameSpeed | Action::PlayTime => {
            status::system_act(action, step, menu, game);
            None
        }
        Action::FreezeTime => {
            menu.frozen = !menu.frozen;
            None
        }
        Action::StepTime => {
            menu.step_frames += 1;
            None
        }
        Action::ToggleFreeCamera => {
            menu.free_camera.on = !menu.free_camera.on;
            menu.free_camera.pose = None;
            Some(if menu.free_camera.on {
                "Free camera: click the game, then WASD, E/Q and the mouse".into()
            } else {
                "Free camera off".into()
            })
        }
        Action::TeleportToCamera => tools::teleport(menu, game),
        Action::CameraFov => {
            menu.free_camera.fov = tools::step_of(&tools::FOVS, menu.free_camera.fov, step);
            None
        }
        Action::JumpHeight => {
            menu.jump_percent = tools::step_of(&tools::JUMPS, menu.jump_percent, step);
            None
        }
        Action::Tune(field) => {
            tuning::nudge(field, step, game, gallery);
            None
        }
        Action::ResetTuning => {
            menu.tuning.clone()?.restore(game, gallery);
            Some("Game values back to the files'".into())
        }
        Action::Warp(world, room) => {
            let area = area?;
            if area.transition.is_some() || area.pending.is_some() {
                return None;
            }
            warp_to(area, (world, room, 0));
            menu.frozen = false;
            None
        }
        Action::BossWarp(index) => {
            let area = area?;
            if area.transition.is_some() || area.pending.is_some() {
                return None;
            }
            let b = crate::sandbox::bosses().nth(index)?;
            let world = ::area::progress::world_index(b.world)?;
            warp_with(area, (world, b.area, 0), b.programs);
            menu.frozen = false;
            None
        }
        Action::Pref(p) => {
            let prefs = &mut menu.prefs;
            match p {
                PrefRow::PauseGame => prefs.pause_game = !prefs.pause_game,
                PrefRow::Opacity => {
                    prefs.opacity =
                        (i32::from(prefs.opacity) + step.signum() * 5).clamp(0, 100) as u8
                }
                PrefRow::Scale => prefs.scale = Prefs::stepped(&prefs::SCALES, prefs.scale, step),
                PrefRow::Remember => prefs.remember = !prefs.remember,
                PrefRow::OpenLast => prefs.open_last = !prefs.open_last,
                PrefRow::Sounds => prefs.sounds = !prefs.sounds,
                PrefRow::ColourMotion => prefs.colour_motion = !prefs.colour_motion,
                PrefRow::WarnSpawns => prefs.warn_spawns = !prefs.warn_spawns,
                PrefRow::MoveWhileOpen => prefs.move_while_open = !prefs.move_while_open,
            }
            menu.save_prefs();
            None
        }
        Action::ToggleHitboxes => {
            menu.views.hitboxes = !menu.views.hitboxes;
            None
        }
        Action::ToggleZones => {
            menu.views.zones = !menu.views.zones;
            None
        }
        Action::ToggleDamageNumbers => {
            menu.views.damage = !menu.views.damage;
            None
        }
        Action::ToggleEnemyHp => {
            menu.views.enemy_hp = !menu.views.enemy_hp;
            None
        }
        Action::ToggleFrameGraph => {
            menu.views.graph = !menu.views.graph;
            None
        }
        Action::Munny | Action::MaxMunny => {
            let rt = game.enemy.as_mut()?;
            rt.munny = if action == Action::MaxMunny {
                enemy::world::MUNNY_CAP
            } else {
                (i64::from(rt.munny) + i64::from(step.signum()) * 1000)
                    .clamp(0, i64::from(enemy::world::MUNNY_CAP)) as u32
            };
            None
        }
        Action::WorldEvent(_) | Action::MenuFlag(_) => field::act(action, game, area),
        Action::ThemePreset
        | Action::ThemeMode
        | Action::ColourPart(..)
        | Action::ColourHex(_)
        | Action::ThemeSave(_)
        | Action::ThemeUse(_)
        | Action::ThemeReset => {
            let said = theme_act(menu, action, step);
            menu.save_prefs();
            said
        }
        Action::ResetWindow => {
            menu.prefs.rect = window::DEFAULT_RECT;
            menu.prefs.maximized = false;
            menu.prefs.scale = 100;
            menu.prefs.opacity = Prefs::default().opacity;
            menu.minimized = false;
            menu.save_prefs();
            Some("Window back to its first place".into())
        }
        Action::DefaultPins => {
            menu.prefs.pins = prefs::DEFAULT_PINS.iter().map(|s| (*s).into()).collect();
            menu.save_prefs();
            Some("Quick page back to its first rows".into())
        }
        Action::ClearPins => {
            menu.prefs.pins.clear();
            menu.save_prefs();
            Some("Quick page emptied".into())
        }
    }
}

/// The Theme and colour pages' actions.
fn theme_act(menu: &mut DebugMenu, action: Action, step: i32) -> Option<String> {
    let prefs = &mut menu.prefs;
    match action {
        Action::ThemePreset => {
            let n = theme::PRESETS.len() as i32;
            let at = theme::PRESETS
                .iter()
                .position(|(_, p)| p.preset_name() == prefs.theme.preset_name())
                .map_or(if step < 0 { 0 } else { -1 }, |i| i as i32);
            let (name, palette) = theme::PRESETS[(at + step.signum()).rem_euclid(n) as usize];
            prefs.theme = palette;
            Some(format!("Theme: {name}"))
        }
        Action::ThemeMode => {
            let light = prefs.theme.dark();
            prefs.theme = if light { theme::LIGHT } else { theme::DARK };
            Some(if light { "Light theme" } else { "Dark theme" }.into())
        }
        Action::ColourPart(slot, part) => {
            let slot = usize::from(slot);
            let rgb = prefs.theme.get(slot);
            let mut hsv = theme::to_hsv(rgb);
            let step = step.signum() as f32;
            let next = match part {
                0 => {
                    hsv[0] = (hsv[0] + 10. * step).rem_euclid(360.);
                    theme::from_hsv(hsv)
                }
                1 | 2 => {
                    let i = usize::from(part);
                    hsv[i] = ((hsv[i] * 20.).round() / 20. + 0.05 * step).clamp(0., 1.);
                    theme::from_hsv(hsv)
                }
                _ => {
                    let mut c = rgb;
                    let i = usize::from(part - 3).min(2);
                    c[i] = ((c[i] * 255. + 8. * step).clamp(0., 255.)).round() / 255.;
                    c
                }
            };
            prefs.theme.set(slot, next);
            None
        }
        Action::ColourHex(slot) => {
            let rgb = theme::parse_hex(&menu.search)?;
            prefs.theme.set(usize::from(slot), rgb);
            menu.search.clear();
            Some(format!(
                "{} is now {}",
                theme::SLOTS[usize::from(slot).min(4)].0,
                theme::hex(rgb)
            ))
        }
        Action::ThemeSave(i) => {
            *prefs.my_themes.get_mut(usize::from(i))? = Some(prefs.theme);
            Some(format!("Kept as My theme {}", i + 1))
        }
        Action::ThemeUse(i) => {
            prefs.theme = (*prefs.my_themes.get(usize::from(i))?)?;
            Some(format!("My theme {}", i + 1))
        }
        Action::ThemeReset => {
            prefs.theme = theme::Palette::default();
            Some("Theme back to KH2 Blue".into())
        }
        _ => None,
    }
}

/// A row label's bytes as plain text (for notices).
/// The system font's codes back into text with its capitals, for a notice
/// (codes with no letter, digit or common mark, such as icons, are left
/// out).
fn readable(bytes: &[u8]) -> String {
    static TABLE: OnceLock<[Option<char>; 256]> = OnceLock::new();
    let table = TABLE.get_or_init(|| {
        let mut table = [None; 256];
        let order = ('A'..='Z')
            .chain('a'..='z')
            .chain('0'..='9')
            .chain(" -.,:'!?/&+%()".chars());
        for c in order {
            let code = text(&c.to_string())[0] as usize;
            if (code != 0x01 || c == ' ') && table[code].is_none() {
                table[code] = Some(c);
            }
        }
        table
    });
    let s: String = bytes.iter().filter_map(|&b| table[b as usize]).collect();
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn plain_name(bytes: &[u8]) -> String {
    let mut s = plain(bytes);
    if let Some(first) = s.get(..1) {
        s = first.to_uppercase() + &s[1..];
    }
    s.replace('\u{fffd}', "")
}

/// [Test aid] `KH2RW_DEBUG_WARP_PAGE=<tick>[:<world>]`: from that tick an
/// unattended run shows the menu's World tab, or with a world (its number,
/// its code or a made world's own name) that world's rooms, for a capture
/// of what the menu lists. True while it shows.
fn warp_page_aid(tick: u64, menu: &mut DebugMenu) -> bool {
    static AID: std::sync::OnceLock<Option<(u64, Option<u8>)>> = std::sync::OnceLock::new();
    let Some((at, world)) = *AID.get_or_init(|| {
        let v = visual::env::var("KH2RW_DEBUG_WARP_PAGE").map(str::to_owned)?;
        let mut parts = v.splitn(2, ':').map(str::trim);
        let at = parts.next()?.parse().ok()?;
        let world = parts
            .next()
            .and_then(|w| w.parse().ok().or_else(|| data::worlds::index(w)));
        Some((at, world))
    }) else {
        return false;
    };
    if tick < at {
        return false;
    }
    menu.open = true;
    if tick == at {
        match world {
            Some(w) => menu.go_to(Page::Rooms(w), 0),
            None => menu.go_to(Page::Tab(Tab::World), 0),
        }
    }
    true
}

/// [Test aid] `KH2RW_DEBUG_MENU_PAGE=<tick>:<page>[,<tick>:<page>..]`: from
/// the first tick an unattended run shows the menu, at each tick tour page
/// `<page>` (`show_tour_page`), with the field running, for captures of
/// the window.
fn menu_page_aid(tick: u64, menu: &mut DebugMenu) -> bool {
    static AID: std::sync::OnceLock<Vec<(u64, usize)>> = std::sync::OnceLock::new();
    let aid = AID.get_or_init(|| {
        let Some(v) = visual::env::var("KH2RW_DEBUG_MENU_PAGE") else {
            return Vec::new();
        };
        v.split(',')
            .filter_map(|entry| {
                let (at, page) = entry.split_once(':')?;
                Some((at.trim().parse().ok()?, page.trim().parse().ok()?))
            })
            .collect()
    });
    let Some(first) = aid.iter().map(|&(at, _)| at).min() else {
        return false;
    };
    if tick < first {
        return false;
    }
    if let Some(&(_, page)) = aid
        .iter()
        .filter(|&&(at, _)| at <= tick)
        .max_by_key(|&&(at, _)| at)
        && (aid.iter().any(|&(at, _)| at == tick) || !menu.open)
    {
        menu.show_tour_page(page);
        menu.focused = true;
    }
    true
}

/// Test aids for unattended runs: `KH2RW_DEBUG_VIEWS` turns views on
/// (`hitboxes,zones,damage,hp,graph` or `all`), `KH2RW_DEBUG_MENU_THEME`
/// picks a theme preset by name (the settings file is never read there).
fn unattended_look(menu: &mut DebugMenu) {
    static LOOK: OnceLock<(overlay::Views, Option<theme::Palette>)> = OnceLock::new();
    let (views, palette) = *LOOK.get_or_init(|| {
        let mut v = overlay::Views::default();
        if let Some(list) = visual::env::var("KH2RW_DEBUG_VIEWS") {
            for word in list.split(',').map(str::trim) {
                let all = word == "all";
                v.hitboxes |= all || word == "hitboxes";
                v.zones |= all || word == "zones";
                v.damage |= all || word == "damage";
                v.enemy_hp |= all || word == "hp";
                v.graph |= all || word == "graph";
            }
        }
        let palette = visual::env::var("KH2RW_DEBUG_MENU_THEME").and_then(|name| {
            theme::PRESETS
                .iter()
                .find(|(n, _)| n.eq_ignore_ascii_case(name.trim()))
                .map(|(_, p)| *p)
        });
        (v, palette)
    });
    if views.any() {
        menu.views = views;
    }
    if let Some(p) = palette {
        menu.prefs.theme = p;
        menu.palette = p;
    }
}

/// Starts the fade to `target`, a room with its entrance.
pub fn warp_to(area: &mut AreaRes, target: (u8, u8, u8)) {
    warp_with(area, target, [-1; 3]);
}

/// `warp_to` with a jump by program id's programs (-1 keeps the area's).
pub fn warp_with(area: &mut AreaRes, target: (u8, u8, u8), programs: [i16; 3]) {
    area.transition = Some(Transition {
        stage: Stage::Closing,
        iris: None,
        fade: Fade::default(),
        target,
        arrival: None,
        job: start_area_job_with(&area.source, target, programs),
    });
}

/// The row to start on when a page opens: on the preview, the motion now
/// playing.
fn tab_row(page: Page, menu: &DebugMenu, ctx: &pages::Ctx) -> usize {
    let list = pages::rows(page, menu, ctx);
    let playing = ctx.gallery.selected_actor().and_then(|a| a.motion_choice);
    let at = match (page, playing) {
        (Page::Preview(_), Some(choice)) => list
            .iter()
            .position(|row| row.action == Action::PlayMotion(choice))
            .unwrap_or(0),
        _ => 0,
    };
    settle(&list, at)
}

/// Plays se000 menu sounds through the mixer, as the camp does.
fn play_sounds(sounds: &[u32], audio: Option<&mut Audio>, game: &mut Game) {
    let Some(audio) = audio else { return };
    for &n in sounds {
        game.event(
            serde_json::json!({"event":"sound","tick":game.tick,"id":n,"cause":"debug_menu"}),
        );
        let Audio { output, banks, .. } = &mut *audio;
        if let (Some(output), Ok(Some(r))) = (output.as_ref(), banks.request(n))
            && let Ok(mut mixer) = output.mixer.lock()
        {
            for layer in r.layers {
                mixer.play(layer, n, r.volume, 1.);
            }
        }
    }
}

/// `tick`'s system parameters.
#[derive(SystemParam)]
pub struct TickParams<'w, 's> {
    keys: ResMut<'w, ButtonInput<KeyCode>>,
    mouse: Res<'w, ButtonInput<MouseButton>>,
    motion: Res<'w, AccumulatedMouseMotion>,
    wheel: Res<'w, AccumulatedMouseScroll>,
    windows: Query<'w, 's, (Entity, &'static Window), With<PrimaryWindow>>,
    commands: Commands<'w, 's>,
    key_events: MessageReader<'w, 's, KeyboardInput>,
    text_box: Option<Res<'w, crate::mods::text_box::TextBox>>,
    time: Res<'w, Time>,
    real: Res<'w, Time<Real>>,
    clock: Res<'w, TickClock>,
    pads: Query<'w, 's, (&'static Gamepad, Option<&'static Name>)>,
    menu: ResMut<'w, DebugMenu>,
    game: ResMut<'w, Game>,
    area: Option<ResMut<'w, AreaRes>>,
    camp: Option<ResMut<'w, CampRes>>,
    hud: Option<ResMut<'w, Hud>>,
    audio: Option<ResMut<'w, Audio>>,
    gallery: ResMut<'w, enemy_gallery::EnemyGallery>,
    gallery_notice: Local<'s, String>,
    virt: ResMut<'w, Time<Virtual>>,
    fixed: ResMut<'w, Time<Fixed>>,
    diagnostics: Option<Res<'w, bevy::diagnostic::DiagnosticsStore>>,
    /// The game speed last given to `Time<Virtual>`, and whether the menu
    /// paused it.
    speed_set: Local<'s, Option<usize>>,
    paused_by_menu: Local<'s, bool>,
    preview: preview::Params<'w, 's>,
}

/// What a frame of input asks the menu to do.
#[derive(Default)]
struct Asks {
    run: Option<(Action, i32)>,
    sounds: Vec<u32>,
    /// Back one page (or close on a tab).
    back: bool,
    /// Open this tab.
    tab: Option<Tab>,
    tab_step: i32,
    pin: Option<Action>,
    /// A typed number for a row (`set_number`).
    number: Option<(Action, u64)>,
}

/// Opens, drives and closes the menu (Update, so presses are not missed
/// between fixed ticks).
pub fn tick(params: TickParams) {
    let TickParams {
        mut keys,
        mouse,
        motion,
        wheel,
        windows,
        mut commands,
        mut key_events,
        text_box,
        time,
        real,
        clock,
        pads,
        mut menu,
        mut game,
        mut area,
        mut camp,
        mut hud,
        mut audio,
        mut gallery,
        mut gallery_notice,
        mut virt,
        mut fixed,
        diagnostics,
        mut speed_set,
        mut paused_by_menu,
        preview: mut preview_params,
    } = params;
    // (What is typed into a mod's text box is not this window's.)
    let taken = text_box.is_some_and(|t| t.keyboard().is_some());
    let typed: Vec<char> = key_events
        .read()
        .filter(|event| event.state == ButtonState::Pressed && !taken)
        .filter_map(|event| match &event.logical_key {
            Key::Character(characters) => Some(characters.chars().collect::<Vec<_>>()),
            Key::Space => Some(vec![' ']),
            _ => None,
        })
        .flatten()
        .collect();
    if *gallery_notice != gallery.status {
        *gallery_notice = gallery.status.clone();
        eprintln!("Enemy preview: {}", gallery.status);
        game.event(
            serde_json::json!({"event":"enemy_preview_status","message":gallery.status,
            "actors":gallery.actors.len(),"selected":gallery.selected}),
        );
        if let Some(h) = hud.as_deref_mut() {
            h.updated = true;
        }
    }
    // What the last outfit came to, once its kit has loaded or failed.
    if let Some(result) = game.drive.as_mut().and_then(|d| d.outfit_result.take()) {
        eprintln!("Debug menu: {result}");
        menu.notice = Some((result, NOTICE_FRAMES));
    }
    if game.outfit_tour.is_some()
        && let Some(page) = outfit::tour(&mut game, area.as_deref_mut())
    {
        menu.show_outfit_page(page);
    }
    // The Enemies window's model preview, from the last frame's views.
    {
        let pointer = windows
            .single()
            .ok()
            .and_then(|(_, w)| Some(window::pointer(w.cursor_position()?, w.size())));
        let place = menu.preview_place(&gallery);
        preview::update(
            &mut menu.preview,
            place,
            &gallery,
            &mut preview_params,
            &mouse,
            pointer,
            real.delta_secs().min(0.1),
        );
    }
    // The views over the field, every frame whether or not the menu is
    // open.
    if game.unattended.autoplay.is_some() {
        unattended_look(&mut menu);
    }
    let marks = overlay::build(
        menu.views,
        &mut menu.overlay,
        area.as_deref(),
        &gallery,
        real.delta_secs().min(0.25),
    );
    if marks != menu.marks || !marks.is_empty() {
        menu.marks = marks;
        if let Some(h) = hud.as_deref_mut() {
            h.updated = true;
        }
    }
    if game.unattended.autoplay.is_some() {
        world_player_tour::tick(&mut game, area.as_deref_mut());
        if game.tours.enemy {
            enemy_tour::show_page(game.unattended.captures_taken, &mut menu, &mut gallery);
        }
        let warp_page = warp_page_aid(game.tick, &mut menu);
        let menu_page = menu_page_aid(game.tick, &mut menu);
        if (game.tours.enemy || game.outfit_tour.is_some() || warp_page || menu_page)
            && (menu.open || menu.view != View::default())
        {
            menu.settle_motion();
            let ctx = pages::Ctx {
                game: &game,
                area: area.as_deref(),
                camp: camp.as_deref(),
                gallery: &gallery,
            };
            menu.view = build_view(&mut menu, &ctx);
            let menu = &mut *menu;
            menu.main_place = menu.prefs.rect;
            let mut children = std::mem::take(&mut menu.children);
            for i in 0..children.len() {
                menu.with_child(&mut children, i, |menu, _| {
                    menu.settle_motion();
                    menu.view = build_view(menu, &ctx);
                });
            }
            menu.children = children;
            if let Some(h) = hud.as_deref_mut() {
                h.updated = true;
            }
        }
        // (The page aids show the page without the menu's pause: the run's
        // ticks, and its captures, go on.)
        if warp_page || menu_page {
            menu.open = false;
        }
        return;
    }
    let menu = &mut *menu;
    if !menu.prefs_loaded {
        menu.prefs = Prefs::load();
        menu.prefs_loaded = true;
        menu.shown = menu.target_rect();
        menu.restore_place();
    }
    // The tools' every-frame effects: Infinite Drive, Infinite MP, jump
    // height, game speed, frozen time, the readout and the free camera.
    tools::each_frame(menu, &mut game, area.as_deref(), hud.as_deref_mut());
    if let Some(a) = area.as_deref() {
        HERE.store(
            u16::from(a.current.world) << 8 | u16::from(a.current.area),
            Relaxed,
        );
    }
    if *speed_set != Some(menu.game_speed) {
        if menu.game_speed != status::NORMAL_SPEED || speed_set.is_some() {
            virt.set_relative_speed(status::SPEEDS[menu.game_speed]);
        }
        *speed_set = Some(menu.game_speed);
    }
    // Frozen time pauses the virtual clock the field's fixed ticks follow;
    // a step puts one tick's time into the fixed clock.
    if menu.frozen != *paused_by_menu {
        if menu.frozen {
            virt.pause();
        } else {
            virt.unpause();
        }
        *paused_by_menu = menu.frozen;
    }
    if menu.frozen && menu.step_frames > 0 {
        let step = fixed.timestep();
        fixed.accumulate_overstep(step);
        menu.step_frames -= 1;
    }
    if menu.open {
        menu.memory = diagnostics.as_deref().and_then(|d| {
            d.get(&bevy::diagnostic::DiagnosticPath::const_new(
                "process/mem_usage",
            ))?
            .value()
        });
    }
    let input = read_input(&keys, &pads, &mut menu.held, clock.ticks_this_frame());
    let was_open = menu.open;
    let mut asks = Asks::default();
    // What the menu's own windows get of the mouse (`panes.rs`).
    let mut children_input = None;
    // The free camera flies on the keys while the game has them.
    if menu.free_camera.on && !(menu.open && menu.focused) {
        let over = menu.visible() && menu.hover != Hit::Outside;
        tools::fly(
            &mut menu.free_camera,
            &keys,
            if over { Vec2::ZERO } else { motion.delta },
            real.delta_secs().min(0.1),
        );
    }
    // Esc backs out of the menu; the room must not also take it as exit.
    if was_open && menu.focused {
        keys.clear_just_pressed(KeyCode::Escape);
    }
    let blocked = camp.as_ref().is_some_and(|c| c.menu_up()) || game.talking;
    // A code mod may lock the debug menu (host API 1.6 `debug_menu_allow`):
    // a multiplayer host keeps it to whom they gave it. An open one shuts.
    let locked = !code_mods::session::debug_menu_allowed();
    if locked && menu.open {
        menu.open = false;
        asks.sounds.push(SOUND_CLOSE);
    }
    if !menu.open {
        if (input.toggle || input.help) && !blocked && !locked {
            menu.open = true;
            menu.focused = true;
            menu.minimized = false;
            // Where it was left, with its title bar on the screen (a
            // smaller game window than last time pulls it back in).
            menu.prefs.rect = window::moved(menu.prefs.rect, Vec2::ZERO);
            asks.sounds.push(SOUND_OPEN);
            if input.help {
                menu.go_to(Page::Tab(Tab::Help), 0);
            } else if !menu.prefs.open_last {
                menu.go_to(Page::Tab(Tab::Quick), 0);
            }
            arrive(menu, area.as_deref());
        }
    } else if input.toggle {
        menu.open = false;
        asks.sounds.push(SOUND_CLOSE);
    } else {
        if input.swap_focus {
            menu.focused = !menu.focused;
        }
        let ctx = pages::Ctx {
            game: &game,
            area: area.as_deref(),
            camp: camp.as_deref(),
            gallery: &gallery,
        };
        // The mouse first: it can move focus, and a press on the window is
        // the window's.
        let cursor = windows
            .single()
            .ok()
            .and_then(|(_, w)| Some(window::pointer(w.cursor_position()?, w.size())));
        let scroll = match wheel.unit {
            MouseScrollUnit::Line => wheel.delta.y,
            MouseScrollUnit::Pixel => wheel.delta.y / 40.,
        };
        // A window of the menu's own under the mouse takes it.
        let owner = menu.mouse_owner(cursor);
        mouse_input(
            menu,
            &ctx,
            cursor.filter(|_| owner.is_none()),
            &mouse,
            scroll,
            real.elapsed_secs_f64(),
            &mut asks,
        );
        let pressed =
            mouse.just_pressed(MouseButton::Left) || mouse.just_pressed(MouseButton::Right);
        if owner.is_none() && pressed && menu.hover != Hit::Outside {
            menu.keys_to = None;
        }
        if menu.focused && menu.open && menu.keys_to.is_none() {
            keyboard_input(menu, &ctx, &input, &keys, &typed, &mut asks);
        }
        children_input = Some((owner, cursor, scroll, pressed));
    }
    // What the input asked for.
    if menu.open {
        apply_asks(
            menu,
            asks,
            &mut game,
            area.as_deref_mut(),
            camp.as_deref_mut(),
            hud.as_deref_mut(),
            &mut gallery,
            audio.as_deref_mut(),
        );
    } else if !asks.sounds.is_empty() && menu.prefs.sounds {
        play_sounds(&asks.sounds, audio.as_deref_mut(), &mut game);
    }
    // The menu's windows of their own, each with its pane in the menu's
    // fields: the mouse if it is theirs, the keys if they have them, then
    // what that asked for.
    if let Some((owner, cursor, scroll, pressed)) = children_input
        && menu.open
    {
        menu.main_place = menu.prefs.rect;
        let mut children = std::mem::take(&mut menu.children);
        for i in 0..children.len() {
            let id = children[i].id;
            menu.with_child(&mut children, i, |menu, arrived| {
                if !*arrived {
                    *arrived = true;
                    arrive(menu, area.as_deref());
                }
                let mut asks = Asks::default();
                {
                    let ctx = pages::Ctx {
                        game: &game,
                        area: area.as_deref(),
                        camp: camp.as_deref(),
                        gallery: &gallery,
                    };
                    let mine = owner == Some(id);
                    mouse_input(
                        menu,
                        &ctx,
                        cursor.filter(|_| mine),
                        &mouse,
                        scroll,
                        real.elapsed_secs_f64(),
                        &mut asks,
                    );
                    if mine && pressed && menu.hover != Hit::Outside {
                        menu.focused = true;
                        menu.keys_to = Some(id);
                        menu.raise = Some(id);
                    }
                    if menu.focused && menu.keys_to == Some(id) && !menu.closing {
                        keyboard_input(menu, &ctx, &input, &keys, &typed, &mut asks);
                    }
                }
                // No tabs in a window of its own (the inspector keeps its
                // own).
                asks.tab = None;
                if !matches!(menu.page, Page::Preview(_)) {
                    asks.tab_step = 0;
                }
                apply_asks(
                    menu,
                    asks,
                    &mut game,
                    area.as_deref_mut(),
                    camp.as_deref_mut(),
                    hud.as_deref_mut(),
                    &mut gallery,
                    audio.as_deref_mut(),
                );
            });
        }
        // A window that closed gives the keys back to the menu.
        if menu
            .keys_to
            .is_some_and(|k| children.iter().any(|c| c.id == k && c.pane.closing))
        {
            menu.keys_to = None;
        }
        children.append(&mut menu.opened);
        if let Some(id) = menu.raise.take()
            && let Some(at) = children.iter().position(|c| c.id == id)
        {
            let c = children.remove(at);
            children.push(c);
        }
        menu.children = children;
        if let Some(page) = menu.dock.take() {
            menu.focused = true;
            menu.keys_to = None;
            menu.slide_to(page, 0, 1.);
            arrive(menu, area.as_deref());
        }
        if menu.save_later.swap(false, Relaxed) {
            menu.keep_child_places();
            menu.save_prefs();
        }
    }
    // (A window opened from the menu itself.)
    if !menu.opened.is_empty() {
        let mut opened = std::mem::take(&mut menu.opened);
        menu.children.append(&mut opened);
    }
    if !menu.open {
        menu.press = None;
        menu.context = None;
        menu.hover = Hit::Outside;
        menu.number = None;
        for c in &mut menu.children {
            c.pane.press_off();
        }
    }
    // Closing keeps the page and the place in its list for the next
    // opening, also after a restart.
    if was_open && !menu.open {
        menu.remember_place();
    }
    // The mouse's look over the window's edges and title.
    let icon = match (menu.visible(), menu.press, menu.hover) {
        (false, ..) => None,
        (_, Some(Press::Move { .. }), _) => Some(SystemCursorIcon::Move),
        (_, Some(Press::Resize { edges, .. }), _) | (_, None, Hit::Edge(edges)) => {
            Some(edge_icon(edges))
        }
        _ => None,
    };
    if icon != menu.cursor_icon
        && let Ok((entity, _)) = windows.single()
    {
        commands
            .entity(entity)
            .insert(CursorIcon::from(icon.unwrap_or_default()));
        menu.cursor_icon = icon;
    }
    // The preview keeps playing behind its own tabs while the field is
    // held (otherwise the field's own clock moves it).
    if menu.open && matches!(menu.page, Page::Preview(_)) && menu.holds_field(&game) {
        enemy_gallery::advance(&mut gallery, time.delta_secs() * TICKS_PER_SECOND);
    }
    if let Some((_, frames)) = menu.notice.as_mut() {
        // Counted in frames of real time, so the notice lasts while frozen.
        *frames = frames.saturating_sub(clock.ticks_this_frame().max(1) as u32);
        if *frames == 0 {
            menu.notice = None;
        }
    }
    if !was_open && !menu.open && !menu.view.visible() {
        return;
    }
    let dt = real.delta_secs().min(0.1);
    menu.animate(dt);
    menu.animate_shared(dt);
    let ctx = pages::Ctx {
        game: &game,
        area: area.as_deref(),
        camp: camp.as_deref(),
        gallery: &gallery,
    };
    let view = build_view(menu, &ctx);
    let mut changed = view != menu.view;
    if changed {
        menu.view = view;
    }
    // The windows of its own: their motion and pictures; a closed one
    // leaves once it has faded, its place kept.
    if !menu.children.is_empty() {
        menu.main_place = menu.prefs.rect;
        let mut children = std::mem::take(&mut menu.children);
        for i in 0..children.len() {
            menu.with_child(&mut children, i, |menu, _| {
                menu.animate(dt);
                let view = build_view(menu, &ctx);
                if view != menu.view {
                    menu.view = view;
                    changed = true;
                }
            });
        }
        let before = children.len();
        menu.children = children;
        if menu.children.iter().any(|c| c.pane.gone()) {
            menu.keep_child_places();
            menu.children.retain(|c| !c.pane.gone());
        }
        if menu.children.len() != before {
            changed = true;
            menu.save_prefs();
        }
    }
    if changed && let Some(h) = hud.as_deref_mut() {
        h.updated = true;
    }
}

fn edge_icon(edges: u8) -> SystemCursorIcon {
    use window::{EDGE_BOTTOM, EDGE_LEFT, EDGE_RIGHT, EDGE_TOP};
    let h = edges & (EDGE_LEFT | EDGE_RIGHT) != 0;
    let v = edges & (EDGE_TOP | EDGE_BOTTOM) != 0;
    match (h, v) {
        (true, true) => {
            let main = edges == EDGE_LEFT | EDGE_TOP || edges == EDGE_RIGHT | EDGE_BOTTOM;
            if main {
                SystemCursorIcon::NwseResize
            } else {
                SystemCursorIcon::NeswResize
            }
        }
        (true, false) => SystemCursorIcon::EwResize,
        _ => SystemCursorIcon::NsResize,
    }
}

/// The context menu's box and its item height.
fn context_rect(c: &Context, layout: &Layout) -> ([f32; 4], f32) {
    let h = layout.row_h;
    // Wide enough for its longest line (the font's letters average about
    // 0.62 of the text size), with room either side.
    let longest = c.items.iter().map(|(s, _)| s.len()).max().unwrap_or(0);
    let w = (longest as f32 * layout.text * 0.62 + 20. * layout.s).max(112. * layout.s);
    let tall = h * c.items.len() as f32 + 4.;
    let x = c.at.x.min(window::right() - w).max(window::left());
    let y = c.at.y.min(window::BOTTOM - tall).max(window::TOP);
    ([x, y, x + w, y + tall], h)
}

/// Asks before a spawn of `count`, when Settings' Warn before big spawns
/// is on and it is more than `BIG_SPAWN` or more than the free places.
/// True when the popup went up (the spawn waits for Yes).
fn ask_big_spawn(
    menu: &mut DebugMenu,
    gallery: &enemy_gallery::EnemyGallery,
    action: Action,
    count: u16,
) -> bool {
    let free = enemy_gallery::MAX_ACTORS.saturating_sub(gallery.actors.len());
    if std::mem::take(&mut menu.confirmed)
        || !menu.prefs.warn_spawns
        || (usize::from(count) <= BIG_SPAWN && usize::from(count) <= free)
    {
        return false;
    }
    let l = menu.layout;
    let at = Vec2::new(
        (l.rect[0] + l.rect[2]) / 2. - 110. * l.s,
        (l.rect[1] + l.rect[3]) / 2. - 30. * l.s,
    );
    let mut c = Context::new(
        at,
        action,
        &[
            ("This many enemies may slow the game", Command::Note),
            ("or not all fit. Continue?", Command::Note),
        ],
    );
    c.items.push((
        format!("Yes, spawn {count} ({free} fit now)"),
        Command::Confirm,
    ));
    c.items.push(("No".into(), Command::Cancel));
    c.hover = Some(2);
    menu.context = Some(c);
    true
}

/// More than this many in one spawn asks first (`ask_big_spawn`).
const BIG_SPAWN: usize = 50;

/// The mouse: hover, presses on the window's parts, drags, the wheel.
fn mouse_input(
    menu: &mut DebugMenu,
    ctx: &pages::Ctx,
    cursor: Option<Vec2>,
    mouse: &ButtonInput<MouseButton>,
    scroll: f32,
    now: f64,
    asks: &mut Asks,
) {
    menu.pointer = cursor;
    let Some(p) = cursor else {
        menu.hover = Hit::Outside;
        return;
    };
    let layout = menu.layout;
    // The right-click menu takes every press while it is up.
    if let Some(c) = menu.context.as_mut() {
        let (r, h) = context_rect(c, &layout);
        let over = window::inside(r, p)
            .then(|| ((p.y - r[1] - 2.) / h).floor() as usize)
            .filter(|&i| c.choosable(i));
        // (The keys' choice stays while the mouse is off the popup.)
        if over.is_some() || window::inside(r, p) {
            c.hover = over;
        }
        let pressed =
            mouse.just_pressed(MouseButton::Left) || mouse.just_pressed(MouseButton::Right);
        if pressed {
            let chosen = c.hover.map(|i| (c.action, c.items[i].1));
            menu.context = None;
            if let Some((action, command)) = chosen {
                run_command(menu, ctx, action, command, asks);
            }
        }
        menu.hover = Hit::Inside;
        return;
    }
    let tabs = if menu.child_at.is_some() {
        0
    } else {
        Tab::ALL.len()
    };
    let lines: Vec<(bool, bool)> = menu
        .shown_rows
        .iter()
        .map(|a| (a.adjustable(), a.pinnable()))
        .collect();
    menu.hover = layout.hit(p, tabs, &lines, menu.prefs.maximized);
    let left = mouse.just_pressed(MouseButton::Left);
    let right = mouse.just_pressed(MouseButton::Right);
    // A press outside the window gives the keyboard back to the game; one
    // on it takes the keyboard.
    if (left || right) && menu.press.is_none() {
        menu.focused = menu.hover != Hit::Outside || menu.view.over_panel(p);
    }
    // The wheel scrolls the list under the mouse.
    if scroll != 0. && menu.hover != Hit::Outside && !layout.minimized {
        let list = listed(menu, ctx);
        let rows = layout.rows;
        let most = list.len().saturating_sub(rows);
        let by = (-scroll * WHEEL_ROWS).round() as i32;
        menu.top = (menu.top as i32 + by).clamp(0, most as i32) as usize;
        // The cursor stays among the shown rows.
        if menu.cursor < menu.top {
            menu.cursor = settle(&list, menu.top);
        } else if menu.cursor >= menu.top + rows {
            menu.cursor = settle(&list, menu.top + rows - 1);
        }
        menu.press = menu.press.or(Some(Press::Scroll));
    }
    if left {
        let double = menu
            .last_click
            .is_some_and(|(t, h)| h == menu.hover && now - t < DOUBLE_CLICK);
        menu.last_click = Some((now, menu.hover));
        match menu.hover {
            Hit::Button(b) => menu.press = Some(Press::Button(b)),
            Hit::Title if double => {
                if menu.minimized {
                    menu.minimized = false;
                } else {
                    menu.prefs.maximized = !menu.prefs.maximized;
                    menu.save_prefs();
                }
                menu.last_click = None;
            }
            Hit::Title if menu.minimized => {
                menu.press = Some(Press::Move {
                    from: p,
                    rect: menu.prefs.rect,
                })
            }
            Hit::Title => {
                // A filled window taken by its title comes back to its own
                // size under the mouse.
                if menu.prefs.maximized {
                    let r = menu.prefs.rect;
                    let w = r[2] - r[0];
                    let x = p.x - w / 2.;
                    menu.prefs.rect =
                        window::clamp_rect([x, p.y - 8., x + w, p.y - 8. + r[3] - r[1]]);
                    menu.prefs.maximized = false;
                }
                menu.press = Some(Press::Move {
                    from: p,
                    rect: menu.prefs.rect,
                });
            }
            Hit::Edge(edges) => {
                menu.press = Some(Press::Resize {
                    edges,
                    from: p,
                    rect: menu.prefs.rect,
                })
            }
            Hit::Tab(k) => asks.tab = Tab::ALL.get(k).copied(),
            Hit::Row(i, part) => {
                let index = menu.top + i;
                if part == RowPart::Star {
                    if let Some(&a) = menu.shown_rows.get(i) {
                        asks.pin = Some(a);
                    }
                } else {
                    menu.press = Some(Press::Row {
                        index,
                        from: p,
                        part,
                    });
                    let list = listed(menu, ctx);
                    if list.get(index).is_some_and(Row::selectable) && menu.cursor != index {
                        menu.cursor = index;
                    }
                }
            }
            Hit::Search => {
                menu.search.clear();
                menu.searching = true;
                menu.cursor = 0;
                menu.top = 0;
            }
            Hit::Inside | Hit::Outside => {}
        }
    }
    if right && let Hit::Row(i, _) = menu.hover {
        let index = menu.top + i;
        let list = listed(menu, ctx);
        if let Some(row) = list.get(index).filter(|r| r.selectable()) {
            menu.cursor = index;
            let mut items = vec![("Use", Command::Use)];
            if row.action.adjustable() {
                items.push(("Less", Command::Less));
                items.push(("More", Command::More));
            }
            if row.action.pinnable() {
                if menu.pinned(row.action) {
                    items.push(("Unpin from Quick", Command::Unpin));
                } else {
                    items.push(("Pin to Quick", Command::Pin));
                }
            }
            if menu.page == Page::Tab(Tab::Quick) {
                items.push(("Move up", Command::Up));
                items.push(("Move down", Command::Down));
            }
            // Where a page opens: here, or in a window of its own.
            if let Action::Page(to) = row.action {
                if menu.opens_as_window(to) {
                    items.push(("Open here instead", Command::OpenHere));
                } else {
                    items.push(("Open in its own window", Command::OpenWindow));
                }
            }
            if menu.child_at.is_some() {
                items.push(("Dock back into the menu", Command::Dock));
            } else if menu.page != Page::Tab(Tab::Quick) {
                items.push(("This page in its own window", Command::Undock));
            }
            menu.context = Some(Context::new(p, row.action, &items));
        }
    }
    // A held press: moving and resizing follow the mouse, a Quick row
    // drags to a new place.
    if mouse.pressed(MouseButton::Left) {
        match menu.press {
            Some(Press::Move { from, rect }) => {
                menu.prefs.rect = window::moved(rect, p - from);
            }
            Some(Press::Resize { edges, from, rect }) => {
                menu.prefs.rect = window::resized(rect, edges, p - from);
            }
            Some(Press::Row { index, from, .. })
                if menu.page == Page::Tab(Tab::Quick) && (p.y - from.y).abs() > DRAG_START =>
            {
                menu.press = Some(Press::Drag { index, to: index });
            }
            Some(Press::Drag { index, .. }) => {
                let at = ((p.y - layout.list[1]) / layout.row_h).floor().max(0.) as usize;
                let to = (menu.top + at).min(menu.prefs.pins.len().saturating_sub(1));
                menu.press = Some(Press::Drag { index, to });
            }
            _ => {}
        }
    }
    if mouse.just_released(MouseButton::Left) {
        match menu.press.take() {
            Some(Press::Move { .. } | Press::Resize { .. }) => menu.save_prefs(),
            Some(Press::Button(b)) if menu.hover == Hit::Button(b) => match b {
                Button::Close => {
                    if menu.child_at.is_some() {
                        menu.closing = true;
                    } else {
                        menu.open = false;
                    }
                    asks.sounds.push(SOUND_CLOSE);
                }
                Button::Minimize => menu.minimized = !menu.minimized,
                Button::Maximize => {
                    if menu.minimized {
                        menu.minimized = false;
                    } else {
                        menu.prefs.maximized = !menu.prefs.maximized;
                        menu.save_prefs();
                    }
                }
            },
            Some(Press::Row { index, part, .. }) if menu.hover != Hit::Outside => {
                let list = listed(menu, ctx);
                if let Some(row) = list.get(index) {
                    let step = match part {
                        RowPart::Less => -1,
                        _ => 1,
                    };
                    if row.enabled && row.selectable() && row.action != Action::Info {
                        asks.run = Some((row.action, step));
                        asks.sounds.push(SOUND_DECIDE);
                    } else if !row.enabled {
                        asks.sounds.push(SOUND_INVALID);
                    }
                }
            }
            Some(Press::Drag { index, to }) => {
                let list = listed(menu, ctx);
                // The dragged row's pin and the row it lands on.
                let pin = |i: usize| {
                    list.get(i)
                        .and_then(|r| menu.prefs.pins.iter().position(|k| *k == r.action.key()))
                };
                if let (Some(from), Some(dest)) = (pin(index), pin(to)) {
                    menu.move_pin(from, dest);
                    menu.cursor = to;
                }
            }
            _ => {}
        }
    }
    if !mouse.pressed(MouseButton::Left) && matches!(menu.press, Some(Press::Scroll)) {
        menu.press = None;
    }
}

/// A right-click menu's choice.
fn run_command(
    menu: &mut DebugMenu,
    ctx: &pages::Ctx,
    action: Action,
    command: Command,
    asks: &mut Asks,
) {
    let row = listed(menu, ctx)
        .into_iter()
        .find(|r| r.action == action && r.selectable());
    let enabled = row.as_ref().is_some_and(|r| r.enabled);
    match command {
        Command::Use | Command::Less | Command::More if enabled => {
            let step = if command == Command::Less { -1 } else { 1 };
            asks.run = Some((action, step));
            asks.sounds.push(SOUND_DECIDE);
        }
        Command::Use | Command::Less | Command::More => asks.sounds.push(SOUND_INVALID),
        Command::Confirm => {
            menu.confirmed = true;
            asks.run = Some((action, 1));
            asks.sounds.push(SOUND_DECIDE);
        }
        Command::Cancel | Command::Note => {}
        Command::OpenWindow | Command::OpenHere => {
            let Action::Page(page) = action else { return };
            let key = format!("{page:?}");
            let window = command == Command::OpenWindow;
            menu.prefs.windowed.retain(|k| *k != key);
            menu.prefs.docked.retain(|k| *k != key);
            if window {
                menu.prefs.windowed.push(key);
            } else {
                menu.prefs.docked.push(key);
            }
            menu.save_prefs();
            asks.run = Some((action, 1));
            asks.sounds.push(SOUND_DECIDE);
        }
        Command::Undock => {
            let page = menu.page;
            let key = format!("{page:?}");
            menu.prefs.docked.retain(|k| *k != key);
            if !menu.prefs.windowed.contains(&key) {
                menu.prefs.windowed.push(key);
            }
            menu.save_prefs();
            menu.open_child(page);
            if let Some(up) = page.parent() {
                menu.slide_to(up, 0, -1.);
            }
            asks.sounds.push(SOUND_DECIDE);
        }
        Command::Dock => {
            let page = menu.page;
            if let Some(root) = menu.child_root {
                let key = format!("{root:?}");
                menu.prefs.windowed.retain(|k| *k != key);
                if !menu.prefs.docked.contains(&key) {
                    menu.prefs.docked.push(key);
                }
                menu.save_prefs();
            }
            menu.closing = true;
            menu.dock = Some(page);
            asks.sounds.push(SOUND_DECIDE);
        }
        Command::Pin | Command::Unpin => asks.pin = Some(action),
        Command::Up | Command::Down => {
            let key = action.key();
            if let Some(i) = menu.prefs.pins.iter().position(|k| *k == key) {
                let to = if command == Command::Up {
                    i.saturating_sub(1)
                } else {
                    i + 1
                };
                menu.move_pin(i, to);
                menu.cursor = if command == Command::Up {
                    menu.cursor.saturating_sub(1)
                } else {
                    menu.cursor + 1
                };
            }
        }
    }
}

/// The keyboard and the pad while the menu has them.
fn keyboard_input(
    menu: &mut DebugMenu,
    ctx: &pages::Ctx,
    input: &Input,
    keys: &ButtonInput<KeyCode>,
    typed: &[char],
    asks: &mut Asks,
) {
    // The popup takes the keys while it is up: Up / Down choose, Enter
    // runs, Esc closes.
    if let Some(c) = menu.context.as_mut() {
        if input.back {
            menu.context = None;
            return;
        }
        let dir = match input.step {
            Some(Dir::Up) => -1,
            Some(Dir::Down) => 1,
            _ => 0,
        };
        if dir != 0 {
            let n = c.items.len() as i32;
            let mut i = c.hover.map_or(if dir > 0 { -1 } else { n }, |i| i as i32);
            for _ in 0..n {
                i = (i + dir).rem_euclid(n);
                if c.choosable(i as usize) {
                    break;
                }
            }
            c.hover = Some(i as usize);
            asks.sounds.push(SOUND_CURSOR);
        } else if input.confirm
            && let Some(i) = c.hover.filter(|&i| c.choosable(i))
        {
            let (action, command) = (c.action, c.items[i].1);
            menu.context = None;
            run_command(menu, ctx, action, command, asks);
        }
        return;
    }
    let mut back = input.back;
    // Digits on a row that takes a number type it; Enter gives it, Esc
    // or Backspace take it back.
    let on_row = listed(menu, ctx)
        .get(menu.cursor)
        .filter(|r| r.enabled)
        .map(|r| r.action)
        .filter(|a| a.takes_number());
    if menu
        .number
        .as_ref()
        .is_some_and(|(a, _)| Some(*a) != on_row)
    {
        menu.number = None;
    }
    let mut numbering = false;
    if let Some(action) = on_row
        && !input.ctrl
    {
        let digits: Vec<char> = typed.iter().copied().filter(char::is_ascii_digit).collect();
        if !digits.is_empty() {
            let entry = &mut menu.number.get_or_insert((action, String::new())).1;
            for d in digits {
                if entry.len() < MAX_NUMBER {
                    entry.push(d);
                }
            }
        }
        if let Some((_, entry)) = menu.number.as_mut() {
            numbering = true;
            if back {
                if input.erase {
                    entry.pop();
                } else {
                    entry.clear();
                }
                back = false;
                if entry.is_empty() {
                    menu.number = None;
                }
            } else if input.confirm {
                let n = entry.parse().unwrap_or(0);
                menu.number = None;
                asks.number = Some((action, n));
                asks.sounds.push(SOUND_DECIDE);
                return;
            }
        }
    }
    // With Move while the menu is open on, / (or Ctrl+F) opens the search
    // line; Esc on an empty one gives the letters back to Sora.
    if menu.page.types()
        && !menu.search_open()
        && (typed.contains(&'/') || input.ctrl && keys.just_pressed(KeyCode::KeyF))
    {
        menu.searching = true;
        return;
    }
    if menu.searching && back && menu.search.is_empty() && menu.prefs.move_while_open {
        menu.searching = false;
        return;
    }
    // Typed letters narrow the list; Backspace and Esc take them back
    // before they leave the page.
    if menu.page.types() && !input.ctrl && !numbering && menu.search_open() {
        let before = menu.search.clone();
        for c in typed.iter().copied().filter(|&c| searchable_char(c)) {
            // A space only goes between words.
            if menu.search.len() < MAX_SEARCH && (c != ' ' || !menu.search.is_empty()) {
                menu.search.push(c.to_ascii_lowercase());
            }
        }
        if back && !menu.search.is_empty() {
            if input.erase {
                menu.search.pop();
            } else {
                menu.search.clear();
            }
            back = false;
        }
        if menu.search != before && menu.page.searchable() {
            menu.cursor = 0;
            menu.top = 0;
        }
    }
    let list = listed(menu, ctx);
    let count = list.len();
    let visible = menu.layout.rows;
    menu.cursor = settle(&list, menu.cursor);
    let before = menu.cursor;
    if count > 0 {
        if keys.just_pressed(KeyCode::PageDown) {
            menu.cursor = settle(&list, (menu.cursor + visible).min(count - 1));
        } else if keys.just_pressed(KeyCode::PageUp) {
            menu.cursor = settle(&list, menu.cursor.saturating_sub(visible));
        } else if keys.just_pressed(KeyCode::Home) {
            menu.cursor = settle(&list, 0);
        } else if keys.just_pressed(KeyCode::End) {
            menu.cursor = settle(&list, count - 1);
        }
    }
    let selected = list.get(menu.cursor);
    let quick = menu.page == Page::Tab(Tab::Quick);
    // Ctrl+P pins; on Quick, Ctrl+Up/Down reorder and Delete unpins.
    if input.ctrl && keys.just_pressed(KeyCode::KeyP) || quick && keys.just_pressed(KeyCode::Delete)
    {
        if let Some(row) = selected {
            asks.pin = Some(row.action);
        }
        return;
    }
    if input.ctrl && quick && matches!(input.step, Some(Dir::Up | Dir::Down)) {
        if let Some(row) = selected {
            let command = if input.step == Some(Dir::Up) {
                Command::Up
            } else {
                Command::Down
            };
            run_command(menu, ctx, row.action, command, asks);
        }
        return;
    }
    let mut tab = input.tab;
    match input.step {
        Some(Dir::Up) if count > 0 => menu.cursor = step_cursor(&list, menu.cursor, -1),
        Some(Dir::Down) if count > 0 => menu.cursor = step_cursor(&list, menu.cursor, 1),
        Some(d @ (Dir::Left | Dir::Right)) => {
            let direction = if d == Dir::Left { -1 } else { 1 };
            match list.get(menu.cursor).filter(|r| r.action.adjustable()) {
                Some(row) if row.enabled => {
                    asks.run = Some((row.action, direction));
                    asks.sounds.push(SOUND_CURSOR);
                }
                Some(_) => asks.sounds.push(SOUND_INVALID),
                // Rows with no value to change leave Left and Right to the
                // preview's tabs, Left to Back elsewhere.
                None if matches!(menu.page, Page::Preview(_)) => tab = direction,
                None if d == Dir::Left && menu.page.parent().is_some() => back = true,
                None => {}
            }
        }
        _ => {}
    }
    if menu.cursor != before {
        asks.sounds.push(SOUND_CURSOR);
    }
    let selected = list.get(menu.cursor);
    if input.help && menu.page != Page::Tab(Tab::Help) {
        asks.tab = Some(Tab::Help);
    } else if tab != 0 {
        asks.tab_step = tab;
    } else if input.confirm
        && let Some(row) = selected
    {
        if row.enabled && !matches!(row.action, Action::Info | Action::Section) {
            asks.run = Some((row.action, 1));
            asks.sounds.push(SOUND_DECIDE);
        } else if !row.enabled {
            asks.sounds.push(SOUND_INVALID);
        }
    } else if back {
        asks.back = true;
    }
}

/// The most digits a typed number takes.
const MAX_NUMBER: usize = 7;

/// Carries out what the frame's input asked for.
#[allow(clippy::too_many_arguments)]
fn apply_asks(
    menu: &mut DebugMenu,
    mut asks: Asks,
    game: &mut Game,
    area: Option<&mut AreaRes>,
    camp: Option<&mut CampRes>,
    hud: Option<&mut Hud>,
    gallery: &mut enemy_gallery::EnemyGallery,
    audio: Option<&mut Audio>,
) {
    if let Some((action, n)) = asks.number
        && let Some(notice) = set_number(menu, game, gallery, action, n)
    {
        menu.notice = Some((notice, NOTICE_FRAMES));
    }
    if let Some(action) = asks.pin
        && let Some(n) = menu.toggle_pin(action)
    {
        menu.notice = Some((n, NOTICE_FRAMES));
        asks.sounds.push(SOUND_DECIDE);
    }
    let ctx_page = |menu: &DebugMenu, page: Page, game: &Game, area: Option<&AreaRes>| {
        let ctx = pages::Ctx {
            game,
            area,
            camp: None,
            gallery,
        };
        tab_row(page, menu, &ctx)
    };
    let next_tab = asks.tab.or_else(|| {
        (asks.tab_step != 0).then(|| shifted(&Tab::ALL, menu.page.tab(), asks.tab_step))
    });
    if asks.tab_step != 0
        && let Page::Preview(t) = menu.page
    {
        let next = Page::Preview(shifted(&PreviewTab::ALL, t, asks.tab_step));
        let cursor = ctx_page(menu, next, game, area.as_deref());
        menu.slide_to(next, cursor, asks.tab_step.signum() as f32);
        asks.sounds.push(SOUND_CURSOR);
    } else if let Some(t) = next_tab
        && menu.page != Page::Tab(t)
    {
        let from = place(&Tab::ALL, menu.page.tab()) as i32;
        let to = place(&Tab::ALL, t) as i32;
        menu.slide_to(Page::Tab(t), 0, (to - from).signum() as f32);
        arrive(menu, area.as_deref());
        asks.sounds.push(SOUND_CURSOR);
    } else if asks.back {
        asks.sounds.push(SOUND_CLOSE);
        match menu.page.parent() {
            // A window of its own closes on its first page.
            _ if menu.child_root == Some(menu.page) => menu.closing = true,
            None if menu.child_at.is_some() => menu.closing = true,
            None => menu.open = false,
            Some(up) => {
                let from = menu.page;
                let chosen = gallery.selected_actor().map(|a| a.id);
                let ctx = pages::Ctx {
                    game,
                    area: area.as_deref(),
                    camp: None,
                    gallery,
                };
                let list = pages::rows(up, menu, &ctx);
                let cursor = list
                    .iter()
                    .position(|r| leads_to(r.action, from, chosen))
                    .unwrap_or_else(|| settle(&list, 0));
                menu.slide_to(up, cursor, -1.);
                arrive(menu, area.as_deref());
            }
        }
    }
    if let Some((action, step)) = asks.run {
        // A warp or a change of body needs the field running: with Pause
        // the game while open on, the menu closes for it.
        if menu.prefs.pause_game && action.needs_field() {
            menu.open = false;
        }
        let notice = act(action, step, menu, game, area, camp, hud, gallery);
        if let Some(n) = notice {
            eprintln!("Debug menu: {n}");
            menu.notice = Some((n, NOTICE_FRAMES));
        }
    }
    if menu.prefs.sounds {
        play_sounds(&asks.sounds, audio, game);
    }
}

fn build_view(menu: &mut DebugMenu, ctx: &pages::Ctx) -> View {
    if !menu.open && menu.appear <= 0. {
        return View::default();
    }
    let page = menu.page;
    let mut layout = Layout::new(
        menu.shown,
        menu.scale(),
        menu.minimized,
        page.types(),
        page.info_lines(),
    );
    // A window of its own has no tabs.
    let child = menu.child_at.is_some();
    if child {
        layout = layout.without_side();
    }
    menu.layout = layout;
    let mut list = listed(menu, ctx);
    // A number being typed shows in its row's value.
    if let Some((action, typed)) = &menu.number
        && let Some(row) = list.get_mut(menu.cursor).filter(|r| r.action == *action)
    {
        row.value = text(&format!("{typed}_"));
    }
    let visible = layout.rows;
    let settled = settle(&list, menu.cursor);
    // A page opening on a heading starts on the row below it, not sliding.
    if menu.cursor_at == menu.cursor as f32 {
        menu.cursor_at = settled as f32;
    }
    menu.cursor = settled;
    if !matches!(menu.press, Some(Press::Scroll)) {
        menu.top = scroll(menu.cursor, menu.top, visible);
    }
    menu.top = menu.top.min(list.len().saturating_sub(visible));
    // A heading just above the cursor's row comes into view with it.
    if menu.top == menu.cursor && menu.top > 0 && !list[menu.top - 1].selectable() {
        menu.top -= 1;
    }
    // A scroll of a few rows eases: the rows start where they were.
    let (was_page, was_top) = menu.scrolled;
    if was_page == page && was_top != menu.top {
        let by = menu.top as f32 - was_top as f32;
        menu.scroll_shift =
            if by.abs() <= visible as f32 && !matches!(menu.press, Some(Press::Scroll)) {
                (menu.scroll_shift + by).clamp(-(visible as f32), visible as f32)
            } else {
                0.
            };
    } else if was_page != page {
        menu.scroll_shift = 0.;
    }
    menu.scrolled = (page, menu.top);
    let shown: Vec<&Row> = list.iter().skip(menu.top).take(visible).collect();
    menu.shown_rows = shown.iter().map(|r| r.action).collect();
    let selected = list.get(menu.cursor);
    let hovered = match menu.hover {
        Hit::Row(i, part) => Some((i, part)),
        _ => None,
    };
    // The footer: a result, else the row under the mouse, else the cursor's.
    let described = hovered
        .and_then(|(i, _)| shown.get(i).copied())
        .filter(|r| r.selectable())
        .or(selected);
    let (description, notice) = match &menu.notice {
        Some((notice, _)) => (notice.clone(), true),
        None if page == Page::Tab(Tab::Help) => (
            "What the mouse, the keys and a controller do.".into(),
            false,
        ),
        None => (
            described.map_or("", |r| r.action.describe()).to_string(),
            false,
        ),
    };
    let detail = described.map_or_else(String::new, |r| r.detail.clone());
    // The model panel: the model of the row under the mouse, else of the
    // cursor's, while this window has the keys or the mouse; it slides away
    // (still showing its last model) otherwise.
    let modelled = |r: &Row| model_subject(r.action, ctx).map(|m| (m, r.label.clone()));
    let asked = hovered
        .and_then(|(i, _)| shown.get(i).copied())
        .and_then(modelled)
        .or_else(|| selected.and_then(modelled))
        .filter(|_| {
            menu.open
                && !menu.closing
                && !menu.minimized
                && (menu.keys_to == menu.child_at || hovered.is_some())
        });
    menu.panel.wanted = asked.is_some();
    if let Some((subject, label)) = asked {
        menu.panel.available = match subject {
            preview::Subject::Catalog(i) => ctx
                .gallery
                .catalog
                .entries
                .get(i)
                .is_some_and(|e| e.model_available),
            _ => true,
        };
        menu.panel.subject = Some(subject);
        menu.panel.name = label;
    }
    let preview = menu
        .panel
        .subject
        .filter(|_| menu.panel.slide > 0.001 && !menu.layout.minimized)
        .map(|subject| {
            let t = menu.panel.slide;
            draw::PreviewView {
                subject,
                name: menu.panel.name.clone(),
                note: text(&menu.preview.note(subject, menu.panel.available)),
                panel: menu.layout.panel(t),
                alpha: 1. - (1. - t).powi(3),
            }
        });
    let info = match page {
        Page::Preview(_) => pages::preview_info(ctx.gallery, ctx.gallery.selected_actor()),
        _ => Vec::new(),
    };
    let search = page.types().then(|| {
        if matches!(page, Page::Colour(_)) {
            if menu.search.is_empty() {
                (text("Type a hex colour, such as 4A7BFF"), true)
            } else {
                (
                    text(&format!("#{}", menu.search.to_ascii_uppercase())),
                    false,
                )
            }
        } else if menu.search.is_empty() {
            (
                text(if menu.search_open() {
                    "Type to search"
                } else {
                    "Press / or click here to search"
                }),
                true,
            )
        } else {
            (
                text(&format!("{}   {} found", menu.search, list.len())),
                false,
            )
        }
    });
    let long = list.len() > visible;
    let scrollbar = long.then(|| {
        let total = list.len() as f32;
        [
            menu.top as f32 / total,
            ((menu.top + visible) as f32 / total).min(1.),
        ]
    });
    let quick = page == Page::Tab(Tab::Quick);
    // Each shown row's glow, flash and switch.
    let n = shown.len();
    menu.row_glow.resize(n, 0.);
    let on = text("On");
    let off = text("Off");
    let switch = |r: &Row| {
        (r.action != Action::Info && r.selectable())
            .then(|| {
                if r.value == on {
                    Some(1.)
                } else if r.value == off {
                    Some(0.)
                } else {
                    None
                }
            })
            .flatten()
    };
    let knobs_of = Some((page, menu.top));
    if menu.knobs_of != knobs_of || menu.knobs.len() != n || !menu.prefs.colour_motion {
        menu.knobs = shown.iter().map(|r| switch(r).unwrap_or(0.)).collect();
        menu.knobs_of = knobs_of;
    } else {
        let step = menu.dt / KNOB_SECONDS;
        for (k, r) in menu.knobs.iter_mut().zip(&shown) {
            if let Some(t) = switch(r) {
                *k = toward(*k, t, step);
            }
        }
    }
    let lines: Vec<draw::Line> = shown
        .iter()
        .enumerate()
        .map(|(i, r)| draw::Line {
            label: r.label.clone(),
            value: r.value.clone(),
            look: if !r.selectable() {
                draw::Look::Section
            } else if r.action == Action::Info {
                draw::Look::Info
            } else if r.enabled {
                draw::Look::Normal
            } else {
                draw::Look::Disabled
            },
            opens: r.action.opens_page() && r.enabled,
            adjustable: r.action.adjustable() && r.enabled,
            pinnable: r.action.pinnable(),
            pinned: menu.pinned(r.action),
            hover: menu.row_glow.get(i).copied().unwrap_or(0.),
            flash: match menu.flash {
                Some((a, f)) if a == r.action => ease(f),
                _ => 0.,
            },
            toggle: switch(r).map(|_| ease(menu.knobs[i])),
            swatch: r.swatch,
        })
        .collect();
    let shown_n = lines.len();
    let preview_tabs = match page {
        Page::Preview(t) => Some((
            PreviewTab::ALL.iter().map(|t| text(t.label())).collect(),
            place(&PreviewTab::ALL, t),
        )),
        _ => None,
    };
    let target = menu.target_rect();
    // The content shows once the window has nearly reached its size.
    let grown = ((menu.shown[2] - menu.shown[0]) / (target[2] - target[0]).max(1.))
        .min((menu.shown[3] - menu.shown[1]) / (target[3] - target[1]).max(1.));
    let content = ((grown - 0.8) / 0.2).clamp(0., 1.);
    let path = page.path();
    let title = match (menu.child_root, page.parent()) {
        (Some(root), _) => root.title(),
        (None, None) => "Debug Menu".to_string(),
        (None, Some(_)) => format!("Debug Menu  -  {}", page.tab().label()),
    };
    View {
        layout,
        appear: ease(menu.appear),
        content: if menu.minimized { 0. } else { content },
        opacity: f32::from(menu.prefs.opacity) / 100.,
        focused: menu.focused && menu.keys_to == menu.child_at,
        maximized: menu.prefs.maximized,
        frozen: menu.frozen,
        title: text(&title),
        page_title: text(&if page.parent().is_some() {
            path
        } else {
            page.title()
        }),
        position: if long {
            text(&format!("{} / {}", menu.cursor + 1, list.len()))
        } else {
            Vec::new()
        },
        tabs: if child {
            Vec::new()
        } else {
            Tab::ALL.iter().map(|t| text(t.label())).collect()
        },
        tab_open: place(&Tab::ALL, page.tab()),
        tab_at: menu.tab_at,
        tab_hover: match menu.hover {
            Hit::Tab(k) => Some(k),
            _ => None,
        },
        preview_tabs,
        info,
        search,
        lines,
        selected: (shown_n > 0)
            .then(|| menu.cursor.checked_sub(menu.top))
            .flatten()
            .filter(|&s| s < shown_n),
        cursor_at: (menu.cursor_at - menu.top as f32).clamp(0., shown_n.saturating_sub(1) as f32),
        hover_row: hovered.map(|(i, _)| i).filter(|&i| i < shown_n),
        hover_part: hovered.map(|(_, p)| p),
        scrollbar,
        description: text(&description),
        detail: text(&detail),
        notice,
        hints: text(page.hints()),
        slide: menu.slide_from * (1. - ease(1. - menu.slide)),
        button_hover: match menu.hover {
            Hit::Button(b) => Some(b),
            _ => None,
        },
        context: menu.context.as_ref().map(|c| {
            let (rect, h) = context_rect(c, &layout);
            draw::ContextView {
                rect,
                item_h: h,
                items: c.items.iter().map(|(s, _)| text(s)).collect(),
                notes: c.items.iter().map(|(_, k)| *k == Command::Note).collect(),
                hover: c.hover,
            }
        }),
        drop_line: match menu.press {
            Some(Press::Drag { to, .. }) if quick => to.checked_sub(menu.top),
            _ => None,
        },
        colours: theme::Colours::of(&menu.palette),
        motion: menu.prefs.colour_motion,
        pulse: if menu.prefs.colour_motion && menu.focused && menu.open {
            0.5 + 0.5 * (menu.pulse * std::f32::consts::TAU).sin()
        } else {
            1.
        },
        scroll_shift: menu.scroll_shift,
        tab_glow: menu.tab_glow.clone(),
        button_glow: menu.button_glow,
        preview,
    }
}

/// The first row shown, moved just enough to keep the cursor in view.
fn scroll(cursor: usize, top: usize, visible: usize) -> usize {
    if cursor < top {
        cursor
    } else if cursor >= top + visible {
        cursor + 1 - visible
    } else {
        top
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every pinnable action's pin text reads back as the same action, the
    /// first Quick rows all read, and none of them is a page link.
    #[test]
    fn pins_read_back() {
        for a in PLAIN_ACTIONS.into_iter().filter(|a| *a != Action::Section) {
            assert_eq!(Action::from_key(&a.key()), Some(a), "{a:?}");
        }
        for key in prefs::DEFAULT_PINS {
            let a = Action::from_key(key).unwrap_or_else(|| panic!("{key}"));
            assert!(a.pinnable() && a.home().is_some(), "{key}");
        }
        for a in [
            Action::Item(7),
            Action::Spawn(12),
            Action::Warp(2, 7),
            Action::Setting(config::Setting::OneHit),
            Action::Page(Page::Magic),
            Action::Page(Page::Rooms(4)),
            Action::Crown(Some(2)),
            Action::Pref(PrefRow::PauseGame),
        ] {
            assert_eq!(Action::from_key(&a.key()), Some(a), "{a:?}");
        }
        assert_eq!(Action::from_key("Nonsense(1)"), None);
        assert!(!Action::Section.pinnable() && !Action::Info.pinnable());
    }

    /// The Enemies window's two spawn options reach the spawn, and a
    /// spawn that doesn't attack back is shown no Sora to chase (T1301).
    #[test]
    fn spawn_options_reach_the_spawn() {
        let mut menu = DebugMenu::default();
        let rules = menu.spawn_rules();
        assert_eq!(rules, super::super::enemy_battle::SpawnRules::default());
        let (sora, own) = ([1., 2., 3.], [4., 5., 6.]);
        let away = [4., 5. + IGNORED_HEIGHT, 6.];
        assert_eq!(rules.sora_for_ai(sora, own, false), sora);
        assert_eq!(rules.sora_for_ai(sora, own, true), away);
        menu.prefs.spawn_endless_hp = true;
        menu.prefs.spawn_harmless = true;
        let rules = menu.spawn_rules();
        assert!(rules.endless_hp && rules.harmless);
        assert_eq!(rules.sora_for_ai(sora, own, false), away);
    }
}

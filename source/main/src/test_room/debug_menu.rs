//! The test room's debug menu (F3, or both stick buttons on a controller;
//! F2 opens it on Help), laid out after the original team's developer menu
//! (the E3 2014 KH2FM+ demo's STATUS, CONFIG, MAPJUMP, LOCALSET, PROGRESS,
//! SIGNAL, ITEM, MISSION, OBJENTRY and SYSTEM pages), with the rewrite's own
//! pages folded in: Outfits and Crown under MAPJUMP, the cheats under
//! CONFIG, the enemy gallery under OBJENTRY, and Unused, Tuning and Help.
//! The editors take the developers' names from the install's `dbg/` files
//! (`crate::dev_names`). A development aid, not part of the original game.
//! It is drawn on the HUD canvas with the system font, in a blue panel
//! styled after the game's menus, and plays the se000 menu sounds the pause
//! menu uses. The field is paused while it is open.
//!
//! Rows are grouped under section headings, every row has a one-line
//! description at the bottom, and the footer lists the keys and buttons the
//! page takes. Lists with many rows take typed letters as a search: only
//! rows containing them stay. The enemy animation preview has its own tabs
//! and keeps playing behind the menu.
mod bodies;
mod config;
mod field;
mod objects;
mod status;
mod tuning;
mod unused;

pub(crate) use field::story_jump;
pub use unused::note_failed;

use super::camp_load::ELEMENT_ITEMS;
use super::camp_menu::CampRes;
use super::extension::hooks;
use super::room_area::{AreaRes, Transition, start_area_job_with};
use super::room_sound::Audio;
use super::room_state::{Game, Hud};
use super::{
    Stage, drive_room, enemy_catalog, enemy_gallery, enemy_target, enemy_tour, extension, outfit,
    prize_room, unlock_all, world_player_tour,
};
use crate::area;
use bevy::ecs::system::SystemParam;
use bevy::input::{
    ButtonState,
    keyboard::{Key, KeyboardInput},
};
use bevy::prelude::*;
use data::sprite_sequence;
use player::forms;
use std::sync::OnceLock;
use visual::fade::Fade;
use visual::gauge::Draw;
use visual::pause_menu::{SOUND_CLOSE, SOUND_CURSOR, SOUND_DECIDE, SOUND_INVALID, SOUND_OPEN};
use visual::{field_command_menu, pause_menu};

/// Effects the menu leaves switched on.
#[derive(Clone, Copy, Debug, Default)]
pub struct Cheats {
    /// Sora takes no damage.
    pub invincible: bool,
    /// The enemy stands still.
    pub enemy_frozen: bool,
    /// The crown the Crown page picked, 0..=3; none follows the Proofs held.
    pub crown: Option<u8>,
}

/// One white texel, for the panel, the bars and the arrows.
pub const WHITE: [u8; 4] = [255; 4];

/// The HUD canvas in HUD units.
const CANVAS: [f32; 2] = [512., 416.];
/// The panel, and its title row, tab strip, list, description and key hint
/// lines (HUD units).
const BOX: [f32; 4] = [64., 20., 448., 394.];
const MARGIN: f32 = 14.;
const TITLE_Y: f32 = BOX[1] + 4.;
const TITLE_HEIGHT: f32 = 22.;
const STRIP_Y: f32 = BOX[1] + 30.;
const BODY_Y: f32 = BOX[1] + 54.;
const DESCRIPTION_Y: f32 = BOX[3] - 48.;
const HINTS_Y: f32 = BOX[3] - 24.;
/// Lines in the list area (header lines and rows together).
const LINES: usize = 15;
const ROW_HEIGHT: f32 = 17.;
const TEXT_SIZE: f32 = 13.;
const TITLE_SIZE: f32 = 16.;
const SMALL_SIZE: f32 = 11.;
/// Rows sit this far right of their section heading.
const INDENT: f32 = 6.;
/// Room right of the value column for the arrows.
const ARROW_ROOM: f32 = 12.;
const TAB_GAP: f32 = 16.;
// The list fits between the tab strip and the description, and the panel
// on the canvas.
const _: () = assert!(
    BODY_Y >= STRIP_Y + ROW_HEIGHT + 4.
        && BODY_Y + LINES as f32 * ROW_HEIGHT <= DESCRIPTION_Y - 5.
        && DESCRIPTION_Y + ROW_HEIGHT <= HINTS_Y
        && HINTS_Y + ROW_HEIGHT <= BOX[3]
        && BOX[2] <= CANVAS[0]
        && BOX[3] <= CANVAS[1]
);

/// Panel colours. The game's menus are blue panels with a lighter edge and
/// a bright cursor bar; these values were picked by eye to match that look
/// (they are not read from the game's files).
const PANEL_TOP: [f32; 4] = [0.10, 0.17, 0.38, 0.94];
const PANEL_BOTTOM: [f32; 4] = [0.02, 0.04, 0.13, 0.94];
const BAND_TOP: [f32; 4] = [0.30, 0.45, 0.85, 0.35];
const BAND_BOTTOM: [f32; 4] = [0.10, 0.18, 0.45, 0.0];
const BORDER: [f32; 4] = [0.55, 0.72, 1.0, 0.85];
const RULE: [f32; 4] = [0.45, 0.62, 1.0, 0.55];
const CURSOR_LEFT: [f32; 4] = [0.25, 0.50, 1.0, 0.60];
const CURSOR_RIGHT: [f32; 4] = [0.15, 0.32, 0.90, 0.0];
const CURSOR_EDGE: [f32; 4] = [0.88, 0.95, 1.0, 0.95];
const TAB_TOP: [f32; 4] = [0.40, 0.62, 1.0, 0.75];
const TAB_BOTTOM: [f32; 4] = [0.12, 0.26, 0.72, 0.75];
/// Text colours multiply the system font's grey glyphs with 0x80 = 1.0, as
/// the game's colour tables do. Rows, the cursor's row and unusable rows
/// take the command menu's row and cursor text colours (0x140717d78,
/// 0x140717da0: 0xb4, 0xe6, 0x64 and 0x96 per channel); the tinted lines
/// are picked by eye.
const TEXT: [f32; 4] = [1.406, 1.406, 1.406, 1.];
const TEXT_CHOSEN: [f32; 4] = [1.797, 1.797, 1.797, 1.];
const TEXT_DIM: [f32; 4] = [0.781, 0.781, 0.781, 1.];
const TEXT_DIM_CHOSEN: [f32; 4] = [1.172, 1.172, 1.172, 1.];
const VALUE: [f32; 4] = [1.15, 1.30, 1.60, 1.];
const SECTION: [f32; 4] = [0.80, 1.10, 1.70, 1.];
const TAB_DIM: [f32; 4] = [0.95, 1.05, 1.30, 1.];
const INFO: [f32; 4] = [1.05, 1.30, 1.75, 1.];
const SEARCH: [f32; 4] = [1.80, 1.60, 0.85, 1.];
const DESCRIPTION: [f32; 4] = [1.50, 1.56, 1.70, 1.];
const HINT: [f32; 4] = [0.95, 1.05, 1.25, 1.];
/// The arrows and the scroll bar's thumb (plain, untextured quads).
const MARK: [f32; 4] = [0.85, 0.92, 1.0, 1.];

/// Motion, in seconds: opening and closing, a new page or tab sliding in,
/// and the time constant with which the cursor and the tab bar follow.
/// Chosen for a quick feel; the game's own menu timings were not measured.
const OPEN_SECONDS: f32 = 0.12;
const CLOSE_SECONDS: f32 = 0.08;
const SLIDE_SECONDS: f32 = 0.12;
const FOLLOW_SECONDS: f32 = 0.035;
/// How far (HUD units) the panel slides in from the left, and a page from
/// the side it comes from.
const OPEN_DISTANCE: f32 = 16.;
const SLIDE_DISTANCE: f32 = 18.;

/// Held arrows repeat after 18 ticks, then every 4 (ticks, so the repeat
/// is as fast at any frame rate).
const REPEAT_DELAY: u32 = 18;
const REPEAT_EVERY: u32 = 4;
/// Spell items hold a level; other stock counts stop at 99.
const MAX_SPELL: u8 = 3;
const MAX_STOCK: u8 = 99;
/// Frames a result line replaces the description.
const NOTICE_FRAMES: u32 = 120;
/// Longest search the menu keeps.
const MAX_SEARCH: usize = 24;
/// A second of preview playback is this many field ticks.
const TICKS_PER_SECOND: f32 = 60.;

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

/// The menu's own tabs.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum HomeTab {
    /// Restore, level, cheats, items, Drive forms, growth, outfits, and the
    /// status and EDIT settings pages.
    #[default]
    Sora,
    /// The room's battle enemy, summoning, the object spawner, the unused
    /// models and the summoned enemies.
    Enemies,
    /// The worlds with installed rooms, boss fights, event jumps, missions,
    /// story flags and signals.
    Warp,
    /// Game speed, play time and the Tuning values.
    System,
    /// Controls, pages and hotkeys.
    Help,
}

impl HomeTab {
    const ALL: [Self; 5] = [
        Self::Sora,
        Self::Enemies,
        Self::Warp,
        Self::System,
        Self::Help,
    ];

    fn label(self) -> &'static str {
        match self {
            Self::Sora => "Sora",
            Self::Enemies => "Enemies",
            Self::Warp => "Warp",
            Self::System => "System",
            Self::Help => "Help",
        }
    }
}

/// The tabs of the enemy animation preview.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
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

/// The item groups of the ITEM page, after the original menu's categories:
/// a label and the item table kinds (item +2) it holds.
const ITEM_GROUPS: [(&str, &[u8]); 13] = [
    ("BATTLE", &[0]),
    ("CAMP", &[1]),
    ("W_CHARACTER", &[2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13]),
    ("ARMOR", &[14]),
    ("ACCESSORY", &[15]),
    ("MIX", &[16]),
    ("KEY", &[17]),
    ("MAGIC", &[18]),
    ("ABILITY", &[19]),
    ("SUMMON", &[20]),
    ("FORM", &[21]),
    ("NAVIMAP", &[22]),
    ("REPORT", &[23]),
];

/// The section heading of an item kind on a group's page (the weapon
/// kinds are each one character's).
fn kind_heading(kind: u8) -> &'static str {
    match kind {
        2 => "Sora",
        3 => "Donald",
        4 => "Goofy",
        5 => "Mulan",
        6 => "Auron",
        7 => "Beast",
        8 => "Jack Skellington",
        9 => "Dummy weapons",
        10 => "Riku",
        11 => "Simba",
        12 => "Jack Sparrow",
        13 => "Tron",
        _ => "",
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Page {
    /// One of the menu's own tabs.
    Home(HomeTab),
    /// HP, MP, Drive, level, the motion playing, the place and memory
    /// (the original menu's STATUS).
    Status,
    /// The original menu's EDIT settings: rates, speed, Drive, items, turbo.
    Config,
    /// One world's rooms.
    Rooms(u8),
    /// The sandbox's boss fights (`crate::sandbox::BOSSES`).
    Bosses,
    /// The worlds with event jumps (`dbg/localset-<world>.bin`).
    LocalWorlds,
    /// One world's event jumps.
    LocalSet(u8),
    /// The worlds with named story flags (`dbg/progress-<world>.dbg`).
    ProgressWorlds,
    /// One world's story flags.
    Progress(u8),
    /// The mission signals (`dbg/signal.bin`).
    Signals,
    /// The item categories of the original menu.
    ItemMenu,
    /// One category's items (an index into `ITEM_GROUPS`), or every item.
    Items(Option<u8>),
    /// Each spell's tier (its element item's level).
    Magic,
    Forms,
    Growth,
    /// The worlds with missions (`dbg/mission-<world>.dbg`).
    MissionWorlds,
    Missions(u8),
    /// Objentry records of one type (`objects::ALL`: every type).
    Objects(u8),
    Roster(enemy_catalog::Category),
    /// The summoned enemies.
    Actors,
    /// The animation preview of the selected summoned enemy.
    Preview(PreviewTab),
    /// Every body of Sora and Roxas.
    Outfits,
    /// The crown on Sora's model.
    Crown,
    /// The install's unused models (`unused.rs`).
    Unused,
    /// The live 03system pref values (`tuning.rs`).
    Tuning,
    /// One block's values.
    Tune(tuning::Block),
    /// Every bonus level of 00battle `bons`, named by OpenKH's GET BONUS
    /// event list.
    Bonuses,
    /// The items that show icon `n` (03system ITEM +0x17, OpenKH's names).
    IconItems(u8),
    /// The PLAYER objects (the original menu's CAPTURE).
    Capture,
    /// The party members (the original menu's FRIEND).
    Friends,
    /// The FRIEND objects party member `character` can take the body of.
    FriendBodies(u8),
    /// The story walk's parts (`area::story_chain`): runs of steps in one
    /// world.
    StoryParts,
    /// One part's steps (its index in `field::story_parts`).
    StoryPart(u16),
}

impl Default for Page {
    fn default() -> Self {
        Self::Home(HomeTab::default())
    }
}

impl Page {
    /// Pages whose rows can be narrowed by typing.
    fn searchable(self) -> bool {
        matches!(
            self,
            Self::Items(_)
                | Self::Outfits
                | Self::Roster(_)
                | Self::Actors
                | Self::Preview(PreviewTab::Motions | PreviewTab::Actions)
                | Self::Home(HomeTab::Warp)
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
                | Self::IconItems(_)
                | Self::Capture
                | Self::FriendBodies(_)
                | Self::StoryPart(_)
        )
    }

    /// Lines above the rows: two about the playing motion on the preview,
    /// and the search line on searchable pages.
    fn header_lines(self) -> usize {
        let preview = if matches!(self, Self::Preview(_)) {
            2
        } else {
            0
        };
        preview + usize::from(self.searchable())
    }

    fn visible_rows(self) -> usize {
        LINES - self.header_lines()
    }

    /// The tab labels of the strip, and the open one's place.
    fn tabs(self) -> Option<(Vec<&'static str>, usize)> {
        match self {
            Self::Home(tab) => Some((
                HomeTab::ALL.iter().map(|t| t.label()).collect(),
                place(&HomeTab::ALL, tab),
            )),
            Self::Preview(tab) => Some((
                PreviewTab::ALL.iter().map(|t| t.label()).collect(),
                place(&PreviewTab::ALL, tab),
            )),
            _ => None,
        }
    }

    /// The page `by` tabs along, on a page with tabs.
    fn next_tab(self, by: i32) -> Option<Self> {
        match self {
            Self::Home(tab) => Some(Self::Home(shifted(&HomeTab::ALL, tab, by))),
            Self::Preview(tab) => Some(Self::Preview(shifted(&PreviewTab::ALL, tab, by))),
            _ => None,
        }
    }

    /// Whether `self` and `other` share a tab strip.
    fn same_strip(self, other: Self) -> bool {
        matches!(
            (self, other),
            (Self::Home(_), Self::Home(_)) | (Self::Preview(_), Self::Preview(_))
        )
    }

    /// The page Back returns to; none on the menu's own tabs (Back closes).
    fn parent(self) -> Option<Self> {
        Some(match self {
            Self::Home(_) => return None,
            Self::Status
            | Self::Config
            | Self::ItemMenu
            | Self::Items(None)
            | Self::Magic
            | Self::Forms
            | Self::Growth
            | Self::Outfits
            | Self::Crown
            | Self::Bonuses
            | Self::Capture
            | Self::Friends => Self::Home(HomeTab::Sora),
            Self::Items(Some(_)) | Self::IconItems(_) => Self::ItemMenu,
            Self::FriendBodies(_) => Self::Friends,
            Self::Objects(_) | Self::Roster(_) | Self::Actors | Self::Unused => {
                Self::Home(HomeTab::Enemies)
            }
            Self::Preview(_) => Self::Actors,
            Self::Rooms(_)
            | Self::Bosses
            | Self::LocalWorlds
            | Self::ProgressWorlds
            | Self::Signals
            | Self::MissionWorlds
            | Self::StoryParts => Self::Home(HomeTab::Warp),
            Self::StoryPart(_) => Self::StoryParts,
            Self::LocalSet(_) => Self::LocalWorlds,
            Self::Progress(_) => Self::ProgressWorlds,
            Self::Missions(_) => Self::MissionWorlds,
            Self::Tuning => Self::Home(HomeTab::System),
            Self::Tune(_) => Self::Tuning,
        })
    }

    fn title(self) -> String {
        let world = |w: u8| area::world_name(w).to_string();
        match self {
            Self::Home(_) => "Debug Menu".into(),
            Self::Status => "Status".into(),
            Self::Config => "Edit Settings".into(),
            Self::Rooms(w) => world(w),
            Self::Bosses => "Boss Fights".into(),
            Self::LocalWorlds => "Event Jumps".into(),
            Self::LocalSet(w) => world(w),
            Self::ProgressWorlds => "Story Flags".into(),
            Self::Progress(w) => world(w),
            Self::Signals => "Mission Signals".into(),
            Self::ItemMenu => "Item Categories".into(),
            Self::Items(None) => "Items".into(),
            Self::Items(Some(g)) => ITEM_GROUPS[usize::from(g) % ITEM_GROUPS.len()].0.into(),
            Self::Magic => "Magic".into(),
            Self::Forms => "Drive Form".into(),
            Self::Growth => "Growth Abilities".into(),
            Self::MissionWorlds => "Missions".into(),
            Self::Missions(w) => world(w),
            Self::Objects(t) => format!("Spawn {}", objects::type_name(t)),
            Self::Roster(category) => format!("Summon {}", category.label()),
            Self::Actors => "Summoned Enemies".into(),
            Self::Preview(_) => "Enemy Preview".into(),
            Self::Outfits => "Outfits".into(),
            Self::Crown => "Crown".into(),
            Self::Unused => "Unused Models".into(),
            Self::Tuning => "Tuning".into(),
            Self::Tune(block) => block.title(),
            Self::Bonuses => "Bonus Levels".into(),
            Self::StoryParts => "Story Chain".into(),
            Self::StoryPart(p) => field::story_part_title(p),
            Self::IconItems(icon) => data::openkh_names::icon(icon)
                .map_or_else(|| format!("Icon {icon}"), data::openkh_names::ascii),
            Self::Capture => "Capture".into(),
            Self::Friends => "Friend".into(),
            Self::FriendBodies(_) => "Friend Body".into(),
        }
    }

    /// Where the page sits, for pages with no tab strip: its tab, then the
    /// pages between.
    fn path(self) -> String {
        if matches!(self, Self::Home(_) | Self::Preview(_)) {
            return String::new();
        }
        let mut parts = vec![self.title()];
        let mut at = self;
        while let Some(up) = at.parent() {
            match up {
                Self::Home(tab) => {
                    parts.push(tab.label().into());
                    break;
                }
                _ => parts.push(up.title()),
            }
            at = up;
        }
        parts.reverse();
        parts.join(" / ")
    }

    /// The keys and buttons the page takes.
    fn hints(self) -> &'static str {
        match self {
            Self::Home(HomeTab::Help) => "Up/Down scroll   Tab, LB/RB tabs   Esc/B close",
            Self::Home(HomeTab::Warp) => {
                "Enter/A open   type to search   Tab, LB/RB tabs   Esc/B close"
            }
            Self::Home(HomeTab::System) => {
                "Left/Right change   Enter/A open   Tab, LB/RB tabs   Esc/B close"
            }
            Self::Home(_) => "Enter/A select   Tab, LB/RB tabs   Esc/B close   F2 help",
            Self::Status => "Esc/B back",
            Self::Config => "Left/Right change   Enter/A select   Esc/B back",
            Self::ItemMenu => "Enter/A open   Esc/B back",
            Self::LocalWorlds | Self::ProgressWorlds | Self::MissionWorlds => {
                "Enter/A open   Esc/B back"
            }
            Self::Items(_) => "Left/Right change   type to search   Esc/B back",
            Self::Magic => "Left/Right change tier   Esc/B back",
            Self::Forms => "Enter/A change form   Esc/B back",
            Self::Growth => "Left/Right change level   Esc/B back",
            Self::Outfits => "Enter/A wear   type to search   Esc/B back",
            Self::Crown => "Enter/A choose   Left/Right change count   Esc/B back",
            Self::Roster(_) => "Enter/A summon   type to search   Esc/B back",
            Self::Objects(_) => "Enter/A spawn   type to search   Esc/B back",
            Self::Unused => "Enter/A wear or spawn   type to search   Esc/B back",
            Self::Actors => "Enter/A preview   type to search   Esc/B back",
            Self::Preview(PreviewTab::Motions | PreviewTab::Actions) => {
                "Enter/A play   type to search   Tab, LB/RB tabs   Esc/B back"
            }
            Self::Preview(PreviewTab::Playback) => {
                "Enter/A use   Left/Right change   Tab, LB/RB tabs   F3 hide"
            }
            Self::Preview(_) => "Enter/A use   Tab, LB/RB tabs   Esc/B back   F3 hide",
            Self::Rooms(_) | Self::Bosses | Self::LocalSet(_) | Self::Missions(_) => {
                "Enter/A warp   type to search   Esc/B back"
            }
            Self::Progress(_) => "Enter/A set or clear   type to search   Esc/B back",
            Self::Signals => "Enter/A send   type to search   Esc/B back",
            Self::Tuning => "Enter/A open   type to search   Esc/B back",
            Self::Tune(_) => "Left/Right nudge   Esc/B back",
            Self::Bonuses => "Enter/A take   type to search   Esc/B back",
            Self::StoryParts => "Enter/A open   Esc/B back",
            Self::StoryPart(_) => "Enter/A play from here   type to search   Esc/B back",
            Self::IconItems(_) => "Left/Right change   type to search   Esc/B back",
            Self::Capture => "Enter/A become   type to search   Esc/B back",
            Self::Friends => "Enter/A open   Esc/B back",
            Self::FriendBodies(_) => "Enter/A wear   type to search   Esc/B back",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Action {
    Page(Page),
    /// A section heading (the cursor passes over it).
    Section,
    /// A row that only shows a value.
    Info,
    Restore,
    KnockOut,
    LevelUp,
    PuzzlePieces,
    UnlockAll,
    BonusLevel,
    ToggleInvincible,
    ToggleScan,
    DefeatBattleTarget,
    RespawnBattleTarget,
    ToggleFreezeBattleTarget,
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
    Summon(usize),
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
    ToggleCollisionOverlay,
    TogglePerfOverlay,
    /// An extension's row (`extension.rs`).
    Extra {
        id: u8,
        steps: bool,
        help: &'static str,
    },
    RemoveActor,
    ClearActors,
    Warp(u8, u8),
    /// A fight of `crate::sandbox::bosses()`, by index.
    BossWarp(usize),
    /// The current room becomes its world's launcher start.
    SaveStart,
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
    /// How many objects a spawn places.
    SpawnCount,
    /// Spawns objentry record `index` (of `DebugMenu::objects`).
    SpawnObject(u16),
    /// Unused model `index` (`unused::MODELS`).
    Unused(u8),
    /// A CONFIG setting.
    Setting(config::Setting),
    /// The hidden growth abilities at their highest level, equipped.
    FreeAbility,
    ResetConfig,
    GameSpeed,
    PlayTime,
    /// A Tuning value.
    Tune(tuning::Field),
    /// Every Tuning value back to the game's.
    ResetTuning,
    /// Takes bonus level `id` (00battle `bons`).
    Bonus(u8),
    /// Becomes objentry record `index` (a PLAYER object).
    Capture(u16),
    /// Party member `character` takes objentry record `index`'s body.
    Friend(u8, u16),
}

impl Action {
    /// Whether Left and Right change this row's value.
    fn adjustable(self) -> bool {
        match self {
            Self::Setting(s) => s.adjustable(),
            Self::Item(_)
            | Self::Spell(_)
            | Self::Growth(_)
            | Self::PlaybackSpeed
            | Self::GoToFrame
            | Self::SpawnCount
            | Self::GameSpeed
            | Self::PlayTime
            | Self::Tune(_)
            | Self::Extra { steps: true, .. } => true,
            _ => false,
        }
    }

    /// Whether the row opens another page.
    fn opens_page(self) -> bool {
        matches!(self, Self::Page(_) | Self::SelectActor(_))
    }

    /// The row's line in the description bar.
    fn describe(self) -> &'static str {
        use enemy_catalog::Category;
        match self {
            Self::Section | Self::Info => "",
            Self::Page(page) => match page {
                Page::Status => "Sora's gauges, the motion playing, the place and memory.",
                Page::Config => {
                    "Damage and EXP rates, speed, Drive any time, items, turbo, Free ability."
                }
                Page::LocalWorlds => "Event jumps by world, named by the developers' files.",
                Page::LocalSet(_) => "This world's event jumps: missions, story events, scenes.",
                Page::ProgressWorlds => "Set or clear story flags by their developer names.",
                Page::Progress(_) => "This world's story flags.",
                Page::Signals => "Send a mission signal, such as MISSION_COMPLETE.",
                Page::ItemMenu => "Items by the original debug menu's categories.",
                Page::Items(None) => "Every item the item table names.",
                Page::Items(Some(_)) => "This category's items.",
                Page::Magic => "Pick each spell's tier, such as Thunder, Thundara or Thundaga.",
                Page::Forms => "Change into a Drive form, or revert.",
                Page::Growth => "Change the levels of Sora's growth abilities.",
                Page::MissionWorlds => "Start a mission by its developer name.",
                Page::Missions(_) => "This world's missions.",
                Page::Objects(_) => "Spawn objects of this type in front of Sora.",
                Page::Outfits => "Wear any Sora, Roxas, Donald or Goofy model the install has.",
                Page::Crown => "The Final Mix crown: it follows the Proofs Sora holds.",
                Page::Roster(Category::Heartless) => "Pick a Heartless to summon in front of Sora.",
                Page::Roster(Category::Nobody) => "Pick a Nobody to summon in front of Sora.",
                Page::Roster(Category::Unresolved) => {
                    "Models that look like enemies but have no known name."
                }
                Page::Roster(Category::Object) => "Objects spawned from OBJENTRY.",
                Page::Actors => "The enemies summoned so far. Pick one to preview it.",
                Page::Preview(_) => "Play, step and inspect the selected enemy's motions.",
                Page::Rooms(_) => "Show this world's installed rooms.",
                Page::Bosses => "Fight a boss in its own area, placed by its battle program.",
                Page::Unused => "Models the install has that the game never uses.",
                Page::Tuning => "Live 03system values: nudge them while playing, then Reset.",
                Page::Tune(_) => "Nudge this block's values.",
                Page::Bonuses => "Every bonus level, named by its GET BONUS event (OpenKH).",
                Page::StoryParts => {
                    "Every story step from New Game, walked from the game's own data."
                }
                Page::StoryPart(_) => "This part's story steps, in the walk's order.",
                Page::IconItems(_) => "The items that show this icon.",
                Page::Capture => "Become any PLAYER object: a form, Sora, or a body worn.",
                Page::Friends => "Put a party member in another FRIEND object's body.",
                Page::FriendBodies(_) => "The FRIEND objects this member can take the body of.",
                Page::Home(_) => "",
            },
            Self::Restore => "Fill HP, MP and the Drive gauge. A form's timer keeps running.",
            Self::KnockOut => "Drop Sora's HP to 0: the KO motion and the game over.",
            Self::LevelUp => "Give Sora the EXP for the next level.",
            Self::PuzzlePieces => "Own every puzzle piece; the Journal places them when it opens.",
            Self::UnlockAll => {
                "Every ability, form level, item and weapon for Sora, the forms and the party."
            }
            Self::BonusLevel => "Apply the next bonus level Sora has not taken.",
            Self::ToggleInvincible => "Sora takes no damage.",
            Self::ToggleScan => "Show enemy HP gauges. Needs Scan in an ability slot.",
            Self::DefeatBattleTarget => "Defeat the room's own battle enemy.",
            Self::RespawnBattleTarget => "Bring the room's battle enemy back.",
            Self::ToggleFreezeBattleTarget => "Every enemy stands still: their AI stops.",
            Self::FillItems => "Every item to 99 and every spell to level 3.",
            Self::Item(_) => "Left/Right change the count. Spells hold a level, 0 to 3.",
            Self::Spell(_) => "Left/Right change the tier Sora casts. Tier 0 takes the spell away.",
            Self::Form(0) => "Leave the current form.",
            Self::Form(_) => "Change into this form with a full gauge.",
            Self::Growth(_) => "Left/Right change the level. Equip it in the pause menu.",
            Self::Outfit(None) => "Back to base Sora and the room's own forms.",
            Self::Outfit(Some(_)) => "Wear this model; its HUD icon follows. The menu closes.",
            Self::Crown(None) => "The game's rule: one Proof copper, two silver, all three gold.",
            Self::Crown(Some(_)) => "Show this crown. World costumes and Roxas have none.",
            Self::Summon(_) => "Summon this enemy in front of Sora.",
            Self::SelectActor(_) => "Open this enemy's animation preview.",
            Self::PlayMotion(_) => "Play this motion. The menu stays open.",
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
            Self::ToggleCollisionOverlay => "Show the room's collision. F1 does the same.",
            Self::TogglePerfOverlay => "FPS, frame times, GPU and entities at the top left.",
            Self::Extra { help, .. } => help,
            Self::RemoveActor => "Remove this enemy from the room.",
            Self::ClearActors => "Remove every summoned enemy and spawned object.",
            Self::Warp(..) => "Warp to this room.",
            Self::BossWarp(_) => "Warp to this fight. Its mission starts with the area.",
            Self::SaveStart => "The launcher starts this world in this room next time.",
            Self::LocalJump(..) => {
                "Warp to its area with its program as the map, battle and event programs."
            }
            Self::Flag(_) => {
                "Setting runs the flag's linked rules as the game does; clearing only clears it."
            }
            Self::Signal(_) => "Send this signal to the running mission and the area's scripts.",
            Self::MissionJump(..) => "Warp to the area that starts this mission.",
            Self::StoryHop(_) => {
                "The story replayed from New Game up to this step; warp there and play it."
            }
            Self::SpawnCount => "Left/Right: 1, 3, 5, 10, 20, 30 or 50, as the room allows.",
            Self::SpawnObject(_) => "Spawn this object in front of Sora, in its bind pose.",
            Self::Unused(_) => {
                "Keyblades go in Sora's hand (again: back); bodies are worn, the rest spawned."
            }
            Self::Setting(s) => s.describe(),
            Self::FreeAbility => {
                "Equip High Jump, Quick Run, Aerial Dodge and Glide at their top level."
            }
            Self::ResetConfig => "Every CONFIG setting back to the game's behaviour.",
            Self::GameSpeed => "Left/Right change how fast the game runs. Music keeps its pace.",
            Self::PlayTime => "Left/Right set the play time the save and the camp show.",
            Self::Tune(_) => "Left/Right nudge the value by 5%. The game's files are untouched.",
            Self::ResetTuning => "Every value back to what the game's files hold.",
            Self::Bonus(_) => "Take this bonus level now, if Sora has not taken it.",
            Self::Capture(_) => "Become this object. The menu closes.",
            Self::Friend(..) => {
                "The member wears this body and keeps its own stats. The menu closes."
            }
        }
    }
}

struct Row {
    label: Vec<u8>,
    value: Vec<u8>,
    action: Action,
    enabled: bool,
}

impl Row {
    /// Whether the cursor can rest on the row.
    fn selectable(&self) -> bool {
        self.action != Action::Section
    }
}

/// How a row is drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Look {
    Normal,
    Disabled,
    Section,
}

#[derive(Clone, Debug, PartialEq)]
struct Line {
    label: Vec<u8>,
    value: Vec<u8>,
    look: Look,
    /// An arrow on the right: the row opens a page.
    opens: bool,
    /// Arrows either side of the value when selected: Left / Right change it.
    adjustable: bool,
}

/// What the HUD draws while the menu is open or closing.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct View {
    title: Vec<u8>,
    /// Where the page sits, on pages with no tabs.
    path: Vec<u8>,
    /// "4 / 31" on lists longer than the page.
    position: Vec<u8>,
    tabs: Vec<Vec<u8>>,
    tab_open: usize,
    /// The tab bar's place (it slides between tabs).
    tab_at: f32,
    /// Lines about the playing motion, above the rows.
    info: Vec<Vec<u8>>,
    /// The search line, on pages that take typed letters.
    search: Option<Vec<u8>>,
    lines: Vec<Line>,
    selected: Option<usize>,
    /// The cursor bar's place among the shown rows (it slides).
    cursor_at: f32,
    /// The scroll bar's thumb, as fractions of the list.
    scrollbar: Option<[f32; 2]>,
    description: Vec<u8>,
    /// The description line is a result notice.
    notice: bool,
    hints: Vec<u8>,
    /// 0 hidden .. 1 open (eased).
    appear: f32,
    /// A page sliding in: its offset as a fraction of the slide distance.
    slide: f32,
}

impl View {
    fn visible(&self) -> bool {
        self.appear > 0.
    }
}

#[derive(Resource)]
pub struct DebugMenu {
    pub open: bool,
    page: Page,
    cursor: usize,
    top: usize,
    /// The last of the menu's own tabs and its cursor, for reopening.
    home: (HomeTab, usize),
    /// The arrow being held and for how many ticks.
    held: Option<(Dir, u32)>,
    /// The current world's saved launcher start (read on opening Warp).
    saved: Option<(u8, u8)>,
    notice: Option<(String, u32)>,
    /// Letters typed on a searchable page; only rows containing them stay.
    search: String,
    /// Motion: the panel's opening (0..1), the page slide (1..0) and the
    /// side it comes from, the cursor bar's row and the tab bar's tab.
    appear: f32,
    slide: f32,
    slide_from: f32,
    cursor_at: f32,
    tab_at: f32,
    /// SYSTEM's game speed, a place in `status::SPEEDS` (none: untouched).
    game_speed: usize,
    /// OBJENTRY's spawn count, a place in `objects::COUNTS`.
    spawn_count: usize,
    /// The Tuning values as the game's files held them (taken when Tuning
    /// first opens).
    tuning: Option<tuning::Snapshot>,
    /// The process memory in GiB, when the diagnostics measure it.
    memory: Option<f64>,
    pub view: View,
}

impl Default for DebugMenu {
    fn default() -> Self {
        Self {
            open: false,
            page: Page::default(),
            cursor: 0,
            top: 0,
            home: (HomeTab::default(), 0),
            held: None,
            saved: None,
            notice: None,
            search: String::new(),
            appear: 0.,
            slide: 0.,
            slide_from: 0.,
            cursor_at: 0.,
            tab_at: 0.,
            game_speed: status::NORMAL_SPEED,
            spawn_count: 0,
            tuning: None,
            memory: None,
            view: View::default(),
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

    /// Opens the menu's own page number `n` for the unattended tour: the
    /// Sora, Enemies, Warp and Help tabs, the end of Help, Items, the
    /// preview's Enemy tab, an Items search, Drive Form, Growth Abilities
    /// and the Heartless list.
    pub fn show_tour_page(&mut self, n: usize) {
        self.open = true;
        let (page, cursor, search) = match n {
            0 => (Page::Home(HomeTab::Sora), 0, ""),
            1 => (Page::Home(HomeTab::Enemies), 0, ""),
            2 => (Page::Home(HomeTab::Warp), 0, ""),
            3 => (Page::Home(HomeTab::Help), 0, ""),
            4 => (Page::Home(HomeTab::Help), usize::MAX, ""),
            5 => (Page::Items(None), 3, ""),
            6 => (Page::Preview(PreviewTab::Enemy), 0, ""),
            7 => (Page::Items(None), 0, "potion"),
            8 => (Page::Forms, 0, ""),
            9 => (Page::Growth, 0, ""),
            _ => (Page::Roster(enemy_catalog::Category::Heartless), 0, ""),
        };
        self.go_to(page, cursor);
        self.search = search.into();
    }

    /// Opens page number `n` of the outfit tour: Outfits, its list further
    /// down, an Outfits search and Crown.
    pub fn show_outfit_page(&mut self, n: usize) {
        self.open = true;
        let (page, cursor, search) = match n {
            0 => (Page::Outfits, 0, ""),
            1 => (Page::Outfits, 40, ""),
            2 => (Page::Outfits, 0, "roxas"),
            _ => (Page::Crown, 2, ""),
        };
        self.go_to(page, cursor);
        self.search = search.into();
    }

    /// Whether the menu is on screen (open, or still closing).
    pub fn visible(&self) -> bool {
        self.view.visible()
    }

    /// Opens `page` with the cursor on row `cursor` and no search.
    fn go_to(&mut self, page: Page, cursor: usize) {
        if let Some((_, open)) = page.tabs()
            && !page.same_strip(self.page)
        {
            self.tab_at = open as f32;
        }
        self.page = page;
        self.cursor = cursor;
        self.cursor_at = cursor as f32;
        self.top = 0;
        self.search.clear();
    }

    /// `go_to`, with the page sliding in from the right (`from` 1, deeper or
    /// the next tab) or the left (-1, back or the previous tab).
    fn slide_to(&mut self, page: Page, cursor: usize, from: f32) {
        self.go_to(page, cursor);
        self.slide = 1.;
        self.slide_from = from;
    }

    /// Where the menu reopens: the preview where it was left, otherwise the
    /// last of the menu's own tabs.
    fn reopen(&mut self, keep_preview: bool) {
        if keep_preview && matches!(self.page, Page::Preview(_))
            || matches!(self.page, Page::Outfits | Page::Crown)
        {
            self.top = 0;
        } else {
            let (tab, cursor) = self.home;
            self.go_to(Page::Home(tab), cursor);
        }
        self.slide = 0.;
    }

    /// Advances the motion by `dt` seconds.
    fn animate(&mut self, dt: f32) {
        let (target, seconds) = if self.open {
            (1., OPEN_SECONDS)
        } else {
            (0., CLOSE_SECONDS)
        };
        self.appear = toward(self.appear, target, dt / seconds);
        self.slide = (self.slide - dt / SLIDE_SECONDS).max(0.);
        let k = 1. - (-dt / FOLLOW_SECONDS).exp();
        // A jump of more than a page (wrapping round) is not travelled.
        let cursor = self.cursor as f32;
        self.cursor_at = if (cursor - self.cursor_at).abs() > self.page.visible_rows() as f32 {
            cursor
        } else {
            follow(self.cursor_at, cursor, k)
        };
        if let Some((_, open)) = self.page.tabs() {
            self.tab_at = follow(self.tab_at, open as f32, k);
        }
    }

    /// The motion at rest (unattended runs capture still pages).
    fn settle_motion(&mut self) {
        self.appear = if self.open { 1. } else { 0. };
        self.slide = 0.;
        self.cursor_at = self.cursor as f32;
        if let Some((_, open)) = self.page.tabs() {
            self.tab_at = open as f32;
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
    /// F2, or the pad's Select / View button while the menu is open.
    help: bool,
    confirm: bool,
    back: bool,
    /// Backspace alone (it also counts as `back`).
    erase: bool,
    /// Tabs to move this frame: Tab or RB forward, Shift+Tab or LB back.
    tab: i32,
    /// This frame's arrow step (a press or a repeat).
    step: Option<Dir>,
}

fn text(s: &str) -> Vec<u8> {
    pause_menu::encode_text(s)
}

/// The system font's codes back into lower case ASCII, for searching.
fn plain(bytes: &[u8]) -> String {
    static TABLE: OnceLock<[char; 256]> = OnceLock::new();
    let table = TABLE.get_or_init(|| {
        let mut table = ['\u{fffd}'; 256];
        for c in (0x20u8..0x7f).map(char::from) {
            let code = pause_menu::encode_text(&c.to_string())[0] as usize;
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
    c.is_ascii_alphanumeric() || "-.:/'!?%,".contains(c)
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
            || keys.just_pressed(KeyCode::Space)
            || pad_just(GamepadButton::South),
        back: keys.just_pressed(KeyCode::Escape)
            || keys.just_pressed(KeyCode::Backspace)
            || pad_just(GamepadButton::East),
        erase: keys.just_pressed(KeyCode::Backspace),
        tab,
        step: None,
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
            let repeats = (held_for + 1..=held_for + ticks as u32)
                .any(|t| t >= REPEAT_DELAY && (t - REPEAT_DELAY).is_multiple_of(REPEAT_EVERY));
            if repeats {
                input.step = Some(d);
            }
            Some((d, held_for + ticks as u32))
        }
        (Some(d), _) => {
            input.step = Some(d);
            Some((d, 0))
        }
        (None, _) => None,
    };
    input
}

/// The items the Items page lists: what the camp's All tab shows, plus the
/// spell items, with their names (empty names are skipped).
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

fn on_off(on: bool) -> Vec<u8> {
    text(if on { "On" } else { "Off" })
}

/// A catalog enemy's name as the game prints it. An enemy the journal does
/// not name takes OpenKH's object list's name for its record (so `_RTN` and
/// `_BTL` variants have their own), else is "Unidentified enemy"; its model
/// code stays in the value column.
fn entry_name(entry: &enemy_catalog::Entry) -> Vec<u8> {
    match &entry.name_bytes {
        Some(bytes) => bytes.clone(),
        None if entry.name != entry.model_name => text(&entry.name),
        None => match crate::dev_names::object_entry_label(entry.object_id, &entry.model_name) {
            Some(label) => text(&label),
            None if entry.category == enemy_catalog::Category::Unresolved => {
                text("Unidentified enemy")
            }
            None => text(&entry.name),
        },
    }
}

fn enemy_name(
    gallery: &enemy_gallery::EnemyGallery,
    actor: &enemy_gallery::GalleryActor,
) -> Vec<u8> {
    entry_name(&gallery.catalog.entries[actor.entry])
}

/// A motion's name for the menu. The motion set names its entries with bare
/// codes ("02A"), so a motion is named by the script actions that request
/// it ("appear, idle").
fn motion_title(kind: &enemy_catalog::Kind, index: usize) -> String {
    let names = kind.action_names_for_slot(kind.motions[index].slot);
    match names.as_slice() {
        [] => "Unnamed motion".into(),
        [one] => one.clone(),
        [first, second] => format!("{first}, {second}"),
        [first, second, rest @ ..] => format!("{first}, {second} and {} more", rest.len()),
    }
}

/// The motion set's own code for a motion, with its slot number.
fn motion_code(kind: &enemy_catalog::Kind, index: usize) -> String {
    let motion = &kind.motions[index];
    match motion.name.trim() {
        "" => format!("Slot {}", motion.slot),
        code => format!("{code}, slot {}", motion.slot),
    }
}

/// "12.5 / 48": the frame now showing and the motion's last frame.
fn frame_text(actor: &enemy_gallery::GalleryActor) -> String {
    match actor.timeline() {
        Some(timeline) => format!("{:.1} / {:.0}", actor.frame, timeline.end),
        None => "No motion".into(),
    }
}

/// The two lines above a preview's rows: the enemy and motion, then the
/// frame, speed and play state.
fn preview_info(
    gallery: &enemy_gallery::EnemyGallery,
    actor: Option<&enemy_gallery::GalleryActor>,
) -> Vec<Vec<u8>> {
    let Some(actor) = actor else {
        return vec![text("No enemy selected"), Vec::new()];
    };
    let motion = if actor.battle.is_some() {
        "AI is in control".to_string()
    } else if let Some(choice) = actor.motion_choice {
        format!(
            "{}, {}",
            motion_title(&actor.kind, choice),
            motion_code(&actor.kind, choice)
        )
    } else {
        "Bind pose".into()
    };
    let mut first = enemy_name(gallery, actor);
    first.extend(text(&format!(" - {motion}")));
    let state = if actor.battle.is_some() {
        "AI"
    } else if actor.paused {
        "Paused"
    } else if actor.looping {
        "Playing, looping"
    } else {
        "Playing"
    };
    let second = match actor.timeline() {
        Some(timeline) => format!(
            "Frame {}   {:.0} fps   {:.2}x   {state}",
            frame_text(actor),
            timeline.fps,
            actor.rate
        ),
        None => "Pick a motion on the Motions tab".into(),
    };
    vec![first, text(&second)]
}

/// The Help tab: what each key does and what each page is for. The field
/// hotkeys are the field's (`hud_tick`, `finish`), the
/// game controls its keyboard map (`visual::input`).
const HELP: &[(&str, &[(&str, &str)])] = &[
    (
        "Menu controls",
        &[
            ("Move the cursor", "Arrows / D-pad"),
            ("Select", "Enter, Space / A"),
            ("Back", "Esc, Backspace / B"),
            ("Change tab", "Tab, Left, Right / LB, RB"),
            ("Change a value", "Left, Right / D-pad"),
            ("Jump through a list", "PgUp, PgDn, Home, End"),
            ("Search a long list", "Type letters"),
            ("Help", "F2 / Select"),
            ("Open or close", "F3 / both sticks"),
        ],
    ),
    (
        "Pages",
        &[
            ("Sora", "Restore, level, cheats, items"),
            ("Status details", "Gauges, motion, place, memory"),
            ("Edit settings", "Damage, EXP, speed, turbo"),
            ("Outfits", "Sora, Roxas, Donald, Goofy"),
            ("Crown", "Copper, silver, gold crown"),
            ("Enemies", "Battle enemy, summon, spawn"),
            ("Unused models", "Models the game never uses"),
            ("Enemy Preview", "Play and inspect motions"),
            ("Warp", "Rooms, event jumps, flags"),
            ("System", "Game speed, play time, Tuning"),
            ("Help", "This page"),
        ],
    ),
    (
        "Field hotkeys",
        &[
            ("Collision overlay on or off", "F1"),
            ("Debug menu help", "F2"),
            ("Debug menu", "F3"),
            ("Test blow hit on Sora, no damage", "F4"),
            ("HP -2 / +2, in battle F6 refills", "F5, F6"),
            ("MP -10 / +10, outside battle", "F7, F8"),
            ("Drive +10, outside battle", "F9"),
            ("Refill the Drive gauge", "F11"),
            ("Stand-in party for Drive forms", "F12"),
            ("Leave the test room", "Esc"),
        ],
    ),
    (
        "Game controls",
        &[
            ("Move", "WASD"),
            ("Walk", "hold Left Alt"),
            ("Jump", "Space, Backspace"),
            ("Attack, decide", "Enter, left click"),
            ("Choose a command", "Up, Down, wheel"),
            ("Guard", "Right click, Right Shift"),
            ("Reaction, talk", "F, Right Ctrl"),
            ("Lock on", "R"),
            ("Shortcuts", "hold Left Shift"),
            ("First-person view", "N"),
            ("Turn the camera", "Mouse"),
            ("Recentre the camera", "Middle click, Right Alt"),
            ("Pause menu", "M"),
        ],
    ),
];

fn section(label: &str) -> Row {
    Row {
        label: text(label),
        value: Vec::new(),
        action: Action::Section,
        enabled: false,
    }
}

/// An extension's rows, as the page's own.
fn extension_rows(game: &Game) -> Vec<Row> {
    (hooks().debug_rows)(game)
        .into_iter()
        .map(|r| match r {
            extension::DebugRow::Section(label) => section(label),
            extension::DebugRow::Row {
                label,
                value,
                id,
                enabled,
                steps,
                help,
            } => Row {
                label: text(label),
                value: value.as_deref().map(text).unwrap_or_default(),
                action: Action::Extra { id, steps, help },
                enabled,
            },
        })
        .collect()
}

/// The Sora tab: status, the cheats and the EDIT settings, items, forms,
/// growth and the party models.
fn sora_rows(game: &Game, camp: Option<&CampRes>) -> Vec<Row> {
    let row = |label: &str, action: Action, enabled: bool| Row {
        label: text(label),
        value: Vec::new(),
        action,
        enabled,
    };
    let battle = game.enemy.as_ref();
    let level = battle.map(|b| {
        let level = game.sora.vitals.level;
        (level, (level as usize) < b.sora_levels.len())
    });
    let drive = game.drive.as_ref();
    let form = drive
        .filter(|d| d.active)
        .and_then(|d| FORMS.iter().find(|&&(f, _)| f == d.form))
        .map_or("None", |&(_, name)| name);
    let mut rows = vec![
        section("Status"),
        row("Status details", Action::Page(Page::Status), true),
        row("Restore HP, MP and Drive", Action::Restore, true),
        Row {
            value: level.map_or_else(Vec::new, |(l, _)| text(&format!("Lv {l}"))),
            ..row("Level up", Action::LevelUp, level.is_some_and(|l| l.1))
        },
        Row {
            value: next_bonus(game).map_or_else(Vec::new, |id| text(&format!("No. {id}"))),
            ..row(
                "Bonus level",
                Action::BonusLevel,
                next_bonus(game).is_some(),
            )
        },
        row(
            "Bonus levels",
            Action::Page(Page::Bonuses),
            battle.is_some() && drive.is_some(),
        ),
        row("Knock Sora out", Action::KnockOut, battle.is_some()),
        section("Cheats"),
        Row {
            value: on_off(game.unattended.cheats.invincible),
            ..row("Invincible", Action::ToggleInvincible, battle.is_some())
        },
        Row {
            value: on_off(game.sora.player.abilities.has(enemy_target::SCAN_BIT)),
            ..row(
                "Scan",
                Action::ToggleScan,
                game.sora_record
                    .ability_slots
                    .iter()
                    .any(|s| s & 0x7fff == enemy_target::SCAN_ITEM),
            )
        },
        row("Edit settings", Action::Page(Page::Config), true),
        section("Display"),
        Row {
            value: on_off(game.unattended.perf_overlay),
            ..row("Performance overlay", Action::TogglePerfOverlay, true)
        },
    ];
    rows.extend(extension_rows(game));
    rows.extend([
        section("Items and forms"),
        row(
            "Items",
            Action::Page(Page::Items(None)),
            game.items.is_some() || camp.is_some(),
        ),
        row(
            "Items by category",
            Action::Page(Page::ItemMenu),
            game.items.is_some() || camp.is_some(),
        ),
        row("Magic", Action::Page(Page::Magic), game.magic.is_some()),
        Row {
            value: if drive.is_some() {
                text(form)
            } else {
                Vec::new()
            },
            ..row("Drive form", Action::Page(Page::Forms), drive.is_some())
        },
        row("Growth abilities", Action::Page(Page::Growth), true),
        Row {
            value: text(
                drive
                    .and_then(|d| {
                        let id = d.outfit?;
                        d.src.outfits.iter().find(|o| o.object_id == id)
                    })
                    .map_or("Default", |o| o.label.as_str()),
            ),
            ..row(
                "Outfits",
                Action::Page(Page::Outfits),
                drive.is_some_and(|d| !d.src.outfits.is_empty()),
            )
        },
        row("Capture", Action::Page(Page::Capture), drive.is_some()),
        row(
            "Friend",
            Action::Page(Page::Friends),
            !game.party.is_empty(),
        ),
        Row {
            value: text(match game.unattended.cheats.crown {
                Some(level) => outfit::CROWN_NAMES[usize::from(level).min(3)],
                None => "Proofs",
            }),
            ..row("Crown", Action::Page(Page::Crown), drive.is_some())
        },
        row(
            "Give all puzzle pieces",
            Action::PuzzlePieces,
            camp.is_some(),
        ),
        row(
            "Unlock everything",
            Action::UnlockAll,
            game.party_state.party_reload.is_some(),
        ),
    ]);
    rows
}

/// The System tab: game speed, play time and Tuning.
fn system_tab_rows(menu: &DebugMenu, game: &Game) -> Vec<Row> {
    let mut list = status::system_rows(menu, game);
    list.extend([
        section("Values"),
        Row {
            label: text("Tuning"),
            value: Vec::new(),
            action: Action::Page(Page::Tuning),
            enabled: true,
        },
    ]);
    list
}

/// The Warp tab's event lists, from the install's `dbg/` files.
fn warp_event_rows() -> Vec<Row> {
    let named = crate::dev_names::names().is_some_and(|n| !n.is_empty());
    let open = |label: &str, page: Page| Row {
        label: text(label),
        value: Vec::new(),
        action: Action::Page(page),
        enabled: named,
    };
    vec![
        section("Events"),
        open("Event jumps", Page::LocalWorlds),
        open("Missions", Page::MissionWorlds),
        open("Story flags", Page::ProgressWorlds),
        open("Mission signals", Page::Signals),
        Row {
            label: text("Story chain"),
            value: Vec::new(),
            action: Action::Page(Page::StoryParts),
            enabled: true,
        },
    ]
}

/// The items of an ITEM category (none: every named item).
fn item_rows(group: Option<u8>, game: &Game, camp: Option<&CampRes>) -> Vec<Row> {
    let Some(c) = camp else {
        return match group {
            None => item_list(None, game)
                .into_iter()
                .map(|(id, name)| Row {
                    label: name,
                    value: text(&stock_of(game, camp, id).to_string()),
                    action: Action::Item(id),
                    enabled: true,
                })
                .collect(),
            Some(_) => Vec::new(),
        };
    };
    let kinds = group.map(|g| ITEM_GROUPS[usize::from(g) % ITEM_GROUPS.len()].1);
    let mut list = Vec::new();
    let mut heading = None;
    for r in &c.source.items.table {
        if kinds.is_some_and(|k| !k.contains(&r.kind)) || !r.name.iter().any(|&b| b >= 0x20) {
            continue;
        }
        if kinds.is_some_and(|k| k.len() > 1) && heading != Some(r.kind) {
            heading = Some(r.kind);
            list.push(section(kind_heading(r.kind)));
        }
        list.push(Row {
            label: r.name.clone(),
            value: text(&stock_of(game, camp, r.id).to_string()),
            action: Action::Item(r.id),
            enabled: true,
        });
    }
    list
}

/// The items whose icon (03system ITEM +0x17) is `icon`.
fn icon_item_rows(icon: u8, game: &Game, camp: Option<&CampRes>) -> Vec<Row> {
    let Some(c) = camp else { return Vec::new() };
    c.source
        .items
        .table
        .iter()
        .filter(|r| r.icon == icon && r.name.iter().any(|&b| b >= 0x20))
        .map(|r| Row {
            label: r.name.clone(),
            value: text(&stock_of(game, camp, r.id).to_string()),
            action: Action::Item(r.id),
            enabled: true,
        })
        .collect()
}

/// The ITEM page: the categories, then the spell and growth pages.
fn item_menu_rows(game: &Game, camp: Option<&CampRes>) -> Vec<Row> {
    let usable = game.items.is_some() || camp.is_some();
    let open = |label: &str, page: Page, value: String, enabled: bool| Row {
        label: text(label),
        value: text(&value),
        action: Action::Page(page),
        enabled,
    };
    let mut list = vec![
        Row {
            label: text("Fill every item"),
            value: Vec::new(),
            action: Action::FillItems,
            enabled: usable,
        },
        section("Categories"),
    ];
    for (g, (label, kinds)) in ITEM_GROUPS.iter().enumerate() {
        let count = camp.map_or(0, |c| {
            c.source
                .items
                .table
                .iter()
                .filter(|r| kinds.contains(&r.kind) && r.name.iter().any(|&b| b >= 0x20))
                .count()
        });
        list.push(open(
            label,
            Page::Items(Some(g as u8)),
            count.to_string(),
            count > 0,
        ));
    }
    if let Some(c) = camp {
        list.push(section("By icon"));
        for (icon, name) in data::openkh_names::icons() {
            let count = c
                .source
                .items
                .table
                .iter()
                .filter(|r| r.icon == icon && r.name.iter().any(|&b| b >= 0x20))
                .count();
            if count > 0 {
                list.push(open(
                    &data::openkh_names::ascii(name),
                    Page::IconItems(icon),
                    count.to_string(),
                    true,
                ));
            }
        }
    }
    list.extend([
        open("All items", Page::Items(None), String::new(), usable),
        section("Magic and growth"),
        open("Magic", Page::Magic, String::new(), game.magic.is_some()),
        open("Growth abilities", Page::Growth, String::new(), true),
    ]);
    list
}

/// The Enemies tab: the battle enemy, the object spawner by type (the
/// original menu's OBJENTRY), the unused models, the enemy gallery and the
/// summoned enemies.
fn objentry_rows(menu: &DebugMenu, game: &Game, gallery: &enemy_gallery::EnemyGallery) -> Vec<Row> {
    use enemy_catalog::Category;
    let battle = game.enemy.as_ref();
    let row = |label: &str, action: Action, enabled: bool| Row {
        label: text(label),
        value: Vec::new(),
        action,
        enabled,
    };
    let mut list = vec![
        section("Battle enemy"),
        row(
            "Defeat battle target",
            Action::DefeatBattleTarget,
            battle.is_some_and(|b| b.enemy.alive()),
        ),
        row(
            "Respawn battle target",
            Action::RespawnBattleTarget,
            battle.is_some(),
        ),
        Row {
            value: on_off(game.unattended.cheats.enemy_frozen),
            ..row("Freeze enemies", Action::ToggleFreezeBattleTarget, true)
        },
        section("Spawn objects"),
        Row {
            value: text(&objects::COUNTS[menu.spawn_count].to_string()),
            ..row("Spawn count", Action::SpawnCount, true)
        },
    ];
    let records = objects::records(&gallery.source);
    list.push(Row {
        value: text(&records.len().to_string()),
        ..row(
            "ALL",
            Action::Page(Page::Objects(objects::ALL)),
            !records.is_empty(),
        )
    });
    for t in 0..objects::TYPES.len() as u8 {
        let count = records.iter().filter(|r| r.object_type == t).count();
        if count > 0 {
            list.push(Row {
                value: text(&count.to_string()),
                ..row(objects::type_name(t), Action::Page(Page::Objects(t)), true)
            });
        }
    }
    list.push(Row {
        value: text(&unused::MODELS.len().to_string()),
        ..row("Unused models", Action::Page(Page::Unused), true)
    });
    list.push(section("Summon"));
    list.extend(
        [Category::Heartless, Category::Nobody, Category::Unresolved]
            .into_iter()
            .map(|category| {
                let count = gallery
                    .catalog
                    .entries
                    .iter()
                    .filter(|e| e.category == category)
                    .count();
                Row {
                    value: text(&count.to_string()),
                    ..row(
                        category.label(),
                        Action::Page(Page::Roster(category)),
                        count > 0,
                    )
                }
            }),
    );
    let selected = gallery.selected_actor();
    list.extend([
        section("Summoned"),
        Row {
            value: text(&format!(
                "{} / {}",
                gallery.actors.len(),
                enemy_gallery::MAX_ACTORS
            )),
            ..row(
                "Summoned enemies",
                Action::Page(Page::Actors),
                !gallery.actors.is_empty(),
            )
        },
        Row {
            value: selected.map_or_else(|| text("None"), |a| enemy_name(gallery, a)),
            ..row(
                "Animation preview",
                Action::Page(Page::Preview(PreviewTab::Playback)),
                selected.is_some(),
            )
        },
        row(
            "Remove everything spawned",
            Action::ClearActors,
            !gallery.actors.is_empty(),
        ),
    ]);
    list
}

/// One objentry type's records (or every record).
fn object_rows(t: u8, gallery: &enemy_gallery::EnemyGallery) -> Vec<Row> {
    objects::records(&gallery.source)
        .iter()
        .enumerate()
        .filter(|(_, r)| t == objects::ALL || r.object_type == t)
        .map(|(i, r)| {
            let model = objects::model(r);
            Row {
                label: text(&objects::label(r)),
                value: text(&match unused::failure(&model) {
                    Some(_) => "Failed to load".into(),
                    None if model.is_empty() => "No model".into(),
                    None => format!("{} {}", r.object_id, model.replace('_', " ")),
                }),
                action: Action::SpawnObject(i as u16),
                enabled: !model.is_empty(),
            }
        })
        .collect()
}

/// The Warp tab: this world's start, the boss fights, the event lists and
/// the worlds.
fn map_jump_rows(menu: &DebugMenu, area: Option<&AreaRes>) -> Vec<Row> {
    let row = |label: &str, action: Action, enabled: bool| Row {
        label: text(label),
        value: Vec::new(),
        action,
        enabled,
    };
    let Some(area) = area else {
        let mut list = vec![
            section("Warp"),
            row("Warping needs a game room loaded", Action::Info, false),
        ];
        list.extend(warp_event_rows());
        return list;
    };
    let busy = area.transition.is_some() || area.pending.is_some();
    let (world, here) = (area.current.world, area.current.area);
    let code = data::worlds::code_or_zz(world);
    let saved = crate::launcher::field_start(code).map(|_| {
        menu.saved
            .map_or_else(|| text("Default"), |(n, _)| text(&format!("{code}{n:02}")))
    });
    let mut list = vec![
        section("This world"),
        Row {
            value: saved.clone().unwrap_or_default(),
            ..row(
                &format!("Start here next launch: {code}{here:02}"),
                Action::SaveStart,
                saved.is_some(),
            )
        },
        row("Boss fights", Action::Page(Page::Bosses), !busy),
    ];
    list.extend(warp_event_rows());
    list.push(section("Worlds"));
    list.extend(
        (0..data::worlds::count() as u8)
            .filter(|&w| !area.source.rooms(w).is_empty())
            .map(|w| Row {
                value: if w == world {
                    text("Here")
                } else {
                    text(&format!("{} rooms", area.source.rooms(w).len()))
                },
                ..row(area::world_name(w), Action::Page(Page::Rooms(w)), !busy)
            }),
    );
    list
}

/// The Unused page: wear where Outfits can, otherwise spawn.
fn unused_rows(game: &Game, gallery: &enemy_gallery::EnemyGallery) -> Vec<Row> {
    let installed = unused::installed(&gallery.source);
    let outfits = game.drive.as_ref().map(|d| &d.src.outfits);
    unused::MODELS
        .iter()
        .zip(installed)
        .enumerate()
        .map(|(i, (&(model, label), &found))| {
            let wear = outfits.is_some_and(|o| o.iter().any(|o| o.model == model));
            let held = crate::keyblade_model::held().as_deref() == Some(model);
            Row {
                label: text(label),
                value: text(&if unused::failure(model).is_some() {
                    format!("{model} failed to load")
                } else if !found {
                    format!("{model} not in install")
                } else if held {
                    format!("{model} held")
                } else if unused::keyblade(model) {
                    format!("{model} hold")
                } else if wear {
                    format!("{model} wear")
                } else {
                    model.to_string()
                }),
                action: Action::Unused(i as u8),
                enabled: found,
            }
        })
        .collect()
}

/// The Tuning page: its blocks, then Reset.
fn tuning_rows(game: &Game, gallery: &enemy_gallery::EnemyGallery) -> Vec<Row> {
    use tuning::Block;
    let open = |block: Block, enabled: bool| Row {
        label: text(&block.title()),
        value: Vec::new(),
        action: Action::Page(Page::Tune(block)),
        enabled,
    };
    let (levels, magi) = tuning::counts(game);
    let mut list = vec![
        section("Player"),
        open(Block::Prty, true),
        open(Block::Sstm, true),
        open(Block::Plyr, gallery.target_params.is_some()),
        section("Growth abilities"),
    ];
    list.extend(
        (1..=levels)
            .filter(|&l| game.sora.player.fmab.rows()[l - 1].is_some())
            .map(|l| open(Block::Fmab(l as u8), true)),
    );
    list.push(section("Magic"));
    list.extend((0..magi).map(|r| open(Block::Magi(r as u16), true)));
    list.extend([
        section("Reset"),
        Row {
            label: text("Back to the game's values"),
            value: Vec::new(),
            action: Action::ResetTuning,
            enabled: true,
        },
    ]);
    list
}

/// One Tuning block's values.
fn tune_rows(block: tuning::Block, game: &Game, gallery: &enemy_gallery::EnemyGallery) -> Vec<Row> {
    (0..block.len())
        .map(|index| {
            let field = tuning::Field { block, index };
            let value = tuning::get(field, game, gallery);
            Row {
                label: text(&block.label(index)),
                value: text(&value.map_or_else(|| "-".into(), |v| v.text())),
                action: Action::Tune(field),
                enabled: value.is_some(),
            }
        })
        .collect()
}

fn rows(
    page: Page,
    menu: &DebugMenu,
    game: &Game,
    area: Option<&AreaRes>,
    camp: Option<&CampRes>,
    gallery: &enemy_gallery::EnemyGallery,
) -> Vec<Row> {
    let row = |label: &str, action: Action, enabled: bool| Row {
        label: text(label),
        value: Vec::new(),
        action,
        enabled,
    };
    match page {
        Page::Home(HomeTab::Sora) => sora_rows(game, camp),
        Page::Home(HomeTab::Enemies) => objentry_rows(menu, game, gallery),
        Page::Home(HomeTab::Warp) => map_jump_rows(menu, area),
        Page::Home(HomeTab::System) => system_tab_rows(menu, game),
        Page::Status => status::status_rows(menu, game, area),
        Page::Config => status::config_rows(game),
        Page::LocalWorlds => field::local_worlds(),
        Page::LocalSet(w) => field::local_set(w, area),
        Page::ProgressWorlds => field::progress_worlds(),
        Page::Progress(w) => field::progress(w, area),
        Page::Signals => field::signals(),
        Page::MissionWorlds => field::mission_worlds(),
        Page::Missions(w) => field::missions(w, area),
        Page::ItemMenu => item_menu_rows(game, camp),
        Page::Items(group) => item_rows(group, game, camp),
        Page::Objects(t) => object_rows(t, gallery),
        Page::Unused => unused_rows(game, gallery),
        Page::Tuning => tuning_rows(game, gallery),
        Page::Tune(block) => tune_rows(block, game, gallery),
        Page::Bonuses => status::bonus_rows(game),
        Page::StoryParts => field::story_parts(area),
        Page::StoryPart(p) => field::story_part(p, area),
        Page::IconItems(icon) => icon_item_rows(icon, game, camp),
        Page::Capture => bodies::capture_rows(game, gallery),
        Page::Friends => bodies::friend_rows(game),
        Page::FriendBodies(character) => bodies::friend_body_rows(character, game, gallery),
        Page::Home(HomeTab::Help) => HELP
            .iter()
            .flat_map(|&(heading, entries)| {
                std::iter::once(section(heading)).chain(entries.iter().map(|&(what, keys)| Row {
                    value: text(keys),
                    ..row(what, Action::Info, true)
                }))
            })
            .collect(),
        Page::Magic => {
            let mut list = vec![section("Spells")];
            let Some(mg) = game.magic.as_ref() else {
                return list;
            };
            for (t, name) in SPELLS.iter().enumerate() {
                let level = mg.levels[t];
                // The tier's own name, as the command menu shows it; a spell
                // Sora lacks is named by its first tier.
                let label = mg
                    .command_at(t as u8, level.max(1))
                    .and_then(|c| mg.src.names.get(&c))
                    .filter(|n| n.iter().any(|&b| b >= 0x20))
                    .cloned()
                    .unwrap_or_else(|| text(name));
                list.push(Row {
                    label,
                    value: text(&if level == 0 {
                        "Not owned".to_owned()
                    } else {
                        format!("Tier {level} / {MAX_SPELL}")
                    }),
                    action: Action::Spell(t as u8),
                    enabled: true,
                });
            }
            list
        }
        Page::Forms => {
            let drive = game.drive.as_ref();
            let idle = drive.is_some_and(|d| !d.active && d.change.is_none());
            let current = drive.filter(|d| d.active).map(|d| d.form);
            let mut list = vec![section("Forms")];
            list.extend(FORMS.iter().map(|&(form, name)| Row {
                value: if current == Some(form) {
                    text("Active")
                } else {
                    Vec::new()
                },
                ..row(name, Action::Form(form), idle)
            }));
            list.push(row(
                "Revert",
                Action::Form(0),
                drive.is_some_and(|d| d.active && d.change.is_none()),
            ));
            list
        }
        Page::Growth => {
            let mut list = vec![section("Growth abilities")];
            list.extend(
                game.sora_record
                    .ability_source
                    .inventory
                    .growth
                    .iter()
                    .enumerate()
                    .filter_map(|(family, tiers)| {
                        let slot = game
                            .sora_record
                            .ability_slots
                            .iter()
                            .find(|s| tiers.contains(&(**s & 0x7fff)))?;
                        let id = *slot & 0x7fff;
                        let label = camp
                            .and_then(|c| c.source.items.table.iter().find(|r| r.id == id))
                            .map(|r| r.name.clone())
                            .unwrap_or_else(|| text(&format!("Growth {}", family + 1)));
                        Some(Row {
                            label,
                            value: on_off(*slot & 0x8000 != 0),
                            action: Action::Growth(family),
                            enabled: true,
                        })
                    }),
            );
            list
        }
        Page::Outfits => {
            let Some(d) = game.drive.as_ref() else {
                return vec![row("Outfits need Drive forms loaded", Action::Info, false)];
            };
            let free = d.change.is_none();
            let mut list = vec![Row {
                value: if d.outfit.is_none() {
                    text("Worn")
                } else {
                    Vec::new()
                },
                ..row("Default Sora", Action::Outfit(None), free)
            }];
            let mut heading = None;
            for outfit in &d.src.outfits {
                if heading != Some(outfit.group) {
                    heading = Some(outfit.group);
                    list.push(section(outfit.group.label()));
                }
                // A member's rows need that member in the room.
                let owner = outfit.group.member().map(|character| {
                    game.party
                        .iter()
                        .find(|m| m.kind.member.character == character)
                });
                let (worn, usable) = match owner {
                    None => (d.outfit == Some(outfit.object_id), free),
                    Some(None) => (false, false),
                    Some(Some(m)) => (m.kind.name == outfit.model, m.reload.is_none()),
                };
                list.push(Row {
                    value: text(&if worn {
                        "Worn".to_owned()
                    } else {
                        outfit.model.replace('_', " ")
                    }),
                    ..row(
                        &outfit.label,
                        Action::Outfit(Some(outfit.object_id)),
                        usable,
                    )
                });
            }
            list
        }
        Page::Crown => {
            let on_model = outfit::wears_crown(game);
            let picked = |choice: Option<u8>| {
                if game.unattended.cheats.crown == choice {
                    text("Chosen")
                } else {
                    Vec::new()
                }
            };
            let mut list = vec![
                section("Crown"),
                Row {
                    value: picked(None),
                    ..row("Follow the Proofs held", Action::Crown(None), on_model)
                },
            ];
            list.extend(
                outfit::CROWN_NAMES
                    .iter()
                    .zip(0u8..)
                    .map(|(&name, level)| Row {
                        value: picked(Some(level)),
                        ..row(name, Action::Crown(Some(level)), on_model)
                    }),
            );
            list.push(section("Proofs"));
            for id in outfit::PROOFS {
                let label = camp
                    .and_then(|c| c.source.items.table.iter().find(|r| r.id == id))
                    .map_or_else(|| text(&format!("Item {id}")), |r| r.name.clone());
                list.push(Row {
                    label,
                    value: text(&stock_of(game, camp, id).to_string()),
                    action: Action::Item(id),
                    enabled: game.items.is_some() || camp.is_some(),
                });
            }
            if !on_model {
                list.push(section("This model has no crown"));
            }
            list
        }
        Page::Roster(category) => gallery
            .catalog
            .entries
            .iter()
            .enumerate()
            .filter(|(_, e)| e.category == category)
            .map(|(index, e)| Row {
                label: entry_name(e),
                value: text(&if !e.model_available {
                    "No model".to_string()
                } else if !e.motions_available {
                    "No motions".to_string()
                } else if e.name_bytes.is_none() {
                    e.model_name.replace('_', " ")
                } else {
                    String::new()
                }),
                action: Action::Summon(index),
                enabled: e.model_available,
            })
            .collect(),
        Page::Actors => gallery
            .actors
            .iter()
            .map(|actor| {
                let mut label = enemy_name(gallery, actor);
                label.extend(text(&format!(" No. {}", actor.id)));
                Row {
                    label,
                    value: text(&match actor.motion_choice {
                        Some(choice) => motion_title(&actor.kind, choice),
                        None => "Bind pose".into(),
                    }),
                    action: Action::SelectActor(actor.id),
                    enabled: true,
                }
            })
            .collect(),
        Page::Preview(tab) => {
            let Some(actor) = gallery.selected_actor() else {
                return vec![row("Summon an enemy first", Action::Info, false)];
            };
            let controllable = actor.battle.is_none();
            let playable = controllable && actor.timeline().is_some();
            match tab {
                PreviewTab::Playback => {
                    let length = actor.timeline().map_or_else(String::new, |t| {
                        format!("{:.0} frames, {:.2} s", t.length(), t.seconds())
                    });
                    vec![
                        section("Play"),
                        Row {
                            value: text(if actor.paused { "Paused" } else { "Playing" }),
                            ..row("Play / pause", Action::PlayPause, playable)
                        },
                        row("Step forward one frame", Action::StepFrame(true), playable),
                        row("Step back one frame", Action::StepFrame(false), playable),
                        Row {
                            value: text(&frame_text(actor)),
                            ..row("Go to frame", Action::GoToFrame, playable)
                        },
                        section("Jump"),
                        row("Jump to start", Action::JumpToPercent(0), playable),
                        row("Jump to middle", Action::JumpToPercent(50), playable),
                        row("Jump to end", Action::JumpToPercent(100), playable),
                        row("Replay from start", Action::Replay, playable),
                        section("Settings"),
                        Row {
                            value: on_off(actor.looping),
                            ..row("Loop", Action::ToggleLoop, playable)
                        },
                        Row {
                            value: text(&format!("{:.2}x", actor.rate)),
                            ..row("Playback speed", Action::PlaybackSpeed, playable)
                        },
                        Row {
                            value: text(&length),
                            ..row("Length", Action::Info, false)
                        },
                    ]
                }
                PreviewTab::Motions => actor
                    .kind
                    .motions
                    .iter()
                    .enumerate()
                    .map(|(index, motion)| Row {
                        label: text(&motion_title(&actor.kind, index)),
                        value: text(&if motion.status.is_some() {
                            "Unavailable".to_string()
                        } else if actor.motion_choice == Some(index) {
                            "Playing".to_string()
                        } else {
                            motion_code(&actor.kind, index)
                        }),
                        action: Action::PlayMotion(index),
                        enabled: controllable && motion.status.is_none(),
                    })
                    .collect(),
                PreviewTab::Actions => actor
                    .kind
                    .action_choices()
                    .into_iter()
                    .map(|(label, index)| Row {
                        label: text(&label),
                        value: text(if actor.motion_choice == Some(index) {
                            "Playing"
                        } else {
                            ""
                        }),
                        action: Action::PlayMotion(index),
                        enabled: controllable && actor.kind.motions[index].status.is_none(),
                    })
                    .collect(),
                PreviewTab::View => vec![
                    section("Overlays"),
                    Row {
                        value: on_off(gallery.overlays.skeleton),
                        ..row("Skeleton", Action::ToggleSkeleton, true)
                    },
                    Row {
                        value: on_off(gallery.overlays.hide_model),
                        ..row("Hide model", Action::ToggleHideModel, true)
                    },
                    Row {
                        value: on_off(game.unattended.show_collision),
                        ..row("Collision overlay", Action::ToggleCollisionOverlay, true)
                    },
                    section("Motion"),
                    Row {
                        value: on_off(actor.apply_root),
                        ..row("Root motion", Action::ToggleRootMotion, controllable)
                    },
                ],
                PreviewTab::Enemy => vec![
                    section("Battle"),
                    Row {
                        value: text(&actor.battle.as_ref().map_or_else(
                            || "Preview only".into(),
                            |b| format!("HP {} {}", b.brain.hp(), b.brain.description()),
                        )),
                        ..row(
                            "Enable AI and combat",
                            Action::EnableBattle,
                            actor.battle.is_none()
                                && super::enemy_battle::supported(
                                    &gallery.catalog.entries[actor.entry],
                                ),
                        )
                    },
                    Row {
                        value: text(&actor.battle.as_ref().map_or_else(String::new, |b| {
                            let id = b.assets.enmp_id;
                            match data::openkh_names::enemy(id) {
                                Some(name) => {
                                    format!("ENMP {id} {}", data::openkh_names::ascii(name))
                                }
                                None => format!("ENMP {id}"),
                            }
                        })),
                        ..row("Stats sheet", Action::Info, actor.battle.is_some())
                    },
                    row(
                        "Defeat this enemy",
                        Action::DefeatSummoned,
                        actor.battle.is_some(),
                    ),
                    row(
                        "Respawn this enemy",
                        Action::RespawnSummoned,
                        actor.battle.is_some(),
                    ),
                    section("Enemy"),
                    row("Remove this enemy", Action::RemoveActor, true),
                    row("Choose another enemy", Action::Page(Page::Actors), true),
                ],
            }
        }
        Page::Bosses => {
            let busy = area.is_none_or(|a| a.transition.is_some() || a.pending.is_some());
            let mut list = Vec::new();
            let mut index = 0;
            for (group, fights) in crate::sandbox::BOSSES {
                list.push(section(group));
                for b in fights {
                    list.push(Row {
                        value: text(&format!("{}{:02}", b.world, b.area)),
                        ..row(b.name, Action::BossWarp(index), !busy)
                    });
                    index += 1;
                }
            }
            list
        }
        Page::Rooms(world) => {
            let Some(area) = area else {
                return Vec::new();
            };
            let code = data::worlds::code_or_zz(world);
            let current = (area.current.world, area.current.area);
            area.source
                .rooms(world)
                .iter()
                .map(|&room| Row {
                    label: area
                        .source
                        .place_name(world, room)
                        .cloned()
                        .unwrap_or_else(|| text(&format!("Room {room:02}"))),
                    value: if (world, room) == current {
                        text("Here")
                    } else if data::worlds::of_game(world) {
                        text(&format!("{code}{room:02}"))
                    } else {
                        // A made world's room by the world's own name
                        // (its file code holds for this run only).
                        text(&data::worlds::room_name(world, room))
                    },
                    action: Action::Warp(world, room),
                    enabled: (world, room) != current,
                })
                .collect()
        }
    }
}

/// `rows`, narrowed to the ones containing the typed search (section
/// headings go while a search is typed).
fn listed(
    menu: &DebugMenu,
    game: &Game,
    area: Option<&AreaRes>,
    camp: Option<&CampRes>,
    gallery: &enemy_gallery::EnemyGallery,
) -> Vec<Row> {
    let mut list = rows(menu.page, menu, game, area, camp, gallery);
    if menu.page.searchable() && !menu.search.is_empty() {
        list.retain(|row| {
            let words = format!("{} {}", plain(&row.label), plain(&row.value));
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

/// What a newly shown page needs: Warp reads the world's saved start, and
/// the current world's rooms open on the current room.
fn arrive(menu: &mut DebugMenu, area: Option<&AreaRes>) {
    let Some(area) = area else { return };
    match menu.page {
        Page::Home(HomeTab::Warp) => {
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
    match action {
        Action::Info | Action::Section => None,
        Action::ToggleScan => {
            let enabled = !game.sora.player.abilities.has(enemy_target::SCAN_BIT);
            Some(match enemy_target::set_scan(game, camp, enabled) {
                Ok(()) => format!("Scan {}", if enabled { "on" } else { "off" }),
                Err(e) => e,
            })
        }
        Action::EnableBattle => {
            gallery.queue_battle();
            Some("Loading source AI and combat".into())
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
        Action::KnockOut => {
            // Sora's HP reaches 0: the DEAD motion and the game over.
            let Game {
                sora, clips, enemy, ..
            } = game;
            enemy.as_ref()?;
            sora.vitals.hp = 0;
            sora.player.die(clips);
            menu.open = false;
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
            menu.open = false;
            bodies::capture(game, &record)
        }
        Action::Friend(character, index) => {
            let record = objects::records(&gallery.source)
                .get(usize::from(index))?
                .clone();
            menu.open = false;
            Some(bodies::befriend(game, character, &record))
        }
        Action::ToggleInvincible => {
            game.unattended.cheats.invincible = !game.unattended.cheats.invincible;
            None
        }
        Action::ToggleFreezeBattleTarget => {
            game.unattended.cheats.enemy_frozen = !game.unattended.cheats.enemy_frozen;
            None
        }
        Action::DefeatBattleTarget => {
            game.enemy.as_mut()?.enemy.defeat();
            Some("Enemy defeated".into())
        }
        Action::RespawnBattleTarget => {
            game.enemy.as_mut()?.enemy.respawn();
            Some("Enemy respawned".into())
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
                    menu.open = false;
                }
                return None;
            }
            if active {
                return None;
            }
            // A full gauge gives the form its full time.
            game.sora.player.drive.refill();
            drive_room::start_change(game, form);
            menu.open = false;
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
            menu.open = false;
            Some("Loading the outfit".into())
        }
        Action::Crown(level) => {
            game.unattended.cheats.crown = level;
            None
        }
        Action::Summon(entry) => {
            let from = Vec3::from_array(game.sora.player.position);
            let yaw = game.sora.player.yaw;
            let at = from + Quat::from_rotation_y(yaw) * Vec3::new(0., 0., 350.);
            gallery.queue_summon(entry, at, yaw + std::f32::consts::PI);
            menu.open = false;
            Some("Loading selected enemy".into())
        }
        Action::SelectActor(id) => {
            gallery.select(id);
            menu.slide_to(Page::Preview(PreviewTab::Playback), 0, 1.);
            None
        }
        // The menu stays open: the motion plays behind it.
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
            Some("Summons cleared".into())
        }
        Action::LocalJump(..)
        | Action::MissionJump(..)
        | Action::Flag(_)
        | Action::Signal(_)
        | Action::StoryHop(_) => field::act(action, menu, game, area),
        Action::SpawnCount => {
            let at = menu.spawn_count as i32 + step;
            menu.spawn_count = at.clamp(0, objects::COUNTS.len() as i32 - 1) as usize;
            None
        }
        Action::SpawnObject(index) => {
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
            let n = objects::spawn(gallery, entry, objects::COUNTS[menu.spawn_count], from, yaw);
            menu.open = false;
            Some(format!("Spawning {n} x {}", objects::label(&record)))
        }
        Action::Unused(index) => {
            let &(model, label) = unused::MODELS.get(usize::from(index))?;
            if unused::keyblade(model) {
                let d = game.drive.as_mut()?;
                let back = crate::keyblade_model::held().as_deref() == Some(model);
                d.hold_keyblade((!back).then_some(model));
                menu.open = false;
                return Some(if back {
                    "Back to the equipped Keyblade".into()
                } else {
                    format!("Sora holds {label}")
                });
            }
            let worn = game
                .drive
                .as_ref()
                .and_then(|d| d.src.outfits.iter().find(|o| o.model == model).cloned());
            if let Some(o) = worn {
                outfit::wear(game, &o);
                menu.open = false;
                return Some(format!("Wearing {label}"));
            }
            unused::retry(model);
            let record = objects::records(&gallery.source)
                .iter()
                .find(|r| objects::model(r) == model)
                .cloned();
            let entry = match record.map(|r| objects::entry_index(gallery, &r)) {
                Some(Ok(entry)) => entry,
                _ => match gallery
                    .catalog
                    .entries
                    .iter()
                    .position(|e| e.model_name == model && e.object_id == 0)
                {
                    Some(entry) => entry,
                    None => {
                        let found = unused::installed(&gallery.source)[usize::from(index)];
                        gallery
                            .catalog
                            .entries
                            .push(unused::bare_entry(model, label, found));
                        gallery.catalog.entries.len() - 1
                    }
                },
            };
            let (from, yaw) = (
                Vec3::from_array(game.sora.player.position),
                game.sora.player.yaw,
            );
            objects::spawn(gallery, entry, 1, from, yaw);
            menu.open = false;
            Some(format!("Spawning {label}"))
        }
        Action::Setting(setting) => {
            setting.change(step);
            if setting == config::Setting::FreeAbility {
                drive_room::rebuild_abilities(game, None);
            }
            None
        }
        Action::FreeAbility => Some(status::free_ability(game, camp)),
        Action::ResetConfig => {
            player::debug_config::reset();
            game.unattended.cheats.enemy_frozen = false;
            Some("EDIT settings back to the game's".into())
        }
        Action::GameSpeed | Action::PlayTime => {
            status::system_act(action, step, menu, game);
            None
        }
        Action::Tune(field) => {
            tuning::nudge(field, step, game, gallery);
            None
        }
        Action::ResetTuning => {
            menu.tuning.clone()?.restore(game, gallery);
            Some("Tuning values back to the game's".into())
        }
        Action::Warp(world, room) => {
            let area = area?;
            if area.transition.is_some() || area.pending.is_some() {
                return None;
            }
            warp_to(area, (world, room, 0));
            menu.open = false;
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
            menu.open = false;
            None
        }
    }
}

/// Starts the fade to `target`, a room with its entrance.
/// [Test aid] `KH2RW_DEBUG_WARP_PAGE=<tick>[:<world>]`: from that tick an
/// unattended run shows the menu's Warp tab, or with a world (its number,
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
            None => menu.go_to(Page::Home(HomeTab::Warp), 0),
        }
    }
    true
}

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

/// The row to start on when a tab opens: on the preview, the motion now
/// playing.
fn tab_row(
    page: Page,
    menu: &DebugMenu,
    game: &Game,
    area: Option<&AreaRes>,
    camp: Option<&CampRes>,
    gallery: &enemy_gallery::EnemyGallery,
) -> usize {
    let list = rows(page, menu, game, area, camp, gallery);
    let playing = gallery.selected_actor().and_then(|a| a.motion_choice);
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
    key_events: MessageReader<'w, 's, KeyboardInput>,
    time: Res<'w, Time>,
    real: Res<'w, Time<Real>>,
    clock: Res<'w, visual::smoothing::TickClock>,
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
    diagnostics: Option<Res<'w, bevy::diagnostic::DiagnosticsStore>>,
    /// The game speed last given to `Time<Virtual>`.
    speed_set: Local<'s, Option<usize>>,
}

/// Opens, drives and closes the menu (Update, so presses are not missed
/// between fixed ticks).
pub fn tick(params: TickParams) {
    let TickParams {
        mut keys,
        mut key_events,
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
        diagnostics,
        mut speed_set,
    } = params;
    let typed: Vec<char> = key_events
        .read()
        .filter(|event| event.state == ButtonState::Pressed)
        .filter_map(|event| match &event.logical_key {
            Key::Character(characters) => Some(characters.chars().collect::<Vec<_>>()),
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
    if game.unattended.autoplay.is_some() {
        world_player_tour::tick(&mut game, area.as_deref_mut());
        if game.tours.enemy {
            enemy_tour::show_page(game.unattended.captures_taken, &mut menu, &mut gallery);
        }
        let warp_page = warp_page_aid(game.tick, &mut menu);
        if (game.tours.enemy || game.outfit_tour.is_some() || warp_page)
            && (menu.open || menu.view != View::default())
        {
            menu.settle_motion();
            menu.view = build_view(&mut menu, &game, area.as_deref(), camp.as_deref(), &gallery);
            if let Some(h) = hud.as_deref_mut() {
                h.updated = true;
            }
        }
        // (The Warp page aid shows the page without the menu's pause:
        // the run's ticks, and its captures, go on.)
        if warp_page {
            menu.open = false;
        }
        return;
    }
    let menu = &mut *menu;
    // CONFIG's Drive any time: the gauge stays full outside a form.
    if player::debug_config::on(&player::debug_config::DRIVE_ANY_TIME)
        && game
            .drive
            .as_ref()
            .is_some_and(|d| !d.active && d.change.is_none())
    {
        game.sora.player.drive.refill();
    }
    // SYSTEM's game speed, given once each time it changes (the host sets
    // 1 between parts).
    if *speed_set != Some(menu.game_speed) {
        if menu.game_speed != status::NORMAL_SPEED || speed_set.is_some() {
            virt.set_relative_speed(status::SPEEDS[menu.game_speed]);
        }
        *speed_set = Some(menu.game_speed);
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
    let mut sounds = Vec::new();
    // Esc backs out of the menu; the room must not also take it as exit.
    if was_open {
        keys.clear_just_pressed(KeyCode::Escape);
    }
    if !menu.open {
        let blocked = camp.as_ref().is_some_and(|c| c.menu_up()) || game.talking;
        if (input.toggle || input.help) && !blocked {
            menu.open = true;
            sounds.push(SOUND_OPEN);
            if input.help {
                menu.go_to(Page::Home(HomeTab::Help), 0);
            } else {
                menu.reopen(gallery.selected_actor().is_some());
            }
            arrive(menu, area.as_deref());
        }
    } else if input.toggle {
        menu.open = false;
        sounds.push(SOUND_CLOSE);
    } else {
        // The pad's Select / View button opens Help while the menu is up.
        let help = input.help
            || pads
                .iter()
                .any(|(p, _)| p.just_pressed(GamepadButton::Select));
        // Typed letters narrow the list; Backspace and Esc take them back
        // before they leave the page.
        let mut back = input.back;
        if menu.page.searchable() {
            let before = menu.search.clone();
            for c in typed.iter().copied().filter(|&c| searchable_char(c)) {
                if menu.search.len() < MAX_SEARCH {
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
            if menu.search != before {
                menu.cursor = 0;
                menu.top = 0;
            }
        }
        let list = listed(menu, &game, area.as_deref(), camp.as_deref(), &gallery);
        let count = list.len();
        let visible = menu.page.visible_rows();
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
        let mut run = None;
        let mut tab = input.tab;
        match input.step {
            Some(Dir::Up) if count > 0 => menu.cursor = step_cursor(&list, menu.cursor, -1),
            Some(Dir::Down) if count > 0 => menu.cursor = step_cursor(&list, menu.cursor, 1),
            Some(d @ (Dir::Left | Dir::Right)) => {
                let direction = if d == Dir::Left { -1 } else { 1 };
                match list.get(menu.cursor).filter(|r| r.action.adjustable()) {
                    Some(row) if row.enabled => run = Some((row.action, direction)),
                    Some(_) => sounds.push(SOUND_INVALID),
                    // Rows with no value to change leave Left and Right free
                    // for the tabs.
                    None => tab = direction,
                }
            }
            _ => {}
        }
        if menu.cursor != before {
            sounds.push(SOUND_CURSOR);
        }
        let selected = list.get(menu.cursor);
        if help && menu.page != Page::Home(HomeTab::Help) {
            menu.slide_to(Page::Home(HomeTab::Help), 0, 1.);
            sounds.push(SOUND_CURSOR);
        } else if tab != 0
            && let Some(next) = menu.page.next_tab(tab)
        {
            let cursor = tab_row(
                next,
                menu,
                &game,
                area.as_deref(),
                camp.as_deref(),
                &gallery,
            );
            menu.slide_to(next, cursor, tab.signum() as f32);
            arrive(menu, area.as_deref());
            sounds.push(SOUND_CURSOR);
        } else if input.confirm
            && let Some(row) = selected
        {
            if row.enabled && !matches!(row.action, Action::Info | Action::Section) {
                run = Some((row.action, 1));
                sounds.push(SOUND_DECIDE);
            } else if !row.enabled {
                sounds.push(SOUND_INVALID);
            }
        } else if back {
            sounds.push(SOUND_CLOSE);
            match menu.page.parent() {
                None => menu.open = false,
                Some(up) => {
                    let from = menu.page;
                    let chosen = gallery.selected_actor().map(|a| a.id);
                    let list = rows(up, menu, &game, area.as_deref(), camp.as_deref(), &gallery);
                    let cursor = list
                        .iter()
                        .position(|r| leads_to(r.action, from, chosen))
                        .unwrap_or_else(|| settle(&list, 0));
                    menu.slide_to(up, cursor, -1.);
                    arrive(menu, area.as_deref());
                }
            }
        }
        if let Some((action, step)) = run {
            if input.step.is_some() {
                sounds.push(SOUND_CURSOR);
            }
            let notice = act(
                action,
                step,
                menu,
                &mut game,
                area.as_deref_mut(),
                camp.as_deref_mut(),
                hud.as_deref_mut(),
                &mut gallery,
            );
            if let Some(n) = notice {
                eprintln!("Debug menu: {n}");
                menu.notice = Some((n, NOTICE_FRAMES));
            }
        }
    }
    if let Page::Home(tab) = menu.page {
        menu.home = (tab, menu.cursor);
    }
    play_sounds(&sounds, audio.as_deref_mut(), &mut game);
    // The preview keeps playing behind its own tabs (the field is paused
    // while the menu is open, so its clock does not).
    if menu.open && matches!(menu.page, Page::Preview(_)) {
        enemy_gallery::advance(&mut gallery, time.delta_secs() * TICKS_PER_SECOND);
    }
    if let Some((_, frames)) = menu.notice.as_mut() {
        // Counted in ticks, so the notice lasts as long at any frame rate.
        *frames = frames.saturating_sub(clock.ticks_this_frame() as u32);
        if *frames == 0 {
            menu.notice = None;
        }
    }
    if !was_open && !menu.open && !menu.view.visible() {
        return;
    }
    menu.animate(real.delta_secs().min(0.1));
    let view = build_view(menu, &game, area.as_deref(), camp.as_deref(), &gallery);
    if view != menu.view {
        menu.view = view;
        if let Some(h) = hud.as_deref_mut() {
            h.updated = true;
        }
    }
}

fn build_view(
    menu: &mut DebugMenu,
    game: &Game,
    area: Option<&AreaRes>,
    camp: Option<&CampRes>,
    gallery: &enemy_gallery::EnemyGallery,
) -> View {
    if !menu.open && menu.appear <= 0. {
        return View::default();
    }
    let list = listed(menu, game, area, camp, gallery);
    let visible = menu.page.visible_rows();
    let settled = settle(&list, menu.cursor);
    // A page opening on a heading starts on the row below it, not sliding.
    if menu.cursor_at == menu.cursor as f32 {
        menu.cursor_at = settled as f32;
    }
    menu.cursor = settled;
    menu.top = scroll(menu.cursor, menu.top, visible);
    // A heading just above the cursor's row comes into view with it.
    if menu.top == menu.cursor && menu.top > 0 && !list[menu.top - 1].selectable() {
        menu.top -= 1;
    }
    let selected = list.get(menu.cursor);
    let (description, notice) = match &menu.notice {
        Some((notice, _)) => (notice.clone(), true),
        None if menu.page == Page::Home(HomeTab::Help) => (
            "Menu controls: the keyboard key, then the controller button after /.".into(),
            false,
        ),
        None => (
            selected.map_or("", |r| r.action.describe()).to_string(),
            false,
        ),
    };
    let (tabs, tab_open) = menu.page.tabs().unwrap_or_default();
    let info = match menu.page {
        Page::Preview(_) => preview_info(gallery, gallery.selected_actor()),
        _ => Vec::new(),
    };
    let search = menu.page.searchable().then(|| {
        text(&if menu.search.is_empty() {
            "Search: type to filter".to_string()
        } else {
            format!("Search: {}   - {} found", menu.search, list.len())
        })
    });
    let long = list.len() > visible;
    let scrollbar = long.then(|| {
        let total = list.len() as f32;
        [
            menu.top as f32 / total,
            ((menu.top + visible) as f32 / total).min(1.),
        ]
    });
    let position = if long {
        text(&format!("{} / {}", menu.cursor + 1, list.len()))
    } else {
        Vec::new()
    };
    let shown = list.len().saturating_sub(menu.top).min(visible);
    View {
        title: text(&menu.page.title()),
        path: text(&menu.page.path()),
        position,
        tabs: tabs.into_iter().map(text).collect(),
        tab_open,
        tab_at: menu.tab_at,
        info,
        search,
        lines: list
            .iter()
            .skip(menu.top)
            .take(visible)
            .map(|r| Line {
                label: r.label.clone(),
                value: r.value.clone(),
                look: if !r.selectable() {
                    Look::Section
                } else if r.enabled {
                    Look::Normal
                } else {
                    Look::Disabled
                },
                opens: r.action.opens_page() && r.enabled,
                adjustable: r.action.adjustable() && r.enabled,
            })
            .collect(),
        selected: (shown > 0).then(|| menu.cursor - menu.top),
        cursor_at: (menu.cursor_at - menu.top as f32).clamp(0., shown.saturating_sub(1) as f32),
        scrollbar,
        description: text(&description),
        notice,
        hints: text(menu.page.hints()),
        appear: ease(menu.appear),
        slide: menu.slide_from * (1. - ease(1. - menu.slide)),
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

fn quad(corners: [[f32; 2]; 4], colors: [[f32; 4]; 4]) -> sprite_sequence::Quad {
    sprite_sequence::Quad {
        corners,
        uv: [0, 0, 1, 1],
        colors,
        blend: 0,
    }
}

fn rect(x0: f32, y0: f32, x1: f32, y1: f32, rgba: [f32; 4]) -> sprite_sequence::Quad {
    quad([[x0, y0], [x1, y0], [x0, y1], [x1, y1]], [rgba; 4])
}

/// A rectangle shaded from `top` to `bottom`.
fn shade_down(
    x0: f32,
    y0: f32,
    x1: f32,
    y1: f32,
    top: [f32; 4],
    bottom: [f32; 4],
) -> sprite_sequence::Quad {
    quad(
        [[x0, y0], [x1, y0], [x0, y1], [x1, y1]],
        [top, top, bottom, bottom],
    )
}

/// A rectangle shaded from `left` to `right`.
fn shade_across(
    x0: f32,
    y0: f32,
    x1: f32,
    y1: f32,
    left: [f32; 4],
    right: [f32; 4],
) -> sprite_sequence::Quad {
    quad(
        [[x0, y0], [x1, y0], [x0, y1], [x1, y1]],
        [left, right, left, right],
    )
}

/// A small arrow with its flat side at `x`, centred on `y`, pointing right
/// or left (two corners meet at the tip).
fn arrow(x: f32, y: f32, right: bool, rgba: [f32; 4]) -> sprite_sequence::Quad {
    let tip = if right { x + 4. } else { x - 4. };
    quad([[x, y - 4.], [tip, y], [x, y + 4.], [tip, y]], [rgba; 4])
}

/// `rgba` with its alpha scaled by `alpha`.
fn fade(rgba: [f32; 4], alpha: f32) -> [f32; 4] {
    [rgba[0], rgba[1], rgba[2], rgba[3] * alpha]
}

/// The menu's draws: the panel, bars and arrows on `white`, the text on the
/// system font sheet `font_sheet`.
pub fn draws(view: &View, white: usize, font_sheet: usize, widths: &[u8]) -> Vec<Draw> {
    let font = field_command_menu::Font { widths, pad: 1 };
    let width = |text: &[u8], size: f32| field_command_menu::text_width(text, &font, size);
    // The size that fits `text` in `room`, at most `size`.
    let fit = |text: &[u8], size: f32, room: f32| {
        size.min(size * room.max(1.) / width(text, size).max(1.))
    };
    // The top of a glyph cell centred in a line `height` tall.
    let line = |y: f32, height: f32, size: f32| y + (height - 24. * size / 18.) / 2.;
    let appear = view.appear;
    let dx = -OPEN_DISTANCE * (1. - appear);
    let [x0, y0, x1, y1] = BOX;
    let (x0, x1) = (x0 + dx, x1 + dx);
    let inner = x1 - x0 - MARGIN * 2.;
    let panel = |c: [f32; 4]| fade(c, appear);
    // The list part slides and fades as a page comes in.
    let cx = dx + view.slide * SLIDE_DISTANCE;
    let ink = |c: [f32; 4]| fade(c, appear * (1. - view.slide.abs() * 0.75));
    let mut shapes = Vec::new();
    let mut glyphs = Vec::new();
    let say = |glyphs: &mut Vec<_>, s: &[u8], at: [f32; 2], rgba: [f32; 4], size: f32| {
        glyphs.extend(field_command_menu::text_quads_sized(
            s, at, rgba, &font, size,
        ));
    };
    // The panel: a light edge round a blue body, a lighter wash behind the
    // title and rules under the tab strip and over the description.
    shapes.push(rect(x0, y0, x1, y1, panel(BORDER)));
    shapes.push(shade_down(
        x0 + 1.,
        y0 + 1.,
        x1 - 1.,
        y1 - 1.,
        panel(PANEL_TOP),
        panel(PANEL_BOTTOM),
    ));
    shapes.push(shade_down(
        x0 + 1.,
        y0 + 1.,
        x1 - 1.,
        STRIP_Y,
        panel(BAND_TOP),
        panel(BAND_BOTTOM),
    ));
    for y in [STRIP_Y + ROW_HEIGHT + 3., DESCRIPTION_Y - 4.] {
        shapes.push(shade_across(
            x0 + MARGIN,
            y,
            x1 - MARGIN,
            y + 1.,
            panel(RULE),
            panel(fade(RULE, 0.)),
        ));
    }
    say(
        &mut glyphs,
        &view.title,
        [x0 + MARGIN, line(TITLE_Y, TITLE_HEIGHT, TITLE_SIZE)],
        panel(TEXT_CHOSEN),
        fit(&view.title, TITLE_SIZE, inner * 0.7),
    );
    if !view.position.is_empty() {
        say(
            &mut glyphs,
            &view.position,
            [
                x1 - MARGIN - width(&view.position, SMALL_SIZE),
                line(TITLE_Y, TITLE_HEIGHT, SMALL_SIZE),
            ],
            panel(HINT),
            SMALL_SIZE,
        );
    }
    // The tab strip: the open tab on a bar that slides between tabs; pages
    // with no tabs show where they sit instead.
    if !view.tabs.is_empty() {
        let mut spans = Vec::new();
        let mut x = x0 + MARGIN + 6.;
        for label in &view.tabs {
            let w = width(label, TEXT_SIZE);
            spans.push((x, w));
            x += w + TAB_GAP;
        }
        let at = view.tab_at.clamp(0., (spans.len() - 1) as f32);
        let (from, to) = (
            at.floor() as usize,
            (at.ceil() as usize).min(spans.len() - 1),
        );
        let f = at - from as f32;
        let bar_x = spans[from].0 + (spans[to].0 - spans[from].0) * f;
        let bar_w = spans[from].1 + (spans[to].1 - spans[from].1) * f;
        shapes.push(shade_down(
            bar_x - 6.,
            STRIP_Y,
            bar_x + bar_w + 6.,
            STRIP_Y + ROW_HEIGHT,
            panel(TAB_TOP),
            panel(TAB_BOTTOM),
        ));
        shapes.push(rect(
            bar_x - 6.,
            STRIP_Y + ROW_HEIGHT - 1.,
            bar_x + bar_w + 6.,
            STRIP_Y + ROW_HEIGHT,
            panel(CURSOR_EDGE),
        ));
        for (k, (label, &(x, _))) in view.tabs.iter().zip(&spans).enumerate() {
            let colour = if k == view.tab_open {
                TEXT_CHOSEN
            } else {
                TAB_DIM
            };
            say(
                &mut glyphs,
                label,
                [x, line(STRIP_Y, ROW_HEIGHT, TEXT_SIZE)],
                panel(colour),
                TEXT_SIZE,
            );
        }
    } else if !view.path.is_empty() {
        say(
            &mut glyphs,
            &view.path,
            [x0 + MARGIN, line(STRIP_Y, ROW_HEIGHT, SMALL_SIZE)],
            panel(HINT),
            fit(&view.path, SMALL_SIZE, inner),
        );
    }
    // Lines above the rows: the playing motion and the search.
    let mut top = BODY_Y;
    for info in &view.info {
        say(
            &mut glyphs,
            info,
            [x0 + MARGIN + cx - dx, line(top, ROW_HEIGHT, TEXT_SIZE - 1.)],
            ink(INFO),
            fit(info, TEXT_SIZE - 1., inner),
        );
        top += ROW_HEIGHT;
    }
    if let Some(search) = &view.search {
        say(
            &mut glyphs,
            search,
            [x0 + MARGIN + cx - dx, line(top, ROW_HEIGHT, TEXT_SIZE - 1.)],
            ink(SEARCH),
            fit(search, TEXT_SIZE - 1., inner),
        );
        top += ROW_HEIGHT;
    }
    // The cursor bar: bright at its left edge, fading to the right.
    let (left, right) = (x0 + 5. + cx - dx, x1 - 12. + cx - dx);
    if view.selected.is_some() {
        let y = top + view.cursor_at * ROW_HEIGHT;
        shapes.push(shade_across(
            left,
            y,
            right,
            y + ROW_HEIGHT,
            ink(CURSOR_LEFT),
            ink(CURSOR_RIGHT),
        ));
        shapes.push(shade_across(
            left,
            y,
            right,
            y + 1.,
            ink(fade(CURSOR_EDGE, 0.6)),
            ink(fade(CURSOR_EDGE, 0.)),
        ));
        shapes.push(rect(left, y, left + 2., y + ROW_HEIGHT, ink(CURSOR_EDGE)));
    }
    let label_x = x0 + MARGIN + INDENT + cx - dx;
    let value_right = x1 - MARGIN - ARROW_ROOM + cx - dx;
    for (i, row) in view.lines.iter().enumerate() {
        let y = top + i as f32 * ROW_HEIGHT;
        let mid = y + ROW_HEIGHT / 2.;
        if row.look == Look::Section {
            let size = TEXT_SIZE - 1.;
            let x = x0 + MARGIN + cx - dx;
            say(
                &mut glyphs,
                &row.label,
                [x, line(y, ROW_HEIGHT, size)],
                ink(SECTION),
                size,
            );
            let end = x + width(&row.label, size) + 6.;
            shapes.push(shade_across(
                end,
                mid,
                value_right,
                mid + 1.,
                ink(fade(SECTION, 0.5)),
                ink(fade(SECTION, 0.)),
            ));
            continue;
        }
        let chosen = view.selected == Some(i);
        let (label_colour, value_colour) = match (row.look, chosen) {
            (Look::Disabled, false) => (TEXT_DIM, TEXT_DIM),
            (Look::Disabled, true) => (TEXT_DIM_CHOSEN, TEXT_DIM_CHOSEN),
            (_, false) => (TEXT, VALUE),
            (_, true) => (TEXT_CHOSEN, TEXT_CHOSEN),
        };
        let value_w = width(&row.value, TEXT_SIZE);
        let arrows = chosen && row.adjustable;
        if !row.value.is_empty() {
            say(
                &mut glyphs,
                &row.value,
                [value_right - value_w, line(y, ROW_HEIGHT, TEXT_SIZE)],
                ink(value_colour),
                TEXT_SIZE,
            );
        }
        if arrows {
            shapes.push(arrow(value_right - value_w - 4., mid, false, ink(MARK)));
            shapes.push(arrow(value_right + 5., mid, true, ink(MARK)));
        } else if row.opens {
            shapes.push(arrow(value_right + 5., mid, true, ink(fade(MARK, 0.75))));
        }
        let room = value_right - value_w - if arrows { 10. } else { 0. } - 8. - label_x;
        say(
            &mut glyphs,
            &row.label,
            [label_x, line(y, ROW_HEIGHT, TEXT_SIZE)],
            ink(label_colour),
            fit(&row.label, TEXT_SIZE, room),
        );
    }
    // The scroll bar beside a list longer than the page.
    if let Some([from, to]) = view.scrollbar {
        let track =
            (LINES - view.info.len() - usize::from(view.search.is_some())) as f32 * ROW_HEIGHT;
        let x = x1 - 8.;
        shapes.push(rect(x, top, x + 3., top + track, panel(fade(BORDER, 0.2))));
        shapes.push(rect(
            x,
            top + track * from,
            x + 3.,
            top + track * to,
            panel(BORDER),
        ));
    }
    say(
        &mut glyphs,
        &view.description,
        [x0 + MARGIN, line(DESCRIPTION_Y, ROW_HEIGHT, TEXT_SIZE - 1.)],
        panel(if view.notice { SEARCH } else { DESCRIPTION }),
        fit(&view.description, TEXT_SIZE - 1., inner),
    );
    say(
        &mut glyphs,
        &view.hints,
        [x0 + MARGIN, line(HINTS_Y, ROW_HEIGHT, SMALL_SIZE)],
        panel(HINT),
        fit(&view.hints, SMALL_SIZE, inner),
    );
    vec![
        Draw::Quads {
            quads: shapes,
            z: 0,
            sheet: white,
        },
        Draw::Quads {
            quads: glyphs,
            z: 0,
            sheet: font_sheet,
        },
    ]
}

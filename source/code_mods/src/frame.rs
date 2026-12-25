//! What a tick hands every code mod (`Snapshot`, made by the game) and what
//! a mod asks of the game (`Requests`, applied by the game). Plain data: the
//! game fills one and reads the other; nothing here knows the engine.

use crate::collision::Collision;
use std::collections::HashMap;
use std::sync::Arc;

/// `field_state` bits.
/// What the game is showing (`screen`, host API 1.3). Mods are ticked on
/// every one; outside the field they have input, the mouse, settings, the
/// cache, needs and logging, and what they ask of the field waits.
pub mod screen {
    pub const UNKNOWN: u32 = 0;
    /// The launcher (the folder and start screens before the game).
    pub const LAUNCHER: u32 = 1;
    pub const TITLE: u32 = 2;
    pub const WORLD_MAP: u32 = 3;
    /// A room of a world: Sora on foot (the field).
    pub const FIELD: u32 = 4;
    /// A cutscene played on its own (the Theater, a story scene between
    /// rooms).
    pub const CUTSCENE: u32 = 5;
    pub const ENDING: u32 = 6;
    pub const GUMMI_SHIP: u32 = 7;
    /// A minigame in a room (a course, a ride, a Pooh game): the field's
    /// functions still answer.
    pub const MINIGAME: u32 = 8;
    /// The next screen is loading.
    pub const LOADING: u32 = 9;
}

pub mod field {
    /// The field is running: Sora moves this tick.
    pub const RUNNING: u32 = 1;
    /// A menu is open over it (the camp, a shop, game over, settings).
    pub const MENU: u32 = 2;
    /// Host API 1.13: an event of the room (a cutscene played in it, a
    /// chest's, a limit's or a summon's camera, a mission's start or end) or
    /// a talk with a person has the field: the player does not move Sora.
    /// `RUNNING` stays set through it (the field still steps). Games before
    /// 1.13 never set it.
    pub const EVENT: u32 = 4;
    /// The area is changing or loading.
    pub const LOADING: u32 = 8;
}

/// Game buttons a mod can block (`control_block`): this tick's presses of
/// them do not reach Sora.
pub mod block {
    pub const MOVE: u32 = 1;
    pub const ATTACK: u32 = 2;
    pub const JUMP: u32 = 4;
    pub const GUARD: u32 = 8;
    /// Magic, items, shortcuts and Drive from the command menu.
    pub const COMMANDS: u32 = 16;
    /// The reaction command (Triangle).
    pub const REACTION: u32 = 32;
    pub const ALL: u32 = 63;
}

/// Parts of the game's own HUD a mod can hide (`hud_hide`); only their
/// drawing: the game still reads its input (`control_block` stops that).
pub mod hud {
    /// The command menu (Attack, Magic, Items, Drive) and its submenus.
    pub const COMMAND_MENU: u32 = 1;
    /// Sora's HP, MP and Drive gauges, the party's faces and gauges and the
    /// target enemy's HP gauge.
    pub const GAUGES: u32 = 2;
    /// The rest: the radar, the lock-on reticle, EXP, munny and item
    /// popups, the information bar, level-up and chest panels, a party
    /// limit's and a mission's gauges, counters, timers and banners, the
    /// Light Cycle's arrows, tutorial windows, balloons and message
    /// windows, the place name and exit guide, and the debug status line.
    pub const OTHER: u32 = 4;
    /// Everything `hud_hide_game(1)` hides.
    pub const ALL: u32 = 7;
}

/// Keys by number (the API's key codes): the order is part of API v1.
pub const KEYS: [&str; 94] = [
    "None",
    "A",
    "B",
    "C",
    "D",
    "E",
    "F",
    "G",
    "H",
    "I",
    "J",
    "K",
    "L",
    "M",
    "N",
    "O",
    "P",
    "Q",
    "R",
    "S",
    "T",
    "U",
    "V",
    "W",
    "X",
    "Y",
    "Z",
    "0",
    "1",
    "2",
    "3",
    "4",
    "5",
    "6",
    "7",
    "8",
    "9",
    "F1",
    "F2",
    "F3",
    "F4",
    "F5",
    "F6",
    "F7",
    "F8",
    "F9",
    "F10",
    "F11",
    "F12",
    "Up",
    "Down",
    "Left",
    "Right",
    "Space",
    "Enter",
    "Escape",
    "Tab",
    "Backspace",
    "ShiftLeft",
    "ShiftRight",
    "ControlLeft",
    "ControlRight",
    "AltLeft",
    "AltRight",
    "Insert",
    "Delete",
    "Home",
    "End",
    "PageUp",
    "PageDown",
    "Minus",
    "Equal",
    "BracketLeft",
    "BracketRight",
    "Semicolon",
    "Quote",
    "Comma",
    "Period",
    "Slash",
    "Backslash",
    "Backquote",
    "Numpad0",
    "Numpad1",
    "Numpad2",
    "Numpad3",
    "Numpad4",
    "Numpad5",
    "Numpad6",
    "Numpad7",
    "Numpad8",
    "Numpad9",
    "MouseLeft",
    "MouseRight",
    "MouseMiddle",
];

/// Pad buttons by number (the API's button codes), in the layout of an
/// Xbox pad: South is A / Cross.
pub const BUTTONS: [&str; 16] = [
    "South", "East", "West", "North", "L1", "R1", "L2", "R2", "Select", "Start", "L3", "R3", "Up",
    "Down", "Left", "Right",
];

/// Pad axes: left stick x, y (up +), right stick x, y (up +), L2, R2 (0..1).
pub const AXES: usize = 6;

/// Keys held, pressed and released this tick, one bit per key code.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Keys {
    pub down: u128,
    pub pressed: u128,
    pub released: u128,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Pad {
    pub connected: bool,
    pub down: u32,
    pub pressed: u32,
    pub released: u32,
    pub axes: [f32; AXES],
}

/// Sora this tick, before he moves. Positions in field units, Y up.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Player {
    pub position: [f32; 3],
    pub yaw: f32,
    /// Since the last tick, per tick.
    pub velocity: [f32; 3],
    pub grounded: bool,
    pub hp: i32,
    pub max_hp: i32,
    pub mp: i32,
    pub max_mp: i32,
    pub level: i32,
    /// `ACTIONS` index, the action's own number (an attack's record, a
    /// growth motion; -1 none) and its name.
    pub action: i32,
    pub action_detail: i32,
    pub action_name: String,
    /// The model name of the Keyblade in his hand (`obj/<name>.mdlx`,
    /// e.g. W_EX010; empty: not known).
    pub weapon: String,
    /// His model's root in the world (column-major).
    pub root: [f32; 16],
    /// Each bone in the root's space as last drawn, and in the bind pose.
    pub bones: Arc<Vec<[f32; 16]>>,
    pub rest: Arc<Vec<[f32; 16]>>,
    pub parents: Arc<Vec<i32>>,
}

/// `player_action` numbers: the order is part of API v1.
pub const ACTIONS: [&str; 21] = [
    "Idle",
    "Walk",
    "Run",
    "Jump",
    "Fall",
    "Land",
    "Attack",
    "AirAttack",
    "Cast",
    "AirCast",
    "Hurt",
    "StanceSwitch",
    "Guard",
    "GuardRecoil",
    "WallRecoil",
    "Item",
    "Drive",
    "DriveIn",
    "HighJump",
    "Growth",
    "Scripted",
];

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Camera {
    /// The camera's transform in the world (column-major): its -Z looks
    /// forward, +Y is up.
    pub matrix: [f32; 16],
    /// Vertical field of view, radians.
    pub fov: f32,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Area {
    pub world: u8,
    pub area: u8,
    /// Its short name, e.g. "tt07".
    pub name: String,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Enemy {
    /// Stays the same while the enemy lives in this area.
    pub id: u32,
    pub alive: bool,
    pub hp: i32,
    /// -1 when the game does not keep it.
    pub max_hp: i32,
    pub position: [f32; 3],
    pub yaw: f32,
    pub name: String,
    /// Host API 1.13 (`enemy_state`): the motion slot it plays, the act of
    /// its script it is in (-1: none, or a hand-made enemy), the ticks it
    /// has been in that motion, and `enemy_flag` bits.
    pub motion: i32,
    pub act: i32,
    pub elapsed: i32,
    pub flags: u32,
    /// Host API 1.18 (`enemy_act_count`, `enemy_act_name`): the names of
    /// its script's acts, in the act table's order; empty for a hand-made
    /// enemy.
    pub acts: Arc<Vec<String>>,
}

/// `Enemy::flags` (`enemy_state`, host API 1.13).
pub mod enemy_flag {
    /// Host API 1.18: a mod holds it frozen (`enemy_freeze`).
    pub const FROZEN: u32 = 4;
    /// The lock-on can take it.
    pub const TARGETABLE: u32 = 1;
    /// A code mod brought it in (`enemy_spawn`, `enemy_spawn_dummy`).
    pub const BROUGHT: u32 = 2;
}

/// What the lock-on is on (`lock_target`, host API 1.13).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LockTarget {
    /// An enemy's id (as `enemy_get` gives it), or another player's slot.
    pub id: u32,
    /// The player holds the lock (else the game chose the target itself).
    pub held: bool,
    /// 0 an enemy, 1 another player's Sora.
    pub kind: u8,
}

/// Sora's numbers for the `save` group (`player_stats`, host API 1.13), in
/// the order the function writes them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Stats {
    pub level: i32,
    /// EXP gathered in all (-1: the room keeps none).
    pub exp: i32,
    pub strength: i32,
    pub magic: i32,
    pub defense: i32,
    /// AP his level and equipment give.
    pub ap: i32,
    pub max_hp: i32,
    pub max_mp: i32,
    /// The Drive form he is in (0 none; the game's form numbers: 1 Valor,
    /// 2 Wisdom, 3 Limit, 4 Master, 5 Final, 6 Antiform).
    pub form: i32,
}

impl Stats {
    pub const COUNT: usize = 9;
    pub fn values(&self) -> [i32; Stats::COUNT] {
        [
            self.level,
            self.exp,
            self.strength,
            self.magic,
            self.defense,
            self.ap,
            self.max_hp,
            self.max_mp,
            self.form,
        ]
    }
}

/// A change to one of the room's enemies a mod asks for (`spawn` group,
/// host API 1.13), by the enemy's id.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum EnemyOp {
    /// Its HP (0 defeats it, as a hit would).
    SetHp(u32, i32),
    /// Put where the mod says.
    Move(u32, [f32; 3]),
    /// Taken out of the room at once, with no prize.
    Remove(u32),
    /// Host API 1.18 (`enemy_act`): its script starts the act at this
    /// place of its act table.
    Act(u32, u16),
    /// Host API 1.18 (`enemy_motion`): it plays this motion slot.
    Motion(u32, u16),
}

/// A controller's motors (`pad_rumble`, host API 1.13).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rumble {
    /// The controller's place among the connected ones (`pad_state`).
    pub pad: u8,
    /// The strong (low) and the weak (high) motor, 0 to 1.
    pub strong: f32,
    pub weak: f32,
    pub ticks: u16,
}

/// How wide and tall the game draws a text (`hud_text_size`, host API
/// 1.13): the face (as `hud_text`'s), the size and the text give the width,
/// the line's height and its ascent, in canvas units.
#[derive(Clone)]
pub struct Measure(pub Arc<MeasureFn>);

/// A face, a size and a text to the text's width, line height and ascent.
pub type MeasureFn = dyn Fn(u8, f32, &str) -> [f32; 3] + Send + Sync;

impl std::fmt::Debug for Measure {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Measure")
    }
}

/// The measure of a text in the game's own font (`hud_game_text_size`,
/// host API 1.14): a size and a text to its width, line height and ascent.
#[derive(Clone)]
pub struct GameText(pub Arc<FontMeasureFn>);

impl std::fmt::Debug for GameText {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("GameText")
    }
}

/// `event_next` kinds: the numbers are part of API v1.
pub mod event {
    /// a = world, b = area.
    pub const AREA_CHANGED: u32 = 1;
    /// a = damage, b = HP left.
    pub const HIT_TAKEN: u32 = 2;
    /// a = damage, b = the enemy's id.
    pub const HIT_DEALT: u32 = 3;
    pub const PLAYER_KO: u32 = 4;
    /// b = the enemy's id.
    pub const ENEMY_DEFEATED: u32 = 5;
    /// The field started running (a = 1) or stopped (a = 0): a menu, an
    /// event, a load.
    pub const FIELD: u32 = 6;
    /// One hit as it lands (host API 1.3): a = damage (0 for one that did
    /// none), b = who was struck, c = who struck (`who`), x, y, z = where,
    /// w = 1 when it was guarded (no damage), else 0.
    pub const HIT: u32 = 7;
    /// While a mod manages the party (`party_manage`, host API 1.4): the
    /// player chose a member in the Party list (a = its character). The
    /// game changes no one; the mod decides.
    pub const PARTY_COMMAND: u32 = 8;
    /// While a mod manages the party: a member holding Auto Change fell
    /// (a = its character). The game swaps in no one.
    pub const PARTY_AUTO_CHANGE: u32 = 9;
    /// A `party_join` ended: a = the character, b = its party index, or -1
    /// when it could not load (a = -1 when not even its record was found).
    pub const PARTY_JOINED: u32 = 10;
    /// A member left the party (`party_remove`, or the game dropping a
    /// third member with no mod managing): a = the character, b = the index
    /// it had, or -1 when a `party_remove` found no such member.
    pub const PARTY_REMOVED: u32 = 11;
    /// Host API 1.5: the mod's title row (`"title_entry"`) was chosen, a = 1.
    /// The title is held for the mod until it calls `title_release`. (8 to 11
    /// are host API 1.4's party events.)
    pub const TITLE_ENTRY: u32 = 12;
    /// Host API 1.8: a talk with a person of the room ended: a = the
    /// person's talk number (a made room's person who says words of the
    /// recipe's own: 20000 + room x 32 + its place among them), b = the
    /// room's world << 8 | its area.
    pub const TALK_ENDED: u32 = 13;
    /// Host API 1.10: a row of the mod's own command in the Party row's
    /// place (`deck_party`) was chosen: a = the row, b = the rows it had.
    pub const DECK_ROW: u32 = 14;
    /// Host API 1.13: an event of the room or a talk took the field (a = 1)
    /// or gave it back (a = 0), as `field_state`'s `EVENT` bit turns: b = 1
    /// a talk, 2 an event, 3 both.
    pub const SCENE: u32 = 15;
    /// Host API 1.13: Sora's Drive form changed: a = the form now (0 none),
    /// b = the one before.
    pub const DRIVE_FORM: u32 = 16;
    /// Host API 1.13: Sora's level rose: a = the level now, b = before.
    pub const LEVEL_UP: u32 = 17;
    /// Host API 1.13: the lock-on's target changed: a = its id (an enemy's,
    /// or another player's slot; -1 with none), b = 1 when the player holds
    /// the lock, c = 0 an enemy, 1 another player's Sora.
    pub const LOCK_ON: u32 = 18;
    /// Host API 1.13: Sora began a spell: a = the magic's type (the game's
    /// number: 0 Fire, 1 Blizzard, 2 Thunder, 3 Cure, 4 Magnet, 5 Reflect),
    /// b = its level.
    pub const MAGIC_CAST: u32 = 19;
    /// Host API 1.13: an item from the command menu took effect: a = the
    /// item's number.
    pub const ITEM_USED: u32 = 20;
    /// Host API 1.13: Sora opened a chest: a = the item it held (-1: the
    /// game has no row for the chest), b = the chest's object number.
    pub const CHEST_OPENED: u32 = 21;
    /// Host API 1.13: a reaction command was taken: a = the command's
    /// number.
    pub const REACTION_USED: u32 = 22;
    /// Host API 1.14: the game was saved from the save screen: a = how
    /// many saves this session has made.
    pub const SAVE_MADE: u32 = 23;
    /// Host API 1.14: a talk with one of the room's people began: a and b
    /// as `TALK_ENDED`'s.
    pub const TALK_STARTED: u32 = 24;
    /// Host API 1.14: a menu came up over the field or went away: a = the
    /// menu now up (`menu::*`, 0 none), b = the one before.
    pub const MENU: u32 = 25;
    /// Host API 1.15: a talk window the mod opened (`talk_show`,
    /// `talk_choice`) is gone: a = the window's number, b = the row the
    /// player chose (0 the first), -1 for a window with no rows read to its
    /// end, -2 for one that never showed or was closed early (`talk_close`,
    /// the room ending). Sent to the mod that opened it alone.
    pub const TALK_CLOSED: u32 = 26;
    /// Host API 1.15: a line the mod put on the information bar
    /// (`info_show` kind 0) left the screen: a = the line's number, b = 0
    /// when it scrolled away by itself, 1 when another line took its place.
    /// Sent to the mod that showed it alone.
    pub const INFO_CLOSED: u32 = 27;
    /// Host API 1.15: the player took one of the mod's Triangle prompts
    /// (`prompt_set`): a = the prompt's key. Sent to the mod that placed
    /// it alone.
    pub const PROMPT_TAKEN: u32 = 28;
    /// Host API 1.15: a save was loaded (a = its slot; told as the load is
    /// chosen, before its first room starts): the mod's own data kept with
    /// that save is what `save_data_read` gives now.
    pub const SAVE_LOADED: u32 = 29;
    /// Host API 1.15: a new game was started (told as it is chosen on the
    /// title): the mod's own save data is empty.
    pub const NEW_GAME: u32 = 30;
    /// Host API 1.15: a cutscene that takes the room away began (a = 1,
    /// as the room is left) or ended (a = 0, in the first tick of the room
    /// that follows): b = the number `cutscene_play` or
    /// `cutscene_play_made` gave the mod that asked for it (0 for every
    /// other mod, and for a scene the game started itself). For one of
    /// the game's own scenes c = its event's name (up to four ASCII
    /// bytes, the first lowest), x = its world and y = its area; c = 0
    /// for a mod's made scene. a = 2, to the asking mod alone: the scene
    /// could not start (the game has no such scene).
    pub const CUTSCENE: u32 = 31;
    /// Host API 1.16: the player decided one of the mod's own rows in the
    /// command menu (`deck_rows`, `deck_attack`): a = the list (0 the
    /// Attack row, 1 Magic, 2 Items), b = the row's place among the rows
    /// the mod gave. To that mod alone.
    pub const DECK_LIST_ROW: u32 = 32;
    /// Host API 1.17: an enemy came into the room (the room's own as it
    /// starts, a wave, one a mod brought): b = its id, x y z its place.
    pub const ENEMY_APPEARED: u32 = 33;
    /// Host API 1.17: a prize orb was picked up: a = its kind (`prize::*`),
    /// b = who took it (0 Sora, n the party member in slot n).
    pub const PRIZE_TAKEN: u32 = 34;
    /// Host API 1.17: Sora's EXP rose: a = by how much, b = his total now.
    pub const EXP_GAINED: u32 = 35;
    /// Host API 1.17: the munny changed: a = by how much (below 0 when
    /// spent), b = the munny now.
    pub const MUNNY_CHANGED: u32 = 36;
    /// Host API 1.17: a party member fell or stood up again: a = its
    /// character, b = 1 down, 0 up again.
    pub const PARTY_KO: u32 = 37;
    /// Host API 1.17: the game over began (a = 0) or the player chose
    /// Continue on it (a = 1; the room starts again).
    pub const GAME_OVER: u32 = 38;
    /// Host API 1.17: the room is about to be left for another place (a
    /// door, the story's jump, a mod's `travel`), as the screen starts to
    /// fade: a = the world, b = the area, c = the entrance it leads to.
    pub const DOOR: u32 = 39;
    /// Host API 1.17: a summon was called (a = 1) or left (a = 0): b = its
    /// command, as `deck_command_get` lists it.
    pub const SUMMON: u32 = 40;
    /// Host API 1.17: a party limit began (a = 1) or ended (a = 0): b =
    /// its command.
    pub const LIMIT: u32 = 41;
    /// Host API 1.17: Sora has an ability he had not (a level, a bonus, a
    /// form's or the summons' level, a growth step, a mod's or the debug
    /// menu's change of his slots): a = the ability's item number.
    pub const ABILITY_LEARNED: u32 = 42;
    /// Host API 1.17: an item was obtained: a = the item, b = how (0 a
    /// chest, 1 a prize's box, 2 the story's gift, 3 bought or made in a
    /// shop).
    pub const ITEM_OBTAINED: u32 = 43;
    /// Host API 1.17: a mission started (a = 0), ended cleared (a = 1; c =
    /// its end's code) or failed (a = 2); b = its number in the room's
    /// setup (0 for one a mod started). a = 3, to the asking mod alone: the
    /// game has no mission of the name `mission_start` gave.
    pub const MISSION: u32 = 44;
    /// Host API 1.18: Sora stands at an exit a mod keeps shut
    /// (`exit_block`): a = the world it leads to, b = the area. Told once a
    /// second while he stays.
    pub const EXIT_SHUT: u32 = 45;
    /// Host API 1.20: the player chose the mod's entry in the camp menu
    /// and its page is open (a = 1), or the page was closed (a = 0). Told
    /// to that mod only.
    pub const CAMP_PAGE: u32 = 46;

    /// The menus of a `MENU` event.
    pub mod menu {
        pub const NONE: i32 = 0;
        /// The camp menu (Items, Abilities, Status, ...).
        pub const CAMP: i32 = 1;
        /// The save and load screen.
        pub const FILES: i32 = 2;
        pub const SHOP: i32 = 3;
        pub const JOURNAL: i32 = 4;
        /// One of the worlds' own screens (a reaction command or a talk
        /// opens it over the field).
        pub const WORLD: i32 = 5;
        /// The Game Settings overlay.
        pub const SETTINGS: i32 = 6;
        pub const DEBUG: i32 = 7;
        /// Another screen that holds the field (a tutorial, a mission's
        /// choice, the game over screen).
        pub const OTHER: i32 = 8;
    }

    /// Who struck or was struck in a `HIT` event: an enemy is its id (as
    /// `enemy_get` gives it); these are the others.
    pub mod who {
        pub const SORA: i32 = -1;
        /// A party member: `PARTY - n` (Donald -2, Goofy -3, a world's
        /// guest -4).
        pub const PARTY: i32 = -2;
        /// A code mod's own attack (`attack_sphere`).
        pub const MOD: i32 = -32;
        /// Another player's Sora (host API 1.7 `players`).
        pub const FRIEND: i32 = -33;
        /// The game cannot say.
        pub const UNKNOWN: i32 = -100;
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Event {
    pub kind: u32,
    pub a: i32,
    pub b: i32,
    pub c: i32,
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub w: f32,
}

/// The motions read for the mods, by model name and motion name; None for
/// a motion the model has not got.
pub type Motions = HashMap<(String, String), Option<Arc<MotionFrames>>>;

/// The tick as every code mod sees it.
#[derive(Clone, Debug, Default)]
pub struct Snapshot {
    pub tick: u64,
    pub field: u32,
    /// `screen::*`.
    pub screen: u32,
    pub keys: Keys,
    pub pad: Pad,
    pub player: Option<Player>,
    pub camera: Option<Camera>,
    pub area: Option<Area>,
    pub collision: Arc<Collision>,
    pub enemies: Vec<Enemy>,
    pub events: Vec<Event>,
    /// The canvas the window shows: left, top, right, bottom (1280 x 720
    /// for 16:9; wider windows widen it around x 640).
    pub canvas: [f32; 4],
    /// The game models mods have asked for (`model_show`, `model_bounds`),
    /// by name: their bounds in their own space (min x, y, z, max x, y, z),
    /// or None when the game has no such model. Not here yet: being read.
    pub models: Arc<HashMap<String, Option<[f32; 6]>>>,
    /// The game models' motions mods have asked for (`model_play`,
    /// `model_motion_length`, `model_motion_bones`), by model name and
    /// motion name ([`motion_name`]): its bones for each tick, or None when
    /// the model has no such motion. Not here yet: being read.
    pub motions: Arc<Motions>,
    /// Sora's battle voice lines (`sound_voice`, host API 1.12), while a
    /// field's voice bank is loaded.
    pub voices: Option<Arc<SoraVoices>>,
    /// The mouse's motion since the last tick, in window pixels (x right,
    /// y down).
    pub mouse: [f32; 2],
    /// The pointer on the HUD canvas (the space of `hud_canvas`), None
    /// while it is outside the window or the window holds it.
    pub pointer: Option<[f32; 2]>,
    /// The wheel's turn since the last tick, in lines (up positive).
    pub wheel: f32,
    /// The game's progress as the field holds it (the `save` group, host
    /// API 1.3); None off the field.
    pub save: Option<SaveView>,
    /// The game's enemies a mod may bring in (`enemy_spawn`, host API
    /// 1.3): their model names, in the game's table order.
    pub enemy_kinds: Arc<Vec<String>>,
    /// The game's item names (abilities are items), as the install's text
    /// has them (`item_name`, `item_find`, host API 1.3); empty until the
    /// field first reads them.
    pub item_names: Arc<Vec<ItemName>>,
    /// The party and the world's party row (the `party` group, host API
    /// 1.4); None off the field.
    pub party: Option<Arc<PartyView>>,
    /// Host API 1.13: every connected controller, in an order that holds
    /// while they stay connected (`pad_count`, `pad_state`; `pad` above is
    /// all of them together, as before).
    pub pads: Vec<Pad>,
    /// Host API 1.13: what the lock-on is on (`lock_target`).
    pub lock: Option<LockTarget>,
    /// Host API 1.13: the game's text measure (`hud_text_size`); None where
    /// the game cannot draw a mod's text.
    pub measure: Option<Measure>,
    /// Host API 1.14 (`hud_game_text_size`): the measure of a text in the
    /// game's own font; None where that font is not loaded (outside a
    /// field), where `hud_game_text` and `hud_icon` draw nothing.
    pub game_text: Option<GameText>,
    /// Host API 1.14 (`hud_pad_kind`): whose button pictures the game
    /// shows now: 0 the keyboard's and mouse's (used last), 1 Xbox, 2
    /// PlayStation, 3 another pad's.
    pub pad_kind: u8,
    /// Host API 1.14: the room's people, chests and prizes; None off the
    /// field.
    pub room: Option<Arc<Room>>,
    /// Host API 1.14 (`touch_count`, `touch_state`): the fingers on the
    /// screen.
    pub touches: Vec<Touch>,
    /// Host API 1.13: the text typed since the last tick (`text_typed`).
    pub typed: String,
    /// Host API 1.13 (`sound_play_at`): the distance at which the room's
    /// sounds fall silent (0: the game's default room's).
    pub sound_range: f32,
    /// Host API 1.15: what the room can do for a mod now (`can::*`).
    pub can: u32,
    /// Host API 1.16 (`reaction_take`): the reaction command the game
    /// offers now and can be taken (None: none, or a dimmed one).
    pub reaction: Option<u16>,
    /// Host API 1.16 (`deck_command_count`): the summons and party limits
    /// the second deck lists now, and Dismiss while a summon is out.
    pub deck: Arc<Vec<DeckCommand>>,
    /// Host API 1.17 (`mission_state`): the room's mission; None with
    /// none.
    pub mission: Option<Arc<MissionView>>,
    /// Host API 1.17 (`shop_goods`): the game's shops and what each would
    /// sell now.
    pub shops: Arc<Vec<Shop>>,
    /// Host API 1.17: more of the game's progress (worlds, menu flags,
    /// chests, puzzle pieces, the workshop); None off the field.
    pub progress: Option<Arc<ProgressView>>,
    /// Host API 1.18: the room's exits, and its own fog and lights (None
    /// until the room is drawn).
    pub exits: Arc<Vec<Exit>>,
    pub look: Option<RoomLook>,
    /// Host API 1.19: the player's text language (`us`, `fr`, `gr`, `it`,
    /// `sp`, `jp`; empty until the settings are read).
    pub language: Arc<str>,
    /// The player's volume settings, each 0 to 10: master, music, sound
    /// effects, voices.
    pub volumes: [u8; 4],
    /// The mods' voices still sounding: (slot, the voice's low 12 bits).
    pub playing: Arc<Vec<(usize, u16)>>,
    pub effects: Arc<EffectsView>,
    pub videos: Arc<Vec<VideoView>>,
    /// Where the game's HUD parts are drawn (`hud_part`), on the mods'
    /// canvas as x, y, width, height; None for one not drawn now.
    pub hud_parts: [Option<[f32; 4]>; hud_part::COUNT],
    /// The clips of the mods' own glTF models, by the model's key: each
    /// clip's length in ticks.
    pub clips: Arc<HashMap<String, Vec<u32>>>,
    /// Host API 1.20: the game's own actions as the player's devices and
    /// bindings give them (`action`), the wall clock, and the mod whose
    /// camp page is open.
    pub actions: Actions,
    pub clock: Clock,
    pub camp_page: Option<usize>,
}

/// Host API 1.20 (`action_state`, `action_sticks`): the game's own
/// actions, whichever device and bindings the player uses.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Actions {
    pub held: u32,
    pub pressed: u32,
    pub released: u32,
    /// Move x, move y, camera x, camera y: right and forward or up are
    /// positive, each -1 to 1 past the game's dead zone.
    pub sticks: [f32; 4],
}

/// The bits of `Actions`.
pub mod action {
    /// The decide button: Attack in the field, Confirm in a menu.
    pub const CONFIRM: u32 = 1;
    /// The back button: Jump in the field, Cancel in a menu.
    pub const CANCEL: u32 = 2;
    /// Square's: Guard and the other Square abilities.
    pub const GUARD: u32 = 4;
    /// Triangle's: the reaction command.
    pub const REACTION: u32 = 8;
    /// R1's.
    pub const LOCK_ON: u32 = 0x10;
    /// L1's: the shortcut menu.
    pub const SHORTCUTS: u32 = 0x20;
    pub const L2: u32 = 0x40;
    pub const R2: u32 = 0x80;
    /// The command menu's cursor (the D-pad).
    pub const UP: u32 = 0x100;
    pub const DOWN: u32 = 0x200;
    pub const LEFT: u32 = 0x400;
    pub const RIGHT: u32 = 0x800;
    /// Start's: the camp menu.
    pub const PAUSE: u32 = 0x1000;
    /// Select's: the first-person view.
    pub const VIEW: u32 = 0x2000;
    pub const L3: u32 = 0x4000;
    pub const R3: u32 = 0x8000;
    pub const ALL: u32 = 0xffff;
}

/// Host API 1.20 (`clock_now`): the wall clock at the tick.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Clock {
    /// Milliseconds since 1970-01-01 00:00 UTC.
    pub unix_ms: i64,
    /// The player's local time is this many minutes ahead of UTC (None
    /// where the game cannot tell).
    pub offset_minutes: Option<i32>,
}

/// How far the player's local time is ahead of UTC as the game last said
/// (`set_local_offset`); `i32::MIN` while it has not.
static LOCAL_OFFSET: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(i32::MIN);

/// The game says how many minutes the player's local time is ahead of UTC
/// (None where it cannot tell). Said before the mods start, so a mod's
/// `kh2_init` reads the local time too.
pub fn set_local_offset(minutes: Option<i32>) {
    LOCAL_OFFSET.store(
        minutes.unwrap_or(i32::MIN),
        std::sync::atomic::Ordering::Relaxed,
    );
}

impl Clock {
    /// The system's clock now, with the offset the game last said.
    pub fn now() -> Clock {
        let unix_ms = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_millis().min(i64::MAX as u128) as i64);
        let offset = LOCAL_OFFSET.load(std::sync::atomic::Ordering::Relaxed);
        Clock {
            unix_ms,
            offset_minutes: (offset != i32::MIN).then_some(offset),
        }
    }
}

/// Host API 1.17 (`mission_state`, `mission_name`): the mission the room
/// runs.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MissionView {
    /// 1 running, 2 ended (cleared), 3 failed.
    pub state: u8,
    /// Its number in the room's setup; 0 for one a mod started.
    pub id: u32,
    /// Its file's name.
    pub name: String,
    /// A mod started it (`mission_start`), and which (`mission_stop`).
    pub by_mod: Option<usize>,
    /// The timer's readout in frames, and whether it counts down; None
    /// with no timer.
    pub timer: Option<(i32, bool)>,
    /// The three counts (None: the mission has not got that one), the
    /// combo counter and the stopwatch (frames).
    pub counts: [Option<i32>; 3],
    pub combo: Option<i32>,
    pub watch: Option<i32>,
    /// The end's code (0 while it runs).
    pub end: i32,
}

/// Host API 1.18: one of the room's exits (`exit_state`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Exit {
    /// Its spawn point's id in the room's setup.
    pub point: u32,
    /// Where it leads.
    pub world: u8,
    pub area: u8,
    pub entrance: u8,
    /// `exit_flag` bits.
    pub flags: u32,
    /// Its trigger zone: 0 a box, 1 a cylinder, 2 the whole room; the
    /// centre, the half sizes and the turn about the up axis.
    pub shape: u8,
    pub centre: [f32; 3],
    pub half: [f32; 3],
    pub yaw: f32,
}

pub mod exit_flag {
    /// Its point is on in the room now and it has not been taken (a point
    /// of another of the room's setups, or one the room's script switched
    /// off, is not).
    pub const OPEN: u32 = 1;
    /// The story keeps it shut.
    pub const STORY_SHUT: u32 = 2;
    /// A mod keeps it shut (`exit_block`).
    pub const MOD_SHUT: u32 = 4;
}

/// Host API 1.18: a room's fog (`room_fog_get`, `room_fog_set`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Fog {
    pub colour: [u8; 3],
    /// Where it starts and where it is full, from the camera.
    pub near: f32,
    pub far: f32,
    /// The least and the most of it, 0 to 255.
    pub min: f32,
    pub max: f32,
}

/// Host API 1.18: the room's own fog and light table, as its files give
/// them (a mod's changes not counted).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct RoomLook {
    pub fog: Option<Fog>,
    /// The sixteen colours that light the characters (RGBA, 0x80 = 1).
    pub lights: [[u8; 4]; 16],
}

/// Host API 1.18 (`solid_box`): a solid box of a mod's own in the room.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Solid {
    pub key: u32,
    pub centre: [f32; 3],
    pub half: [f32; 3],
    pub yaw: f32,
}

/// Host API 1.17: one of the game's shops.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Shop {
    /// The signal that opens it (its number).
    pub signal: i16,
    /// The items it would sell now, the mods' changes counted.
    pub goods: Vec<u16>,
}

/// Host API 1.17: progress the `save` group reads beside `SaveView`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ProgressView {
    /// Each world's state on the world map (0 hidden, 1 seen, 2 open, 3
    /// and up revisited), by world number.
    pub worlds: Vec<u8>,
    /// The menu flags' words (the Journal's entries and records).
    pub menu_flags: Vec<u32>,
    /// The chests' opened bits, a byte for eight.
    pub chests: Vec<u8>,
    /// The puzzle pieces owned: (puzzle, piece).
    pub pieces: std::collections::BTreeSet<(u8, u8)>,
    /// How many puzzles the game has.
    pub puzzles: u8,
    /// The workshop: its level (0 to 8), EXP, how many results are known
    /// and made, and what the Moogle holds of each material (item, count),
    /// in the game's material order. None before the item names are read.
    pub synthesis: Option<Synthesis>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Synthesis {
    pub level: u8,
    pub exp: u32,
    pub known: u32,
    pub made: u32,
    pub store: Vec<(u16, u16)>,
}

/// Host API 1.15 (`Snapshot::can`): what of the game's own windows and
/// rules the room has for the mods now. A function whose bit is clear
/// answers -2.
pub mod can {
    /// The room has the talk window's pictures (`talk_show`).
    pub const TALK: u32 = 1;
    /// The information bar and the prize lines (`info_show`).
    pub const INFO: u32 = 2;
    /// Reaction commands (`prompt_set`).
    pub const PROMPT: u32 = 4;
    /// The room has the battle's tables (`enemy_attack_sphere`).
    pub const ENEMY_ATTACK: u32 = 8;
    /// The room can hand over to a cutscene and come back
    /// (`cutscene_play`).
    pub const CUTSCENE: u32 = 16;
    /// Host API 1.16: Sora takes commands here (`player_cast`,
    /// `player_use_item`, `drive_change`, `deck_command`, `player_attack`).
    pub const ACT: u32 = 32;
    /// Host API 1.18: the room's collision takes shapes of a mod's own
    /// (`solid_box`): a room of a world, not the bare test arena.
    pub const SOLIDS: u32 = 64;
}

/// Host API 1.16 (`deck_command_get`): one command of the second deck's
/// lists as the game would show it now.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DeckCommand {
    /// The game's command number.
    pub command: u16,
    /// 1 a summon, 2 a party limit, 3 Dismiss (a summon is out).
    pub kind: u8,
    /// The deck would let the player decide it now.
    pub usable: bool,
    /// Its cost: Drive bars for a summon, 0 else.
    pub cost: u8,
}

/// Host API 1.16: the commands a mod has Sora take this tick, each as the
/// player's own command would be taken (and refused where his would be).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Acts {
    /// `player_attack`: an attack record of Sora's set, by the number
    /// `player_action_detail` gives while he swings it.
    pub attack: Option<u16>,
    /// `player_cast`: the magic (0 Fire to 5 Reflect) and Cure's target (0
    /// Sora, 1 + n party member n).
    pub cast: Option<(u8, u8)>,
    /// `player_use_item`: an item of his battle slots, by item number.
    pub item: Option<u16>,
    /// `drive_change`: a form (1 to 5), or 0 to revert.
    pub drive: Option<u8>,
    /// `deck_command`: a summon, a party limit or Dismiss, by command.
    pub deck: Option<u16>,
    /// `reaction_take`: Triangle's press.
    pub reaction: bool,
}

impl Acts {
    pub fn any(&self) -> bool {
        *self != Self::default()
    }
}

/// Host API 1.15 (`talk_show`, `talk_choice`): a talk window with a mod's
/// own text. `rows` empty: a plain window; else its choice rows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TalkAsk {
    /// The mod's own number for it (`TALK_CLOSED`).
    pub id: u32,
    /// Its text: a line feed starts a new line, a form feed a new page.
    pub text: String,
    pub rows: Vec<String>,
}

/// Host API 1.15 (`info_show`): a line for the information bar (kind 0) or
/// the prize lines at the left (kind 1, with one of the game's icons).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InfoAsk {
    pub id: u32,
    pub kind: u8,
    pub icon: u8,
    pub text: String,
}

/// Host API 1.15 (`prompt_set`): a Triangle prompt at a place of the mod's.
#[derive(Clone, Debug, PartialEq)]
pub struct Prompt {
    pub key: u32,
    pub label: String,
    pub centre: [f32; 3],
    pub radius: f32,
    /// 0: a sphere; else an upright cylinder of this height.
    pub height: f32,
}

/// Host API 1.15 (`enemy_attack_sphere`): an attack volume that strikes
/// Sora and the party for one tick, as an enemy's does.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EnemyAttack {
    /// The mod's own key: the same key on consecutive ticks is one attack,
    /// which strikes each of them once.
    pub key: u32,
    /// The ATKP row its damage and reaction come from; 0 is the game's
    /// default (`DEFAULT_ENEMY_ATKP`).
    pub atkp: u16,
    pub centre: [f32; 3],
    pub radius: f32,
    pub height: f32,
    /// The Strength and Magic the attack strikes with (0: the room's
    /// battle level's, as a common enemy's there).
    pub power: u16,
}

/// The ATKP row an enemy-side attack of row 0 takes: a Shadow's claw
/// swipe, the room Shadow's own (`player::enemy::CLAW_ATTACK`).
pub const DEFAULT_ENEMY_ATKP: u16 = 0;

/// Host API 1.15 (`cutscene_play`, `cutscene_play_made`): a scene to play
/// in place of the room, which comes back when it ends.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CutsceneAsk {
    /// One of the game's own: its world, area and event name (the entry's
    /// name in the room's script archive: `206`, `261a`).
    Game {
        id: u32,
        world: u8,
        area: u8,
        event: String,
    },
    /// One of the mod's own made scenes, by its file's name.
    Made { id: u32, name: String },
}

/// The most members in the party beside Sora (`party_join`): the game's
/// two and one more. [rewrite design: the original has two]
pub const PARTY_MAX: usize = 3;

/// What the `party` group reads (host API 1.4).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PartyView {
    /// The members beside Sora, in the party's order (0 Donald's gauge, 1
    /// Goofy's, 2 a third's).
    pub members: Vec<PartyMember>,
    /// The world's party row: Sora's slot, the two in the field, the
    /// reserve; each a member type (1 Donald, 2 Goofy, 3 the world's guest,
    /// 0x12 none) with bit 7 set when the story locks it.
    pub row: [u8; 4],
    /// The save holds the world's row (else `row` is the room's own).
    pub row_set: bool,
    /// The place's object of each member type (`place[t]`, 0 none).
    pub place: Vec<u16>,
    /// The place's own party objects (the area's friends list).
    pub friends: Vec<u16>,
    /// The character of each of the place's party objects.
    pub characters: Vec<(u16, u8)>,
    /// Host API 1.19 (`sound_voice_of`): each member's battle voice lines,
    /// in `members`' order (None for one with no voice bank here).
    pub voices: Vec<Option<Arc<SoraVoices>>>,
}

/// One member of the party (`party_member`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PartyMember {
    pub character: u8,
    /// Its body's object.
    pub object: u16,
    pub hp: i32,
    pub max_hp: i32,
    pub mp: i32,
    pub max_mp: i32,
    /// `party_flag` bits.
    pub flags: u32,
    pub position: [f32; 3],
    pub yaw: f32,
    /// Host API 1.14 (`party_stats`): the numbers it fights with.
    pub strength: i32,
    pub magic: i32,
    pub defense: i32,
}

/// A party member's state (`PartyMember::flags`).
pub mod party_flag {
    /// Out of the field: sent out (`party_out`) or left out by the row.
    pub const OUT: u32 = 1;
    /// Held out of the field for now by a Drive form, a summon, a limit or
    /// an event.
    pub const HELD: u32 = 2;
    /// Loading or fading: a change asked of it has not ended.
    pub const BUSY: u32 = 4;
    /// Down (KO).
    pub const DOWN: u32 = 8;
}

/// A change to the party a mod asks for (`party` group).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PartyOp {
    /// The place's party object joins as a member of its own.
    Join(u16),
    /// The member (by character) leaves the party; its record stays in
    /// the save.
    Remove(u8),
    /// The member leaves the field (true, fading out) or comes back beside
    /// Sora (false).
    Out(u8, bool),
    /// Sora calls the member by name (his call motion and line).
    Call(u8),
    /// Host API 1.14 (`party_set_hp`): the member's HP, from 1 to its
    /// most; a member that is down is left down.
    Hp(u8, i32),
    /// Host API 1.14 (`party_set_mp`): the member's MP, from 0 to its most.
    Mp(u8, i32),
}

/// Host API 1.14: what stands in the room beside the fighters (the
/// `world` group's `npc_`, `chest_` and `prize_` functions).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Room {
    pub npcs: Vec<Npc>,
    pub chests: Vec<RoomChest>,
    pub prizes: Vec<Prize>,
}

/// One of the room's people.
#[derive(Clone, Debug, PartialEq)]
pub struct Npc {
    /// Its object number (the game's object table).
    pub object: u32,
    /// Its talk's number (0: it has none), as `TALK_ENDED` gives it.
    pub talk: u16,
    /// `npc_flag` bits.
    pub flags: u32,
    pub position: [f32; 3],
    pub yaw: f32,
    /// Its model's name.
    pub name: Arc<str>,
}

pub mod npc_flag {
    /// In the room now (a person a zone brings is away until it does).
    pub const HERE: u32 = 1;
    /// Sora can talk to it now.
    pub const TALKS: u32 = 2;
    /// Host API 1.18: a mod hides it (`npc_hide`).
    pub const HIDDEN: u32 = 4;
}

/// One of the room's chests.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RoomChest {
    pub object: u32,
    /// The item inside (0: the game has no row for the chest).
    pub item: u16,
    /// 0 closed, 1 opening, 2 opened.
    pub state: u8,
    pub position: [f32; 3],
    pub yaw: f32,
    /// Host API 1.17 (`chest_bit`): its bit among the save's opened
    /// chests (0: it has none).
    pub bit: u16,
}

/// A prize lying in the room: an orb, or an item's box.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Prize {
    /// `prize::*` for an orb, `prize::ITEM` for an item's box.
    pub kind: u8,
    /// The item of a box (0 for an orb).
    pub item: u16,
    pub position: [f32; 3],
}

/// The prizes' kinds (`prize_state`, `prize_drop`): the game's own
/// numbers for its orbs.
pub mod prize {
    pub const SMALL_HP: u8 = 0;
    pub const BIG_HP: u8 = 1;
    pub const BIG_MUNNY: u8 = 2;
    pub const MEDIUM_MUNNY: u8 = 3;
    pub const SMALL_MUNNY: u8 = 4;
    pub const SMALL_MP: u8 = 5;
    pub const BIG_MP: u8 = 6;
    pub const SMALL_DRIVE: u8 = 7;
    pub const BIG_DRIVE: u8 = 8;
    /// An item's box (`prize_state` only).
    pub const ITEM: u8 = 100;
}

/// Host API 1.14 (`touch_state`): a finger on the screen.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Touch {
    /// The same number while the finger stays down.
    pub id: u32,
    /// 1 it came down this tick, 2 it is down, 3 it went up this tick.
    pub phase: u8,
    /// Where, on the HUD's canvas.
    pub at: [f32; 2],
}

/// One item of the game's item table with a name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ItemName {
    /// The item number (what `item_count` and the ability slots use).
    pub id: u16,
    /// Its category (0 consumable, ..., 0x13 ability).
    pub kind: u8,
    pub name: String,
    /// Host API 1.14 (`item_icon`): its icon in the menus (`hud_icon`).
    pub icon: u8,
}

/// One of the game's enemies a mod brings into the room (`enemy_spawn`).
#[derive(Clone, Debug, PartialEq)]
pub struct Spawn {
    /// Its model name (`enemy_kinds`).
    pub kind: String,
    pub position: [f32; 3],
    pub yaw: f32,
    /// A practice dummy (`enemy_spawn_dummy`, host API 1.8): its HP held
    /// at its most and its attacks reaching no one.
    pub dummy: bool,
}

/// What the `save` group reads (host API 1.3).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SaveView {
    /// None in a room with no battle state (the test room's arena).
    pub munny: Option<u32>,
    /// The item stock: item number and count.
    pub items: Arc<std::collections::BTreeMap<u16, u8>>,
    /// Sora's 80 ability slots: the ability number, 0x8000 when equipped.
    pub abilities: Arc<Vec<u16>>,
    /// The Drive gauge: the part of a bar filled (0..100), full bars, bars.
    pub drive: [u8; 3],
    /// The story flags' words (`story_flag`), None without an area.
    pub story: Option<Arc<Vec<u32>>>,
    /// Host API 1.13 (`player_stats`): Sora's numbers.
    pub stats: Option<Stats>,
    /// Host API 1.13 (`equipment`): what Sora wears, as item numbers: his
    /// weapon (one), armor, accessories and the items in his battle slots
    /// (0: an empty slot).
    pub equipment: Arc<[Vec<u16>; 4]>,
    /// Host API 1.14 (`magic_level`): the level of Fire, Blizzard,
    /// Thunder, Cure, Magnet and Reflect (0: not learnt); None in a room
    /// with no magic.
    pub magic: Option<[u8; 6]>,
    /// Host API 1.14 (`form_state`): the Drive forms 1 to 6 (Valor,
    /// Wisdom, Limit, Master, Final, Antiform): level, EXP, owned.
    pub forms: Option<[(u8, i32, bool); 6]>,
    /// Host API 1.14 (`summon_state`): the summons' shared level and EXP.
    pub summon: Option<(u8, i32)>,
}

impl SaveView {
    /// A story flag, as the game tests it (area::progress::Progress::test:
    /// the flag's world in bits 10 up, eight words a world).
    pub fn story_flag(&self, flag: u32) -> Option<bool> {
        let words = self.story.as_ref()?;
        if flag == 0xffff {
            return Some(false);
        }
        let w = (flag as i32 >> 10) as usize * 8 + ((flag & 0x3ff) >> 5) as usize;
        Some(words.get(w).is_some_and(|v| v & (1 << (flag & 0x1f)) != 0))
    }
}

/// Sora's ability slots, as the game keeps them.
pub const ABILITY_SLOTS: usize = 80;

/// A change to the game's progress a mod asks for (`save` group).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SaveOp {
    Munny(u32),
    /// Item number, count (0 takes it out of the stock).
    Item(u16, u8),
    /// Ability slot (0..80), its value (ability number | 0x8000 equipped).
    AbilitySlot(u8, u16),
    /// Full bars, bars (the part of a bar filled stays).
    Drive(u8, u8),
    /// A story flag set (its script runs, as when the game sets it) or
    /// cleared.
    StoryFlag(u32, bool),
    /// Host API 1.13 (`drive_gauge_fill`): the part of a bar filled (0 to
    /// 99) and the full bars (no more than the gauge has).
    DriveFill(u8, u8),
    /// Host API 1.14 (`magic_level_set`): a spell (0 Fire to 5 Reflect)
    /// and its level (0 takes it away, 3 the most).
    Magic(u8, u8),
    /// Host API 1.16 (`equip`): what Sora wears: kind (0 Keyblade, 1
    /// armor, 2 accessory), slot, item (0: the slot emptied). The item
    /// comes out of the stock and the one worn goes back to it.
    Equip(u8, u8, u16),
    /// Host API 1.17 (`world_state_set`): a world and its state on the
    /// world map (0 hidden, 1 seen, 2 open).
    World(u8, u8),
    /// Host API 1.17 (`menu_flag_set`): a menu flag set or cleared.
    MenuFlag(u32, bool),
    /// Host API 1.17 (`chest_opened_set`): a chest's bit set or cleared.
    Chest(u16, bool),
    /// Host API 1.17 (`puzzle_piece_set`): a puzzle piece owned or not.
    Piece(u8, u8, bool),
    /// Host API 1.17 (`synthesis_stock_set`): a material (item number)
    /// and how many of it the Moogle holds.
    SynthesisStock(u16, u16),
    /// Host API 1.17 (`player_exp_add`): EXP for Sora, with the levels it
    /// brings.
    Exp(u32),
    /// Host API 1.17 (`form_level_set`): a Drive form raised to a level by
    /// the EXP that takes.
    FormLevel(u8, u8),
    /// Host API 1.17 (`summon_level_set`): the summons' level raised.
    SummonLevel(u8),
}

impl Snapshot {
    pub fn key(&self, code: i32) -> (bool, bool, bool) {
        if !(1..KEYS.len() as i32).contains(&code) {
            return (false, false, false);
        }
        let bit = 1u128 << code;
        (
            self.keys.down & bit != 0,
            self.keys.pressed & bit != 0,
            self.keys.released & bit != 0,
        )
    }

    pub fn button(&self, code: i32) -> (bool, bool, bool) {
        if !(0..BUTTONS.len() as i32).contains(&code) {
            return (false, false, false);
        }
        let bit = 1u32 << code;
        (
            self.pad.down & bit != 0,
            self.pad.pressed & bit != 0,
            self.pad.released & bit != 0,
        )
    }
}

/// A camera a mod puts in place of the game's.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum CameraOverride {
    Look {
        eye: [f32; 3],
        target: [f32; 3],
        fov: f32,
    },
    Matrix {
        matrix: [f32; 16],
        fov: f32,
    },
}

/// One HUD vertex: canvas x, y; texture u, v (0..1); colour 0xRRGGBBAA.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Vertex {
    pub x: f32,
    pub y: f32,
    pub u: f32,
    pub v: f32,
    pub rgba: u32,
}

#[derive(Clone, Debug, PartialEq)]
pub enum HudDraw {
    /// Texture 0 is plain white. Blend 0 alpha, 1 additive.
    Triangles {
        texture: u32,
        blend: u8,
        vertices: Vec<Vertex>,
    },
    Text {
        x: f32,
        y: f32,
        size: f32,
        rgba: u32,
        /// 0 left of x, 0.5 centred, 1 right.
        align: f32,
        face: u8,
        /// Host API 1.14 (`hud_text_font`): 0 for one of the game's faces
        /// (`face`), else one of the mod's own fonts (`font_asset`).
        font: u32,
        text: String,
    },
    /// Host API 1.14 (`hud_game_text`): a text in the game's own font.
    GameText {
        x: f32,
        y: f32,
        size: f32,
        rgba: u32,
        align: f32,
        text: String,
    },
    /// Host API 1.14 (`hud_icon`): one of the game's own icons, a square
    /// of `size` with its top left at x, y.
    Icon {
        icon: u8,
        x: f32,
        y: f32,
        size: f32,
        rgba: u32,
    },
    /// Host API 1.14 (`hud_clip`): the mod's draws after this one, to the
    /// end of the tick or the next of these, are cut to the rectangle (x,
    /// y, width, height); None draws them whole again.
    Clip(Option<[f32; 4]>),
    /// Host API 1.19 (`hud_layer`): the mod's draws after this one, to the
    /// end of the tick or the next of these, go on this layer (`hud_layer`).
    Layer(u8),
}

/// Host API 1.19: where a mod's HUD draws go (`hud_layer`).
pub mod hud_layer {
    /// Over the game's HUD, not drawn while a menu is up (as before 1.19).
    pub const OVER: u8 = 0;
    /// Under the game's HUD, over the scene.
    pub const UNDER: u8 = 1;
    /// Over everything, drawn while a menu is up too.
    pub const TOP: u8 = 2;
}

/// Host API 1.19: the screens besides the field, the title and the world
/// map a mod asks to draw and sound on (`hud_screens`).
pub mod hud_screen {
    pub const CUTSCENE: u32 = 1;
    pub const ENDING: u32 = 2;
    pub const GUMMI_SHIP: u32 = 4;
    pub const ALL: u32 = 7;
}

/// Host API 1.19: the game's HUD parts a mod can ask the place of
/// (`hud_part_rect`).
pub mod hud_part {
    /// Sora's gauges (HP, MP, Drive) with his face.
    pub const GAUGE: usize = 0;
    pub const COMMAND_MENU: usize = 1;
    /// The navigation map.
    pub const MAP: usize = 2;
    /// The information bar's line.
    pub const INFO: usize = 3;
    /// The locked enemy's HP bar.
    pub const TARGET: usize = 4;
    /// The first and the second party member's gauge.
    pub const MEMBER_1: usize = 5;
    pub const MEMBER_2: usize = 6;
    pub const COUNT: usize = 7;
}

/// Host API 1.19: where an effect file comes from (`effect_file`,
/// `effect_asset`) and a video (`video_open`, `video_open_game`).
#[derive(Clone, Debug, PartialEq)]
pub enum FileSource {
    /// One of the game's files, by its path in the install or a movie's
    /// name.
    Game(String),
    /// One of the mod's own files, read whole.
    Asset(Arc<Vec<u8>>),
}

/// Host API 1.19 (`effect_file`, `effect_asset`): an effect file a mod
/// asks for, under the number it will name it by.
#[derive(Clone, Debug, PartialEq)]
pub struct EffectFile {
    pub file: u32,
    pub source: FileSource,
}

/// Host API 1.19: what a started effect is tied to. A bone of -1 is the
/// one the file gives the element.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum EffectAnchor {
    /// A place of the room; the facing (radians about the up axis).
    At([f32; 3], f32),
    Sora(i32),
    /// A party member by its place (1 the first).
    Member(u8, i32),
    /// An enemy by its id.
    Enemy(u32, i32),
}

/// Host API 1.19: a mod's change to its effects.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum EffectOp {
    Start {
        handle: u32,
        file: u32,
        element: u16,
        anchor: EffectAnchor,
    },
    Move(u32, [f32; 3]),
    Face(u32, [f32; 3]),
    Scale(u32, [f32; 3]),
    /// Red, green, blue, alpha, 1 a lane's full value.
    Colour(u32, [f32; 4]),
    /// 0 and up: faded out over that many ticks (0 at once); below 0: a
    /// looping effect plays out its end.
    Stop(u32, i16),
}

/// Host API 1.19: the mods' effect files and running effects, each with
/// the mod's slot.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct EffectsView {
    /// (slot, file, state, the ids of its elements): state 1 read, -4 not
    /// a file the game can read. A file still being read is not listed.
    pub files: Vec<(usize, u32, i8, Arc<Vec<u16>>)>,
    /// (slot, handle) of each effect still running.
    pub alive: Vec<(usize, u32)>,
}

/// Host API 1.19: a mod's change to its videos.
#[derive(Clone, Debug, PartialEq)]
pub enum VideoOp {
    Open {
        id: u32,
        /// The mod's texture its pictures go to.
        texture: u32,
        source: FileSource,
        gain: f32,
    },
    Close(u32),
}

/// Host API 1.19 (`video_state`): one of the mods' videos.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct VideoView {
    pub slot: usize,
    pub id: u32,
    /// 1 playing, 2 ended, -4 could not be opened or decoded.
    pub state: i8,
    pub width: u32,
    pub height: u32,
    /// Milliseconds played.
    pub ms: u32,
}

/// Host API 1.19 (`map_marker`): a mark of a mod's on the navigation map.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Marker {
    pub key: u32,
    pub at: [f32; 3],
    pub rgba: u32,
}

#[derive(Clone, Debug, PartialEq)]
pub enum TextureOp {
    /// Made or replaced: straight RGBA, gamma space.
    Put {
        id: u32,
        width: u32,
        height: u32,
        rgba: Arc<Vec<u8>>,
    },
    Delete(u32),
}

#[derive(Clone, Debug, PartialEq)]
pub enum SoundOp {
    Create {
        id: u32,
        channels: u16,
        rate: u32,
        samples: Arc<[i16]>,
        looped: Option<(u32, u32)>,
    },
    Play {
        id: u32,
        voice: u32,
        gain: f32,
        pitch: f32,
        pan: f32,
    },
    /// One of the game's own sounds (`api::GAME_SOUNDS`): its se000
    /// number.
    Game {
        sound: u32,
        voice: u32,
        gain: f32,
        pitch: f32,
        pan: f32,
    },
    Stop(u32),
    /// Host API 1.14 (`music_play`): one of the mod's clips as its music,
    /// in place of what it played before, faded in over `fade` ticks.
    Music {
        id: u32,
        gain: f32,
        fade: u16,
    },
    /// Host API 1.14 (`music_play_game`): one of the game's own tracks
    /// (`bgm/music<track>`) as the mod's music.
    MusicGame {
        track: u16,
        gain: f32,
        fade: u16,
    },
    /// Host API 1.14 (`music_stop`): the mod's music fades out over this
    /// many ticks and ends.
    MusicStop(u16),
    /// Host API 1.14 (`music_pause`): the mod's music held or let go on.
    MusicPause(bool),
    /// Host API 1.14 (`sound_move`, `sound_follow`): a playing voice moved
    /// to a new gain and pan.
    Place {
        voice: u32,
        gain: f32,
        pan: f32,
    },
}

/// Host API 1.14: what a mod's own model file is (`model_asset`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ModelKind {
    /// A `.glb` or self-contained `.gltf`, drawn as made content's models
    /// are.
    Gltf,
    /// The game's own model format, an `.mdlx`.
    Mdlx,
}

/// Host API 1.14: one of a mod's own models for the game to read
/// (`model_asset`). Its draws name it by `key`, a name no model of the
/// game has and no mod can write (`asset_model_key`).
#[derive(Clone, Debug, PartialEq)]
pub struct ModelAsset {
    pub key: String,
    pub kind: ModelKind,
    pub bytes: Arc<Vec<u8>>,
    /// An `.mdlx`'s motions: the `.mset` of the same name beside it.
    pub motions: Option<Arc<Vec<u8>>>,
}

/// The name the draws of mod `owner`'s model `id` carry.
pub fn asset_model_key(owner: u64, id: u32) -> String {
    format!("@{owner}/{id}")
}

/// Whether a drawn model's name is one of a mod's own models.
pub fn is_asset_model(name: &str) -> bool {
    name.starts_with('@')
}

/// Host API 1.14 (`font_asset`): the game's reader of a font file. It
/// gives the font's measure (a size and a text to the text's width, line
/// height and ascent, in canvas units), or None for bytes that are no font.
#[derive(Clone)]
pub struct FontLoad(pub Arc<FontLoadFn>);

pub type FontMeasureFn = dyn Fn(f32, &str) -> [f32; 3] + Send + Sync;
pub type FontLoadFn = dyn Fn(&[u8]) -> Option<Arc<FontMeasureFn>> + Send + Sync;

impl std::fmt::Debug for FontLoad {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("FontLoad")
    }
}

/// An attack volume a mod puts in the field for one tick (`attack_sphere`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Attack {
    /// The mod's own key: the same key on consecutive ticks is one attack,
    /// which strikes each enemy once.
    pub key: u32,
    /// The ATKP row its damage and reaction come from; 0 is the game's
    /// default (`DEFAULT_ATKP`).
    pub atkp: u16,
    /// Its centre in field units.
    pub centre: [f32; 3],
    pub radius: f32,
    /// 0: a sphere; else an upright cylinder of this height, as the game's
    /// body attack shapes.
    pub height: f32,
}

/// The ATKP row a mod's attack of row 0 takes: 126, the Keyblade's first
/// ground combo hit (W_EX010, docs/tasks/T064, T434).
pub const DEFAULT_ATKP: u16 = 126;

/// One of the game's own models drawn for one tick (`model_show`).
#[derive(Clone, Debug, PartialEq)]
pub struct ModelDraw {
    /// Its name in the game's `obj/` folder, without `.mdlx`.
    pub name: String,
    /// Its transform in the field (column-major, scale included).
    pub matrix: [f32; 16],
    /// Posed in one of its own motions (`model_play`, host API 1.3).
    pub motion: Option<ModelMotion>,
    /// Lit by the area's light (`model_play` flag 2).
    pub lit: bool,
    /// Posed by the mod: each bone's matrix in the model's root space, as
    /// `player_bones` gives Sora's (`model_pose`, host API 1.6). Drawn
    /// only when the count is the model's.
    pub bones: Option<Arc<Vec<[f32; 16]>>>,
    /// Host API 1.19 (`model_shadows`): it casts a shadow on the ground.
    pub shadow: bool,
    /// Host API 1.19 (`model_asset_clip`): one of a glTF model's own
    /// animations, by its place in the file (`slot`).
    pub clip: Option<ModelMotion>,
}

/// One of a game model's motions as the game reads it for the mods: each
/// tick's bone matrices (each in the model's root space, its root's own
/// move taken out, as `player_bones` gives Sora's), and the tick a loop
/// goes back to.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MotionFrames {
    pub frames: Vec<Vec<[f32; 16]>>,
    pub loop_start: usize,
}

impl MotionFrames {
    /// The frame `time` ticks in: past the end it goes round from the loop
    /// frame when `looped`, else holds the last. None when empty.
    pub fn at(&self, time: f32, looped: bool) -> Option<&[[f32; 16]]> {
        let last = self.frames.len().checked_sub(1)?;
        let t = time.max(0.) as usize;
        let i = if t <= last {
            t
        } else if looped {
            let start = self.loop_start.min(last);
            start + (t - start) % (last + 1 - start)
        } else {
            last
        };
        self.frames.get(i).map(Vec::as_slice)
    }
}

/// The longest motion name a mod may give.
pub const MOTION_NAME: usize = 48;

/// A motion's name as the game keys it: a slot of the model's
/// `obj/<model>.mset` in decimal (`"550"`), or one of its event motions as
/// the event scripts name it, a folder and a file (`"ex/EEX00010E"`: the
/// game's `anm/<language>/ex/<model>/EEX00010E.anb`). None for anything
/// else.
pub fn motion_name(name: &[u8]) -> Option<String> {
    let text = std::str::from_utf8(name).ok()?;
    if text.is_empty() || text.len() > MOTION_NAME {
        return None;
    }
    if text.bytes().all(|b| b.is_ascii_digit()) {
        let slot: u32 = text.parse().ok()?;
        return (slot < MOTION_SLOT_LIMIT).then(|| slot.to_string());
    }
    let (dir, file) = text.split_once('/')?;
    let part = |p: &str| !p.is_empty() && p.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_');
    (part(dir) && part(file)).then(|| text.to_owned())
}

/// The highest motion slot a set may hold (`api::MOTION_SLOTS`).
pub const MOTION_SLOT_LIMIT: u32 = 1024;

/// Sora's battle voice lines (00battle `vtbl`'s rows for him): each row's
/// kind and its five sound numbers in the bank (negative: none), and the
/// bank's number in the field's sound banks.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SoraVoices {
    pub bank: u16,
    pub rows: Vec<(u8, [i8; 5])>,
}

impl SoraVoices {
    /// The sound id (bank x 1000 + sound) of line `line` (0..5) of kind
    /// `kind`, when the row has one there.
    pub fn line(&self, kind: u8, line: usize) -> Option<u32> {
        let (_, sounds) = self.rows.iter().find(|(k, _)| *k == kind)?;
        let sound = u32::try_from(*sounds.get(line)?).ok()?;
        Some(u32::from(self.bank) * 1000 + sound)
    }
}

/// A game model's motion a mod plays (`model_play`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ModelMotion {
    /// The slot in the model's `obj/<name>.mset`.
    pub slot: u32,
    /// Ticks into it (60 a second).
    pub time: f32,
    /// Past its end it goes round from its loop frame; else it holds the
    /// last frame.
    pub looped: bool,
}

/// One corner of a mod's own mesh (`mesh_create`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MeshVertex {
    /// In the mesh's own space (field units once drawn with a matrix).
    pub position: [f32; 3],
    pub normal: [f32; 3],
    /// Texture position, 0..1 across the mesh's picture.
    pub uv: [f32; 2],
    /// Its colour, multiplied with the picture (0xRRGGBBAA): the mod's own
    /// lighting goes here.
    pub rgba: u32,
}

#[derive(Clone, Debug, PartialEq)]
pub enum MeshOp {
    /// Made: triangles (three indices each) and the picture they wear
    /// (straight RGBA, gamma space; `width` 0: none, plain white).
    Put {
        id: u32,
        vertices: Arc<Vec<MeshVertex>>,
        indices: Arc<Vec<u32>>,
        width: u32,
        height: u32,
        rgba: Arc<Vec<u8>>,
    },
    /// Its vertices replaced (as many as it was made with): a mesh the mod
    /// moves itself, as a skinned one.
    Update {
        id: u32,
        vertices: Arc<Vec<MeshVertex>>,
    },
    Delete(u32),
}

/// One of a mod's meshes drawn for one tick (`mesh_show`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MeshDraw {
    pub id: u32,
    /// Its transform in the field (column-major, scale included).
    pub matrix: [f32; 16],
    /// Drawn in front of the room (a first-person weapon never sinks into
    /// a wall it is held against).
    pub front: bool,
    /// Lit by the area's light where it stands, as the game's characters
    /// are (`actor_light`; host API 1.3).
    pub lit: bool,
}

/// Host API 1.10 (`deck_party`): a mod's own command where the second
/// command deck shows Party, with its label and the rows of its list.
/// [rewrite design: the original has no mods]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DeckParty {
    pub label: String,
    pub rows: Vec<String>,
}

/// What one mod asks of the game. The first group holds until the mod
/// changes it; the second applies once (cleared before each tick); the HUD
/// list is the last tick's; the queues are taken by the game.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Requests {
    pub lock: bool,
    pub block: u32,
    /// `hud` bits hidden.
    pub hide_hud: u32,
    pub hide_weapon: bool,
    /// The mouse is held in the window and its pointer hidden (while the
    /// field runs).
    pub capture_mouse: bool,
    /// Host API 1.22 (`text_capture`): the keyboard and the pads' buttons are
    /// the mods' alone, on every screen.
    pub capture_text: bool,
    pub camera: Option<CameraOverride>,
    pub pose: Option<Arc<Vec<[f32; 16]>>>,
    /// The mod decides who stands in the field (`party_manage`, host API
    /// 1.4): the game stops following the world's row and its Party list
    /// and Auto Change send events instead.
    pub party_manage: bool,
    /// Host API 1.10: the mod's own command in the second deck's Party
    /// row (`deck_party`).
    pub deck_party: Option<Arc<DeckParty>>,

    pub position: Option<[f32; 3]>,
    pub yaw: Option<f32>,
    pub hp: Option<i32>,
    pub mp: Option<i32>,
    pub attacks: Vec<Attack>,
    pub models: Vec<ModelDraw>,
    /// Models `model_bounds` asked about that the game has not read yet.
    pub model_loads: Vec<String>,
    /// Motions `model_motion_length` / `model_motion_bones` asked about
    /// that are not read yet: model name and motion name.
    pub motion_loads: Vec<(String, String)>,
    pub mesh_draws: Vec<MeshDraw>,

    pub hud: Vec<HudDraw>,

    pub textures: Vec<TextureOp>,
    pub sounds: Vec<SoundOp>,
    pub meshes: Vec<MeshOp>,
    /// Changes to the game's progress, in the order asked (taken each
    /// field tick; off the field none can be asked).
    pub save: Vec<SaveOp>,
    /// Enemies to bring in this tick.
    pub spawns: Vec<Spawn>,
    /// Host API 1.14 (`prize_drop`): orbs to drop this tick: kind, place.
    pub prizes: Vec<(u8, [f32; 3])>,
    /// Host API 1.5: `title_release` was called (the title takes its
    /// input back).
    pub title_release: bool,
    /// Changes to the party, in the order asked (taken each field tick).
    pub party: Vec<PartyOp>,
    /// Host API 1.13: changes to the room's enemies, in the order asked.
    pub enemy_ops: Vec<EnemyOp>,
    /// Host API 1.13 (`effect_play`): system effects to play this tick, by
    /// number and place.
    pub effects: Vec<(u16, [f32; 3])>,
    /// Host API 1.13 (`pad_rumble`): this tick's asks.
    pub rumble: Vec<Rumble>,
    /// Host API 1.14 (`model_asset`): the mod's own models to read, kept
    /// until the field takes them.
    pub model_assets: Vec<ModelAsset>,
    /// Host API 1.14 (`model_texture`, `model_asset_texture`): the
    /// textures the mod put on models it shows, each a model name, the
    /// place among the model's textures and the mod's texture. They stay
    /// until the mod takes them off.
    pub model_textures: Vec<(String, u32, u32)>,
    /// Host API 1.14 (`font_asset`): the mod's own fonts for the text
    /// painter, each its number and its file's bytes, kept until taken.
    pub fonts: Vec<(u32, Arc<Vec<u8>>)>,
    /// Host API 1.14 (`game_music_hold`): the mod holds the field's own
    /// music silent (the ticks its fade took), until it lets go or stops.
    pub music_hold: Option<u16>,
    /// The fade its last giving back asked for, in ticks (None: it has
    /// not given the music back).
    pub music_release: Option<u16>,
    /// Host API 1.15 (`prompt_set`): the mod's Triangle prompts; they stay
    /// until the mod clears them.
    pub prompts: Vec<Prompt>,
    /// Host API 1.15 (`enemy_attack_sphere`): this tick's volumes that
    /// strike Sora and the party.
    pub enemy_attacks: Vec<EnemyAttack>,
    /// Host API 1.15 (`talk_show`, `talk_choice`): a talk window asked
    /// for, kept until the field takes it; and `talk_close`.
    pub talk: Option<TalkAsk>,
    pub talk_close: bool,
    /// Host API 1.15 (`info_show`): lines for the information bar and the
    /// prize lines, kept until the field takes them.
    pub infos: Vec<InfoAsk>,
    /// Host API 1.15 (`cutscene_play`): a scene asked for this tick.
    pub cutscene: Option<CutsceneAsk>,
    /// Host API 1.16: the commands Sora is to take this tick.
    pub acts: Acts,
    /// Host API 1.16 (`player_tune`): Sora's speed, jump height and fastest
    /// fall in percent, held until changed (0: not set, the game's own).
    pub tune: [u16; 3],
    /// Host API 1.16 (`ability_grant`): abilities Sora has while the mod
    /// holds them, on top of his own; the save is not touched.
    pub grants: Vec<u16>,
    /// Host API 1.16 (`field_speed`): the field's speed in percent (0: it
    /// stands still) and for how many ticks, asked this tick.
    pub speed: Option<(u8, u16)>,
    /// Host API 1.16 (`deck_rows`): the mod's rows at the end of the Magic
    /// list and of the Items list, held until changed.
    pub deck_rows: [Vec<String>; 2],
    /// Host API 1.16 (`deck_attack`): the mod's label in the Attack row's
    /// place, held until cleared.
    pub deck_attack: Option<String>,
    /// Host API 1.16 (`damage_scale`): percent of the damage Sora takes,
    /// the party members take and the enemies take, held until changed
    /// (None: not set).
    pub damage: [Option<u16>; 3],
    /// Host API 1.16 (`player_invulnerable`): ticks asked this tick.
    pub invulnerable: u16,
    /// Host API 1.16 (`enemy_invulnerable`): enemy id and ticks, asked
    /// this tick.
    pub enemy_invulnerable: Vec<(u32, u16)>,
    /// Host API 1.17 (`mission_start`): the mission file asked for this
    /// tick; (`mission_stop`): the mod's own mission dropped.
    pub mission: Option<String>,
    pub mission_stop: bool,
    /// Host API 1.17 (`shop_open`): the shop to open this tick.
    pub shop_open: Option<i16>,
    /// Host API 1.17 (`shop_stock`): the mod's changes to what shops
    /// sell, held until changed: shop signal, item, true added / false
    /// taken out.
    pub shop_stock: Vec<(i16, u16, bool)>,
    /// Host API 1.18 (`enemy_freeze`): this tick's asks, enemy and ticks
    /// (0 lets it go).
    pub enemy_freeze: Vec<(u32, u16)>,
    /// Host API 1.18 (`enemy_target`): the party member (1 + its slot)
    /// each enemy is turned on while the mod holds it. Of this room.
    pub enemy_targets: Vec<(u32, u8)>,
    /// Host API 1.18, of this room (the game empties them as it is left):
    /// the mod's solid boxes, the destinations whose exits it shuts, its
    /// fog, its tint (0x80 = 1), its rows of the light table, and the
    /// people and chests it hides (their places in the room's lists).
    pub solids: Vec<Solid>,
    pub exits_shut: Vec<(u8, u8)>,
    pub fog: Option<Fog>,
    pub tint: Option<[u8; 3]>,
    pub lights: Vec<(u8, [u8; 4])>,
    pub npcs_hidden: Vec<u16>,
    pub chests_hidden: Vec<u16>,
    /// Host API 1.19. One tick: effect files asked for, changes to the
    /// mod's effects and videos, a camera shake (strength in field units,
    /// ticks).
    pub effect_files: Vec<EffectFile>,
    pub effect_ops: Vec<EffectOp>,
    pub videos: Vec<VideoOp>,
    pub shake: Option<(f32, u16)>,
    /// Held: the other screens its HUD and sound go to (`hud_screen`), its
    /// marks on the navigation map (until the room is left), and whether
    /// the models it shows cast shadows.
    pub hud_screens: u32,
    pub markers: Vec<Marker>,
    pub shadows: bool,
    /// Host API 1.20. Held: the mod's entry in the camp menu (its label
    /// and its help line). One tick: its open camp page is closed.
    pub camp_entry: Option<(String, String)>,
    pub camp_close: bool,
}

impl Requests {
    /// Outside the field nothing takes the requests: what makes or changes
    /// a texture, a sound or a mesh is kept for the field (only the last
    /// change of each), and sounds asked to play, which cannot, are left
    /// out, so a mod ticked on the title screen for minutes holds no more
    /// than it made. [rewrite design: the original has no mods]
    pub fn keep_for_field(&mut self) {
        let last = |ids: &mut Vec<u32>, id: u32| -> bool {
            if ids.contains(&id) {
                return false;
            }
            ids.push(id);
            true
        };
        // Textures: the last op of each id (ids are never reused).
        let mut seen = Vec::new();
        let mut kept: Vec<TextureOp> = Vec::new();
        for op in std::mem::take(&mut self.textures).into_iter().rev() {
            let id = match &op {
                TextureOp::Put { id, .. } | TextureOp::Delete(id) => *id,
            };
            if last(&mut seen, id) {
                kept.push(op);
            }
        }
        kept.reverse();
        self.textures = kept;
        // Sounds: the clips made; plays and stops are dropped.
        self.sounds
            .retain(|op| matches!(op, SoundOp::Create { .. }));
        // Meshes: a mesh made then deleted goes; else its making and its
        // last update.
        let deleted: Vec<u32> = self
            .meshes
            .iter()
            .filter_map(|op| match op {
                MeshOp::Delete(id) => Some(*id),
                _ => None,
            })
            .collect();
        let mut updated = Vec::new();
        let mut kept: Vec<MeshOp> = Vec::new();
        for op in std::mem::take(&mut self.meshes).into_iter().rev() {
            match &op {
                MeshOp::Delete(_) => kept.push(op),
                MeshOp::Put { id, .. } if !deleted.contains(id) => kept.push(op),
                MeshOp::Update { id, .. } if !deleted.contains(id) && last(&mut updated, *id) => {
                    kept.push(op)
                }
                _ => {}
            }
        }
        kept.reverse();
        self.meshes = kept;
    }

    pub(crate) fn begin_tick(&mut self) {
        self.position = None;
        self.yaw = None;
        self.hp = None;
        self.mp = None;
        self.attacks.clear();
        self.models.clear();
        self.model_loads.clear();
        self.motion_loads.clear();
        self.save.clear();
        self.spawns.clear();
        self.prizes.clear();
        self.party.clear();
        self.mesh_draws.clear();
        self.hud.clear();
        self.title_release = false;
        self.enemy_ops.clear();
        self.effects.clear();
        self.rumble.clear();
        self.enemy_attacks.clear();
        self.cutscene = None;
        self.acts = Acts::default();
        self.speed = None;
        self.invulnerable = 0;
        self.enemy_invulnerable.clear();
        self.mission = None;
        self.mission_stop = false;
        self.shop_open = None;
        self.enemy_freeze.clear();
        self.effect_files.clear();
        self.effect_ops.clear();
        self.videos.clear();
        self.shake = None;
        self.camp_close = false;
    }

    /// The room was left: what a mod asked of that room is over (host API
    /// 1.18's room changes; the prompts of 1.15 go the same way).
    pub fn room_left(&mut self) {
        self.prompts.clear();
        self.enemy_targets.clear();
        self.solids.clear();
        self.exits_shut.clear();
        self.fog = None;
        self.tint = None;
        self.lights.clear();
        self.npcs_hidden.clear();
        self.chests_hidden.clear();
        self.markers.clear();
    }
}

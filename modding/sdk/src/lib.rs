//! # kh2mod: code mods for Kingdom Hearts II Re:Written
//!
//! **Terms.** Every code mod for this game must publish its source code under
//! an open-source license and must be free: never sold, never paywalled,
//! never early access for money. Post it anywhere you like (GameBanana, Game
//! Jolt, Nexus Mods, GitHub, ...). A mod never includes another game's files;
//! the player supplies their own legally obtained copy through `needs`.
//! The full terms: docs/modding/MOD-TERMS.md.
//!
//! A code mod is a Rust library compiled to `wasm32-unknown-unknown`, put in a
//! `.kh2mod` with a `mod.json`. The game calls it once at start
//! ([`Mod::init`]) and 60 times a second ([`Mod::tick`]): on every screen
//! for a mod whose `mod.json` says `"api": "1.3"` or later, only while a
//! room is shown for one that says less. Everything it can see or change goes through this crate's
//! functions, which wrap host API v1 (module `kh2`, see [`sys`]).
//!
//! ```ignore
//! use kh2mod::prelude::*;
//!
//! struct Hello;
//!
//! impl Mod for Hello {
//!     fn init() -> Result<Self, String> {
//!         log::info("Hello from a code mod");
//!         Ok(Hello)
//!     }
//!     fn tick(&mut self) {
//!         hud::text(40., 40., 24., Color::WHITE, "Hello!");
//!     }
//! }
//!
//! export_mod!(Hello);
//! ```
//!
//! Units: positions in field units (Y up; Sora is about 171 tall), angles in
//! radians, time in ticks (1/60 s), the HUD canvas 1280 x 720 (y down).
//! Matrices are 16 floats, column-major. Every function that needs a
//! permission says which; list it in `mod.json` `"permissions"` or the game
//! will not run the mod.

pub mod sys;

/// 3D vector `[x, y, z]`.
pub type Vec3 = [f32; 3];
/// 4x4 matrix, column-major.
pub type Mat4 = [f32; 16];

/// What the game calls. Implement it and name the type in [`export_mod!`].
pub trait Mod: Sized + 'static {
    /// Once, before the first tick, on a worker thread with a long time
    /// limit (`limits.init_s`, default 60 s). Bind keys, make textures and
    /// sounds, prepare data. The field is not running yet: player and world
    /// functions return nothing. An `Err` keeps the mod off, with the text
    /// on the Mods screen.
    fn init() -> Result<Self, String>;
    /// Every tick (60 a second), within `limits.tick_ms` (default 16 ms).
    /// A mod whose `mod.json` says `"api": "1.3"` or later is ticked on
    /// every screen ([`Screen::now`] says which); one that says less only
    /// while a room is shown. In a room the tick also comes while a menu
    /// is open or the area loads ([`Field::now`]).
    fn tick(&mut self);
    /// When the game closes normally, when the player turns the mod off,
    /// and before a Shift+R reload starts it again (100 ms). Not called
    /// after a crash, a trap or a tick that ran past its time.
    fn stop(&mut self) {}
}

/// What the game is showing (host API 1.3). A mod whose `mod.json` says
/// `"api": "1.3"` or later is ticked on every screen. Off the field it has
/// input, the mouse, settings, the cache, needs and logging, and the
/// field's functions answer nothing; on the title screen and the world map
/// its HUD is drawn and its own sound plays, elsewhere neither. Sora, the
/// camera, models, meshes and the game's sounds by name are the field's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Screen {
    Unknown,
    /// The launcher's screens before the game.
    Launcher,
    Title,
    WorldMap,
    /// A room of a world, Sora on foot.
    Field,
    /// A cutscene played on its own (the Theater, a story scene).
    Cutscene,
    Ending,
    GummiShip,
    /// A minigame in a room (the field's functions still answer).
    Minigame,
    /// The next screen is loading.
    Loading,
}

impl Screen {
    pub fn now() -> Screen {
        match crate::sys::screen() {
            1 => Screen::Launcher,
            2 => Screen::Title,
            3 => Screen::WorldMap,
            4 => Screen::Field,
            5 => Screen::Cutscene,
            6 => Screen::Ending,
            7 => Screen::GummiShip,
            8 => Screen::Minigame,
            9 => Screen::Loading,
            _ => Screen::Unknown,
        }
    }

    /// The field or a minigame in it: the player, camera, world and enemy
    /// functions answer, and drawing and sound reach the game.
    pub fn in_field(self) -> bool {
        matches!(self, Screen::Field | Screen::Minigame)
    }
}

/// The host API version this SDK is built against (docs/modding/compatibility.md).
/// Write it as the mod's `mod.json` `"api"`: `1` (which is 1.0, and what
/// games from before minor versions read too) or `"1.N"` once a mod uses
/// something added in 1.N. A game whose host API has the same major version
/// and the same or a higher minor runs the mod.
pub const API_MAJOR: u32 = 1;
pub const API_MINOR: u32 = 22;
/// `API_MAJOR.API_MINOR` as `mod.json` takes it.
pub const API: &str = "1.22";

/// Makes `$t` the mod: exports `kh2_init`, `kh2_tick` and `kh2_stop`, and
/// logs any panic before the mod stops. It also exports `kh2_api`, the
/// host API version this SDK was built against, which the game checks
/// beside `mod.json`'s `"api"`.
#[macro_export]
macro_rules! export_mod {
    ($t:ty) => {
        #[unsafe(no_mangle)]
        pub extern "C" fn kh2_api() -> i32 {
            (($crate::API_MAJOR << 16) | $crate::API_MINOR) as i32
        }
        ::std::thread_local! {
            static __KH2MOD_STATE: ::core::cell::RefCell<::core::option::Option<$t>> =
                const { ::core::cell::RefCell::new(::core::option::Option::None) };
        }
        #[unsafe(no_mangle)]
        pub extern "C" fn kh2_init() -> i32 {
            $crate::__panic_to_log();
            match <$t as $crate::Mod>::init() {
                ::core::result::Result::Ok(m) => {
                    __KH2MOD_STATE.with(|s| *s.borrow_mut() = ::core::option::Option::Some(m));
                    0
                }
                ::core::result::Result::Err(why) => {
                    $crate::log::error(&why);
                    1
                }
            }
        }
        #[unsafe(no_mangle)]
        pub extern "C" fn kh2_tick() {
            __KH2MOD_STATE.with(|s| {
                if let ::core::option::Option::Some(m) = s.borrow_mut().as_mut() {
                    <$t as $crate::Mod>::tick(m);
                }
            });
        }
        #[unsafe(no_mangle)]
        pub extern "C" fn kh2_stop() {
            __KH2MOD_STATE.with(|s| {
                if let ::core::option::Option::Some(m) = s.borrow_mut().as_mut() {
                    <$t as $crate::Mod>::stop(m);
                }
            });
        }
    };
}

#[doc(hidden)]
pub fn __panic_to_log() {
    std::panic::set_hook(Box::new(|info| log::error(&format!("panic: {info}"))));
}

/// `a` times `b` (column-major, as every matrix here): `b`'s space put
/// into `a`'s, e.g. a model's root times one of its bones.
pub fn mat4_mul(a: &Mat4, b: &Mat4) -> Mat4 {
    let mut out = [0f32; 16];
    for col in 0..4 {
        for row in 0..4 {
            out[col * 4 + row] = (0..4).map(|k| a[k * 4 + row] * b[col * 4 + k]).sum();
        }
    }
    out
}

/// The host API's major version the game offers (1). A function the game
/// lacks keeps the mod from starting, with its name on the Mods screen.
pub fn api_version() -> i32 {
    sys::api_version()
}

/// The host API's minor version the game offers (host API 1.13): 13 on
/// the first game that has this function. A mod that calls it does not
/// start on an older game, so it tells games from 1.13 on apart, not
/// older ones.
pub fn api_minor() -> u32 {
    sys::api_minor().max(0) as u32
}

/// The game's own version, (major, minor, patch), e.g. (1, 1, 0) (host
/// API 1.13).
pub fn game_version() -> (u8, u8, u8) {
    let v = sys::game_version();
    ((v >> 16) as u8, (v >> 8) as u8, v as u8)
}

/// Ticks since the game started (60 a second). Counts on while menus are
/// open; 0 during `init`.
pub fn tick() -> u64 {
    sys::tick_count() as u64
}

/// A number different each start (there is no clock). Seed your own
/// random generator with it.
pub fn random_seed() -> u64 {
    sys::random_seed() as u64
}

/// Asks for a longer time limit for the next tick only (up to 5000 ms and
/// the mod's `limits.init_s`), for loading work that cannot be split. The
/// game waits for that tick: players see a pause, so keep it rare. At most
/// once every 60 ticks; false when refused.
pub fn tick_budget(ms: u32) -> bool {
    sys::tick_budget(ms.min(i32::MAX as u32) as i32) == 0
}

/// The field's state this tick.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Field(pub u32);

impl Field {
    pub fn now() -> Field {
        Field(sys::field_state() as u32)
    }
    /// Sora moves this tick: no menu, no loading.
    pub fn running(self) -> bool {
        self.0 & 1 != 0
    }
    /// A menu is open over the field (camp, shop, game over, settings).
    pub fn menu(self) -> bool {
        self.0 & 2 != 0
    }
    /// The area is changing.
    pub fn loading(self) -> bool {
        self.0 & 8 != 0
    }
    /// A talk window is up or an event holds the field (a chest's or a
    /// summon's camera, a mission's opening, an event's own): the field
    /// still runs under it, so [`Field::running`] stays true, but Sora is
    /// not the player's to move. Host API 1.13; a game from before it never
    /// says so. [`events::Event::Scene`] tells when it begins and ends.
    pub fn event(self) -> bool {
        self.0 & 4 != 0
    }
}

/// Writing to the game's log (and its console). 200 lines every 60 ticks
/// at most (all of `init` counts as one such second), each up to 1000
/// characters; more are dropped.
pub mod log {
    fn write(level: i32, text: &str) {
        // SAFETY: a valid UTF-8 slice of this module's memory.
        unsafe { crate::sys::log(level, text.as_ptr(), text.len() as i32) }
    }
    pub fn debug(text: &str) {
        write(0, text)
    }
    pub fn info(text: &str) {
        write(1, text)
    }
    pub fn warn(text: &str) {
        write(2, text)
    }
    pub fn error(text: &str) {
        write(3, text)
    }
}

/// Formats and logs at info level: `kh2mod::info!("hp {}", hp)`.
#[macro_export]
macro_rules! info {
    ($($t:tt)*) => { $crate::log::info(&::std::format!($($t)*)) };
}

/// The game's events since the last tick.
pub mod events {
    /// One event. Numbers: docs/modding/api-reference.md, "Events".
    #[derive(Clone, Copy, Debug, PartialEq)]
    pub enum Event {
        /// Sora entered an area.
        AreaChanged {
            world: u8,
            area: u8,
        },
        /// Sora lost HP.
        HitTaken {
            damage: i32,
            hp_left: i32,
        },
        /// An enemy lost HP (to anyone's hit).
        HitDealt {
            damage: i32,
            enemy: u32,
        },
        /// Sora's HP reached 0.
        PlayerKo,
        EnemyDefeated {
            enemy: u32,
        },
        /// The field started (true) or stopped (false) running.
        Field {
            running: bool,
        },
        /// One hit as it landed (host API 1.3): its damage (0 for none),
        /// who was struck and who struck, where (field units), and whether
        /// it was guarded. Hits on Sora, the party and the room's enemies.
        Hit {
            damage: i32,
            target: Who,
            attacker: Who,
            at: crate::Vec3,
            guarded: bool,
        },
        /// While the mod manages the party (`party::manage`, host API 1.4):
        /// the player chose this member (character) in the Party list. The
        /// game changes no one.
        PartyCommand {
            character: u8,
        },
        /// While the mod manages the party: this member, holding Auto
        /// Change, fell. The game swaps in no one.
        PartyAutoChange {
            character: u8,
        },
        /// A `party::join` ended: the member joined at `index`, or `None`
        /// when it could not load. `character` is [`NO_CHARACTER`] when
        /// the game could not tell which character the join was for.
        PartyJoined {
            character: u8,
            index: Option<u8>,
        },
        /// A member left the party (`party::remove`): it had `index`, or
        /// `None` when no such member was there.
        PartyRemoved {
            character: u8,
            index: Option<u8>,
        },
        /// The mod's title row (`mod.json` `"title_entry"`) was chosen
        /// (host API 1.5): its menu holds the title until
        /// [`crate::title::release`].
        TitleEntry,
        /// A talk with a person of the room ended (host API 1.8): the
        /// person's talk number (a made room's person who says words of
        /// the recipe's own is 20000 + the room's number x 32 + its place
        /// among them) and the room's world and area.
        TalkEnded {
            talk: i32,
            world: u8,
            area: u8,
        },
        /// A row of the mod's own command in the Party row's place
        /// ([`crate::deck::replace_party`], host API 1.10) was chosen: its
        /// place in the rows the mod gave.
        DeckRow {
            row: usize,
        },
        /// A talk window or an event took hold of the field (`began`) or
        /// let it go (host API 1.13): which of the two was up, as
        /// [`crate::Field::event`] says while it lasts.
        Scene {
            began: bool,
            talk: bool,
            event: bool,
        },
        /// Sora changed Drive form (host API 1.13): the game's form numbers
        /// (0 none, 1 Valor, 2 Wisdom, 3 Limit, 4 Master, 5 Final,
        /// 6 Antiform).
        DriveForm {
            form: u8,
            before: u8,
        },
        /// Sora's level rose (host API 1.13).
        LevelUp {
            level: i32,
            before: i32,
        },
        /// The lock-on took another target or let go (host API 1.13):
        /// what [`crate::enemies::lock_target`] gives now.
        LockOn {
            target: Option<crate::enemies::LockTarget>,
        },
        /// Sora cast a spell (host API 1.13): the game's magic number
        /// (0 Fire, 1 Blizzard, 2 Thunder, 3 Cure, 4 Magnet, 5 Reflect) and
        /// the spell's level (1 to 3).
        MagicCast {
            magic: i32,
            level: i32,
        },
        /// An item Sora used took effect (host API 1.13): the game's item
        /// number.
        ItemUsed {
            item: u16,
        },
        /// Sora opened a chest (host API 1.13): the item it held (`None`
        /// for a chest with nothing listed) and the chest's object number.
        ChestOpened {
            item: Option<u16>,
            object: u32,
        },
        /// Sora took a reaction command (host API 1.13): the game's
        /// command number.
        ReactionUsed {
            command: u16,
        },
        /// The player saved the game from the save screen (host API 1.14):
        /// how many saves this session has made.
        SaveMade {
            count: u32,
        },
        /// A talk with a person of the room began (host API 1.14): the
        /// numbers are [`Event::TalkEnded`]'s.
        TalkStarted {
            talk: i32,
            world: u8,
            area: u8,
        },
        /// A menu came up over the field or went away (host API 1.14): the
        /// one up now and the one before.
        Menu {
            now: Menu,
            before: Menu,
        },
        /// A talk window this mod opened ([`crate::talk`], host API 1.15)
        /// is gone: its number and how it ended. Only the mod that opened
        /// it hears this.
        TalkClosed {
            window: u32,
            answer: Answer,
        },
        /// A line this mod put on the information bar
        /// ([`crate::hud::info_bar`], host API 1.15) left the screen:
        /// `replaced` when another line took its place before it had
        /// scrolled away.
        InfoClosed {
            line: u32,
            replaced: bool,
        },
        /// The player took one of this mod's Triangle prompts
        /// ([`crate::prompt`], host API 1.15).
        PromptTaken {
            key: u32,
        },
        /// A save was loaded (host API 1.15; told as the load is chosen,
        /// before its first room starts): [`crate::save_data`] now holds
        /// what the mod kept with that save.
        SaveLoaded,
        /// A new game was started on the title (host API 1.15):
        /// [`crate::save_data`] is empty.
        NewGame,
        /// A cutscene that takes the room away (host API 1.15): it began
        /// as the room was left, ended in the first tick of the room that
        /// followed, or was refused (no such scene). `ask` is the number
        /// [`crate::cutscene`] gave this mod for it (`None` for another
        /// mod's or the game's own); `scene` names one of the game's own
        /// (`None` for a made scene).
        Cutscene {
            state: SceneState,
            ask: Option<u32>,
            scene: Option<GameScene>,
        },
        /// The player decided one of this mod's own rows in the command
        /// menu ([`crate::deck::magic_rows`], [`crate::deck::item_rows`],
        /// [`crate::deck::attack_label`]; host API 1.16): the list and the
        /// row's place among the rows this mod gave (0 for Attack).
        DeckListRow {
            list: crate::deck::List,
            row: usize,
        },
        /// An enemy came into the room (host API 1.17): the room's own as
        /// it starts, a wave, one a mod brought.
        EnemyAppeared {
            enemy: u32,
            at: crate::Vec3,
        },
        /// A prize orb was picked up (host API 1.17): its kind
        /// ([`crate::world::Prize`]'s numbers) and who took it (0 Sora, n
        /// the party member in slot n).
        PrizeTaken {
            kind: u8,
            by: u8,
        },
        /// Sora's EXP rose (host API 1.17).
        ExpGained {
            gained: i32,
            total: i32,
        },
        /// The munny changed (host API 1.17): by how much (below 0 when
        /// spent) and what it is now.
        MunnyChanged {
            change: i32,
            now: i32,
        },
        /// A party member fell (`down`) or stood up again (host API 1.17).
        PartyDown {
            character: u8,
            down: bool,
        },
        /// The game over began, or with `retry` the player chose Continue
        /// on it and the room starts again (host API 1.17).
        GameOver {
            retry: bool,
        },
        /// The room is about to be left, as the screen starts to fade
        /// (host API 1.17): where it leads. `AreaChanged` follows.
        Door {
            world: u8,
            area: u8,
            entrance: u8,
        },
        /// A summon was called or left (host API 1.17): its command, as
        /// [`crate::act::deck_commands`] lists it.
        Summon {
            began: bool,
            command: u16,
        },
        /// A party limit began or ended (host API 1.17): its command.
        Limit {
            began: bool,
            command: u16,
        },
        /// Sora has an ability he had not (host API 1.17): its item
        /// number ([`crate::names::item`] names it).
        AbilityLearned {
            ability: u16,
        },
        /// An item was obtained (host API 1.17).
        ItemObtained {
            item: u16,
            from: Obtained,
        },
        /// The room's mission started, ended or failed, or the mission
        /// this mod asked for does not exist (host API 1.17): its number
        /// in the room's setup (0 for a mod's) and, cleared, its end's
        /// code.
        Mission {
            state: MissionEvent,
            id: u32,
            code: i32,
        },
        /// Sora stands at an exit a mod keeps shut ([`crate::room::block_exit`],
        /// host API 1.18): the world and area it leads to. Told once a
        /// second while he stays there.
        ExitShut {
            world: u8,
            area: u8,
        },
        /// The player chose this mod's entry in the camp menu and its page
        /// is open (`true`), or the page was closed ([`crate::hud::camp`],
        /// host API 1.20).
        CampPage {
            open: bool,
        },
        /// A kind this SDK does not know (a newer game).
        Other {
            kind: u32,
            a: i32,
            b: i32,
            c: i32,
            xyzw: [f32; 4],
        },
    }

    /// [`Event::PartyJoined`]'s `character` when the game could not tell
    /// which character the join was for.
    pub const NO_CHARACTER: u8 = 255;

    /// One of the game's own cutscenes ([`Event::Cutscene`]): the world
    /// and area of its room, and its event's name there.
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub struct GameScene {
        pub world: u8,
        pub area: u8,
        event: [u8; 4],
    }

    impl GameScene {
        /// The event's name, as [`crate::cutscene::play`] takes it
        /// (`"206"`, `"261a"`).
        pub fn event(&self) -> &str {
            let n = self.event.iter().position(|b| *b == 0).unwrap_or(4);
            core::str::from_utf8(&self.event[..n]).unwrap_or("")
        }
    }

    /// How a talk window of the mod's ended ([`Event::TalkClosed`]).
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum Answer {
        /// The player chose this row of a choice (0 the first).
        Row(u8),
        /// A window with no rows was read to its end.
        Read,
        /// It never showed, or was closed early (`talk::close`, the room
        /// ending).
        Dropped,
    }

    /// How an item came ([`Event::ItemObtained`]).
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum Obtained {
        Chest,
        /// A prize's box picked up.
        Prize,
        /// The story's gift.
        Story,
        /// Bought or made in a shop.
        Shop,
        Other,
    }

    /// What happened to a mission ([`Event::Mission`]).
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum MissionEvent {
        Started,
        Cleared,
        Failed,
        /// The game has no mission of the name this mod asked for.
        NotFound,
    }

    /// Where a cutscene is ([`Event::Cutscene`]).
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum SceneState {
        Began,
        Ended,
        /// It could not play: the game has no such scene.
        Refused,
    }

    /// Who struck or was struck in an [`Event::Hit`].
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum Who {
        Sora,
        /// A party member: 0 Donald, 1 Goofy, 2 a world's guest.
        Party(u8),
        /// An enemy, by its id (as `enemies::all()` gives it).
        Enemy(u32),
        /// A code mod's own attack (`attack::sphere`).
        Mod,
        /// Another player's Sora (1.7, `players`).
        Friend,
        Unknown,
    }

    impl Who {
        fn of(n: i32) -> Who {
            match n {
                -1 => Who::Sora,
                -31..=-2 => Who::Party((-2 - n) as u8),
                -32 => Who::Mod,
                -33 => Who::Friend,
                -100 => Who::Unknown,
                n => Who::Enemy(n as u32),
            }
        }
    }

    /// Takes the next event, oldest first.
    pub fn next() -> Option<Event> {
        let mut b = [0u8; 32];
        // SAFETY: 32 writable bytes.
        if unsafe { crate::sys::event_next(b.as_mut_ptr()) } == 0 {
            return None;
        }
        let i = |k: usize| i32::from_le_bytes([b[k], b[k + 1], b[k + 2], b[k + 3]]);
        let f = |k: usize| f32::from_le_bytes([b[k], b[k + 1], b[k + 2], b[k + 3]]);
        let (kind, a, bb, c) = (i(0) as u32, i(4), i(8), i(12));
        Some(match kind {
            1 => Event::AreaChanged {
                world: a as u8,
                area: bb as u8,
            },
            2 => Event::HitTaken {
                damage: a,
                hp_left: bb,
            },
            3 => Event::HitDealt {
                damage: a,
                enemy: bb as u32,
            },
            4 => Event::PlayerKo,
            5 => Event::EnemyDefeated { enemy: bb as u32 },
            6 => Event::Field { running: a != 0 },
            7 => Event::Hit {
                damage: a,
                target: Who::of(bb),
                attacker: Who::of(c),
                at: [f(16), f(20), f(24)],
                guarded: f(28) != 0.,
            },
            8 => Event::PartyCommand { character: a as u8 },
            9 => Event::PartyAutoChange { character: a as u8 },
            10 => Event::PartyJoined {
                character: a as u8,
                index: u8::try_from(bb).ok(),
            },
            11 => Event::PartyRemoved {
                character: a as u8,
                index: u8::try_from(bb).ok(),
            },
            12 => Event::TitleEntry,
            13 => Event::TalkEnded {
                talk: a,
                world: (bb >> 8) as u8,
                area: bb as u8,
            },
            14 => Event::DeckRow {
                row: a.max(0) as usize,
            },
            15 => Event::Scene {
                began: a != 0,
                talk: bb & 1 != 0,
                event: bb & 2 != 0,
            },
            16 => Event::DriveForm {
                form: a as u8,
                before: bb as u8,
            },
            17 => Event::LevelUp {
                level: a,
                before: bb,
            },
            18 => Event::LockOn {
                target: (a != -1).then_some(crate::enemies::LockTarget {
                    id: a as u32,
                    held: bb != 0,
                    player: c == 1,
                }),
            },
            19 => Event::MagicCast {
                magic: a,
                level: bb,
            },
            20 => Event::ItemUsed { item: a as u16 },
            21 => Event::ChestOpened {
                item: u16::try_from(a).ok(),
                object: bb as u32,
            },
            22 => Event::ReactionUsed { command: a as u16 },
            23 => Event::SaveMade {
                count: a.max(0) as u32,
            },
            24 => Event::TalkStarted {
                talk: a,
                world: (bb >> 8) as u8,
                area: bb as u8,
            },
            25 => Event::Menu {
                now: Menu::of(a),
                before: Menu::of(bb),
            },
            26 => Event::TalkClosed {
                window: a as u32,
                answer: match bb {
                    -1 => Answer::Read,
                    n if n >= 0 => Answer::Row(n as u8),
                    _ => Answer::Dropped,
                },
            },
            27 => Event::InfoClosed {
                line: a as u32,
                replaced: bb != 0,
            },
            28 => Event::PromptTaken { key: a as u32 },
            29 => Event::SaveLoaded,
            30 => Event::NewGame,
            31 => Event::Cutscene {
                state: match a {
                    1 => SceneState::Began,
                    0 => SceneState::Ended,
                    _ => SceneState::Refused,
                },
                ask: (bb > 0).then_some(bb as u32),
                scene: (c != 0).then_some(GameScene {
                    world: f(16) as u8,
                    area: f(20) as u8,
                    event: c.to_le_bytes(),
                }),
            },
            32 => Event::DeckListRow {
                list: match a {
                    1 => crate::deck::List::Magic,
                    2 => crate::deck::List::Items,
                    _ => crate::deck::List::Attack,
                },
                row: bb.max(0) as usize,
            },
            33 => Event::EnemyAppeared {
                enemy: bb as u32,
                at: [f(16), f(20), f(24)],
            },
            34 => Event::PrizeTaken {
                kind: a as u8,
                by: bb as u8,
            },
            35 => Event::ExpGained {
                gained: a,
                total: bb,
            },
            36 => Event::MunnyChanged { change: a, now: bb },
            37 => Event::PartyDown {
                character: a as u8,
                down: bb != 0,
            },
            38 => Event::GameOver { retry: a != 0 },
            39 => Event::Door {
                world: a as u8,
                area: bb as u8,
                entrance: c as u8,
            },
            40 => Event::Summon {
                began: a != 0,
                command: bb as u16,
            },
            41 => Event::Limit {
                began: a != 0,
                command: bb as u16,
            },
            42 => Event::AbilityLearned { ability: a as u16 },
            43 => Event::ItemObtained {
                item: a as u16,
                from: match bb {
                    0 => Obtained::Chest,
                    1 => Obtained::Prize,
                    2 => Obtained::Story,
                    3 => Obtained::Shop,
                    _ => Obtained::Other,
                },
            },
            44 => Event::Mission {
                state: match a {
                    0 => MissionEvent::Started,
                    1 => MissionEvent::Cleared,
                    2 => MissionEvent::Failed,
                    _ => MissionEvent::NotFound,
                },
                id: bb as u32,
                code: c,
            },
            45 => Event::ExitShut {
                world: a as u8,
                area: bb as u8,
            },
            46 => Event::CampPage { open: a != 0 },
            _ => Event::Other {
                kind,
                a,
                b: bb,
                c,
                xyzw: [f(16), f(20), f(24), f(28)],
            },
        })
    }

    /// A menu over the field ([`Event::Menu`]).
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum Menu {
        None,
        /// The camp menu (Items, Abilities, Status, ...).
        Camp,
        /// The save and load screen.
        Files,
        Shop,
        Journal,
        /// One of the worlds' own screens.
        World,
        /// The Game Settings overlay.
        Settings,
        /// The debug menu.
        Debug,
        /// Another screen that holds the field (a tutorial, a mission's
        /// choice, the game over screen), or one a newer game has.
        Other,
    }

    impl Menu {
        fn of(n: i32) -> Menu {
            match n {
                0 => Menu::None,
                1 => Menu::Camp,
                2 => Menu::Files,
                3 => Menu::Shop,
                4 => Menu::Journal,
                5 => Menu::World,
                6 => Menu::Settings,
                7 => Menu::Debug,
                _ => Menu::Other,
            }
        }
    }

    /// Every event waiting, oldest first.
    pub fn all() -> impl Iterator<Item = Event> {
        std::iter::from_fn(next)
    }
}

/// The mod's row on the title screen (host API 1.5; `mod.json`
/// `"title_entry"` and the `input` permission).
pub mod title {
    /// Gives the title its input back once the mod's menu has closed
    /// (after [`crate::events::Event::TitleEntry`]).
    pub fn release() {
        crate::sys::title_release()
    }
}

/// Keyboard, mouse buttons and the controller. Permission `input`.
pub mod input {
    /// Key codes (the API's numbers).
    #[rustfmt::skip]
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    #[repr(i32)]
    pub enum Key {
        A = 1, B, C, D, E, F, G, H, I, J, K, L, M, N, O, P, Q, R, S, T, U, V, W, X, Y, Z,
        Digit0, Digit1, Digit2, Digit3, Digit4, Digit5, Digit6, Digit7, Digit8, Digit9,
        F1, F2, F3, F4, F5, F6, F7, F8, F9, F10, F11, F12,
        Up, Down, Left, Right, Space, Enter, Escape, Tab, Backspace,
        ShiftLeft, ShiftRight, ControlLeft, ControlRight, AltLeft, AltRight,
        Insert, Delete, Home, End, PageUp, PageDown, Minus, Equal, BracketLeft, BracketRight,
        Semicolon, Quote, Comma, Period, Slash, Backslash, Backquote,
        Numpad0, Numpad1, Numpad2, Numpad3, Numpad4, Numpad5, Numpad6, Numpad7, Numpad8, Numpad9,
        MouseLeft, MouseRight, MouseMiddle,
    }

    /// Pad buttons, named as on an Xbox pad (South is A / Cross).
    #[rustfmt::skip]
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    #[repr(i32)]
    pub enum Button {
        South = 0, East, West, North, L1, R1, L2, R2, Select, Start, L3, R3,
        Up, Down, Left, Right,
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    #[repr(i32)]
    pub enum Axis {
        /// -1 left .. 1 right.
        LeftX = 0,
        /// -1 down .. 1 up.
        LeftY,
        RightX,
        RightY,
        /// 0 .. 1.
        L2,
        R2,
    }

    /// How far the mouse moved since the last tick, in window pixels (x
    /// right, y down). Host API 1.1.
    pub fn mouse_delta() -> (f32, f32) {
        let mut d = [0f32; 2];
        // SAFETY: two writable floats.
        unsafe { crate::sys::mouse_delta(d.as_mut_ptr()) };
        (d[0], d[1])
    }

    /// Holds the mouse in the window and hides its pointer while the field
    /// runs (menus get it back), until `capture_mouse(false)`. Host API 1.1.
    pub fn capture_mouse(on: bool) {
        crate::sys::mouse_capture(on as i32)
    }

    /// Where the pointer is on the HUD canvas (the space of
    /// `hud::canvas()`, as `hud::rect` draws), None while it is outside the
    /// window or held by `capture_mouse`. Clicks are the keys
    /// `Key::MouseLeft`, `MouseRight`, `MouseMiddle`. Host API 1.3.
    pub fn mouse_position() -> Option<(f32, f32)> {
        let mut p = [0f32; 2];
        // SAFETY: two writable floats.
        (unsafe { crate::sys::mouse_position(p.as_mut_ptr()) } == 1).then_some((p[0], p[1]))
    }

    /// How far the wheel turned since the last tick, in lines (up
    /// positive). Host API 1.3.
    pub fn mouse_wheel() -> f32 {
        crate::sys::mouse_wheel()
    }

    /// Held this tick.
    pub fn key_down(k: Key) -> bool {
        crate::sys::key_down(k as i32) != 0
    }
    /// Went down since the last tick.
    pub fn key_pressed(k: Key) -> bool {
        crate::sys::key_pressed(k as i32) != 0
    }
    pub fn key_released(k: Key) -> bool {
        crate::sys::key_released(k as i32) != 0
    }
    pub fn pad_connected() -> bool {
        crate::sys::pad_connected() != 0
    }
    pub fn button_down(b: Button) -> bool {
        crate::sys::pad_down(b as i32) != 0
    }
    pub fn button_pressed(b: Button) -> bool {
        crate::sys::pad_pressed(b as i32) != 0
    }
    pub fn button_released(b: Button) -> bool {
        crate::sys::pad_released(b as i32) != 0
    }
    pub fn axis(a: Axis) -> f32 {
        crate::sys::pad_axis(a as i32)
    }

    /// How many pads are connected (host API 1.13). The functions above
    /// read pad 0.
    pub fn pad_count() -> usize {
        crate::sys::pad_count().max(0) as usize
    }

    /// One pad's buttons and axes this tick ([`pad`], host API 1.13).
    #[derive(Clone, Copy, Debug, Default, PartialEq)]
    pub struct PadState {
        /// One bit per [`Button`] held (`1 << button as u32`).
        pub buttons: u32,
        /// The six [`Axis`] values, in the enum's order.
        pub axes: [f32; 6],
    }

    impl PadState {
        pub fn down(&self, b: Button) -> bool {
            self.buttons & (1 << b as u32) != 0
        }
        pub fn axis(&self, a: Axis) -> f32 {
            self.axes[a as usize]
        }
    }

    /// Pad `index`'s state (0 to [`pad_count`] - 1), for a second player's
    /// pad; `None` past the last. Presses and releases are the mod's to
    /// work out from one tick's buttons to the next. Host API 1.13.
    pub fn pad(index: usize) -> Option<PadState> {
        let mut b = [0u8; 28];
        // SAFETY: 28 writable bytes.
        if unsafe { crate::sys::pad_state(index.min(255) as i32, b.as_mut_ptr()) } != 1 {
            return None;
        }
        let w = |k: usize| [b[k], b[k + 1], b[k + 2], b[k + 3]];
        let mut axes = [0f32; 6];
        for (i, a) in axes.iter_mut().enumerate() {
            *a = f32::from_le_bytes(w(4 + i * 4));
        }
        Some(PadState {
            buttons: u32::from_le_bytes(w(0)),
            axes,
        })
    }

    /// Runs pad `index`'s motors for `ticks` (1 to 600): `strong` the low,
    /// heavy motor and `weak` the high, light one, each 0 to 1. Up to 4 a
    /// tick. `Error::Missing` for no such pad. Host API 1.13.
    pub fn rumble(index: usize, strong: f32, weak: f32, ticks: u32) -> Result<(), crate::Error> {
        let r = crate::sys::pad_rumble(index.min(255) as i32, strong, weak, ticks.min(601) as i32);
        if r < 0 {
            Err(crate::Error::of(r as i64))
        } else {
            Ok(())
        }
    }

    /// What the player typed since the last tick, as text (the keyboard's
    /// layout and Shift applied; no Enter, Backspace or other control
    /// keys: read those as [`Key`]s). At most 64 characters a tick. For a
    /// mod's own text box. Host API 1.13.
    pub fn typed() -> String {
        let mut b = [0u8; 256];
        // SAFETY: a writable buffer of its length.
        let n = unsafe { crate::sys::text_typed(b.as_mut_ptr(), b.len() as i32) };
        let n = n.clamp(0, b.len() as i32) as usize;
        String::from_utf8_lossy(&b[..n]).into_owned()
    }

    /// A finger on the screen ([`touches`], host API 1.14).
    #[derive(Clone, Copy, Debug, PartialEq)]
    pub struct Touch {
        /// The same number while the finger stays down.
        pub id: u32,
        pub phase: TouchPhase,
        /// Where, on the HUD's canvas ([`crate::hud::canvas`]).
        pub x: f32,
        pub y: f32,
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum TouchPhase {
        /// It came down this tick.
        Began,
        Held,
        /// It went up this tick (its last place).
        Ended,
    }

    /// The fingers on the screen this tick, up to 16 (host API 1.14): a
    /// touch screen's, so a phone's or a tablet's; empty on a PC without
    /// one. The game's own touch controls read the same fingers.
    pub fn touches() -> Vec<Touch> {
        let n = crate::sys::touch_count().max(0);
        (0..n)
            .filter_map(|i| {
                let mut b = [0u8; 16];
                // SAFETY: 16 writable bytes.
                if unsafe { crate::sys::touch_state(i, b.as_mut_ptr()) } != 1 {
                    return None;
                }
                let int = |k: usize| i32::from_le_bytes([b[k], b[k + 1], b[k + 2], b[k + 3]]);
                let f = |k: usize| f32::from_le_bytes([b[k], b[k + 1], b[k + 2], b[k + 3]]);
                Some(Touch {
                    id: int(0) as u32,
                    phase: match int(4) {
                        1 => TouchPhase::Began,
                        3 => TouchPhase::Ended,
                        _ => TouchPhase::Held,
                    },
                    x: f(8),
                    y: f(12),
                })
            })
            .collect()
    }

    /// A named action on a key and/or a button (up to 64).
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub struct Binding(i32);

    impl Binding {
        pub fn new(name: &str, key: Option<Key>, button: Option<Button>) -> Option<Binding> {
            let k = key.map_or(0, |k| k as i32);
            let b = button.map_or(-1, |b| b as i32);
            // SAFETY: a valid UTF-8 slice.
            let h = unsafe { crate::sys::bind(name.as_ptr(), name.len() as i32, k, b) };
            (h >= 0).then_some(Binding(h))
        }
        pub fn down(self) -> bool {
            crate::sys::binding_down(self.0) != 0
        }
        pub fn pressed(self) -> bool {
            crate::sys::binding_pressed(self.0) != 0
        }
        /// The action's two inputs as the player has them now (host API
        /// 1.20): the game puts every binding on a "Controls" page of the
        /// mod's settings in the camp menu (its name, of which about 14
        /// characters fit, and a row "or" under it), where the player can
        /// change both, and keeps what was chosen. Use it to show the right key
        /// in a prompt.
        pub fn inputs(self) -> [Bound; 2] {
            let mut v = [0i32; 2];
            // SAFETY: two writable numbers.
            unsafe { crate::sys::binding_inputs(self.0, v.as_mut_ptr()) };
            v.map(|v| match v {
                1..=93 => Bound::Key(v as u8),
                100..=115 => Bound::Pad((v - 100) as u8),
                _ => Bound::None,
            })
        }
    }

    /// One input of a [`Binding`]: a key or mouse button by the API's key
    /// number (a [`Key`] as a number), or a pad button by its number (a
    /// [`Button`] as a number).
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum Bound {
        None,
        Key(u8),
        Pad(u8),
    }

    /// The game's own actions (host API 1.20): what the player pressed as
    /// the game itself reads it, through their bindings, on a keyboard,
    /// a mouse or any pad. Read these instead of keys when the mod means
    /// "the player pressed Jump".
    ///
    /// The game has one button for Attack and Confirm and one for Jump
    /// and Cancel, so they are one bit each under two names.
    pub mod action {
        /// The decide button: Attack in the field, Confirm in a menu.
        pub const CONFIRM: u32 = 1;
        pub const ATTACK: u32 = CONFIRM;
        /// The back button: Jump in the field, Cancel in a menu.
        pub const CANCEL: u32 = 2;
        pub const JUMP: u32 = CANCEL;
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
        /// The command menu's cursor.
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
    }

    /// The actions this tick: masks of [`action`] bits.
    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
    pub struct Actions {
        pub held: u32,
        pub pressed: u32,
        pub released: u32,
    }

    impl Actions {
        pub fn held(self, action: u32) -> bool {
            self.held & action != 0
        }
        pub fn pressed(self, action: u32) -> bool {
            self.pressed & action != 0
        }
        pub fn released(self, action: u32) -> bool {
            self.released & action != 0
        }
    }

    /// The game's own actions this tick (host API 1.20). They are what
    /// the player's devices give whatever the game does with them: a mod
    /// that holds Sora (`control::lock`) or has a page open still reads
    /// them. All zero in a run nobody plays (the game's unattended
    /// tests press nothing on a device).
    pub fn actions() -> Actions {
        let mut v = [0u32; 3];
        // SAFETY: three writable numbers.
        unsafe { crate::sys::action_state(v.as_mut_ptr()) };
        Actions {
            held: v[0],
            pressed: v[1],
            released: v[2],
        }
    }

    /// The move stick and the camera stick as the game reads them (host
    /// API 1.20): x right and y forward or up, each -1 to 1 past the
    /// game's own dead zone. The keyboard's move keys count as the move
    /// stick.
    pub fn action_sticks() -> ([f32; 2], [f32; 2]) {
        let mut v = [0f32; 4];
        // SAFETY: four writable floats.
        unsafe { crate::sys::action_sticks(v.as_mut_ptr()) };
        ([v[0], v[1]], [v[2], v[3]])
    }
}

/// The wall clock (host API 1.20). No permission.
///
/// The game's time for anything that must be the same in every game is
/// the tick; this is the player's real time, for a mod that shows the
/// hour, changes with the day, or times something across sessions. Two
/// players' clocks differ: never decide anything of a shared game by it.
pub mod clock {
    /// The time at this tick.
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub struct Clock {
        /// Milliseconds since 1970-01-01 00:00 UTC.
        pub unix_ms: i64,
        /// How many minutes the player's local time is ahead of UTC;
        /// None where the game cannot tell (it can on Windows).
        pub offset_minutes: Option<i32>,
    }

    /// A date and a time of day.
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub struct DateTime {
        pub year: i32,
        /// 1 to 12.
        pub month: u8,
        /// 1 to 31.
        pub day: u8,
        pub hour: u8,
        pub minute: u8,
        pub second: u8,
        /// 0 Sunday to 6 Saturday.
        pub weekday: u8,
    }

    /// The clock at this tick (every call in a tick gives the same).
    pub fn now() -> Clock {
        let mut b = [0u8; 12];
        // SAFETY: twelve writable bytes.
        let local = unsafe { crate::sys::clock_now(b.as_mut_ptr()) } == 1;
        let unix_ms = i64::from_le_bytes([b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7]]);
        let offset = i32::from_le_bytes([b[8], b[9], b[10], b[11]]);
        Clock {
            unix_ms,
            offset_minutes: local.then_some(offset),
        }
    }

    impl Clock {
        /// The date and time in UTC.
        pub fn utc(self) -> DateTime {
            date_time(self.unix_ms.div_euclid(1000))
        }

        /// The player's local date and time; None where the game cannot
        /// tell the local time.
        pub fn local(self) -> Option<DateTime> {
            let offset = i64::from(self.offset_minutes?) * 60;
            Some(date_time(self.unix_ms.div_euclid(1000) + offset))
        }
    }

    /// Seconds since 1970 as a date (the proleptic Gregorian calendar).
    pub fn date_time(seconds: i64) -> DateTime {
        let days = seconds.div_euclid(86_400);
        let s = seconds.rem_euclid(86_400);
        // Days to a civil date (era of 400 years, year starting in March).
        let z = days + 719_468;
        let era = z.div_euclid(146_097);
        let doe = z.rem_euclid(146_097);
        let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
        let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
        let mp = (5 * doy + 2) / 153;
        let day = (doy - (153 * mp + 2) / 5 + 1) as u8;
        let month = if mp < 10 { mp + 3 } else { mp - 9 } as u8;
        let year = (yoe + era * 400 + i64::from(month <= 2)) as i32;
        DateTime {
            year,
            month,
            day,
            hour: (s / 3600) as u8,
            minute: (s % 3600 / 60) as u8,
            second: (s % 60) as u8,
            weekday: (days + 4).rem_euclid(7) as u8,
        }
    }
}

/// Sora, as he was at the start of this tick. Permission `player`.
///
/// With no Sora (off the field, during `init`) the plain reads do not
/// fail: the whole numbers ([`hp`], [`max_hp`], [`mp`], [`max_mp`],
/// [`level`]) give -2, [`position`], [`velocity`] and [`root`] give
/// zeroes, [`yaw`] 0, and the lists come back empty. Check [`present`]
/// first, or use the `try_` forms, which give `None` instead.
pub mod player {
    use crate::{Mat4, Vec3};

    /// What Sora is doing (`player_action`).
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum Action {
        Idle,
        Walk,
        Run,
        Jump,
        Fall,
        Land,
        /// A ground attack; the number is its attack record.
        Attack(i32),
        AirAttack(i32),
        Cast(i32),
        AirCast(i32),
        Hurt(i32),
        StanceSwitch,
        Guard,
        GuardRecoil,
        WallRecoil,
        Item,
        Drive,
        DriveIn,
        HighJump,
        /// Aerial Dodge, Quick Run, Glide, Dodge Roll: the motion number.
        Growth(i32),
        /// A motion a script started.
        Scripted(i32),
        Unknown(i32),
    }

    impl Action {
        pub fn is_attack(self) -> bool {
            matches!(self, Action::Attack(_) | Action::AirAttack(_))
        }
    }

    /// False before the field has started.
    pub fn present() -> bool {
        crate::sys::player_present() != 0
    }
    pub fn position() -> Vec3 {
        let mut v = [0f32; 3];
        // SAFETY: three writable floats.
        unsafe { crate::sys::player_position(v.as_mut_ptr()) };
        v
    }
    /// Radians about +Y; forward is `(sin yaw, 0, cos yaw)`.
    pub fn yaw() -> f32 {
        crate::sys::player_yaw()
    }
    /// Movement since the last tick, units per tick.
    pub fn velocity() -> Vec3 {
        let mut v = [0f32; 3];
        // SAFETY: three writable floats.
        unsafe { crate::sys::player_velocity(v.as_mut_ptr()) };
        v
    }
    pub fn grounded() -> bool {
        crate::sys::player_grounded() == 1
    }
    pub fn hp() -> i32 {
        crate::sys::player_hp()
    }
    pub fn max_hp() -> i32 {
        crate::sys::player_max_hp()
    }
    pub fn mp() -> i32 {
        crate::sys::player_mp()
    }
    pub fn max_mp() -> i32 {
        crate::sys::player_max_mp()
    }
    pub fn level() -> i32 {
        crate::sys::player_level()
    }
    /// [`position`], or `None` with no Sora.
    pub fn try_position() -> Option<Vec3> {
        present().then(position)
    }
    /// [`hp`], or `None` with no Sora.
    pub fn try_hp() -> Option<i32> {
        present().then(hp)
    }
    /// [`max_hp`], or `None` with no Sora.
    pub fn try_max_hp() -> Option<i32> {
        present().then(max_hp)
    }
    /// [`mp`], or `None` with no Sora.
    pub fn try_mp() -> Option<i32> {
        present().then(mp)
    }
    /// [`max_mp`], or `None` with no Sora.
    pub fn try_max_mp() -> Option<i32> {
        present().then(max_mp)
    }
    /// [`level`], or `None` with no Sora.
    pub fn try_level() -> Option<i32> {
        present().then(level)
    }
    /// Bone `index` of Sora in the world (his root times the bone, as last
    /// drawn): draw a model or a mesh with it to hold something at that
    /// bone, or use its last column as the bone's place. `None` with no
    /// Sora or no such bone.
    pub fn bone_world(index: usize) -> Option<Mat4> {
        let mut bone = [0f32; 16];
        let index = i32::try_from(index).ok()?;
        // SAFETY: sixteen writable floats for one bone.
        if unsafe { crate::sys::player_bones(bone.as_mut_ptr(), index, 1) } != 1 {
            return None;
        }
        Some(crate::mat4_mul(&root(), &bone))
    }
    pub fn action() -> Action {
        let d = crate::sys::player_action_detail();
        match crate::sys::player_action() {
            0 => Action::Idle,
            1 => Action::Walk,
            2 => Action::Run,
            3 => Action::Jump,
            4 => Action::Fall,
            5 => Action::Land,
            6 => Action::Attack(d),
            7 => Action::AirAttack(d),
            8 => Action::Cast(d),
            9 => Action::AirCast(d),
            10 => Action::Hurt(d),
            11 => Action::StanceSwitch,
            12 => Action::Guard,
            13 => Action::GuardRecoil,
            14 => Action::WallRecoil,
            15 => Action::Item,
            16 => Action::Drive,
            17 => Action::DriveIn,
            18 => Action::HighJump,
            19 => Action::Growth(d),
            20 => Action::Scripted(d),
            n => Action::Unknown(n),
        }
    }
    /// The action as the game names it, e.g. `Attack(3)`.
    pub fn action_name() -> String {
        let mut b = vec![0u8; 64];
        // SAFETY: `b.len()` writable bytes.
        let n = unsafe { crate::sys::player_action_name(b.as_mut_ptr(), b.len() as i32) };
        b.truncate(n.clamp(0, 64) as usize);
        String::from_utf8_lossy(&b).into_owned()
    }
    /// The model name of the Keyblade in his hand (e.g. `W_EX010`, the
    /// Kingdom Key), for [`crate::model::show`]; None when not known.
    pub fn weapon_model() -> Option<String> {
        let mut b = vec![0u8; 32];
        // SAFETY: `b.len()` writable bytes.
        let n = unsafe { crate::sys::player_weapon_model(b.as_mut_ptr(), b.len() as i32) };
        if n <= 0 {
            return None;
        }
        b.truncate((n as usize).min(32));
        Some(String::from_utf8_lossy(&b).into_owned())
    }
    /// His model's root in the world.
    pub fn root() -> Mat4 {
        let mut m = [0f32; 16];
        // SAFETY: sixteen writable floats.
        unsafe { crate::sys::player_root(m.as_mut_ptr()) };
        m
    }
    pub fn bone_count() -> usize {
        crate::sys::player_bone_count().max(0) as usize
    }
    fn mats(f: unsafe extern "C" fn(*mut f32, i32, i32) -> i32) -> Vec<Mat4> {
        let n = bone_count();
        let mut out = vec![[0f32; 16]; n];
        // SAFETY: n * 16 writable floats.
        let got = unsafe { f(out.as_mut_ptr() as *mut f32, 0, n as i32) };
        out.truncate(got.max(0) as usize);
        out
    }
    /// Each bone in the root's space, as last drawn.
    pub fn bones() -> Vec<Mat4> {
        mats(crate::sys::player_bones)
    }
    /// Each bone in the bind pose (the model's rest).
    pub fn rest_bones() -> Vec<Mat4> {
        mats(crate::sys::player_rest_bones)
    }
    /// Each bone's parent (-1 for a root).
    pub fn bone_parents() -> Vec<i32> {
        let n = bone_count();
        let mut out = vec![0i32; n];
        // SAFETY: n writable ints.
        let got = unsafe { crate::sys::player_bone_parents(out.as_mut_ptr(), 0, n as i32) };
        out.truncate(got.max(0) as usize);
        out
    }
}

/// Taking over Sora. Permission `control`.
pub mod control {
    use crate::{Mat4, Vec3};

    /// Game buttons for [`block`].
    pub const MOVE: u32 = 1;
    pub const ATTACK: u32 = 2;
    pub const JUMP: u32 = 4;
    pub const GUARD: u32 = 8;
    /// Magic, items, shortcuts and Drive.
    pub const COMMANDS: u32 = 16;
    pub const REACTION: u32 = 32;
    pub const ALL: u32 = 63;

    /// Opens one of the game's shops (a signal from
    /// [`crate::world::shops`]) as its shopkeeper does: the shop screen
    /// comes up over the field with what the shop sells now. Refused while
    /// a menu, a talk or an event holds the field. Host API 1.17.
    pub fn shop_open(shop: i16) -> Result<(), crate::Error> {
        match crate::sys::shop_open(i32::from(shop)) {
            r if r < 0 => Err(crate::Error::of(r as i64)),
            _ => Ok(()),
        }
    }

    /// No stick or button reaches Sora until `lock(false)`.
    pub fn lock(on: bool) {
        crate::sys::control_lock(on as i32)
    }
    /// These game buttons do nothing until changed (`block(0)` frees them).
    pub fn block(mask: u32) {
        crate::sys::control_block(mask as i32)
    }
    /// The Keyblade in Sora's hand (and a Drive form's second one, and its
    /// swing trail) is not drawn until `hide_weapon(false)`. It still
    /// strikes if he attacks.
    pub fn hide_weapon(on: bool) {
        crate::sys::player_hide_weapon(on as i32)
    }
    /// Puts Sora here after his move this tick. A place that is not a
    /// number (NaN, infinite) is dropped without a word:
    /// [`try_set_position`] says so.
    pub fn set_position(p: Vec3) {
        crate::sys::player_set_position(p[0], p[1], p[2]);
    }
    /// [`set_position`], with `Error::Argument` for a place that is not a
    /// number.
    pub fn try_set_position(p: Vec3) -> Result<(), crate::Error> {
        match crate::sys::player_set_position(p[0], p[1], p[2]) {
            r if r < 0 => Err(crate::Error::of(r as i64)),
            _ => Ok(()),
        }
    }
    /// Turns Sora after his move this tick (a NaN or infinite angle is
    /// dropped).
    pub fn set_yaw(yaw: f32) {
        crate::sys::player_set_yaw(yaw);
    }
    /// Draws Sora in this pose (each bone in the root's space, as
    /// [`crate::player::bones`] gives them) until [`clear_pose`]. Must hold
    /// every bone.
    pub fn set_pose(bones: &[Mat4]) -> bool {
        // SAFETY: bones.len() * 16 readable floats.
        unsafe {
            crate::sys::player_set_pose(bones.as_ptr() as *const f32, bones.len() as i32) == 0
        }
    }
    pub fn clear_pose() {
        // SAFETY: count 0 reads nothing.
        unsafe { crate::sys::player_set_pose(std::ptr::null(), 0) };
    }
    pub fn set_hp(hp: i32) {
        crate::sys::player_set_hp(hp)
    }
    pub fn set_mp(mp: i32) {
        crate::sys::player_set_mp(mp)
    }
}

/// The command deck (host API 1.10). Permission `control`.
pub mod deck {
    use crate::Error;

    /// The most rows, and bytes of a label or a row.
    pub const ROWS: usize = 128;
    pub const TEXT: usize = 40;

    /// The second deck's Party row shows the mod's own command instead:
    /// `label` on the row, and `rows` in the list it opens, in the game's
    /// own art and sounds (a long list scrolls). The row chosen comes as
    /// [`crate::events::Event::DeckRow`]; the game does nothing else with
    /// it. Holds until [`restore_party`]. Text the game's font has no
    /// letter for shows as a space.
    pub fn replace_party(label: &str, rows: &[&str]) -> Result<(), Error> {
        let joined = rows.join("\n");
        // SAFETY: both are live slices of the lengths given.
        let r = unsafe {
            crate::sys::deck_party(
                label.as_ptr(),
                label.len() as i32,
                joined.as_ptr(),
                joined.len() as i32,
            )
        };
        if r < 0 {
            Err(Error::of(r as i64))
        } else {
            Ok(())
        }
    }

    /// The game's own Party row again.
    pub fn restore_party() {
        // SAFETY: length 0 reads nothing.
        unsafe { crate::sys::deck_party(std::ptr::null(), 0, std::ptr::null(), 0) };
    }

    /// A place of the first deck a mod can put its own rows in (host API
    /// 1.16).
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum List {
        /// The Attack row itself ([`attack_label`]).
        Attack = 0,
        Magic = 1,
        Items = 2,
    }

    /// The most rows a mod adds to one list, and the most bytes of a row.
    pub const LIST_ROWS: usize = 4;
    pub const LIST_TEXT: usize = 40;

    fn list_rows(list: List, rows: &[&str]) -> Result<(), Error> {
        let joined = rows.join("\n");
        // SAFETY: a live slice of the length given.
        let r = unsafe { crate::sys::deck_rows(list as i32, joined.as_ptr(), joined.len() as i32) };
        if r < 0 {
            Err(Error::of(r as i64))
        } else {
            Ok(())
        }
    }

    /// The mod's own rows at the end of the Magic list (host API 1.16; at
    /// most [`LIST_ROWS`], none takes them away). They hold until changed,
    /// show the next time the list opens, and a list with only a mod's
    /// rows still opens. The row the player decides comes as
    /// [`crate::events::Event::DeckListRow`]; the game does nothing else
    /// with it. Limit Form's Limit list, which takes Magic's place, has
    /// none.
    pub fn magic_rows(rows: &[&str]) -> Result<(), Error> {
        list_rows(List::Magic, rows)
    }

    /// [`magic_rows`] for the Items list.
    pub fn item_rows(rows: &[&str]) -> Result<(), Error> {
        list_rows(List::Items, rows)
    }

    /// The mod's own command in the Attack row's place (host API 1.16):
    /// `label` shows there and the player's press on it comes as
    /// [`crate::events::Event::DeckListRow`] with [`List::Attack`]; Sora
    /// does not attack from the menu while it holds. `None`: the game's
    /// Attack again. With several mods the first in the order has the row.
    pub fn attack_label(label: Option<&str>) -> Result<(), Error> {
        let label = label.unwrap_or("");
        // SAFETY: a live slice of the length given.
        let r = unsafe { crate::sys::deck_attack(label.as_ptr(), label.len() as i32) };
        if r < 0 {
            Err(Error::of(r as i64))
        } else {
            Ok(())
        }
    }
}

/// Sora's own commands started from code, and what a mod holds of his
/// movement, his abilities and the field's speed (host API 1.16).
/// Permission `control`.
///
/// A command asked here is taken on the same tick where the player's own
/// would be, with the game's own checks: a spell needs its MP and a moment
/// Sora can cast in, an item its slot, a Drive its gauge and so on. The
/// call's `Ok` means the game took the ask, not that Sora did it: watch the
/// game's events ([`crate::events::Event::MagicCast`],
/// [`crate::events::Event::ItemUsed`], [`crate::events::Event::DriveForm`],
/// [`crate::events::Event::ReactionUsed`]) or [`crate::player::action`].
/// `Err(Unavailable)`: Sora takes no command now (a menu, a talk, an
/// event, he is down). The player's own command of the same tick goes
/// first.
pub mod act {
    use crate::Error;
    pub use crate::save::Magic;

    fn done(r: i32) -> Result<(), Error> {
        if r < 0 {
            Err(Error::of(r as i64))
        } else {
            Ok(())
        }
    }

    /// Sora starts attack `record` of his set (the number
    /// [`crate::player::action`] carries while he swings one: `Attack(n)`,
    /// `AirAttack(n)`), as the game's scripts start one: at once, with its
    /// hop toward the target, when he could take a command. A number his
    /// set has not got does nothing.
    pub fn attack(record: u16) -> Result<(), Error> {
        done(crate::sys::player_attack(i32::from(record)))
    }

    /// Sora casts `magic` at the level he has it. `Err(Missing)`: not
    /// learnt.
    pub fn cast(magic: Magic) -> Result<(), Error> {
        done(crate::sys::player_cast(magic as i32, 0))
    }

    /// [`cast`] for Cure with its target: 0 Sora, 1 the first party member
    /// in the field, 2 the second and so on (a member who is down or away
    /// leaves the cast out).
    pub fn cast_on(magic: Magic, target: u8) -> Result<(), Error> {
        done(crate::sys::player_cast(magic as i32, i32::from(target)))
    }

    /// Sora uses item `item` from his battle slots (the first slot holding
    /// it). `Err(Missing)`: none of his slots holds it.
    pub fn use_item(item: u16) -> Result<(), Error> {
        done(crate::sys::player_use_item(i32::from(item)))
    }

    /// Sora changes into Drive form `form` (1 Valor, 2 Wisdom, 3 Limit, 4
    /// Master, 5 Final), as the Drive list's row does: the game refuses
    /// what the list would show dimmed.
    pub fn drive(form: u8) -> Result<(), Error> {
        done(crate::sys::drive_change(i32::from(form)))
    }

    /// Sora reverts from his Drive form.
    pub fn revert() -> Result<(), Error> {
        done(crate::sys::drive_change(0))
    }

    /// What a [`DeckCommand`] is.
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum DeckKind {
        Summon,
        PartyLimit,
        /// Sends the summon that is out away.
        Dismiss,
    }

    /// One command of the second deck's lists as the game shows it now.
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub struct DeckCommand {
        /// The game's command number ([`crate::names`] has no table for
        /// these; the order is the list's own).
        pub command: u16,
        pub kind: DeckKind,
        /// The list would let the player decide it now.
        pub usable: bool,
        /// Drive bars a summon costs (0 for the others).
        pub cost: u8,
    }

    /// The summons and party limits the second deck lists now (those the
    /// save, the party and the world allow), and Dismiss while a summon is
    /// out.
    pub fn deck_commands() -> Vec<DeckCommand> {
        (0..crate::sys::deck_command_count())
            .filter_map(|i| {
                let mut v = [0i32; 4];
                // SAFETY: four i32 are written.
                (unsafe { crate::sys::deck_command_get(i, v.as_mut_ptr()) } == 1).then(|| {
                    DeckCommand {
                        command: v[0] as u16,
                        kind: match v[1] {
                            1 => DeckKind::Summon,
                            2 => DeckKind::PartyLimit,
                            _ => DeckKind::Dismiss,
                        },
                        usable: v[2] != 0,
                        cost: v[3] as u8,
                    }
                })
            })
            .collect()
    }

    /// Sora decides one of [`deck_commands`]: a summon is called, a party
    /// limit starts, the summon is dismissed. `Err(Missing)`: not listed
    /// now; `Err(Unavailable)`: listed but dimmed.
    pub fn deck_command(command: u16) -> Result<(), Error> {
        done(crate::sys::deck_command(i32::from(command)))
    }

    /// Takes the reaction command the game offers now, as Triangle does,
    /// and gives its command number; `None` with nothing to take.
    pub fn reaction() -> Option<u16> {
        let r = crate::sys::reaction_take();
        (r >= 0).then_some(r as u16)
    }

    /// What [`tune`] changes.
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum Tune {
        /// Walking and running.
        Speed = 0,
        /// The height of his jump (High Jump's too).
        Jump = 1,
        /// His fastest fall.
        Fall = 2,
    }

    /// Holds one of Sora's movement numbers at `percent` of the game's own
    /// (10 to 500; 100 lets it go). It holds until changed or the mod
    /// stops, never reaches the save, and several mods' percents multiply.
    /// Gravity itself is the game's own for everyone.
    pub fn tune(what: Tune, percent: u16) -> Result<(), Error> {
        done(crate::sys::player_tune(what as i32, i32::from(percent)))
    }

    /// Sora has ability `ability` (its item number, as
    /// [`crate::names::find`] gives it) while the mod holds it, as if
    /// it were equipped at no AP: his save and his ability slots are not
    /// touched, and it is gone when the mod lets go or stops. At most 32.
    pub fn grant_ability(ability: u16) -> Result<(), Error> {
        done(crate::sys::ability_grant(i32::from(ability), 1))
    }

    /// Lets a granted ability go. False when the mod did not hold it.
    pub fn drop_ability(ability: u16) -> bool {
        crate::sys::ability_grant(i32::from(ability), 0) == 0
    }

    /// The field runs at `percent` of its speed (10 to 100) for `ticks`
    /// ticks of real time (at most 600): Sora, the party, the enemies and
    /// the room's clocks slow together; the HUD, the menus, sound and the
    /// mods' own ticks do not. A new call replaces the mod's last one; of
    /// several mods' the slowest holds. `Err(Unavailable)` in a duel
    /// ([`crate::duel::speed`] is its own).
    pub fn slow_motion(percent: u8, ticks: u16) -> Result<(), Error> {
        done(crate::sys::field_speed(
            i32::from(percent),
            i32::from(ticks),
        ))
    }

    /// The field stands still for `ticks` ticks (at most 60), as a hit
    /// stop.
    pub fn hit_stop(ticks: u16) -> Result<(), Error> {
        done(crate::sys::field_speed(0, i32::from(ticks)))
    }
}

/// The camera. Permission `camera`.
pub mod camera {
    use crate::{Mat4, Vec3};

    /// The camera's transform in the world (it looks along its -Z).
    pub fn matrix() -> Mat4 {
        let mut m = [0f32; 16];
        // SAFETY: sixteen writable floats.
        unsafe { crate::sys::camera_get(m.as_mut_ptr()) };
        m
    }
    pub fn position() -> Vec3 {
        let m = matrix();
        [m[12], m[13], m[14]]
    }
    /// Vertical field of view, radians.
    pub fn fov() -> f32 {
        crate::sys::camera_fov()
    }
    /// Holds the camera at `eye` looking at `target` until [`release`].
    pub fn look_at(eye: Vec3, target: Vec3, fov: f32) {
        crate::sys::camera_set_look(eye[0], eye[1], eye[2], target[0], target[1], target[2], fov);
    }
    pub fn set_matrix(m: &Mat4, fov: f32) {
        // SAFETY: sixteen readable floats.
        unsafe { crate::sys::camera_set_matrix(m.as_ptr(), fov) };
    }
    /// Gives the camera back to the game.
    pub fn release() {
        crate::sys::camera_release()
    }

    /// Shakes the game's camera as a heavy hit does (host API 1.19):
    /// `strength` in the field's units (a strong hit is about 10; 0 to
    /// 100), dying away over `ticks` (1 to 600). The strongest shake asked
    /// in a tick is the one started; shakes add up. `Err(Unavailable)`
    /// while the field does not run. A camera the mod holds
    /// ([`look_at`], [`set_matrix`]) is not shaken.
    pub fn shake(strength: f32, ticks: u32) -> Result<(), crate::Error> {
        match crate::sys::camera_shake(strength, ticks.min(i32::MAX as u32) as i32) {
            0 => Ok(()),
            e => Err(crate::Error::of(e as i64)),
        }
    }
}

/// A colour, 0..255 a channel, straight alpha.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Color(pub u8, pub u8, pub u8, pub u8);

impl Color {
    pub const WHITE: Color = Color(255, 255, 255, 255);
    pub const BLACK: Color = Color(0, 0, 0, 255);
    pub fn rgb(r: u8, g: u8, b: u8) -> Color {
        Color(r, g, b, 255)
    }
    pub fn with_alpha(self, a: u8) -> Color {
        Color(self.0, self.1, self.2, a)
    }
    pub fn packed(self) -> u32 {
        u32::from_be_bytes([self.0, self.1, self.2, self.3])
    }
}

/// Drawing over the game: a 1280 x 720 canvas, y down. Redraw every tick;
/// each tick's list replaces the last. Permission `hud`.
pub mod hud {
    use crate::Color;

    /// One vertex: canvas position, texture position (0..1), colour.
    #[derive(Clone, Copy, Debug, PartialEq)]
    pub struct Vertex {
        pub x: f32,
        pub y: f32,
        pub u: f32,
        pub v: f32,
        pub color: Color,
    }

    /// The canvas the window shows: left, top, right, bottom (0, 0, 1280,
    /// 720 at 16:9; a wider window widens it around x 640).
    pub fn canvas() -> [f32; 4] {
        let mut c = [0f32; 4];
        // SAFETY: four writable floats.
        unsafe { crate::sys::hud_canvas(c.as_mut_ptr()) };
        c
    }

    /// A picture uploaded once and drawn by id (up to 64, 2048 a side).
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub struct Texture(pub i32);

    impl Texture {
        /// `rgba` is width x height x 4 bytes, rows top to bottom.
        pub fn new(width: u32, height: u32, rgba: &[u8]) -> Option<Texture> {
            // SAFETY: a readable slice.
            let id = unsafe {
                crate::sys::texture_create(
                    width as i32,
                    height as i32,
                    rgba.as_ptr(),
                    rgba.len() as i32,
                )
            };
            (id > 0).then_some(Texture(id))
        }
        /// A picture file's bytes made a texture by the game (host API
        /// 1.13): a `.png` (8 bits a channel, not animated) or a `.dds`
        /// (DXT1, DXT3, DXT5 or plain pixels), at most 16 MiB and 2048 a
        /// side. Returns the texture and its width and height. Decoding
        /// takes time: load in `init`, or ask for a long tick first
        /// (`tick_budget`). `Err(Argument)` for bytes that are no such
        /// picture (the log says why), `Err(Limit)` for one too large or
        /// past the 64 textures.
        pub fn load(file: &[u8]) -> Result<(Texture, [u32; 2]), crate::Error> {
            let mut size = [0i32; 2];
            // SAFETY: the file's bytes are readable; two writable i32.
            let id = unsafe {
                crate::sys::texture_load(file.as_ptr(), file.len() as i32, size.as_mut_ptr())
            };
            Self::made(id, size)
        }
        /// One of the mod's own pictures, by its path under the mod's
        /// `assets/` folder (`"images/icon.png"`), made a texture by the
        /// game (host API 1.13): the same kinds and limits as
        /// [`Texture::load`], with no copy of the file through the mod's
        /// memory. `Err(Missing)` for a file the mod does not have.
        pub fn from_asset(path: &str) -> Result<(Texture, [u32; 2]), crate::Error> {
            let mut size = [0i32; 2];
            // SAFETY: a valid UTF-8 slice; two writable i32.
            let id = unsafe {
                crate::sys::texture_asset(path.as_ptr(), path.len() as i32, size.as_mut_ptr())
            };
            Self::made(id, size)
        }
        fn made(id: i32, size: [i32; 2]) -> Result<(Texture, [u32; 2]), crate::Error> {
            if id > 0 {
                Ok((Texture(id), size.map(|v| v.max(0) as u32)))
            } else {
                Err(crate::Error::of(id as i64))
            }
        }
        pub fn update(self, rgba: &[u8]) -> bool {
            // SAFETY: a readable slice.
            unsafe { crate::sys::texture_update(self.0, rgba.as_ptr(), rgba.len() as i32) == 0 }
        }
        pub fn delete(self) {
            crate::sys::texture_delete(self.0);
        }
    }

    fn pack(vertices: &[Vertex]) -> Vec<u8> {
        let mut b = Vec::with_capacity(vertices.len() * 20);
        for v in vertices {
            for f in [v.x, v.y, v.u, v.v] {
                b.extend(f.to_le_bytes());
            }
            b.extend(v.color.packed().to_le_bytes());
        }
        b
    }

    /// Triangles (3 vertices each) of a texture (None: plain white).
    /// `additive` adds light instead of covering.
    pub fn triangles(texture: Option<Texture>, vertices: &[Vertex], additive: bool) -> bool {
        let b = pack(vertices);
        // SAFETY: vertices.len() * 20 readable bytes.
        unsafe {
            crate::sys::hud_triangles(
                texture.map_or(0, |t| t.0),
                b.as_ptr(),
                vertices.len() as i32,
                additive as i32,
            ) == 0
        }
    }

    fn quad(x: f32, y: f32, w: f32, h: f32, uv: [f32; 4], c: Color) -> [Vertex; 6] {
        let v = |x, y, u, v| Vertex {
            x,
            y,
            u,
            v,
            color: c,
        };
        let (a, b, cc, d) = (
            v(x, y, uv[0], uv[1]),
            v(x + w, y, uv[2], uv[1]),
            v(x, y + h, uv[0], uv[3]),
            v(x + w, y + h, uv[2], uv[3]),
        );
        [a, b, cc, b, d, cc]
    }

    /// A filled rectangle.
    pub fn rect(x: f32, y: f32, w: f32, h: f32, color: Color) {
        triangles(None, &quad(x, y, w, h, [0., 0., 1., 1.], color), false);
    }

    /// A whole texture in a rectangle, tinted by `tint`.
    pub fn image(t: Texture, x: f32, y: f32, w: f32, h: f32, tint: Color) {
        triangles(Some(t), &quad(x, y, w, h, [0., 0., 1., 1.], tint), false);
    }

    /// Part of a texture (`uv` = left, top, right, bottom in 0..1).
    pub fn image_part(t: Texture, x: f32, y: f32, w: f32, h: f32, uv: [f32; 4], tint: Color) {
        triangles(Some(t), &quad(x, y, w, h, uv, tint), false);
    }

    /// Font faces for [`text_with`].
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum Face {
        Body = 0,
        Heading = 1,
        Plain = 2,
        Bold = 3,
        Mono = 4,
    }

    /// Text with its top-left at (x, y), `size` canvas units tall.
    pub fn text(x: f32, y: f32, size: f32, color: Color, text: &str) {
        text_with(x, y, size, color, 0., Face::Body, text);
    }

    /// `align` 0 puts the text right of x, 0.5 centres it, 1 left of x.
    pub fn text_with(x: f32, y: f32, size: f32, color: Color, align: f32, face: Face, text: &str) {
        // SAFETY: a valid UTF-8 slice.
        unsafe {
            crate::sys::hud_text(
                x,
                y,
                size,
                color.packed() as i32,
                align,
                face as i32,
                text.as_ptr(),
                text.len() as i32,
            )
        };
    }

    /// A text's size on the canvas ([`text_size`]).
    #[derive(Clone, Copy, Debug, Default, PartialEq)]
    pub struct TextSize {
        pub width: f32,
        /// One line's height (the step to the next line).
        pub height: f32,
        /// From the text's top (the `y` given to [`text`]) down to its
        /// baseline.
        pub ascent: f32,
    }

    /// How much room `text` takes drawn by [`text_with`] at `size` in
    /// `face`, for laying out a menu or wrapping lines (host API 1.13).
    /// `None` for a size outside 1 to 400.
    pub fn text_size(size: f32, face: Face, text: &str) -> Option<TextSize> {
        let mut out = [0f32; 3];
        // SAFETY: a valid UTF-8 slice; three writable floats.
        let r = unsafe {
            crate::sys::hud_text_size(
                size,
                face as i32,
                text.as_ptr(),
                text.len() as i32,
                out.as_mut_ptr(),
            )
        };
        (r == 1).then_some(TextSize {
            width: out[0],
            height: out[1],
            ascent: out[2],
        })
    }

    /// One of the mod's own fonts ([`Font::from_asset`], host API 1.14).
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub struct Font(i32);

    impl Font {
        /// A font file of the mod's `assets/` folder (`"fonts/title.ttf"`:
        /// a `.ttf` or `.otf`, up to 8 MiB; up to 4 a mod). Asking for the
        /// same path again gives the same font. `Err(Missing)` for a file
        /// the mod does not have, `Err(Argument)` for one that is not a
        /// font the game can read, `Err(Limit)` past the limits.
        pub fn from_asset(path: &str) -> Result<Font, crate::Error> {
            // SAFETY: a valid UTF-8 slice.
            let id = unsafe { crate::sys::font_asset(path.as_ptr(), path.len() as i32) };
            if id > 0 {
                Ok(Font(id))
            } else {
                Err(crate::Error::of(id as i64))
            }
        }

        /// Draws `text` in this font, as [`text_with`] does in the game's
        /// faces: `align` 0 puts it right of x, 0.5 centres it, 1 left of
        /// x. A character the font lacks is not drawn.
        pub fn text(self, x: f32, y: f32, size: f32, color: Color, align: f32, text: &str) {
            // SAFETY: a valid UTF-8 slice.
            unsafe {
                crate::sys::hud_text_font(
                    self.0,
                    x,
                    y,
                    size,
                    color.packed() as i32,
                    align,
                    text.as_ptr(),
                    text.len() as i32,
                )
            };
        }

        /// How much room `text` takes drawn by [`Font::text`] at `size`.
        /// `None` for a size outside 1 to 400.
        pub fn text_size(self, size: f32, text: &str) -> Option<TextSize> {
            let mut out = [0f32; 3];
            // SAFETY: a valid UTF-8 slice; three writable floats.
            let r = unsafe {
                crate::sys::hud_text_font_size(
                    self.0,
                    size,
                    text.as_ptr(),
                    text.len() as i32,
                    out.as_mut_ptr(),
                )
            };
            (r == 1).then_some(TextSize {
                width: out[0],
                height: out[1],
                ascent: out[2],
            })
        }
    }

    /// Draws `text` in the game's own font, the one its menus and windows
    /// use (host API 1.14): `y` is the line's top, `align` 0 puts the text
    /// right of x, 0.5 centres it, 1 left of x. The font is read from the
    /// player's game, so it has the letters the game's language has; any
    /// other letter is a space. `Err(Unavailable)` where the font is not
    /// loaded (outside a field), `Err(Limit)` past 200 texts a tick.
    pub fn game_text(
        x: f32,
        y: f32,
        size: f32,
        color: Color,
        align: f32,
        text: &str,
    ) -> Result<(), crate::Error> {
        // SAFETY: a valid UTF-8 slice.
        let r = unsafe {
            crate::sys::hud_game_text(
                x,
                y,
                size,
                color.packed() as i32,
                align,
                text.as_ptr(),
                text.len() as i32,
            )
        };
        if r == 0 {
            Ok(())
        } else {
            Err(crate::Error::of(r as i64))
        }
    }

    /// How much room `text` takes drawn by [`game_text`] at `size` (host
    /// API 1.14). `None` outside a field or for a size outside 1 to 400.
    pub fn game_text_size(size: f32, text: &str) -> Option<TextSize> {
        let mut out = [0f32; 3];
        // SAFETY: a valid UTF-8 slice; three writable floats.
        let r = unsafe {
            crate::sys::hud_game_text_size(size, text.as_ptr(), text.len() as i32, out.as_mut_ptr())
        };
        (r == 1).then_some(TextSize {
            width: out[0],
            height: out[1],
            ascent: out[2],
        })
    }

    /// The game's own icons by number ([`icon`]): the ones its menus put
    /// before an item's name. [`crate::names::icon`] gives an item's own,
    /// [`button_icon`] a button's.
    pub mod icons {
        pub const CONSUMABLE: u8 = 0;
        pub const MENU_ITEM: u8 = 1;
        pub const DOCUMENT: u8 = 2;
        pub const ABILITY: u8 = 3;
        pub const KEYBLADE: u8 = 4;
        pub const STAFF: u8 = 5;
        pub const SHIELD: u8 = 6;
        pub const ARMOR: u8 = 7;
        pub const MAGIC: u8 = 8;
        pub const MATERIAL: u8 = 9;
        pub const EXCLAMATION: u8 = 10;
        pub const QUESTION: u8 = 11;
        pub const ACCESSORY: u8 = 17;
        pub const PARTY: u8 = 19;
        pub const FORM: u8 = 25;
        pub const SUMMON: u8 = 29;
    }

    /// Draws one of the game's own icons (host API 1.14) as a square of
    /// `size` with its top left at x, y, tinted by `color` (white draws it
    /// as the game does). The pictures come from the player's game.
    /// `Err(Unavailable)` outside a field, `Err(Limit)` past 256 a tick.
    pub fn icon(icon: u8, x: f32, y: f32, size: f32, color: Color) -> Result<(), crate::Error> {
        let r = crate::sys::hud_icon(icon as i32, x, y, size, color.packed() as i32);
        if r == 0 {
            Ok(())
        } else {
            Err(crate::Error::of(r as i64))
        }
    }

    /// The game's buttons, by their PlayStation names as its texts have
    /// them ([`button_icon`]).
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    #[repr(i32)]
    pub enum Button {
        Circle = 0,
        Cross = 1,
        Square = 2,
        Triangle = 3,
        L1 = 4,
        R1 = 5,
        L2 = 6,
        R2 = 7,
        Select = 8,
        Start = 9,
        DPad = 10,
    }

    /// Whose button pictures the game shows now (host API 1.14).
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    #[repr(i32)]
    pub enum PadKind {
        /// The keyboard or mouse was used last: the game shows key names.
        Keyboard = 0,
        Xbox = 1,
        PlayStation = 2,
        /// Another pad: plain numbered buttons.
        Generic = 3,
    }

    /// The pad whose pictures the game shows now ([`PadKind`]).
    pub fn pad_kind() -> PadKind {
        match crate::sys::hud_pad_kind() {
            1 => PadKind::Xbox,
            2 => PadKind::PlayStation,
            3 => PadKind::Generic,
            _ => PadKind::Keyboard,
        }
    }

    /// The icon of `button` as a pad of `kind` shows it, for [`icon`].
    /// `None` for [`PadKind::Keyboard`]: a key has no picture.
    pub fn pad_icon(button: Button, kind: PadKind) -> Option<u8> {
        let n = crate::sys::hud_pad_icon(button as i32, kind as i32);
        (n >= 0).then_some(n as u8)
    }

    /// The icon of `button` for the pad in use; an Xbox pad's while the
    /// keyboard is.
    pub fn button_icon(button: Button) -> u8 {
        let kind = match pad_kind() {
            PadKind::Keyboard => PadKind::Xbox,
            kind => kind,
        };
        pad_icon(button, kind).unwrap_or(0)
    }

    /// Cuts everything this mod draws after it, to the end of the tick or
    /// the next [`clip`] or [`clip_clear`], to a rectangle of the canvas
    /// (host API 1.14): a scrolling list draws its rows and lets the
    /// rectangle cut the ones that stick out. Triangles, text and icons
    /// are all cut. `Err(Limit)` past 256 a tick.
    pub fn clip(x: f32, y: f32, width: f32, height: f32) -> Result<(), crate::Error> {
        let r = crate::sys::hud_clip(x, y, width, height);
        if r == 0 {
            Ok(())
        } else {
            Err(crate::Error::of(r as i64))
        }
    }

    /// Ends [`clip`]: what is drawn next is drawn whole.
    pub fn clip_clear() {
        crate::sys::hud_clip_clear();
    }

    /// Parts of the game's HUD for [`hide`].
    /// The command menu (Attack, Magic, Items, Drive) and its submenus.
    pub const COMMAND_MENU: u32 = 1;
    /// Sora's HP, MP and Drive gauges, the party's and the target enemy's.
    pub const GAUGES: u32 = 2;
    /// The rest: radar, reticle, popups, panels, mission widgets, message
    /// and tutorial windows, the place name.
    pub const OTHER: u32 = 4;
    pub const ALL: u32 = 7;

    /// Hides the game's own HUD (gauges, command menu) until `hide_game(false)`.
    /// The same as `hide(ALL)` / `hide(0)`.
    /// A line on the game's information bar at the top of the screen, in
    /// the game's own font (host API 1.15): it scrolls by and leaves by
    /// itself, and [`crate::events::Event::InfoClosed`] says when it has.
    /// Characters the game's font has not got are shown as spaces. At most
    /// 120 bytes; 4 lines may wait for the field. The line's number.
    pub fn info_bar(text: &str) -> Result<u32, crate::Error> {
        info(0, 0, text)
    }

    /// A line among the "Obtained" lines at the left of the screen, with
    /// one of the game's icons before it ([`icon`]'s numbers; host API
    /// 1.15), as the game shows a prize picked up. It gives nothing: it is
    /// only the line. No event follows it.
    pub fn obtained(icon: u8, text: &str) -> Result<u32, crate::Error> {
        info(1, icon, text)
    }

    fn info(kind: i32, icon: u8, text: &str) -> Result<u32, crate::Error> {
        // SAFETY: the pointer and length are the text's.
        let r = unsafe {
            crate::sys::info_show(kind, i32::from(icon), text.as_ptr(), text.len() as i32)
        };
        if r < 0 {
            Err(crate::Error::of(r as i64))
        } else {
            Ok(r as u32)
        }
    }

    pub fn hide_game(on: bool) {
        crate::sys::hud_hide_game(on as i32)
    }
    /// Hides these parts of the game's HUD until changed (`hide(0)` shows
    /// them all). Only the drawing: the command menu still takes input
    /// unless `control::block(control::COMMANDS)` or `control::lock`.
    pub fn hide(parts: u32) {
        crate::sys::hud_hide(parts as i32)
    }

    fn done(r: i32) -> Result<(), crate::Error> {
        if r < 0 {
            Err(crate::Error::of(r as i64))
        } else {
            Ok(())
        }
    }

    /// A clip rectangle inside the one before it (host API 1.19): what
    /// this mod draws next is cut to `x, y, width, height` and to every
    /// rectangle pushed and not yet popped, so a list inside a window
    /// inside a panel needs no arithmetic. [`clip_pop`] goes back to the
    /// one before. They nest 16 deep (`Err(Limit)` past that, and past the
    /// 256 clips of a tick); the stack is empty again at each tick's
    /// start. Do not mix with [`clip`] and [`clip_clear`] in one tick:
    /// those set and end one rectangle and know nothing of the stack.
    pub fn clip_push(x: f32, y: f32, width: f32, height: f32) -> Result<(), crate::Error> {
        done(crate::sys::hud_clip_push(x, y, width, height))
    }

    /// Ends the last [`clip_push`]. `Err(Unavailable)` with none pushed.
    pub fn clip_pop() -> Result<(), crate::Error> {
        done(crate::sys::hud_clip_pop())
    }

    /// Where the mod's draws go (host API 1.19), for [`layer`].
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum Layer {
        /// Over the game's HUD; not drawn while a menu is up. Where every
        /// tick starts.
        Over = 0,
        /// Under the game's HUD (its gauges and command menu draw over
        /// it), over the scene.
        Under = 1,
        /// Over everything, and drawn while a menu is up too (the camp
        /// menu, a shop, the Game Settings).
        Top = 2,
    }

    /// What this mod draws next, to the end of the tick or the next call,
    /// goes on `layer` (host API 1.19). Within a layer draws keep the
    /// order they were made in. `Err(Limit)` past 256 changes a tick.
    pub fn layer(layer: Layer) -> Result<(), crate::Error> {
        done(crate::sys::hud_layer(layer as i32))
    }

    /// Screens for [`screens`]: a cutscene played on its own, the ending,
    /// the Gummi Ship.
    pub const ON_CUTSCENE: u32 = 1;
    pub const ON_ENDING: u32 = 2;
    pub const ON_GUMMI_SHIP: u32 = 4;

    /// Asks for the mod's HUD and sound on screens that show none of the
    /// mods by themselves (host API 1.19): any of [`ON_CUTSCENE`],
    /// [`ON_ENDING`] and [`ON_GUMMI_SHIP`], added together; 0 (as it
    /// starts) for none. Held until changed. The mod's own text and
    /// textures draw there; the game's font and icons ([`game_text`],
    /// [`icon`]) are the field's and draw nothing. A cutscene the field
    /// itself plays is the field: the mod's HUD is there already.
    pub fn screens(mask: u32) -> Result<(), crate::Error> {
        done(crate::sys::hud_screens(mask as i32))
    }

    /// Covers the screen in `color` over `ticks` (host API 1.19; 0 at
    /// once, up to 600): a fade to black is `fade(Color::BLACK, 30)`, and
    /// back in `fade(Color::BLACK.with_alpha(0), 30)`. It stays until
    /// faded to a colour with no alpha. The cover is the mod's own and
    /// lies under what the mod draws, on [`Layer::Over`]: over the scene
    /// and the game's HUD, not over a menu, and the game's own fades know
    /// nothing of it. It works on every screen the mod draws on.
    pub fn fade(color: Color, ticks: u32) -> Result<(), crate::Error> {
        done(crate::sys::screen_fade(
            color.packed() as i32,
            ticks.min(i32::MAX as u32) as i32,
        ))
    }

    /// Flashes the screen `color` and lets it clear over `ticks` (host API
    /// 1.19): a hit's white flash is `flash(Color::WHITE.with_alpha(160),
    /// 12)`. It replaces the mod's [`fade`] cover.
    pub fn flash(color: Color, ticks: u32) -> Result<(), crate::Error> {
        done(crate::sys::screen_flash(
            color.packed() as i32,
            ticks.min(i32::MAX as u32) as i32,
        ))
    }

    /// The game's HUD parts [`part_rect`] measures (host API 1.19).
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum Part {
        /// Sora's gauges (HP, MP, Drive) with his face.
        Gauge = 0,
        CommandMenu = 1,
        /// The navigation map's square.
        Map = 2,
        /// The information bar's line.
        Info = 3,
        /// The locked enemy's HP bar.
        Target = 4,
        /// The first and the second party member's gauge.
        Member1 = 5,
        Member2 = 6,
    }

    /// Where the game draws one of its HUD parts now, on the mod's canvas
    /// as `[x, y, width, height]` (host API 1.19), so a mod's own readout
    /// can sit beside it at any window shape. `Ok(None)` for a part not
    /// drawn now (hidden, or none: no target, no member);
    /// `Err(Unavailable)` off the field. It is the bounds of what the part
    /// drew on the last frame, so it follows the part's slide-in and is a
    /// frame behind.
    pub fn part_rect(part: Part) -> Result<Option<[f32; 4]>, crate::Error> {
        let mut r = [0f32; 4];
        // SAFETY: four writable floats.
        match unsafe { crate::sys::hud_part_rect(part as i32, r.as_mut_ptr()) } {
            1 => Ok(Some(r)),
            0 => Ok(None),
            e => Err(crate::Error::of(e as i64)),
        }
    }

    /// Puts a mark on the navigation map at a place of the room (host API
    /// 1.19): a small square of `color` where `at` is on the map's
    /// picture, kept until [`map_marker_clear`] or the room is left. `key`
    /// names it: the same key again moves or recolours it. Up to 32 a mod.
    /// A mark off the map's square is not drawn; rooms with no map draw
    /// none. `Err(Unavailable)` off the field.
    pub fn map_marker(key: u32, at: crate::Vec3, color: Color) -> Result<(), crate::Error> {
        done(crate::sys::map_marker(
            key as i32,
            at[0],
            at[1],
            at[2],
            color.packed() as i32,
        ))
    }

    /// Takes a mark off the map. `Err(Unavailable)`: no such mark.
    pub fn map_marker_clear(key: u32) -> Result<(), crate::Error> {
        done(crate::sys::map_marker_clear(key as i32))
    }

    /// An entry of the mod's own in the camp menu, and the page behind it
    /// (host API 1.20).
    ///
    /// The entry is a row after the camp menu's own (Items, Abilities...).
    /// When the player chooses it the game hands the screen to the mod:
    /// the camp menu stays up behind and takes no presses, the game stays
    /// paused, and the mod draws its page on [`Layer::Top`] every tick and
    /// reads the player with [`crate::input::actions`] until it calls
    /// [`close`] (do that on [`crate::input::action::CANCEL`]). The mod
    /// hears [`crate::events::Event::CampPage`] when its page opens and
    /// closes.
    pub mod camp {
        /// Puts the mod's entry in the camp menu, or changes its words:
        /// `label` up to 12 characters, `help` (the one line shown while
        /// the cursor is on it) up to 48. It holds until [`remove`]. The camp
        /// menu shows the entries of at most four mods, and reads them
        /// when it opens.
        pub fn entry(label: &str, help: &str) -> Result<(), crate::Error> {
            // SAFETY: two valid UTF-8 slices.
            super::done(unsafe {
                crate::sys::camp_entry(
                    label.as_ptr(),
                    label.len() as i32,
                    help.as_ptr(),
                    help.len() as i32,
                )
            })
        }

        /// Takes the mod's entry out of the camp menu.
        pub fn remove() {
            // SAFETY: empty slices.
            unsafe { crate::sys::camp_entry(core::ptr::null(), 0, core::ptr::null(), 0) };
        }

        /// The mod's page is open: draw it this tick.
        pub fn page_open() -> bool {
            crate::sys::camp_page_state() == 1
        }

        /// Closes the mod's page: the camp menu takes the presses again.
        /// `Err(Unavailable)` when the page is not open.
        pub fn close() -> Result<(), crate::Error> {
            super::done(crate::sys::camp_page_close())
        }
    }
}

/// Videos of the mod's own and the game's movies, on a texture the mod
/// draws like any other (host API 1.19). Permission `hud`.
///
/// A video is decoded by the game on a thread of its own and plays at its
/// own rate from the moment it opens; its sound plays at the Sound Effects
/// volume times `gain` (0 to 4). Draw [`Video::texture`] with
/// [`crate::hud::triangles`] wherever it should show: full screen, in a
/// window, on a panel. Up to 2 a mod.
///
/// Files: MP4 with H.264 video (and AAC sound), which is what the game's
/// own movies are, decoded by Windows; other formats and other systems
/// give [`State::Failed`]. A file of the mod's may be up to 64 MiB.
pub mod video {
    use crate::Error;

    /// A video the mod opened.
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub struct Video(i32);

    /// How a video stands.
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum State {
        /// Being opened: nothing to draw yet.
        Opening,
        /// Playing: its size in pixels and the milliseconds played.
        Playing { width: u32, height: u32, ms: u32 },
        /// Played to its end; its last picture stays on the texture.
        Ended { width: u32, height: u32 },
        /// Not a video the game can play here.
        Failed,
    }

    fn opened(id: i32) -> Result<Video, Error> {
        if id > 0 {
            Ok(Video(id))
        } else {
            Err(Error::of(id as i64))
        }
    }

    impl Video {
        /// Opens a video of the mod's `assets/` folder
        /// (`"videos/intro.mp4"`). It works on every screen.
        /// `Err(Missing)`: no such file; `Err(Io)`: not an MP4;
        /// `Err(Limit)`: two are open, or the mod's 64 textures are used.
        pub fn open(path: &str, gain: f32) -> Result<Video, Error> {
            // SAFETY: a valid UTF-8 slice.
            opened(unsafe { crate::sys::video_open(path.as_ptr(), path.len() as i32, gain) })
        }

        /// Opens one of the game's own movies by its name in the install
        /// (the file names under the game's movie folder without the
        /// ending, letters, digits and `_`), read from the player's
        /// install as the game reads it. Only in the field
        /// (`Err(Unavailable)` elsewhere). A name the game has no movie
        /// for gives [`State::Failed`] a moment later.
        pub fn open_game(name: &str, gain: f32) -> Result<Video, Error> {
            // SAFETY: a valid UTF-8 slice.
            opened(unsafe { crate::sys::video_open_game(name.as_ptr(), name.len() as i32, gain) })
        }

        /// The texture its pictures are put on: draw it as any texture.
        /// It draws nothing until the first picture. It is the video's:
        /// [`crate::hud::Texture::update`] on it fails, and it goes with
        /// [`Video::close`].
        pub fn texture(self) -> crate::hud::Texture {
            crate::hud::Texture(crate::sys::video_texture(self.0))
        }

        pub fn state(self) -> State {
            let mut v = [0i32; 4];
            // SAFETY: four writable i32.
            if unsafe { crate::sys::video_state(self.0, v.as_mut_ptr()) } != 1 {
                return State::Failed;
            }
            let (width, height) = (v[1] as u32, v[2] as u32);
            match v[0] {
                0 => State::Opening,
                1 => State::Playing {
                    width,
                    height,
                    ms: v[3] as u32,
                },
                2 => State::Ended { width, height },
                _ => State::Failed,
            }
        }

        /// Ends it and frees its texture.
        pub fn close(self) {
            crate::sys::video_close(self.0);
        }
    }
}

/// The player's language, and text of the mod's own in several languages
/// (host API 1.19). No permission.
pub mod text {
    use std::collections::HashMap;

    /// The language the player set for the game's text: `us` (English),
    /// `fr`, `gr` (German), `it`, `sp` or `jp`; the codes of the game's
    /// own text folders. None until the game has read its settings (the
    /// very first ticks).
    pub fn language() -> Option<String> {
        let mut buf = [0u8; 8];
        // SAFETY: a writable buffer of its length.
        let n = unsafe { crate::sys::language(buf.as_mut_ptr(), buf.len() as i32) };
        (n > 0).then(|| String::from_utf8_lossy(&buf[..(n as usize).min(buf.len())]).into_owned())
    }

    /// A mod's text in the player's language: `assets/text/<code>.txt`
    /// files of `key = value` lines.
    ///
    /// ```text
    /// # assets/text/us.txt
    /// title = Boss Rush
    /// round = Round {n} of {total}
    /// ```
    ///
    /// Lines that are empty or start with `#` are skipped; `\n` in a value
    /// is a line break. [`Text::load`] reads the player's language over
    /// English (`us`), so a key a translation lacks shows in English, and
    /// one no file has shows as the key itself.
    #[derive(Clone, Debug, Default)]
    pub struct Text {
        language: String,
        lines: HashMap<String, String>,
    }

    fn parse(into: &mut HashMap<String, String>, file: &str) {
        for line in file.lines() {
            let line = line.trim_start_matches('\u{feff}').trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            if let Some((key, value)) = line.split_once('=') {
                into.insert(key.trim().to_owned(), value.trim().replace("\\n", "\n"));
            }
        }
    }

    impl Text {
        /// Reads `assets/text/us.txt` and, over it, the player's
        /// language's file when the mod has one. Call it again when
        /// [`language`] changes (the player can change it in the menu).
        pub fn load() -> Text {
            Text::load_from("text", &language().unwrap_or_else(|| "us".into()))
        }

        /// As [`Text::load`], from another folder of `assets/` and for a
        /// language the mod chooses.
        pub fn load_from(folder: &str, language: &str) -> Text {
            let mut lines = HashMap::new();
            for code in ["us", language] {
                if let Ok(file) = crate::assets::text(&format!("{folder}/{code}.txt")) {
                    parse(&mut lines, &file);
                }
            }
            Text {
                language: language.to_owned(),
                lines,
            }
        }

        /// The language it was loaded for.
        pub fn language(&self) -> &str {
            &self.language
        }

        /// The text of `key`; the key itself when no file has it.
        pub fn get<'a>(&'a self, key: &'a str) -> &'a str {
            self.lines.get(key).map_or(key, String::as_str)
        }

        /// The text of `key` with each `{name}` replaced by its value:
        /// `t.with("round", &[("n", "2"), ("total", "5")])`.
        pub fn with(&self, key: &str, values: &[(&str, &str)]) -> String {
            let mut out = self.get(key).to_owned();
            for (name, value) in values {
                out = out.replace(&format!("{{{name}}}"), value);
            }
            out
        }
    }
}

/// The game's effect files and a mod's own, played by name (host API
/// 1.19). Permission `models`.
///
/// An effect file holds numbered elements (a spell's burst, its trail, a
/// hit spark); [`File::elements`] lists the numbers and [`File::start`]
/// plays one. The game plays them with its own effect code, so they look
/// as they do in the game. Only in the field.
pub mod effect {
    use crate::{Color, Error, Vec3};

    /// An effect file the mod asked for.
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub struct File(i32);

    /// A running effect.
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub struct Effect(i32);

    /// Who an effect is started on ([`File::start_on`]).
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum On {
        Sora,
        /// A party member by its place in [`crate::party::members`] (0 the
        /// first).
        Member(u8),
        /// An enemy by its id ([`crate::enemies::Enemy::id`]).
        Enemy(u32),
    }

    fn done(r: i32) -> Result<(), Error> {
        if r < 0 {
            Err(Error::of(r as i64))
        } else {
            Ok(())
        }
    }

    impl File {
        /// One of the game's own files by its path in the install, as the
        /// game names it, capitals and all: a spell's
        /// (`"magic/FIRE_1.mag"`), an object's effects
        /// (`"obj/P_EX100.a.us"`, a model's `.mdlx`), an effect file of
        /// its own (`"event/effect/<name>.pax"`). Read from the player's
        /// install on a worker thread; [`File::elements`] says when it is
        /// there. Asking again gives the same file. Up to 16 files a mod.
        /// Letters, digits, `_ - . /`, at most 64 bytes.
        /// `Err(Unavailable)` off the field.
        pub fn game(name: &str) -> Result<File, Error> {
            // SAFETY: a valid UTF-8 slice.
            let id = unsafe { crate::sys::effect_file(name.as_ptr(), name.len() as i32) };
            if id > 0 {
                Ok(File(id))
            } else {
                Err(Error::of(id as i64))
            }
        }

        /// An effect file of the mod's `assets/` folder
        /// (`"effects/burst.pax"`): the game's own effect container, or an
        /// archive that holds one (as mod makers' tools write them), up to
        /// 16 MiB. `Err(Missing)`: no such file; `Err(Io)`: not such a
        /// file; `Err(Unavailable)` off the field.
        pub fn asset(path: &str) -> Result<File, Error> {
            // SAFETY: a valid UTF-8 slice.
            let id = unsafe { crate::sys::effect_asset(path.as_ptr(), path.len() as i32) };
            if id > 0 {
                Ok(File(id))
            } else {
                Err(Error::of(id as i64))
            }
        }

        /// The numbers of its elements, in the file's order: `Ok(None)`
        /// while it is being read; `Err(Missing)` when it is not an effect
        /// file the game can read (the log says so).
        pub fn elements(self) -> Result<Option<Vec<u16>>, Error> {
            let mut n = 0i32;
            // SAFETY: one writable i32.
            match unsafe { crate::sys::effect_file_state(self.0, &mut n) } {
                1 => Ok(Some(
                    (0..n)
                        .map(|i| crate::sys::effect_element(self.0, i))
                        .filter(|e| *e >= 0)
                        .map(|e| e as u16)
                        .collect(),
                )),
                0 => Ok(None),
                e => Err(Error::of(e as i64)),
            }
        }

        /// Plays element `element` at a place of the room, facing `yaw`
        /// (radians about the up axis). Up to 32 running and 16 starts a
        /// tick a mod. `Err(Unavailable)` while the file is being read or
        /// the field does not run; `Err(Missing)` for an element the file
        /// has not.
        pub fn start(self, element: u16, at: Vec3, yaw: f32) -> Result<Effect, Error> {
            let h = crate::sys::effect_start(self.0, i32::from(element), at[0], at[1], at[2], yaw);
            if h > 0 {
                Ok(Effect(h))
            } else {
                Err(Error::of(h as i64))
            }
        }

        /// Plays element `element` on a character, following one of its
        /// bones: `bone` is the bone's number in its model, or None for
        /// the bone the file gives the element (the game's own choice: a
        /// hand for a spell's charge, the body for an aura). It ends as
        /// the game ends an effect bound to an object, and with the
        /// character. `Err(Missing)`: no such member or enemy in the
        /// field now.
        pub fn start_on(self, element: u16, on: On, bone: Option<u16>) -> Result<Effect, Error> {
            let (who, id) = match on {
                On::Sora => (0, 0),
                On::Member(index) => (1, i32::from(index) + 1),
                On::Enemy(id) => (2, id as i32),
            };
            let h = crate::sys::effect_start_on(
                self.0,
                i32::from(element),
                who,
                id,
                bone.map_or(-1, i32::from),
            );
            if h > 0 {
                Ok(Effect(h))
            } else {
                Err(Error::of(h as i64))
            }
        }
    }

    impl Effect {
        /// Moves it (one started at a place; one on a bone follows its
        /// bone). `Err(Missing)` once it has ended, as the rest do.
        pub fn move_to(self, at: Vec3) -> Result<(), Error> {
            done(crate::sys::effect_move(self.0, at[0], at[1], at[2]))
        }

        /// Turns it to face along `direction` (any length but 0).
        pub fn face(self, direction: Vec3) -> Result<(), Error> {
            done(crate::sys::effect_face(
                self.0,
                direction[0],
                direction[1],
                direction[2],
            ))
        }

        /// Its size on each axis, 1 as made (0.01 to 100).
        pub fn scale(self, scale: Vec3) -> Result<(), Error> {
            done(crate::sys::effect_scale(
                self.0, scale[0], scale[1], scale[2],
            ))
        }

        /// Tints it: each of `color`'s channels scales the effect's own
        /// (white leaves it as made; alpha fades it).
        pub fn color(self, color: Color) -> Result<(), Error> {
            done(crate::sys::effect_colour(self.0, color.packed() as i32))
        }

        /// Ends it at once.
        pub fn stop(self) -> Result<(), Error> {
            done(crate::sys::effect_stop(self.0, 0))
        }

        /// Fades it out over `ticks` (up to 600) and ends it.
        pub fn fade_out(self, ticks: u32) -> Result<(), Error> {
            done(crate::sys::effect_stop(self.0, ticks.min(600) as i32))
        }

        /// Lets a looping effect play out its end as the game does when a
        /// spell is over (one that does not loop just plays on).
        pub fn finish(self) -> Result<(), Error> {
            done(crate::sys::effect_stop(self.0, -1))
        }

        /// It still runs. An effect that plays once ends by itself.
        pub fn alive(self) -> bool {
            crate::sys::effect_alive(self.0) == 1
        }
    }
}

/// Sounds the mod brings. Permission `sound`. 48 kHz output.
pub mod sound {
    /// A clip uploaded once (16-bit PCM, mono or stereo interleaved).
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub struct Sound(i32);

    /// A playing clip.
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub struct Voice(i32);

    impl Sound {
        /// `looped`: a loop from frame to frame (end exclusive).
        pub fn new(
            channels: u16,
            rate: u32,
            samples: &[i16],
            looped: Option<(u32, u32)>,
        ) -> Option<Sound> {
            let frames = samples.len() / channels.max(1) as usize;
            let (a, b) = looped.map_or((-1, -1), |(a, b)| (a as i32, b as i32));
            // SAFETY: a readable slice of `frames * channels` samples.
            let id = unsafe {
                crate::sys::sound_create(
                    channels as i32,
                    rate as i32,
                    samples.as_ptr(),
                    frames as i32,
                    a,
                    b,
                )
            };
            (id > 0).then_some(Sound(id))
        }
        /// A `.wav` (8, 16, 24 or 32-bit PCM, or 32-bit float) or `.ogg` (Ogg
        /// Vorbis) file's bytes, decoded by the game (host API 1.3): mono or
        /// stereo, 8,000 to 96,000 Hz, up to ten minutes. `looped`: a loop
        /// from frame to frame (end exclusive). Returns the clip and its
        /// length in frames, or None for a file the game cannot read (the
        /// log says why) or past the clip limits. Decoding takes time (a
        /// few milliseconds a second of Vorbis): load in `init`, or ask for
        /// a long tick first (`tick_budget`).
        pub fn load(file: &[u8], looped: Option<(u32, u32)>) -> Option<(Sound, u32)> {
            let (a, b) = looped.map_or((-1, -1), |(a, b)| (a as i32, b as i32));
            let mut info = [0i32; 3];
            // SAFETY: the file's bytes are readable; three writable i32.
            let id = unsafe {
                crate::sys::sound_load(file.as_ptr(), file.len() as i32, a, b, info.as_mut_ptr())
            };
            (id > 0).then_some((Sound(id), info[2].max(0) as u32))
        }

        /// One of the mod's own sounds, by its path under the mod's
        /// `assets/` folder (`"sounds/jump.ogg"`), decoded by the game
        /// (host API 1.13): the same kinds and limits as [`Sound::load`],
        /// with no copy of the file through the mod's memory. Returns the
        /// clip and its length in frames. `Err(Missing)` for a file the mod
        /// does not have, `Err(Argument)` for one the game cannot decode
        /// (the log says why), `Err(Limit)` past the clip limits.
        pub fn from_asset(
            path: &str,
            looped: Option<(u32, u32)>,
        ) -> Result<(Sound, u32), crate::Error> {
            let (a, b) = looped.map_or((-1, -1), |(a, b)| (a as i32, b as i32));
            let mut info = [0i32; 3];
            // SAFETY: a valid UTF-8 slice; three writable i32.
            let id = unsafe {
                crate::sys::sound_asset(path.as_ptr(), path.len() as i32, a, b, info.as_mut_ptr())
            };
            if id > 0 {
                Ok((Sound(id), info[2].max(0) as u32))
            } else {
                Err(crate::Error::of(id as i64))
            }
        }

        /// `gain` 1 as recorded; `pitch` 1 as recorded; `pan` -1 left .. 1 right.
        pub fn play(self, gain: f32, pitch: f32, pan: f32) -> Voice {
            Voice(crate::sys::sound_play(self.0, gain, pitch, pan))
        }

        /// Plays the clip at a place of the room (field units), heard from
        /// the camera as the game's own placed sounds are (host API 1.13):
        /// full within 560 units, fading in a line to nothing at the room's
        /// sound range, a little quieter behind the camera, panned to its
        /// side. The place is taken once, at the start: a sound that
        /// follows something is stopped and started, or panned by the mod.
        /// `None` off the field or for a clip the mod does not have.
        pub fn play_at(self, gain: f32, pitch: f32, at: crate::Vec3) -> Option<Voice> {
            let v = crate::sys::sound_play_at(self.0, gain, pitch, at[0], at[1], at[2]);
            (v > 0).then_some(Voice(v))
        }
    }

    /// What a voice follows ([`Voice::follow`]).
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum Follow {
        Sora,
        /// An enemy by its id ([`crate::enemies::Enemy::id`]).
        Enemy(u32),
        /// A party member by its place in [`crate::party::members`].
        Member(usize),
    }

    impl Voice {
        pub fn stop(self) {
            crate::sys::sound_stop(self.0)
        }

        /// From now on the voice is heard from where `target` is, tick by
        /// tick, as [`Sound::play_at`] places it once (host API 1.14).
        /// `gain` is its loudness up close. It follows until the voice is
        /// stopped, the target is gone (it plays on from its last place),
        /// or [`Voice::unfollow`]. Up to 32 voices of a mod follow at a
        /// time; one more takes the oldest's place. `Err(Missing)` for a
        /// target that is not there, `Err(Unavailable)` off the field.
        pub fn follow(self, gain: f32, target: Follow) -> Result<(), crate::Error> {
            let (kind, id) = match target {
                Follow::Sora => (1, 0),
                Follow::Enemy(id) => (2, id as i32),
                Follow::Member(i) => (3, i as i32),
            };
            match crate::sys::sound_follow(self.0, gain, kind, id) {
                0 => Ok(()),
                e => Err(crate::Error::of(e as i64)),
            }
        }

        /// Ends [`Voice::follow`]: the voice stays where it is heard now.
        pub fn unfollow(self) {
            crate::sys::sound_follow(self.0, 1., 0, 0);
        }

        /// Moves the playing voice to `at` (field units), heard from there
        /// as [`Sound::play_at`] would place it (host API 1.14): call it
        /// each tick for a sound on something the mod itself moves (its
        /// own model). `Err(Unavailable)` off the field.
        pub fn move_to(self, gain: f32, at: crate::Vec3) -> Result<(), crate::Error> {
            match crate::sys::sound_move(self.0, gain, at[0], at[1], at[2]) {
                0 => Ok(()),
                e => Err(crate::Error::of(e as i64)),
            }
        }
    }

    /// Plays one of the game's own sounds by name (host API 1.3), e.g.
    /// `"decide"`, `"cursor"`, `"cannot"`, `"chest_open"`: [`game_names`]
    /// lists them. None for a name the game does not have. `"save_point"`
    /// loops until its voice is stopped.
    pub fn play_game(name: &str, gain: f32, pitch: f32, pan: f32) -> Option<Voice> {
        // SAFETY: the name's bytes are readable.
        let v =
            unsafe { crate::sys::sound_game(name.as_ptr(), name.len() as i32, gain, pitch, pan) };
        (v > 0).then_some(Voice(v))
    }

    /// Host API 1.12: one of the game's sounds by its id, bank x 1000 +
    /// sound, from the banks the field has loaded (the system bank se000
    /// is 0, se999 is 999; the field's other banks are numbered as it
    /// loads them). None while the game is not in a field or `id` is past
    /// any bank; a sound the banks lack plays nothing.
    pub fn play_id(id: u32, gain: f32, pitch: f32, pan: f32) -> Option<Voice> {
        let id = i32::try_from(id).ok()?;
        let v = crate::sys::sound_game_id(id, gain, pitch, pan);
        (v > 0).then_some(Voice(v))
    }

    /// Host API 1.12: one of Sora's own battle voice lines, as his motions
    /// call them (00battle's `vtbl`: `kind` 8 is his Drive and summon call,
    /// 3 his item use, 4 to 7 his attack and recovery shouts, 29 and 30 his
    /// hurt cries), `line` 0 to 4 the row's sounds in order (pick the same
    /// line in every game so all hear the same one). None where the row has
    /// no such line or no field has loaded his voices.
    pub fn voice(kind: u8, line: u8, gain: f32, pitch: f32, pan: f32) -> Option<Voice> {
        let v = crate::sys::sound_voice(i32::from(kind), i32::from(line), gain, pitch, pan);
        (v > 0).then_some(Voice(v))
    }

    /// Music of the mod's own (host API 1.14): one voice a mod, on the
    /// game's music volume (the Music slider), apart from the 32 voices of
    /// [`Sound::play`]. It can be started on any screen but does not carry
    /// over between the field and the screens outside it (start it again
    /// there), and it stops when the mod is turned off or reloaded or the
    /// mods stop.
    pub mod music {
        use super::Sound;
        use crate::Error;

        fn done(r: i32) -> Result<(), Error> {
            if r < 0 {
                Err(Error::of(r as i64))
            } else {
                Ok(())
            }
        }

        /// Plays `sound` as the mod's music in place of what it played
        /// before, faded in over `fade` ticks (0 to 600; 60 a second). A
        /// clip made with loop points ([`Sound::from_asset`]) goes round
        /// them; one without plays once. `gain` 0 to 4, 1 as recorded.
        pub fn play(sound: Sound, gain: f32, fade: u32) -> Result<(), Error> {
            done(crate::sys::music_play(sound.0, gain, fade as i32))
        }

        /// Plays one of the game's own music tracks as the mod's music:
        /// `track` is the number in the game's `bgm/music<NNN>` file names
        /// (0 to 999), read from the player's install while the game runs.
        /// It starts a moment later (the track is read on a worker
        /// thread); a number the game has no track for plays nothing and
        /// the log says so. Only while a field runs (`Err(None)` else).
        pub fn play_game(track: u32, gain: f32, fade: u32) -> Result<(), Error> {
            done(crate::sys::music_play_game(
                i32::try_from(track).unwrap_or(-1),
                gain,
                fade as i32,
            ))
        }

        /// Fades the mod's music out over `fade` ticks and ends it.
        pub fn stop(fade: u32) -> Result<(), Error> {
            done(crate::sys::music_stop(fade as i32))
        }

        /// Stops the mod's music where it is (`true`) or lets it go on
        /// from there (`false`).
        pub fn pause(on: bool) {
            crate::sys::music_pause(i32::from(on))
        }

        /// Holds the field's own music silent (`true`: both its field and
        /// battle track fade out over `fade` ticks and wait where they
        /// were) or gives it back (`false`: it fades in from there). Held
        /// until given back; the game gives it back itself when the mod is
        /// turned off, traps or the mods stop. The field's music only: a
        /// cutscene's or a menu's own is not held.
        pub fn hold_game(hold: bool, fade: u32) -> Result<(), Error> {
            done(crate::sys::game_music_hold(i32::from(hold), fade as i32))
        }

        /// Plays an Ogg Vorbis file of the mod's `assets/` folder as its
        /// music without decoding it whole first (host API 1.19): the file
        /// stays packed and is decoded a quarter second ahead, so a long
        /// track costs its file's size in memory and not its samples'
        /// (a 3 minute track about 3 MiB, not 60). In place of what the
        /// mod played before, faded in over `fade` ticks, at the Music
        /// volume; `looped` starts it again from the beginning at its end
        /// (loop points need [`play`]). [`stop`] and [`pause`] work on it
        /// as on [`play`]'s. Mono or stereo, 8 to 96 kHz, up to 64 MiB.
        /// It goes on across the field and the screens outside it.
        /// `Err(Missing)`: no such file; `Err(Io)`: not an Ogg Vorbis file
        /// (the log says why).
        pub fn stream(path: &str, gain: f32, fade: u32, looped: bool) -> Result<(), Error> {
            // SAFETY: a valid UTF-8 slice.
            done(unsafe {
                crate::sys::music_stream(
                    path.as_ptr(),
                    path.len() as i32,
                    gain,
                    fade as i32,
                    i32::from(looped),
                )
            })
        }
    }

    /// The names [`play_game`] takes, in the game's order.
    pub fn game_names() -> Vec<String> {
        let mut names = Vec::new();
        let mut buf = [0u8; 64];
        // SAFETY: a writable buffer of its length.
        while let n @ 0.. = unsafe {
            crate::sys::sound_game_name(names.len() as i32, buf.as_mut_ptr(), buf.len() as i32)
        } {
            let n = (n as usize).min(buf.len());
            names.push(String::from_utf8_lossy(&buf[..n]).into_owned());
        }
        names
    }

    /// Adds stereo frames (interleaved, -1..1) to the mod's stream; returns
    /// how many fit (the buffer holds one second).
    pub fn stream_push(frames: &[[f32; 2]]) -> usize {
        // SAFETY: frames.len() * 2 readable floats.
        unsafe {
            crate::sys::stream_push(frames.as_ptr() as *const f32, frames.len() as i32).max(0)
                as usize
        }
    }
    /// Frames waiting to play.
    pub fn stream_queued() -> usize {
        crate::sys::stream_queued().max(0) as usize
    }

    impl Voice {
        /// It still sounds (host API 1.19): true from the call that played
        /// it until the mixer has played it out or it was stopped. A voice
        /// number is reused after 4096 more of the mod's plays, so ask of
        /// a recent one. Always false where the mod's sound does not play
        /// (a screen it has no sound on).
        pub fn playing(self) -> bool {
            crate::sys::sound_playing(self.0) == 1
        }
    }

    /// Whose battle voice [`voice_of`] plays.
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum Speaker {
        Sora,
        /// A party member by its place in [`crate::party::members`] (0 the
        /// first): Donald, Goofy or the world's guest.
        Member(u8),
    }

    /// Host API 1.19: one of a party member's own battle voice lines, as
    /// [`voice`] plays Sora's: the same `kind` numbers (the game's voice
    /// table has a row a kind for each character) and `line` 0 to 4. None
    /// where the member has no such line, is not in the party or no field
    /// has loaded its voices.
    pub fn voice_of(
        who: Speaker,
        kind: u8,
        line: u8,
        gain: f32,
        pitch: f32,
        pan: f32,
    ) -> Option<Voice> {
        let member = match who {
            Speaker::Sora => 0,
            Speaker::Member(index) => i32::from(index) + 1,
        };
        let v =
            crate::sys::sound_voice_of(member, i32::from(kind), i32::from(line), gain, pitch, pan);
        (v > 0).then_some(Voice(v))
    }

    /// The player's volume settings (host API 1.19), each 0 to 10.
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub struct Volumes {
        pub master: u8,
        pub music: u8,
        pub effects: u8,
        pub voices: u8,
    }

    /// The player's volume settings. The game already plays the mod's
    /// sounds at them (clips at Sound Effects, music at Music), so this is
    /// for a mod that shows them or mixes its own stream. None until the
    /// game has read its settings.
    pub fn volumes() -> Option<Volumes> {
        let v: [i32; 4] = std::array::from_fn(|i| crate::sys::volume_get(i as i32));
        v.iter().all(|x| (0..=10).contains(x)).then(|| Volumes {
            master: v[0] as u8,
            music: v[1] as u8,
            effects: v[2] as u8,
            voices: v[3] as u8,
        })
    }
}

/// The area and its collision. Permission `world`.
pub mod world {
    use crate::Vec3;

    /// (world, area) numbers, None before the field starts.
    pub fn area() -> Option<(u8, u8)> {
        let id = crate::sys::area_id();
        (id >= 0).then_some(((id >> 8) as u8, id as u8))
    }
    /// The area's short name, e.g. `"tt07"`.
    pub fn area_name() -> String {
        let mut b = vec![0u8; 16];
        // SAFETY: 16 writable bytes.
        let n = unsafe { crate::sys::area_name(b.as_mut_ptr(), 16) };
        b.truncate(n.clamp(0, 16) as usize);
        String::from_utf8_lossy(&b).into_owned()
    }
    /// A world's number by its file code (`"he"`) or a made world's own
    /// name (`"sky_port"`, host API 1.8); None when no world has it. A made
    /// world's number is handed out as the mods are read, so it can differ
    /// from one start to the next: ask for it, never keep it.
    pub fn find(name: &str) -> Option<u8> {
        // SAFETY: the name's bytes, read by the host.
        let n = unsafe { crate::sys::world_find(name.as_ptr(), name.len() as i32) };
        u8::try_from(n).ok()
    }
    /// Every collision triangle of the area (walls and floors).
    pub fn triangles() -> Vec<[Vec3; 3]> {
        let n = crate::sys::collision_count().max(0) as usize;
        let mut out = vec![[[0f32; 3]; 3]; n];
        // SAFETY: n * 9 writable floats.
        let got =
            unsafe { crate::sys::collision_triangles(out.as_mut_ptr() as *mut f32, 0, n as i32) };
        out.truncate(got.max(0) as usize);
        out
    }

    /// Where a ray hit.
    #[derive(Clone, Copy, Debug, PartialEq)]
    pub struct Hit {
        pub point: Vec3,
        /// Facing back along the ray.
        pub normal: Vec3,
        /// 0 at `from`, 1 at `to`.
        pub t: f32,
    }

    /// The first collision triangle on the segment `from`..`to`.
    pub fn raycast(from: Vec3, to: Vec3) -> Option<Hit> {
        let mut o = [0f32; 7];
        // SAFETY: seven writable floats.
        let hit = unsafe {
            crate::sys::raycast(
                from[0],
                from[1],
                from[2],
                to[0],
                to[1],
                to[2],
                o.as_mut_ptr(),
            )
        };
        (hit == 1).then_some(Hit {
            point: [o[0], o[1], o[2]],
            normal: [o[3], o[4], o[5]],
            t: o[6],
        })
    }

    /// One of the room's people ([`npcs`], host API 1.14).
    #[derive(Clone, Debug, PartialEq)]
    pub struct Npc {
        /// Its model's name (`"N_HB550_BTL"`).
        pub name: String,
        /// Its object number in the game's object table.
        pub object: u32,
        /// Its talk's number (0: it has none), as
        /// [`crate::events::Event::TalkEnded`] gives it.
        pub talk: u16,
        /// In the room now (a person a zone brings is away until then).
        pub here: bool,
        /// It is here and has a talk.
        pub talks: bool,
        /// A mod hides it ([`crate::room::hide_npc`], host API 1.18).
        pub hidden: bool,
        pub position: Vec3,
        pub yaw: f32,
    }

    /// The room's people, in the room's order (host API 1.14). None off
    /// the field. Read-only: the game's scripts place and move them.
    pub fn npcs() -> Option<Vec<Npc>> {
        let n = crate::sys::npc_count();
        if n < 0 {
            return None;
        }
        let mut out = Vec::with_capacity(n as usize);
        for i in 0..n {
            let mut b = [0u8; 28];
            // SAFETY: 28 writable bytes.
            if unsafe { crate::sys::npc_state(i, b.as_mut_ptr()) } != 1 {
                break;
            }
            let int = |k: usize| i32::from_le_bytes([b[k], b[k + 1], b[k + 2], b[k + 3]]);
            let f = |k: usize| f32::from_le_bytes([b[k], b[k + 1], b[k + 2], b[k + 3]]);
            let mut name = [0u8; 64];
            // SAFETY: a writable buffer of its length.
            let len = unsafe { crate::sys::npc_name(i, name.as_mut_ptr(), name.len() as i32) };
            let len = len.clamp(0, name.len() as i32) as usize;
            out.push(Npc {
                name: String::from_utf8_lossy(&name[..len]).into_owned(),
                object: int(0) as u32,
                talk: int(4) as u16,
                here: int(8) & 1 != 0,
                talks: int(8) & 2 != 0,
                hidden: int(8) & 4 != 0,
                position: [f(12), f(16), f(20)],
                yaw: f(24),
            });
        }
        Some(out)
    }

    /// One of the room's chests ([`chests`], host API 1.14).
    #[derive(Clone, Copy, Debug, PartialEq)]
    pub struct Chest {
        pub object: u32,
        /// The item inside ([`crate::names::item`] names it); None when
        /// the game has no row for the chest.
        pub item: Option<u16>,
        pub state: ChestState,
        pub position: Vec3,
        pub yaw: f32,
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum ChestState {
        Closed,
        Opening,
        Opened,
    }

    /// The save's bit of each of the room's chests, in [`chests`]' order
    /// (0: the chest has none): what [`crate::save::chest_opened`] takes.
    /// Host API 1.17.
    pub fn chest_bits() -> Vec<u16> {
        (0..crate::sys::chest_count().max(0))
            .map(|i| crate::sys::chest_bit(i).max(0) as u16)
            .collect()
    }

    /// The room's mission ([`mission`], host API 1.17).
    #[derive(Clone, Debug, PartialEq, Eq)]
    pub struct Mission {
        pub state: MissionState,
        /// Its number in the room's setup; 0 for one a mod started.
        pub id: u32,
        /// Its file's name.
        pub name: String,
        /// The timer's readout in frames (60 a second) and whether it
        /// counts down; None with no timer on the screen.
        pub timer: Option<(i32, bool)>,
        /// The mission's three counts (None: it has not got that one).
        pub counts: [Option<i32>; 3],
        pub combo: Option<i32>,
        /// The stopwatch, in frames.
        pub watch: Option<i32>,
        /// The end's code once it has ended (0 before).
        pub end: i32,
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum MissionState {
        Running,
        Cleared,
        Failed,
    }

    /// The mission the room runs. None with none, and off the field. Host
    /// API 1.17. Read-only.
    pub fn mission() -> Option<Mission> {
        let mut v = [0i32; 10];
        // SAFETY: ten writable i32.
        if unsafe { crate::sys::mission_state(v.as_mut_ptr(), 10) } < 10 || v[0] == 0 {
            return None;
        }
        let mut name = vec![0u8; 32];
        // SAFETY: 32 writable bytes.
        let n = unsafe { crate::sys::mission_name(name.as_mut_ptr(), 32) };
        name.truncate(n.clamp(0, 32) as usize);
        let some = |n: i32| (n >= 0).then_some(n);
        Some(Mission {
            state: match v[0] {
                2 => MissionState::Cleared,
                3 => MissionState::Failed,
                _ => MissionState::Running,
            },
            id: v[1] as u32,
            name: String::from_utf8_lossy(&name).into_owned(),
            timer: (v[2] >= 0).then_some((v[2], v[3] != 0)),
            counts: [some(v[4]), some(v[5]), some(v[6])],
            combo: some(v[7]),
            watch: some(v[8]),
            end: v[9],
        })
    }

    /// The game's shops, each by the signal that opens it (host API
    /// 1.17). Empty until the camp menu's files are read.
    pub fn shops() -> Vec<i16> {
        (0..crate::sys::shop_count().max(0))
            .map(|i| crate::sys::shop_signal(i) as i16)
            .collect()
    }

    /// The items a shop would sell now (the story's progress and the
    /// mods' changes counted), in the order of its list. None for a
    /// signal that is no shop. Host API 1.17.
    pub fn shop_goods(shop: i16) -> Option<Vec<u16>> {
        let mut v = vec![0i32; 128];
        // SAFETY: 128 writable i32.
        let n = unsafe { crate::sys::shop_goods(i32::from(shop), v.as_mut_ptr(), 128) };
        if n < 0 {
            return None;
        }
        v.truncate((n as usize).min(128));
        Some(v.into_iter().map(|i| i as u16).collect())
    }

    /// The room's chests (host API 1.14). None off the field. Read-only.
    pub fn chests() -> Option<Vec<Chest>> {
        let n = crate::sys::chest_count();
        if n < 0 {
            return None;
        }
        let mut out = Vec::with_capacity(n as usize);
        for i in 0..n {
            let mut b = [0u8; 28];
            // SAFETY: 28 writable bytes.
            if unsafe { crate::sys::chest_state(i, b.as_mut_ptr()) } != 1 {
                break;
            }
            let int = |k: usize| i32::from_le_bytes([b[k], b[k + 1], b[k + 2], b[k + 3]]);
            let f = |k: usize| f32::from_le_bytes([b[k], b[k + 1], b[k + 2], b[k + 3]]);
            out.push(Chest {
                object: int(0) as u32,
                item: Some(int(4) as u16).filter(|i| *i != 0),
                state: match int(8) {
                    1 => ChestState::Opening,
                    2 => ChestState::Opened,
                    _ => ChestState::Closed,
                },
                position: [f(12), f(16), f(20)],
                yaw: f(24),
            });
        }
        Some(out)
    }

    /// What a prize is ([`prizes`], [`crate::spawn::drop_prize`]).
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum PrizeKind {
        SmallHp,
        BigHp,
        BigMunny,
        MediumMunny,
        SmallMunny,
        SmallMp,
        BigMp,
        SmallDrive,
        BigDrive,
        /// An item's box: the item's number.
        Item(u16),
        /// A kind a newer game has.
        Other(u8),
    }

    impl PrizeKind {
        /// The game's number for an orb; None for a box.
        pub fn number(self) -> Option<u8> {
            Some(match self {
                PrizeKind::SmallHp => 0,
                PrizeKind::BigHp => 1,
                PrizeKind::BigMunny => 2,
                PrizeKind::MediumMunny => 3,
                PrizeKind::SmallMunny => 4,
                PrizeKind::SmallMp => 5,
                PrizeKind::BigMp => 6,
                PrizeKind::SmallDrive => 7,
                PrizeKind::BigDrive => 8,
                PrizeKind::Other(n) => n,
                PrizeKind::Item(_) => return None,
            })
        }
    }

    /// A prize lying in the room ([`prizes`], host API 1.14).
    #[derive(Clone, Copy, Debug, PartialEq)]
    pub struct Prize {
        pub kind: PrizeKind,
        pub position: Vec3,
    }

    /// The prizes lying in the room: the orbs not yet collected and the
    /// item boxes (host API 1.14). None off the field.
    pub fn prizes() -> Option<Vec<Prize>> {
        let n = crate::sys::prize_count();
        if n < 0 {
            return None;
        }
        let mut out = Vec::with_capacity(n as usize);
        for i in 0..n {
            let mut b = [0u8; 20];
            // SAFETY: 20 writable bytes.
            if unsafe { crate::sys::prize_state(i, b.as_mut_ptr()) } != 1 {
                break;
            }
            let int = |k: usize| i32::from_le_bytes([b[k], b[k + 1], b[k + 2], b[k + 3]]);
            let f = |k: usize| f32::from_le_bytes([b[k], b[k + 1], b[k + 2], b[k + 3]]);
            out.push(Prize {
                kind: match int(0) {
                    0 => PrizeKind::SmallHp,
                    1 => PrizeKind::BigHp,
                    2 => PrizeKind::BigMunny,
                    3 => PrizeKind::MediumMunny,
                    4 => PrizeKind::SmallMunny,
                    5 => PrizeKind::SmallMp,
                    6 => PrizeKind::BigMp,
                    7 => PrizeKind::SmallDrive,
                    8 => PrizeKind::BigDrive,
                    100 => PrizeKind::Item(int(4) as u16),
                    n => PrizeKind::Other(n as u8),
                },
                position: [f(8), f(12), f(16)],
            });
        }
        Some(out)
    }

    /// One of the room's exits ([`exits`], host API 1.18).
    #[derive(Clone, Copy, Debug, PartialEq)]
    pub struct Exit {
        /// Its point's id in the room's setup.
        pub point: u32,
        /// Where it leads: world, area and the entrance Sora arrives at.
        pub world: u8,
        pub area: u8,
        pub entrance: u8,
        /// Its point is on in the room now and it has not been taken: an
        /// exit of another of the room's setups, or one the room's
        /// script switched off, is listed but not open.
        pub open: bool,
        /// The story keeps it shut.
        pub story_shut: bool,
        /// A mod keeps it shut ([`crate::room::block_exit`]).
        pub mod_shut: bool,
        /// The zone that takes Sora through.
        pub shape: ExitShape,
        pub centre: Vec3,
        /// The zone's half sizes (a cylinder's radius in x and z).
        pub half: Vec3,
        /// Its turn about the up axis, as a model's `yaw`.
        pub yaw: f32,
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum ExitShape {
        Box,
        Cylinder,
        /// The whole room.
        Everywhere,
    }

    /// The room's exits, in the room's order (host API 1.18). None off
    /// the field; empty in a room with none.
    pub fn exits() -> Option<Vec<Exit>> {
        let n = crate::sys::exit_count();
        if n < 0 {
            return None;
        }
        let mut out = Vec::with_capacity(n as usize);
        for i in 0..n {
            let mut b = [0u8; 52];
            // SAFETY: 52 writable bytes.
            if unsafe { crate::sys::exit_state(i, b.as_mut_ptr()) } != 1 {
                break;
            }
            let int = |k: usize| i32::from_le_bytes([b[k], b[k + 1], b[k + 2], b[k + 3]]);
            let f = |k: usize| f32::from_le_bytes([b[k], b[k + 1], b[k + 2], b[k + 3]]);
            out.push(Exit {
                point: int(0) as u32,
                world: int(4) as u8,
                area: int(8) as u8,
                entrance: int(12) as u8,
                open: int(16) & 1 != 0,
                story_shut: int(16) & 2 != 0,
                mod_shut: int(16) & 4 != 0,
                shape: match int(20) {
                    0 => ExitShape::Box,
                    1 => ExitShape::Cylinder,
                    _ => ExitShape::Everywhere,
                },
                centre: [f(24), f(28), f(32)],
                half: [f(36), f(40), f(44)],
                yaw: f(48),
            });
        }
        Some(out)
    }

    /// A room's fog ([`room_fog`], [`crate::room::set_fog`]).
    #[derive(Clone, Copy, Debug, PartialEq)]
    pub struct Fog {
        pub colour: [u8; 3],
        /// Where it starts and where it is full, from the camera, in
        /// field units.
        pub near: f32,
        pub far: f32,
        /// The least and the most of it, 0 to 255.
        pub min: f32,
        pub max: f32,
    }

    /// The room's own fog as its files give it, a mod's change not
    /// counted (host API 1.18). `Err(())` before a room is drawn;
    /// `Ok(None)` for a room with no fog.
    #[allow(clippy::result_unit_err)]
    pub fn room_fog() -> Result<Option<Fog>, ()> {
        let mut v = [0f32; 8];
        // SAFETY: eight writable f32.
        if unsafe { crate::sys::room_fog_get(v.as_mut_ptr()) } != 1 {
            return Err(());
        }
        Ok((v[0] != 0.).then_some(Fog {
            colour: [v[1] as u8, v[2] as u8, v[3] as u8],
            near: v[4],
            far: v[5],
            min: v[6],
            max: v[7],
        }))
    }

    /// The room's own sixteen colours that light its characters (red,
    /// green, blue and a fourth byte, 128 being 1), a mod's change not
    /// counted (host API 1.18). None before a room is drawn.
    pub fn room_lights() -> Option<[[u8; 4]; 16]> {
        let mut out = [[0u8; 4]; 16];
        for (i, row) in out.iter_mut().enumerate() {
            // SAFETY: four writable bytes.
            if unsafe { crate::sys::room_light_get(i as i32, row.as_mut_ptr()) } != 1 {
                return None;
            }
        }
        Some(out)
    }
}

/// The room's enemies, read-only. Permission `enemies`.
pub mod enemies {
    use crate::Vec3;

    #[derive(Clone, Debug, PartialEq)]
    pub struct Enemy {
        pub id: u32,
        pub alive: bool,
        pub hp: i32,
        /// -1 when the game does not keep it for this enemy.
        pub max_hp: i32,
        pub position: Vec3,
        pub yaw: f32,
        pub name: String,
    }

    pub fn all() -> Vec<Enemy> {
        let n = crate::sys::enemy_count().max(0);
        (0..n)
            .filter_map(|i| {
                let mut b = [0u8; 32];
                // SAFETY: 32 writable bytes.
                if unsafe { crate::sys::enemy_get(i, b.as_mut_ptr()) } != 1 {
                    return None;
                }
                let w = |k: usize| [b[k], b[k + 1], b[k + 2], b[k + 3]];
                let mut name = vec![0u8; 64];
                // SAFETY: 64 writable bytes.
                let len = unsafe { crate::sys::enemy_name(i, name.as_mut_ptr(), 64) };
                name.truncate(len.clamp(0, 64) as usize);
                Some(Enemy {
                    id: u32::from_le_bytes(w(0)),
                    alive: i32::from_le_bytes(w(4)) != 0,
                    hp: i32::from_le_bytes(w(8)),
                    max_hp: i32::from_le_bytes(w(12)),
                    position: [
                        f32::from_le_bytes(w(16)),
                        f32::from_le_bytes(w(20)),
                        f32::from_le_bytes(w(24)),
                    ],
                    yaw: f32::from_le_bytes(w(28)),
                    name: String::from_utf8_lossy(&name).into_owned(),
                })
            })
            .collect()
    }

    /// What an enemy is doing ([`state`], host API 1.13).
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub struct State {
        /// The motion slot it plays.
        pub motion: u32,
        /// The running act's place in its script's act table; `None` for
        /// the few enemies with no script (the test room's Shadow).
        pub act: Option<u32>,
        /// Ticks into the motion.
        pub elapsed: u32,
        /// The lock-on can take it.
        pub targetable: bool,
        /// A code mod brought it in ([`crate::spawn`]).
        pub brought: bool,
        /// A code mod holds it frozen ([`crate::spawn::freeze`], host API
        /// 1.18).
        pub frozen: bool,
    }

    /// The state of the enemy at `index` in [`all`]'s order (host API
    /// 1.13); `None` past the last.
    pub fn state(index: usize) -> Option<State> {
        let mut b = [0i32; 4];
        let index = index.min(i32::MAX as usize) as i32;
        // SAFETY: four writable i32.
        if unsafe { crate::sys::enemy_state(index, b.as_mut_ptr()) } != 1 {
            return None;
        }
        Some(State {
            motion: b[0].max(0) as u32,
            act: u32::try_from(b[1]).ok(),
            elapsed: b[2].max(0) as u32,
            targetable: b[3] & 1 != 0,
            brought: b[3] & 2 != 0,
            frozen: b[3] & 4 != 0,
        })
    }

    /// The names of an enemy's acts, in its script's act table's order
    /// (host API 1.18): what [`State::act`] counts in and what
    /// [`crate::spawn::act`] starts. Empty for an enemy with no script
    /// (the test room's Shadow and the other hand-made ones) and for an
    /// id that is not in the room.
    pub fn acts(id: u32) -> Vec<String> {
        let n = crate::sys::enemy_act_count(id as i32).max(0);
        (0..n)
            .map(|i| {
                let mut name = [0u8; 64];
                // SAFETY: a writable buffer of its length.
                let len = unsafe {
                    crate::sys::enemy_act_name(id as i32, i, name.as_mut_ptr(), name.len() as i32)
                };
                let len = len.clamp(0, name.len() as i32) as usize;
                String::from_utf8_lossy(&name[..len]).into_owned()
            })
            .collect()
    }

    /// What the lock-on is on ([`lock_target`]).
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub struct LockTarget {
        /// An enemy's id (as [`Enemy::id`]); another player's slot when
        /// `player`.
        pub id: u32,
        /// The player holds the lock (else the game picked the target
        /// itself, as it does for the nearest enemy).
        pub held: bool,
        /// The target is another player's Sora (`players`), not an enemy.
        pub player: bool,
    }

    /// The lock-on's target now (host API 1.13); `None` with none.
    pub fn lock_target() -> Option<LockTarget> {
        let mut b = [0i32; 3];
        // SAFETY: three writable i32.
        (unsafe { crate::sys::lock_target(b.as_mut_ptr()) } == 1).then_some(LockTarget {
            id: b[0] as u32,
            held: b[1] != 0,
            player: b[2] == 1,
        })
    }
}

/// Error codes the game returns.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    /// A bad argument (a name with `..`, a size out of range).
    Argument,
    /// Nothing to give now.
    Unavailable,
    /// Past a limit (the cache's size, a count).
    Limit,
    /// Not there: no such file, or the player has not chosen the need.
    Missing,
    /// Reading or writing failed.
    Io,
    Other(i64),
}

impl Error {
    fn of(code: i64) -> Error {
        match code {
            -1 => Error::Argument,
            -2 => Error::Unavailable,
            -3 => Error::Limit,
            -4 => Error::Missing,
            -5 => Error::Io,
            n => Error::Other(n),
        }
    }
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let s = match self {
            Error::Argument => "bad argument",
            Error::Unavailable => "not available now",
            Error::Limit => "past a limit",
            Error::Missing => "not there",
            Error::Io => "reading or writing failed",
            Error::Other(n) => return write!(f, "error {n}"),
        };
        f.write_str(s)
    }
}

/// Files the player chose for the mod's `needs`, read-only. Permission
/// `needs`. For a folder need, name a file inside it as `"<id>/<path>"`.
pub mod needs {
    use crate::Error;

    /// The file's size; `Error::Missing` until the player chooses it.
    pub fn size(id: &str) -> Result<u64, Error> {
        // SAFETY: a valid UTF-8 slice.
        let n = unsafe { crate::sys::need_size(id.as_ptr(), id.len() as i32) };
        if n < 0 {
            Err(Error::of(n))
        } else {
            Ok(n as u64)
        }
    }
    /// Fills `out` from `offset`; how many bytes were read (fewer at the end).
    pub fn read(id: &str, offset: u64, out: &mut [u8]) -> Result<usize, Error> {
        // SAFETY: valid slices.
        let n = unsafe {
            crate::sys::need_read(
                id.as_ptr(),
                id.len() as i32,
                offset as i64,
                out.as_mut_ptr(),
                out.len() as i32,
            )
        };
        if n < 0 {
            Err(Error::of(n as i64))
        } else {
            Ok(n as usize)
        }
    }

    /// A need as `std::io::Read + Seek`, for code that wants a file.
    pub struct File {
        id: String,
        at: u64,
        len: u64,
    }

    impl File {
        pub fn open(id: &str) -> Result<File, Error> {
            Ok(File {
                id: id.to_owned(),
                at: 0,
                len: size(id)?,
            })
        }
        pub fn len(&self) -> u64 {
            self.len
        }
        pub fn is_empty(&self) -> bool {
            self.len == 0
        }
    }

    impl std::io::Read for File {
        fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
            let take = buf.len().min(64 << 20);
            let n = read(&self.id, self.at, &mut buf[..take])
                .map_err(|e| std::io::Error::other(e.to_string()))?;
            self.at += n as u64;
            Ok(n)
        }
    }

    impl std::io::Seek for File {
        fn seek(&mut self, pos: std::io::SeekFrom) -> std::io::Result<u64> {
            let to = match pos {
                std::io::SeekFrom::Start(n) => n as i128,
                std::io::SeekFrom::End(d) => self.len as i128 + d as i128,
                std::io::SeekFrom::Current(d) => self.at as i128 + d as i128,
            };
            if to < 0 {
                return Err(std::io::Error::other("seek before the start"));
            }
            self.at = to as u64;
            Ok(self.at)
        }
    }
}

/// The mod's own new files (host API 1.13): what it packs under `assets/`
/// at the top of the mod, in subfolders by kind (`assets/images`,
/// `assets/sounds`, `assets/models`, `assets/fonts`, `assets/data`). A path
/// here starts below `assets/` and has `/` between its parts
/// (`"data/levels.json"`); the game finds it whatever the case of its
/// letters. Only the mod's own `assets/` can be read: a path with `..`, a
/// drive letter or a leading `/` is `Err(Argument)`. Read-only, and no
/// permission is asked: they are the mod's own bytes. One file is at most
/// 64 MiB (and no more than the mod's memory limit). Shift+R starts the mod
/// again when one of them changed.
///
/// A picture or a sound needs no reading here: `hud::Texture::from_asset`
/// and `sound::Sound::from_asset` make them of the file in one step.
pub mod assets {
    use crate::Error;

    /// How many files the mod has under `assets/`.
    pub fn count() -> usize {
        crate::sys::asset_count().max(0) as usize
    }
    /// The path of file `index` (0 to `count() - 1`), from below `assets/`.
    pub fn name(index: usize) -> Option<String> {
        let mut buf = [0u8; 260];
        // SAFETY: a writable buffer of its length.
        let n = unsafe { crate::sys::asset_name(index as i32, buf.as_mut_ptr(), buf.len() as i32) };
        (n >= 0).then(|| String::from_utf8_lossy(&buf[..(n as usize).min(buf.len())]).into_owned())
    }
    /// Every file's path, in the order the mod holds them.
    pub fn list() -> Vec<String> {
        (0..count()).filter_map(name).collect()
    }
    /// The file's size in bytes. `Err(Missing)`: the mod has no such file.
    pub fn size(path: &str) -> Result<u64, Error> {
        // SAFETY: a valid UTF-8 slice.
        let n = unsafe { crate::sys::asset_size(path.as_ptr(), path.len() as i32) };
        if n < 0 {
            Err(Error::of(n))
        } else {
            Ok(n as u64)
        }
    }
    /// Up to `out.len()` bytes from `offset`; how many were read (0 at the
    /// end of the file).
    pub fn read_at(path: &str, offset: u64, out: &mut [u8]) -> Result<usize, Error> {
        // SAFETY: valid slices.
        let n = unsafe {
            crate::sys::asset_read(
                path.as_ptr(),
                path.len() as i32,
                offset as i64,
                out.as_mut_ptr(),
                out.len() as i32,
            )
        };
        if n < 0 {
            Err(Error::of(n as i64))
        } else {
            Ok(n as usize)
        }
    }
    /// The whole file. `Err(Limit)` for one past what a mod may read (64
    /// MiB, or the mod's `limits.memory_mb` when that is less); the bytes
    /// are held in the mod's own memory, so a file that leaves no room in
    /// it turns the mod off as any allocation past the limit does.
    pub fn read(path: &str) -> Result<Vec<u8>, Error> {
        let len = size(path)? as usize;
        // The game says "too big" here, before the room for it is taken.
        read_at(path, 0, &mut [])?;
        let mut out = vec![0u8; len];
        let mut at = 0;
        while at < len {
            let n = read_at(path, at as u64, &mut out[at..])?;
            if n == 0 {
                break;
            }
            at += n;
        }
        out.truncate(at);
        Ok(out)
    }
    /// The whole file as text (`Err(Argument)` when it is not UTF-8).
    pub fn text(path: &str) -> Result<String, Error> {
        String::from_utf8(read(path)?).map_err(|_| Error::Argument)
    }
}

/// The mod's private cache folder (prepared data that outlives the
/// session), within `limits.cache_mb`. Names are relative paths of letters,
/// digits, `-`, `_` and `.` (no part starting with `.`). Permission `cache`.
pub mod cache {
    use crate::Error;

    pub fn size(name: &str) -> Option<u64> {
        // SAFETY: a valid UTF-8 slice.
        let n = unsafe { crate::sys::cache_size(name.as_ptr(), name.len() as i32) };
        (n >= 0).then_some(n as u64)
    }
    pub fn read_at(name: &str, offset: u64, out: &mut [u8]) -> Result<usize, Error> {
        // SAFETY: valid slices.
        let n = unsafe {
            crate::sys::cache_read(
                name.as_ptr(),
                name.len() as i32,
                offset as i64,
                out.as_mut_ptr(),
                out.len() as i32,
            )
        };
        if n < 0 {
            Err(Error::of(n as i64))
        } else {
            Ok(n as usize)
        }
    }
    /// The whole file.
    pub fn read(name: &str) -> Result<Vec<u8>, Error> {
        let len = size(name).ok_or(Error::Missing)? as usize;
        let mut out = vec![0u8; len];
        let mut at = 0;
        while at < len {
            let end = (at + (64 << 20)).min(len);
            let n = read_at(name, at as u64, &mut out[at..end])?;
            if n == 0 {
                break;
            }
            at += n;
        }
        out.truncate(at);
        Ok(out)
    }
    fn put(name: &str, bytes: &[u8], append: bool) -> Result<(), Error> {
        for (i, chunk) in bytes.chunks(64 << 20).enumerate() {
            // SAFETY: valid slices.
            let r = unsafe {
                crate::sys::cache_write(
                    name.as_ptr(),
                    name.len() as i32,
                    chunk.as_ptr(),
                    chunk.len() as i32,
                    (append || i > 0) as i32,
                )
            };
            if r < 0 {
                return Err(Error::of(r as i64));
            }
        }
        if bytes.is_empty() && !append {
            // SAFETY: valid slices.
            let r = unsafe {
                crate::sys::cache_write(name.as_ptr(), name.len() as i32, bytes.as_ptr(), 0, 0)
            };
            if r < 0 {
                return Err(Error::of(r as i64));
            }
        }
        Ok(())
    }
    /// Writes the whole file (folders are made as needed).
    pub fn write(name: &str, bytes: &[u8]) -> Result<(), Error> {
        put(name, bytes, false)
    }
    pub fn append(name: &str, bytes: &[u8]) -> Result<(), Error> {
        put(name, bytes, true)
    }
    /// A file, or a folder with everything in it.
    pub fn delete(name: &str) -> Result<(), Error> {
        // SAFETY: a valid UTF-8 slice.
        let r = unsafe { crate::sys::cache_delete(name.as_ptr(), name.len() as i32) };
        if r < 0 {
            Err(Error::of(r as i64))
        } else {
            Ok(())
        }
    }
    pub fn used() -> u64 {
        crate::sys::cache_used().max(0) as u64
    }
    pub fn limit() -> u64 {
        crate::sys::cache_limit().max(0) as u64
    }
}

/// Meshes of the mod's own (host API 1.2): triangles with a picture, made
/// once and drawn each tick where the mod puts them. Permission `models`.
///
/// Up to 32 meshes, 65,536 vertices and 262,144 indices each (400,000
/// vertices in all), 32 draws a tick. The game does not light them: a
/// vertex's colour is multiplied with the picture, so the mod's own
/// lighting goes into the colours.
pub mod mesh {
    use crate::{Color, Error, Mat4, Vec3};

    /// One corner: its place in the mesh's own space, its normal, its
    /// place on the picture (0..1) and its colour.
    #[derive(Clone, Copy, Debug, PartialEq)]
    pub struct Vertex {
        pub position: Vec3,
        pub normal: Vec3,
        pub uv: [f32; 2],
        pub color: Color,
    }

    /// A mesh the game holds.
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub struct Mesh(pub i32);

    fn pack(vertices: &[Vertex]) -> Vec<u8> {
        let mut b = Vec::with_capacity(vertices.len() * 36);
        for v in vertices {
            for f in v.position.iter().chain(&v.normal).chain(&v.uv) {
                b.extend(f.to_le_bytes());
            }
            b.extend(v.color.packed().to_le_bytes());
        }
        b
    }

    /// Draw in front of the room: a first-person weapon never sinks into a
    /// wall it is held against (and takes no fog).
    pub const FRONT: i32 = 1;
    /// Lit by the area's light where it stands, as the game's characters
    /// are (a warm room warms it). Add it to [`FRONT`] or use it alone.
    /// Host API 1.3.
    pub const LIT: i32 = 2;

    impl Mesh {
        /// `indices`: three for each triangle. `picture`: width, height and
        /// straight RGBA rows top to bottom (None: plain white), up to 2048
        /// a side; its alpha under a half cuts the mesh out.
        pub fn new(
            vertices: &[Vertex],
            indices: &[u32],
            picture: Option<(u32, u32, &[u8])>,
        ) -> Result<Mesh, Error> {
            let b = pack(vertices);
            let (w, h, rgba) = picture.unwrap_or((0, 0, &[]));
            if rgba.len() != (w * h * 4) as usize {
                return Err(Error::Argument);
            }
            // SAFETY: the slices are readable for the lengths given.
            let id = unsafe {
                crate::sys::mesh_create(
                    b.as_ptr(),
                    vertices.len() as i32,
                    indices.as_ptr(),
                    indices.len() as i32,
                    w as i32,
                    h as i32,
                    rgba.as_ptr(),
                )
            };
            if id > 0 {
                Ok(Mesh(id))
            } else {
                Err(Error::of(id as i64))
            }
        }

        /// Draws it this tick at `transform` (column-major, world space:
        /// the space of the player's position; scale allowed). `flags`: 0
        /// or [`FRONT`].
        pub fn show(self, transform: &Mat4, flags: i32) -> Result<(), Error> {
            // SAFETY: 16 readable floats.
            let r = unsafe { crate::sys::mesh_show(self.0, transform.as_ptr(), flags) };
            if r < 0 {
                Err(Error::of(r as i64))
            } else {
                Ok(())
            }
        }

        /// Replaces its vertices (as many as it was made with): for a mesh
        /// the mod moves itself each tick, as a skinned one.
        pub fn update(self, vertices: &[Vertex]) -> Result<(), Error> {
            let b = pack(vertices);
            // SAFETY: vertices.len() * 36 readable bytes.
            let r = unsafe { crate::sys::mesh_update(self.0, b.as_ptr(), vertices.len() as i32) };
            if r < 0 {
                Err(Error::of(r as i64))
            } else {
                Ok(())
            }
        }

        pub fn delete(self) {
            crate::sys::mesh_delete(self.0);
        }
    }
}

/// Attacks of the mod's own that strike the room's enemies as Sora's do:
/// his strength, the ATKP row's damage and reaction, the hit's spark,
/// sound and the `HitDealt` event. Permission `attack`.
///
/// An attack lasts one tick: call [`sphere`] every tick it should be out.
/// The same `key` on consecutive ticks is one attack, which strikes each
/// enemy once (as one Keyblade swing does); leave it out for a tick, or
/// use a new key, and it can strike again. Several spheres of one key in a
/// tick are one attack. At most 16 spheres a tick. Hits land while the
/// field runs.
pub mod attack {
    use crate::{Error, Vec3};

    /// Row 0: the game's default, ATKP 126 (the Keyblade's first ground
    /// combo hit).
    pub const DEFAULT: u16 = 0;

    /// A sphere at `centre` (field units) of `radius`, with the damage and
    /// reaction of ATKP row `atkp` (0 for [`DEFAULT`]).
    pub fn sphere(key: u32, atkp: u16, centre: Vec3, radius: f32) -> Result<(), Error> {
        cylinder(key, atkp, centre, radius, 0.)
    }

    /// An upright cylinder of `radius` and `height` around `centre`, as the
    /// game's body attack shapes; `height` 0 is a sphere.
    pub fn cylinder(
        key: u32,
        atkp: u16,
        centre: Vec3,
        radius: f32,
        height: f32,
    ) -> Result<(), Error> {
        let r = crate::sys::attack_sphere(
            key as i32,
            atkp as i32,
            centre[0],
            centre[1],
            centre[2],
            radius,
            height,
        );
        if r < 0 {
            Err(Error::of(r as i64))
        } else {
            Ok(())
        }
    }

    /// Row 0 of an enemy-side attack: the game's default, a Shadow's claw
    /// swipe.
    pub const ENEMY_DEFAULT: u16 = 0;

    /// A sphere that strikes Sora and the party, as an enemy's attack does
    /// (host API 1.15): the damage, the reaction and the guard rules of
    /// ATKP row `atkp` (0 for [`ENEMY_DEFAULT`]), struck with `power` as
    /// the attacker's Strength and Magic (0: those of a common enemy at the
    /// room's battle level). Sora can guard it and Reflect stops it; the
    /// game's own rules decide the rest (Second Chance, his invulnerable
    /// frames, the difficulty). Keys work as [`sphere`]'s, apart from them.
    /// At most 16 a tick; only in a room with a battle.
    pub fn enemy_sphere(
        key: u32,
        atkp: u16,
        centre: Vec3,
        radius: f32,
        power: u16,
    ) -> Result<(), Error> {
        enemy_cylinder(key, atkp, centre, radius, 0., power)
    }

    /// [`enemy_sphere`] as an upright cylinder of `radius` and `height`.
    pub fn enemy_cylinder(
        key: u32,
        atkp: u16,
        centre: Vec3,
        radius: f32,
        height: f32,
        power: u16,
    ) -> Result<(), Error> {
        let r = crate::sys::enemy_attack_sphere(
            key as i32,
            i32::from(atkp),
            centre[0],
            centre[1],
            centre[2],
            radius,
            height,
            i32::from(power),
        );
        if r < 0 {
            Err(Error::of(r as i64))
        } else {
            Ok(())
        }
    }

    /// Whose damage [`damage_scale`] changes.
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum Side {
        /// What Sora takes.
        Sora = 0,
        /// What the party members take.
        Party = 1,
        /// What the enemies take.
        Enemies = 2,
    }

    /// Every hit on `side` does `percent` of its damage (0 to 1000; 100
    /// lets it go) after the game has worked it out: 0 leaves the hit's
    /// reaction and takes no HP. It holds until changed or the mod stops,
    /// and several mods' percents multiply. Host API 1.16.
    pub fn damage_scale(side: Side, percent: u16) -> Result<(), Error> {
        let r = crate::sys::damage_scale(side as i32, i32::from(percent));
        if r < 0 {
            Err(Error::of(r as i64))
        } else {
            Ok(())
        }
    }

    /// No hit reaches Sora for `ticks` field ticks (1 to 600), as after
    /// the game's own knock-down: attacks pass through him. A longer time
    /// already running is kept. Host API 1.16.
    pub fn player_invulnerable(ticks: u16) -> Result<(), Error> {
        let r = crate::sys::player_invulnerable(i32::from(ticks));
        if r < 0 {
            Err(Error::of(r as i64))
        } else {
            Ok(())
        }
    }

    /// No attack volume reaches enemy `id` ([`crate::enemies`]) for
    /// `ticks` field ticks (1 to 600). `Err(Missing)`: no such enemy. Host
    /// API 1.16.
    pub fn enemy_invulnerable(id: u32, ticks: u16) -> Result<(), Error> {
        let r = crate::sys::enemy_invulnerable(id as i32, i32::from(ticks));
        if r < 0 {
            Err(Error::of(r as i64))
        } else {
            Ok(())
        }
    }
}

/// The game's own models, drawn in the field. Permission `models`.
///
/// A model is `obj/<name>.mdlx` of the game's files (names of A-Z, a-z,
/// 0-9 and _, up to 32 long, e.g. `"F_TT010"`, the Twilight Town
/// skateboard), drawn in its bind pose. [`show`] draws it for one tick:
/// call it every tick it should be seen. The first use reads the model on
/// a worker thread, so it appears a few frames later. At most 4 a tick.
pub mod model {
    use crate::{Error, Mat4, Vec3};

    /// Plays one of the field's system effects at a place of the room
    /// (host API 1.13): 0 to 63, e.g. 0 the flash an item gives its user,
    /// 16 the level-up sparkle. Up to 16 a tick, while the field runs.
    pub fn effect(id: u16, at: Vec3) -> Result<(), Error> {
        let r = crate::sys::effect_play(i32::from(id), at[0], at[1], at[2]);
        if r < 0 {
            Err(Error::of(r as i64))
        } else {
            Ok(())
        }
    }

    /// Draws `name` this tick at `transform` (column-major, world space:
    /// the space of the player's position; scale allowed).
    pub fn show(name: &str, transform: &Mat4) -> Result<(), Error> {
        // SAFETY: the name's bytes and 16 floats are readable.
        let r =
            unsafe { crate::sys::model_show(name.as_ptr(), name.len() as i32, transform.as_ptr()) };
        if r < 0 {
            Err(Error::of(r as i64))
        } else {
            Ok(())
        }
    }

    /// The model's bounds in its own space (as [`show`] with the identity
    /// draws it): `Ok(Some((min, max)))`; `Ok(None)` while it is being read
    /// (asking starts the read); `Err(Error::Missing)` when the game has no
    /// such model.
    pub fn bounds(name: &str) -> Result<Option<(Vec3, Vec3)>, Error> {
        let mut o = [0f32; 6];
        // SAFETY: the name's bytes are readable, 6 floats writable.
        let r =
            unsafe { crate::sys::model_bounds(name.as_ptr(), name.len() as i32, o.as_mut_ptr()) };
        match r {
            1 => Ok(Some(([o[0], o[1], o[2]], [o[3], o[4], o[5]]))),
            0 => Ok(None),
            e => Err(Error::of(e as i64)),
        }
    }

    /// [`play`] flags: the motion loops (past its end it goes round from
    /// its loop frame; else it holds its last frame).
    pub const LOOP: i32 = 1;
    /// [`play`] flags: lit by the area's light, as the game's characters.
    pub const LIT: i32 = 2;

    /// Draws `name` this tick posed in its own motion `motion` (the slot in
    /// `obj/<name>.mset`), `time` ticks in (60 a second), with `flags`
    /// [`LOOP`] and/or [`LIT`]. Its root's own move is taken out: the model
    /// stays where `transform` puts it. Until the motion is read (a few
    /// frames) it stands in its bind pose. Host API 1.3.
    pub fn play(
        name: &str,
        transform: &Mat4,
        motion: u32,
        time: f32,
        flags: i32,
    ) -> Result<(), Error> {
        // SAFETY: the name's bytes and 16 floats are readable.
        let r = unsafe {
            crate::sys::model_play(
                name.as_ptr(),
                name.len() as i32,
                transform.as_ptr(),
                motion as i32,
                time,
                flags,
            )
        };
        if r < 0 {
            Err(Error::of(r as i64))
        } else {
            Ok(())
        }
    }

    /// Draws `name` this tick in a pose the mod gives: each bone's matrix in
    /// the model's root space, as [`crate::player::bones`] gives Sora's (so
    /// another player's Sora, sent over [`crate::net`], stands as he does).
    /// Drawn only when `bones` has as many as the model; until the model
    /// is read (a few frames) nothing is drawn. `flags`: [`LIT`]. Host API
    /// 1.6.
    pub fn pose(name: &str, transform: &Mat4, bones: &[Mat4], flags: i32) -> Result<(), Error> {
        // SAFETY: the name's bytes, 16 floats and 16 per bone are readable.
        let r = unsafe {
            crate::sys::model_pose(
                name.as_ptr(),
                name.len() as i32,
                transform.as_ptr(),
                bones.as_ptr().cast(),
                bones.len() as i32,
                flags,
            )
        };
        if r < 0 {
            Err(Error::of(r as i64))
        } else {
            Ok(())
        }
    }

    /// How long motion `motion` of `name` is, in ticks: `Ok(Some(n))`;
    /// `Ok(None)` while it is being read (asking starts the read);
    /// `Err(Error::Missing)` when the model has no such motion. Host API
    /// 1.3.
    pub fn motion_length(name: &str, motion: u32) -> Result<Option<u32>, Error> {
        // SAFETY: the name's bytes are readable.
        let r = unsafe {
            crate::sys::model_motion_length(name.as_ptr(), name.len() as i32, motion as i32)
        };
        match r {
            0 => Ok(None),
            n if n > 0 => Ok(Some(n as u32)),
            e => Err(Error::of(e as i64)),
        }
    }

    /// Host API 1.12: how long `name`'s motion `motion` is, in ticks, by
    /// its name: a slot of `obj/<name>.mset` in decimal (`"550"`), or one
    /// of the model's event motions as the event scripts name them, a
    /// folder and a file (`"ex/EEX00010E"`, the game's
    /// `anm/<language>/ex/<name>/EEX00010E.anb`). `Ok(None)` while it is
    /// being read (asking starts the read); `Err(Error::Missing)` when the
    /// model has no such motion.
    pub fn motion_ticks(name: &str, motion: &str) -> Result<Option<u32>, Error> {
        // SAFETY: both names' bytes are readable.
        let r = unsafe {
            crate::sys::model_motion_ticks(
                name.as_ptr(),
                name.len() as i32,
                motion.as_ptr(),
                motion.len() as i32,
            )
        };
        match r {
            0 => Ok(None),
            n if n > 0 => Ok(Some(n as u32)),
            e => Err(Error::of(e as i64)),
        }
    }

    /// Host API 1.12: `name`'s bones in its motion `motion` (named as
    /// [`motion_ticks`] names it) `time` ticks in, each in the model's root
    /// space with the root's own move taken out, as
    /// [`crate::player::bones`] gives Sora's: what
    /// [`crate::control::set_pose`] and [`crate::players::pose`] take, so
    /// Sora (in any Drive form: they share his skeleton) or another
    /// player's Sora plays one of the game's own motions. `flags`
    /// [`LOOP`]: past its end it goes round from its loop frame, else it
    /// holds the last. `Ok(None)` while it is being read.
    pub fn motion_bones(
        name: &str,
        motion: &str,
        time: f32,
        flags: i32,
    ) -> Result<Option<Vec<Mat4>>, Error> {
        let mut bones: Vec<Mat4> = vec![[0.; 16]; 256];
        loop {
            // SAFETY: both names' bytes are readable; `bones` holds
            // bones.len() * 16 writable floats.
            let r = unsafe {
                crate::sys::model_motion_bones(
                    name.as_ptr(),
                    name.len() as i32,
                    motion.as_ptr(),
                    motion.len() as i32,
                    time,
                    flags & LOOP,
                    bones.as_mut_ptr() as *mut f32,
                    bones.len() as i32,
                )
            };
            match r {
                0 => return Ok(None),
                n if n < 0 => return Err(Error::of(n as i64)),
                n if n as usize > bones.len() => bones.resize(n as usize, [0.; 16]),
                n => {
                    bones.truncate(n as usize);
                    return Ok(Some(bones));
                }
            }
        }
    }

    /// A transform from a place, a yaw (radians about +Y, 0 facing +Z as
    /// the player's) and a uniform scale.
    pub fn place(position: Vec3, yaw: f32, scale: f32) -> Mat4 {
        let (s, c) = yaw.sin_cos();
        [
            c * scale,
            0.,
            -s * scale,
            0.,
            0.,
            scale,
            0.,
            0.,
            s * scale,
            0.,
            c * scale,
            0.,
            position[0],
            position[1],
            position[2],
            1.,
        ]
    }

    fn done(r: i32) -> Result<(), Error> {
        if r < 0 {
            Err(Error::of(r as i64))
        } else {
            Ok(())
        }
    }

    /// Puts one of the mod's textures ([`crate::hud::Texture`]) on a model
    /// of the game's the mod is showing (host API 1.14): every copy of
    /// `name` this mod draws shows `texture` in place of the model's own
    /// texture number `place` (0 is the first its parts use, in the
    /// model's order; up to 64). It stays until taken off with `None`;
    /// deleting the texture or turning the mod off takes it off too. No
    /// other model changes, and not the game's own copies of that model.
    /// Up to 32 a mod.
    pub fn texture(
        name: &str,
        place: u32,
        texture: Option<crate::hud::Texture>,
    ) -> Result<(), Error> {
        // SAFETY: the name's bytes are readable.
        done(unsafe {
            crate::sys::model_texture(
                name.as_ptr(),
                name.len() as i32,
                place as i32,
                texture.map_or(0, |t| t.0),
            )
        })
    }

    /// With `true` the models this mod shows cast a shadow on the ground
    /// as the game's characters do (host API 1.19), until `false`. The
    /// game's shadow is the model's own shadow model seen from above, so
    /// only models in the game's format that have one cast it (the game's
    /// characters do): a `.glb` and a mesh ([`crate::mesh`]) cast none.
    pub fn shadows(on: bool) {
        crate::sys::model_shadows(i32::from(on))
    }

    /// One of the mod's own models ([`Asset::load`], host API 1.14).
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub struct Asset(i32);

    impl Asset {
        /// A model file of the mod's `assets/` folder
        /// (`"models/statue.glb"`), up to 16 MiB; up to 8 a mod. Asking
        /// for the same path again gives the same model. It is read on a
        /// worker thread, so it appears a few frames later.
        ///
        /// `.glb` (or a `.gltf` with everything inside it): drawn as it is
        /// in its own colours and pictures, one glTF unit 100 of the
        /// game's (a metre a metre), not lit by the area, at most 200,000
        /// triangles. It does not move: [`Asset::play`] and
        /// [`Asset::pose`] draw it as [`Asset::show`] does.
        ///
        /// `.mdlx` (the game's own model format, as mod makers' tools
        /// write it): drawn as the game's models are. A `.mset` of the
        /// same name beside it gives its motions.
        ///
        /// `Err(Missing)` for a file the mod does not have,
        /// `Err(Argument)` for another kind of file, `Err(Limit)` past the
        /// limits. A file that turns out not to be a readable model gives
        /// `Err(Missing)` from [`Asset::bounds`], and the log says why.
        pub fn load(path: &str) -> Result<Asset, Error> {
            // SAFETY: a valid UTF-8 slice.
            let id = unsafe { crate::sys::model_asset(path.as_ptr(), path.len() as i32) };
            if id > 0 {
                Ok(Asset(id))
            } else {
                Err(Error::of(id as i64))
            }
        }

        /// The model's bounds as [`Asset::show`] with the identity draws
        /// it: `Ok(Some((min, max)))`; `Ok(None)` while it is being read;
        /// `Err(Missing)` when the file is not a model the game can read.
        pub fn bounds(self) -> Result<Option<(Vec3, Vec3)>, Error> {
            let mut o = [0f32; 6];
            // SAFETY: 6 writable floats.
            let r = unsafe { crate::sys::model_asset_bounds(self.0, o.as_mut_ptr()) };
            match r {
                1 => Ok(Some(([o[0], o[1], o[2]], [o[3], o[4], o[5]]))),
                0 => Ok(None),
                e => Err(Error::of(e as i64)),
            }
        }

        /// Draws it this tick at `transform`, as [`show`] draws one of the
        /// game's (they share the 4 draws a tick). `flags`: [`LIT`] (the
        /// game's format only).
        pub fn show(self, transform: &Mat4, flags: i32) -> Result<(), Error> {
            // SAFETY: 16 readable floats.
            done(unsafe { crate::sys::model_asset_show(self.0, transform.as_ptr(), flags) })
        }

        /// Draws it this tick in motion `motion` of the `.mset` beside it,
        /// `time` ticks in, as [`play`] does one of the game's. `flags`:
        /// [`LOOP`] and/or [`LIT`].
        pub fn play(
            self,
            transform: &Mat4,
            motion: u32,
            time: f32,
            flags: i32,
        ) -> Result<(), Error> {
            // SAFETY: 16 readable floats.
            done(unsafe {
                crate::sys::model_asset_play(self.0, transform.as_ptr(), motion as i32, time, flags)
            })
        }

        /// Draws it this tick in a pose the mod gives, as [`pose`] does one
        /// of the game's.
        pub fn pose(self, transform: &Mat4, bones: &[Mat4], flags: i32) -> Result<(), Error> {
            // SAFETY: 16 readable floats and 16 per bone.
            done(unsafe {
                crate::sys::model_asset_pose(
                    self.0,
                    transform.as_ptr(),
                    bones.as_ptr().cast(),
                    bones.len() as i32,
                    flags,
                )
            })
        }

        /// The animations a `.glb` holds, each its length in ticks (host
        /// API 1.19), in the file's order: `Ok(None)` while it is being
        /// read; an empty list for a file with none (and for the game's
        /// format, whose motions are [`Asset::play`]'s).
        pub fn clips(self) -> Result<Option<Vec<u32>>, Error> {
            if self.bounds()?.is_none() {
                return Ok(None);
            }
            let n = crate::sys::model_asset_clip_count(self.0);
            if n < 0 {
                return Err(Error::of(n as i64));
            }
            Ok(Some(
                (0..n)
                    .map(|i| crate::sys::model_asset_clip_ticks(self.0, i).max(0) as u32)
                    .collect(),
            ))
        }

        /// Draws a `.glb` this tick in one of its own animations (host API
        /// 1.19): `clip` is its place in [`Asset::clips`], `time` ticks in
        /// (60 a second); with [`LOOP`] it goes round, else it holds its
        /// last frame. The file's skin (its armature) is what moves: an
        /// animation that only moves nodes of a file with no skin draws
        /// the rest pose, as a clip the file has not and a model with no
        /// clips do. One of the 4 model draws of a tick.
        pub fn animate(
            self,
            transform: &Mat4,
            clip: u32,
            time: f32,
            flags: i32,
        ) -> Result<(), Error> {
            // SAFETY: 16 readable floats.
            done(unsafe {
                crate::sys::model_asset_clip(self.0, transform.as_ptr(), clip as i32, time, flags)
            })
        }

        /// How long motion `motion` is, in ticks, as [`motion_length`].
        pub fn motion_length(self, motion: u32) -> Result<Option<u32>, Error> {
            match crate::sys::model_asset_motion_ticks(self.0, motion as i32) {
                0 => Ok(None),
                n if n > 0 => Ok(Some(n as u32)),
                e => Err(Error::of(e as i64)),
            }
        }

        /// Puts one of the mod's textures on every copy of this model the
        /// mod draws, as [`texture`] does on one of the game's.
        pub fn texture(
            self,
            place: u32,
            texture: Option<crate::hud::Texture>,
        ) -> Result<(), Error> {
            done(crate::sys::model_asset_texture(
                self.0,
                place as i32,
                texture.map_or(0, |t| t.0),
            ))
        }
    }
}

/// The mod's settings pages (`mod.json` `"settings"`; needs the
/// `"settings"` permission, host API 1.1): the values the player chose in
/// the camp menu's Abilities screen, by `"<page>.<option>"`. Read them each
/// tick: a change in the menu shows on the next one.
pub mod settings {
    /// The value: a toggle 0 / 1, a choice's index, a number. None when the
    /// mod has no such option.
    pub fn get(id: &str) -> Option<i32> {
        // SAFETY: a valid UTF-8 slice.
        let v = unsafe { crate::sys::settings_get(id.as_ptr(), id.len() as i32) };
        (v >= 0).then_some(v)
    }

    /// A toggle (or any option) is not 0; false when there is no such option.
    pub fn on(id: &str) -> bool {
        get(id).is_some_and(|v| v != 0)
    }

    /// The value, also of a number option whose `"min"` is below 0 (which
    /// [`get`] cannot tell from "no such option"). Host API 1.13.
    pub fn value(id: &str) -> Option<i32> {
        let mut v = 0i32;
        // SAFETY: a valid UTF-8 slice; one writable i32.
        (unsafe { crate::sys::settings_value(id.as_ptr(), id.len() as i32, &mut v) } == 1)
            .then_some(v)
    }

    /// Sets an option from code (host API 1.13): the value is brought into
    /// the option's range, shows in the camp menu's Mods page and is kept
    /// as the player's own changes are. False when the mod has no such
    /// option.
    pub fn set(id: &str, value: i32) -> bool {
        // SAFETY: a valid UTF-8 slice.
        unsafe { crate::sys::settings_set(id.as_ptr(), id.len() as i32, value) == 0 }
    }

    /// A `"key"` option's pad buttons are `PAD` + the button's number
    /// (`input::Button as i32`); keys and mouse buttons are their
    /// `input::Key` codes; 0 is none. Host API 1.3.
    pub const PAD: i32 = 100;

    /// The key or pad button a `"key"` option holds is held this tick
    /// (also needs the `"input"` permission). Host API 1.3.
    pub fn key_down(id: &str) -> bool {
        match get(id) {
            Some(v @ 1..=93) => crate::sys::key_down(v) != 0,
            Some(v @ PAD..=115) => crate::sys::pad_down(v - PAD) != 0,
            _ => false,
        }
    }

    /// The key or pad button a `"key"` option holds went down this tick
    /// (also needs the `"input"` permission). Host API 1.3.
    pub fn key_pressed(id: &str) -> bool {
        match get(id) {
            Some(v @ 1..=93) => crate::sys::key_pressed(v) != 0,
            Some(v @ PAD..=115) => crate::sys::pad_pressed(v - PAD) != 0,
            _ => false,
        }
    }

    /// A choice's `"value"` (its title when it has none); None when it is
    /// not a choice or not there.
    pub fn text(id: &str) -> Option<String> {
        let mut buf = [0u8; 256];
        // SAFETY: valid slices.
        let n = unsafe {
            crate::sys::settings_text(
                id.as_ptr(),
                id.len() as i32,
                buf.as_mut_ptr(),
                buf.len() as i32,
            )
        };
        if n < 0 {
            return None;
        }
        let n = (n as usize).min(buf.len());
        Some(String::from_utf8_lossy(&buf[..n]).into_owned())
    }
}

/// The game's item and ability names (no permission, host API 1.3), as the
/// player's own install has them (its English text): a mod names a
/// "Potion" or "Combo Plus" instead of keeping the game's numbers. The
/// names are read once the field first runs; before that these answer
/// None. Abilities are items: an ability slot's number (without
/// `save::EQUIPPED`) is its item number.
pub mod names {
    /// Item category of an ability ([`kind`]).
    pub const ABILITY: u8 = 0x13;

    /// Item `id`'s name ("Potion").
    pub fn item(id: u16) -> Option<String> {
        let mut buf = [0u8; 128];
        // SAFETY: a writable buffer of its length.
        let n = unsafe { crate::sys::item_name(id as i32, buf.as_mut_ptr(), buf.len() as i32) };
        (n >= 0).then(|| String::from_utf8_lossy(&buf[..(n as usize).min(128)]).into_owned())
    }

    /// The item number of a name, ignoring case ("potion"); None for a
    /// name the game does not have.
    pub fn find(name: &str) -> Option<u16> {
        // SAFETY: the name's bytes are readable.
        let n = unsafe { crate::sys::item_find(name.as_ptr(), name.len() as i32) };
        (n >= 0).then_some(n as u16)
    }

    /// Item `id`'s category (0 consumable, ..., [`ABILITY`]).
    pub fn kind(id: u16) -> Option<u8> {
        let n = crate::sys::item_kind(id as i32);
        (n >= 0).then_some(n as u8)
    }

    /// Item `id`'s icon, the one the menus draw before its name
    /// ([`crate::hud::icon`], host API 1.14).
    pub fn icon(id: u16) -> Option<u8> {
        let n = crate::sys::item_icon(id as i32);
        (n >= 0).then_some(n as u8)
    }

    /// The ability's name for an ability slot's value (equipped or not).
    pub fn ability(slot_value: u16) -> Option<String> {
        item(slot_value & 0x7fff)
    }
}

/// The game's own enemies brought into the room (permission `spawn`, host
/// API 1.3). A kind is the enemy's model name (its `obj/` name); [`kinds`]
/// lists those the game can make. A brought enemy fights as the room's own
/// do (it comes in a few frames later, with its AI once made) and shows in
/// `enemies::all()`.
pub mod spawn {
    use crate::{Error, Vec3};

    /// The kinds the game can bring in, in its table's order.
    pub fn kinds() -> Vec<String> {
        let n = crate::sys::enemy_kind_count().max(0);
        let mut buf = [0u8; 64];
        (0..n)
            .filter_map(|i| {
                // SAFETY: a writable buffer of its length.
                let len =
                    unsafe { crate::sys::enemy_kind_name(i, buf.as_mut_ptr(), buf.len() as i32) };
                (len >= 0)
                    .then(|| String::from_utf8_lossy(&buf[..(len as usize).min(64)]).into_owned())
            })
            .collect()
    }

    /// Brings one enemy of `kind` in at `at` (field units), facing `yaw`.
    /// Taken while the field runs; up to 4 a tick, 24 of the mods' at once.
    pub fn enemy(kind: &str, at: Vec3, yaw: f32) -> Result<(), Error> {
        // SAFETY: the name's bytes are readable.
        let r = unsafe {
            crate::sys::enemy_spawn(kind.as_ptr(), kind.len() as i32, at[0], at[1], at[2], yaw)
        };
        if r < 0 {
            Err(Error::of(r as i64))
        } else {
            Ok(())
        }
    }

    /// Brings in a practice dummy of `kind` (host API 1.8): hits land and
    /// it reacts, but its HP stays at its most and its attacks reach no
    /// one (the debug menu's spawn with Infinite health and Doesn't
    /// attack back). Counts among the mods' 24.
    pub fn dummy(kind: &str, at: Vec3, yaw: f32) -> Result<(), Error> {
        // SAFETY: the name's bytes are readable.
        let r = unsafe {
            crate::sys::enemy_spawn_dummy(
                kind.as_ptr(),
                kind.len() as i32,
                at[0],
                at[1],
                at[2],
                yaw,
            )
        };
        if r < 0 {
            Err(Error::of(r as i64))
        } else {
            Ok(())
        }
    }

    fn done(r: i32) -> Result<(), Error> {
        if r < 0 {
            Err(Error::of(r as i64))
        } else {
            Ok(())
        }
    }

    /// Sets a living enemy's HP (host API 1.13): at most its maximum; 0
    /// defeats it as a killing hit would (its death, its prizes). Any
    /// enemy of the room, by its id ([`crate::enemies::Enemy::id`]).
    /// Taken while the field runs, up to 16 changes to enemies a tick;
    /// `Error::Missing` for no such enemy.
    pub fn set_hp(id: u32, hp: i32) -> Result<(), Error> {
        done(crate::sys::enemy_set_hp(id as i32, hp))
    }

    /// Stands an enemy at `at` (field units), as if it had got there
    /// (host API 1.13). The game does not check the place: one inside a
    /// wall or under the floor is the mod's to avoid.
    pub fn move_to(id: u32, at: Vec3) -> Result<(), Error> {
        done(crate::sys::enemy_move(id as i32, at[0], at[1], at[2]))
    }

    /// Takes an enemy a mod brought in out of the room at once: no death,
    /// no prizes (host API 1.13). `Error::Argument` for one of the area's
    /// own enemies, which stay (their rooms and missions count them):
    /// defeat those with [`set_hp`] 0.
    pub fn remove(id: u32) -> Result<(), Error> {
        done(crate::sys::enemy_remove(id as i32))
    }

    /// Drops one of the game's prize orbs at `at` (field units), as a
    /// defeated enemy drops it: it hops, falls, and whoever walks into it
    /// collects it (host API 1.14). Orbs only, not item boxes. Taken
    /// while the field runs, up to 32 a tick; `Error::Argument` for a box
    /// or a kind the game does not have.
    pub fn drop_prize(kind: crate::world::PrizeKind, at: Vec3) -> Result<(), Error> {
        let Some(kind) = kind.number() else {
            return Err(Error::Argument);
        };
        done(crate::sys::prize_drop(i32::from(kind), at[0], at[1], at[2]))
    }

    /// Starts one of an enemy's own acts, by its place in
    /// [`crate::enemies::acts`] (host API 1.18): the running act and what
    /// it had queued end first, as when its script changes act itself.
    /// The script goes on from there and may leave the act at once when
    /// its own conditions say so. `Error::Unavailable` for an enemy with
    /// no script; `Error::Argument` past its last act.
    pub fn act(id: u32, index: usize) -> Result<(), Error> {
        done(crate::sys::enemy_act(
            id as i32,
            index.min(i32::MAX as usize) as i32,
        ))
    }

    /// [`act`] by the act's name; `Error::Argument` when the enemy has no
    /// act of that name.
    pub fn act_named(id: u32, name: &str) -> Result<(), Error> {
        match crate::enemies::acts(id).iter().position(|a| a == name) {
            Some(i) => act(id, i),
            None => Err(Error::Argument),
        }
    }

    /// Plays one of an enemy's motions, by its slot in the enemy's motion
    /// set (host API 1.18). The running act may start another motion on
    /// its next step: freeze the enemy's thinking with an act of its own
    /// that waits, or use this for a moment's pose. A slot the enemy has
    /// no motion in does nothing. `Error::Unavailable` for an enemy with
    /// no script.
    pub fn motion(id: u32, slot: u16) -> Result<(), Error> {
        done(crate::sys::enemy_motion(id as i32, i32::from(slot)))
    }

    /// Holds an enemy still for `ticks` field ticks, at most 600 (host API
    /// 1.18): it does not think, move, animate or strike, as while a
    /// summon is called. 0 lets it go. Ask again before the time is up to
    /// keep it held. It can still be struck, and a blow's reaction plays
    /// once it is let go: keep it from harm as well with
    /// [`crate::attack::enemy_invulnerable`].
    pub fn freeze(id: u32, ticks: u16) -> Result<(), Error> {
        done(crate::sys::enemy_freeze(id as i32, i32::from(ticks)))
    }

    /// Turns an enemy on a party member (host API 1.18): `Some(slot)` is
    /// the member in that place of [`crate::party::members`], whose
    /// position the enemy's script is given where Sora's would be, for as
    /// long as the member stands in the field; `None` gives it back Sora.
    /// It holds until changed or the room is left. `Error::Missing` when
    /// no member stands in that place now.
    pub fn target(id: u32, member: Option<usize>) -> Result<(), Error> {
        let who = member.map_or(0, |m| m.min(8) as i32 + 1);
        done(crate::sys::enemy_target(id as i32, who))
    }
}

/// Changes to the room Sora is in (permission `room`, host API 1.18):
/// solid boxes of the mod's own, exits shut, the room's fog, tint and
/// light, and its people and chests hidden. All of it is of this visit:
/// it ends when Sora leaves the room or the mod stops, and nothing of the
/// story or the save changes. Ask again on
/// [`crate::events::Event::AreaChanged`] to keep something across rooms.
pub mod room {
    use crate::{Error, Vec3};

    fn done(r: i32) -> Result<(), Error> {
        if r >= 0 {
            Ok(())
        } else {
            Err(Error::of(r as i64))
        }
    }

    /// Puts a solid box in the room, or moves the one with this `key`:
    /// its centre and half sizes in field units, turned by `yaw` about
    /// the up axis. Sora, the party and the enemies stand on it and are
    /// stopped by it, attacks and the camera meet it. Moving it carries
    /// whoever stands on it. It is not drawn: draw something where it is
    /// ([`crate::model`], [`crate::mesh`]). Up to 16 for one mod; half
    /// sizes from 1 to 5000. `Error::Unavailable` off the field and in the
    /// bare test arena, whose collision takes no shapes (a room of a
    /// world does).
    pub fn solid_box(key: u32, centre: Vec3, half: Vec3, yaw: f32) -> Result<(), Error> {
        done(crate::sys::solid_box(
            key as i32, centre[0], centre[1], centre[2], half[0], half[1], half[2], yaw,
        ))
    }

    /// Takes the box with this `key` away; false when there was none.
    pub fn solid_clear(key: u32) -> bool {
        crate::sys::solid_clear(key as i32) == 0
    }

    /// Shuts (or opens again) the exit at `index` of
    /// [`crate::world::exits`], and every other exit of the room that
    /// leads to the same place: Sora walks into it and stays. The game
    /// shows no line for it; [`crate::events::Event::ExitShut`] says when
    /// he is there, so the mod can show its own. An exit the story keeps
    /// shut stays shut whatever a mod asks.
    pub fn block_exit(index: usize, on: bool) -> Result<(), Error> {
        done(crate::sys::exit_block(
            index.min(i32::MAX as usize) as i32,
            on as i32,
        ))
    }

    /// Changes the room's fog to `fog` until [`reset_fog`].
    /// `Error::Unavailable` in a room with no fog of its own (its
    /// surfaces take none); `Error::Argument` for `far` not past `near`,
    /// amounts outside 0 to 255, or the one setting the game reads as "no
    /// fog" (least 0, most 255, colour 128 128 128): to take a room's fog
    /// away, put `near` and `far` past everything in view.
    pub fn set_fog(fog: crate::world::Fog) -> Result<(), Error> {
        let [r, g, b] = fog.colour;
        done(crate::sys::room_fog_set(
            i32::from(r),
            i32::from(g),
            i32::from(b),
            fog.near,
            fog.far,
            fog.min,
            fog.max,
        ))
    }

    /// Gives the room its own fog back.
    pub fn reset_fog() {
        crate::sys::room_fog_reset()
    }

    /// Tints the whole scene (the map, the characters and the fog), as
    /// the game's own dimming lights do: each of red, green and blue from
    /// 0 to 255 where 128 leaves it as it is, less darkens and more
    /// brightens. `[128, 128, 128]` ends it.
    pub fn tint(rgb: [u8; 3]) -> Result<(), Error> {
        done(crate::sys::room_tint(
            i32::from(rgb[0]),
            i32::from(rgb[1]),
            i32::from(rgb[2]),
        ))
    }

    /// Changes one of the sixteen colours that light the room's
    /// characters ([`crate::world::room_lights`]): red, green, blue and
    /// the fourth byte as the room's file has it, 128 being 1.
    pub fn set_light(row: usize, rgba: [u8; 4]) -> Result<(), Error> {
        done(crate::sys::room_light_set(
            row.min(255) as i32,
            i32::from_le_bytes(rgba),
            1,
        ))
    }

    /// Gives a row of the light table its own colour back.
    pub fn reset_light(row: usize) -> Result<(), Error> {
        done(crate::sys::room_light_set(row.min(255) as i32, 0, 0))
    }

    /// Hides (or shows again) the person at `index` of
    /// [`crate::world::npcs`]: not drawn, not talked to, pushing nobody.
    /// Its own routine goes on unseen. Up to 64 for one mod.
    pub fn hide_npc(index: usize, on: bool) -> Result<(), Error> {
        done(crate::sys::npc_hide(
            index.min(i32::MAX as usize) as i32,
            on as i32,
        ))
    }

    /// Hides (or shows again) the chest at `index` of
    /// [`crate::world::chests`]: not drawn and not to be opened. What is
    /// inside and whether the save has it opened do not change. Up to 64
    /// for one mod.
    pub fn hide_chest(index: usize, on: bool) -> Result<(), Error> {
        done(crate::sys::chest_hide(
            index.min(i32::MAX as usize) as i32,
            on as i32,
        ))
    }
}

/// The game's progress (permission `save`, host API 1.3): munny, the item
/// stock, Sora's ability slots, the Drive gauge and story flags. Reads work
/// in the field; changes are taken while the field runs (not in a menu or a
/// load) and applied after the tick. A save the player makes afterwards
/// keeps them, so the Mods screen warns about this permission. `Err(None)`
/// is "not now" (off the field, a menu, a room without that state).
pub mod save {
    use crate::Error;

    fn done(r: i32) -> Result<(), Error> {
        if r < 0 {
            Err(Error::of(r as i64))
        } else {
            Ok(())
        }
    }

    /// A place of what Sora wears, for [`equip`].
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum Slot {
        Keyblade,
        /// An armor slot, from 0.
        Armor(u8),
        /// An accessory slot, from 0.
        Accessory(u8),
    }

    /// Sora wears `item` there (host API 1.16), as the camp's Equip does
    /// it: the item comes out of the stock and the one worn goes back to
    /// it; his abilities and stats follow, and a Keyblade changes in his
    /// hand. `item` 0 empties an armor or accessory slot. `Err(Missing)`:
    /// not in the stock; `Err(Argument)`: not an item of that kind, or no
    /// such slot.
    pub fn equip(place: Slot, item: u16) -> Result<(), Error> {
        let (kind, slot) = match place {
            Slot::Keyblade => (0, 0),
            Slot::Armor(n) => (1, n),
            Slot::Accessory(n) => (2, n),
        };
        done(crate::sys::equip(kind, i32::from(slot), i32::from(item)))
    }

    /// Munny; None in a room with no battle state.
    pub fn munny() -> Option<u32> {
        let n = crate::sys::munny();
        (n >= 0).then_some(n as u32)
    }
    /// Sets munny (kept to 0..999,999).
    pub fn set_munny(n: u32) -> Result<(), Error> {
        done(crate::sys::munny_set(n.min(i32::MAX as u32) as i32))
    }
    /// How many of item `id` (the game's item number) the stock holds.
    pub fn item_count(id: u16) -> Option<u8> {
        let n = crate::sys::item_count(id as i32);
        (n >= 0).then_some(n as u8)
    }
    /// Sets how many of item `id` the stock holds (0..99; 0 takes it out).
    pub fn set_item(id: u16, count: u8) -> Result<(), Error> {
        done(crate::sys::item_set(id as i32, count as i32))
    }
    /// Sora's 80 ability slots: the ability number, [`EQUIPPED`] set when
    /// it is equipped, 0 for an empty slot.
    pub fn ability_slots() -> Option<Vec<u16>> {
        let mut out = vec![0u16; 80];
        // SAFETY: 80 writable u16.
        let n = unsafe { crate::sys::ability_slots(out.as_mut_ptr(), out.len() as i32) };
        (n >= 0).then(|| {
            out.truncate(n as usize);
            out
        })
    }
    /// An ability slot's bit for "equipped".
    pub const EQUIPPED: u16 = 0x8000;
    /// Writes ability slot `index` (0..80); Sora's abilities are rebuilt
    /// from the slots, as when the camp menu closes.
    pub fn set_ability_slot(index: u8, value: u16) -> Result<(), Error> {
        done(crate::sys::ability_slot_set(index as i32, value as i32))
    }
    /// The Drive gauge: (the part of a bar filled, full bars, bars).
    pub fn drive_gauge() -> Option<(u8, u8, u8)> {
        let mut d = [0i32; 3];
        // SAFETY: three writable i32.
        (unsafe { crate::sys::drive_gauge(d.as_mut_ptr()) } == 1)
            .then_some((d[0] as u8, d[1] as u8, d[2] as u8))
    }
    /// Sets the gauge's full bars and its bars (`level` <= `max` <= 9).
    pub fn set_drive_gauge(level: u8, max: u8) -> Result<(), Error> {
        done(crate::sys::drive_gauge_set(level as i32, max as i32))
    }
    /// Sets the gauge's fill (host API 1.13): `level` full bars (at most
    /// the gauge's bars) and `part` of the next one, 0 to 99.
    pub fn fill_drive_gauge(part: u8, level: u8) -> Result<(), Error> {
        done(crate::sys::drive_gauge_fill(part as i32, level as i32))
    }

    /// Sora's numbers ([`stats`], host API 1.13).
    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
    pub struct Stats {
        pub level: i32,
        /// EXP gathered in all; -1 in a room that keeps none.
        pub exp: i32,
        pub strength: i32,
        pub magic: i32,
        pub defense: i32,
        /// AP his level and equipment give.
        pub ap: i32,
        pub max_hp: i32,
        pub max_mp: i32,
        /// The Drive form he is in: 0 none, 1 Valor, 2 Wisdom, 3 Limit,
        /// 4 Master, 5 Final, 6 Antiform.
        pub form: i32,
    }

    /// Sora's level, EXP, Strength, Magic, Defense, AP, HP and MP maxima
    /// and Drive form, with his equipment and abilities counted in (host
    /// API 1.13). None off the field.
    pub fn stats() -> Option<Stats> {
        let mut v = [0i32; 9];
        // SAFETY: nine writable i32.
        let n = unsafe { crate::sys::player_stats(v.as_mut_ptr(), v.len() as i32) };
        (n >= 9).then_some(Stats {
            level: v[0],
            exp: v[1],
            strength: v[2],
            magic: v[3],
            defense: v[4],
            ap: v[5],
            max_hp: v[6],
            max_mp: v[7],
            form: v[8],
        })
    }

    /// A part of what Sora wears, for [`equipment`].
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    #[repr(i32)]
    pub enum Worn {
        /// His Keyblade (one item).
        Weapon = 0,
        Armor = 1,
        Accessories = 2,
        /// The battle items in his item slots.
        Items = 3,
    }

    /// The items Sora wears in `part`, by the game's item numbers, one per
    /// slot (0 for an empty slot); [`crate::names::item`] names them. Host
    /// API 1.13. None off the field.
    pub fn equipment(part: Worn) -> Option<Vec<u16>> {
        let mut v = [0i32; 16];
        // SAFETY: sixteen writable i32.
        let n = unsafe { crate::sys::equipment(part as i32, v.as_mut_ptr(), v.len() as i32) };
        (n >= 0).then(|| {
            v[..(n as usize).min(16)]
                .iter()
                .map(|x| *x as u16)
                .collect()
        })
    }

    /// The spells, in the game's order ([`magic_level`]).
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    #[repr(i32)]
    pub enum Magic {
        Fire = 0,
        Blizzard = 1,
        Thunder = 2,
        Cure = 3,
        Magnet = 4,
        Reflect = 5,
    }

    /// A spell's level: 0 not learnt, 1 (Fire), 2 (Fira), 3 (Firaga).
    /// Host API 1.14. None off the field or in a room with no magic.
    pub fn magic_level(magic: Magic) -> Option<u8> {
        let n = crate::sys::magic_level(magic as i32);
        (n >= 0).then_some(n as u8)
    }

    /// Sets a spell's level (0 takes the spell away, 3 is the most), as
    /// the game does when the story gives it: Sora's shortcuts follow.
    /// Host API 1.14.
    pub fn set_magic_level(magic: Magic, level: u8) -> Result<(), Error> {
        done(crate::sys::magic_level_set(magic as i32, i32::from(level)))
    }

    /// A Drive form's progress ([`form`]).
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub struct FormState {
        pub level: u8,
        /// Its EXP (Antiform's is the game's hidden Antiform counter).
        pub exp: i32,
        /// Sora has the form.
        pub owned: bool,
    }

    /// A Drive form's level, EXP and whether Sora has it, by the game's
    /// form number (1 Valor, 2 Wisdom, 3 Limit, 4 Master, 5 Final, 6
    /// Antiform). Host API 1.14. None off the field or for another
    /// number. Read-only.
    pub fn form(form: u8) -> Option<FormState> {
        let mut v = [0i32; 3];
        // SAFETY: three writable i32.
        let r = unsafe { crate::sys::form_state(i32::from(form), v.as_mut_ptr()) };
        (r == 1).then_some(FormState {
            level: v[0] as u8,
            exp: v[1],
            owned: v[2] != 0,
        })
    }

    /// The summons' level (they share one) and EXP. Host API 1.14. None
    /// off the field. Read-only.
    pub fn summon_level() -> Option<(u8, i32)> {
        let mut v = [0i32; 2];
        // SAFETY: two writable i32.
        let r = unsafe { crate::sys::summon_state(v.as_mut_ptr()) };
        (r == 1).then_some((v[0] as u8, v[1]))
    }

    fn read(r: i32) -> Option<i32> {
        (r >= 0).then_some(r)
    }

    /// A world's state on the world map, by the game's world number: 0
    /// hidden, 1 seen (drawn, closed), 2 open, 3 and up visited again.
    /// None off the field or for a number that is no world. Host API 1.17.
    pub fn world_state(world: u8) -> Option<u8> {
        read(crate::sys::world_state(i32::from(world))).map(|s| s as u8)
    }

    /// Hides (0), shows closed (1) or opens (2) a world on the world map.
    /// The map shows it the next time it is entered. Opening a world the
    /// story has not reached lands the player in whatever state its rooms
    /// are in then. Host API 1.17.
    pub fn set_world_state(world: u8, state: u8) -> Result<(), Error> {
        done(crate::sys::world_state_set(
            i32::from(world),
            i32::from(state),
        ))
    }

    /// One of the save's menu flags: the bits that open the Journal's
    /// entries (characters, the story's chapters, records). Numbers are
    /// the game's own. Host API 1.17.
    pub fn menu_flag(flag: u32) -> Option<bool> {
        read(crate::sys::menu_flag(flag as i32)).map(|n| n != 0)
    }

    /// Sets or clears a menu flag. Host API 1.17.
    pub fn set_menu_flag(flag: u32, on: bool) -> Result<(), Error> {
        done(crate::sys::menu_flag_set(flag as i32, on as i32))
    }

    /// Whether the chest with this save bit ([`crate::world::chest_bits`])
    /// has been opened. Host API 1.17.
    pub fn chest_opened(bit: u16) -> Option<bool> {
        read(crate::sys::chest_opened(i32::from(bit))).map(|n| n != 0)
    }

    /// Marks a chest opened or not in the save. A chest standing in the
    /// room keeps its look until the room is entered again. Host API 1.17.
    pub fn set_chest_opened(bit: u16, on: bool) -> Result<(), Error> {
        done(crate::sys::chest_opened_set(i32::from(bit), on as i32))
    }

    /// Whether a puzzle piece is owned: the puzzle (0 to 9) and the piece
    /// in it. Host API 1.17.
    pub fn puzzle_piece(puzzle: u8, piece: u8) -> Option<bool> {
        read(crate::sys::puzzle_piece(
            i32::from(puzzle),
            i32::from(piece),
        ))
        .map(|n| n != 0)
    }

    /// Gives or takes a puzzle piece, as picking one up gives it: the
    /// Journal's Puzzle page has it. Host API 1.17.
    pub fn set_puzzle_piece(puzzle: u8, piece: u8, on: bool) -> Result<(), Error> {
        done(crate::sys::puzzle_piece_set(
            i32::from(puzzle),
            i32::from(piece),
            on as i32,
        ))
    }

    /// The Moogle workshop ([`synthesis`], host API 1.17).
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub struct Synthesis {
        /// The Moogle's level, 0 to 8.
        pub level: u8,
        pub exp: u32,
        /// Results the list knows, and results made at least once.
        pub known: u32,
        pub made: u32,
    }

    /// The workshop's numbers. None off the field. Read-only.
    pub fn synthesis() -> Option<Synthesis> {
        let mut v = [0i32; 4];
        // SAFETY: four writable i32.
        let n = unsafe { crate::sys::synthesis_state(v.as_mut_ptr(), 4) };
        (n == 4).then_some(Synthesis {
            level: v[0] as u8,
            exp: v[1] as u32,
            known: v[2] as u32,
            made: v[3] as u32,
        })
    }

    /// How many of a material (its item number) the Moogle holds: what
    /// was handed over at a workshop, apart from the stock Sora carries.
    /// None for an item that is no material. Host API 1.17.
    pub fn synthesis_stock(item: u16) -> Option<u16> {
        read(crate::sys::synthesis_stock(i32::from(item))).map(|n| n as u16)
    }

    /// Sets what the Moogle holds of a material (0 to 999). Host API 1.17.
    pub fn set_synthesis_stock(item: u16, count: u16) -> Result<(), Error> {
        done(crate::sys::synthesis_stock_set(
            i32::from(item),
            i32::from(count),
        ))
    }

    /// A shop sells `item` too (after its own goods), while the mod is on;
    /// the shop screen prices it as the game's item table does (an item
    /// the game never sells is free). Host API 1.17.
    pub fn shop_add(shop: i16, item: u16) -> Result<(), Error> {
        done(crate::sys::shop_stock(i32::from(shop), i32::from(item), 1))
    }

    /// A shop does not sell `item` while the mod is on. Host API 1.17.
    pub fn shop_remove(shop: i16, item: u16) -> Result<(), Error> {
        done(crate::sys::shop_stock(i32::from(shop), i32::from(item), 2))
    }

    /// Lets go of this mod's change for `item` in a shop. Host API 1.17.
    pub fn shop_reset(shop: i16, item: u16) -> Result<(), Error> {
        done(crate::sys::shop_stock(i32::from(shop), i32::from(item), 0))
    }

    /// EXP for Sora, as an enemy's gives it: the levels it brings come
    /// with their stats, their abilities and the level-up panel. Host API
    /// 1.17.
    pub fn add_exp(exp: u32) -> Result<(), Error> {
        done(crate::sys::player_exp_add(exp.min(i32::MAX as u32) as i32))
    }

    /// Raises a Drive form (1 Valor, 2 Wisdom, 3 Limit, 4 Master, 5 Final)
    /// to `level` by giving it the EXP that takes, so each level brings
    /// what the game gives with it (the form's growth, Sora's ability,
    /// the panel). Levels only go up, and no higher than the game's cap (2
    /// and one more for each form owned). Host API 1.17.
    pub fn set_form_level(form: u8, level: u8) -> Result<(), Error> {
        done(crate::sys::form_level_set(
            i32::from(form),
            i32::from(level),
        ))
    }

    /// Raises the summons' level in the same way (it stops at the game's
    /// cap for the charms owned). Host API 1.17.
    pub fn set_summon_level(level: u8) -> Result<(), Error> {
        done(crate::sys::summon_level_set(i32::from(level)))
    }

    /// A story flag (the game's flag number); None without an area.
    pub fn story_flag(flag: u32) -> Option<bool> {
        match crate::sys::story_flag(flag as i32) {
            n if n < 0 => None,
            n => Some(n != 0),
        }
    }
    /// Sets (its script runs, as when the game sets it) or clears a story
    /// flag. Changing the story can leave a world in a state the game never
    /// reaches by itself: change only flags you know.
    pub fn set_story_flag(flag: u32, on: bool) -> Result<(), Error> {
        done(crate::sys::story_flag_set(flag as i32, on as i32))
    }
}

/// The party beside Sora and who stands in the field (permission `party`,
/// host API 1.4). The reads are the field's (None off it); the changes
/// apply on the field's next tick.
pub mod party {
    use crate::{Error, Vec3};

    /// The most members beside Sora: the game's two and one more.
    pub const MAX: usize = 3;
    /// The row's empty member type.
    pub const NO_MEMBER: u8 = 0x12;

    /// Member types, as the world's row and `place` name them.
    pub mod kind {
        pub const DONALD: u8 = 1;
        pub const GOOFY: u8 = 2;
        /// The world's guest (Mulan, Beast, Auron, Jack, ...).
        pub const GUEST: u8 = 3;
    }

    /// One member of the party.
    #[derive(Clone, Copy, Debug, PartialEq)]
    pub struct Member {
        /// The character id (2 Donald, 3 Goofy, a guest's own).
        pub character: u8,
        /// Its body's object.
        pub object: u16,
        pub hp: i32,
        pub max_hp: i32,
        pub mp: i32,
        pub max_mp: i32,
        /// Out of the field: sent out (`out`) or left out by the row.
        pub out: bool,
        /// Held out of the field for now by a Drive form, a summon, a limit
        /// or an event.
        pub held: bool,
        /// A change asked of it (a load, a fade) has not ended.
        pub busy: bool,
        pub down: bool,
        pub position: Vec3,
        pub yaw: f32,
    }

    /// The game's member type of a character (2 Donald, 3 Goofy, any
    /// other a guest).
    pub fn kind_of(character: u8) -> u8 {
        match character {
            2 => kind::DONALD,
            3 => kind::GOOFY,
            _ => kind::GUEST,
        }
    }

    /// With `true` the mod decides who stands in the field: the game stops
    /// putting members in and out by the world's row, and its Party list
    /// and Auto Change send `PartyCommand` and `PartyAutoChange` events in
    /// place of a swap. With `false` the game takes over again at once
    /// (members past two leave). Holds until changed.
    pub fn manage(on: bool) {
        crate::sys::party_manage(on as i32)
    }

    /// The members beside Sora, in the party's order (the HP gauges'
    /// order); None off the field.
    pub fn members() -> Option<Vec<Member>> {
        let n = crate::sys::party_count();
        if n < 0 {
            return None;
        }
        let mut out = Vec::with_capacity(n as usize);
        for i in 0..n {
            let mut b = [0u8; 44];
            // SAFETY: 44 writable bytes.
            if unsafe { crate::sys::party_member(i, b.as_mut_ptr()) } != 1 {
                return None;
            }
            let int = |k: usize| i32::from_le_bytes([b[k], b[k + 1], b[k + 2], b[k + 3]]);
            let f = |k: usize| f32::from_le_bytes([b[k], b[k + 1], b[k + 2], b[k + 3]]);
            let flags = int(24);
            out.push(Member {
                character: int(0) as u8,
                object: int(4) as u16,
                hp: int(8),
                max_hp: int(12),
                mp: int(16),
                max_mp: int(20),
                out: flags & 1 != 0,
                held: flags & 2 != 0,
                busy: flags & 4 != 0,
                down: flags & 8 != 0,
                position: [f(28), f(32), f(36)],
                yaw: f(40),
            });
        }
        Some(out)
    }

    /// The world's party row: Sora's slot, the two in the field and the
    /// reserve, each a member type (`kind`, `NO_MEMBER`) with bit 7 set
    /// when the story locks it; and whether the save holds the row (else
    /// it is the room's own). None off the field.
    pub fn row() -> Option<([u8; 4], bool)> {
        let mut r = [0i32; 4];
        // SAFETY: four writable i32.
        let set = unsafe { crate::sys::party_row(r.as_mut_ptr()) };
        (set >= 0).then(|| (r.map(|v| v as u8), set == 1))
    }

    /// The place's object of member type `kind` (None: the place has none).
    pub fn place(kind: u8) -> Option<u16> {
        let o = crate::sys::party_place(i32::from(kind));
        (o > 0).then_some(o as u16)
    }

    /// The place's own party objects (the area's friends list).
    pub fn place_friends() -> Vec<u16> {
        let mut b = [0i32; 16];
        // SAFETY: 16 writable i32.
        let n = unsafe { crate::sys::party_place_friends(b.as_mut_ptr(), 16) };
        b[..n.clamp(0, 16) as usize]
            .iter()
            .map(|&o| o as u16)
            .collect()
    }

    /// The character of one of the place's party objects.
    pub fn object_character(object: u16) -> Option<u8> {
        let c = crate::sys::party_object_character(i32::from(object));
        (c >= 0).then_some(c as u8)
    }

    fn done(r: i32) -> Result<(), Error> {
        if r < 0 {
            Err(Error::of(r as i64))
        } else {
            Ok(())
        }
    }

    /// The place's party object `object` joins as a member of its own: it
    /// loads for a moment, then stands near Sora with its own AI, gauge and
    /// voices (`PartyJoined` says when). `Limit` past `MAX` members.
    pub fn join(object: u16) -> Result<(), Error> {
        done(crate::sys::party_join(i32::from(object)))
    }

    /// The member leaves the party; its record stays in the save.
    pub fn remove(character: u8) -> Result<(), Error> {
        done(crate::sys::party_remove(i32::from(character)))
    }

    /// The member leaves the field, fading out (`true`), or comes back
    /// beside Sora (`false`; one that was down stands with a quarter of
    /// its HP).
    pub fn out(character: u8, out: bool) -> Result<(), Error> {
        done(crate::sys::party_out(i32::from(character), out as i32))
    }

    /// Sora calls the member by name: his call motion and line.
    pub fn call(character: u8) -> Result<(), Error> {
        done(crate::sys::party_call(i32::from(character)))
    }

    /// The numbers a member fights with ([`stats`]).
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub struct MemberStats {
        pub strength: i32,
        pub magic: i32,
        pub defense: i32,
    }

    /// The Strength, Magic and Defense of the member at `index` of
    /// [`members`] (host API 1.14); its HP and MP are in [`Member`]. None
    /// off the field or past the party.
    pub fn stats(index: usize) -> Option<MemberStats> {
        let mut v = [0i32; 3];
        // SAFETY: three writable i32.
        let r = unsafe { crate::sys::party_stats(index as i32, v.as_mut_ptr()) };
        (r == 1).then_some(MemberStats {
            strength: v[0],
            magic: v[1],
            defense: v[2],
        })
    }

    /// Sets a member's HP, from 1 to its most (host API 1.14). A member
    /// that is down stays down (its own timer brings it back), and this
    /// cannot knock one down.
    pub fn set_hp(character: u8, hp: i32) -> Result<(), Error> {
        done(crate::sys::party_set_hp(i32::from(character), hp))
    }

    /// Sets a member's MP, from 0 to its most (host API 1.14).
    pub fn set_mp(character: u8, mp: i32) -> Result<(), Error> {
        done(crate::sys::party_set_mp(i32::from(character), mp))
    }
}

/// Other games on the player's own network: UDP packets to and from
/// addresses of the LAN only (private ranges, link-local, loopback,
/// broadcast), and from host API 1.21's game of a VPN this PC is on
/// ([`net::vpn_ip`]). Needs the `net` permission; the Mods screen says so.
/// Host API 1.6.
pub mod net {
    use crate::Error;

    /// The largest packet.
    pub const PACKET: usize = 8192;
    /// Packets a mod may send in one tick.
    pub const SENDS_PER_TICK: u32 = 64;

    /// An IPv4 address and port.
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
    pub struct Addr {
        pub ip: [u8; 4],
        pub port: u16,
    }

    impl Addr {
        /// Everyone on the network (255.255.255.255) at `port`.
        pub const fn broadcast(port: u16) -> Addr {
            Addr { ip: [255; 4], port }
        }
        fn bytes(self) -> [u8; 6] {
            let p = self.port.to_le_bytes();
            [self.ip[0], self.ip[1], self.ip[2], self.ip[3], p[0], p[1]]
        }
        /// `a.b.c.d` or `a.b.c.d:port` (`port` when none is written).
        pub fn parse(text: &str, port: u16) -> Option<Addr> {
            let (ip, port) = match text.trim().split_once(':') {
                Some((ip, p)) => (ip, p.parse().ok()?),
                None => (text.trim(), port),
            };
            let mut o = [0u8; 4];
            let mut parts = ip.split('.');
            for b in &mut o {
                *b = parts.next()?.parse().ok()?;
            }
            parts.next().is_none().then_some(Addr { ip: o, port })
        }
    }

    impl core::fmt::Display for Addr {
        fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
            let [a, b, c, d] = self.ip;
            write!(f, "{a}.{b}.{c}.{d}:{}", self.port)
        }
    }

    /// A UDP socket: every interface, broadcast allowed, never blocking.
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub struct Socket(i32);

    impl Socket {
        /// Opens one on `port` (0: any free port). A mod holds four at most.
        pub fn open(port: u16) -> Result<Socket, Error> {
            let h = crate::sys::net_open(i32::from(port));
            if h < 0 {
                Err(Error::of(h as i64))
            } else {
                Ok(Socket(h))
            }
        }
        /// The port it is on.
        pub fn port(self) -> u16 {
            crate::sys::net_port(self.0).max(0) as u16
        }
        /// Sends `data` (at most [`PACKET`] bytes) to `to`, which must be
        /// on the LAN, or on a VPN this PC is on.
        pub fn send(self, to: Addr, data: &[u8]) -> Result<(), Error> {
            let a = to.bytes();
            // SAFETY: six address bytes and `data` are readable.
            let r = unsafe {
                crate::sys::net_send(self.0, a.as_ptr(), data.as_ptr(), data.len() as i32)
            };
            if r < 0 {
                Err(Error::of(r as i64))
            } else {
                Ok(())
            }
        }
        /// The next packet that came: its length in `out` (cut to fit) and
        /// sender; None when none waits.
        pub fn recv(self, out: &mut [u8]) -> Option<(usize, Addr)> {
            let mut a = [0u8; 6];
            // SAFETY: `out` and six address bytes are writable.
            let r = unsafe {
                crate::sys::net_recv(self.0, out.as_mut_ptr(), out.len() as i32, a.as_mut_ptr())
            };
            (r > 0).then(|| {
                (
                    r as usize,
                    Addr {
                        ip: [a[0], a[1], a[2], a[3]],
                        port: u16::from_le_bytes([a[4], a[5]]),
                    },
                )
            })
        }
        pub fn close(self) {
            crate::sys::net_close(self.0)
        }
    }

    /// This PC's address on its network, when it has one.
    pub fn local_ip() -> Option<[u8; 4]> {
        let mut o = [0u8; 4];
        // SAFETY: four bytes are writable.
        (unsafe { crate::sys::net_local_ip(o.as_mut_ptr()) } == 0).then_some(o)
    }

    /// This PC's address on a VPN whose range is not a private one
    /// (Hamachi's 25.x, Radmin VPN's 26.x, Tailscale's 100.64.0.0/10), when
    /// it is on one: what a friend on that VPN types. (A VPN with private
    /// addresses is a network as any other.) Host API 1.21.
    pub fn vpn_ip() -> Option<[u8; 4]> {
        let mut o = [0u8; 4];
        // SAFETY: four bytes are writable.
        (unsafe { crate::sys::net_vpn_ip(o.as_mut_ptr()) } == 0).then_some(o)
    }
}

/// The player's Steam: whether it is on, and the name there. Needs the
/// `online` permission. Host API 1.22.
pub mod online {
    /// The player's Steam, as it was when the game started: one opened or
    /// closed later is seen at the next start.
    #[derive(Clone, Debug, PartialEq, Eq)]
    pub enum Steam {
        /// This build of the game was made without it.
        NotBuilt,
        /// The game started without it: Steam was closed, or nobody is
        /// signed in.
        Off,
        /// It was on; the player's name there.
        On(String),
    }

    pub fn steam() -> Steam {
        match crate::sys::steam_state() {
            1 => {
                // (Steam's names have 128 bytes at most.)
                let mut b = [0u8; 128];
                // SAFETY: a writable buffer of its length.
                let n = unsafe { crate::sys::steam_name(b.as_mut_ptr(), b.len() as i32) };
                let n = (n.max(0) as usize).min(b.len());
                Steam::On(String::from_utf8_lossy(&b[..n]).into_owned())
            }
            0 => Steam::Off,
            _ => Steam::NotBuilt,
        }
    }
}

/// The game as a whole, for a mod that plays with others: starting from
/// the title, going where another player went, the debug menu. Needs the
/// `session` permission. Host API 1.6.
pub mod session {
    use crate::Error;

    fn done(r: i32) -> Result<(), Error> {
        if r < 0 {
            Err(Error::of(r as i64))
        } else {
            Ok(())
        }
    }

    /// Starts one of the game's missions in this room, by its file's name
    /// (`"TT07_MS101"`), as the room's own setup would: its script, its
    /// counts, timer and gauges, its objective on the information bar.
    /// Only while the room runs no mission (see [`crate::world::mission`]).
    /// [`crate::events::Event::Mission`] tells the start, or that the game
    /// has no such mission. A mission is written for its own room and its
    /// enemies: in another room its script finds none of them. Host API
    /// 1.17.
    pub fn mission_start(name: &str) -> Result<(), Error> {
        // SAFETY: `name` is a live str for the call.
        done(unsafe { crate::sys::mission_start(name.as_ptr(), name.len() as i32) })
    }

    /// Drops the mission this mod started, as a room change drops a
    /// room's: its script stops and its widgets go. What the script
    /// changed in the room stays. False when no mod's mission runs. Host
    /// API 1.17.
    pub fn mission_stop() -> bool {
        crate::sys::mission_stop() == 0
    }

    /// While the mod holds the title (its title row's menu): the title
    /// leaves as the sandbox's Continue does, to the world map.
    pub fn title_continue() -> Result<(), Error> {
        done(crate::sys::title_continue())
    }

    /// Goes to field area `area` of world `world` at `entrance` (the
    /// numbers the save and `world::area()` use): a room of the same world
    /// as a warp, another world as its door, from the world map as a
    /// landing. Taken when the field or map can go (no menu, no area
    /// change under way); the last ask wins.
    pub fn travel(world: u8, area: u8, entrance: u8) -> Result<(), Error> {
        done(crate::sys::travel(
            i32::from(world),
            i32::from(area),
            i32::from(entrance),
        ))
    }

    /// [`travel`], entering the room by its map, battle and event programs:
    /// the ones another player's room runs ([`programs`]), or a boss fight's.
    /// A program of -1 is the story's own. Host API 1.21.
    pub fn travel_program(
        world: u8,
        area: u8,
        entrance: u8,
        programs: [i16; 3],
    ) -> Result<(), Error> {
        let [map, btl, evt] = programs.map(i32::from);
        done(crate::sys::travel_program(
            i32::from(world),
            i32::from(area),
            i32::from(entrance),
            map,
            btl,
            evt,
        ))
    }

    /// The map, battle and event programs the field's room runs; `None` off
    /// the field. Host API 1.21.
    pub fn programs() -> Option<[i16; 3]> {
        let mut o = [0i32; 3];
        // SAFETY: three i32 are writable.
        (unsafe { crate::sys::area_programs(o.as_mut_ptr()) } == 0).then(|| o.map(|p| p as i16))
    }

    /// Takes back a travel the game has not begun: one is kept while a menu is
    /// open or another area change runs. Host API 1.21.
    pub fn travel_cancel() {
        crate::sys::travel_cancel();
    }

    /// Whether the field plays the game's story: what a mission's end does
    /// then counts for the player's save. False in the sandbox. Host API 1.21.
    pub fn story_on() -> bool {
        crate::sys::story_on() == 1
    }

    /// From a field to the world map, as a world point's World Map.
    pub fn travel_world_map() -> Result<(), Error> {
        done(crate::sys::travel_world_map())
    }

    /// Whether F3 opens the debug menu (an open one shuts). Back to
    /// allowed when the mod stops.
    pub fn allow_debug_menu(on: bool) {
        crate::sys::debug_menu_allow(i32::from(on))
    }

    /// The entrance the field came in by (None off the field). Host API
    /// 1.7.
    pub fn entrance() -> Option<u8> {
        place().map(|(_, _, e)| e)
    }

    /// The field's world, area and the entrance it came in by, read
    /// together (1.7); `None` off the field.
    pub fn place() -> Option<(u8, u8, u8)> {
        let n = crate::sys::area_entrance();
        (n >= 0).then_some(((n >> 16) as u8, (n >> 8) as u8, n as u8))
    }
}

/// The game's talk window with the mod's own text (host API 1.15,
/// permission `control`). A window holds the field as a talk with a person
/// does: Sora stands, the player reads with Confirm, and a choice's rows
/// are picked with Up, Down and Confirm. A mod has one window at a time; it
/// shows when the field is free (no menu, no event, no other talk), and
/// [`crate::events::Event::TalkClosed`] says how it ended.
///
/// In the text a line feed (`\n`) starts a new line and a form feed
/// (`\x0c`) a new page. Characters the game's font has not got are shown
/// as spaces. Only in a room that has the talk window's pictures (a room
/// of a world, not the test arena): elsewhere [`Error::Unavailable`].
pub mod talk {
    use crate::Error;

    fn done(r: i32) -> Result<u32, Error> {
        if r < 0 {
            Err(Error::of(r as i64))
        } else {
            Ok(r as u32)
        }
    }

    /// A window with `text` (at most 1024 bytes). Gives the window's
    /// number; [`Error::Limit`] while another of the mod's waits or shows.
    pub fn show(text: &str) -> Result<u32, Error> {
        // SAFETY: the pointer and length are the text's.
        done(unsafe { crate::sys::talk_show(text.as_ptr(), text.len() as i32) })
    }

    /// A window with `text` and a choice of `rows` (1 to 4, each at most
    /// 64 bytes, no line feeds) under it.
    pub fn choice(text: &str, rows: &[&str]) -> Result<u32, Error> {
        if rows.is_empty() || rows.iter().any(|r| r.is_empty() || r.contains('\n')) {
            return Err(Error::Argument);
        }
        let all = rows.join("\n");
        // SAFETY: the pointers and lengths are the texts'.
        done(unsafe {
            crate::sys::talk_choice(
                text.as_ptr(),
                text.len() as i32,
                all.as_ptr(),
                all.len() as i32,
            )
        })
    }

    /// Closes the mod's window, waiting or open: its `TalkClosed` says
    /// `Dropped`. False when it has none.
    pub fn close() -> bool {
        crate::sys::talk_close() == 0
    }
}

/// Triangle prompts at places of the mod's own (host API 1.15, permission
/// `control`): the reaction command shows the label while Sora stands in
/// the prompt's shape, with its marker over the place, and taking it sends
/// [`crate::events::Event::PromptTaken`]. A prompt stays until it is
/// cleared, in the room it was set in (the game drops it when the room
/// changes). At most 16. The game offers no reaction command in a room's
/// first seconds or while a menu, an event or a talk holds the field.
pub mod prompt {
    use crate::{Error, Vec3};

    /// A prompt of `key` (the mod's own number for it; setting a key again
    /// moves or renames it) with `label` (at most 40 bytes), in a sphere of
    /// `radius` around `centre`.
    pub fn set(key: u32, label: &str, centre: Vec3, radius: f32) -> Result<(), Error> {
        set_tall(key, label, centre, radius, 0.)
    }

    /// [`set`] with a shape taller or flatter than it is wide: `radius`
    /// across and `height` up and down from `centre` (`height` 0 is the
    /// sphere).
    pub fn set_tall(
        key: u32,
        label: &str,
        centre: Vec3,
        radius: f32,
        height: f32,
    ) -> Result<(), Error> {
        // SAFETY: the pointer and length are the label's.
        let r = unsafe {
            crate::sys::prompt_set(
                key as i32,
                label.as_ptr(),
                label.len() as i32,
                centre[0],
                centre[1],
                centre[2],
                radius,
                height,
            )
        };
        if r < 0 {
            Err(Error::of(r as i64))
        } else {
            Ok(())
        }
    }

    /// Takes the prompt of `key` away. False when there was none.
    pub fn clear(key: u32) -> bool {
        crate::sys::prompt_clear(key as i32) == 0
    }
}

/// The mod's own data kept with the player's save (host API 1.15,
/// permission `cache`): up to 64 KiB of bytes that belong to the game in
/// progress. Saving the game writes them with the save, loading a save
/// brings that save's back ([`crate::events::Event::SaveLoaded`]) and a new
/// game starts with none ([`crate::events::Event::NewGame`]). A save made
/// while the mod is off keeps what the mod stored before. The game's own
/// save file is not changed: the bytes live beside it.
pub mod save_data {
    use crate::Error;

    /// The most bytes a mod may keep.
    pub const LIMIT: usize = 64 << 10;

    /// How many bytes the mod keeps now (0: none).
    pub fn size() -> usize {
        crate::sys::save_data_size().max(0) as usize
    }

    /// All of the mod's bytes (empty: none).
    pub fn read() -> Vec<u8> {
        let mut out = vec![0u8; size()];
        // SAFETY: `out` holds that many writable bytes.
        let n = unsafe { crate::sys::save_data_read(0, out.as_mut_ptr(), out.len() as i32) };
        out.truncate(n.max(0) as usize);
        out
    }

    /// Replaces the mod's bytes (none: the entry goes).
    /// [`Error::Limit`] past [`LIMIT`].
    pub fn write(bytes: &[u8]) -> Result<(), Error> {
        // SAFETY: the pointer and length are the bytes'.
        let r = unsafe { crate::sys::save_data_write(bytes.as_ptr(), bytes.len() as i32) };
        if r < 0 {
            Err(Error::of(r as i64))
        } else {
            Ok(())
        }
    }
}

/// Cutscenes played from code (host API 1.15, permission `session`). A
/// scene takes the room away: the game keeps Sora's place, plays the scene
/// on its own screen ([`crate::Screen`] is `Cutscene` meanwhile) and gives
/// the room back when it ends, Sora where he stood; the room starts again
/// as it does after one of the game's own scenes (its enemies are new).
/// [`crate::events::Event::Cutscene`] tells every mod when one begins and
/// ends. Asked while the field is free (no menu, no event, no talk).
pub mod cutscene {
    use crate::Error;

    fn done(r: i32) -> Result<u32, Error> {
        if r < 0 {
            Err(Error::of(r as i64))
        } else {
            Ok(r as u32)
        }
    }

    /// One of the game's own scenes: the world and area its room belongs
    /// to (the numbers `world::area()` gives) and the event's name there,
    /// one to four letters and digits (`"206"`, `"261a"`). Gives the ask's
    /// number; a scene the game has not got comes back as
    /// `Cutscene { state: Refused, .. }`, and the game's log then lists the
    /// events that room has.
    pub fn play(world: u8, area: u8, event: &str) -> Result<u32, Error> {
        // SAFETY: the pointer and length are the name's.
        done(unsafe {
            crate::sys::cutscene_play(
                i32::from(world),
                i32::from(area),
                event.as_ptr(),
                event.len() as i32,
            )
        })
    }

    /// One of the mod's own made scenes (`create/cutscenes/<name>.json`
    /// in the mod's files), by its file's name without `.json` (letters,
    /// digits, `_` and `-`).
    pub fn play_made(name: &str) -> Result<u32, Error> {
        // SAFETY: the pointer and length are the name's.
        done(unsafe { crate::sys::cutscene_play_made(name.as_ptr(), name.len() as i32) })
    }
}

/// Other players' Soras in the room and their Gummi ships on the world map
/// (host API 1.7, permission `players`). The game gives this Sora's state as
/// bytes ([`players::state`]); the mod sends them to the other games, whose
/// mods hand them to [`players::show`], and each game shows the others as
/// Soras of the room: their own motions, Keyblades and Drive forms. In a
/// duel ([`crate::duel`]) they are targets for the lock-on; outside one
/// they are not. Slots 1 to 3 (0 is this game's own Sora).
pub mod players {
    use crate::{Error, Vec3};

    /// The most bytes a state has.
    pub const STATE_BYTES: usize = 2048;
    /// The most bytes of a room's enemies.
    pub const ENEMY_BYTES: usize = 7168;

    fn done(r: i32) -> Result<(), Error> {
        if r < 0 {
            Err(Error::of(r as i64))
        } else {
            Ok(())
        }
    }

    /// The version of the bytes this game gives and takes for other
    /// players: [`state`], the room's enemies and a duel's hits (host API
    /// 1.14). Two games can exchange them only when this number is the
    /// same in both: send it in your first packet and refuse (or warn) on
    /// a difference, since a game given another version's bytes shows
    /// nothing for them. It changes only when a newer game changes those
    /// bytes. None on a game that does not say.
    pub fn version() -> Option<u32> {
        let v = crate::sys::players_version();
        (v > 0).then_some(v as u32)
    }

    /// This game's Sora this tick, to send (None off the field).
    pub fn state() -> Option<Vec<u8>> {
        let mut buf = vec![0u8; STATE_BYTES];
        // SAFETY: `buf` holds `STATE_BYTES` writable bytes.
        let n = unsafe { crate::sys::player_state(buf.as_mut_ptr(), STATE_BYTES as i32) };
        let n = usize::try_from(n).ok()?;
        buf.truncate(n);
        Some(buf)
    }

    /// Another player's Sora as their game sent it, stamped with their
    /// game's tick: he comes into the room (if not there) and is shown a
    /// few ticks behind, gliding between the states.
    pub fn show(slot: u8, tick: u32, state: &[u8]) -> Result<(), Error> {
        // SAFETY: `state` is a live slice of `state.len()` bytes.
        done(unsafe {
            crate::sys::other_show(
                i32::from(slot),
                tick as i32,
                state.as_ptr(),
                state.len() as i32,
            )
        })
    }

    /// That player's Sora leaves the room.
    pub fn hide(slot: u8) {
        let _ = crate::sys::other_hide(i32::from(slot));
    }

    /// Host API 1.10: that player's Sora (and the body his seat wears) is
    /// drawn in this pose until [`clear_pose`]: every bone, each in his
    /// root's space, as [`crate::player::bones`] gives this game's. The
    /// game blends into it and back out. `hide_weapon`: his Keyblades are
    /// not drawn meanwhile.
    pub fn pose(slot: u8, bones: &[crate::Mat4], hide_weapon: bool) -> Result<(), Error> {
        // SAFETY: bones.len() * 16 readable floats.
        done(unsafe {
            crate::sys::other_pose(
                i32::from(slot),
                bones.as_ptr() as *const f32,
                bones.len() as i32,
                i32::from(hide_weapon),
            )
        })
    }

    /// That player's motion is drawn again.
    pub fn clear_pose(slot: u8) {
        // SAFETY: count 0 reads nothing.
        let _ = unsafe { crate::sys::other_pose(i32::from(slot), std::ptr::null(), 0, 0) };
    }

    /// Where another player is shown.
    #[derive(Clone, Copy, Debug, PartialEq)]
    pub struct Shown {
        pub position: Vec3,
        pub yaw: f32,
        /// The height of the top of him (for a name over his head).
        pub top: f32,
        /// His place on the screen in the HUD's canvas, when in front of
        /// the camera.
        pub screen: Option<(f32, f32)>,
    }

    /// Whether the game draws another player's body and Keyblade (host
    /// API 1.20). With `false` he is still in the room as before (his
    /// place, his blows, his gauge, [`at`]), but nothing of him is drawn:
    /// draw the character the mod wants there itself, every tick, with
    /// [`crate::model`] (one of the game's models by name, or a model of
    /// the mod's own) at [`at`]'s place and facing, in the motion the mod
    /// picks. It holds for that slot until changed.
    pub fn body(slot: u8, shown: bool) -> Result<(), Error> {
        done(crate::sys::other_body(i32::from(slot), i32::from(shown)))
    }

    /// Whether a fallen Sora waits where he lies (host API 1.21): with
    /// `true` there is no game over while he lies, as when another player
    /// stands in the room. A mod says it while the party's last standing
    /// player is in another room and the fallen one will be taken there.
    /// It holds until changed (or the mods stop).
    pub fn set_fall_waits(on: bool) -> Result<(), Error> {
        done(crate::sys::players_fall_waits(i32::from(on)))
    }

    /// Where the field shows another player's Sora, or the world map his
    /// ship (None: not shown).
    pub fn at(slot: u8) -> Option<Shown> {
        let mut out = [0f32; 7];
        // SAFETY: `out` holds 7 writable floats.
        let r = unsafe { crate::sys::other_at(i32::from(slot), out.as_mut_ptr()) };
        (r >= 0).then(|| Shown {
            position: [out[0], out[1], out[2]],
            yaw: out[3],
            top: out[4],
            screen: (r == 1).then_some((out[5], out[6])),
        })
    }

    /// Where the field's party gauge showing another player stands (his HP
    /// and MP on a gauge where Donald's and Goofy's were): x and y of the
    /// ring's centre on the HUD canvas, and its radius. None while no gauge
    /// shows him.
    pub fn gauge(slot: u8) -> Option<(f32, f32, f32)> {
        let mut out = [0f32; 3];
        // SAFETY: `out` holds 3 writable floats.
        let r = unsafe { crate::sys::other_gauge(i32::from(slot), out.as_mut_ptr()) };
        (r >= 0).then_some((out[0], out[1], out[2]))
    }

    /// This game's Gummi ship on the world map: position and yaw (None off
    /// the map).
    pub fn ship() -> Option<(Vec3, f32)> {
        let mut out = [0f32; 4];
        // SAFETY: `out` holds 4 writable floats.
        let r = unsafe { crate::sys::ship_state(out.as_mut_ptr()) };
        (r >= 0).then_some(([out[0], out[1], out[2]], out[3]))
    }

    /// Another player's ship on the world map, stamped with their game's
    /// tick.
    pub fn show_ship(slot: u8, tick: u32, position: Vec3, yaw: f32) -> Result<(), Error> {
        let at = [position[0], position[1], position[2], yaw];
        // SAFETY: `at` holds 4 floats.
        done(unsafe { crate::sys::other_ship(i32::from(slot), tick as i32, at.as_ptr()) })
    }

    /// That player's ship leaves the world map.
    pub fn hide_ship(slot: u8) {
        let _ = crate::sys::other_ship_hide(i32::from(slot));
    }

    /// This game's room's enemies this tick, to send to the other games
    /// (None off the field, or while it shows another game's): parts one
    /// after another, each its length in two bytes first. Each part is of
    /// use alone, so send them in packets that hold whole ones.
    pub fn enemies() -> Option<Vec<u8>> {
        let mut buf = vec![0u8; ENEMY_BYTES];
        // SAFETY: `buf` holds `ENEMY_BYTES` writable bytes.
        let n = unsafe { crate::sys::enemies_state(buf.as_mut_ptr(), ENEMY_BYTES as i32) };
        let n = usize::try_from(n).ok()?;
        buf.truncate(n);
        Some(buf)
    }

    /// Another game's enemies as it sent them (`enemies`, or some whole parts
    /// of it), stamped with its tick, late ones too: this game places none of its own and shows those, where that
    /// game has them, while they keep coming (in the same room; none in
    /// another). `me` is the slot that game shows this game's Sora in: its
    /// enemies' attacks on him come with them, and this game tests them on
    /// him; what he lands on them goes back in his [`state`]. Send both every
    /// tick, as each waits for the next one.
    pub fn show_enemies(me: u8, tick: u32, bytes: &[u8]) -> Result<(), Error> {
        // SAFETY: `bytes` is a live slice of `bytes.len()` bytes.
        done(unsafe {
            crate::sys::enemies_show(
                i32::from(me),
                tick as i32,
                bytes.as_ptr(),
                bytes.len() as i32,
            )
        })
    }

    /// This game runs its own enemies again.
    pub fn hide_enemies() {
        let _ = crate::sys::enemies_hide();
    }

    /// This game's seat in the party (0 the host), or None out of one: the
    /// game draws each seat's Sora in that seat's colours (the host's as
    /// the game draws him; green, purple and orange clothes for seats 1 to
    /// 3).
    pub fn set_seat(seat: Option<u8>) -> Result<(), Error> {
        done(crate::sys::players_seat(seat.map_or(-1, i32::from)))
    }

    /// A seat's HUD face as the game draws it, for the mod's own screens.
    pub struct Face {
        pub width: u32,
        pub height: u32,
        /// Laid out as Sora's face sheet (his three faces in their places);
        /// else one picture of the whole face.
        pub sheet: bool,
        /// Straight RGBA, `width` by `height`.
        pub rgba: Vec<u8>,
    }

    /// Seat `seat`'s HUD face, once the game has read the party's faces
    /// (in a party, on the field); None before, or for a seat it has none
    /// for (Sora's: the install's own).
    pub fn face(seat: u8) -> Option<Face> {
        // The largest face: 2048 x 1024.
        const MOST: usize = 6 + 2048 * 1024 * 4;
        let mut buf = vec![0u8; MOST];
        // SAFETY: `buf` holds `MOST` writable bytes.
        let n = unsafe { crate::sys::players_face(i32::from(seat), buf.as_mut_ptr(), MOST as i32) };
        let n = usize::try_from(n).ok().filter(|&n| n >= 6)?;
        let width = u32::from(u16::from_le_bytes([buf[0], buf[1]]));
        let height = u32::from(u16::from_le_bytes([buf[2], buf[3]]));
        let rgba = buf.get(6..n)?.to_vec();
        (rgba.len() == (width * height * 4) as usize).then_some(Face {
            width,
            height,
            sheet: buf[4] == 0,
            rgba,
        })
    }
}

/// Host API 1.9: this game's Sora fights the other players' Soras the game
/// shows (`players`), with Kingdom Hearts: Connected's duel rules. Turn a
/// duel on with [`duel::start`] against the other players' slots; each
/// tick send [`duel::hits`] for each of them to that player's game, and
/// hand what their games send to [`duel::take`]. Each game finds the blows
/// its own Sora lands and the struck player's game takes them on its own
/// Sora, with its own defence, HP and reactions. While a duel is on, no
/// knock-out ends the game (the Sora lies down until [`duel::refill`]),
/// doors do not take him away and nothing pauses the field.
pub mod duel {
    use crate::Error;

    fn done(r: i32) -> Result<(), Error> {
        if r < 0 {
            Err(Error::of(r as i64))
        } else {
            Ok(())
        }
    }

    /// The most bytes of one player's hits.
    pub const HIT_BYTES: usize = 2048;

    /// The duel's hit rules (KHC's defaults: attacks ×3, magic ×1.5, no
    /// hit over 40 % of the struck Sora's max HP).
    #[derive(Clone, Copy, Debug, PartialEq)]
    pub struct Rules {
        /// Multipliers on the game's own damage: attacks (Strength) and
        /// magic (spells, Reflect's counter, form magic), 0.5 to 10.
        pub damage: f32,
        pub magic: f32,
        /// No hit takes more than this percent of max HP (1 to 100; 100:
        /// no cap).
        pub hit_cap: u8,
        /// A hit also misses when the struck Sora cannot be hit as his own
        /// game has him now (else what the striker's game saw decides).
        pub defender_wins: bool,
    }

    impl Default for Rules {
        fn default() -> Self {
            Rules {
                damage: 3.,
                magic: 1.5,
                hit_cap: 40,
                defender_wins: false,
            }
        }
    }

    /// What this game's Sora did against one other player since the duel
    /// began.
    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
    pub struct Tally {
        /// Blows this game found landing on them.
        pub landed: u32,
        /// Their blows taken here and the HP they took.
        pub taken: u32,
        pub damage: u32,
    }

    /// Turns the duel on against the other players in `slots` (1 to 3).
    pub fn start(slots: &[u8], rules: Rules) -> Result<(), Error> {
        let mask = slots.iter().fold(0i32, |m, &s| {
            m | 1i32.checked_shl(u32::from(s)).unwrap_or(0)
        });
        if mask == 0 {
            return Err(Error::Argument);
        }
        let hundredths = |k: f32| (k * 100.).round() as i32;
        done(crate::sys::duel_set(
            mask,
            hundredths(rules.damage),
            hundredths(rules.magic),
            i32::from(rules.hit_cap),
            i32::from(rules.defender_wins),
        ))
    }

    /// No duel.
    pub fn stop() {
        let _ = crate::sys::duel_set(0, 0, 0, 0, 0);
    }

    /// The blows this game's Sora landed on the player in `slot` lately,
    /// as bytes for that player's game (the same ones come for a few ticks:
    /// a lost packet is made good, and their game takes each once). None:
    /// none lately.
    pub fn hits(slot: u8) -> Option<Vec<u8>> {
        let mut buf = vec![0u8; HIT_BYTES];
        // SAFETY: `buf` holds `HIT_BYTES` writable bytes.
        let n =
            unsafe { crate::sys::duel_hits(i32::from(slot), buf.as_mut_ptr(), HIT_BYTES as i32) };
        let n = usize::try_from(n).ok().filter(|&n| n > 0)?;
        buf.truncate(n);
        Some(buf)
    }

    /// The bytes of [`hits`] from the game of the player in `slot`: their
    /// blows on this game's Sora.
    pub fn take(slot: u8, bytes: &[u8]) -> Result<(), Error> {
        // SAFETY: `bytes` is valid for `bytes.len()` bytes.
        done(unsafe { crate::sys::duel_take(i32::from(slot), bytes.as_ptr(), bytes.len() as i32) })
    }

    /// What this game's Sora did against the player in `slot`, and whether
    /// a duel is on.
    pub fn tally(slot: u8) -> (Tally, bool) {
        let mut buf = [0u8; 12];
        // SAFETY: `buf` holds 12 writable bytes.
        let on = unsafe { crate::sys::duel_tally(i32::from(slot), buf.as_mut_ptr()) };
        let n = |i: usize| u32::from_le_bytes([buf[i], buf[i + 1], buf[i + 2], buf[i + 3]]);
        (
            Tally {
                landed: n(0),
                taken: n(4),
                damage: n(8),
            },
            on == 1,
        )
    }

    /// This game's Sora back to full for a round: HP, MP and the Drive
    /// gauge, out of any form, standing if he was knocked out.
    pub fn refill() {
        let _ = crate::sys::duel_refill();
    }

    /// (1.11) The field's speed in the duel, `k` of the game's own (0.1 to
    /// 1; KH: Connected's K.O. slow motion is 1/3 for a second). 1: the
    /// game's own again; the duel's end gives it back too.
    pub fn speed(k: f32) -> Result<(), Error> {
        let hundredths = if k >= 1. {
            0
        } else {
            (k * 100.).round() as i32
        };
        done(crate::sys::duel_speed(hundredths))
    }

    /// (1.11) One of the field's system effects at `at` in the duel (0: the
    /// flash an item gives its user, 16: the level-up sparkle).
    pub fn effect(id: u16, at: crate::Vec3) -> Result<(), Error> {
        done(crate::sys::duel_effect(i32::from(id), at[0], at[1], at[2]))
    }
}

/// Everything a mod usually needs: `use kh2mod::prelude::*;`. Every
/// module of the API is here by name (`camera::look_at(..)`,
/// `mesh::Mesh::new(..)`), so a mod rarely needs another `use kh2mod::..`.
pub mod prelude {
    pub use crate::events::{self, Event, Who};
    pub use crate::input::{self, Axis, Binding, Button, Key, action};
    pub use crate::{
        Color, Field, Mat4, Mod, Screen, Vec3, act, assets, attack, cache, camera, clock, control,
        cutscene, deck, duel, effect, enemies, export_mod, hud, log, mesh, model, names, needs,
        net, online, party, player, players, prompt, room, save, save_data, session, settings,
        sound, spawn, talk, text, title, video, world,
    };
}

//! A map recipe's `area` block (Mythril Studio's Area step,
//! docs/creator-kit.md): what a mod adds to a room of the game, made into
//! the changes an OpenKH mod makes to the room's `ard/us/<room>.ard` and the
//! game's tables. [rewrite design: the original has no such tool]
//!
//! ```json
//! "area": {
//!   "room": "tt05",
//!   "things": [
//!     { "kind": "enemy", "object": 566, "at": [0, 0, 300], "turn": 180 },
//!     { "kind": "chest", "object": 1264, "at": [200, 0, 0], "item": 1 },
//!     { "kind": "door", "to": 6, "entrance": 0, "at": [0, 0, -900], "size": [300, 200, 100] }
//!   ],
//!   "boxes": [ { "at": [0, 0, 0], "size": [400, 200, 400], "signal": 16 } ],
//!   "paths": [ { "walker": 1, "points": [[0, 0, 0], [300, 0, 0]] } ],
//!   "party": "W_FRIEND", "music": [52, 53], "battle_level": 10,
//!   "mission": { "id": 0, "name": "" },
//!   "name": { "id": 33297, "text": "My Room" },
//!   "localset": [120],
//!   "sound": { "Reverb": 30, ... }
//! }
//! ```
//!
//! `at` is a place on the Studio's stage: x, up, z (the game's own
//! coordinates are x, -up, -z). `turn` is the way it faces in degrees.
//! What it makes:
//! - one spawn set of its own (BAR type 12, named `set`, `xm00` when not
//!   given) holding every thing but the doors as entities of one point
//!   (spawn type 0: made when the room is entered), the walk paths on that
//!   point, each door a point of type 1 (an exit to `to` of the same world at
//!   `entrance`, its zone the door's box) and each box a point of type 3
//!   (raising `signal` once Sora stands in it), written whole from OpenKH's
//!   spawn script YAML (`spawnpoint`, `data::game_lists`). A door whose `to`
//!   names a room of another world (`"to": "hb04"`) is a point of type 3
//!   with a signal of its own (`JUMP_SIGNAL` and up), and the room's `evt`
//!   script gets that signal's entry with the jump (`AreaSettings`,
//!   `SetJump Type 1`: the place by world, room and entrance). A door whose
//!   `to` is `"world map"` leaves for the world map the same way
//!   (`SetJump Type 4`): the map opens beside the world left;
//! - `Spawn "<set>"` and the area's settings put at the end of every program
//!   of the room's `map` script, and the settings at the end of every program
//!   of its `btl` and `evt` scripts (`Change::AreaAppend`), so they hold
//!   whichever program the story picks: `Party`, `Bgm` (field, battle),
//!   `BattleLevel` and `Mission` (OpenKH's areadatascript commands);
//! - a `trsr` row for each chest (`item` inside; id `treasure`, else 60000
//!   and up), found by the room and the chest's sub index (entity argument 1);
//! - the room's name message in `sys.bar` (`name.id` is the room's own
//!   message, from `place.bin`);
//! - `07localset` rows: each program id of `localset` lands in this room;
//! - the room's `12soundinfo` row (`sound`, the whole row by OpenKH's names:
//!   reverb, ambience and footstep banks).
//!
//! An enemy comes as Sora nears it, as in the game's own rooms: the enemies
//! standing together ([`GROUP_APART`]) are one group point of type 2 (spawn
//! type 2), its zone their places and `near` around them (`"near": 800` on an
//! enemy; [`NEAR`] when not given). `"near": 0` has an enemy stand in the
//! room from the start, on the first point, and so does an enemy that walks
//! a path.
//!
//! The room maker's extras:
//! - the recipe's `layers` (`crate::map`) are shown or hidden as the room is
//!   entered (`VisibilityOn` / `VisibilityOff` of each layer's background
//!   group at the end of the `map` script's programs), and a box with
//!   `"show": ["Bridge"]` or `"hide": ["Bridge"]` shows or hides layers as
//!   Sora walks into it (a point of type 8, its zones' `OnBgGroup` /
//!   `OffBgGroup`);
//! - `"music_file": "music/yard.ogg"` (and `"battle_music_file"`) is the
//!   room's music from a sound file of the mod: its number is made from the
//!   recipe's name and the file's (`music_number`), where the Studio builds
//!   the file as the game's music (`music_scd`); a room of a made world
//!   that gives neither (and whose world gives no `assets.music`) keeps
//!   playing what plays as Sora comes in (the music of the world's first
//!   room, where nothing plays yet: a save loaded there);
//! - a chest's numbers are handed out as the mods are read (`Numbers`): its
//!   `trsr` id, its place among the room's chests and the bit of the save
//!   that remembers it opened, none of them another mod's.
use crate::recipe::Problem;
use data::made_story::{Flag, Rule};
use data::mod_files::{BarEdit, Change, Source};
use serde_json::Value;
use std::sync::Arc;

/// The world codes in the game's order (`area::progress::WORLDS`).
pub const WORLDS: [&str; 19] = [
    "zz", "es", "tt", "di", "hb", "bb", "he", "al", "mu", "po", "lk", "lm", "dc", "wi", "nm", "wm",
    "ca", "tr", "eh",
];

/// A `12soundinfo` row's fields by OpenKH's names (`data::game_lists`).
pub const SOUND_FIELDS: [&str; 12] = [
    "Reverb",
    "Rate",
    "EnvironmentWAV",
    "EnvironmentSEB",
    "EnvironmentNUMBER",
    "EnvironmentSPOT",
    "FootstepWAV",
    "FootstepSORA",
    "FootstepDONALD",
    "FootstepGOOFY",
    "FootstepWORLDFRIEND",
    "FootstepOTHER",
];

/// `Party`'s values (OpenKH's AreaDataScript.PartyValues).
pub const PARTY: [&str; 7] = [
    "NO_FRIEND",
    "DEFAULT",
    "W_FRIEND",
    "W_FRIEND_IN",
    "W_FRIEND_FIX",
    "W_FRIEND_ONLY",
    "DONALD_ONLY",
];

/// What a story flag's name is, for a problem's line.
const FLAG_WORDS: &str = "a flag's name such as \"gate_open\", another made world's as \"sky_port:gate_open\", or one of the game's as \"game:5123\"";

/// The spawn set's name when the recipe gives none.
pub const SET: &str = "xm00";
/// The serial of the first thing; the rest follow it. High, so they meet no
/// serial of the game's own spawn sets.
pub const FIRST_SERIAL: i64 = 30000;
/// The first point id (record +2) of the set.
pub const FIRST_POINT: i64 = 900;
/// The first `trsr` id given to a chest that names none.
pub const FIRST_TREASURE: i64 = 60000;
/// The first chest sub index (entity argument 1) in the room.
pub const FIRST_CHEST: i64 = 200;
/// The serial of the first entrance's player; each entrance takes three
/// (the player and two friends).
pub const FIRST_ARRIVAL: i64 = 29000;
/// The rooms a world holds: the save's program table has this many places
/// a world (`area::progress::AREAS_PER_WORLD`), so a room number is 0 to 63.
pub const ROOMS: u8 = 64;
/// The first room-name message of new rooms: world and room number follow
/// (`NEW_NAME + world * 64 + room`), so no two new rooms share one. The
/// game's own system messages end near 22000 and the Creator Kit's new
/// messages follow them, below this.
pub const NEW_NAME: u16 = 0x6000;
/// The objects of an entrance: the player and the two friends
/// (`00objentry` PLAYER, FRIEND_1, FRIEND_2).
pub const ARRIVAL_OBJECTS: [i64; 3] = [566, 567, 568];
/// The names of the worlds in the game's list files (`data::game_lists`),
/// in the game's order.
pub const WORLD_NAMES: [&str; 19] = [
    "ZZ",
    "EndofSea",
    "TwilightTown",
    "DestinyIsland",
    "HollowBastion",
    "BeastsCastle",
    "OlympusColiseum",
    "Agrabah",
    "TheLandOfDragons",
    "100AcreWood",
    "PrideLand",
    "Atlantica",
    "DisneyCastle",
    "TimelessRiver",
    "HalloweenTown",
    "WorldMap",
    "PortRoyal",
    "SpaceParanoids",
    "TheWorldThatNeverWas",
];

/// What a thing is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ThingKind {
    Enemy,
    Person,
    Chest,
    Save,
    Door,
    Object,
    /// Where Sora and the party arrive: its number is the entrance a door
    /// or the world map names.
    Entrance,
}

impl ThingKind {
    pub const ALL: [ThingKind; 7] = [
        ThingKind::Enemy,
        ThingKind::Person,
        ThingKind::Chest,
        ThingKind::Save,
        ThingKind::Door,
        ThingKind::Object,
        ThingKind::Entrance,
    ];

    pub fn word(self) -> &'static str {
        match self {
            ThingKind::Enemy => "enemy",
            ThingKind::Person => "person",
            ThingKind::Chest => "chest",
            ThingKind::Save => "save",
            ThingKind::Door => "door",
            ThingKind::Object => "object",
            ThingKind::Entrance => "entrance",
        }
    }

    pub fn of(word: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|k| k.word() == word)
    }
}

/// One thing placed in the room.
#[derive(Clone, Debug, PartialEq)]
pub struct Thing {
    pub kind: ThingKind,
    /// The `00objentry` id (none for a door).
    pub object: i64,
    /// Stage place (x, up, z) and facing in degrees.
    pub at: [f32; 3],
    pub turn: f32,
    /// A person's talk (libretto) id.
    pub talk: i64,
    /// What a person of a made world says, a window for each: the room
    /// gives the person a talk number of its own ([`SAYS_TALK`]).
    pub says: Vec<String>,
    /// A chest's item and its `trsr` id.
    pub item: i64,
    pub treasure: Option<i64>,
    /// A door's destination area (same world) and entrance, and its box.
    /// An entrance's own number is `entrance` too.
    pub to: i64,
    /// The destination's world when it is not the room's own: the door is
    /// then a jump (`Area::jumps`).
    pub to_world: Option<String>,
    pub entrance: i64,
    pub size: [f32; 3],
    /// When it stands (a door: when it is open), by story flags
    /// (`after`, `until`; `data::made_story`).
    pub rule: Rule,
    /// The flag it sets: a chest when opened, a person when the talk ends.
    pub sets: Option<Flag>,
    /// What the game says at a door while its rule shuts it (`shut`;
    /// empty: `data::made_story::SHUT`).
    pub shut: String,
    /// An enemy: how near Sora comes before it appears (`near`; 0: it
    /// stands in the room from the start).
    pub near: f32,
}

/// How near Sora comes to an enemy before it appears, when the recipe does
/// not say (the game's own group zones reach 4 to 7 m from their middles:
/// `tt07`, `hb09`, `al01`).
pub const NEAR: f32 = 600.;
/// The most `near` may be.
pub const MOST_NEAR: f32 = 5000.;
/// Enemies standing this close to one another (and no more than
/// [`GROUP_STEP`] apart in height) come together, as one group.
pub const GROUP_APART: f32 = 700.;
pub const GROUP_STEP: f32 = 250.;
/// How long after one enemy of a group the next comes, in frames (`al01`'s
/// groups hold 10 and 25).
pub const GROUP_DELAY: i64 = 10;
/// How far a group's zone reaches under its lowest enemy's feet and over
/// its highest's (the game's stand from about half a metre under the floor
/// to 3 m over it).
const ZONE_UNDER: f32 = 100.;
const ZONE_OVER: f32 = 300.;

/// How far around a door's box its name is said (the game's own doors say
/// theirs about 3 m from the door's middle).
pub const GUIDE_REACH: f32 = 200.;

/// The talk number of a room's first person who says words of the recipe's
/// own (`says`): 32 such people a room, the rooms one after another. (The
/// game's own talk numbers are small.)
pub const SAYS_TALK: i64 = 20000;

/// The most people of one room who say words of their own, and the most
/// windows one of them says.
pub const SAYS_PEOPLE: usize = 32;
pub const SAYS_LINES: usize = 8;

/// A person's `says`: one text, or a list of them, a window each.
fn says(v: Option<&Value>, field: &str) -> Result<Vec<String>, Problem> {
    let lines: Vec<String> = match v {
        None | Some(Value::Null) => Vec::new(),
        Some(Value::String(one)) => vec![one.clone()],
        Some(Value::Array(many)) if many.iter().all(Value::is_string) => many
            .iter()
            .filter_map(Value::as_str)
            .map(str::to_owned)
            .collect(),
        Some(_) => {
            return Err(problem(
                field,
                "is not words to say",
                "a text, or a list of texts: [\"Hello!\", \"Nice day.\"]",
            ));
        }
    };
    if lines.len() > SAYS_LINES {
        return Err(problem(
            field,
            "is more than a person says at once",
            "8 texts at most",
        ));
    }
    for line in &lines {
        if line.trim().is_empty() {
            return Err(problem(
                field,
                "has a text with no words",
                "words in each text",
            ));
        }
        if data::message_write::encode_text(line).is_err() {
            return Err(problem(
                field,
                "has a letter the game's font lacks, or a code the game does not know",
                "plain letters, and text codes such as {:clear}",
            ));
        }
    }
    Ok(lines)
}

/// A talk script entry (`libretto-<world>.bar`, type 2) of the people who
/// say words of their own: {u32 3, i32 count, count x {u16 talk, u16 0,
/// u32 offset}}, then each talk's script, a "show message" (op 1) for each
/// window and the end (as the game's own entries are laid out).
fn talk_entry(talks: &[(u16, Vec<u16>)]) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend(3u32.to_le_bytes());
    out.extend((talks.len() as i32).to_le_bytes());
    let mut at = 8 + talks.len() * 8;
    let mut scripts = Vec::new();
    for (talk, messages) in talks {
        out.extend(talk.to_le_bytes());
        out.extend(0u16.to_le_bytes());
        out.extend((at as u32).to_le_bytes());
        for id in messages {
            scripts.extend(1u16.to_le_bytes());
            scripts.extend(1u16.to_le_bytes());
            scripts.extend(u32::from(*id).to_le_bytes());
        }
        scripts.extend([0u8; 4]);
        at += messages.len() * 8 + 4;
    }
    out.extend(scripts);
    out
}

/// The save point whose menu has the World Map row (the game's world
/// point): a room of a made world that holds one is a landing spot on the
/// world map once Sora has been there. 570 is the plain save point.
pub const WORLD_POINT: i64 = 569;

/// The signal of a room's first door into another world; the next has the
/// next. (The game's own rooms use small numbers, and a signal is 16 bits
/// in a script's entry.)
pub const JUMP_SIGNAL: i64 = 20000;

/// The world map's code: a door `"to": "world map"` leads there (kept as a
/// door into this world's room 0, which is how the game names the map).
pub const WORLD_MAP: &str = "wm";

/// What a door's `to` says to lead to the world map.
pub const TO_WORLD_MAP: &str = "world map";

/// A box that raises a signal, or shows and hides layers of the room.
#[derive(Clone, Debug, PartialEq)]
pub struct Zone {
    pub at: [f32; 3],
    pub size: [f32; 3],
    pub turn: f32,
    /// 0 box, 1 cylinder.
    pub shape: i64,
    pub signal: i64,
    /// The background groups (the recipe's layers) shown and hidden as
    /// Sora walks in.
    pub show: Vec<u8>,
    pub hide: Vec<u8>,
    /// The story flag set as Sora walks in.
    pub sets: Option<Flag>,
}

/// The first number of a room's own music (`music_file`): the game's own
/// music files end far below it.
pub const FIRST_MUSIC: i64 = 1000;
/// How many numbers a room's own music is spread over.
pub const MUSIC_NUMBERS: i64 = 31000;

/// The music number of a sound file of the mod: made from the recipe's
/// name and the file's, so the Studio (which builds
/// `bgm/music<number>.win32.scd` from the file) and the game (which reads
/// the recipe as the mod is read) find the same one, and two mods' rooms
/// do not share one.
pub fn music_number(recipe: &str, file: &str) -> i64 {
    // (FNV-1a: the same on every machine.)
    let mut h = 0xcbf2_9ce4_8422_2325u64;
    for b in recipe.bytes().chain([0]).chain(file.bytes()) {
        h = (h ^ u64::from(b)).wrapping_mul(0x0000_0100_0000_01b3);
    }
    FIRST_MUSIC + (h % MUSIC_NUMBERS as u64) as i64
}

/// A sound as the game's music file (an SCD of one sound, PCM, looped
/// whole): `samples` are 16-bit, the channels side by side.
pub fn music_scd(samples: &[i16], channels: u16, rate: u32, number: i64) -> Vec<u8> {
    let data: Vec<u8> = samples.iter().flat_map(|s| s.to_le_bytes()).collect();
    let mut out = Vec::new();
    // The file's header (as the game's own music files have it).
    out.extend(b"SEDBSSCF");
    out.extend(3u32.to_le_bytes());
    out.extend([0, 4]);
    out.extend(0x30u16.to_le_bytes());
    out.extend(0u32.to_le_bytes()); // the file's size, set below
    out.resize(0x30, 0);
    // The tables: one sound, one audio.
    let (sounds_at, audios_at, sound_at, audio_at) = (0x50u32, 0x54u32, 0x60u32, 0x80u32);
    out.extend(1u16.to_le_bytes());
    out.extend(0u16.to_le_bytes());
    out.extend(1u16.to_le_bytes());
    out.extend((number as u16).to_le_bytes());
    out.extend(sounds_at.to_le_bytes());
    out.extend(audios_at.to_le_bytes());
    out.extend(0u32.to_le_bytes());
    out.extend(0u32.to_le_bytes());
    out.extend(0u32.to_le_bytes());
    out.resize(sounds_at as usize, 0);
    out.extend(sound_at.to_le_bytes());
    out.extend(audio_at.to_le_bytes());
    out.resize(sound_at as usize, 0);
    // The sound: one layer, the music bus, looped.
    out.extend([1, 1, 128, 1]);
    out.extend(0x21u32.to_le_bytes());
    out.extend(0.7f32.to_le_bytes());
    out.extend(0u32.to_le_bytes());
    out.extend(0u16.to_le_bytes()); // the layer's track
    out.extend(0u16.to_le_bytes()); // and its audio
    out.resize(audio_at as usize, 0);
    // The audio: PCM, its loop the whole of it.
    out.extend((data.len() as u32).to_le_bytes());
    out.extend(u32::from(channels).to_le_bytes());
    out.extend(rate.to_le_bytes());
    out.extend(1u32.to_le_bytes());
    out.extend(0u32.to_le_bytes());
    // (The loop's ends are counted in samples of one channel.)
    out.extend((samples.len() as u32 / u32::from(channels.max(1))).to_le_bytes());
    out.extend(0u32.to_le_bytes());
    out.extend(0u32.to_le_bytes());
    out.extend(&data);
    out.resize(out.len().next_multiple_of(16), 0);
    let size = out.len() as u32;
    out[0x10..0x14].copy_from_slice(&size.to_le_bytes());
    out
}

/// The bits of the save that remember a made chest opened: the ones past
/// the game's own chests (its last is 411) to the end of the chests' bits.
pub const CHEST_BITS: [u16; 2] = [412, 511];
/// The last place among a room's chests (`RoomChestIndex` is a byte).
pub const LAST_CHEST: i64 = 255;

/// A chest's numbers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ChestNumbers {
    /// Its `trsr` id.
    pub id: i64,
    /// Its place among the room's chests (the entity's argument 1).
    pub place: i64,
    /// The bit of the save that remembers it opened (0: not remembered).
    pub bit: u16,
}

/// The numbers handed out to the mods' chests as the mods are read, so no
/// two mods share one. A chest asked about again (the mods read again)
/// keeps its numbers.
#[derive(Debug, Default)]
pub struct Numbers {
    /// Each chest by its name (the mod, the recipe, the room and its place
    /// among the recipe's chests).
    chests: std::collections::HashMap<String, ChestNumbers>,
    ids: std::collections::HashSet<i64>,
    places: std::collections::HashSet<(u8, u8, i64)>,
    bits: std::collections::HashSet<u16>,
}

impl Numbers {
    /// The numbers of the chest named `name` in room `area` of `world`.
    /// `id` is the `trsr` id its recipe asks for.
    pub fn chest(&mut self, name: &str, world: u8, area: u8, id: Option<i64>) -> ChestNumbers {
        if let Some(found) = self.chests.get(name) {
            return *found;
        }
        let id = id.unwrap_or_else(|| {
            (FIRST_TREASURE..=0xffff)
                .find(|i| !self.ids.contains(i))
                .unwrap_or(0xffff)
        });
        self.ids.insert(id);
        let place = (FIRST_CHEST..=LAST_CHEST)
            .find(|p| !self.places.contains(&(world, area, *p)))
            .unwrap_or(LAST_CHEST);
        self.places.insert((world, area, place));
        // The bit: from a place its name makes (so it is the same on every
        // start, whatever other mods are on), then the next free one.
        let [first, last] = CHEST_BITS;
        let count = u64::from(last - first + 1);
        let mut h = 0xcbf2_9ce4_8422_2325u64;
        for b in name.bytes() {
            h = (h ^ u64::from(b)).wrapping_mul(0x0000_0100_0000_01b3);
        }
        let bit = (0..count)
            .map(|k| first + ((h % count + k) % count) as u16)
            .find(|b| !self.bits.contains(b))
            .unwrap_or(0);
        self.bits.insert(bit);
        let numbers = ChestNumbers { id, place, bit };
        self.chests.insert(name.to_owned(), numbers);
        numbers
    }
}

/// The numbers handed out in this run of the game (or of the Studio).
pub fn numbers() -> std::sync::MutexGuard<'static, Numbers> {
    static NUMBERS: std::sync::OnceLock<std::sync::Mutex<Numbers>> = std::sync::OnceLock::new();
    NUMBERS
        .get_or_init(Default::default)
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// A walk path: its points and the thing (index into `things`) that walks it.
#[derive(Clone, Debug, PartialEq)]
pub struct Path {
    pub walker: Option<usize>,
    pub points: Vec<[f32; 3]>,
}

/// A map recipe's `area` block as read.
#[derive(Clone, Debug, PartialEq)]
pub struct Area {
    pub world: String,
    pub area: u8,
    /// A room the game does not have: it gets its first programs, its row
    /// of the rooms' table, its place name and an entrance 0.
    pub new: bool,
    pub set: String,
    pub things: Vec<Thing>,
    pub boxes: Vec<Zone>,
    pub paths: Vec<Path>,
    pub party: Option<String>,
    pub music: Option<[i64; 2]>,
    pub battle_level: Option<i64>,
    pub mission: Option<(i64, String)>,
    pub name: Option<(u16, String)>,
    pub localset: Vec<i64>,
    pub sound: Option<serde_json::Map<String, Value>>,
    /// The room's own spawn sets (`m_00`) whose exits are shut: a room
    /// built in place of one of the game's keeps none of its ways out.
    pub close_exits: Vec<String>,
    /// The recipe's layers: each one's background group and whether it is
    /// shown as the room is entered.
    pub layers: Vec<(u8, bool)>,
    /// The room's own music: each sound file of the mod and its number.
    pub music_files: Vec<(String, i64)>,
}

fn problem(field: &str, what: &str, expected: &str) -> Problem {
    Problem::new(field, what, expected)
}

fn number(v: Option<&Value>, field: &str, default: f64) -> Result<f64, Problem> {
    match v {
        None | Some(Value::Null) => Ok(default),
        Some(n) => n
            .as_f64()
            .filter(|n| n.is_finite())
            .ok_or_else(|| problem(field, "is not a number", "a number")),
    }
}

fn whole(v: Option<&Value>, field: &str, default: i64, range: [i64; 2]) -> Result<i64, Problem> {
    let n = number(v, field, default as f64)?;
    if n.fract() != 0. || n < range[0] as f64 || n > range[1] as f64 {
        return Err(problem(
            field,
            "is not a whole number in range",
            &format!("{} to {}", range[0], range[1]),
        ));
    }
    Ok(n as i64)
}

fn three(v: Option<&Value>, field: &str, default: [f32; 3]) -> Result<[f32; 3], Problem> {
    match v {
        None | Some(Value::Null) => Ok(default),
        Some(Value::Array(a)) if a.len() == 3 => {
            let mut out = [0.; 3];
            for (i, n) in a.iter().enumerate() {
                out[i] = number(Some(n), &format!("{field}[{i}]"), 0.)? as f32;
            }
            Ok(out)
        }
        Some(_) => Err(problem(field, "is not three numbers", "[x, up, z]")),
    }
}

/// `tt05` (or `map/tt05.map`) as world `tt` and area 5. A room number is 0
/// to 63 (`ROOMS`): the game keeps that many places for a world's rooms. A
/// room of a made world is named by the world's own name (`sky_port05`) and
/// answers the file code the world has in this run (`data::worlds`).
pub fn room_of(text: &str) -> Option<(String, u8)> {
    let (world, n) = data::worlds::room_of(text)?;
    (n < ROOMS).then_some((data::worlds::code(world)?.to_owned(), n))
}

/// The room a door names. As [`room_of`], and a made world this run has not
/// met yet is put on the list by its name here (`other_world03`: the door
/// may be read before the mod that brings the world), so the order mods are
/// read in does not matter. A world no mod brings has no rooms: the check
/// says the exit leads nowhere, and the game leaves such a jump out.
pub fn door_room(text: &str) -> Option<(String, u8)> {
    if let Some(room) = room_of(text) {
        return Some(room);
    }
    let name = text
        .trim()
        .trim_start_matches("map/")
        .trim_end_matches(".map")
        .to_ascii_lowercase();
    let (id, n) = name.split_at_checked(name.len().checked_sub(2)?)?;
    if !n.bytes().all(|b| b.is_ascii_digit()) || id.len() > 16 {
        return None;
    }
    data::worlds::register(id, id)?;
    room_of(&name)
}

/// The room as recipes name it: `tt05`, a made world's `sky_port05`.
pub fn room_name(code: &str, area: u8) -> String {
    match data::worlds::index(code) {
        Some(w) => data::worlds::room_name(w, area),
        None => format!("{code}{area:02}"),
    }
}

/// A world as the game is told of it from outside (a start room's config):
/// the game's code, a made world's own name, which holds from run to run
/// while its file code does not.
pub fn world_name(code: &str) -> String {
    data::worlds::index(code).map_or_else(|| code.to_owned(), data::worlds::name)
}

/// What a world is called in the game's lists (`WORLD_NAMES`); a made
/// world by its file code.
pub fn list_name(world: u8) -> String {
    match WORLD_NAMES.get(usize::from(world)) {
        Some(name) => (*name).to_owned(),
        None => data::worlds::code_or_zz(world).to_owned(),
    }
}

/// The recipe's `area` block, read (none: the recipe has none).
pub fn read(recipe: &Value) -> Result<Option<Area>, Problem> {
    let Some(a) = recipe.get("area").filter(|a| !a.is_null()) else {
        return Ok(None);
    };
    if !a.is_object() {
        return Err(problem(
            "area",
            "is not a block",
            "{ \"room\": \"tt05\", ... }",
        ));
    }
    let room = a
        .get("room")
        .and_then(Value::as_str)
        .or_else(|| recipe.get("replaces").and_then(Value::as_str))
        .ok_or_else(|| problem("area.room", "is missing", "a room such as \"tt05\""))?;
    let (world, area) = room_of(room).ok_or_else(|| {
        problem(
            "area.room",
            "is not a room: a world's code and a room number from 00 to 63 (a room of a made world is named by the world's own name, and the mod holds its recipe in create/worlds)",
            "\"tt05\", \"sky_port05\"",
        )
    })?;
    let new = a.get("new").and_then(Value::as_bool).unwrap_or(false);
    let set = a
        .get("set")
        .and_then(Value::as_str)
        .unwrap_or(SET)
        .to_owned();
    if set.is_empty() || set.len() > 4 || !set.is_ascii() {
        return Err(problem(
            "area.set",
            "is not a name of four letters",
            "\"xm00\"",
        ));
    }
    let list = |key: &str| {
        a.get(key)
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default()
    };
    // Whose flags a flag's bare name means: the room's world, a made one
    // by its own name.
    let story_world = data::worlds::index(&world)
        .and_then(data::worlds::made)
        .map_or_else(|| world.clone(), |m| m.id);
    let mut things = Vec::new();
    for (i, t) in list("things").iter().enumerate() {
        let at = |key: &str| format!("area.things[{i}].{key}");
        let word = t.get("kind").and_then(Value::as_str).unwrap_or("object");
        // A prop is part of the map file the recipe's model makes
        // (`crate::map`), not of the room's spawns.
        if word == "prop" {
            continue;
        }
        let kind = ThingKind::of(word).ok_or_else(|| {
            problem(
                &at("kind"),
                "is not a kind of thing",
                "enemy, person, chest, save, door, entrance or object",
            )
        })?;
        let object = if matches!(kind, ThingKind::Door | ThingKind::Entrance) {
            0
        } else {
            whole(t.get("object"), &at("object"), -1, [0, 0xffff])?
        };
        // A door's target: a room number of this world, or a room's name
        // (`"hb04"`), which may be another world's.
        let (to, to_world) = match t.get("to") {
            Some(Value::String(name)) if name.trim().eq_ignore_ascii_case(TO_WORLD_MAP) => {
                (0, Some(WORLD_MAP.to_owned()))
            }
            Some(Value::String(name)) => {
                let (code, n) = door_room(name).ok_or_else(|| {
                    problem(
                        &at("to"),
                        "is not a room: a world's code or a made world's own name, and a room number from 00 to 63",
                        "\"hb04\", \"sky_port01\", \"world map\", or a room number of this world",
                    )
                })?;
                (i64::from(n), (code != world).then_some(code))
            }
            v => (whole(v, &at("to"), 0, [0, i64::from(ROOMS) - 1])?, None),
        };
        things.push(Thing {
            kind,
            object,
            at: three(t.get("at"), &at("at"), [0.; 3])?,
            turn: number(t.get("turn"), &at("turn"), 0.)? as f32,
            talk: whole(t.get("talk"), &at("talk"), 0, [0, 0xffff])?,
            says: says(t.get("says"), &at("says"))?,
            item: whole(t.get("item"), &at("item"), 0, [0, 0xffff])?,
            treasure: match t.get("treasure") {
                None | Some(Value::Null) => None,
                v => Some(whole(v, &at("treasure"), 0, [1, 0xffff])?),
            },
            to,
            to_world,
            entrance: whole(t.get("entrance"), &at("entrance"), 0, [0, 255])?,
            size: three(t.get("size"), &at("size"), [300., 250., 120.])?,
            near: match t.get("near") {
                None | Some(Value::Null) if kind == ThingKind::Enemy => NEAR,
                None | Some(Value::Null) => 0.,
                v if kind == ThingKind::Enemy => {
                    let near = number(v, &at("near"), 0.)? as f32;
                    if !(0. ..=MOST_NEAR).contains(&near) {
                        return Err(problem(
                            &at("near"),
                            "is not a distance from 0 to 5000",
                            "how near Sora comes before the enemy appears, such as 600 (6 m); 0: it stands there from the start",
                        ));
                    }
                    near
                }
                Some(_) => {
                    return Err(problem(
                        &at("near"),
                        "is on a thing that is not an enemy",
                        "near on an enemy only",
                    ));
                }
            },
            rule: data::made_story::rule(t, &story_world)
                .map_err(|(key, why)| problem(&at(key), &why, FLAG_WORDS))?,
            sets: data::made_story::sets(t, &story_world)
                .map_err(|(key, why)| problem(&at(key), &why, FLAG_WORDS))?,
            shut: match t.get("shut") {
                None | Some(Value::Null) => String::new(),
                Some(Value::String(words))
                    if kind == ThingKind::Door
                        && words.chars().count() <= data::made_story::MOST_SHUT
                        && data::message_write::encode_text(words).is_ok() =>
                {
                    words.clone()
                }
                Some(_) => {
                    return Err(problem(
                        &at("shut"),
                        "is not what a shut door says",
                        "on a door with after or until: words the game's letters can show, 80 at most",
                    ));
                }
            },
        });
        let last = &things[things.len() - 1];
        if kind == ThingKind::Entrance && !last.rule.is_empty() {
            return Err(problem(
                &at("after"),
                "is on an entrance, which is always there",
                "after and until on anything but an entrance",
            ));
        }
        if last.sets.is_some()
            && !(kind == ThingKind::Chest
                || (kind == ThingKind::Person && (last.talk != 0 || !last.says.is_empty())))
        {
            return Err(problem(
                &at("sets"),
                "is on a thing that sets no flag",
                "sets on a chest (when it is opened), a person who talks (when the talk ends) or a box (when Sora walks in)",
            ));
        }
    }
    // Two ways out into one room open together: the game asks about an
    // exit by the room it leads to.
    for (i, t) in things.iter().enumerate() {
        if t.kind == ThingKind::Door
            && t.to_world.is_none()
            && things[..i].iter().any(|d| {
                d.kind == ThingKind::Door
                    && d.to_world.is_none()
                    && d.to == t.to
                    && d.rule != t.rule
            })
        {
            return Err(problem(
                &format!("area.things[{i}].after"),
                "differs from another door into the same room",
                "the same after and until on every door of the room that leads into one room",
            ));
        }
    }
    // People who say words of the recipe's own: each takes a talk number
    // of the room's. (The words go in the world's own message file, which
    // only a made world has to itself.)
    let mut speakers = 0;
    for (i, t) in things.iter_mut().enumerate() {
        if t.says.is_empty() {
            continue;
        }
        let field = format!("area.things[{i}].says");
        if t.kind != ThingKind::Person {
            return Err(problem(
                &field,
                "is on a thing that is not a person",
                "says on a person only",
            ));
        }
        if !data::worlds::index(&world).is_some_and(data::worlds::is_made) {
            return Err(problem(
                &field,
                "is in a room of a world of the game, whose people say what the game's talk numbers hold",
                "says in a room of a made world; here a talk number of the game (talk)",
            ));
        }
        if speakers == SAYS_PEOPLE {
            return Err(problem(
                &field,
                "is one person too many who say words of their own",
                "32 such people a room",
            ));
        }
        t.talk = SAYS_TALK + i64::from(area) * SAYS_PEOPLE as i64 + speakers as i64;
        speakers += 1;
    }
    let layers = crate::map::layers(recipe)?;
    let mut boxes = Vec::new();
    for (i, z) in list("boxes").iter().enumerate() {
        let at = |key: &str| format!("area.boxes[{i}].{key}");
        // The layers a box shows or hides: one name, or a list of them.
        let groups = |key: &str| -> Result<Vec<u8>, Problem> {
            let names: Vec<&str> = match z.get(key) {
                None | Some(Value::Null) => Vec::new(),
                Some(Value::String(one)) => vec![one.as_str()],
                Some(Value::Array(many)) if many.iter().all(Value::is_string) => {
                    many.iter().filter_map(Value::as_str).collect()
                }
                Some(_) => {
                    return Err(problem(&at(key), "is not a list of layers", "[\"Bridge\"]"));
                }
            };
            names
                .into_iter()
                .filter(|n| !n.is_empty())
                .map(|n| {
                    crate::map::layer_group(&layers, n).ok_or_else(|| {
                        problem(
                            &at(key),
                            "names a layer the recipe does not have",
                            "a name of layers",
                        )
                    })
                })
                .collect()
        };
        boxes.push(Zone {
            at: three(z.get("at"), &at("at"), [0.; 3])?,
            size: three(z.get("size"), &at("size"), [400., 250., 400.])?,
            turn: number(z.get("turn"), &at("turn"), 0.)? as f32,
            shape: whole(z.get("shape"), &at("shape"), 0, [0, 1])?,
            signal: whole(z.get("signal"), &at("signal"), 0, [0, 0xffff])?,
            show: groups("show")?,
            hide: groups("hide")?,
            sets: data::made_story::sets(z, &story_world)
                .map_err(|(key, why)| problem(&at(key), &why, FLAG_WORDS))?,
        });
    }
    let mut paths = Vec::new();
    for (i, p) in list("paths").iter().enumerate() {
        let field = format!("area.paths[{i}]");
        let walker = match p.get("walker") {
            None | Some(Value::Null) => None,
            v => Some(whole(
                v,
                &format!("{field}.walker"),
                0,
                [0, things.len() as i64 - 1],
            )? as usize),
        };
        let mut points = Vec::new();
        for (j, q) in p
            .get("points")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .enumerate()
        {
            points.push(three(Some(q), &format!("{field}.points[{j}]"), [0.; 3])?);
        }
        paths.push(Path { walker, points });
    }
    let party = match a.get("party").and_then(Value::as_str) {
        None => None,
        Some(p) if PARTY.contains(&p) => Some(p.to_owned()),
        Some(_) => {
            return Err(problem(
                "area.party",
                "is not a party setting",
                &PARTY.join(", "),
            ));
        }
    };
    let music = match a.get("music") {
        None | Some(Value::Null) => None,
        Some(Value::Array(m)) if m.len() == 2 => Some([
            whole(m.first(), "area.music[0]", 0, [0, 0xffff])?,
            whole(m.get(1), "area.music[1]", 0, [0, 0xffff])?,
        ]),
        Some(_) => {
            return Err(problem(
                "area.music",
                "is not two numbers",
                "[field, battle]",
            ));
        }
    };
    // The room's own music: a sound file of the mod for the field, one
    // for battles (the field's when there is none).
    let recipe_name = recipe.get("name").and_then(Value::as_str).unwrap_or("");
    let mut music_files: Vec<(String, i64)> = Vec::new();
    let mut own_music = |key: &str| -> Result<Option<i64>, Problem> {
        match a.get(key) {
            None | Some(Value::Null) => Ok(None),
            Some(Value::String(f)) if f.is_empty() => Ok(None),
            Some(Value::String(f))
                if [".wav", ".ogg"]
                    .iter()
                    .any(|e| f.to_ascii_lowercase().ends_with(e)) =>
            {
                let number = music_number(recipe_name, f);
                if !music_files.iter().any(|(have, _)| have == f) {
                    music_files.push((f.clone(), number));
                }
                Ok(Some(number))
            }
            Some(_) => Err(problem(
                &format!("area.{key}"),
                "is not a sound file of the mod",
                "a .wav or .ogg file, such as \"music/yard.ogg\"",
            )),
        }
    };
    let (own_field, own_battle) = (own_music("music_file")?, own_music("battle_music_file")?);
    let music = match (own_field, own_battle) {
        (None, None) => music,
        (field, battle) => {
            let field = field.or(music.map(|m| m[0])).or(battle).unwrap_or(0);
            Some([field, battle.or(music.map(|m| m[1])).unwrap_or(field)])
        }
    };
    let battle_level = match a.get("battle_level") {
        None | Some(Value::Null) => None,
        v => Some(whole(v, "area.battle_level", 0, [0, 99])?),
    };
    let mission = match a.get("mission") {
        None | Some(Value::Null) => None,
        Some(m) => {
            let name = m
                .get("name")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_owned();
            if name.len() > 31 || !name.is_ascii() || name.contains('"') {
                return Err(problem(
                    "area.mission.name",
                    "is not a mission file name",
                    "up to 31 letters, such as \"TT05_MS101\"",
                ));
            }
            Some((
                whole(m.get("id"), "area.mission.id", 0, [0, i32::MAX as i64])?,
                name,
            ))
        }
    };
    let name = match a.get("name") {
        None | Some(Value::Null) => None,
        Some(n) => {
            let text = n
                .get("text")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_owned();
            // A new room's name has a message kept for it.
            let id = if new && n.get("id").is_none_or(Value::is_null) {
                let index = i64::from(data::worlds::index(&world).unwrap_or(0));
                // (Room names are named with the high bit, as the game's
                // `place.bin` names its own.)
                0x8000 + i64::from(NEW_NAME) + index * i64::from(ROOMS) + i64::from(area)
            } else {
                whole(n.get("id"), "area.name.id", -1, [0, 0xffff])?
            };
            (!text.is_empty()).then_some((id as u16, text))
        }
    };
    let mut localset = Vec::new();
    for (i, p) in list("localset").iter().enumerate() {
        localset.push(whole(
            Some(p),
            &format!("area.localset[{i}]"),
            0,
            [0, 0xffff],
        )?);
    }
    let sound = match a.get("sound") {
        None | Some(Value::Null) => None,
        Some(Value::Object(row)) => {
            for (key, value) in row {
                if !SOUND_FIELDS.contains(&key.as_str()) {
                    return Err(problem(
                        &format!("area.sound.{key}"),
                        "is not a sound setting",
                        &SOUND_FIELDS.join(", "),
                    ));
                }
                whole(
                    Some(value),
                    &format!("area.sound.{key}"),
                    0,
                    [-32768, 32767],
                )?;
            }
            Some(row.clone())
        }
        Some(_) => {
            return Err(problem(
                "area.sound",
                "is not a block",
                "{ \"Reverb\": 30, ... }",
            ));
        }
    };
    let mut close_exits = Vec::new();
    for (i, name) in list("close_exits").iter().enumerate() {
        let field = format!("area.close_exits[{i}]");
        let name = name
            .as_str()
            .filter(|n| !n.is_empty() && n.len() <= 4 && n.is_ascii() && *n != set)
            .ok_or_else(|| {
                problem(
                    &field,
                    "is not the name of one of the room's spawn sets",
                    "a name `kh2create room` lists, such as \"m_00\"",
                )
            })?;
        if new {
            return Err(problem(
                &field,
                "names a spawn set of a new room, which has none of the game's",
                "no close_exits in a new room",
            ));
        }
        close_exits.push(name.to_owned());
    }
    Ok(Some(Area {
        world,
        area,
        new,
        set,
        things,
        boxes,
        paths,
        party,
        music,
        battle_level,
        mission,
        name,
        localset,
        sound,
        close_exits,
        layers: layers
            .iter()
            .enumerate()
            .filter_map(|(i, l)| {
                Some((crate::map::layer_group(&layers, &l.name)?, l.shown))
                    .filter(|_| i < crate::map::LAYERS)
            })
            .collect(),
        music_files,
    }))
}

impl Area {
    /// `tt05`.
    pub fn room(&self) -> String {
        format!("{}{:02}", self.world, self.area)
    }

    /// The entrance a landing at the room's world point arrives at: the one
    /// nearest that save point. None: the room has no world point (a save
    /// point thing whose object is [`WORLD_POINT`]).
    pub fn world_point_entrance(&self) -> Option<i64> {
        let point = self
            .things
            .iter()
            .find(|t| t.kind == ThingKind::Save && t.object == WORLD_POINT)?;
        let far = |at: [f32; 3]| (0..3).map(|k| (at[k] - point.at[k]).powi(2)).sum::<f32>();
        self.entrances()
            .into_iter()
            .min_by(|a, b| far(a.1).total_cmp(&far(b.1)))
            .map(|e| e.0)
    }

    /// The room's archive.
    pub fn ard(&self) -> String {
        format!("ard/us/{}.ard", self.room())
    }

    /// Whether a file the room changes starts from nothing, the game
    /// having none: a new room's archive, and a made world's own talk and
    /// message files.
    pub fn starts_empty(&self, path: &str) -> bool {
        (self.new && path == self.ard())
            || (crate::world::is_made(&self.world)
                && (path == format!("libretto-{}.bar", self.world)
                    || path == format!("msg/us/{}.bar", self.world)))
    }

    pub fn world_index(&self) -> u8 {
        data::worlds::index(&self.world).unwrap_or(0)
    }

    /// Whether it changes anything at all.
    pub fn is_empty(&self) -> bool {
        !self.new
            && self.things.is_empty()
            && self.boxes.is_empty()
            && self.paths.is_empty()
            && self.settings_text().is_empty()
            && self.name.is_none()
            && self.localset.is_empty()
            && self.sound.is_none()
            && self.close_exits.is_empty()
            && self.layers.is_empty()
    }

    /// The numbers of its chests, in the order they are among its things,
    /// as nobody hands them out: ids from 60000 and places from 200.
    pub fn own_chests(&self) -> Vec<ChestNumbers> {
        self.things
            .iter()
            .filter(|t| t.kind == ThingKind::Chest)
            .enumerate()
            .map(|(n, t)| ChestNumbers {
                id: t.treasure.unwrap_or(FIRST_TREASURE + n as i64),
                place: (FIRST_CHEST + n as i64).min(LAST_CHEST),
                bit: 0,
            })
            .collect()
    }

    /// The numbers of its chests handed out from `numbers`. `what` names
    /// the recipe (its mod and its name).
    pub fn chests(&self, what: &str, numbers: &mut Numbers) -> Vec<ChestNumbers> {
        self.things
            .iter()
            .filter(|t| t.kind == ThingKind::Chest)
            .enumerate()
            .map(|(n, t)| {
                numbers.chest(
                    &format!("{what}|{}|{n}", self.room()),
                    self.world_index(),
                    self.area,
                    t.treasure,
                )
            })
            .collect()
    }

    /// The serial of thing `i`.
    pub fn serial(i: usize) -> i64 {
        FIRST_SERIAL + i as i64
    }

    /// The entrances: each its number, stage place and facing. A new room
    /// with no entrance 0 gets one at its middle.
    pub fn entrances(&self) -> Vec<(i64, [f32; 3], f32)> {
        let mut out: Vec<(i64, [f32; 3], f32)> = self
            .things
            .iter()
            .filter(|t| t.kind == ThingKind::Entrance)
            .map(|t| (t.entrance, t.at, t.turn))
            .collect();
        if self.new && !out.iter().any(|e| e.0 == 0) {
            out.insert(0, (0, [0.; 3], 0.));
        }
        out
    }

    /// A new room's row of the rooms' table (`03system` `arif`) as OpenKH's
    /// list YAML: no reverb or sound bank of its own, no map item, and its
    /// music in every set.
    pub fn arif_yaml(&self) -> String {
        let [field, battle] = self.music.unwrap_or([0, 0]);
        let mut out = format!(
            "{}:\n  {}:\n    Flags: 16\n    Reverb: -1\n    SoundEffectBank1: -1\n    SoundEffectBank2: -1\n    Bgms:\n",
            list_name(self.world_index()),
            self.area
        );
        for _ in 0..8 {
            out.push_str(&format!(
                "    - BgmField: {field}\n      BgmBattle: {battle}\n"
            ));
        }
        out.push_str("    Voice: 0\n    NavigationMapItem: 255\n    Command: 0\n");
        out
    }

    /// The spawn set as OpenKH's spawn script YAML (its chests numbered as
    /// `own_chests`).
    pub fn spawn_yaml(&self) -> String {
        self.spawn_yaml_of(&self.own_chests())
    }

    /// The spawn set as OpenKH's spawn script YAML, its chests numbered as
    /// `chests` says.
    pub fn spawn_yaml_of(&self, chests: &[ChestNumbers]) -> String {
        self.spawn_parts(chests).0
    }

    /// What the room says about story flags (`data::made_story`): the
    /// points, doors and jumps that wait on one, and the chests, talks and
    /// boxes that set one. `chests` as [`Self::spawn_yaml_of`] takes them.
    pub fn story_of(&self, chests: &[ChestNumbers]) -> data::made_story::Room {
        self.spawn_parts(chests).1
    }

    /// What the room says about story flags, its chests numbered among
    /// every mod read (`what` as [`Self::edits`] takes it).
    pub fn story(&self, what: &str) -> data::made_story::Room {
        self.story_of(&self.chests(what, &mut numbers()))
    }

    /// Thing `i` is an enemy that comes as Sora nears it (`near` above 0;
    /// one that walks a path stands on the path's point from the start).
    pub fn comes(&self, i: usize) -> bool {
        self.things
            .get(i)
            .is_some_and(|t| t.kind == ThingKind::Enemy && t.near > 0.)
            && !self.paths.iter().any(|p| p.walker == Some(i))
    }

    /// The enemies that come as Sora nears them, in lots: each stands
    /// within [`GROUP_APART`] of another of its lot, with the same `near`
    /// and the same story rule.
    pub fn groups(&self) -> Vec<Vec<usize>> {
        let mut lots: Vec<Vec<usize>> = Vec::new();
        for (i, t) in self.things.iter().enumerate() {
            if !self.comes(i) {
                continue;
            }
            let close = |j: &usize| {
                let o = &self.things[*j];
                o.near == t.near
                    && o.rule == t.rule
                    && (o.at[0] - t.at[0]).hypot(o.at[2] - t.at[2]) <= GROUP_APART
                    && (o.at[1] - t.at[1]).abs() <= GROUP_STEP
            };
            let joined: Vec<usize> = (0..lots.len())
                .filter(|k| lots[*k].iter().any(close))
                .collect();
            match joined.first().copied() {
                None => lots.push(vec![i]),
                Some(k) => {
                    lots[k].push(i);
                    // (It may stand between two lots: they are one now.)
                    for other in joined[1..].iter().rev() {
                        let moved = lots.remove(*other);
                        lots[k].extend(moved);
                    }
                    lots[k].sort_unstable();
                }
            }
        }
        lots
    }

    /// A lot's zone: its enemies' places and `near` around them (the stage
    /// place of the middle of its floor, and its size).
    pub fn group_zone(&self, lot: &[usize]) -> ([f32; 3], [f32; 3]) {
        let (mut low, mut high) = ([f32::MAX; 3], [f32::MIN; 3]);
        for t in lot.iter().filter_map(|i| self.things.get(*i)) {
            for k in 0..3 {
                low[k] = low[k].min(t.at[k]);
                high[k] = high[k].max(t.at[k]);
            }
        }
        let near = lot
            .first()
            .and_then(|i| self.things.get(*i))
            .map_or(NEAR, |t| t.near);
        (
            [
                (low[0] + high[0]) / 2.,
                low[1] - ZONE_UNDER,
                (low[2] + high[2]) / 2.,
            ],
            [
                high[0] - low[0] + 2. * near,
                high[1] - low[1] + ZONE_UNDER + ZONE_OVER,
                high[2] - low[2] + 2. * near,
            ],
        )
    }

    /// The spawn set, and what it says about story flags (the two name the
    /// same points).
    fn spawn_parts(&self, chests: &[ChestNumbers]) -> (String, data::made_story::Room) {
        let mut out = String::new();
        let mut story = data::made_story::Room::default();
        let mut point = FIRST_POINT;
        // Each chest's place among the room's chests.
        let mut chest_of = vec![0usize; self.things.len()];
        let mut chest = 0;
        for (i, t) in self.things.iter().enumerate() {
            if t.kind == ThingKind::Chest {
                chest_of[i] = chest;
                if let (Some(flag), Some(c)) = (&t.sets, chests.get(chest)) {
                    story.chests.push((c.bit, flag.clone()));
                }
                chest += 1;
            }
            if t.kind == ThingKind::Person
                && let Some(flag) = &t.sets
            {
                story.talks.push((t.talk as u16, flag.clone()));
            }
        }
        let placed = |t: &Thing| !matches!(t.kind, ThingKind::Door | ThingKind::Entrance);
        let entity = |i: usize, t: &Thing| -> Vec<(&str, String)> {
            let mut fields = vec![
                ("ObjectId", t.object.to_string()),
                ("PositionX", float(t.at[0])),
                ("PositionY", float(-t.at[1])),
                ("PositionZ", float(-t.at[2])),
                ("RotationX", "0".into()),
                (
                    "RotationY",
                    float(std::f32::consts::PI - t.turn.to_radians()),
                ),
                ("RotationZ", "0".into()),
                ("SpawnType", "0".into()),
                ("SpawnArgument", "0".into()),
                ("Serial", Self::serial(i).to_string()),
            ];
            if t.kind == ThingKind::Chest {
                let place = chests.get(chest_of[i]).map_or(FIRST_CHEST, |c| c.place);
                fields.push(("Argument1", place.to_string()));
            }
            // (A person who talks: the talk's number, which OpenKH calls
            // ReactionCommand, and the Talk command itself, 31, as the
            // game's own townspeople carry them.)
            if t.kind == ThingKind::Person && t.talk != 0 {
                fields.push(("ReactionCommand", t.talk.to_string()));
                fields.push(("Command", "31".into()));
            }
            fields
        };
        // Everything but the doors that waits on no flag, on one point
        // that is always made.
        let entities: Vec<Vec<(&str, String)>> = self
            .things
            .iter()
            .enumerate()
            .filter(|(i, t)| placed(t) && t.rule.is_empty() && !self.comes(*i))
            .map(|(i, t)| entity(i, t))
            .collect();
        if !entities.is_empty() || !self.paths.is_empty() {
            head(&mut out, 0, point, [0, 0, 0, 0]);
            list(&mut out, "Entities", &entities);
            out.push_str("  EventActivators: []\n");
            if self.paths.is_empty() {
                out.push_str("  WalkPath: []\n");
            } else {
                out.push_str("  WalkPath:\n");
                for (n, p) in self.paths.iter().enumerate() {
                    let serial = p.walker.map_or(0, Self::serial);
                    out.push_str(&format!("  - Serial: {serial}\n    Flag: 0\n    Id: {n}\n"));
                    if p.points.is_empty() {
                        out.push_str("    Positions: []\n");
                    } else {
                        out.push_str("    Positions:\n");
                        for q in &p.points {
                            out.push_str(&format!(
                                "    - X: {}\n      Y: {}\n      Z: {}\n",
                                float(q[0]),
                                float(-q[1]),
                                float(-q[2])
                            ));
                        }
                    }
                }
            }
            out.push_str("  ReturnParameters: []\n  Signals: []\n");
            point += 1;
        }
        // Each entrance: a point with the player and the two friends, made
        // when the room is come into by that entrance (spawn type 1, the
        // entrance its argument), as the game's own rooms have them.
        for (n, (number, at, turn)) in self.entrances().into_iter().enumerate() {
            let (sin, cos) = turn.to_radians().sin_cos();
            // The friends stand a step behind, one to each side (as at
            // the game's own entrances: Sandlot's 99 faces +z with its
            // friends at x + 100 and x - 100, z - 100).
            let places = [[0., 0.], [100., -100.], [-100., -100.]];
            let entities: Vec<Vec<(&str, String)>> = ARRIVAL_OBJECTS
                .iter()
                .zip(places)
                .enumerate()
                .map(|(k, (object, [side, ahead]))| {
                    let x = at[0] + ahead * sin + side * cos;
                    let z = at[2] + ahead * cos - side * sin;
                    vec![
                        ("ObjectId", object.to_string()),
                        ("PositionX", float(x)),
                        ("PositionY", float(-at[1])),
                        ("PositionZ", float(-z)),
                        ("RotationX", "0".into()),
                        // (The party's facing is the rotation itself:
                        // 0 looks along the stage's +z, a quarter turn
                        // along +x, as `turn` does.)
                        ("RotationY", float(turn.to_radians())),
                        ("RotationZ", "0".into()),
                        ("SpawnType", "1".into()),
                        ("SpawnArgument", number.to_string()),
                        ("Serial", (FIRST_ARRIVAL + (n * 3 + k) as i64).to_string()),
                    ]
                })
                .collect();
            head(&mut out, 1, point, [0, 0, 0, 0]);
            list(&mut out, "Entities", &entities);
            out.push_str(
                "  EventActivators: []\n  WalkPath: []\n  ReturnParameters: []\n  Signals: []\n",
            );
            point += 1;
        }
        // Each door: an exit point with its box, or (into another world)
        // a point that raises the jump's signal.
        let mut jump = JUMP_SIGNAL;
        for t in self.things.iter().filter(|t| t.kind == ThingKind::Door) {
            if t.to_world.is_some() {
                let s = jump.to_le_bytes();
                head(&mut out, 3, point, [s[0], s[1], s[2], s[3]]);
                if !t.rule.is_empty() {
                    story.jumps.push((jump, t.rule.clone(), t.shut.clone()));
                }
                jump += 1;
            } else {
                head(&mut out, 1, point, [t.to as u8, t.entrance as u8, 0, 0]);
                if !t.rule.is_empty() {
                    story.doors.push((
                        (self.world_index(), t.to as u8),
                        t.rule.clone(),
                        t.shut.clone(),
                    ));
                }
            }
            out.push_str("  Entities: []\n  EventActivators:\n");
            activator(&mut out, 0, 0, t.at, t.size, t.turn, [0, 0]);
            // A door of the same world says where it leads as Sora comes
            // near and faces it, as the game's own doors do: a second,
            // wider zone of option 1 (the room's name once he has been
            // there, "???" before).
            if t.to_world.is_none() {
                let wide = [
                    t.size[0].abs() + 2. * GUIDE_REACH,
                    t.size[1],
                    t.size[2].abs() + 2. * GUIDE_REACH,
                ];
                activator(&mut out, 0, 1, t.at, wide, t.turn, [0, 0]);
            }
            out.push_str("  WalkPath: []\n  ReturnParameters: []\n  Signals: []\n");
            point += 1;
        }
        // Each box: a point that raises its signal, and one that shows
        // and hides layers (a zone for each pair of them).
        for z in &self.boxes {
            let switches = !z.show.is_empty() || !z.hide.is_empty();
            if !switches || z.signal != 0 || z.sets.is_some() {
                let s = z.signal.to_le_bytes();
                head(&mut out, 3, point, [s[0], s[1], s[2], s[3]]);
                if let Some(flag) = &z.sets {
                    story.boxes.push((point as u16, flag.clone()));
                }
                out.push_str("  Entities: []\n  EventActivators:\n");
                activator(&mut out, z.shape, 0, z.at, z.size, z.turn, [0, 0]);
                out.push_str("  WalkPath: []\n  ReturnParameters: []\n  Signals: []\n");
                point += 1;
            }
            if switches {
                head(&mut out, 8, point, [0, 0, 0, 0]);
                out.push_str("  Entities: []\n  EventActivators:\n");
                for k in 0..z.show.len().max(z.hide.len()) {
                    // (A zone's group is its number and one: 0 is none.)
                    let group = |list: &[u8]| list.get(k).map_or(0, |g| g + 1);
                    activator(
                        &mut out,
                        z.shape,
                        0,
                        z.at,
                        z.size,
                        z.turn,
                        [group(&z.show), group(&z.hide)],
                    );
                }
                out.push_str("  WalkPath: []\n  ReturnParameters: []\n  Signals: []\n");
                point += 1;
            }
        }
        // The things that wait on a story flag: a point for each rule,
        // after the others (whose numbers stay as they were), which the
        // game makes only while the rule holds.
        let mut rules: Vec<&Rule> = Vec::new();
        for (i, t) in self.things.iter().enumerate() {
            if placed(t) && !t.rule.is_empty() && !self.comes(i) && !rules.contains(&&t.rule) {
                rules.push(&t.rule);
            }
        }
        for rule in rules {
            let entities: Vec<Vec<(&str, String)>> = self
                .things
                .iter()
                .enumerate()
                .filter(|(i, t)| placed(t) && t.rule == *rule && !self.comes(*i))
                .map(|(i, t)| entity(i, t))
                .collect();
            head(&mut out, 0, point, [0, 0, 0, 0]);
            list(&mut out, "Entities", &entities);
            out.push_str(
                "  EventActivators: []\n  WalkPath: []\n  ReturnParameters: []\n  Signals: []\n",
            );
            story.points.push((point as u16, rule.clone()));
            point += 1;
        }
        // The enemies that come as Sora nears them: a group point for each
        // lot standing together, as the game's own rooms have them (type 2,
        // its entities of spawn type 2, a zone around their places: `tt07`'s
        // `b_00`). They are the last points, so the others keep their
        // numbers.
        for lot in self.groups() {
            let entities: Vec<Vec<(&str, String)>> = lot
                .iter()
                .enumerate()
                .map(|(n, &i)| {
                    let mut fields = entity(i, &self.things[i]);
                    for f in &mut fields {
                        if f.0 == "SpawnType" {
                            f.1 = "2".into();
                        }
                    }
                    // (The point waits a record's delay once it is made:
                    // one comes a moment after another.)
                    if n + 1 < lot.len() {
                        fields.push(("SpawnDelay", GROUP_DELAY.to_string()));
                    }
                    fields
                })
                .collect();
            head(&mut out, 2, point, [0, 0, 0, 0]);
            list(&mut out, "Entities", &entities);
            out.push_str("  EventActivators:\n");
            let (at, size) = self.group_zone(&lot);
            activator(&mut out, 0, 0, at, size, 0., [0, 0]);
            out.push_str("  WalkPath: []\n  ReturnParameters: []\n  Signals: []\n");
            let rule = &self.things[lot[0]].rule;
            if !rule.is_empty() {
                story.points.push((point as u16, rule.clone()));
            }
            point += 1;
        }
        (out, story)
    }

    /// The area's settings as OpenKH's areadatascript commands.
    pub fn settings_text(&self) -> String {
        let mut out = String::new();
        if let Some(p) = &self.party {
            out.push_str(&format!("Party {p}\n"));
        }
        if let Some([field, battle]) = self.music {
            out.push_str(&format!("Bgm {field} {battle}\n"));
        }
        if let Some(n) = self.battle_level {
            out.push_str(&format!("BattleLevel {n}\n"));
        }
        if let Some((id, name)) = &self.mission {
            out.push_str(&format!("Mission {id} \"{name}\"\n"));
        }
        out
    }

    /// The doors into other worlds: each its signal, and the world, room
    /// and entrance it leads to.
    pub fn jumps(&self) -> Vec<(i64, String, i64, i64)> {
        self.things
            .iter()
            .filter(|t| t.kind == ThingKind::Door)
            .filter_map(|t| Some((t.to_world.clone()?, t.to, t.entrance)))
            .enumerate()
            .map(|(k, (world, to, entrance))| (JUMP_SIGNAL + k as i64, world, to, entrance))
            .collect()
    }

    /// What goes at the end of every program of the room's `evt` script:
    /// the settings, and an entry for each door into another world (its
    /// signal's jump, as the game's own rooms write theirs).
    pub fn event_text(&self) -> String {
        let mut out = self.settings_text();
        for (signal, world, to, entrance) in self.jumps() {
            // The world map: the game's jump of type 4, which names the
            // world left.
            if world == WORLD_MAP {
                out.push_str(&format!(
                    "AreaSettings {signal} -1\n\tSetJump Type 4 World {} Area 0 Entrance 0 LocalSet 0 FadeType 1\n\tSetPartyMenu 0\n",
                    self.world.to_ascii_uppercase()
                ));
                continue;
            }
            out.push_str(&format!(
                "AreaSettings {signal} -1\n\tSetJump Type 1 World {} Area {to} Entrance {entrance} LocalSet 0 FadeType 1\n\tSetPartyMenu 0\n",
                world.to_ascii_uppercase()
            ));
        }
        out
    }

    /// What goes at the end of every program of the room's `map` script.
    pub fn map_text(&self) -> String {
        let mut out = String::new();
        if !self.spawn_yaml().is_empty() {
            out.push_str(&format!("Spawn \"{}\"\n", self.set));
        }
        // The layers as the room is entered.
        for (group, shown) in &self.layers {
            out.push_str(&format!(
                "{} {group}\n",
                if *shown {
                    "VisibilityOn"
                } else {
                    "VisibilityOff"
                }
            ));
        }
        out + &self.settings_text()
    }

    /// The `trsr` rows of its chests as OpenKH's list YAML (a map by id),
    /// numbered as `own_chests`.
    pub fn treasure_yaml(&self) -> String {
        self.treasure_yaml_of(&self.own_chests())
    }

    /// The `trsr` rows of its chests, numbered as `chests` says.
    pub fn treasure_yaml_of(&self, chests: &[ChestNumbers]) -> String {
        let mut out = String::new();
        for (t, c) in self
            .things
            .iter()
            .filter(|t| t.kind == ThingKind::Chest)
            .zip(chests)
        {
            out.push_str(&format!(
                "{id}:\n  Id: {id}\n  ItemId: {}\n  Type: 0\n  World: {}\n  Room: {}\n  RoomChestIndex: {}\n  EventId: 0\n  OverallChestIndex: {}\n",
                t.item,
                self.world_index(),
                self.area,
                c.place,
                c.bit,
                id = c.id,
            ));
        }
        out
    }

    /// Every change the game makes for it: each file's path and change.
    /// `what` names it in the game's messages.
    pub fn edits(&self, what: &str) -> Vec<(String, Change)> {
        let made = |name: &str, text: String| Source::Made {
            name: format!("{what} ({name})"),
            bytes: Arc::new(text.into_bytes()),
        };
        let mut out = Vec::new();
        let mut ard = Vec::new();
        // The chests' numbers, handed out among every mod read.
        let chests = self.chests(what, &mut numbers());
        let spawn = self.spawn_yaml_of(&chests);
        if !spawn.is_empty() {
            ard.push(BarEdit {
                name: self.set.clone(),
                index: 0,
                entry_type: 12,
                content: Change::Lists(vec![(made("spawn set", spawn), "spawnpoint".into())]),
            });
        }
        // The room's own exits shut, set by set (`spawnexits`).
        for set in &self.close_exits {
            ard.push(BarEdit {
                name: set.clone(),
                index: 0,
                entry_type: 12,
                content: Change::Lists(vec![(
                    made("closed exits", "Exits: shut\n".to_owned()),
                    "spawnexits".into(),
                )]),
            });
        }
        let map = self.map_text();
        let settings = self.settings_text();
        let events = self.event_text();
        if self.new {
            // A new room has no programs to add to: it gets program 0 of
            // each script, the one a room nobody has set a program for runs.
            for (group, text) in [("map", &map), ("btl", &settings), ("evt", &events)] {
                ard.push(BarEdit {
                    name: group.into(),
                    index: 0,
                    entry_type: 13,
                    content: Change::Scripts(vec![made(group, format!("Program 0\n{text}"))]),
                });
            }
        } else {
            if !map.is_empty() {
                ard.push(BarEdit {
                    name: "map".into(),
                    index: 0,
                    entry_type: 13,
                    content: Change::AreaAppend(vec![made("map script", map)]),
                });
            }
            for (group, text) in [("btl", &settings), ("evt", &events)] {
                if !text.is_empty() {
                    ard.push(BarEdit {
                        name: group.into(),
                        index: 0,
                        entry_type: 13,
                        content: Change::AreaAppend(vec![made(group, text.clone())]),
                    });
                }
            }
        }
        if !ard.is_empty() {
            out.push((self.ard(), Change::Bar(ard)));
        }
        // What the room says about story flags, for the running game.
        let story = self.story_of(&chests);
        if !story.is_empty() {
            out.push((
                self.ard(),
                Change::MadeStory {
                    world: self.world_index(),
                    area: self.area,
                    room: Arc::new(story),
                },
            ));
        }
        // What its people say: their talk scripts in an entry of the room's
        // own in the world's talk file, and the words in the world's
        // message file (a message for each window, numbered by the room,
        // the person and the window).
        let mut talks = Vec::new();
        let mut words = Vec::new();
        for (k, t) in self
            .things
            .iter()
            .filter(|t| !t.says.is_empty())
            .enumerate()
        {
            let first = (usize::from(self.area) * SAYS_PEOPLE + k) * SAYS_LINES + 1;
            let ids: Vec<u16> = (0..t.says.len())
                .map(|line| (first + line) as u16)
                .collect();
            words.extend(ids.iter().copied().zip(t.says.iter().cloned()));
            talks.push((t.talk as u16, ids));
        }
        if !talks.is_empty() {
            out.push((
                format!("libretto-{}.bar", self.world),
                Change::Bar(vec![BarEdit {
                    name: format!("r{:02}", self.area),
                    index: 0,
                    entry_type: 2,
                    content: Change::Replace(Source::Made {
                        name: format!("{what} (what its people say)"),
                        bytes: Arc::new(talk_entry(&talks)),
                    }),
                }]),
            ));
            out.push((
                format!("msg/us/{}.bar", self.world),
                Change::Bar(vec![BarEdit {
                    name: self.world.clone(),
                    index: 0,
                    entry_type: 2,
                    content: Change::Messages(vec![(
                        made("its people's words", crate::tables::messages_yaml(&words)),
                        "en".into(),
                    )]),
                }]),
            ));
        }
        let treasures = self.treasure_yaml_of(&chests);
        let mut system = Vec::new();
        if self.new {
            system.push(BarEdit {
                name: "arif".into(),
                index: 0,
                entry_type: 2,
                content: Change::Lists(vec![(made("room row", self.arif_yaml()), "arif".into())]),
            });
        }
        if !treasures.is_empty() {
            system.push(BarEdit {
                name: "trsr".into(),
                index: 0,
                entry_type: 2,
                content: Change::Lists(vec![(made("chests", treasures), "trsr".into())]),
            });
        }
        if !system.is_empty() {
            out.push(("03system.bin".into(), Change::Bar(system)));
        }
        if self.new
            && let Some((id, _)) = &self.name
        {
            // The room's place name: its message in the world's row of
            // rooms (`place.bin`; the second number is how far the table's
            // end is, as the game's own last row has it).
            out.push((
                "msg/us/place.bin".into(),
                Change::Bar(vec![BarEdit {
                    name: self.world.clone(),
                    index: 0,
                    entry_type: 2,
                    content: Change::Lists(vec![(
                        made(
                            "place name",
                            format!("- Index: {}\n  MessageId: {id}\n  Padding: 4\n", self.area),
                        ),
                        "place".into(),
                    )]),
                }]),
            ));
        }
        if let Some((id, text)) = &self.name {
            out.push((
                "msg/us/sys.bar".into(),
                Change::Bar(vec![BarEdit {
                    name: "sys".into(),
                    index: 0,
                    entry_type: 2,
                    content: Change::Messages(vec![(
                        // (`place.bin` names the message with its high
                        // bit set; the message file holds it without.)
                        made(
                            "room name",
                            crate::tables::messages_yaml(&[(*id & 0x7fff, text.clone())]),
                        ),
                        "en".into(),
                    )]),
                }]),
            ));
        }
        // (The table has an entry for each world of the game, found by its
        // place: a made world has none, and its rooms' programs are the
        // rooms' own.)
        if !self.localset.is_empty() && data::worlds::of_game(self.world_index()) {
            let mut yaml = String::new();
            for p in &self.localset {
                yaml.push_str(&format!("- ProgramId: {p}\n  MapNumber: {}\n", self.area));
            }
            out.push((
                "07localset.bin".into(),
                // Every entry is named `loca`: the world's is found by its
                // place, the world's index.
                Change::Bar(vec![BarEdit {
                    name: String::new(),
                    index: usize::from(self.world_index()),
                    entry_type: 2,
                    content: Change::Lists(vec![(made("localset", yaml), "localset".into())]),
                }]),
            ));
        }
        if let Some(row) = &self.sound {
            let mut yaml = format!("- Index: {}\n", self.area);
            for key in SOUND_FIELDS {
                let n = row.get(key).and_then(Value::as_i64).unwrap_or(0);
                yaml.push_str(&format!("  {key}: {n}\n"));
            }
            out.push((
                "12soundinfo.bar".into(),
                Change::Bar(vec![BarEdit {
                    name: self.world.clone(),
                    index: 0,
                    entry_type: 2,
                    content: Change::Lists(vec![(made("sound", yaml), "soundinfo".into())]),
                }]),
            ));
        }
        out
    }
}

/// A float as YAML text.
fn float(v: f32) -> String {
    let v = if v == 0. { 0. } else { v };
    format!("{v}")
}

/// A spawn point's header lines.
fn head(out: &mut String, kind: u8, id: i64, teleport: [u8; 4]) {
    out.push_str(&format!(
        "- Type: {kind}\n  Flag: 0\n  Id: {id}\n  Teleport:\n    Place: {}\n    Door: {}\n    World: {}\n    Unknown: {}\n  Unk20: 0\n  Unk24: 0\n",
        teleport[0], teleport[1], teleport[2], teleport[3]
    ));
}

/// A list of records under `key`.
fn list(out: &mut String, key: &str, records: &[Vec<(&str, String)>]) {
    if records.is_empty() {
        out.push_str(&format!("  {key}: []\n"));
        return;
    }
    out.push_str(&format!("  {key}:\n"));
    for rec in records {
        for (n, (field, value)) in rec.iter().enumerate() {
            out.push_str(if n == 0 { "  - " } else { "    " });
            out.push_str(&format!("{field}: {value}\n"));
        }
    }
}

/// One zone (event activator) standing on `at`, `size` across, under an
/// `EventActivators:` line. `option` is what an exit's zone is for (0 the
/// way through, 1 where the destination's name is said). `groups` are the
/// background groups it shows and hides (each its number and one; 0 none).
fn activator(
    out: &mut String,
    shape: i64,
    option: u8,
    at: [f32; 3],
    size: [f32; 3],
    turn: f32,
    groups: [u8; 2],
) {
    let half = size.map(|s| s.abs() / 2.);
    out.push_str(&format!(
        "  - Shape: {shape}\n    Option: {option}\n    PositionX: {}\n    PositionY: {}\n    PositionZ: {}\n    ScaleX: {}\n    ScaleY: {}\n    ScaleZ: {}\n    RotationX: 0\n    RotationY: {}\n    RotationZ: 0\n    Flags: 0\n    Type: 0\n    OnBgGroup: {}\n    OffBgGroup: {}\n",
        float(at[0]),
        float(-(at[1] + half[1])),
        float(-at[2]),
        float(half[0]),
        float(half[1]),
        float(half[2]),
        float(-turn.to_radians()),
        groups[0],
        groups[1],
    ));
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A recipe's things, boxes and settings become a spawn set the game's
    /// writer takes and reads back, and the script lines its compiler takes.
    #[test]
    fn an_area_becomes_a_spawn_set_and_script_lines() {
        let recipe: Value = serde_json::from_str(
            r#"{"name": "Test", "replaces": "map/tt05.map", "area": {
                "things": [
                    {"kind": "enemy", "object": 566, "at": [0, 0, 300], "turn": 180},
                    {"kind": "chest", "object": 100, "at": [200, 10, 0], "item": 1},
                    {"kind": "door", "to": 6, "at": [0, 0, -900]}
                ],
                "boxes": [{"at": [0, 0, 0], "signal": 16}],
                "paths": [{"walker": 0, "points": [[0, 0, 0], [100, 0, 0]]}],
                "party": "W_FRIEND", "music": [52, 53], "battle_level": 10}}"#,
        )
        .unwrap();
        let area = read(&recipe).unwrap().unwrap();
        assert_eq!(area.room(), "tt05");
        let yaml = data::yaml_subset::parse(&area.spawn_yaml()).unwrap();
        let bytes = data::game_lists::patch("spawnpoint", &[], &yaml).unwrap();
        let set = data::ard::spawn_set(&bytes).unwrap();
        assert_eq!(set.points.len(), 3);
        assert_eq!(set.points[0].entities.len(), 2);
        assert_eq!(set.points[0].entities[0].object, 566);
        assert_eq!(set.points[0].entities[1].arg1, FIRST_CHEST as u32);
        assert_eq!(set.points[0].walk_paths[0].points.len(), 2);
        assert_eq!(set.points[1].kind, 1);
        assert_eq!(set.points[1].exit_area(), 6);
        assert_eq!(set.points[2].kind, 3);
        assert_eq!(set.points[2].header_word(), 16);
        let programs =
            data::area_script_write::compile(&format!("Program 1\n{}", area.map_text())).unwrap();
        assert_eq!(programs.len(), 1);
        let trsr = data::yaml_subset::parse(&area.treasure_yaml()).unwrap();
        assert!(trsr.get("60000").is_some());
    }
}

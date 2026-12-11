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
//!   spawn script YAML (`spawnpoint`, `data::game_lists`);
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
use crate::recipe::Problem;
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
    "ZZ", "EndofSea", "TwilightTown", "DestinyIsland", "HollowBastion", "BeastsCastle",
    "OlympusColiseum", "Agrabah", "TheLandOfDragons", "100AcreWood", "PrideLand", "Atlantica",
    "DisneyCastle", "TimelessRiver", "HalloweenTown", "WorldMap", "PortRoyal", "SpaceParanoids",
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
    /// A chest's item and its `trsr` id.
    pub item: i64,
    pub treasure: Option<i64>,
    /// A door's destination area (same world) and entrance, and its box.
    /// An entrance's own number is `entrance` too.
    pub to: i64,
    pub entrance: i64,
    pub size: [f32; 3],
}

/// A box that raises a signal.
#[derive(Clone, Debug, PartialEq)]
pub struct Zone {
    pub at: [f32; 3],
    pub size: [f32; 3],
    pub turn: f32,
    /// 0 box, 1 cylinder.
    pub shape: i64,
    pub signal: i64,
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
/// to 63 (`ROOMS`): the game keeps that many places for a world's rooms.
pub fn room_of(text: &str) -> Option<(String, u8)> {
    let room = text.trim().trim_start_matches("map/").trim_end_matches(".map");
    let (code, n) = room.split_at_checked(2)?;
    let code = code.to_ascii_lowercase();
    if !WORLDS.contains(&code.as_str()) {
        return None;
    }
    let n: u8 = n.parse().ok()?;
    (n < ROOMS).then_some((code, n))
}

/// The recipe's `area` block, read (none: the recipe has none).
pub fn read(recipe: &Value) -> Result<Option<Area>, Problem> {
    let Some(a) = recipe.get("area").filter(|a| !a.is_null()) else {
        return Ok(None);
    };
    if !a.is_object() {
        return Err(problem("area", "is not a block", "{ \"room\": \"tt05\", ... }"));
    }
    let room = a
        .get("room")
        .and_then(Value::as_str)
        .or_else(|| recipe.get("replaces").and_then(Value::as_str))
        .ok_or_else(|| problem("area.room", "is missing", "a room such as \"tt05\""))?;
    let (world, area) = room_of(room).ok_or_else(|| {
        problem(
            "area.room",
            "is not a room: a world's code and a room number from 00 to 63",
            "\"tt05\"",
        )
    })?;
    let new = a.get("new").and_then(Value::as_bool).unwrap_or(false);
    let set = a.get("set").and_then(Value::as_str).unwrap_or(SET).to_owned();
    if set.is_empty() || set.len() > 4 || !set.is_ascii() {
        return Err(problem("area.set", "is not a name of four letters", "\"xm00\""));
    }
    let list = |key: &str| a.get(key).and_then(Value::as_array).cloned().unwrap_or_default();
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
        things.push(Thing {
            kind,
            object,
            at: three(t.get("at"), &at("at"), [0.; 3])?,
            turn: number(t.get("turn"), &at("turn"), 0.)? as f32,
            talk: whole(t.get("talk"), &at("talk"), 0, [0, 0xffff])?,
            item: whole(t.get("item"), &at("item"), 0, [0, 0xffff])?,
            treasure: match t.get("treasure") {
                None | Some(Value::Null) => None,
                v => Some(whole(v, &at("treasure"), 0, [1, 0xffff])?),
            },
            to: whole(t.get("to"), &at("to"), 0, [0, i64::from(ROOMS) - 1])?,
            entrance: whole(t.get("entrance"), &at("entrance"), 0, [0, 255])?,
            size: three(t.get("size"), &at("size"), [300., 250., 120.])?,
        });
    }
    let mut boxes = Vec::new();
    for (i, z) in list("boxes").iter().enumerate() {
        let at = |key: &str| format!("area.boxes[{i}].{key}");
        boxes.push(Zone {
            at: three(z.get("at"), &at("at"), [0.; 3])?,
            size: three(z.get("size"), &at("size"), [400., 250., 400.])?,
            turn: number(z.get("turn"), &at("turn"), 0.)? as f32,
            shape: whole(z.get("shape"), &at("shape"), 0, [0, 1])?,
            signal: whole(z.get("signal"), &at("signal"), 0, [0, 0xffff])?,
        });
    }
    let mut paths = Vec::new();
    for (i, p) in list("paths").iter().enumerate() {
        let field = format!("area.paths[{i}]");
        let walker = match p.get("walker") {
            None | Some(Value::Null) => None,
            v => Some(whole(v, &format!("{field}.walker"), 0, [0, things.len() as i64 - 1])? as usize),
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
            return Err(problem("area.party", "is not a party setting", &PARTY.join(", ")));
        }
    };
    let music = match a.get("music") {
        None | Some(Value::Null) => None,
        Some(Value::Array(m)) if m.len() == 2 => Some([
            whole(m.first(), "area.music[0]", 0, [0, 0xffff])?,
            whole(m.get(1), "area.music[1]", 0, [0, 0xffff])?,
        ]),
        Some(_) => return Err(problem("area.music", "is not two numbers", "[field, battle]")),
    };
    let battle_level = match a.get("battle_level") {
        None | Some(Value::Null) => None,
        v => Some(whole(v, "area.battle_level", 0, [0, 99])?),
    };
    let mission = match a.get("mission") {
        None | Some(Value::Null) => None,
        Some(m) => {
            let name = m.get("name").and_then(Value::as_str).unwrap_or("").to_owned();
            if name.len() > 31 || !name.is_ascii() || name.contains('"') {
                return Err(problem(
                    "area.mission.name",
                    "is not a mission file name",
                    "up to 31 letters, such as \"TT05_MS101\"",
                ));
            }
            Some((whole(m.get("id"), "area.mission.id", 0, [0, i32::MAX as i64])?, name))
        }
    };
    let name = match a.get("name") {
        None | Some(Value::Null) => None,
        Some(n) => {
            let text = n.get("text").and_then(Value::as_str).unwrap_or("").to_owned();
            // A new room's name has a message kept for it.
            let id = if new && n.get("id").is_none_or(Value::is_null) {
                let index = WORLDS.iter().position(|w| *w == world).unwrap_or(0) as i64;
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
        localset.push(whole(Some(p), &format!("area.localset[{i}]"), 0, [0, 0xffff])?);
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
                whole(Some(value), &format!("area.sound.{key}"), 0, [-32768, 32767])?;
            }
            Some(row.clone())
        }
        Some(_) => return Err(problem("area.sound", "is not a block", "{ \"Reverb\": 30, ... }")),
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
    }))
}

impl Area {
    /// `tt05`.
    pub fn room(&self) -> String {
        format!("{}{:02}", self.world, self.area)
    }

    /// The room's archive.
    pub fn ard(&self) -> String {
        format!("ard/us/{}.ard", self.room())
    }

    pub fn world_index(&self) -> u8 {
        WORLDS.iter().position(|w| *w == self.world).unwrap_or(0) as u8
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
            WORLD_NAMES[usize::from(self.world_index())],
            self.area
        );
        for _ in 0..8 {
            out.push_str(&format!("    - BgmField: {field}\n      BgmBattle: {battle}\n"));
        }
        out.push_str("    Voice: 0\n    NavigationMapItem: 255\n    Command: 0\n");
        out
    }

    /// The spawn set as OpenKH's spawn script YAML.
    pub fn spawn_yaml(&self) -> String {
        let mut out = String::new();
        let mut point = FIRST_POINT;
        // Everything but the doors, on one point that is always made.
        let mut chest = FIRST_CHEST;
        let mut entities = Vec::new();
        for (i, t) in self.things.iter().enumerate() {
            if matches!(t.kind, ThingKind::Door | ThingKind::Entrance) {
                continue;
            }
            let mut fields = vec![
                ("ObjectId", t.object.to_string()),
                ("PositionX", float(t.at[0])),
                ("PositionY", float(-t.at[1])),
                ("PositionZ", float(-t.at[2])),
                ("RotationX", "0".into()),
                ("RotationY", float(std::f32::consts::PI - t.turn.to_radians())),
                ("RotationZ", "0".into()),
                ("SpawnType", "0".into()),
                ("SpawnArgument", "0".into()),
                ("Serial", Self::serial(i).to_string()),
            ];
            if t.kind == ThingKind::Chest {
                fields.push(("Argument1", chest.to_string()));
                chest += 1;
            }
            if t.kind == ThingKind::Person && t.talk != 0 {
                fields.push(("ReactionCommand", t.talk.to_string()));
            }
            entities.push(fields);
        }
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
            out.push_str("  EventActivators: []\n  WalkPath: []\n  ReturnParameters: []\n  Signals: []\n");
            point += 1;
        }
        // Each door: an exit point with its box.
        for t in self.things.iter().filter(|t| t.kind == ThingKind::Door) {
            head(&mut out, 1, point, [t.to as u8, t.entrance as u8, 0, 0]);
            out.push_str("  Entities: []\n");
            activator(&mut out, 0, t.at, t.size, t.turn);
            out.push_str("  WalkPath: []\n  ReturnParameters: []\n  Signals: []\n");
            point += 1;
        }
        // Each box: a point that raises its signal.
        for z in &self.boxes {
            let s = z.signal.to_le_bytes();
            head(&mut out, 3, point, [s[0], s[1], s[2], s[3]]);
            out.push_str("  Entities: []\n");
            activator(&mut out, z.shape, z.at, z.size, z.turn);
            out.push_str("  WalkPath: []\n  ReturnParameters: []\n  Signals: []\n");
            point += 1;
        }
        out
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

    /// What goes at the end of every program of the room's `map` script.
    pub fn map_text(&self) -> String {
        let mut out = String::new();
        if !self.spawn_yaml().is_empty() {
            out.push_str(&format!("Spawn \"{}\"\n", self.set));
        }
        out + &self.settings_text()
    }

    /// The `trsr` rows of its chests as OpenKH's list YAML (a map by id).
    pub fn treasure_yaml(&self) -> String {
        let mut out = String::new();
        let mut chest = FIRST_CHEST;
        let mut id = FIRST_TREASURE;
        for t in self.things.iter().filter(|t| t.kind == ThingKind::Chest) {
            let own = t.treasure.unwrap_or(id);
            id += 1;
            out.push_str(&format!(
                "{own}:\n  Id: {own}\n  ItemId: {}\n  Type: 0\n  World: {}\n  Room: {}\n  RoomChestIndex: {chest}\n  EventId: 0\n  OverallChestIndex: 0\n",
                t.item,
                self.world_index(),
                self.area
            ));
            chest += 1;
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
        let spawn = self.spawn_yaml();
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
                    made("closed exits", "Exits: shut
".to_owned()),
                    "spawnexits".into(),
                )]),
            });
        }
        let map = self.map_text();
        let settings = self.settings_text();
        if self.new {
            // A new room has no programs to add to: it gets program 0 of
            // each script, the one a room nobody has set a program for runs.
            for (group, text) in [("map", &map), ("btl", &settings), ("evt", &settings)] {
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
            if !settings.is_empty() {
                for group in ["btl", "evt"] {
                    ard.push(BarEdit {
                        name: group.into(),
                        index: 0,
                        entry_type: 13,
                        content: Change::AreaAppend(vec![made(group, settings.clone())]),
                    });
                }
            }
        }
        if !ard.is_empty() {
            out.push((self.ard(), Change::Bar(ard)));
        }
        let treasures = self.treasure_yaml();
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
        if !self.localset.is_empty() {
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

/// One zone (event activator) standing on `at`, `size` across.
fn activator(out: &mut String, shape: i64, at: [f32; 3], size: [f32; 3], turn: f32) {
    let half = size.map(|s| s.abs() / 2.);
    out.push_str(&format!(
        "  EventActivators:\n  - Shape: {shape}\n    Option: 0\n    PositionX: {}\n    PositionY: {}\n    PositionZ: {}\n    ScaleX: {}\n    ScaleY: {}\n    ScaleZ: {}\n    RotationX: 0\n    RotationY: {}\n    RotationZ: 0\n    Flags: 0\n    Type: 0\n    OnBgGroup: 0\n    OffBgGroup: 0\n",
        float(at[0]),
        float(-(at[1] + half[1])),
        float(-at[2]),
        float(half[0]),
        float(half[1]),
        float(half[2]),
        float(-turn.to_radians()),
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
        let programs = data::area_script_write::compile(&format!("Program 1\n{}", area.map_text()))
            .unwrap();
        assert_eq!(programs.len(), 1);
        let trsr = data::yaml_subset::parse(&area.treasure_yaml()).unwrap();
        assert!(trsr.get("60000").is_some());
    }
}

//! Story flags of made worlds (Mythril Studio's rooms and worlds): what a
//! mod's rooms remember of what the player did, and what waits on it.
//! [rewrite design: the original keeps its story flags in the save, 256 a
//! world for its 19 worlds; a made world's flags have no room there]
//!
//! A flag is a made world's own, named by the world and the flag
//! (`"gate_open"` in a recipe of that world, `"sky_port:gate_open"` from
//! another's), or one of the game's by its number (`"game:5123"`, read
//! only). A made world's flags are set by its rooms (`sets` on a chest, a
//! person or a box) and kept by name beside the saves, so they hold whatever
//! number the world has in a run.
//!
//! A rule (`after`, `until`) holds once its `after` flag is set and while
//! its `until` flag is not. The mods' rooms hand their rules over as the
//! mods are read ([`add_room`], [`set_world`]); the running game asks them
//! back by room: which spawn points stand ([`point_shown`]), which doors are
//! shut ([`door_shut`], [`jump_shut`]), which worlds stand on the world map
//! ([`world_open`]), and which flag a chest, a talk or a box sets.

use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::RwLock;

/// What the game says at a shut door whose recipe gives no words.
pub const SHUT: &str = "The way is shut.";

/// The longest a shut door's words are.
pub const MOST_SHUT: usize = 80;

/// The longest name of a flag.
pub const MOST_NAME: usize = 32;

/// A story flag.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Flag {
    /// A made world's own, by the world's name and the flag's.
    Made { world: String, name: String },
    /// One of the game's, by its number (`area::progress`).
    Game(u32),
}

fn name_ok(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= MOST_NAME
        && name
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_' || b == b'-')
}

/// A flag as a recipe names it, in a room of `world`: `"name"` (that
/// world's own), `"world:name"` (another world's) or `"game:<number>"`.
pub fn flag(text: &str, world: &str) -> Result<Flag, String> {
    let (of, name) = text.split_once(':').unwrap_or((world, text));
    if of == "game" {
        let number = name.strip_prefix("0x").map_or_else(
            || name.parse::<u32>().ok(),
            |hex| u32::from_str_radix(hex, 16).ok(),
        );
        return number
            .filter(|n| *n < 19 * 0x400)
            .map(Flag::Game)
            .ok_or_else(|| format!("{text} is not one of the game's story flags by its number"));
    }
    if !name_ok(name) {
        return Err(format!(
            "{name} is not a flag's name (small letters, digits, _ and -, {MOST_NAME} at most)"
        ));
    }
    if of.is_empty() {
        return Err(format!("{text} names no world before its colon"));
    }
    Ok(Flag::Made {
        world: of.to_owned(),
        name: name.to_owned(),
    })
}

/// A flag a room sets: one of a made world's own.
pub fn set_flag(text: &str, world: &str) -> Result<Flag, String> {
    match flag(text, world)? {
        Flag::Game(_) => Err("a mod's room does not set the game's own story flags".to_owned()),
        made => Ok(made),
    }
}

/// When something stands or is open: once `after` is set, and while `until`
/// is not.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Rule {
    pub after: Option<Flag>,
    pub until: Option<Flag>,
}

impl Rule {
    pub fn is_empty(&self) -> bool {
        self.after.is_none() && self.until.is_none()
    }
}

/// The rule of a recipe's object (`"after": "gate_open"`, `"until": ...`),
/// in a room of `world`. The error names the field.
pub fn rule(v: &Value, world: &str) -> Result<Rule, (&'static str, String)> {
    let one = |key: &'static str| -> Result<Option<Flag>, (&'static str, String)> {
        match v.get(key) {
            None | Some(Value::Null) => Ok(None),
            Some(Value::String(text)) if text.trim().is_empty() => Ok(None),
            Some(Value::String(text)) => flag(text.trim(), world).map(Some).map_err(|e| (key, e)),
            Some(_) => Err((key, "is not a flag's name".to_owned())),
        }
    };
    Ok(Rule {
        after: one("after")?,
        until: one("until")?,
    })
}

/// The flag a recipe's object sets (`"sets": "gate_open"`).
pub fn sets(v: &Value, world: &str) -> Result<Option<Flag>, (&'static str, String)> {
    match v.get("sets") {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(text)) if text.trim().is_empty() => Ok(None),
        Some(Value::String(text)) => set_flag(text.trim(), world)
            .map(Some)
            .map_err(|e| ("sets", e)),
        Some(_) => Err(("sets", "is not a flag's name".to_owned())),
    }
}

/// What one room says about flags.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Room {
    /// Spawn points (by their id) that stand by a rule.
    pub points: Vec<(u16, Rule)>,
    /// Exits by the room they lead to (world, room) that open by a rule,
    /// and what the game says while one is shut (empty: [`SHUT`]).
    pub doors: Vec<((u8, u8), Rule, String)>,
    /// Jumps (into another world, onto the world map) by their signal.
    pub jumps: Vec<(i64, Rule, String)>,
    /// The flag a chest sets when opened, by the save bit that remembers it.
    pub chests: Vec<(u16, Flag)>,
    /// The flag a talk sets when it ends, by the talk's number.
    pub talks: Vec<(u16, Flag)>,
    /// The flag a box sets when Sora walks in, by its point's id.
    pub boxes: Vec<(u16, Flag)>,
}

impl Room {
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }
}

#[derive(Default)]
struct Rules {
    points: HashMap<(u8, u8, u16), Rule>,
    doors: HashMap<(u8, u8, u8, u8), (Rule, String)>,
    jumps: HashMap<(u8, u8, i64), (Rule, String)>,
    worlds: HashMap<u8, Rule>,
    chests: HashMap<u16, Flag>,
    talks: HashMap<(u8, u8, u16), Flag>,
    boxes: HashMap<(u8, u8, u16), Flag>,
}

static RULES: RwLock<Option<Rules>> = RwLock::new(None);
static FLAGS: RwLock<BTreeMap<String, BTreeSet<String>>> = RwLock::new(BTreeMap::new());

fn rules<T>(f: impl FnOnce(&Rules) -> T) -> Option<T> {
    RULES.read().ok().and_then(|r| r.as_ref().map(f))
}

fn rules_mut(f: impl FnOnce(&mut Rules)) {
    if let Ok(mut r) = RULES.write() {
        f(r.get_or_insert_with(Rules::default));
    }
}

/// Forgets what the rooms said (the mods are read again); the worlds'
/// own rules stay.
pub fn clear_rooms() {
    if let Ok(mut r) = RULES.write()
        && let Some(rules) = r.as_mut()
    {
        *rules = Rules {
            worlds: std::mem::take(&mut rules.worlds),
            ..Rules::default()
        };
    }
}

/// A room's rules: room `area` of world `world` (its number in this run).
/// A door's rule met again for the same way out is kept as first given.
pub fn add_room(world: u8, area: u8, room: &Room) {
    if room.is_empty() {
        return;
    }
    rules_mut(|r| {
        for (point, rule) in &room.points {
            r.points.insert((world, area, *point), rule.clone());
        }
        for ((to_world, to_area), rule, says) in &room.doors {
            r.doors
                .entry((world, area, *to_world, *to_area))
                .or_insert_with(|| (rule.clone(), says.clone()));
        }
        for (signal, rule, says) in &room.jumps {
            r.jumps
                .insert((world, area, *signal), (rule.clone(), says.clone()));
        }
        for (bit, flag) in &room.chests {
            if *bit != 0 {
                r.chests.insert(*bit, flag.clone());
            }
        }
        for (talk, flag) in &room.talks {
            r.talks.insert((world, area, *talk), flag.clone());
        }
        for (point, flag) in &room.boxes {
            r.boxes.insert((world, area, *point), flag.clone());
        }
    });
}

/// When a made world stands on the world map.
pub fn set_world(world: u8, rule: Rule) {
    rules_mut(|r| {
        if rule.is_empty() {
            r.worlds.remove(&world);
        } else {
            r.worlds.insert(world, rule);
        }
    });
}

/// Whether a made world's flag is set.
pub fn is_set(world: &str, name: &str) -> bool {
    FLAGS
        .read()
        .is_ok_and(|f| f.get(world).is_some_and(|w| w.contains(name)))
}

/// Sets a made world's flag. True when it was not set before. (One of the
/// game's flags is left as it is: false.)
pub fn raise(flag: &Flag) -> bool {
    let Flag::Made { world, name } = flag else {
        return false;
    };
    FLAGS
        .write()
        .is_ok_and(|mut f| f.entry(world.clone()).or_default().insert(name.clone()))
}

/// Whether `flag` is set; `game` tests one of the game's own.
pub fn test(flag: &Flag, game: &dyn Fn(u32) -> bool) -> bool {
    match flag {
        Flag::Made { world, name } => is_set(world, name),
        Flag::Game(number) => game(*number),
    }
}

/// Whether a rule holds.
pub fn holds(rule: &Rule, game: &dyn Fn(u32) -> bool) -> bool {
    rule.after.as_ref().is_none_or(|f| test(f, game))
        && rule.until.as_ref().is_none_or(|f| !test(f, game))
}

/// The made worlds' flags as the side files keep them: each world's name
/// with its set flags.
pub fn state() -> Value {
    let flags = FLAGS.read().map(|f| f.clone()).unwrap_or_default();
    Value::Object(
        flags
            .into_iter()
            .filter(|(_, set)| !set.is_empty())
            .map(|(world, set)| {
                (
                    world,
                    Value::Array(set.into_iter().map(Value::String).collect()),
                )
            })
            .collect(),
    )
}

/// The flags as [`state`] wrote them, in place of those set now (anything
/// else: none set).
pub fn restore(v: &Value) {
    let mut flags: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for (world, list) in v.as_object().into_iter().flatten() {
        let set: BTreeSet<String> = list
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .filter(|n| name_ok(n))
            .map(str::to_owned)
            .collect();
        if !set.is_empty() {
            flags.insert(world.clone(), set);
        }
    }
    if let Ok(mut f) = FLAGS.write() {
        *f = flags;
    }
}

/// Whether spawn point `point` of a room stands now (one without a rule
/// does).
pub fn point_shown(world: u8, area: u8, point: u16, game: &dyn Fn(u32) -> bool) -> bool {
    rules(|r| {
        r.points
            .get(&(world, area, point))
            .is_none_or(|rule| holds(rule, game))
    })
    .unwrap_or(true)
}

/// Whether a room has a rule for any of its spawn points.
pub fn room_has_points(world: u8, area: u8) -> bool {
    rules(|r| r.points.keys().any(|k| k.0 == world && k.1 == area)).unwrap_or(false)
}

fn shut_words((rule, says): &(Rule, String), game: &dyn Fn(u32) -> bool) -> Option<String> {
    (!holds(rule, game)).then(|| {
        if says.is_empty() {
            SHUT.to_owned()
        } else {
            says.clone()
        }
    })
}

/// When the exit of a room into room `to` (world, room) is shut now: what
/// the game says there.
pub fn door_shut(world: u8, area: u8, to: (u8, u8), game: &dyn Fn(u32) -> bool) -> Option<String> {
    rules(|r| {
        r.doors
            .get(&(world, area, to.0, to.1))
            .and_then(|door| shut_words(door, game))
    })
    .flatten()
}

/// When a room's jump of `signal` is shut now: what the game says there.
pub fn jump_shut(world: u8, area: u8, signal: i64, game: &dyn Fn(u32) -> bool) -> Option<String> {
    rules(|r| {
        r.jumps
            .get(&(world, area, signal))
            .and_then(|door| shut_words(door, game))
    })
    .flatten()
}

/// Whether a made world stands on the world map now.
pub fn world_open(world: u8, game: &dyn Fn(u32) -> bool) -> bool {
    rules(|r| r.worlds.get(&world).is_none_or(|rule| holds(rule, game))).unwrap_or(true)
}

/// The flag the chest remembered by save bit `bit` sets.
pub fn chest_flag(bit: u16) -> Option<Flag> {
    rules(|r| r.chests.get(&bit).cloned()).flatten()
}

/// The flag talk `talk` of a room sets when it ends.
pub fn talk_flag(world: u8, area: u8, talk: u16) -> Option<Flag> {
    rules(|r| r.talks.get(&(world, area, talk)).cloned()).flatten()
}

/// The flag the box of point `point` of a room sets.
pub fn box_flag(world: u8, area: u8, point: u16) -> Option<Flag> {
    rules(|r| r.boxes.get(&(world, area, point)).cloned()).flatten()
}

/// A flag in words, for a log line.
pub fn words(flag: &Flag) -> String {
    match flag {
        Flag::Made { world, name } => format!("{world}:{name}"),
        Flag::Game(number) => format!("game:{number}"),
    }
}

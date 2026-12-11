//! A world recipe (`create/worlds/<name>.json`): rooms of a mod kept
//! together as one world, how they lead to each other and which of them is
//! the first.
//!
//! ```json
//! {
//!   "name": "Sky Port",
//!   "id": "skyport",
//!   "host": "tt",
//!   "first": "yard",
//!   "rooms": [
//!     { "map": "yard", "card": [80, 60] },
//!     { "map": "backlot", "card": [420, 60] },
//!     { "map": "sandlot", "card": [80, 320] }
//!   ]
//! }
//! ```
//!
//! - `rooms` names map recipes of the mod (`create/maps/<map>.json`): rooms
//!   the mod makes (`"new": true` in their `area` block) and rooms of the
//!   game the mod adds to, which is how a door of the game leads into the
//!   world and back. `card` is where the room's card lies on Mythril
//!   Studio's map of the world; the game does not read it.
//! - The rooms lead to each other by their own doors (`area.things`, kind
//!   `door`): the world recipe holds none of that, it is read from the map
//!   recipes ([`facts`]).
//! - `first` is the room a visit to the world starts in.
//! - `id` is the world's own name, by which mods and saves know it. `host`
//!   is the world of the game whose spare room numbers the made rooms take.
//!
//! [`check`] says what would go wrong in play: an exit that leads nowhere,
//! a room nothing leads to, more rooms than a world holds.

use crate::area::{self, ThingKind};
use crate::recipe::Problem;
use serde_json::Value;

/// The folder of a mod's world recipes.
pub const WORLDS: &str = "create/worlds";

/// The most rooms one world holds (the game keeps 64 places for a world's
/// rooms).
pub const ROOMS_MOST: usize = area::ROOMS as usize;

/// One room of a world: its map recipe's file name without `.json`, and its
/// card's place.
#[derive(Clone, Debug, PartialEq)]
pub struct Room {
    pub map: String,
    pub card: [f32; 2],
}

/// A world recipe, read.
#[derive(Clone, Debug, PartialEq)]
pub struct World {
    pub name: String,
    /// The world's own name: lower-case letters, digits and `_`.
    pub id: String,
    /// The game world whose spare room numbers its made rooms take.
    pub host: String,
    pub first: Option<String>,
    pub rooms: Vec<Room>,
}

fn problem(field: &str, what: &str, expected: &str) -> Problem {
    Problem::new(field, what, expected)
}

/// A name as a world's own name: lower-case letters and digits, `_` for
/// what else there is, at most 16 long; `world` when nothing is left.
pub fn id_of(name: &str) -> String {
    let mut out = String::new();
    for c in name.chars() {
        if c.is_ascii_alphanumeric() {
            out.push(c.to_ascii_lowercase());
        } else if !out.is_empty() && !out.ends_with('_') {
            out.push('_');
        }
    }
    let out: String = out.trim_end_matches('_').chars().take(16).collect();
    if out.is_empty() { "world".to_owned() } else { out }
}

/// A world recipe, read.
pub fn read(recipe: &Value) -> Result<World, Problem> {
    if !recipe.is_object() {
        return Err(problem("", "is not a block", "{ \"name\": \"Sky Port\", \"rooms\": [ ... ] }"));
    }
    let name = recipe
        .get("name")
        .and_then(Value::as_str)
        .filter(|n| !n.trim().is_empty())
        .ok_or_else(|| problem("name", "is missing", "the world's name, such as \"Sky Port\""))?
        .to_owned();
    let id = match recipe.get("id") {
        None | Some(Value::Null) => id_of(&name),
        Some(Value::String(id))
            if !id.is_empty()
                && id.len() <= 16
                && id.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_') =>
        {
            id.clone()
        }
        Some(_) => {
            return Err(problem(
                "id",
                "is not a world's own name",
                "up to 16 lower-case letters, digits and _, such as \"skyport\"",
            ));
        }
    };
    let host = match recipe.get("host") {
        None | Some(Value::Null) => "tt".to_owned(),
        Some(Value::String(code)) if area::WORLDS.contains(&code.to_ascii_lowercase().as_str()) => {
            code.to_ascii_lowercase()
        }
        Some(_) => {
            return Err(problem("host", "is not a world of the game", "its two letters, such as \"tt\""));
        }
    };
    let mut rooms = Vec::new();
    match recipe.get("rooms") {
        None | Some(Value::Null) => {}
        Some(Value::Array(list)) => {
            for (i, r) in list.iter().enumerate() {
                let field = format!("rooms[{i}].map");
                let map = r
                    .get("map")
                    .and_then(Value::as_str)
                    .filter(|m| !m.is_empty() && !m.contains(['/', '\\', '.']))
                    .ok_or_else(|| {
                        problem(&field, "is not a map recipe's name", "its file name without .json, such as \"yard\"")
                    })?;
                if rooms.iter().any(|r: &Room| r.map == map) {
                    return Err(problem(&field, "is in the world twice", "each room once"));
                }
                let card = match r.get("card") {
                    Some(Value::Array(a)) if a.len() == 2 && a.iter().all(Value::is_number) => {
                        [a[0].as_f64().unwrap_or(0.) as f32, a[1].as_f64().unwrap_or(0.) as f32]
                    }
                    None | Some(Value::Null) => [60. + 300. * (i % 4) as f32, 60. + 240. * (i / 4) as f32],
                    Some(_) => {
                        return Err(problem(&format!("rooms[{i}].card"), "is not two numbers", "[x, y]"));
                    }
                };
                rooms.push(Room { map: map.to_owned(), card });
            }
        }
        Some(_) => return Err(problem("rooms", "is not a list", "[ { \"map\": \"yard\" } ]")),
    }
    let first = match recipe.get("first") {
        None | Some(Value::Null) => None,
        Some(Value::String(f)) => Some(f.clone()),
        Some(_) => return Err(problem("first", "is not a room's name", "one of rooms' map names")),
    };
    Ok(World { name, id, host, first, rooms })
}

/// One way out of a room: its name in the Studio, the room it leads to and
/// the entrance there.
#[derive(Clone, Debug, PartialEq)]
pub struct Exit {
    pub name: String,
    pub to: (String, u8),
    pub entrance: i64,
    /// Which of the room's things it is.
    pub thing: usize,
}

/// What a world's check knows of one of its rooms, read from the room's map
/// recipe.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Facts {
    pub map: String,
    pub name: String,
    /// The room it is (a world's code and a number), when the recipe names
    /// one.
    pub room: Option<(String, u8)>,
    /// A room the mod makes (else one of the game's, added to).
    pub new: bool,
    /// The entrances the recipe places (a made room always has entrance 0).
    pub entrances: Vec<i64>,
    pub exits: Vec<Exit>,
    /// Why the recipe could not be read.
    pub problem: Option<String>,
}

/// A room's facts from its map recipe (`None`: the mod has no such recipe).
pub fn facts(map: &str, recipe: Option<&Value>) -> Facts {
    let mut out = Facts { map: map.to_owned(), name: map.to_owned(), ..Default::default() };
    let Some(recipe) = recipe else {
        out.problem = Some("the mod has no map recipe of that name".to_owned());
        return out;
    };
    if let Some(name) = recipe.get("name").and_then(Value::as_str) {
        out.name = name.to_owned();
    }
    out.room = recipe
        .get("replaces")
        .and_then(Value::as_str)
        .and_then(area::room_of);
    match area::read(recipe) {
        Ok(Some(a)) => {
            out.room = Some((a.world.clone(), a.area));
            out.new = a.new;
            out.entrances = a.entrances().iter().map(|e| e.0).collect();
            let names: Vec<String> = recipe
                .pointer("/area/things")
                .and_then(Value::as_array)
                .map(|l| {
                    l.iter()
                        .map(|t| t.get("name").and_then(Value::as_str).unwrap_or_default().to_owned())
                        .collect()
                })
                .unwrap_or_default();
            // (Props are not things of the area: the indexes are the
            // recipe's own.)
            let kinds: Vec<&str> = recipe
                .pointer("/area/things")
                .and_then(Value::as_array)
                .map(|l| l.iter().map(|t| t.get("kind").and_then(Value::as_str).unwrap_or_default()).collect())
                .unwrap_or_default();
            let mut doors = kinds.iter().enumerate().filter(|(_, k)| **k == "door").map(|(i, _)| i);
            for t in a.things.iter().filter(|t| t.kind == ThingKind::Door) {
                let thing = doors.next().unwrap_or(0);
                out.exits.push(Exit {
                    name: names.get(thing).cloned().unwrap_or_default(),
                    to: (t.to_world.clone().unwrap_or_else(|| a.world.clone()), t.to as u8),
                    entrance: t.entrance,
                    thing,
                });
            }
        }
        Ok(None) => {}
        Err(p) => out.problem = Some(format!("{} {}", p.field, p.problem)),
    }
    out
}

/// A room's name for a message.
fn words(f: &Facts) -> String {
    match &f.room {
        Some((code, n)) => format!("{} ({code}{n:02})", f.name),
        None => f.name.clone(),
    }
}

/// What is wrong with a world as it stands: each problem in plain words,
/// none when it would play. `rooms` are its rooms' facts in the recipe's
/// order; `game_room` says whether the game has a room (for an exit that
/// leads out of the world).
pub fn check(world: &World, rooms: &[Facts], game_room: &dyn Fn(&str, u8) -> bool) -> Vec<String> {
    let mut out = Vec::new();
    if world.rooms.is_empty() {
        out.push("The world has no room yet.".to_owned());
        return out;
    }
    if world.rooms.len() > ROOMS_MOST {
        out.push(format!(
            "The world has {} rooms and a world holds {ROOMS_MOST} at most.",
            world.rooms.len()
        ));
    }
    for f in rooms {
        if let Some(why) = &f.problem {
            out.push(format!("The room {} cannot be read: {why}.", f.name));
        } else if f.room.is_none() {
            out.push(format!("The room {} names no room of the game's kind (its map recipe has no room number).", f.name));
        }
    }
    // Two rooms of one number.
    for (i, a) in rooms.iter().enumerate() {
        if a.room.is_some() && rooms[..i].iter().any(|b| b.room == a.room) {
            out.push(format!("Two rooms are {}: each room needs a number of its own.", words(a)));
        }
    }
    // The first room.
    let first = match &world.first {
        Some(name) => {
            let found = rooms.iter().position(|f| &f.map == name);
            if found.is_none() {
                out.push(format!("The first room, {name}, is not one of the world's rooms."));
            }
            found
        }
        None => {
            out.push("No room is marked as the first.".to_owned());
            None
        }
    };
    // Every exit leads somewhere.
    let of = |to: &(String, u8)| rooms.iter().position(|f| f.room.as_ref() == Some(to));
    for f in rooms {
        for (n, e) in f.exits.iter().enumerate() {
            let exit = if e.name.is_empty() { format!("exit {}", n + 1) } else { format!("the exit {}", e.name) };
            match of(&e.to) {
                Some(t) => {
                    let target = &rooms[t];
                    // (A game room has entrances of its own beside those
                    // the recipe places.)
                    if target.new && !target.entrances.contains(&e.entrance) {
                        out.push(format!(
                            "In {}, {exit} leads to entrance {} of {}, which has none such.",
                            words(f),
                            e.entrance,
                            words(target)
                        ));
                    }
                }
                None if game_room(&e.to.0, e.to.1) => {}
                None => out.push(format!(
                    "In {}, {exit} leads to room {}{:02}, which is not a room of the world or of the game.",
                    words(f),
                    e.to.0,
                    e.to.1
                )),
            }
        }
    }
    // Every room can be reached: from the first room, or from a room of
    // the game (which the game leads to itself).
    let mut reached: Vec<bool> = rooms.iter().map(|f| !f.new && f.room.is_some()).collect();
    if let Some(i) = first {
        reached[i] = true;
    }
    loop {
        let mut more = false;
        for i in 0..rooms.len() {
            if !reached[i] {
                continue;
            }
            for e in &rooms[i].exits {
                if let Some(t) = of(&e.to)
                    && !reached[t]
                {
                    reached[t] = true;
                    more = true;
                }
            }
        }
        if !more {
            break;
        }
    }
    for (f, reached) in rooms.iter().zip(&reached) {
        if !reached && f.problem.is_none() {
            out.push(format!("Nothing leads to {}: no exit of another room goes there.", words(f)));
        }
    }
    out
}

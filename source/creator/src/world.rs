//! A world recipe (`create/worlds/<name>.json`): a world a mod adds to the
//! game's 19, its rooms, how they lead to each other and which of them is
//! the first.
//!
//! ```json
//! {
//!   "name": "Sky Port",
//!   "id": "sky_port",
//!   "like": "tt",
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
//! - `id` is the world's own name, by which recipes and saves know it: its
//!   rooms are `sky_port00` to `sky_port63` (a map recipe's
//!   `"replaces": "map/sky_port00.map"`, a door's `"to": "sky_port01"`). The
//!   game hands the world a number and a file code when the mod is read
//!   ([`register`], `data::worlds`); neither is written anywhere.
//! - `like` is the world of the game the made world borrows from where it
//!   has nothing of its own: the command menu's look, the colours of its
//!   text, its messages, who is in the party.
//! - `battle_level` is the level of its enemies (1 without one).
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
    /// The game world it borrows from (its two letters).
    pub like: String,
    /// The level of its enemies.
    pub battle_level: u8,
    pub first: Option<String>,
    pub rooms: Vec<Room>,
}

fn problem(field: &str, what: &str, expected: &str) -> Problem {
    Problem::new(field, what, expected)
}

/// A name as a world's own name: lower-case letters and digits, `_` for
/// what else there is, a letter first, 3 to 16 long (`data::worlds::id_ok`);
/// `world` when nothing is left.
pub fn id_of(name: &str) -> String {
    let mut out = String::new();
    for c in name.chars() {
        if c.is_ascii_alphanumeric() {
            if out.is_empty() && c.is_ascii_digit() {
                out.push_str("w_");
            }
            out.push(c.to_ascii_lowercase());
        } else if !out.is_empty() && !out.ends_with('_') {
            out.push('_');
        }
    }
    let out: String = out.trim_end_matches('_').chars().take(16).collect();
    let out = out.trim_end_matches('_').to_owned();
    match out.len() {
        0 => "world".to_owned(),
        1 | 2 => format!("{out}_world"),
        _ => out,
    }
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
            if id.len() <= 16 && data::worlds::id_ok(id) => {
            id.clone()
        }
        Some(_) => {
            return Err(problem(
                "id",
                "is not a world's own name",
                "3 to 16 lower-case letters, digits and _, a letter first, such as \"sky_port\"",
            ));
        }
    };
    // (`host` is what step 6's recipes called it.)
    let like = match recipe.get("like").filter(|v| !v.is_null()).or_else(|| recipe.get("host")) {
        None | Some(Value::Null) => "tt".to_owned(),
        Some(Value::String(code)) if area::WORLDS.contains(&code.to_ascii_lowercase().as_str()) => {
            code.to_ascii_lowercase()
        }
        Some(_) => {
            return Err(problem("like", "is not a world of the game", "its two letters, such as \"tt\""));
        }
    };
    let battle_level = match recipe.get("battle_level") {
        None | Some(Value::Null) => 1,
        Some(v) => match v.as_u64().filter(|n| (1..=99).contains(n)) {
            Some(n) => n as u8,
            None => return Err(problem("battle_level", "is not a level", "a number from 1 to 99")),
        },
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
    Ok(World { name, id, like, battle_level, first, rooms })
}

/// Puts the world on the game's list (`data::worlds`) and answers its
/// number in this run: by its own name, with what its recipe says of it.
/// A map recipe of the world reads only once the world is on the list, so
/// worlds are registered before any map is read ([`register_folder`]).
/// None: there is no number left.
pub fn register(world: &World) -> Option<u8> {
    let index = data::worlds::register(&world.id, &world.name)?;
    let like = data::worlds::index(&world.like).filter(|w| data::worlds::of_game(*w));
    data::worlds::set(index, |m| {
        m.name = world.name.clone();
        m.like = like.unwrap_or(data::worlds::LIKE);
        m.battle_level = world.battle_level;
    });
    Some(index)
}

/// What a made world is called, by its own name or its file code (None: a
/// world of the game, or no world).
pub fn shown(world: &str) -> Option<String> {
    data::worlds::made(data::worlds::index(world)?).map(|m| m.name)
}

/// Whether this file code is a made world's (not one of the game's 19).
pub fn is_made(code: &str) -> bool {
    data::worlds::index(code).is_some_and(|w| !data::worlds::of_game(w))
}

/// The world's file code in this run (`xa`), the world registered if it was
/// not yet.
pub fn code(world: &World) -> Option<&'static str> {
    data::worlds::code(register(world)?)
}

/// Registers every world recipe of a mod's or a project's folder (the one
/// that holds `create/`), in file-name order; recipes that do not read are
/// left for the check to name. Answers how many it registered.
pub fn register_folder(folder: &std::path::Path) -> usize {
    let Ok(dir) = std::fs::read_dir(folder.join(WORLDS)) else {
        return 0;
    };
    let mut files: Vec<_> = dir
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("json")))
        .collect();
    files.sort();
    files
        .iter()
        .filter_map(|p| std::fs::read(p).ok())
        .filter_map(|b| serde_json::from_slice::<Value>(b.strip_prefix(b"\xef\xbb\xbf").unwrap_or(&b)).ok())
        .filter_map(|v| read(&v).ok())
        .filter(|w| register(w).is_some())
        .count()
}

/// What the game needs of a world once its rooms are read: the room and
/// entrance a visit starts at, and a room of the game one of its exits
/// leads to (where a save made in the world opens without the mod).
pub fn settle(world: &World, rooms: &[Facts]) {
    let Some(index) = data::worlds::index(&world.id) else {
        return;
    };
    let code = data::worlds::code_or_zz(index);
    let first = world
        .first
        .as_ref()
        .and_then(|name| rooms.iter().find(|f| &f.map == name))
        .and_then(|f| f.room.as_ref())
        .filter(|(w, _)| w == code)
        .map(|(_, n)| *n);
    let back = rooms
        .iter()
        .filter(|f| f.room.as_ref().is_some_and(|(w, _)| w == code))
        .flat_map(|f| &f.exits)
        .find_map(|e| {
            let w = data::worlds::index(&e.to.0).filter(|w| data::worlds::of_game(*w))?;
            Some((w, e.to.1, u8::try_from(e.entrance).ok()?))
        });
    data::worlds::set(index, |m| {
        if let Some(n) = first {
            m.first = (n, 0);
        }
        m.back = back;
    });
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
        Some((code, n)) => format!("{} ({})", f.name, area::room_name(code, *n)),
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
                    "In {}, {exit} leads to room {}, which is not a room of the world or of the game.",
                    words(f),
                    area::room_name(&e.to.0, e.to.1)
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

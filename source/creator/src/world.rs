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
//!   "battle_level": 7,
//!   "map": {
//!     "at": [1500, 1200],
//!     "symbol": "create/worlds/sky-port.png",
//!     "size": 1600,
//!     "about": "A port above the clouds.",
//!     "landings": [ { "room": "yard", "entrance": 0 } ]
//!   },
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
//! - `first` is the room a visit to the world starts in, and
//!   `first_entrance` the entrance Sora stands at there (0 without it).
//! - `id` is the world's own name, by which recipes and saves know it: its
//!   rooms are `sky_port00` to `sky_port63` (a map recipe's
//!   `"replaces": "map/sky_port00.map"`, a door's `"to": "sky_port01"`). The
//!   game hands the world a number and a file code when the mod is read
//!   ([`register`], `data::worlds`); neither is written anywhere.
//! - `like` is the world of the game the made world borrows from where it
//!   names no other: the command menu's look, the colours of its text, the
//!   talk window, its footsteps and battle voices.
//! - `assets` chooses each of those on its own, and gives what is the
//!   world's own: `menu` (a world's code, with a digit for which of its
//!   command menus: `"hb2"`), `colours`, `window`, `footsteps` and `voices`
//!   (a world's code each), `friend` (the world whose friend joins the party
//!   here; none without it), `party` (the party setting of rooms that give
//!   none, an area script's `Party` word) and `music` (`[field, battle]`,
//!   what rooms that give none play; without it they keep playing what
//!   plays as Sora comes in). Four pictures of the mod stand where
//!   the world would borrow: `menu_picture` and `window_picture` (the
//!   borrowed command menu's and talk window's sheet painted anew: the
//!   shapes stay that menu's and that window's, so the picture is the
//!   game's sheet with other paint, a whole number of times its size or
//!   sized to it), `journal_icon` (its icon on the journal's page of
//!   worlds) and `save_icon` (its icon on a save's card). Without one, or
//!   when its file is not a picture, the world shows what it borrows.
//! - `battle_level` is the level of its enemies (1 without one).
//! - `map` puts the world on the world map (without it the world is reached
//!   through rooms only). `at` is where its symbol stands, x and z in the
//!   map's own units (Twilight Town's is at 4137, 3551; Hollow Bastion's at
//!   2993, -3147). `symbol` is a PNG of the mod, drawn `size` units wide and
//!   turned to the camera, its soft edges kept; without one the world shows
//!   the test symbol. `model` is a `.glb` of the mod that stands there in
//!   place of the picture, `size` units wide, turned `model_turn` degrees
//!   about up and, with `model_spin`, turning once in that many seconds
//!   (the picture stays the world's on the landing menu).
//!   `landings` are the places the landing menu offers, the first first:
//!   a room of the world and an entrance of it (and a `picture` of the mod
//!   for its box on the menu, else the symbol's; a picture with no
//!   see-through corner, a screenshot of the place, fills the box); one
//!   with `"reach": true` is offered only once Sora has been in its room,
//!   which needs a save point with the World Map row there. While no
//!   landing is offered (without any, or before any is reached) the menu
//!   has the two rows "Land in <world>" and Cancel, and a landing puts Sora in
//!   the first room at its first entrance. `about` is what the menu says of the
//!   world. A made world is open from the start, or with `"after"` (and
//!   `"until"`) in its `map` block once a story flag is set: one of a made
//!   world's own (`"sky_port:gate_open"`, or a bare name for this world's)
//!   or one of the game's by its number (`"game:5123"`); until then its
//!   symbol does not stand on the map (`data::made_story`).
//!   [In progress, open item G: written and compiling, not yet run in the
//!   game; no recipe has the key yet.]
//!   `"route": { "flight": 3, "at": [7600, -900], "name": "Cloud Lane" }`
//!   puts a Gummi route on the map that leads to the world: the route
//!   object of the game's flight 3 (1 to 9) at a place of its own, under a
//!   name of its own. It flies that flight, and the world's symbol stands
//!   on the map once it has been flown to its end (the world's flag
//!   `route_flown`, `data::worlds::Route`).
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

/// One place the landing menu offers: a room of the world by its map
/// recipe's name, an entrance of it, and its picture on the menu.
#[derive(Clone, Debug, PartialEq)]
pub struct LandingSpot {
    pub room: String,
    pub entrance: u8,
    pub picture: Option<String>,
    /// Offered only once Sora has been in the room (its world point).
    pub reach: bool,
}

/// The world's place on the world map.
#[derive(Clone, Debug, PartialEq)]
pub struct Map {
    /// Where the symbol stands: x and z in the map's units.
    pub at: [i32; 2],
    /// The symbol's picture, a PNG of the mod (None: the test symbol).
    pub symbol: Option<String>,
    /// How wide the symbol is drawn, in the map's units.
    pub size: u16,
    /// A model in place of the picture: a `.glb` of the mod.
    pub model: Option<String>,
    /// The model's turn about up, in degrees, and the seconds one turn of
    /// its own takes (0: it stands still).
    pub model_turn: u16,
    pub model_spin: u16,
    pub about: String,
    pub landings: Vec<LandingSpot>,
    /// When the world stands on the map, by story flags (`after`,
    /// `until`; `data::made_story`). Empty: from the start.
    pub rule: data::made_story::Rule,
    /// The Gummi route that leads to the world.
    pub route: Option<data::worlds::Route>,
}

/// The most places a landing menu offers (the game's menu has 8 boxes).
pub const LANDINGS_MOST: usize = 8;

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
    /// The entrance of the first room a visit starts at.
    pub first_entrance: u8,
    pub rooms: Vec<Room>,
    /// Its place on the world map (None: it is not on the map).
    pub map: Option<Map>,
    /// What it takes from worlds of the game, and its own party and music.
    pub assets: Assets,
    /// Its page in Jiminy's Journal (None: it has none).
    pub journal: Option<Journal>,
}

/// A world recipe's `journal`: the world's page in Jiminy's Journal.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Journal {
    /// What the page says about the world.
    pub text: String,
    /// Its Objective line (None: none). The world map's landing menu shows
    /// it too, in its Next objective box.
    pub objective: Option<String>,
}

/// How long a journal page's text may be, in letters.
pub const JOURNAL_TEXT_MOST: usize = 600;

fn read_journal(v: &Value) -> Result<Journal, Problem> {
    let words = |v: Option<&Value>, field: &str, most: usize| -> Result<Option<String>, Problem> {
        match v {
            None | Some(Value::Null) => Ok(None),
            Some(Value::String(s)) if s.trim().is_empty() => Ok(None),
            Some(Value::String(s)) => {
                if s.chars().count() > most {
                    return Err(problem(
                        field,
                        "is too long",
                        &format!("{most} letters at most"),
                    ));
                }
                if let Err(e) = data::message_write::encode_text(s) {
                    return Err(problem(
                        field,
                        &format!("cannot be written in the game's letters: {e}"),
                        "plain letters",
                    ));
                }
                Ok(Some(s.clone()))
            }
            Some(_) => Err(problem(field, "is not text", "a few lines about the world")),
        }
    };
    match v {
        Value::String(_) => Ok(Journal {
            text: words(Some(v), "journal", JOURNAL_TEXT_MOST)?.unwrap_or_default(),
            objective: None,
        }),
        Value::Object(_) => Ok(Journal {
            text: words(v.get("text"), "journal.text", JOURNAL_TEXT_MOST)?.unwrap_or_default(),
            objective: words(v.get("objective"), "journal.objective", 120)?,
        }),
        _ => Err(problem(
            "journal",
            "is not a journal page",
            "a text, or { \"text\": \"...\", \"objective\": \"...\" }",
        )),
    }
}

/// A world recipe's `assets` block: for each the world of the game it is
/// taken from (its two letters; None: the `like` world), and what is the
/// world's own.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Assets {
    /// The command menu's look: a world's code and which of its menus.
    pub menu: Option<(String, u8)>,
    pub colours: Option<String>,
    pub window: Option<String>,
    pub footsteps: Option<String>,
    pub voices: Option<String>,
    /// The world whose friend joins the party (None: no friend).
    pub friend: Option<String>,
    /// The party setting of rooms that give none (one of `area::PARTY`).
    pub party: Option<String>,
    /// The field and battle music of rooms that give none.
    pub music: Option<[u16; 2]>,
    /// The world's own pictures (PNGs of the mod), each in place of what
    /// it would borrow: the command menu's sheet, the talk window's sheet,
    /// its icon in the journal and its icon on a save's card.
    pub menu_picture: Option<String>,
    pub window_picture: Option<String>,
    pub journal_icon: Option<String>,
    pub save_icon: Option<String>,
}

/// The worlds of the game with a friend of their own (03system `memt`).
pub const FRIEND_WORLDS: [&str; 9] = ["bb", "he", "al", "mu", "lk", "nm", "ca", "tr", "eh"];

fn read_assets(v: &Value) -> Result<Assets, Problem> {
    if !v.is_object() {
        return Err(problem(
            "assets",
            "is not a block",
            "{ \"menu\": \"hb\", \"music\": [52, 53] }",
        ));
    }
    let world = |key: &str| -> Result<Option<String>, Problem> {
        match v.get(key) {
            None | Some(Value::Null) => Ok(None),
            Some(Value::String(code))
                if area::WORLDS.contains(&code.to_ascii_lowercase().as_str()) =>
            {
                Ok(Some(code.to_ascii_lowercase()))
            }
            Some(_) => Err(problem(
                &format!("assets.{key}"),
                "is not a world of the game",
                "its two letters, such as \"hb\"",
            )),
        }
    };
    let menu = match v.get("menu") {
        None | Some(Value::Null) => None,
        Some(Value::String(text)) => {
            let text = text.to_ascii_lowercase();
            let (code, digit) = text.split_at(text.len().min(2));
            let variant = match digit {
                "" => Some(0),
                d if d.len() == 1 => d.parse::<u8>().ok(),
                _ => None,
            };
            match variant.filter(|_| area::WORLDS.contains(&code)) {
                Some(n) => Some((code.to_owned(), n)),
                None => {
                    return Err(problem(
                        "assets.menu",
                        "is not a command menu of the game",
                        "a world's two letters, with a digit for which of its menus: \"tt\", \"hb2\"",
                    ));
                }
            }
        }
        Some(_) => {
            return Err(problem(
                "assets.menu",
                "is not a command menu of the game",
                "such as \"hb2\"",
            ));
        }
    };
    let party = match v.get("party") {
        None | Some(Value::Null) => None,
        Some(Value::String(p)) if area::PARTY.contains(&p.as_str()) => Some(p.clone()),
        Some(_) => {
            return Err(problem(
                "assets.party",
                "is not a party setting",
                "one of NO_FRIEND, DEFAULT, W_FRIEND, W_FRIEND_IN, W_FRIEND_FIX, W_FRIEND_ONLY, DONALD_ONLY",
            ));
        }
    };
    let music = match v.get("music") {
        None | Some(Value::Null) => None,
        Some(Value::Array(m))
            if m.len() == 2 && m.iter().all(|n| n.as_u64().is_some_and(|n| n <= 0xffff)) =>
        {
            Some([
                m[0].as_u64().unwrap_or(0) as u16,
                m[1].as_u64().unwrap_or(0) as u16,
            ])
        }
        Some(_) => {
            return Err(problem(
                "assets.music",
                "is not two music numbers",
                "[field, battle], such as [52, 53]",
            ));
        }
    };
    Ok(Assets {
        menu,
        colours: world("colours")?,
        window: world("window")?,
        footsteps: world("footsteps")?,
        voices: world("voices")?,
        friend: world("friend")?,
        party,
        music,
        menu_picture: picture_path(v.get("menu_picture"), "assets.menu_picture")?,
        window_picture: picture_path(v.get("window_picture"), "assets.window_picture")?,
        journal_icon: picture_path(v.get("journal_icon"), "assets.journal_icon")?,
        save_icon: picture_path(v.get("save_icon"), "assets.save_icon")?,
    })
}

/// What would go wrong with a world's assets, in plain words. `game_file`
/// says whether the game has a file (always yes without the game).
pub fn check_assets(world: &World, game_file: &dyn Fn(&str) -> bool) -> Vec<String> {
    let a = &world.assets;
    let mut out = Vec::new();
    if let Some((code, n)) = &a.menu
        && !game_file(&format!("field2d/us/{code}{n}command.2dd"))
    {
        out.push(format!(
            "The command menu {code}{n} is not one of the game's (it has no field2d/us/{code}{n}command.2dd). Most worlds have only their menu 0."
        ));
    }
    if let Some(code) = &a.window
        && !game_file(&format!("msg/us/{code}.bar"))
    {
        out.push(format!(
            "The world {code} has no talk window to take (no msg/us/{code}.bar)."
        ));
    }
    if let Some(code) = &a.voices
        && !game_file(&format!("voice/us/battle/{code}0_sora.win32.scd"))
    {
        out.push(format!(
            "The world {code} has no battle voices to take (no voice/us/battle/{code}0_sora.win32.scd): the party would fight without voices."
        ));
    }
    if let Some(code) = &a.friend
        && !FRIEND_WORLDS.contains(&code.as_str())
    {
        out.push(format!(
            "The world {code} has no friend who joins the party: nobody would come."
        ));
    }
    if a.friend.is_none()
        && a.party
            .as_deref()
            .is_some_and(|p| p.starts_with("W_FRIEND"))
    {
        out.push(format!(
            "The party setting {} asks for the world's friend, and the world has none: choose whose friend joins (assets.friend).",
            a.party.as_deref().unwrap_or_default()
        ));
    }
    out
}

/// A picture's place in the mod: a PNG's path from the mod's folder.
fn picture_path(v: Option<&Value>, field: &str) -> Result<Option<String>, Problem> {
    match v {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(p))
            if !p.is_empty()
                && !p.starts_with('/')
                && !p.contains(['\\', ':'])
                && !p.split('/').any(|part| part == ".." || part.is_empty())
                && p.to_ascii_lowercase().ends_with(".png") =>
        {
            Ok(Some(p.clone()))
        }
        Some(_) => Err(problem(
            field,
            "is not a picture of the mod",
            "a PNG's path from the mod's folder, such as \"create/worlds/sky-port.png\"",
        )),
    }
}

/// The recipe's `map` block.
fn read_map(v: &Value, world: &str) -> Result<Map, Problem> {
    if !v.is_object() {
        return Err(problem("map", "is not a block", "{ \"at\": [1500, 1200] }"));
    }
    let reach = i64::from(data::worlds::MAP_REACH);
    let at = match v.get("at") {
        None | Some(Value::Null) => [0, 0],
        Some(Value::Array(a))
            if a.len() == 2
                && a.iter()
                    .all(|n| n.as_f64().is_some_and(|n| n.abs() <= reach as f64)) =>
        {
            [
                a[0].as_f64().unwrap_or(0.).round() as i32,
                a[1].as_f64().unwrap_or(0.).round() as i32,
            ]
        }
        Some(_) => {
            return Err(problem(
                "map.at",
                "is not a place on the map",
                &format!("[x, z], each from -{reach} to {reach}"),
            ));
        }
    };
    let [narrow, wide] = data::worlds::SYMBOL_WIDTHS;
    let size = match v.get("size") {
        None | Some(Value::Null) => data::worlds::SYMBOL_WIDTH,
        Some(n) => match n
            .as_f64()
            .filter(|n| (f64::from(narrow)..=f64::from(wide)).contains(n))
        {
            Some(n) => n.round() as u16,
            None => {
                return Err(problem(
                    "map.size",
                    "is not a symbol's width",
                    &format!("a number from {narrow} to {wide}"),
                ));
            }
        },
    };
    let about = match v.get("about") {
        None | Some(Value::Null) => String::new(),
        Some(Value::String(s)) => s.clone(),
        Some(_) => {
            return Err(problem(
                "map.about",
                "is not text",
                "a line or two about the world",
            ));
        }
    };
    let mut landings = Vec::new();
    match v.get("landings") {
        None | Some(Value::Null) => {}
        Some(Value::Array(list)) => {
            for (i, l) in list.iter().enumerate() {
                let room = l
                    .get("room")
                    .and_then(Value::as_str)
                    .filter(|m| !m.is_empty())
                    .ok_or_else(|| {
                        problem(
                            &format!("map.landings[{i}].room"),
                            "is not a room's name",
                            "one of rooms' map names",
                        )
                    })?
                    .to_owned();
                let entrance = match l.get("entrance") {
                    None | Some(Value::Null) => 0,
                    Some(n) => match n.as_u64().filter(|n| *n <= 255) {
                        Some(n) => n as u8,
                        None => {
                            return Err(problem(
                                &format!("map.landings[{i}].entrance"),
                                "is not an entrance",
                                "a number from 0 to 255",
                            ));
                        }
                    },
                };
                let picture =
                    picture_path(l.get("picture"), &format!("map.landings[{i}].picture"))?;
                let reach = match l.get("reach") {
                    None | Some(Value::Null) => false,
                    Some(Value::Bool(b)) => *b,
                    Some(_) => {
                        return Err(problem(
                            &format!("map.landings[{i}].reach"),
                            "is not true or false",
                            "true (offered once Sora has been in the room) or false",
                        ));
                    }
                };
                landings.push(LandingSpot {
                    room,
                    entrance,
                    picture,
                    reach,
                });
            }
        }
        Some(_) => {
            return Err(problem(
                "map.landings",
                "is not a list",
                "[ { \"room\": \"yard\" } ]",
            ));
        }
    }
    let model = match v.get("model") {
        None | Some(Value::Null) => None,
        Some(Value::String(p))
            if !p.is_empty()
                && !p.starts_with('/')
                && !p.contains(['\\', ':'])
                && !p.split('/').any(|part| part == ".." || part.is_empty())
                && p.to_ascii_lowercase().ends_with(".glb") =>
        {
            Some(p.clone())
        }
        Some(_) => {
            return Err(problem(
                "map.model",
                "is not a model of the mod",
                "a .glb's path from the mod's folder, such as \"create/worlds/sky-port.glb\"",
            ));
        }
    };
    let whole = |key: &str, most: u64, expected: &str| -> Result<u16, Problem> {
        match v.get(key) {
            None | Some(Value::Null) => Ok(0),
            Some(n) => n
                .as_u64()
                .filter(|n| *n <= most)
                .map(|n| n as u16)
                .ok_or_else(|| problem(&format!("map.{key}"), "is not a whole number", expected)),
        }
    };
    let route = match v.get("route") {
        None | Some(Value::Null) => None,
        Some(r) if r.is_object() => {
            let flight = r
                .get("flight")
                .and_then(Value::as_u64)
                .filter(|n| (1..=9).contains(n))
                .ok_or_else(|| {
                    problem(
                        "map.route.flight",
                        "is not one of the game's flights",
                        "a number from 1 to 9, the game's nine flights in their own order",
                    )
                })? as u8;
            let at = match r.get("at") {
                Some(Value::Array(a))
                    if a.len() == 2
                        && a.iter()
                            .all(|n| n.as_f64().is_some_and(|n| n.abs() <= reach as f64)) =>
                {
                    [
                        a[0].as_f64().unwrap_or(0.).round() as i32,
                        a[1].as_f64().unwrap_or(0.).round() as i32,
                    ]
                }
                _ => {
                    return Err(problem(
                        "map.route.at",
                        "is not a place on the map",
                        &format!("[x, z], each from -{reach} to {reach}"),
                    ));
                }
            };
            let most = data::worlds::ROUTE_NAME_MOST;
            let name = match r.get("name") {
                None | Some(Value::Null) => None,
                Some(Value::String(s)) if s.is_empty() => None,
                Some(Value::String(s))
                    if s.chars().count() <= most && data::message_write::encode_text(s).is_ok() =>
                {
                    Some(s.clone())
                }
                Some(_) => {
                    return Err(problem(
                        "map.route.name",
                        "is not a route's name",
                        &format!("{most} letters at most, in letters the game's font has"),
                    ));
                }
            };
            Some(data::worlds::Route { flight, at, name })
        }
        Some(_) => {
            return Err(problem(
                "map.route",
                "is not a block",
                "{ \"flight\": 3, \"at\": [7600, -900] }",
            ));
        }
    };
    let model_turn = whole("model_turn", 359, "degrees about up, from 0 to 359")?;
    let model_spin = whole(
        "model_spin",
        600,
        "the seconds one turn takes, from 0 (still) to 600",
    )?;
    Ok(Map {
        at,
        symbol: picture_path(v.get("symbol"), "map.symbol")?,
        size,
        model,
        model_turn,
        model_spin,
        about,
        landings,
        rule: data::made_story::rule(v, world).map_err(|(key, why)| {
            problem(
                &format!("map.{key}"),
                &why,
                "a flag's name such as \"gate_open\" (this world's own), another made world's as \"sky_port:gate_open\", or one of the game's as \"game:5123\"",
            )
        })?,
        route,
    })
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
        return Err(problem(
            "",
            "is not a block",
            "{ \"name\": \"Sky Port\", \"rooms\": [ ... ] }",
        ));
    }
    let name = recipe
        .get("name")
        .and_then(Value::as_str)
        .filter(|n| !n.trim().is_empty())
        .ok_or_else(|| {
            problem(
                "name",
                "is missing",
                "the world's name, such as \"Sky Port\"",
            )
        })?
        .to_owned();
    let id = match recipe.get("id") {
        None | Some(Value::Null) => id_of(&name),
        Some(Value::String(id)) if id.len() <= 16 && data::worlds::id_ok(id) => id.clone(),
        Some(_) => {
            return Err(problem(
                "id",
                "is not a world's own name",
                "3 to 16 lower-case letters, digits and _, a letter first, such as \"sky_port\"",
            ));
        }
    };
    // (`host` is what step 6's recipes called it.)
    let like = match recipe
        .get("like")
        .filter(|v| !v.is_null())
        .or_else(|| recipe.get("host"))
    {
        None | Some(Value::Null) => "tt".to_owned(),
        Some(Value::String(code)) if area::WORLDS.contains(&code.to_ascii_lowercase().as_str()) => {
            code.to_ascii_lowercase()
        }
        Some(_) => {
            return Err(problem(
                "like",
                "is not a world of the game",
                "its two letters, such as \"tt\"",
            ));
        }
    };
    let battle_level = match recipe.get("battle_level") {
        None | Some(Value::Null) => 1,
        Some(v) => match v.as_u64().filter(|n| (1..=99).contains(n)) {
            Some(n) => n as u8,
            None => {
                return Err(problem(
                    "battle_level",
                    "is not a level",
                    "a number from 1 to 99",
                ));
            }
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
                        problem(
                            &field,
                            "is not a map recipe's name",
                            "its file name without .json, such as \"yard\"",
                        )
                    })?;
                if rooms.iter().any(|r: &Room| r.map == map) {
                    return Err(problem(&field, "is in the world twice", "each room once"));
                }
                let card = match r.get("card") {
                    Some(Value::Array(a)) if a.len() == 2 && a.iter().all(Value::is_number) => [
                        a[0].as_f64().unwrap_or(0.) as f32,
                        a[1].as_f64().unwrap_or(0.) as f32,
                    ],
                    None | Some(Value::Null) => {
                        [60. + 300. * (i % 4) as f32, 60. + 240. * (i / 4) as f32]
                    }
                    Some(_) => {
                        return Err(problem(
                            &format!("rooms[{i}].card"),
                            "is not two numbers",
                            "[x, y]",
                        ));
                    }
                };
                rooms.push(Room {
                    map: map.to_owned(),
                    card,
                });
            }
        }
        Some(_) => {
            return Err(problem(
                "rooms",
                "is not a list",
                "[ { \"map\": \"yard\" } ]",
            ));
        }
    }
    let first = match recipe.get("first") {
        None | Some(Value::Null) => None,
        Some(Value::String(f)) => Some(f.clone()),
        Some(_) => {
            return Err(problem(
                "first",
                "is not a room's name",
                "one of rooms' map names",
            ));
        }
    };
    let first_entrance = match recipe.get("first_entrance") {
        None | Some(Value::Null) => 0,
        Some(n) => n.as_u64().filter(|n| *n <= 255).ok_or_else(|| {
            problem(
                "first_entrance",
                "is not an entrance",
                "a number from 0 to 255",
            )
        })? as u8,
    };
    let map = match recipe.get("map") {
        None | Some(Value::Null) => None,
        Some(v) => Some(read_map(v, &id)?),
    };
    let assets = match recipe.get("assets") {
        None | Some(Value::Null) => Assets::default(),
        Some(v) => read_assets(v)?,
    };
    // (A page with no text is no page.)
    let journal = match recipe.get("journal") {
        None | Some(Value::Null) => None,
        Some(v) => Some(read_journal(v)?).filter(|j| !j.text.is_empty()),
    };
    Ok(World {
        name,
        id,
        like,
        battle_level,
        first,
        first_entrance,
        rooms,
        map,
        assets,
        journal,
    })
}

/// Puts the world on the game's list (`data::worlds`) and answers its
/// number in this run: by its own name, with what its recipe says of it.
/// A map recipe of the world reads only once the world is on the list, so
/// worlds are registered before any map is read ([`register_folder`]).
/// None: there is no number left.
pub fn register(world: &World) -> Option<u8> {
    let index = data::worlds::register(&world.id, &world.name)?;
    let like = data::worlds::index(&world.like).filter(|w| data::worlds::of_game(*w));
    let of_game = |code: &Option<String>| {
        code.as_deref()
            .and_then(data::worlds::index)
            .filter(|w| data::worlds::of_game(*w))
    };
    let a = &world.assets;
    let assets = data::worlds::Assets {
        menu: a
            .menu
            .as_ref()
            .and_then(|(code, _)| of_game(&Some(code.clone()))),
        menu_variant: a.menu.as_ref().map_or(0, |(_, n)| *n),
        colours: of_game(&a.colours),
        window: of_game(&a.window),
        steps: of_game(&a.footsteps),
        voices: of_game(&a.voices),
        friend: of_game(&a.friend),
        party: a
            .party
            .as_deref()
            .and_then(|p| area::PARTY.iter().position(|name| *name == p))
            .map(|p| p as u8),
        music: a.music,
    };
    data::worlds::set(index, |m| {
        m.name = world.name.clone();
        m.like = like.unwrap_or(data::worlds::LIKE);
        m.battle_level = world.battle_level;
        m.assets = assets;
        m.journal = world.journal.as_ref().map(|j| data::worlds::Journal {
            text: j.text.clone(),
            objective: j.objective.clone(),
        });
    });
    // When it stands on the world map.
    data::made_story::set_world(
        index,
        world
            .map
            .as_ref()
            .map(|m| m.rule.clone())
            .unwrap_or_default(),
    );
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
        .filter(|p| {
            p.extension()
                .is_some_and(|e| e.eq_ignore_ascii_case("json"))
        })
        .collect();
    files.sort();
    files
        .iter()
        .filter_map(|p| std::fs::read(p).ok())
        .filter_map(|b| {
            serde_json::from_slice::<Value>(b.strip_prefix(b"\xef\xbb\xbf").unwrap_or(&b)).ok()
        })
        .filter_map(|v| read(&v).ok())
        .filter(|w| register(w).is_some())
        .count()
}

/// What the game needs of a world once its rooms are read: the room and
/// entrance a visit starts at, a room of the game one of its exits leads
/// to (where a save made in the world opens without the mod), and its
/// place on the world map. `file` reads a file of the mod by its path (the
/// map's pictures).
pub fn settle(world: &World, rooms: &[Facts], file: &dyn Fn(&str) -> Option<Vec<u8>>) {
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
            // (Not the world map: a save opens in a room.)
            let w = data::worlds::index(&e.to.0)
                .filter(|w| data::worlds::of_game(*w) && e.to.0 != area::WORLD_MAP)?;
            Some((w, e.to.1, u8::try_from(e.entrance).ok()?))
        });
    let picture = |path: &Option<String>| {
        path.as_ref()
            .and_then(|p| file(p))
            .and_then(|b| data::worlds::picture(&b))
            .map(std::sync::Arc::new)
    };
    let map = world.map.as_ref().map(|m| {
        // A model that reads, and how tall it stands when it is drawn
        // `size` wide (one that does not read leaves the picture).
        let model = m.model.as_ref().and_then(|p| file(p)).and_then(|bytes| {
            let (low, high) = model_bounds(&crate::import::read_gltf(&bytes).ok()?)?;
            let wide = (high[0] - low[0]).max(high[2] - low[2]);
            let tall = (high[1] - low[1]) / wide * f32::from(m.size);
            (wide > 0.).then(|| {
                (
                    std::sync::Arc::new(bytes),
                    tall.round().clamp(1., 60000.) as u16,
                )
            })
        });
        let mut landings: Vec<data::worlds::Landing> = m
            .landings
            .iter()
            .take(LANDINGS_MOST)
            .filter_map(|l| {
                let room = rooms.iter().find(|f| f.map == l.room)?;
                let (_, n) = room.room.as_ref().filter(|(w, _)| w == code)?;
                Some(data::worlds::Landing {
                    area: *n,
                    entrance: l.entrance,
                    picture: picture(&l.picture),
                    reach: l.reach,
                })
            })
            .collect();
        // The world's rooms with a world point, each a landing spot once
        // Sora has been there (a room that is a landing spot already stays
        // as its landing says).
        for room in rooms.iter().filter(|f| f.new) {
            let Some((_, n)) = room.room.as_ref().filter(|(w, _)| w == code) else {
                continue;
            };
            if let Some(entrance) = room.world_point.and_then(|e| u8::try_from(e).ok())
                && landings.len() < LANDINGS_MOST
                && !landings.iter().any(|l| l.area == *n)
            {
                landings.push(data::worlds::Landing {
                    area: *n,
                    entrance,
                    picture: None,
                    reach: true,
                });
            }
        }
        // Without a landing of its own, a landing starts a visit.
        if landings.is_empty()
            && let Some(n) = first
        {
            landings.push(data::worlds::Landing {
                area: n,
                entrance: world.first_entrance,
                picture: None,
                reach: false,
            });
        }
        data::worlds::MapSpot {
            at: m.at,
            picture: picture(&m.symbol),
            width: m.size,
            model_tall: model.as_ref().map_or(0, |(_, tall)| *tall),
            model: model.map(|(bytes, _)| bytes),
            model_turn: m.model_turn,
            model_spin: m.model_spin,
            landings,
            about: m.about.clone(),
            route: m.route.clone(),
        }
    });
    // The world's own pictures: a sheet is read whole (the menu's and the
    // window's are as large as the game's), an icon as any picture.
    let sheet = |path: &Option<String>| {
        path.as_ref()
            .and_then(|p| file(p))
            .and_then(|b| data::worlds::sheet_picture(&b))
            .map(std::sync::Arc::new)
    };
    let a = &world.assets;
    let own = data::worlds::Own {
        menu: sheet(&a.menu_picture),
        window: sheet(&a.window_picture),
        journal: picture(&a.journal_icon),
        save: picture(&a.save_icon),
    };
    data::worlds::set(index, |m| {
        if let Some(n) = first {
            m.first = (n, world.first_entrance);
        }
        m.back = back;
        m.map = map;
        m.own = own;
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
    /// The entrance beside the room's world point (a save point with the
    /// World Map row), when it has one: a landing spot once reached.
    pub world_point: Option<i64>,
    pub exits: Vec<Exit>,
    /// The story flags its things, doors and boxes wait on, and those they
    /// set (`data::made_story`).
    pub waits: Vec<data::made_story::Flag>,
    pub sets: Vec<data::made_story::Flag>,
    /// Why the recipe could not be read.
    pub problem: Option<String>,
}

/// A room's facts from its map recipe (`None`: the mod has no such recipe).
pub fn facts(map: &str, recipe: Option<&Value>) -> Facts {
    let mut out = Facts {
        map: map.to_owned(),
        name: map.to_owned(),
        ..Default::default()
    };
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
            out.world_point = a.world_point_entrance();
            out.waits = a
                .things
                .iter()
                .flat_map(|t| [t.rule.after.clone(), t.rule.until.clone()])
                .flatten()
                .collect();
            out.sets = a
                .things
                .iter()
                .filter_map(|t| t.sets.clone())
                .chain(a.boxes.iter().filter_map(|b| b.sets.clone()))
                .collect();
            let names: Vec<String> = recipe
                .pointer("/area/things")
                .and_then(Value::as_array)
                .map(|l| {
                    l.iter()
                        .map(|t| {
                            t.get("name")
                                .and_then(Value::as_str)
                                .unwrap_or_default()
                                .to_owned()
                        })
                        .collect()
                })
                .unwrap_or_default();
            // (Props are not things of the area: the indexes are the
            // recipe's own.)
            let kinds: Vec<&str> = recipe
                .pointer("/area/things")
                .and_then(Value::as_array)
                .map(|l| {
                    l.iter()
                        .map(|t| t.get("kind").and_then(Value::as_str).unwrap_or_default())
                        .collect()
                })
                .unwrap_or_default();
            let mut doors = kinds
                .iter()
                .enumerate()
                .filter(|(_, k)| **k == "door")
                .map(|(i, _)| i);
            for t in a.things.iter().filter(|t| t.kind == ThingKind::Door) {
                let thing = doors.next().unwrap_or(0);
                out.exits.push(Exit {
                    name: names.get(thing).cloned().unwrap_or_default(),
                    to: (
                        t.to_world.clone().unwrap_or_else(|| a.world.clone()),
                        t.to as u8,
                    ),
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

/// The box a model's points lie in, as its file has them: its low and its
/// high corner (None: it has no points).
pub fn model_bounds(model: &crate::import::Imported) -> Option<([f32; 3], [f32; 3])> {
    model
        .parts
        .iter()
        .flat_map(|p| &p.positions)
        .fold(None, |b, p| {
            let (low, high) = b.unwrap_or((*p, *p));
            Some((
                [low[0].min(p[0]), low[1].min(p[1]), low[2].min(p[2])],
                [high[0].max(p[0]), high[1].max(p[1]), high[2].max(p[2])],
            ))
        })
}

/// Which of the world's own pictures (`assets.menu_picture` and the like)
/// are not in the mod, in plain words: the world shows what it borrows in
/// their place. `has_file` says whether the mod has a file.
pub fn check_own(world: &World, has_file: &dyn Fn(&str) -> bool) -> Vec<String> {
    let a = &world.assets;
    [
        (
            &a.menu_picture,
            "command menu's picture",
            "the borrowed menu",
        ),
        (
            &a.window_picture,
            "talk window's picture",
            "the borrowed window",
        ),
        (&a.journal_icon, "journal icon", "the borrowed world's icon"),
        (&a.save_icon, "save card icon", "the borrowed world's icon"),
    ]
    .into_iter()
    .filter_map(|(path, what, instead)| {
        let p = path.as_ref().filter(|p| !has_file(p))?;
        Some(format!(
            "The world's {what}, {p}, is not in the mod: {instead} is shown."
        ))
    })
    .collect()
}

/// What is wrong with the world's place on the world map, in plain words
/// (none without a `map` block: the world is then reached through rooms
/// only). `has_file` says whether the mod has a file.
pub fn check_map(world: &World, rooms: &[Facts], has_file: &dyn Fn(&str) -> bool) -> Vec<String> {
    let mut out = Vec::new();
    let Some(map) = &world.map else {
        return out;
    };
    let code = data::worlds::index(&world.id).map(data::worlds::code_or_zz);
    let own = |f: &Facts| f.new && f.room.as_ref().map(|(w, _)| w.as_str()) == code;
    if let Some(p) = map.symbol.as_ref().filter(|p| !has_file(p)) {
        out.push(format!(
            "The world map symbol's picture, {p}, is not in the mod: the test symbol is shown."
        ));
    }
    if let Some(p) = map.model.as_ref().filter(|p| !has_file(p)) {
        out.push(format!(
            "The world map symbol's model, {p}, is not in the mod: the picture is shown."
        ));
    }
    if map.landings.len() > LANDINGS_MOST {
        out.push(format!(
            "The world has {} landing spots and the landing menu shows {LANDINGS_MOST}: the rest are left out.",
            map.landings.len()
        ));
    }
    for (i, l) in map.landings.iter().enumerate() {
        let n = i + 1;
        match rooms.iter().find(|f| f.map == l.room) {
            None => out.push(format!("Landing spot {n} is in {}, which is not one of the world's rooms.", l.room)),
            Some(f) if !own(f) => out.push(format!(
                "Landing spot {n} is in {}, a room of the game: a landing on this world leads to its own rooms.",
                words(f)
            )),
            Some(f) if !f.entrances.contains(&i64::from(l.entrance)) => out.push(format!(
                "Landing spot {n} is at entrance {} of {}, which has none such.",
                l.entrance,
                words(f)
            )),
            Some(_) => {}
        }
        if let Some(p) = l.picture.as_ref().filter(|p| !has_file(p)) {
            out.push(format!(
                "Landing spot {n}'s picture, {p}, is not in the mod: the symbol's is shown."
            ));
        }
    }
    // A route whose object stands in the world's own symbol cannot be
    // reached once the world is open (the landing command is nearer).
    if let Some(route) = &map.route {
        let apart = (f64::from(route.at[0] - map.at[0])).hypot(f64::from(route.at[1] - map.at[1]));
        if apart < f64::from(map.size) {
            out.push(format!(
                "The Gummi route stands {} units from the world's symbol, which is {} wide: move it farther off, or the symbol covers it once the world is open.",
                apart.round(),
                map.size
            ));
        }
    }
    if map.landings.is_empty()
        && !world
            .first
            .as_ref()
            .is_some_and(|name| rooms.iter().any(|f| &f.map == name && own(f)))
    {
        out.push(
            "The world is on the world map and a landing has nowhere to lead: give it a landing spot, or mark one of its own rooms as the first."
                .to_owned(),
        );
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
            out.push(format!(
                "The room {} names no room of the game's kind (its map recipe has no room number).",
                f.name
            ));
        }
    }
    // Two rooms of one number.
    for (i, a) in rooms.iter().enumerate() {
        if a.room.is_some() && rooms[..i].iter().any(|b| b.room == a.room) {
            out.push(format!(
                "Two rooms are {}: each room needs a number of its own.",
                words(a)
            ));
        }
    }
    // The first room.
    let first = match &world.first {
        Some(name) => {
            let found = rooms.iter().position(|f| &f.map == name);
            if found.is_none() {
                out.push(format!(
                    "The first room, {name}, is not one of the world's rooms."
                ));
            }
            if let Some(f) = found.map(|i| &rooms[i])
                && f.new
                && !f.entrances.contains(&i64::from(world.first_entrance))
            {
                out.push(format!(
                    "A visit starts at entrance {} of {}, which has none such.",
                    world.first_entrance,
                    words(f)
                ));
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
            let exit = if e.name.is_empty() {
                format!("exit {}", n + 1)
            } else {
                format!("the exit {}", e.name)
            };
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
                None if e.to.0 == area::WORLD_MAP || game_room(&e.to.0, e.to.1) => {}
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
            out.push(format!(
                "Nothing leads to {}: no exit of another room goes there.",
                words(f)
            ));
        }
    }
    // A flag of the world's own that something waits on and nothing sets
    // (a name typed two ways). Another world's flags are that world's.
    let own = |f: &&data::made_story::Flag| matches!(f, data::made_story::Flag::Made { world: w, .. } if *w == world.id);
    let map_rule = world.map.as_ref().map(|m| &m.rule);
    let mut told: Vec<&data::made_story::Flag> = Vec::new();
    for (place, flag) in rooms
        .iter()
        .flat_map(|f| f.waits.iter().map(move |w| (words(f), w)))
        .chain(
            map_rule
                .into_iter()
                .flat_map(|r| [r.after.as_ref(), r.until.as_ref()])
                .flatten()
                .map(|w| ("the world map".to_owned(), w)),
        )
        .filter(|(_, w)| own(w))
    {
        if !told.contains(&flag) && !rooms.iter().any(|f| f.sets.contains(flag)) {
            told.push(flag);
            let name = match flag {
                data::made_story::Flag::Made { name, .. } => name.as_str(),
                data::made_story::Flag::Game(_) => "",
            };
            out.push(format!(
                "In {place}, something waits on the flag {name}, which nothing in the world sets."
            ));
        }
    }
    out
}

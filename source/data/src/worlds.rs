//! The one list of worlds: the game's 19, then the worlds mods add.
//!
//! A world of the game has a number (0 to 18) and a two-letter code its
//! files carry (`tt`, `map/tt05.map`). A made world is named by a name of
//! its own in recipes and saves (`sky_port`, its room 5 `sky_port05`). Its
//! number (19 and up) and its file code are handed out when it is
//! registered, in the order mods are read, and hold for this run of the
//! game only: nothing kept between runs may hold them.
//!
//! What the game keeps in 19-wide tables (the command menu's look, text
//! colours, the world's messages, its party) a made world borrows from one
//! world of the game, its `like` world, until it brings its own.

use std::sync::RwLock;

/// The game's world codes in its order (world number -> code).
pub const GAME: [&str; 19] = [
    "zz", "es", "tt", "di", "hb", "bb", "he", "al", "mu", "po", "lk", "lm", "dc", "wi", "nm", "wm",
    "ca", "tr", "eh",
];

/// How many worlds the game has of its own.
pub const GAME_COUNT: u8 = 19;

/// The most worlds mods may add in one run (the codes there are).
pub const MADE_MOST: usize = FIRST.len() * 26;

/// The first letters of made worlds' codes: no world of the game starts
/// with one of them. (104 worlds: a new room's name message is numbered by
/// its world, and those numbers end at world 127, `creator::area`.)
const FIRST: [char; 4] = ['x', 'y', 'q', 'j'];

/// The world a made world is like when its recipe names none: Twilight Town.
pub const LIKE: u8 = 2;

/// A world a mod added.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Made {
    /// Its own name (`sky_port`): 3 to 24 lower-case letters, digits and
    /// `_`, a letter first. (A room's name is the world's and two digits,
    /// and no code of the game is that long: `tt05` is never a made room.)
    pub id: String,
    /// What it is called.
    pub name: String,
    /// Its number in this run.
    pub index: u8,
    /// Its file code in this run (`xa`).
    pub code: &'static str,
    /// The world of the game it borrows from.
    pub like: u8,
    /// What its enemies' level is.
    pub battle_level: u8,
    /// Its first room and the entrance a visit starts at.
    pub first: (u8, u8),
    /// A room of the game to stand in when the world is not there (a save
    /// made in it, loaded without its mod): world, room, entrance.
    pub back: Option<(u8, u8, u8)>,
}

static MADE: RwLock<Vec<Made>> = RwLock::new(Vec::new());

/// Whether `id` can be a made world's own name.
pub fn id_ok(id: &str) -> bool {
    let mut chars = id.chars();
    chars.next().is_some_and(|c| c.is_ascii_lowercase())
        && id.len() >= 3
        && id.len() <= 24
        && id.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
}

fn code_of(k: usize) -> Option<String> {
    let first = FIRST.get(k / 26)?;
    Some(format!("{first}{}", char::from(b'a' + (k % 26) as u8)))
}

/// Adds the world `id` (or finds it: a world registered twice is one world)
/// and answers its number. None: the name cannot be a world's, or there is
/// no number left.
pub fn register(id: &str, name: &str) -> Option<u8> {
    if !id_ok(id) {
        return None;
    }
    let mut made = MADE.write().unwrap_or_else(|e| e.into_inner());
    if let Some(m) = made.iter().find(|m| m.id == id) {
        return Some(m.index);
    }
    let k = made.len();
    let code: &'static str = Box::leak(code_of(k)?.into_boxed_str());
    let index = u8::try_from(usize::from(GAME_COUNT) + k).ok()?;
    made.push(Made {
        id: id.to_string(),
        name: name.to_string(),
        index,
        code,
        like: LIKE,
        battle_level: 1,
        first: (0, 0),
        back: None,
    });
    Some(index)
}

/// Changes the made world of number `index` (its recipe's values).
pub fn set(index: u8, change: impl FnOnce(&mut Made)) {
    let mut made = MADE.write().unwrap_or_else(|e| e.into_inner());
    if let Some(m) = made.iter_mut().find(|m| m.index == index) {
        change(m);
    }
}

/// The made world of number `index`.
pub fn made(index: u8) -> Option<Made> {
    let made = MADE.read().unwrap_or_else(|e| e.into_inner());
    made.get(usize::from(index).checked_sub(usize::from(GAME_COUNT))?).cloned()
}

/// Every made world, in number order.
pub fn all_made() -> Vec<Made> {
    MADE.read().unwrap_or_else(|e| e.into_inner()).clone()
}

/// How many worlds there are: the game's and the made ones.
pub fn count() -> usize {
    usize::from(GAME_COUNT) + MADE.read().unwrap_or_else(|e| e.into_inner()).len()
}

/// Whether `index` is a world of the game.
pub fn of_game(index: u8) -> bool {
    index < GAME_COUNT
}

/// The file code of world `index` (`tt`, a made world's `xa`).
pub fn code(index: u8) -> Option<&'static str> {
    match GAME.get(usize::from(index)) {
        Some(code) => Some(code),
        None => made(index).map(|m| m.code),
    }
}

/// As [`code`], with the game's `zz` for a number no world has.
pub fn code_or_zz(index: u8) -> &'static str {
    code(index).unwrap_or(GAME[0])
}

/// The number of the world with this file code or own name.
pub fn index(text: &str) -> Option<u8> {
    if let Some(i) = GAME.iter().position(|w| *w == text) {
        return Some(i as u8);
    }
    let made = MADE.read().unwrap_or_else(|e| e.into_inner());
    made.iter().find(|m| m.code == text || m.id == text).map(|m| m.index)
}

/// The world of the game whose tables answer for `index`: itself, a made
/// world's `like` world, Twilight Town for a number no world has.
pub fn base(index: u8) -> u8 {
    if of_game(index) {
        index
    } else {
        made(index).map_or(LIKE, |m| m.like.min(GAME_COUNT - 1))
    }
}

/// A room's name as recipes and saves write it: `tt05`, `sky_port05`.
pub fn room_name(index: u8, room: u8) -> String {
    match made(index) {
        Some(m) => format!("{}{room:02}", m.id),
        None => format!("{}{room:02}", code_or_zz(index)),
    }
}

/// A room's name read: `tt05`, `xa05` or `sky_port05` (with or without
/// `map/` and `.map`) as its world's number and the room.
pub fn room_of(text: &str) -> Option<(u8, u8)> {
    let room = text.trim().trim_start_matches("map/").trim_end_matches(".map");
    let digits = room.len().checked_sub(2)?;
    let (world, n) = room.split_at_checked(digits)?;
    if !n.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    Some((index(&world.to_ascii_lowercase())?, n.parse().ok()?))
}

/// A mod's file path as the game reads it in this run: a made world's room
/// is named by the world's own name in a mod (`map/sky_port05.map`,
/// `remastered/map/sky_port05.map/-0.dds`, `ard/us/sky_port05.ard`) and by
/// the world's file code in the game (`map/xa05.map`).
pub fn path_in_run(path: &str) -> std::borrow::Cow<'_, str> {
    let made = all_made();
    if made.is_empty() {
        return path.into();
    }
    let part = |part: &str| -> Option<String> {
        let (stem, rest) = part.split_at(part.find('.').unwrap_or(part.len()));
        let lower = stem.to_ascii_lowercase();
        let (world, n) = lower.split_at_checked(lower.len().checked_sub(2)?)?;
        if !n.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        let m = made.iter().find(|m| m.id == world)?;
        Some(format!("{}{n}{rest}", m.code))
    };
    if !path.split('/').any(|p| part(p).is_some()) {
        return path.into();
    }
    path.split('/')
        .map(|p| part(p).unwrap_or_else(|| p.to_owned()))
        .collect::<Vec<_>>()
        .join("/")
        .into()
}

/// Every world's file code, in number order: the game's, then the made
/// worlds'.
pub fn codes() -> Vec<&'static str> {
    GAME.iter().copied().chain(all_made().into_iter().map(|m| m.code)).collect()
}

/// What a world is named by where the name is kept or shown to a mod: the
/// game's code (`tt`), a made world's own name (`sky_port`).
pub fn name(index: u8) -> String {
    match made(index) {
        Some(m) => m.id,
        None => code_or_zz(index).to_owned(),
    }
}

static SHOWN: RwLock<Vec<&'static str>> = RwLock::new(Vec::new());

/// What a made world is called, as text that lasts (kept once for each
/// name): None for a world of the game, which has its own names.
pub fn shown(index: u8) -> Option<&'static str> {
    let name = made(index)?.name;
    if let Some(kept) = SHOWN.read().unwrap_or_else(|e| e.into_inner()).iter().find(|k| **k == name) {
        return Some(kept);
    }
    let kept: &'static str = Box::leak(name.into_boxed_str());
    SHOWN.write().unwrap_or_else(|e| e.into_inner()).push(kept);
    Some(kept)
}

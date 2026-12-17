//! The one list of worlds: the game's 19, then the worlds mods add.
//!
//! A world of the game has a number (0 to 18) and a two-letter code its
//! files carry (`tt`, `map/tt05.map`). A made world is named by a name of
//! its own in recipes and saves (`sky_port`, its room 5 `sky_port05`). Its
//! number (19 and up) and its file code are handed out when it is
//! registered, in the order mods are read, and hold for this run of the
//! game only: nothing kept between runs may hold them.
//!
//! What the game keeps in 19-wide tables or in files named by a world's
//! code (the command menu's look, text colours, the talk window, footsteps,
//! battle voices) a made world takes from a world of the game: each from the
//! world its recipe names for it ([`Assets`]), else from its `like` world.
//! Its friend, its party and its music are its own or none.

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

/// A picture a mod brings for a made world: its size and its RGBA bytes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Picture {
    pub size: [u32; 2],
    pub rgba: Vec<u8>,
}

/// A place a landing on a made world puts Sora, and its picture on the
/// landing menu (None: the world's symbol).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Landing {
    pub area: u8,
    pub entrance: u8,
    pub picture: Option<std::sync::Arc<Picture>>,
    /// A world point of the room (a save point with the World Map row):
    /// the landing menu lists it once Sora has been in the room, as it
    /// lists the game's own ([`landing_point`]).
    pub reach: bool,
}

/// The world points left for made worlds: the save keeps 64, and the game
/// has 54 (`00worldpoint.bin`).
pub const MADE_POINTS: [u32; 2] = [54, 63];

/// The world point of a made world's room that is a landing spot once
/// reached: one of the save's points the game leaves free, picked by the
/// world's own name and the room, so it is the same on every start (the
/// next free one where two would share). None: the room is no such landing
/// spot, or no point is left; the landing is then listed from the start.
pub fn landing_point(world: u8, area: u8) -> Option<u32> {
    let [first, last] = MADE_POINTS;
    let count = u64::from(last - first + 1);
    let made = MADE.read().unwrap_or_else(|e| e.into_inner());
    let mut names: Vec<(&str, u8, u8)> = made
        .iter()
        .flat_map(|m| {
            m.map
                .iter()
                .flat_map(|spot| &spot.landings)
                .filter(|l| l.reach)
                .map(|l| (m.id.as_str(), m.index, l.area))
        })
        .collect();
    names.sort();
    names.dedup();
    let mut taken: Vec<u32> = Vec::new();
    for (id, index, room) in names {
        let mut h = 0xcbf2_9ce4_8422_2325u64;
        for b in id.bytes().chain([room]) {
            h = (h ^ u64::from(b)).wrapping_mul(0x0000_0100_0000_01b3);
        }
        let point = (0..count)
            .map(|k| first + ((h % count + k) % count) as u32)
            .find(|p| !taken.contains(p));
        if let Some(p) = point {
            taken.push(p);
        }
        if (index, room) == (world, area) {
            return point;
        }
    }
    None
}

/// A made world's place on the world map.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MapSpot {
    /// Where its symbol stands: x and z in the map's own units (Twilight
    /// Town's symbol is at 4137, 3551; Hollow Bastion's at 2993, -3147).
    pub at: [i32; 2],
    /// Its symbol's picture (None: the test symbol) and how wide it is
    /// drawn, in the map's units.
    pub picture: Option<std::sync::Arc<Picture>>,
    pub width: u16,
    /// A model of the mod's that stands as the symbol in place of the
    /// picture (a `.glb`'s bytes), drawn `width` wide. The picture stays
    /// the world's on the landing menu.
    pub model: Option<std::sync::Arc<Vec<u8>>>,
    /// How tall the model stands when it is drawn `width` wide, in the
    /// map's units.
    pub model_tall: u16,
    /// How the model is turned about up, in degrees, and the seconds one
    /// turn of its own takes (0: it stands still).
    pub model_turn: u16,
    pub model_spin: u16,
    /// Where a landing puts Sora, the first first on the menu. Empty: the
    /// world's first room.
    pub landings: Vec<Landing>,
    /// What the landing menu says about the world.
    pub about: String,
    /// The Gummi route that leads to the world (None: its symbol stands on
    /// the map without a flight).
    pub route: Option<Route>,
}

/// A made world's Gummi route on the world map [rewrite design: the game's
/// nine routes are objects of the map's script, each bound to a flight by
/// its number]. A made world's route is a copy of one of those objects at a
/// place of the world's own; it flies that route's flight, with its
/// missions, its records and its treasures. The world's symbol stands on
/// the map once the route has been flown to its end (`ROUTE_FLAG`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Route {
    /// Which of the game's flights it is: 1 to 9.
    pub flight: u8,
    /// Where the route's object stands: x and z in the map's units.
    pub at: [i32; 2],
    /// What the route is called (None: the flight's own name).
    pub name: Option<String>,
}

/// The story flag of a made world (`made_story`) that a flight of its
/// route to the end sets: the world's symbol waits on it.
pub const ROUTE_FLAG: &str = "route_flown";

/// The most letters of a route's own name (the game's own are up to 16).
pub const ROUTE_NAME_MOST: usize = 20;

/// A made route's number among the map's routes: `ROUTE + k` is the route
/// of made world number `19 + k` (the game's own are 1 to 9).
pub const ROUTE: u8 = 100;

/// The number of made world `index`'s route on the map.
pub fn route_number(index: u8) -> Option<u8> {
    made(index)?.map.as_ref()?.route.as_ref()?;
    ROUTE.checked_add(index.checked_sub(GAME_COUNT)?)
}

/// The made world whose route is number `route` on the map, and the route.
pub fn of_route(route: u8) -> Option<(Made, Route)> {
    let made = made(GAME_COUNT.checked_add(route.checked_sub(ROUTE)?)?)?;
    let route = made.map.as_ref()?.route.clone()?;
    Some((made, route))
}

/// The world map's entrances beside the made worlds' routes:
/// `ROUTE_ENTRANCE + k` is beside the route of made world number `19 + k`
/// (the game's own routes' are 13 to 21).
pub const ROUTE_ENTRANCE: u8 = 180;

/// The world map's entrance beside made world `index`'s route.
pub fn route_entrance(index: u8) -> Option<u8> {
    made(index)?.map.as_ref()?.route.as_ref()?;
    ROUTE_ENTRANCE.checked_add(index.checked_sub(GAME_COUNT)?)
}

/// The made world whose route the world map's `entrance` is beside.
pub fn of_route_entrance(entrance: u8) -> Option<Made> {
    made(GAME_COUNT.checked_add(entrance.checked_sub(ROUTE_ENTRANCE)?)?)
        .filter(|m| m.map.as_ref().is_some_and(|s| s.route.is_some()))
}

/// The widest a made world's symbol is drawn, and the narrowest, in the
/// map's units (the game's own symbols are about 1500 to 3000 wide).
pub const SYMBOL_WIDTHS: [u16; 2] = [400, 4000];

/// How wide a symbol is drawn when its recipe does not say.
pub const SYMBOL_WIDTH: u16 = 1600;

/// How far from the map's middle a symbol may stand (the game's own stand
/// within 12000 of it, The World That Never Was at 15000).
pub const MAP_REACH: i32 = 16000;

/// The most pixels a side of a mod's picture keeps (a larger one is made
/// smaller as it is read).
const PICTURE_SIDE: u32 = 512;

/// The most pixels a side of a mod's sheet keeps (a command menu's or a
/// talk window's picture: the game's own are up to 2048 a side).
const SHEET_SIDE: u32 = 4096;

/// A mod's picture file (a PNG), read: None when it is not a picture.
pub fn picture(bytes: &[u8]) -> Option<Picture> {
    picture_within(bytes, PICTURE_SIDE)
}

/// A mod's picture of a sheet of the game's (a command menu's, a talk
/// window's), read whole: [`Picture::fitted`] sizes it to the sheet.
pub fn sheet_picture(bytes: &[u8]) -> Option<Picture> {
    picture_within(bytes, SHEET_SIDE)
}

impl Picture {
    /// The picture as a sheet of the game's `base` pixels (its size before
    /// the HD picture's `scale`): as it is when it is a whole number of
    /// times the sheet's size, else made the HD picture's size. Answers the
    /// picture and how many of its pixels one of the sheet's is.
    pub fn fitted(&self, base: [u32; 2], scale: u32) -> Option<(Picture, u32)> {
        if base[0] == 0 || base[1] == 0 || scale == 0 {
            return None;
        }
        let times = self.size[0] / base[0];
        if times > 0 && self.size == [base[0] * times, base[1] * times] {
            return Some((self.clone(), times));
        }
        let image = image::RgbaImage::from_raw(self.size[0], self.size[1], self.rgba.clone())?;
        let size = [base[0] * scale, base[1] * scale];
        let image = image::imageops::resize(
            &image,
            size[0],
            size[1],
            image::imageops::FilterType::Triangle,
        );
        Some((
            Picture {
                size,
                rgba: image.into_raw(),
            },
            scale,
        ))
    }

    /// The picture made `size` pixels, whatever its own shape (an icon in
    /// the place of one of the game's).
    pub fn sized(&self, size: [u32; 2]) -> Option<Picture> {
        if size[0] == 0 || size[1] == 0 {
            return None;
        }
        if self.size == size {
            return Some(self.clone());
        }
        let image = image::RgbaImage::from_raw(self.size[0], self.size[1], self.rgba.clone())?;
        let image = image::imageops::resize(
            &image,
            size[0],
            size[1],
            image::imageops::FilterType::Triangle,
        );
        Some(Picture {
            size,
            rgba: image.into_raw(),
        })
    }

    /// The picture in a frame of `size` pixels with its own shape kept: as
    /// large as fits, in the middle, see-through beside it (an icon of any
    /// shape in the place of one of the game's).
    pub fn framed(&self, size: [u32; 2]) -> Option<Picture> {
        if size[0] == 0 || size[1] == 0 || self.size[0] == 0 || self.size[1] == 0 {
            return None;
        }
        let times =
            (size[0] as f32 / self.size[0] as f32).min(size[1] as f32 / self.size[1] as f32);
        let inner = [
            ((self.size[0] as f32 * times).round() as u32).clamp(1, size[0]),
            ((self.size[1] as f32 * times).round() as u32).clamp(1, size[1]),
        ];
        if inner == size {
            return self.sized(size);
        }
        let small = self.sized(inner)?;
        let mut rgba = vec![0u8; size[0] as usize * size[1] as usize * 4];
        let (left, top) = (
            ((size[0] - inner[0]) / 2) as usize,
            ((size[1] - inner[1]) / 2) as usize,
        );
        let row = inner[0] as usize * 4;
        for y in 0..inner[1] as usize {
            let to = ((top + y) * size[0] as usize + left) * 4;
            rgba[to..to + row].copy_from_slice(&small.rgba[y * row..(y + 1) * row]);
        }
        Some(Picture { size, rgba }.bled())
    }

    /// The picture with the colour of its see-through pixels taken from
    /// the pixels beside them, so that a soft edge drawn blended takes no
    /// dark rim from them.
    pub fn bled(&self) -> Picture {
        let (w, h) = (self.size[0] as usize, self.size[1] as usize);
        let mut rgba = self.rgba.clone();
        let mut known: Vec<bool> = rgba.chunks_exact(4).map(|p| p[3] > 0).collect();
        for _ in 0..8 {
            let mut next = known.clone();
            let mut changed = false;
            for y in 0..h {
                for x in 0..w {
                    let at = y * w + x;
                    if known[at] {
                        continue;
                    }
                    let mut sum = [0u32; 3];
                    let mut count = 0u32;
                    for (dx, dy) in [
                        (-1i32, 0i32),
                        (1, 0),
                        (0, -1),
                        (0, 1),
                        (-1, -1),
                        (1, -1),
                        (-1, 1),
                        (1, 1),
                    ] {
                        let (nx, ny) = (x as i32 + dx, y as i32 + dy);
                        if nx < 0 || ny < 0 || nx >= w as i32 || ny >= h as i32 {
                            continue;
                        }
                        let n = ny as usize * w + nx as usize;
                        if known[n] {
                            for k in 0..3 {
                                sum[k] += u32::from(rgba[n * 4 + k]);
                            }
                            count += 1;
                        }
                    }
                    if count > 0 {
                        for k in 0..3 {
                            rgba[at * 4 + k] = (sum[k] / count) as u8;
                        }
                        next[at] = true;
                        changed = true;
                    }
                }
            }
            known = next;
            if !changed {
                break;
            }
        }
        Picture {
            size: self.size,
            rgba,
        }
    }
}

fn picture_within(bytes: &[u8], side: u32) -> Option<Picture> {
    let image = image::load_from_memory_with_format(bytes, image::ImageFormat::Png).ok()?;
    let image = if image.width().max(image.height()) > side {
        image.resize(side, side, image::imageops::FilterType::Triangle)
    } else {
        image
    };
    let image = image.into_rgba8();
    let size = [image.width(), image.height()];
    (size[0] > 0 && size[1] > 0).then(|| Picture {
        size,
        rgba: image.into_raw(),
    })
}

/// The test symbol: what a made world shows on the map when its recipe
/// names no picture of its own. A small planet with a ring, drawn here
/// (256 by 256), so that Mythril Studio and the game show the same one.
pub fn test_symbol() -> Picture {
    const SIDE: u32 = 256;
    let mut rgba = vec![0u8; (SIDE * SIDE * 4) as usize];
    let mix = |a: [f32; 3], b: [f32; 3], t: f32| {
        [0, 1, 2].map(|k| a[k] + (b[k] - a[k]) * t.clamp(0., 1.))
    };
    // Coverage of an edge at signed distance `d` (inside is negative).
    let cover = |d: f32| (0.5 - d).clamp(0., 1.);
    for y in 0..SIDE {
        for x in 0..SIDE {
            let (px, py) = (x as f32 + 0.5 - 128., y as f32 + 0.5 - 128.);
            // (colour, alpha) layers, back to front.
            let mut colour = [0f32; 3];
            let mut alpha = 0f32;
            let mut over = |c: [f32; 3], a: f32| {
                let a = a.clamp(0., 1.);
                let out = a + alpha * (1. - a);
                if out > 0. {
                    colour = [0, 1, 2].map(|k| (c[k] * a + colour[k] * alpha * (1. - a)) / out);
                }
                alpha = out;
            };
            // The ring: an ellipse turned a little, in two bands.
            let (s, c) = (-0.35f32).sin_cos();
            let (rx, ry) = (px * c - py * s, px * s + py * c);
            let ring = ((rx / 118.).powi(2) + (ry / 30.).powi(2)).sqrt();
            let band =
                |from: f32, to: f32| cover((from - ring) * 30.).min(cover((ring - to) * 30.));
            let ring_alpha = band(0.80, 1.0).max(0.6 * band(0.66, 0.76));
            let ring_colour = mix([1.0, 0.86, 0.42], [1.0, 0.62, 0.22], (ring - 0.66) / 0.34);
            // The far half of the ring goes behind the planet.
            if ry < 0. {
                over(ring_colour, ring_alpha);
            }
            // The planet: lit from the upper left, with two soft bands.
            let d = (px * px + py * py).sqrt();
            let lit = ((px + 34.).powi(2) + (py + 40.).powi(2)).sqrt() / 150.;
            let mut body = mix([0.55, 0.93, 0.98], [0.10, 0.22, 0.56], lit);
            let stripe = ((py + px * 0.25) / 15.).sin() * 0.5 + 0.5;
            body = mix(body, [0.30, 0.78, 0.74], 0.22 * stripe);
            over(body, cover(d - 74.));
            // Its rim, so that it reads on a bright sky.
            over([0.04, 0.08, 0.26], 0.85 * cover((d - 74.).abs() - 1.6));
            if ry >= 0. {
                over(ring_colour, ring_alpha);
            }
            let at = ((y * SIDE + x) * 4) as usize;
            for k in 0..3 {
                rgba[at + k] = (colour[k].clamp(0., 1.) * 255. + 0.5) as u8;
            }
            rgba[at + 3] = (alpha * 255. + 0.5) as u8;
        }
    }
    Picture {
        size: [SIDE, SIDE],
        rgba,
    }
}

/// The first entrance of the world map that stands for a made world: the
/// map is entered beside the world left, and entrance `MAP_ENTRANCE + k` is
/// beside made world number `19 + k` (the game's own are 0 to 21).
pub const MAP_ENTRANCE: u8 = 100;

/// The world map's entrance beside the made world `index`.
pub fn map_entrance(index: u8) -> Option<u8> {
    made(index)?.map.as_ref()?;
    MAP_ENTRANCE.checked_add(index.checked_sub(GAME_COUNT)?)
}

/// The made world the world map's `entrance` is beside.
pub fn of_map_entrance(entrance: u8) -> Option<Made> {
    if entrance >= ROUTE_ENTRANCE {
        return None;
    }
    made(GAME_COUNT.checked_add(entrance.checked_sub(MAP_ENTRANCE)?)?).filter(|m| m.map.is_some())
}

/// A made world's page in Jiminy's Journal.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Journal {
    /// What the page says about the world: its Summary, and its entry on
    /// the Story page.
    pub text: String,
    /// Its Objective (None: the journal's own "none" line).
    pub objective: Option<String>,
}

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
    /// Its place on the world map (None: it is not on the map).
    pub map: Option<MapSpot>,
    /// What it takes from worlds of the game, and its own party and music.
    pub assets: Assets,
    /// Its page in Jiminy's Journal (None: it has none; its chests are
    /// listed all the same).
    pub journal: Option<Journal>,
    /// The pictures of its own that stand where it would borrow.
    pub own: Own,
}

/// A made world's own pictures, each in place of what it would take from a
/// world of the game (None: it borrows, as [`Assets`] says).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Own {
    /// The command menu's picture: the sheet of the menu it borrows,
    /// painted anew (the menu's shapes stay that menu's).
    pub menu: Option<std::sync::Arc<Picture>>,
    /// The talk window's picture: the sheet of the window it borrows,
    /// painted anew.
    pub window: Option<std::sync::Arc<Picture>>,
    /// Its icon on the journal's page of worlds.
    pub journal: Option<std::sync::Arc<Picture>>,
    /// Its icon on a save's card.
    pub save: Option<std::sync::Arc<Picture>>,
}

/// What of a world of the game a made world can take, each on its own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Asset {
    /// The command menu's look (`<world><n>command.2dd`).
    Menu,
    /// The colours of its text (03system `ftst`).
    Colours,
    /// The talk window's art (the world's message file).
    Window,
    /// Its footsteps (`12soundinfo`).
    Steps,
    /// The party's battle voices (`voice/us/battle/<world>0_*`).
    Voices,
}

/// A made world's choices: for each asset the world of the game it is
/// taken from (None: the `like` world), and what is the world's own.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Assets {
    pub menu: Option<u8>,
    /// Which of that world's command menus (the digit in the file's name;
    /// Hollow Bastion has 0, 1 and 2).
    pub menu_variant: u8,
    pub colours: Option<u8>,
    pub window: Option<u8>,
    pub steps: Option<u8>,
    pub voices: Option<u8>,
    /// The world of the game whose friend joins the party here (None: no
    /// friend, the party is Sora, Donald and Goofy).
    pub friend: Option<u8>,
    /// The party setting of rooms that give none (the area script's
    /// `Party` values: 0 NO_FRIEND, 1 DEFAULT, 2 W_FRIEND, ...).
    pub party: Option<u8>,
    /// The field and battle music of rooms that give none.
    pub music: Option<[u16; 2]>,
}

static MADE: RwLock<Vec<Made>> = RwLock::new(Vec::new());

/// Whether `id` can be a made world's own name.
pub fn id_ok(id: &str) -> bool {
    let mut chars = id.chars();
    chars.next().is_some_and(|c| c.is_ascii_lowercase())
        && id.len() >= 3
        && id.len() <= 24
        && id
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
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
        map: None,
        assets: Assets::default(),
        journal: None,
        own: Own::default(),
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
    made.get(usize::from(index).checked_sub(usize::from(GAME_COUNT))?)
        .cloned()
}

/// Whether `index` is a made world of this run.
pub fn is_made(index: u8) -> bool {
    usize::from(index)
        .checked_sub(usize::from(GAME_COUNT))
        .is_some_and(|k| k < MADE.read().unwrap_or_else(|e| e.into_inner()).len())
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
    made.iter()
        .find(|m| m.code == text || m.id == text)
        .map(|m| m.index)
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

/// The world of the game `index` takes `what` from: itself, or for a made
/// world the one its recipe names for it, else its `like` world.
pub fn asset(index: u8, what: Asset) -> u8 {
    if of_game(index) {
        return index;
    }
    let Some(m) = made(index) else {
        return LIKE;
    };
    let own = match what {
        Asset::Menu => m.assets.menu,
        Asset::Colours => m.assets.colours,
        Asset::Window => m.assets.window,
        Asset::Steps => m.assets.steps,
        Asset::Voices => m.assets.voices,
    };
    own.unwrap_or(m.like).min(GAME_COUNT - 1)
}

/// A made world's command menu: the world of the game and which of its
/// menus (None: `index` is a world of the game, whose rooms say which).
pub fn menu(index: u8) -> Option<(u8, u8)> {
    let m = made(index)?;
    Some((
        m.assets.menu.unwrap_or(m.like).min(GAME_COUNT - 1),
        m.assets.menu_variant,
    ))
}

/// The world whose friend joins the party in `index`: itself, or for a made
/// world the one its recipe names (None: it has no friend).
pub fn friend(index: u8) -> Option<u8> {
    if of_game(index) {
        return Some(index);
    }
    made(index)?.assets.friend.filter(|w| of_game(*w))
}

/// The party setting of a made world's rooms that give none.
pub fn party(index: u8) -> Option<u8> {
    made(index)?.assets.party
}

/// The field and battle music of a made world's rooms that give none.
pub fn music(index: u8) -> Option<[u16; 2]> {
    made(index)?.assets.music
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
    let room = text
        .trim()
        .trim_start_matches("map/")
        .trim_end_matches(".map");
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
    GAME.iter()
        .copied()
        .chain(all_made().into_iter().map(|m| m.code))
        .collect()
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
    if let Some(kept) = SHOWN
        .read()
        .unwrap_or_else(|e| e.into_inner())
        .iter()
        .find(|k| **k == name)
    {
        return Some(kept);
    }
    let kept: &'static str = Box::leak(name.into_boxed_str());
    SHOWN.write().unwrap_or_else(|e| e.into_inner()).push(kept);
    Some(kept)
}

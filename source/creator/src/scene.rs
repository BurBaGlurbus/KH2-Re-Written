//! A made cutscene (Mythril Studio's Cutscene Maker, its docs/cutscene-maker.md):
//! the scene as plain JSON in a mod's `create/cutscenes/<slug>.json`, and
//! everything read from it at a frame, as pure functions on
//! `serde_json::Value`: the tracks and their channels, every tween, the
//! animation layers of an actor, the shot's camera, the screen (fades, bars,
//! shake, slow motion), the subtitles, the 2D faces, the sounds, where each
//! object stands (attached ones in their actor's bone) and an actor's pose.
//! The Studio draws its stage with these and the game's event player plays
//! a made scene with the same ones, so a scene looks the same in both
//! (`main::cutscene::made`). Editing the document is the Studio's.
//!
//! Frames are sixtieths of a second; places are game units in the field's
//! scene frame (+y up, +z forward, the room's own coordinates); angles are
//! degrees. Matrices are column-major `[f32; 16]` (a column of four after
//! the other, as `Mat4::from_cols_array` takes them).
//! [rewrite design: the game's own cutscenes are event scripts; a made
//! scene is sampled directly rather than turned into script commands]
pub mod glb;
pub mod look;
pub mod moving;
pub mod picture;

use data::model_inspection::InspectionModel;
use data::model_inspection_textures::InspectionTextures;
use data::model_texture_play::Shown;
use data::motion::InterpolatedMotion;
use serde_json::{Value, json};
use std::collections::HashMap;

/// The document's format number, and the newest this build reads.
pub const FORMAT: u64 = 1;
/// A new scene's length: ten seconds.
pub const LENGTH: f32 = 600.;
/// Frames a second.
pub const FPS: f32 = 60.;
/// Where a mod's scenes are.
pub const FOLDER: &str = "create/cutscenes";

/// What a track is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Camera,
    Shots,
    Actor,
    Prop,
    Audio,
    Subtitles,
    Effect,
    Screen,
}

impl Kind {
    pub const ALL: [Kind; 8] = [
        Kind::Camera,
        Kind::Shots,
        Kind::Actor,
        Kind::Prop,
        Kind::Audio,
        Kind::Subtitles,
        Kind::Effect,
        Kind::Screen,
    ];

    /// Its word in the file.
    pub fn word(self) -> &'static str {
        match self {
            Kind::Camera => "camera",
            Kind::Shots => "shots",
            Kind::Actor => "actor",
            Kind::Prop => "prop",
            Kind::Audio => "audio",
            Kind::Subtitles => "subtitles",
            Kind::Effect => "effect",
            Kind::Screen => "screen",
        }
    }

    pub fn of(word: &str) -> Option<Kind> {
        Kind::ALL.into_iter().find(|k| k.word() == word)
    }

    /// Its animated channels, in the order rows show them.
    pub fn channels(self) -> &'static [&'static str] {
        match self {
            Kind::Camera => &["position", "target", "roll", "fov"],
            Kind::Actor | Kind::Prop | Kind::Effect => {
                &["position", "rotation", "scale", "opacity"]
            }
            _ => &[],
        }
    }

    /// Its lists of clips (an actor's animations and faces; one list for
    /// the others that hold clips).
    pub fn lists(self) -> &'static [&'static str] {
        match self {
            Kind::Actor => &["clips", "faces"],
            Kind::Prop | Kind::Camera | Kind::Effect => &[],
            _ => &["clips"],
        }
    }

    /// Something placed in the scene (it has a place and is drawn there).
    pub fn placed(self) -> bool {
        matches!(self, Kind::Camera | Kind::Actor | Kind::Prop | Kind::Effect)
    }
}

/// How many numbers a channel's value has.
pub fn width(channel: &str) -> usize {
    match channel {
        "position" | "rotation" | "target" | "scale" => 3,
        _ => 1,
    }
}

/// A channel's value where no key says otherwise.
pub fn default_of(kind: Kind, channel: &str) -> Vec<f32> {
    match (kind, channel) {
        (Kind::Camera, "position") => vec![0., 130., 380.],
        (Kind::Camera, "target") => vec![0., 100., 0.],
        (Kind::Camera, "fov") => vec![40.],
        (_, "scale") => vec![1., 1., 1.],
        (_, "opacity") => vec![1.],
        (_, c) => vec![0.; width(c)],
    }
}

/// The tween from a key to the next.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ease {
    Linear,
    In,
    Out,
    InOut,
    /// A Catmull-Rom curve through the neighbouring keys.
    Smooth,
    /// Stays, then jumps (a cut).
    Hold,
    Back,
    Bounce,
    Elastic,
    /// The game's camera curve: a cubic Hermite through the keys with each
    /// key's own tangents (`Key::tangents`), as an event's camera keys run.
    Curve,
}

/// Every ease: itself, its word in the file, and its words in a menu.
pub const EASES: [(Ease, &str, &str); 10] = [
    (Ease::Linear, "linear", "Linear"),
    (Ease::In, "in", "Ease in"),
    (Ease::Out, "out", "Ease out"),
    (Ease::InOut, "in-out", "Ease in and out"),
    (Ease::Smooth, "smooth", "Smooth curve"),
    (Ease::Hold, "hold", "Hold (a cut)"),
    (Ease::Back, "back", "Overshoot"),
    (Ease::Bounce, "bounce", "Bounce"),
    (Ease::Elastic, "elastic", "Elastic"),
    (Ease::Curve, "curve", "Game curve"),
];

impl Ease {
    pub fn word(self) -> &'static str {
        EASES.iter().find(|e| e.0 == self).map_or("linear", |e| e.1)
    }

    pub fn label(self) -> &'static str {
        EASES.iter().find(|e| e.0 == self).map_or("Linear", |e| e.2)
    }

    pub fn of(word: &str) -> Option<Ease> {
        EASES.iter().find(|e| e.1 == word).map(|e| e.0)
    }

    /// A key's tween when it names none: smooth for a camera's place and
    /// target, else linear.
    pub fn default_for(kind: Kind, channel: &str) -> Ease {
        if kind == Kind::Camera && matches!(channel, "position" | "target") {
            Ease::Smooth
        } else {
            Ease::Linear
        }
    }
}

/// How far along a tween is at `t` (0..1) of the way (Smooth is linear
/// here: its curve comes from the neighbouring keys).
pub fn eased(e: Ease, t: f32) -> f32 {
    use std::f32::consts::PI;
    let t = t.clamp(0., 1.);
    match e {
        Ease::Linear | Ease::Smooth | Ease::Curve => t,
        Ease::In => t * t * t,
        Ease::Out => 1. - (1. - t).powi(3),
        Ease::InOut => {
            if t < 0.5 {
                4. * t * t * t
            } else {
                1. - (-2. * t + 2.).powi(3) / 2.
            }
        }
        Ease::Hold => {
            if t >= 1. {
                1.
            } else {
                0.
            }
        }
        Ease::Back => {
            let c1 = 1.701_58;
            let c3 = c1 + 1.;
            1. + c3 * (t - 1.).powi(3) + c1 * (t - 1.).powi(2)
        }
        Ease::Bounce => bounce_out(t),
        Ease::Elastic => {
            if t <= 0. || t >= 1. {
                t
            } else {
                let c4 = 2. * PI / 3.;
                2f32.powf(-10. * t) * ((t * 10. - 0.75) * c4).sin() + 1.
            }
        }
    }
}

fn bounce_out(t: f32) -> f32 {
    let (n1, d1) = (7.5625, 2.75);
    if t < 1. / d1 {
        n1 * t * t
    } else if t < 2. / d1 {
        let t = t - 1.5 / d1;
        n1 * t * t + 0.75
    } else if t < 2.5 / d1 {
        let t = t - 2.25 / d1;
        n1 * t * t + 0.9375
    } else {
        let t = t - 2.625 / d1;
        n1 * t * t + 0.984_375
    }
}

/// One key of a channel.
#[derive(Clone, Debug, PartialEq)]
pub struct Key {
    pub frame: f32,
    pub value: Vec<f32>,
    pub ease: Ease,
    /// A rotation that goes the long way round to the next key.
    pub long: bool,
    /// Its tangents coming in and going out (each a value a second, one
    /// for each part of the value), for a `Curve` tween (`tin`, `tout`).
    pub tangents: Option<[Vec<f32>; 2]>,
}

// ---------------------------------------------------------------------------
// The scene.

/// The scene a file holds: an old plan (`name`, `where`, `notes` only) or
/// an empty file as an empty scene with one camera, its shots, subtitles,
/// audio and screen tracks; a scene as it is. `where` and `notes` stay.
pub fn upgrade(v: &Value) -> Value {
    let mut out = match v {
        Value::Object(m) => Value::Object(m.clone()),
        _ => json!({}),
    };
    let Some(m) = out.as_object_mut() else {
        return out;
    };
    m.entry("name").or_insert_with(|| json!("New cutscene"));
    m.entry("format").or_insert_with(|| json!(FORMAT));
    m.entry("length").or_insert_with(|| json!(LENGTH));
    m.entry("notes").or_insert_with(|| json!(""));
    m.entry("where").or_insert_with(|| json!(""));
    m.entry("stage").or_insert_with(|| json!({ "map": null }));
    m.entry("markers").or_insert_with(|| json!([]));
    if !m.get("tracks").is_some_and(Value::is_array) {
        let length = m.get("length").and_then(Value::as_f64).unwrap_or(600.);
        m.insert(
            "tracks".into(),
            json!([
                { "id": 1, "kind": "camera", "name": "Camera 1", "keys": {
                    "position": [{ "frame": 0, "value": [0, 130, 380] }],
                    "target": [{ "frame": 0, "value": [0, 100, 0] }],
                    "fov": [{ "frame": 0, "value": 40 }] } },
                { "id": 2, "kind": "shots", "name": "Shots",
                  "clips": [{ "frames": [0, length], "camera": 1 }] },
                { "id": 3, "kind": "audio", "name": "Audio", "clips": [] },
                { "id": 4, "kind": "subtitles", "name": "Subtitles", "clips": [] },
                { "id": 5, "kind": "screen", "name": "Screen", "clips": [] },
            ]),
        );
        m.insert("next_id".into(), json!(6));
    }
    out
}

/// The scene's name (none: "New cutscene").
pub fn scene_name(v: &Value) -> String {
    v.get("name")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|n| !n.is_empty())
        .unwrap_or("New cutscene")
        .to_owned()
}

/// The scene's length in frames.
pub fn length(v: &Value) -> f32 {
    v.get("length")
        .and_then(Value::as_f64)
        .map_or(LENGTH, |l| l as f32)
        .max(1.)
}

pub fn tracks(v: &Value) -> &[Value] {
    v.get("tracks")
        .and_then(Value::as_array)
        .map_or(&[], Vec::as_slice)
}

pub fn id_of(t: &Value) -> u64 {
    t.get("id").and_then(Value::as_u64).unwrap_or(0)
}

pub fn kind_of(t: &Value) -> Option<Kind> {
    Kind::of(t.get("kind").and_then(Value::as_str)?)
}

pub fn name_of(t: &Value) -> String {
    t.get("name")
        .and_then(Value::as_str)
        .map(str::to_owned)
        .unwrap_or_else(|| kind_of(t).map_or("Track", |k| k.word()).to_owned())
}

/// The track with `id`.
pub fn track(v: &Value, id: u64) -> Option<&Value> {
    tracks(v).iter().find(|t| id_of(t) == id)
}

// ---------------------------------------------------------------------------
// Where it plays: the scene's own settings.

/// The game's world codes, by number (`area::progress::WORLDS`).
pub const WORLDS: [&str; 19] = [
    "zz", "es", "tt", "di", "hb", "bb", "he", "al", "mu", "po", "lk", "lm", "dc", "wi", "nm", "wm",
    "ca", "tr", "eh",
];

/// A room: its world's code (a world of the game, `tt`) or own name (a
/// world a mod made, `sky_port`) and its number there.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Room {
    pub world: String,
    pub area: u8,
}

impl Room {
    fn read(v: &Value) -> Option<Room> {
        let world = v.get("world")?.as_str()?.trim().to_ascii_lowercase();
        let area = u8::try_from(v.get("area")?.as_u64()?).ok()?;
        Some(Room { world, area })
    }

    /// Its map as a mod names it, `map/<world><area>.map`: the game's own
    /// file, or a made world's room by the world's own name (the game reads
    /// it by `data::worlds::path_in_run`).
    pub fn map_path(&self) -> String {
        format!("map/{}{:02}.map", self.world, self.area)
    }

    /// The world's number: one of the game's, or a made world of this run.
    pub fn world_number(&self) -> Option<u8> {
        data::worlds::index(&self.world)
    }

    /// Whether its world is one of the game's.
    pub fn of_game(&self) -> bool {
        WORLDS.contains(&&*self.world)
    }

    /// Whether its world can be one: the game's, or a name a made world
    /// can have (whether the mod has that room is for who knows the mod).
    pub fn world_ok(&self) -> bool {
        self.of_game() || data::worlds::id_ok(&self.world)
    }
}

/// When the player enters `room`, the scene plays; `once`: only the first
/// time; `from`: only when the player comes from that room.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Enter {
    pub room: Room,
    pub once: bool,
    pub from: Option<Room>,
}

/// How the scene starts in the game besides the Theater, where every made
/// scene is listed under its mod's name: on entering a room, and in place
/// of one of the game's scenes (`<world>:<area>:<event name>`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Plays {
    pub enter: Option<Enter>,
    pub replace: Option<String>,
}

/// The scene's `plays` block: `{ "enter": { "world", "area", "once",
/// "from": { "world", "area" } }, "replace": "<world>:<area>:<event>" }`,
/// each optional.
pub fn plays(v: &Value) -> Plays {
    let p = v.get("plays").unwrap_or(&Value::Null);
    Plays {
        enter: p.get("enter").and_then(|e| {
            Some(Enter {
                room: Room::read(e)?,
                once: e.get("once").and_then(Value::as_bool).unwrap_or(true),
                from: e.get("from").and_then(Room::read),
            })
        }),
        replace: p
            .get("replace")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|r| !r.is_empty())
            .map(str::to_owned),
    }
}

/// The room the scene stands in (`stage.map`); none: the Studio's floor.
pub fn stage_map(v: &Value) -> Option<Room> {
    Room::read(v.get("stage")?.get("map")?)
}

/// `<world>:<area>:<event name>` split, when it is one.
pub fn event_parts(spec: &str) -> Option<(String, u8, String)> {
    let mut parts = spec.split(':');
    let world = parts.next()?.trim().to_ascii_lowercase();
    let area = parts.next()?.trim().parse::<u8>().ok()?;
    let name = parts.next()?.trim().to_owned();
    (parts.next().is_none() && !name.is_empty() && name.len() <= 4 && WORLDS.contains(&&*world))
        .then_some((world, area, name))
}

// ---------------------------------------------------------------------------
// Channels.

fn numbers(v: &Value, n: usize) -> Option<Vec<f32>> {
    match v {
        Value::Number(x) => Some(vec![x.as_f64()? as f32; n.max(1)]),
        Value::Array(a) => {
            let out: Vec<f32> = a
                .iter()
                .filter_map(|x| x.as_f64().map(|x| x as f32))
                .collect();
            (!out.is_empty()).then(|| {
                let mut out = out;
                out.resize(n.max(out.len()), *out.last().unwrap_or(&0.));
                out.truncate(n.max(1));
                out
            })
        }
        _ => None,
    }
}

/// A channel's keys, ordered by frame.
pub fn keys(t: &Value, channel: &str) -> Vec<Key> {
    let kind = kind_of(t).unwrap_or(Kind::Prop);
    let n = width(channel);
    let mut out: Vec<Key> = t
        .get("keys")
        .and_then(|k| k.get(channel))
        .and_then(Value::as_array)
        .map(|list| {
            list.iter()
                .filter_map(|k| {
                    Some(Key {
                        frame: k.get("frame")?.as_f64()? as f32,
                        value: numbers(k.get("value")?, n)?,
                        ease: k
                            .get("ease")
                            .and_then(Value::as_str)
                            .and_then(Ease::of)
                            .unwrap_or(Ease::default_for(kind, channel)),
                        long: k.get("long").and_then(Value::as_bool) == Some(true),
                        tangents: match (k.get("tin"), k.get("tout")) {
                            (Some(i), Some(o)) => {
                                numbers(i, n).zip(numbers(o, n)).map(|(i, o)| [i, o])
                            }
                            _ => None,
                        },
                    })
                })
                .collect()
        })
        .unwrap_or_default();
    out.sort_by(|a, b| a.frame.total_cmp(&b.frame));
    out
}

/// The channels of a track that hold keys, in its kind's order.
pub fn keyed_channels(t: &Value) -> Vec<&'static str> {
    let Some(kind) = kind_of(t) else {
        return Vec::new();
    };
    kind.channels()
        .iter()
        .copied()
        .filter(|c| {
            t.get("keys")
                .and_then(|k| k.get(*c))
                .and_then(Value::as_array)
                .is_some_and(|a| !a.is_empty())
        })
        .collect()
}

/// Every frame a key of the track is on (any channel), once each.
pub fn key_frames(t: &Value) -> Vec<f32> {
    let mut all: Vec<f32> = keyed_channels(t)
        .into_iter()
        .flat_map(|c| keys(t, c).into_iter().map(|k| k.frame))
        .collect();
    all.sort_by(f32::total_cmp);
    all.dedup_by(|a, b| (*a - *b).abs() < 0.01);
    all
}

/// The short way round from `a` to `b`, in degrees.
fn short(a: f32, b: f32) -> f32 {
    let d = (b - a).rem_euclid(360.);
    a + if d > 180. { d - 360. } else { d }
}

/// The value of a list of keys at `frame` (none: no key). Before the first
/// key its value holds, after the last the last's. A rotation goes the
/// short way per axis unless the key says long.
pub fn sample_keys(list: &[Key], frame: f32, rotation: bool) -> Option<Vec<f32>> {
    let first = list.first()?;
    if list.len() == 1 || frame <= first.frame {
        return Some(first.value.clone());
    }
    // A rotation's keys turned into one unbroken run (each the short or
    // the long way from the one before).
    let mut values: Vec<Vec<f32>> = list.iter().map(|k| k.value.clone()).collect();
    if rotation {
        for i in 1..values.len() {
            if list[i - 1].long {
                continue;
            }
            let prev = values[i - 1].clone();
            for (axis, x) in values[i].iter_mut().enumerate() {
                *x = short(prev.get(axis).copied().unwrap_or(0.), *x);
            }
        }
    }
    let i = list.iter().rposition(|k| k.frame <= frame)?;
    let Some(next) = list.get(i + 1) else {
        return values.last().cloned();
    };
    let a = &list[i];
    let span = (next.frame - a.frame).max(1e-4);
    let t = eased(a.ease, (frame - a.frame) / span);
    let (p1, p2) = (&values[i], &values[i + 1]);
    if a.ease == Ease::Curve {
        // Tangents are a value a second; the span is in seconds. A key
        // without its own tangents takes the chord's slope (a line).
        let seconds = span / FPS;
        let s = ((frame - a.frame) / span).clamp(0., 1.);
        let (s2, s3) = (s * s, s * s * s);
        let chord = |c: usize| {
            (p2.get(c).copied().unwrap_or(0.) - p1.get(c).copied().unwrap_or(0.)) / seconds
        };
        let out_of = |k: &Key, c: usize, which: usize| {
            k.tangents
                .as_ref()
                .and_then(|t| t[which].get(c).copied())
                .unwrap_or_else(|| chord(c))
        };
        return Some(
            (0..p1.len())
                .map(|c| {
                    let (v1, v2) = (p1[c], p2.get(c).copied().unwrap_or(0.));
                    v1 * (2. * s3 - 3. * s2 + 1.)
                        + out_of(a, c, 1) * seconds * (s3 - 2. * s2 + s)
                        + v2 * (-2. * s3 + 3. * s2)
                        + out_of(next, c, 0) * seconds * (s3 - s2)
                })
                .collect(),
        );
    }
    if a.ease == Ease::Smooth {
        let p0 = if i > 0 { &values[i - 1] } else { p1 };
        let p3 = values.get(i + 2).unwrap_or(p2);
        return Some(
            (0..p1.len())
                .map(|c| {
                    let g = |p: &Vec<f32>| p.get(c).copied().unwrap_or(0.);
                    catmull(g(p0), g(p1), g(p2), g(p3), t)
                })
                .collect(),
        );
    }
    Some(
        p1.iter()
            .zip(p2.iter())
            .map(|(x, y)| x + (y - x) * t)
            .collect(),
    )
}

fn catmull(p0: f32, p1: f32, p2: f32, p3: f32, t: f32) -> f32 {
    let (t2, t3) = (t * t, t * t * t);
    0.5 * ((2. * p1)
        + (-p0 + p2) * t
        + (2. * p0 - 5. * p1 + 4. * p2 - p3) * t2
        + (-p0 + 3. * p1 - 3. * p2 + p3) * t3)
}

/// A track's channel at `frame`: its keys' value, else its kind's default.
pub fn sample(t: &Value, channel: &str, frame: f32) -> Vec<f32> {
    let kind = kind_of(t).unwrap_or(Kind::Prop);
    sample_keys(&keys(t, channel), frame, channel == "rotation")
        .unwrap_or_else(|| default_of(kind, channel))
}

// ---------------------------------------------------------------------------
// Clips.

pub fn clips<'a>(t: &'a Value, list: &str) -> &'a [Value] {
    t.get(list)
        .and_then(Value::as_array)
        .map_or(&[], Vec::as_slice)
}

/// A clip's first and last frames.
pub fn frames(c: &Value) -> Option<[f32; 2]> {
    let f = c.get("frames")?.as_array()?;
    let a = f.first()?.as_f64()? as f32;
    let b = f.get(1)?.as_f64()? as f32;
    Some([a.min(b), a.max(b)])
}

pub fn is_off(c: &Value) -> bool {
    c.get("off").and_then(Value::as_bool) == Some(true)
}

pub fn is_locked(c: &Value) -> bool {
    c.get("locked").and_then(Value::as_bool) == Some(true)
}

/// A clip's number (from, speed, volume...) or `d`.
pub fn num(c: &Value, key: &str, d: f32) -> f32 {
    c.get(key).and_then(Value::as_f64).map_or(d, |x| x as f32)
}

/// One animation playing on an actor at a frame: its clip, the tick of the
/// animation it shows, and how much of it (fading in over what is under
/// it).
#[derive(Clone, Debug, PartialEq)]
pub struct Layer {
    pub clip: usize,
    pub tick: f32,
    pub weight: f32,
}

/// The tick of an animation clip `c` at `frame`: from its `from`, at its
/// speed, looping over `natural` ticks when it loops. A clip of one of the
/// game's own scenes may loop over a part of its motion instead
/// (`loop_range`: from and to, in ticks).
pub fn clip_tick(c: &Value, frame: f32, natural: Option<f32>) -> f32 {
    let Some([a, _]) = frames(c) else { return 0. };
    let t = num(c, "from", 0.) + (frame - a).max(0.) * num(c, "speed", 1.);
    if let Some(r) = c.get("loop_range").and_then(Value::as_array)
        && let (Some(lo), Some(hi)) = (
            r.first().and_then(Value::as_f64),
            r.get(1).and_then(Value::as_f64),
        )
    {
        let (lo, hi) = (lo as f32, hi as f32);
        return if t <= hi || hi <= lo {
            t
        } else {
            lo + (t - lo).rem_euclid(hi - lo)
        };
    }
    match natural {
        Some(n) if n > 0. && c.get("loop").and_then(Value::as_bool) == Some(true) => {
            t.rem_euclid(n)
        }
        Some(n) if n > 0. => t.min(n),
        _ => t,
    }
}

/// The animations an actor shows at `frame`, under first: every clip that
/// covers it (the later-starting on top, fading in), else the last pose of
/// the clip that ended last before it holds. Before every clip: none (its
/// rest pose).
pub fn layers(t: &Value, frame: f32, natural: impl Fn(&Value) -> Option<f32>) -> Vec<Layer> {
    let list = clips(t, "clips");
    let mut on: Vec<(f32, usize)> = list
        .iter()
        .enumerate()
        .filter(|(_, c)| !is_off(c))
        .filter_map(|(i, c)| frames(c).map(|f| (f, i)))
        .filter(|(f, _)| f[0] <= frame && frame <= f[1])
        .map(|(f, i)| (f[0], i))
        .collect();
    on.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
    if on.is_empty() {
        let last = list
            .iter()
            .enumerate()
            .filter(|(_, c)| !is_off(c))
            .filter_map(|(i, c)| frames(c).map(|f| (f[1], i)))
            .filter(|(end, _)| *end < frame)
            .max_by(|a, b| a.0.total_cmp(&b.0));
        return last
            .map(|(end, i)| {
                vec![Layer {
                    clip: i,
                    tick: clip_tick(&list[i], end, natural(&list[i])),
                    weight: 1.,
                }]
            })
            .unwrap_or_default();
    }
    let mut out = Vec::new();
    for (n, (_, i)) in on.iter().enumerate() {
        let c = &list[*i];
        let fin = num(c, "fade_in", 0.);
        let a = frames(c).map_or(0., |f| f[0]);
        // The first shown is whole; each on it fades in over it.
        let weight = if n == 0 || fin <= 0. {
            1.
        } else {
            ((frame - a) / fin).clamp(0., 1.)
        };
        // A layer wholly over the ones under it hides them.
        if weight >= 1. {
            out.clear();
        }
        out.push(Layer {
            clip: *i,
            tick: clip_tick(c, frame, natural(c)),
            weight,
        });
    }
    out
}

/// What an animation clip plays.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Motion {
    /// A number of a motion set (`obj/<name>.mset`).
    Set(String, u16),
    /// A cutscene motion of the game (`anm/us/<dir>/<actor>/<file>.anb`).
    Anb(String),
    /// An animation file of the mod (its clip by name; none: the first).
    Imported { file: String, clip: Option<String> },
}

/// The motion clip `c` of track `t` plays (a bare number is of the track's
/// own `set`).
pub fn motion_of(t: &Value, c: &Value) -> Option<Motion> {
    let own = t
        .get("set")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_owned();
    match c.get("animation")? {
        Value::Number(n) => Some(Motion::Set(own, u16::try_from(n.as_u64()?).ok()?)),
        Value::Object(o) => {
            if let Some(e) = o.get("event").and_then(Value::as_str) {
                Some(Motion::Anb(e.to_owned()))
            } else if let Some(f) = o.get("imported").and_then(Value::as_str) {
                Some(Motion::Imported {
                    file: f.to_owned(),
                    clip: o.get("clip").and_then(Value::as_str).map(str::to_owned),
                })
            } else {
                let set = o
                    .get("set")
                    .and_then(Value::as_str)
                    .map_or(own, str::to_owned);
                Some(Motion::Set(
                    set,
                    u16::try_from(o.get("number")?.as_u64()?).ok()?,
                ))
            }
        }
        _ => None,
    }
}

/// The camera the shots look through at `frame` (none: no shot covers it,
/// or it names none).
pub fn shot_at(v: &Value, frame: f32) -> Option<u64> {
    let shots = tracks(v).iter().find(|t| kind_of(t) == Some(Kind::Shots))?;
    clips(shots, "clips")
        .iter()
        .filter(|c| !is_off(c))
        .filter(|c| frames(c).is_some_and(|f| f[0] <= frame && frame < f[1]))
        .filter_map(|c| c.get("camera").and_then(Value::as_u64))
        .next_back()
        .or_else(|| {
            // Past the last shot's end, the last shot.
            clips(shots, "clips")
                .iter()
                .filter(|c| !is_off(c))
                .filter(|c| frames(c).is_some_and(|f| f[1] <= frame + 0.5))
                .max_by(|a, b| {
                    frames(a)
                        .map_or(0., |f| f[1])
                        .total_cmp(&frames(b).map_or(0., |f| f[1]))
                })
                .and_then(|c| c.get("camera").and_then(Value::as_u64))
        })
}

/// The screen at a frame: how dark (or white) its fade is and which
/// colour, whether the bars are down, the shake's strength and the speed,
/// and a cross-dissolve's held picture.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Screen {
    pub fade: f32,
    pub white: bool,
    pub bars: bool,
    pub shake: f32,
    pub speed: f32,
    /// A cross-dissolve (a `dissolve` clip): the frame whose camera the
    /// held picture looks through (the clip's first) and how much of it
    /// shows over the picture (1 at its start, 0 at its end). The held
    /// picture is the scene as it is now, through that frame's camera
    /// (Birth by Sleep's fade kind 4: the old shot dissolving into the
    /// next).
    pub dissolve: Option<(f32, f32)>,
}

/// The view the held picture of a cross-dissolve looks through at
/// `frame`, and how much of it shows: None when no dissolve is under way.
pub fn held_view(v: &Value, frame: f32) -> Option<(View, f32)> {
    let (at, amount) = screen_at(v, frame).dissolve?;
    if amount <= 0. {
        return None;
    }
    camera_at(v, at).map(|(_, view)| (view, amount))
}

/// The bars' height, as a share of the picture's.
pub const BARS: f32 = 0.11;

/// Where the game's own event subtitles stand, in the overlay's space (416
/// high, x 256 in the middle): each page centred on this line, at this
/// size, bars or no bars (`event::project::subtitle_scale_and_line` for a
/// scene that is no recap). A made scene's subtitles stand there too; more
/// than one at once stand one over the other, upward from it.
pub const SUBTITLE_LINE: f32 = 400.;
pub const SUBTITLE_SCALE: f32 = 0.8;

pub fn screen_at(v: &Value, frame: f32) -> Screen {
    let mut s = Screen {
        fade: 0.,
        white: false,
        bars: false,
        shake: 0.,
        speed: 1.,
        dissolve: None,
    };
    for t in tracks(v)
        .iter()
        .filter(|t| kind_of(t) == Some(Kind::Screen) && !is_off(t))
    {
        for c in clips(t, "clips").iter().filter(|c| !is_off(c)) {
            let Some([a, b]) = frames(c) else { continue };
            if frame < a || frame > b {
                continue;
            }
            // A fade with a `ramp` reaches its end that many frames in and
            // holds there to the clip's end (a game scene's fade out).
            let ramp = c
                .get("ramp")
                .and_then(Value::as_f64)
                .map_or(b - a, |r| r as f32);
            let p = ((frame - a) / ramp.max(1.)).clamp(0., 1.);
            match c.get("what").and_then(Value::as_str) {
                Some("fade") => {
                    let from = num(c, "from", 1.);
                    let to = num(c, "to", 0.);
                    let at = from + (to - from) * p;
                    if at > s.fade {
                        s.fade = at.clamp(0., 1.);
                        s.white = c.get("colour").and_then(Value::as_str) == Some("white");
                    }
                }
                Some("bars") => s.bars = true,
                Some("shake") => s.shake = s.shake.max(num(c, "strength", 8.) * (1. - p)),
                Some("speed") => s.speed = num(c, "speed", 0.5),
                Some("dissolve") if frame < b => s.dissolve = Some((a, 1. - p)),
                _ => {}
            }
        }
    }
    s
}

/// The subtitles shown at a frame: their speaker and text.
pub fn subtitles_at(v: &Value, frame: f32) -> Vec<(String, String)> {
    tracks(v)
        .iter()
        .filter(|t| kind_of(t) == Some(Kind::Subtitles) && !is_off(t))
        .flat_map(|t| clips(t, "clips").iter())
        .filter(|c| !is_off(c))
        .filter(|c| frames(c).is_some_and(|f| f[0] <= frame && frame < f[1]))
        .map(|c| {
            let s = |k: &str| c.get(k).and_then(Value::as_str).unwrap_or("").to_owned();
            (s("speaker"), s("text"))
        })
        .collect()
}

/// A subtitle's words as shown: "Speaker: text", or the text alone.
pub fn subtitle_line(speaker: &str, text: &str) -> String {
    if speaker.is_empty() {
        text.to_owned()
    } else {
        format!("{speaker}: {text}")
    }
}

/// Text in the game's message characters, as its subtitles draw it (the
/// end byte included), and the characters the game has not got (each shown
/// as a space).
pub fn game_text(text: &str) -> (Vec<u8>, Vec<char>) {
    let mut out = Vec::with_capacity(text.len() + 1);
    let mut missing = Vec::new();
    for c in text.chars() {
        let one = if c == '{' || c == '}' {
            None
        } else {
            data::message_write::encode_text(&c.to_string()).ok()
        };
        match one {
            Some(bytes) => out.extend(bytes.iter().take_while(|&&b| b != 0)),
            None => {
                if !missing.contains(&c) {
                    missing.push(c);
                }
                out.extend(
                    data::message_write::encode_text(" ")
                        .unwrap_or_default()
                        .iter()
                        .take_while(|&&b| b != 0),
                );
            }
        }
    }
    out.push(0);
    (out, missing)
}

/// The 2D face asked of an actor at a frame: the number of the face clip
/// covering it (the latest-starting wins).
pub fn face_at(t: &Value, frame: f32) -> Option<u16> {
    clips(t, "faces")
        .iter()
        .filter(|c| !is_off(c))
        .filter_map(|c| frames(c).map(|f| (f, c)))
        .filter(|(f, _)| f[0] <= frame && frame < f[1])
        .max_by(|a, b| a.0[0].total_cmp(&b.0[0]))
        .and_then(|(_, c)| c.get("number").and_then(Value::as_u64))
        .and_then(|n| u16::try_from(n).ok())
}

/// Every face asked of an actor at a frame, the earliest-starting clip's
/// first: what a `.glb` look's moving pictures are asked (each of its
/// pictures takes the latest number it answers to, so eyes and mouth can
/// be asked at once).
pub fn faces_at(t: &Value, frame: f32) -> Vec<u16> {
    let mut on: Vec<(f32, u16)> = clips(t, "faces")
        .iter()
        .filter(|c| !is_off(c))
        .filter_map(|c| {
            let f = frames(c)?;
            let n = u16::try_from(c.get("number")?.as_u64()?).ok()?;
            (f[0] <= frame && frame < f[1]).then_some((f[0], n))
        })
        .collect();
    on.sort_by(|a, b| a.0.total_cmp(&b.0));
    on.into_iter().map(|(_, n)| n).collect()
}

/// What texture node `play` of `set` shows at `frame` of track `t`: the
/// latest face clip covering the frame whose number the node answers to,
/// from that clip's start, else its idle animation from where the last of
/// its clips ended. Random record lengths are drawn from a seed (the track
/// and the clip), so a frame shows the same face however it is reached.
/// None: the texture's own pixels.
pub fn node_at(set: &InspectionTextures, play: usize, t: &Value, frame: f32) -> Option<u16> {
    let image = |s: Option<Shown>| match s {
        Some(Shown::Image(i)) => Some(i),
        _ => None,
    };
    let patch = &set.play.get(play)?.patch;
    let seed = id_of(t).wrapping_mul(0x9e37_79b9) ^ (play as u64) << 40;
    // The clips this node answers to.
    let mine: Vec<([f32; 2], usize)> = clips(t, "faces")
        .iter()
        .filter(|c| !is_off(c))
        .filter_map(|c| {
            let f = frames(c)?;
            let n = u16::try_from(c.get("number")?.as_u64()?).ok()?;
            Some((f, patch.animation_for(n)?))
        })
        .collect();
    let asked = mine
        .iter()
        .filter(|(f, _)| f[0] <= frame && frame < f[1])
        .max_by(|a, b| a.0[0].total_cmp(&b.0[0]));
    if let Some((f, anim)) = asked {
        return image(patch.shown_at_seeded(*anim, frame - f[0], seed ^ f[0] as u64));
    }
    let idle_from = mine
        .iter()
        .map(|(f, _)| f[1])
        .filter(|end| *end <= frame)
        .fold(0f32, f32::max);
    let idle = patch.default_animation?;
    image(patch.shown_at_seeded(
        idle,
        frame - idle_from,
        seed ^ (idle_from as u64).rotate_left(20),
    ))
}

// ---------------------------------------------------------------------------
// Sounds.

/// Where a sound's bytes come from.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Sound {
    /// An event voice (`voice/us/event/<world>/<name>.win32.scd`).
    Voice(String),
    /// Sound `n` of a bank (`se/<bank>.win32.scd`).
    Bank(String, u16),
    /// A music track (`bgm/music<n>.win32.scd`).
    Music(String),
    /// A file of the mod (its own `.wav` or `.ogg`).
    File(String),
}

/// An audio clip's sound.
pub fn sound_of(c: &Value) -> Option<Sound> {
    let s = c.get("source")?;
    if let Some(p) = s.get("voice").and_then(Value::as_str) {
        return Some(Sound::Voice(p.to_owned()));
    }
    if let Some(p) = s.get("bank").and_then(Value::as_str) {
        let n = s.get("number").and_then(Value::as_u64).unwrap_or(0);
        return Some(Sound::Bank(p.to_owned(), u16::try_from(n).ok()?));
    }
    if let Some(p) = s.get("music").and_then(Value::as_str) {
        return Some(Sound::Music(p.to_owned()));
    }
    Some(Sound::File(s.get("file")?.as_str()?.to_owned()))
}

/// An audio clip started at `frame` (inside it) at `pitch` (slow motion
/// slows it): where in itself it starts and, in seconds as heard, its
/// fades and how long it plays.
#[derive(Clone, Debug, PartialEq)]
pub struct SoundStart {
    pub offset: f32,
    pub gain: f32,
    pub pitch: f32,
    pub fade_in: f32,
    pub fade_out: f32,
    pub length: f32,
}

pub fn sound_start(c: &Value, frame: f32, pitch: f32) -> Option<SoundStart> {
    let [a, b] = frames(c)?;
    let into = (frame - a).max(0.);
    let from = num(c, "from", 0.);
    let fin = num(c, "fade_in", 0.);
    Some(SoundStart {
        offset: (from + into) / FPS,
        gain: num(c, "volume", 1.).clamp(0., 2.),
        pitch,
        fade_in: (fin - into).max(0.) / FPS / pitch,
        fade_out: num(c, "fade_out", 0.) / FPS / pitch,
        length: (b - a - into) / pitch / FPS,
    })
}

/// The speed sounds play at at `frame` (the Screen track's slow motion)
/// times `rate`.
pub fn pitch_at(v: &Value, frame: f32, rate: f32) -> f32 {
    (rate * screen_at(v, frame).speed).clamp(0.05, 4.)
}

// ---------------------------------------------------------------------------
// Places and the camera.

/// A 4x4 matrix, column-major.
pub type Matrix = [f32; 16];

pub const IDENTITY: Matrix = [
    1., 0., 0., 0., 0., 1., 0., 0., 0., 0., 1., 0., 0., 0., 0., 1.,
];

/// `a` times `b`.
pub fn mul(a: &Matrix, b: &Matrix) -> Matrix {
    let mut out = [0.; 16];
    for c in 0..4 {
        for r in 0..4 {
            out[c * 4 + r] = (0..4).map(|k| a[k * 4 + r] * b[c * 4 + k]).sum();
        }
    }
    out
}

/// The inverse of an affine matrix (its last row 0 0 0 1); identity when it
/// has none.
pub fn inverse(m: &Matrix) -> Matrix {
    let a = |c: usize, r: usize| m[c * 4 + r];
    let det = a(0, 0) * (a(1, 1) * a(2, 2) - a(2, 1) * a(1, 2))
        - a(1, 0) * (a(0, 1) * a(2, 2) - a(2, 1) * a(0, 2))
        + a(2, 0) * (a(0, 1) * a(1, 2) - a(1, 1) * a(0, 2));
    if det.abs() < 1e-12 {
        return IDENTITY;
    }
    let i = 1. / det;
    // The 3x3 inverse (rows r, columns c), then the translation.
    let mut out = IDENTITY;
    let cof = |r: usize, c: usize| {
        let rows: Vec<usize> = (0..3).filter(|&x| x != r).collect();
        let cols: Vec<usize> = (0..3).filter(|&x| x != c).collect();
        let d =
            a(cols[0], rows[0]) * a(cols[1], rows[1]) - a(cols[1], rows[0]) * a(cols[0], rows[1]);
        if (r + c).is_multiple_of(2) { d } else { -d }
    };
    for r in 0..3 {
        for c in 0..3 {
            // inverse[r][c] = cofactor[c][r] / det
            out[c * 4 + r] = cof(c, r) * i;
        }
    }
    let t = [m[12], m[13], m[14]];
    for r in 0..3 {
        out[12 + r] = -(0..3).map(|c| out[c * 4 + r] * t[c]).sum::<f32>();
    }
    out
}

/// A point through a matrix.
pub fn point(m: &Matrix, p: [f32; 3]) -> [f32; 3] {
    std::array::from_fn(|r| m[r] * p[0] + m[4 + r] * p[1] + m[8 + r] * p[2] + m[12 + r])
}

/// The matrix of a scale, a rotation (a unit quaternion x, y, z, w) and a
/// place.
pub fn compose(s: [f32; 3], q: [f32; 4], t: [f32; 3]) -> Matrix {
    let [x, y, z, w] = q;
    let (x2, y2, z2) = (x + x, y + y, z + z);
    let (xx, xy, xz) = (x * x2, x * y2, x * z2);
    let (yy, yz, zz) = (y * y2, y * z2, z * z2);
    let (wx, wy, wz) = (w * x2, w * y2, w * z2);
    [
        (1. - (yy + zz)) * s[0],
        (xy + wz) * s[0],
        (xz - wy) * s[0],
        0.,
        (xy - wz) * s[1],
        (1. - (xx + zz)) * s[1],
        (yz + wx) * s[1],
        0.,
        (xz + wy) * s[2],
        (yz - wx) * s[2],
        (1. - (xx + yy)) * s[2],
        0.,
        t[0],
        t[1],
        t[2],
        1.,
    ]
}

/// A matrix taken apart: its scale, rotation (x, y, z, w) and place.
pub fn decompose(m: &Matrix) -> ([f32; 3], [f32; 4], [f32; 3]) {
    let col = |c: usize| [m[c * 4], m[c * 4 + 1], m[c * 4 + 2]];
    let len = |v: [f32; 3]| (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    let (cx, cy, cz) = (col(0), col(1), col(2));
    let det = cx[0] * (cy[1] * cz[2] - cz[1] * cy[2]) - cy[0] * (cx[1] * cz[2] - cz[1] * cx[2])
        + cz[0] * (cx[1] * cy[2] - cy[1] * cx[2]);
    let s = [len(cx) * det.signum(), len(cy), len(cz)];
    let unit = |v: [f32; 3], k: f32| {
        if k.abs() < 1e-12 {
            [0.; 3]
        } else {
            v.map(|x| x / k)
        }
    };
    let (a, b, c) = (unit(cx, s[0]), unit(cy, s[1]), unit(cz, s[2]));
    // The rotation matrix's columns a, b, c to a quaternion.
    let trace = a[0] + b[1] + c[2];
    let q = if trace > 0. {
        let k = (trace + 1.).sqrt() * 2.;
        [
            (b[2] - c[1]) / k,
            (c[0] - a[2]) / k,
            (a[1] - b[0]) / k,
            0.25 * k,
        ]
    } else if a[0] > b[1] && a[0] > c[2] {
        let k = (1. + a[0] - b[1] - c[2]).sqrt() * 2.;
        [
            0.25 * k,
            (b[0] + a[1]) / k,
            (c[0] + a[2]) / k,
            (b[2] - c[1]) / k,
        ]
    } else if b[1] > c[2] {
        let k = (1. + b[1] - a[0] - c[2]).sqrt() * 2.;
        [
            (b[0] + a[1]) / k,
            0.25 * k,
            (c[1] + b[2]) / k,
            (c[0] - a[2]) / k,
        ]
    } else {
        let k = (1. + c[2] - a[0] - b[1]).sqrt() * 2.;
        [
            (c[0] + a[2]) / k,
            (c[1] + b[2]) / k,
            0.25 * k,
            (a[1] - b[0]) / k,
        ]
    };
    (s, normalise(q), [m[12], m[13], m[14]])
}

fn normalise(q: [f32; 4]) -> [f32; 4] {
    let l = q.iter().map(|x| x * x).sum::<f32>().sqrt();
    if l < 1e-12 {
        [0., 0., 0., 1.]
    } else {
        q.map(|x| x / l)
    }
}

/// The turn `w` of the way from `a` to `b`, the short way.
pub fn slerp(a: [f32; 4], b: [f32; 4], w: f32) -> [f32; 4] {
    let mut dot: f32 = (0..4).map(|i| a[i] * b[i]).sum();
    let b = if dot < 0. {
        dot = -dot;
        b.map(|x| -x)
    } else {
        b
    };
    if dot > 0.9995 {
        return normalise(std::array::from_fn(|i| a[i] + (b[i] - a[i]) * w));
    }
    let theta = dot.clamp(-1., 1.).acos();
    let (sa, sb) = (
        ((1. - w) * theta).sin() / theta.sin(),
        (w * theta).sin() / theta.sin(),
    );
    std::array::from_fn(|i| a[i] * sa + b[i] * sb)
}

/// The rotation of Euler angles Y, X, Z in degrees (turned about y, then x,
/// then z), as a quaternion.
pub fn euler_yxz(degrees: [f32; 3]) -> [f32; 4] {
    let half = |d: f32| (d.to_radians() / 2.).sin_cos();
    let (sy, cy) = half(degrees[1]);
    let (sx, cx) = half(degrees[0]);
    let (sz, cz) = half(degrees[2]);
    let qmul = |a: [f32; 4], b: [f32; 4]| {
        [
            a[3] * b[0] + a[0] * b[3] + a[1] * b[2] - a[2] * b[1],
            a[3] * b[1] - a[0] * b[2] + a[1] * b[3] + a[2] * b[0],
            a[3] * b[2] + a[0] * b[1] - a[1] * b[0] + a[2] * b[3],
            a[3] * b[3] - a[0] * b[0] - a[1] * b[1] - a[2] * b[2],
        ]
    };
    qmul(qmul([0., sy, 0., cy], [sx, 0., 0., cx]), [0., 0., sz, cz])
}

/// A track's own place from its channels at `frame`: position, rotation
/// (Euler Y, X, Z in degrees) and scale.
pub fn local(t: &Value, frame: f32) -> Matrix {
    let p = sample(t, "position", frame);
    let r = sample(t, "rotation", frame);
    let s = sample(t, "scale", frame);
    compose(
        [s[0].max(0.001), s[1].max(0.001), s[2].max(0.001)],
        euler_yxz([r[0], r[1], r[2]]),
        [p[0], p[1], p[2]],
    )
}

/// What a track is attached to: the actor's id and the bone's number.
pub fn attach_of(t: &Value) -> Option<(u64, usize)> {
    let a = t.get("attach")?;
    let to = a.get("to")?.as_u64()?;
    let bone = a.get("bone").and_then(Value::as_u64).unwrap_or(0) as usize;
    Some((to, bone))
}

/// Each placed object's world matrix (an attached object's in its bone)
/// and each posed actor's bones in model space.
#[derive(Clone, Debug, Default)]
pub struct Places {
    pub world: HashMap<u64, Matrix>,
    pub bones: HashMap<u64, Vec<Matrix>>,
}

/// The world matrix of the place an attached track's own channels are
/// offsets in (its actor's world times the bone); none: not attached, or
/// its actor is not placed yet.
pub fn parent_of(t: &Value, p: &Places) -> Option<Matrix> {
    let (to, bone) = attach_of(t)?;
    let world = p.world.get(&to)?;
    let b = p
        .bones
        .get(&to)
        .and_then(|b| b.get(bone))
        .copied()
        .unwrap_or(IDENTITY);
    Some(mul(world, &b))
}

/// Where a track's object is in the world at `frame`: its channels, in its
/// actor's bone when it is attached.
pub fn world_at(t: &Value, frame: f32, p: &Places) -> Matrix {
    let own = local(t, frame);
    match parent_of(t, p) {
        Some(parent) => mul(&parent, &own),
        None => own,
    }
}

/// The places of the posed actors and props (`posed`: each one's id and
/// bones) at `frame`, and the matrix each one's model is drawn at: a held
/// prop by its own root joint (its first bone taken back out), as a weapon
/// is held. An attachment to an attached one is followed a few deep; a
/// loop of them stands by its own channels.
pub fn worlds(
    v: &Value,
    frame: f32,
    posed: &[(u64, Vec<Matrix>)],
) -> (Places, HashMap<u64, Matrix>) {
    let mut p = Places::default();
    for (id, bones) in posed {
        p.bones.insert(*id, bones.clone());
    }
    let mut drawn = HashMap::new();
    let ready = |id: u64| posed.iter().any(|(i, _)| *i == id);
    let mut left: Vec<&(u64, Vec<Matrix>)> = posed.iter().collect();
    for _ in 0..6 {
        left.retain(|(id, bones)| {
            let Some(t) = track(v, *id) else {
                return false;
            };
            let waits = attach_of(t)
                .is_some_and(|(to, _)| to != *id && !p.world.contains_key(&to) && ready(to));
            if waits {
                return true;
            }
            let world = world_at(t, frame, &p);
            let fix = if parent_of(t, &p).is_some() {
                bones.first().map_or(IDENTITY, inverse)
            } else {
                IDENTITY
            };
            p.world.insert(*id, world);
            drawn.insert(*id, mul(&world, &fix));
            false
        });
    }
    for (id, _) in left {
        if let Some(t) = track(v, *id) {
            let own = local(t, frame);
            p.world.insert(*id, own);
            drawn.insert(*id, own);
        }
    }
    (p, drawn)
}

/// A camera as placed at a frame: where it is, what it looks at, which way
/// is up and its vertical field of view in degrees.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct View {
    pub eye: [f32; 3],
    pub target: [f32; 3],
    pub up: [f32; 3],
    pub fov: f32,
}

fn sub(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn cross(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn unit_or(v: [f32; 3], or: [f32; 3]) -> [f32; 3] {
    let l = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    if l.is_finite() && l > 1e-6 {
        v.map(|x| x / l)
    } else {
        or
    }
}

/// A camera track's view at `frame`, shaken by `shake` (game units).
pub fn view(t: &Value, frame: f32, shake: f32) -> View {
    let p = sample(t, "position", frame);
    let g = sample(t, "target", frame);
    let roll = sample(t, "roll", frame)[0].to_radians();
    let fov = sample(t, "fov", frame)[0].clamp(5., 120.);
    let mut eye = [p[0], p[1], p[2]];
    let mut target = [g[0], g[1], g[2]];
    let fwd = unit_or(sub(target, eye), [0., 0., -1.]);
    // Up turned about the view by the roll (Rodrigues).
    let y = [0., 1., 0.];
    let (s, c) = roll.sin_cos();
    let kv = cross(fwd, y);
    let kd = fwd[1];
    let up: [f32; 3] = std::array::from_fn(|i| y[i] * c + kv[i] * s + fwd[i] * kd * (1. - c));
    if shake > 0. {
        let side = unit_or(cross(fwd, up), [1., 0., 0.]);
        let (a, b) = (
            (frame * 1.7).sin() * shake,
            (frame * 2.3).cos() * shake * 0.6,
        );
        for i in 0..3 {
            let by = side[i] * a + up[i] * b;
            eye[i] += by;
            target[i] += by;
        }
    }
    View {
        eye,
        target,
        up,
        fov,
    }
}

/// The camera seen through at `frame`: the shot's camera, the first camera
/// when no shot names one; its id and view, shaken by the screen's shake.
pub fn camera_at(v: &Value, frame: f32) -> Option<(u64, View)> {
    let id = shot_at(v, frame)
        .filter(|id| track(v, *id).is_some_and(|t| kind_of(t) == Some(Kind::Camera)))
        .or_else(|| {
            tracks(v)
                .iter()
                .find(|t| kind_of(t) == Some(Kind::Camera))
                .map(id_of)
        })?;
    let t = track(v, id)?;
    Some((id, view(t, frame, screen_at(v, frame).shake)))
}

// ---------------------------------------------------------------------------
// Poses.

/// A pose: each vertex and each bone's matrix (model space).
#[derive(Clone, Debug, PartialEq)]
pub struct Pose {
    pub verts: Vec<[f32; 3]>,
    pub bones: Vec<Matrix>,
}

/// The pose of `m` at tick `tick` (60 a second) of `motion`, whose first
/// tick is `start` and whose length is `length` ticks; its travel (the
/// root's move along the ground) taken out unless `travel`.
pub fn posed(
    m: &InspectionModel,
    motion: &InterpolatedMotion,
    start: f32,
    length: f32,
    tick: f32,
    travel: bool,
) -> Option<Pose> {
    let (pose, ev) = m
        .skinning
        .sample_evaluated(motion, start + tick.clamp(0., length))
        .ok()?;
    let root = if travel {
        [0.; 3]
    } else {
        [ev.root_translation[0], 0., ev.root_translation[2]]
    };
    Some(Pose {
        verts: pose
            .position_bits
            .iter()
            .map(|p| {
                let p = p.map(f32::from_bits);
                [p[0] - root[0], p[1] - root[1], p[2] - root[2]]
            })
            .collect(),
        bones: pose
            .matrix_bits
            .iter()
            .map(|b| {
                let mut b = b.map(f32::from_bits);
                for (i, r) in root.iter().enumerate() {
                    b[12 + i] -= r;
                }
                b
            })
            .collect(),
    })
}

/// The pose of `m` from bone matrices laid on its skeleton (an imported
/// animation's frame).
pub fn posed_with(m: &InspectionModel, bones: &[[[f32; 4]; 4]]) -> Option<Pose> {
    let verts = m.skinning.positions_with(bones).ok()?;
    Some(Pose {
        verts,
        bones: bones
            .iter()
            .map(|b| std::array::from_fn(|i| b[i / 4][i % 4]))
            .collect(),
    })
}

/// The model's bind pose.
pub fn rest(m: &InspectionModel) -> Pose {
    let Some(p) = m.poses.first() else {
        return Pose {
            verts: Vec::new(),
            bones: Vec::new(),
        };
    };
    Pose {
        verts: p
            .position_bits
            .iter()
            .map(|p| p.map(f32::from_bits))
            .collect(),
        bones: p
            .matrix_bits
            .iter()
            .map(|b| b.map(f32::from_bits))
            .collect(),
    }
}

/// Pose `b` laid over `a` by `w` (vertices mixed; bones mixed in place,
/// turn and size).
pub fn mix(a: Pose, b: Pose, w: f32) -> Pose {
    if w >= 1. || a.verts.len() != b.verts.len() {
        return b;
    }
    let lerp3 = |x: [f32; 3], y: [f32; 3]| std::array::from_fn(|i| x[i] + (y[i] - x[i]) * w);
    let verts = a
        .verts
        .iter()
        .zip(&b.verts)
        .map(|(x, y)| lerp3(*x, *y))
        .collect();
    let bones = if a.bones.len() == b.bones.len() {
        a.bones
            .iter()
            .zip(&b.bones)
            .map(|(x, y)| {
                let (sa, ra, ta) = decompose(x);
                let (sb, rb, tb) = decompose(y);
                compose(lerp3(sa, sb), slerp(ra, rb, w), lerp3(ta, tb))
            })
            .collect()
    } else {
        b.bones
    };
    Pose { verts, bones }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: &[f32], b: &[f32]) -> bool {
        a.len() == b.len() && a.iter().zip(b).all(|(x, y)| (x - y).abs() < 1e-3)
    }

    /// Every ease starts at 0 and ends at 1; the curves go the way their
    /// names say; a rotation goes the short way unless it is told long; a
    /// smooth run passes through its keys.
    #[test]
    fn eases_and_turns() {
        for (e, _, _) in EASES {
            assert!(eased(e, 0.).abs() < 1e-4, "{e:?} at 0");
            assert!((eased(e, 1.) - 1.).abs() < 1e-4, "{e:?} at 1");
        }
        assert!(eased(Ease::In, 0.5) < 0.5 && eased(Ease::Out, 0.5) > 0.5);
        assert!((eased(Ease::InOut, 0.5) - 0.5).abs() < 1e-4);
        assert_eq!(eased(Ease::Hold, 0.99), 0.);
        assert!((0..100).any(|i| eased(Ease::Back, i as f32 / 100.) > 1.));
        assert!((0..100).any(|i| eased(Ease::Elastic, i as f32 / 100.) > 1.));
        let k = |frame: f32, y: f32, long: bool| Key {
            frame,
            value: vec![0., y, 0.],
            ease: Ease::Linear,
            long,
            tangents: None,
        };
        let turn = [k(0., 350., false), k(10., 10., false)];
        let mid = sample_keys(&turn, 5., true).unwrap()[1];
        assert!((mid - 360.).abs() < 1e-3, "{mid}");
        let long = [k(0., 350., true), k(10., 10., false)];
        assert!((sample_keys(&long, 5., true).unwrap()[1] - 180.).abs() < 1e-3);
        let mut smooth = [k(0., 0., false), k(10., 10., false), k(20., 0., false)];
        for key in &mut smooth {
            key.ease = Ease::Smooth;
        }
        assert!((sample_keys(&smooth, 10., false).unwrap()[1] - 10.).abs() < 1e-4);
        assert!(sample_keys(&smooth, 5., false).unwrap()[1] > 5.);
        // The game's curve: through its keys, a line without tangents, and
        // bent by them (a value a second; the keys are a second apart).
        let mut curve = [k(0., 0., false), k(60., 10., false)];
        curve[0].ease = Ease::Curve;
        assert!((sample_keys(&curve, 30., false).unwrap()[1] - 5.).abs() < 1e-4);
        curve[0].tangents = Some([vec![0.; 3], vec![0., 40., 0.]]);
        curve[1].tangents = Some([vec![0.; 3], vec![0.; 3]]);
        assert!(sample_keys(&curve, 30., false).unwrap()[1] > 5.);
        assert!((sample_keys(&curve, 60., false).unwrap()[1] - 10.).abs() < 1e-4);
    }

    /// Animation clips: the later one fades in over the earlier, a looping
    /// one wraps, the last pose holds after the clips; shots, screen,
    /// subtitles and faces read at a frame; an old plan opens as a scene.
    #[test]
    fn a_scene_at_a_frame() {
        let mut t = json!({ "id": 3, "kind": "actor", "name": "Sora", "keys": {}, "clips": [
            { "animation": 0, "frames": [0, 100], "loop": true },
            { "animation": 1, "frames": [90, 150], "from": 4, "fade_in": 10 }],
            "faces": [{ "frames": [10, 20], "number": 4 }] });
        let n = |_: &Value| Some(40.);
        assert_eq!(
            layers(&t, 50., n),
            vec![Layer {
                clip: 0,
                tick: 10.,
                weight: 1.
            }]
        );
        let l = layers(&t, 95., n);
        assert_eq!((l[1].clip, l[1].tick, l[1].weight), (1, 9., 0.5));
        assert_eq!(layers(&t, 120., n).len(), 1);
        assert_eq!(layers(&t, 200., n)[0].tick, 40.);
        assert_eq!(face_at(&t, 15.), Some(4));
        assert_eq!(face_at(&t, 25.), None);
        t["set"] = json!("obj/P_EX100.mset");
        assert_eq!(
            motion_of(&t, &clips(&t, "clips")[1]),
            Some(Motion::Set("obj/P_EX100.mset".into(), 1))
        );

        let mut v = upgrade(&json!({ "name": "Meeting", "where": "Twilight Town" }));
        assert_eq!(v["where"], "Twilight Town");
        assert_eq!(shot_at(&v, 10.), Some(1));
        assert_eq!(camera_at(&v, 10.).map(|c| c.0), Some(1));
        v["tracks"][4]["clips"] = json!([
            { "what": "fade", "frames": [0, 30], "from": 1, "to": 0 },
            { "what": "bars", "frames": [0, 600] }]);
        let at = screen_at(&v, 15.);
        assert!((at.fade - 0.5).abs() < 1e-4 && at.bars && !at.white);
        v["tracks"][3]["clips"] = json!([
            { "frames": [30, 150], "text": "Where are we?", "speaker": "Sora" }]);
        assert_eq!(
            subtitles_at(&v, 40.),
            vec![("Sora".into(), "Where are we?".into())]
        );
        assert!(subtitles_at(&v, 150.).is_empty());
        assert_eq!(subtitle_line("Sora", "Hi"), "Sora: Hi");
        // A sound started inside itself, slowed to half.
        let c = json!({ "frames": [30, 150], "source": { "voice": "v.scd" },
            "from": 6, "fade_in": 12, "volume": 0.5 });
        assert_eq!(sound_of(&c), Some(Sound::Voice("v.scd".into())));
        let s = sound_start(&c, 36., 0.5).unwrap();
        assert!(close(
            &[s.offset, s.gain, s.fade_in, s.length],
            &[0.2, 0.5, 0.2, 3.8]
        ));
        // Where it plays.
        v["plays"] = json!({ "enter": { "world": "tt", "area": 4 },
            "replace": "tt:19:613" });
        v["stage"] = json!({ "map": { "world": "TT", "area": 4 } });
        let p = plays(&v);
        assert_eq!(
            p.enter.as_ref().map(|e| (e.room.area, e.once)),
            Some((4, true))
        );
        assert_eq!(p.replace.as_deref(), Some("tt:19:613"));
        assert_eq!(
            stage_map(&v).map(|r| r.map_path()),
            Some("map/tt04.map".into())
        );
        assert_eq!(
            event_parts("tt:19:613"),
            Some(("tt".into(), 19, "613".into()))
        );
        assert_eq!(event_parts("xx:19:613"), None);
    }

    /// Matrices: a place, a turn and a size come apart as they went in; an
    /// attached prop follows its actor's bone; the camera looks at its
    /// target with its roll.
    #[test]
    fn places_and_the_camera() {
        let q = euler_yxz([10., 90., 0.]);
        let m = compose([2., 2., 2.], q, [1., 2., 3.]);
        let (s, q2, t) = decompose(&m);
        assert!(close(&s, &[2., 2., 2.]) && close(&t, &[1., 2., 3.]));
        assert!((0..4).map(|i| q[i] * q2[i]).sum::<f32>().abs() > 0.999);
        let back = mul(&inverse(&m), &m);
        assert!(close(&back, &IDENTITY), "{back:?}");
        // Turned 90 about y, +z goes to +x.
        let turn = compose([1.; 3], euler_yxz([0., 90., 0.]), [0.; 3]);
        assert!(close(&point(&turn, [0., 0., 1.]), &[1., 0., 0.]));
        let v = json!({ "tracks": [
            { "id": 1, "kind": "actor", "keys": { "position": [{ "frame": 0, "value": [100, 0, 0] }] } },
            { "id": 2, "kind": "prop", "attach": { "to": 1, "bone": 1 },
              "keys": { "position": [{ "frame": 0, "value": [0, 10, 0] }] } },
            { "id": 3, "kind": "camera", "keys": {
                "position": [{ "frame": 0, "value": [0, 0, 100] }],
                "target": [{ "frame": 0, "value": [0, 0, 0] }],
                "roll": [{ "frame": 0, "value": 90 }] } }] });
        let bone = compose([1.; 3], [0., 0., 0., 1.], [0., 50., 5.]);
        let posed = vec![(1, vec![IDENTITY, bone]), (2, vec![IDENTITY])];
        let (places, drawn) = worlds(&v, 0., &posed);
        let at = point(&places.world[&2], [0.; 3]);
        assert!(close(&at, &[100., 60., 5.]), "{at:?}");
        assert!(close(&point(&drawn[&1], [0.; 3]), &[100., 0., 0.]));
        let (id, view) = camera_at(&v, 0.).unwrap();
        assert_eq!(id, 3);
        // Looking down -z, rolled a quarter turn about the view: up is +x.
        assert!(close(&view.up, &[1., 0., 0.]), "{:?}", view.up);
        assert_eq!(view.fov, 40.);
    }
}

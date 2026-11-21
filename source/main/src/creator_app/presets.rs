//! Ready-made things for the Ability Builder's Presets tab
//! (docs/creator-kit.md, "Ability Builder"): whole moves to start from
//! (an animation of Sora's with its hits, effects, sounds, pushes, states
//! and camera, laid over the open move) and pieces (a few clips that
//! belong together, added at the playhead). Each is made of the same
//! recipe entries a person would add by hand, so everything in one can be
//! changed afterwards; the animations are Sora's own by their numbers, the
//! effects the spells' files, the sound the Keyblade's own whoosh.
//! [rewrite design: starting points, not the game's own moves]
use super::builder::{KEYBLADE_BANK, Track};
use serde_json::{Value, json};

/// A ready-made move: its name, a line about it, whether it is for the
/// air, and the recipe keys it lays over the open move.
pub struct Move {
    pub name: &'static str,
    pub line: &'static str,
    pub air: bool,
    pub value: Value,
}

/// A ready-made piece: its name, a line about it, the kind whose colour
/// it shows in, and its clips (their frames from 0).
pub struct Piece {
    pub name: &'static str,
    pub line: &'static str,
    pub track: Track,
    pub clips: Vec<(Track, Value)>,
}

/// The Keyblade's whoosh over `frames`.
fn whoosh(frames: [i64; 2]) -> Value {
    json!({ "file": KEYBLADE_BANK, "bank": 500, "sound": 53, "frames": frames })
}

/// A hit with the Keyblade itself.
fn blade(frames: [i64; 2], power: i64) -> Value {
    json!({ "frames": frames, "like": "ground-5", "power": power })
}

/// A hit with a shape of its own at the caster.
fn shaped(frames: [i64; 2], power: i64, offset: [i64; 3], radius: i64, height: i64) -> Value {
    json!({ "frames": frames, "like": "ground-5", "power": power,
        "shape": { "at": "caster", "offset": offset, "radius": radius, "height": height } })
}

fn effect(file: &str, frames: [i64; 2], at: &str) -> Value {
    json!({ "file": file, "frames": frames, "at": at })
}

fn push(frames: [i64; 2], by: [i64; 3]) -> Value {
    json!({ "frames": frames, "push": by })
}

fn state(kind: &str, frames: [i64; 2]) -> Value {
    json!({ "kind": kind, "frames": frames })
}

fn shake(frames: [i64; 2], strength: i64) -> Value {
    json!({ "kind": "shake", "strength": strength, "frames": frames })
}

const FIRE: &str = "magic/FIRE_1.mag";
const ICE: &str = "magic/BLIZZARD_1.mag";
const THUNDER: &str = "magic/THUNDER_1.mag";

pub fn moves() -> Vec<Move> {
    let ground = |name, line, value| Move {
        name,
        line,
        air: false,
        value,
    };
    let air = |name, line, value| Move {
        name,
        line,
        air: true,
        value,
    };
    vec![
        ground(
            "Quick slash",
            "A fast swing that chains into the next",
            json!({ "animation": 151, "hits": [blade([15, 23], 120)], "sounds": [whoosh([12, 40])],
                "rules": [state("next_press", [24, 40])] }),
        ),
        ground(
            "Heavy slash",
            "A slow, strong swing with a step in and a shake",
            json!({ "animation": 153, "hits": [blade([20, 32], 260)], "sounds": [whoosh([16, 50])],
                "movement": [push([8, 20], [0, 0, 80])], "camera": [shake([22, 34], 10)] }),
        ),
        ground(
            "Rising uppercut",
            "Lifts off the ground as it hits",
            json!({ "animation": 161, "hits": [blade([14, 26], 200)], "sounds": [whoosh([12, 44])],
                "movement": [push([10, 22], [0, 110, 30])] }),
        ),
        ground(
            "Spin sweep",
            "Hits everything around Sora",
            json!({ "animation": 170, "hits": [shaped([12, 30], 150, [0, 60, 0], 180, 70)],
                "sounds": [whoosh([10, 44])] }),
        ),
        ground(
            "Dash strike",
            "Rushes forward, safe at the start",
            json!({ "animation": 164, "hits": [blade([10, 22], 180)], "sounds": [whoosh([6, 36])],
                "movement": [push([0, 14], [0, 0, 320])], "rules": [state("invincible", [0, 12])] }),
        ),
        ground(
            "Fire burst",
            "A blast of fire all round, with a shake",
            json!({ "animation": 166, "hits": [shaped([30, 46], 300, [0, 60, 0], 200, 120)],
                "effects": [effect(FIRE, [28, 70], "caster")], "sounds": [whoosh([24, 60])],
                "camera": [shake([30, 44], 14)] }),
        ),
        ground(
            "Ice shot",
            "Sends a shard of ice ahead that turns toward the target",
            json!({ "animation": 151, "hits": [{ "frames": [16, 50], "like": "ground-5", "power": 160,
                    "shape": { "at": "hand", "offset": [0, 0, 0], "radius": 40, "height": 40,
                        "travel": { "speed": 14, "direction": [0, 0, 1], "homing": 0.05 } } }],
                "effects": [effect(ICE, [16, 50], "hit 1")], "sounds": [whoosh([12, 40])] }),
        ),
        ground(
            "Thunder slam",
            "Leaps and brings lightning down in front",
            json!({ "animation": 167, "hits": [shaped([26, 40], 320, [0, 120, 60], 70, 180)],
                "effects": [effect(THUNDER, [24, 60], "caster")], "sounds": [whoosh([20, 50])],
                "movement": [push([0, 14], [0, 160, 60])], "camera": [shake([26, 40], 16)] }),
        ),
        ground(
            "Counter",
            "Safe for a moment, then a strong answer",
            json!({ "animation": 171, "hits": [blade([10, 22], 220)], "sounds": [whoosh([8, 36])],
                "rules": [state("invincible", [0, 16])] }),
        ),
        air(
            "Air slash",
            "A plain swing in the air",
            json!({ "animation": 181, "hits": [{ "frames": [12, 23], "like": "air-2", "power": 120 }],
                "sounds": [whoosh([10, 36])] }),
        ),
        air(
            "Air spin",
            "Spins through everything around Sora",
            json!({ "animation": 192, "hits": [{ "frames": [12, 36], "like": "air-2", "power": 150,
                    "shape": { "at": "caster", "offset": [0, 60, 0], "radius": 170, "height": 90 } }],
                "sounds": [whoosh([10, 50])] }),
        ),
        air(
            "Diving strike",
            "Drops forward and down onto the target",
            json!({ "animation": 196, "hits": [{ "frames": [14, 34], "like": "air-2", "power": 220 }],
                "sounds": [whoosh([10, 44])], "movement": [push([6, 24], [0, -160, 180])],
                "camera": [shake([28, 38], 8)] }),
        ),
    ]
}

pub fn pieces() -> Vec<Piece> {
    let sphere = |power| shaped([0, 10], power, [0, 80, 90], 70, 70);
    vec![
        Piece {
            name: "Fire burst",
            line: "A hit in front, fire and a whoosh",
            track: Track::Effect,
            clips: vec![
                (Track::Hitbox, sphere(180)),
                (Track::Effect, effect(FIRE, [0, 40], "hand")),
                (Track::Sound, whoosh([0, 30])),
            ],
        },
        Piece {
            name: "Ice burst",
            line: "A hit in front and ice",
            track: Track::Effect,
            clips: vec![
                (Track::Hitbox, sphere(160)),
                (Track::Effect, effect(ICE, [0, 40], "hand")),
                (Track::Sound, whoosh([0, 30])),
            ],
        },
        Piece {
            name: "Thunder strike",
            line: "A tall hit, lightning and a shake",
            track: Track::Effect,
            clips: vec![
                (Track::Hitbox, shaped([4, 16], 220, [0, 120, 60], 60, 160)),
                (Track::Effect, effect(THUNDER, [0, 40], "caster")),
                (Track::Camera, shake([4, 16], 12)),
            ],
        },
        Piece {
            name: "Dash in",
            line: "A push forward that cannot be hurt",
            track: Track::Movement,
            clips: vec![
                (Track::Movement, push([0, 12], [0, 0, 220])),
                (Track::Rule, state("invincible", [0, 12])),
            ],
        },
        Piece {
            name: "Launcher",
            line: "A Keyblade hit as Sora hops up",
            track: Track::Hitbox,
            clips: vec![
                (Track::Hitbox, blade([0, 10], 160)),
                (Track::Movement, push([0, 12], [0, 120, 20])),
                (Track::Sound, whoosh([0, 26])),
            ],
        },
        Piece {
            name: "Heavy impact",
            line: "A strong Keyblade hit with a shake",
            track: Track::Hitbox,
            clips: vec![
                (Track::Hitbox, blade([0, 10], 260)),
                (Track::Camera, shake([0, 12], 14)),
                (Track::Sound, whoosh([0, 30])),
            ],
        },
        Piece {
            name: "Combo link",
            line: "A combo window, then a cancel window",
            track: Track::Rule,
            clips: vec![
                (Track::Rule, state("next_press", [0, 14])),
                (Track::Rule, state("can_act", [14, 26])),
            ],
        },
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every ready-made move reads as an attack recipe once it is laid over
    /// the starter, and every piece's clips are of the kinds they say, with
    /// frames from 0.
    #[test]
    fn presets_read_as_recipes() {
        for m in moves() {
            let mut recipe: Value =
                serde_json::from_str(&creator::recipe::starter_attack("Preset")).unwrap();
            for (key, value) in m.value.as_object().unwrap() {
                recipe[key] = value.clone();
            }
            let text = serde_json::to_vec(&recipe).unwrap();
            let read = creator::recipe::attack("m", "a", &text);
            assert!(
                read.is_ok(),
                "{}: {:?}",
                m.name,
                read.as_ref().err().map(|p| p.sentence())
            );
            assert!(!read.unwrap().hits.is_empty(), "{}", m.name);
        }
        for p in pieces() {
            assert!(!p.clips.is_empty(), "{}", p.name);
            let first = p
                .clips
                .iter()
                .filter_map(|(_, c)| c.get("frames")?.get(0)?.as_i64())
                .min();
            assert_eq!(first, Some(0), "{}", p.name);
            for (track, clip) in &p.clips {
                assert!(track.list().is_some() && clip.is_object(), "{}", p.name);
            }
        }
    }
}

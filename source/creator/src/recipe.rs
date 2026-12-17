//! Recipes: the plain files under a mod's `create` folder.
//!
//! An attack recipe, `create/attacks/<name>.json`:
//!
//! ```json
//! {
//!   "name": "Sky Breaker",
//!   "for": "sora",
//!   "animation": "guard-break",
//!   "like": "ground-5",
//!   "when": { "air": false, "finisher": false, "distance": [0, 300] },
//!   "hits": [ { "frames": [8, 20], "like": "ground-5", "power": 300 } ],
//!   "unlock": { "ability": "Sky Breaker", "help": "A rising swing.", "ap": 2 }
//! }
//! ```
//!
//! `animation` is the motion it plays a copy of, `like` the existing
//! attack whose conditions it starts from (and ahead of which it is
//! chosen), `when` what differs from those, and each of `hits` a window of
//! frames with the attack row it copies and what differs from that. Each
//! of the three is an attack's name (`data::creations::attack_names`) or a
//! number of the game's own.
//! `unlock` makes a new ability the attack needs; without it the attack is
//! always available. A recipe holds none of the new numbers;
//! `data::creations` picks them.
use data::creations::{
    AttackCreation, Hit, HitShape, MoveAnchor, MoveEffect, MovePush, MoveRule, MoveSound,
    MoveTimeline, OnHit, Pointer, Unlock,
};
use serde_json::{Map, Value};

pub mod cutscene;
pub mod game_cutscene;

/// Where a mod's recipes are, and the attacks among them.
pub const FOLDER: &str = "create";
pub const ATTACKS: &str = "create/attacks";

/// One thing wrong with a recipe, in words a person or a program can act
/// on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Problem {
    /// The field, as a path (`hits[0].frames`); empty for the whole file.
    pub field: String,
    pub problem: String,
    /// What would be right.
    pub expected: String,
}

impl Problem {
    pub fn new(field: &str, problem: &str, expected: &str) -> Self {
        Self {
            field: field.to_owned(),
            problem: problem.to_owned(),
            expected: expected.to_owned(),
        }
    }

    /// One sentence.
    pub fn sentence(&self) -> String {
        if self.field.is_empty() {
            format!("{} (expected {})", self.problem, self.expected)
        } else {
            format!(
                "\"{}\" {} (expected {})",
                self.field, self.problem, self.expected
            )
        }
    }

    pub fn json(&self) -> Value {
        serde_json::json!({"field": self.field, "problem": self.problem, "expected": self.expected})
    }
}

/// The game files of a character a recipe can be `for`.
pub struct Character {
    pub name: &'static str,
    pub battle_file: &'static str,
    pub body_set: &'static str,
    pub weapon_set: &'static str,
    pub record_set: usize,
    /// The file with the item table, and the member's number in the
    /// starting ability table.
    pub system_file: &'static str,
    pub member: u8,
}

/// The messages the attacks' and abilities' names are read from.
pub const NAMES_FILE: &str = "msg/us/sys.bar";

/// The languages the game's system messages come in (`msg/<code>/sys.bar`);
/// a new ability's name goes into each one the installed game has.
pub const LANGUAGES: [&str; 6] = ["us", "fr", "gr", "it", "sp", "jp"];

/// (Sora's attack set is pointer slot 1 of `ptya`, his object's own.)
pub const CHARACTERS: [Character; 1] = [Character {
    name: "sora",
    battle_file: "00battle.bin",
    body_set: "obj/P_EX100.mset",
    weapon_set: "obj/W_EX010.mset",
    record_set: 1,
    system_file: "03system.bin",
    member: 1,
}];

/// A piece of text the game can show: its own characters only.
fn text(
    map: &Map<String, Value>,
    at: &str,
    key: &str,
    longest: usize,
    needed: bool,
) -> Result<String, Problem> {
    let field = format!("{at}{key}");
    let expected = format!("text of 1 to {longest} characters");
    let value = match map.get(key) {
        None | Some(Value::Null) if !needed => return Ok(String::new()),
        None | Some(Value::Null) => return Err(Problem::new(&field, "is missing", &expected)),
        Some(value) => value
            .as_str()
            .map(str::trim)
            .ok_or_else(|| Problem::new(&field, "is not text", &expected))?,
    };
    if value.is_empty() && needed || value.chars().count() > longest {
        return Err(Problem::new(&field, "is empty or too long", &expected));
    }
    data::message_write::encode_text(value).map_err(|e| {
        Problem::new(
            &field,
            &format!("cannot be shown by the game: {e}"),
            "letters, digits and punctuation the game's font has",
        )
    })?;
    Ok(value.to_owned())
}

/// The `unlock` block: the new ability the attack needs.
fn unlock(
    map: &Map<String, Value>,
    mod_name: &str,
    character: &Character,
) -> Result<Option<Unlock>, Problem> {
    let block = match map.get("unlock") {
        None | Some(Value::Null) => return Ok(None),
        Some(Value::Object(block)) => block,
        Some(_) => {
            return Err(Problem::new(
                "unlock",
                "is not a { ... } block",
                "a block like { \"ability\": \"Sky Breaker\", \"help\": \"A rising swing.\", \"ap\": 2 }",
            ));
        }
    };
    Ok(Some(Unlock {
        owner: mod_name.to_owned(),
        ability: text(block, "unlock.", "ability", 24, true)?,
        help: text(block, "unlock.", "help", 120, false)?,
        ap: number(block, "unlock.", "ap", (0, 99), false)?.unwrap_or(1) as u8,
        system_file: character.system_file.to_owned(),
        message_files: LANGUAGES
            .iter()
            .map(|code| format!("msg/{code}/sys.bar"))
            .collect(),
        member: character.member,
    }))
}

fn number(
    map: &Map<String, Value>,
    at: &str,
    key: &str,
    (low, high): (i64, i64),
    needed: bool,
) -> Result<Option<i64>, Problem> {
    let field = format!("{at}{key}");
    let expected = format!("a whole number from {low} to {high}");
    match map.get(key) {
        None | Some(Value::Null) if needed => Err(Problem::new(&field, "is missing", &expected)),
        None | Some(Value::Null) => Ok(None),
        Some(value) => value
            .as_i64()
            .filter(|v| (low..=high).contains(v))
            .map(Some)
            .ok_or_else(|| Problem::new(&field, "is not a number in range", &expected)),
    }
}

/// A thing of the game: its number, or the name of one of the character's
/// attacks (`kh2create list attacks` prints both).
fn pointer(
    map: &Map<String, Value>,
    at: &str,
    key: &str,
    (low, high): (i64, i64),
) -> Result<Pointer, Problem> {
    let field = format!("{at}{key}");
    let expected = format!("a whole number from {low} to {high}, or an attack's name in quotes");
    match map.get(key) {
        None | Some(Value::Null) => Err(Problem::new(&field, "is missing", &expected)),
        Some(Value::String(name)) if !name.trim().is_empty() => {
            Ok(Pointer::Name(name.trim().to_owned()))
        }
        Some(value) => value
            .as_i64()
            .filter(|v| (low..=high).contains(v))
            .map(|v| Pointer::Number(v as u16))
            .ok_or_else(|| Problem::new(&field, "is not a number in range or a name", &expected)),
    }
}

fn flag(map: &Map<String, Value>, at: &str, key: &str) -> Result<Option<bool>, Problem> {
    match map.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::Bool(b)) => Ok(Some(*b)),
        Some(_) => Err(Problem::new(
            &format!("{at}{key}"),
            "is not true or false",
            "true or false",
        )),
    }
}

/// Two numbers written as a list: `[first, last]`.
fn pair(map: &Map<String, Value>, at: &str, key: &str) -> Result<Option<[f64; 2]>, Problem> {
    let bad = || {
        Problem::new(
            &format!("{at}{key}"),
            "is not two numbers with the smaller first",
            "a list like [0, 300]",
        )
    };
    match map.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::Array(items)) if items.len() == 2 => {
            match (items[0].as_f64(), items[1].as_f64()) {
                (Some(a), Some(b)) if a <= b => Ok(Some([a, b])),
                _ => Err(bad()),
            }
        }
        Some(_) => Err(bad()),
    }
}

/// An attack recipe's text as a creation. `mod_name` and `file` (the
/// recipe's file name without `.json`) name it in messages.
pub fn attack(mod_name: &str, file: &str, text: &[u8]) -> Result<AttackCreation, Problem> {
    let text = text.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(text);
    let value: Value = serde_json::from_slice(text).map_err(|e| {
        Problem::new(
            "",
            &format!("the file is not valid JSON: {e}"),
            "one { ... } block",
        )
    })?;
    let map = value
        .as_object()
        .ok_or_else(|| Problem::new("", "the file is not a { ... } block", "one { ... } block"))?;
    let name = map
        .get("name")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|n| !n.is_empty())
        .unwrap_or(file);
    let who = map.get("for").and_then(Value::as_str).unwrap_or("sora");
    let known: Vec<&str> = CHARACTERS.iter().map(|c| c.name).collect();
    let character = CHARACTERS
        .iter()
        .find(|c| c.name.eq_ignore_ascii_case(who))
        .ok_or_else(|| {
            Problem::new(
                "for",
                &format!("names \"{who}\", which the kit does not know"),
                &format!("one of: {}", known.join(", ")),
            )
        })?;
    let empty = Map::new();
    let when = match map.get("when") {
        None | Some(Value::Null) => &empty,
        Some(Value::Object(when)) => when,
        Some(_) => {
            return Err(Problem::new(
                "when",
                "is not a { ... } block",
                "a { ... } block",
            ));
        }
    };
    let hits = hit_list(map, false)?;
    // An animation of another body with the character's skeleton (a Drive
    // form's): `{ "set": "obj/P_EX100_BTLF.mset", "number": 12 }`.
    let (animation, animation_set) = match map.get("animation") {
        Some(Value::Object(from)) => {
            let set = from
                .get("set")
                .and_then(Value::as_str)
                .filter(|s| {
                    s.starts_with("obj/")
                        && s.ends_with(".mset")
                        && s.len() < 64
                        && !s.contains("..")
                })
                .ok_or_else(|| {
                    Problem::new(
                        "animation.set",
                        "is not one of the game's motion sets",
                        "a path like \"obj/P_EX100_BTLF.mset\"",
                    )
                })?;
            (
                pointer(from, "animation.", "number", (0, 3999))?,
                Some(set.to_owned()),
            )
        }
        _ => (pointer(map, "", "animation", (0, 3999))?, None),
    };
    if animation_set.is_some() && matches!(animation, Pointer::Name(_)) {
        return Err(Problem::new(
            "animation.number",
            "is a name",
            "the motion's number in that set",
        ));
    }
    let sequence = sequence(map)?;
    Ok(AttackCreation {
        name: format!("{mod_name}: {name}"),
        battle_file: character.battle_file.to_owned(),
        body_set: character.body_set.to_owned(),
        weapon_set: character.weapon_set.to_owned(),
        record_set: character.record_set,
        system_file: character.system_file.to_owned(),
        names_file: NAMES_FILE.to_owned(),
        animation,
        animation_set,
        layers: layers(map)?,
        like_record: pointer(map, "", "like", (0, 255))?,
        air: flag(when, "when.", "air")?,
        // Finisher steps of its sequence make it a finisher.
        finisher: match flag(when, "when.", "finisher")? {
            None if !sequence.finish.is_empty() => Some(true),
            Some(false) if !sequence.finish.is_empty() => {
                return Err(Problem::new(
                    "sequence.finish",
                    "names finisher steps of an attack that is not a finisher",
                    "no `finish`, or `when.finisher` true (or left out)",
                ));
            }
            f => f,
        },
        distance: pair(when, "when.", "distance")?.map(|d| [d[0] as f32, d[1] as f32]),
        target: flag(when, "when.", "target")?,
        gates: gates(when)?,
        sequence,
        hits,
        unlock: unlock(map, mod_name, character)?,
        clip: None,
        timeline: timeline(map)?,
        speed: match map.get("speed") {
            None | Some(Value::Null) => None,
            Some(value) => Some(
                value
                    .as_f64()
                    .filter(|v| (0.25..=4.).contains(v))
                    .ok_or_else(|| {
                        Problem::new(
                            "speed",
                            "is not a number in range",
                            "a number from 0.25 to 4 (1 is the game's speed, 2 twice as fast)",
                        )
                    })? as f32,
            ),
        },
    })
}

/// An attack's Master Attack Sequence (`sequence`): its place in a combo,
/// used in place of the game's combo rules while `on` is true.
/// `after`, `not_after`, `with` and `not_with` name attacks as `like` does
/// (or another created attack by its name); `opens` (true) lets it start
/// a combo; `finish` lists finisher steps (0 the combo's finisher, 1 the
/// first Finishing Plus's...); `items` are item numbers of which one must
/// be worn; `conflicts` ability bits that turn it off.
fn sequence(map: &Map<String, Value>) -> Result<data::creations::Sequence, Problem> {
    let mut out = data::creations::Sequence::default();
    let block = match map.get("sequence") {
        None | Some(Value::Null) => return Ok(out),
        Some(Value::Object(block)) => block,
        Some(_) => {
            return Err(Problem::new(
                "sequence",
                "is not a { ... } block",
                "a block like { \"after\": [\"ground-1\"], \"finish\": [1] }",
            ));
        }
    };
    let attacks = |key: &str| -> Result<Vec<Pointer>, Problem> {
        let field = format!("sequence.{key}");
        let expected = "a list of attacks' names (or ids), like [\"ground-1\", \"Sky Breaker\"]";
        match block.get(key) {
            None | Some(Value::Null) => Ok(Vec::new()),
            Some(Value::Array(items)) if items.len() <= 64 => items
                .iter()
                .map(|v| match v {
                    Value::String(s) if !s.trim().is_empty() => {
                        Ok(Pointer::Name(s.trim().to_owned()))
                    }
                    v => v
                        .as_u64()
                        .filter(|n| *n <= 255)
                        .map(|n| Pointer::Number(n as u16))
                        .ok_or_else(|| {
                            Problem::new(&field, "holds something not an attack", expected)
                        }),
                })
                .collect(),
            Some(_) => Err(Problem::new(&field, "is not a list of attacks", expected)),
        }
    };
    let numbers = |key: &str, high: u64, expected: &str| -> Result<Vec<u64>, Problem> {
        let field = format!("sequence.{key}");
        match block.get(key) {
            None | Some(Value::Null) => Ok(Vec::new()),
            Some(Value::Array(items)) if items.len() <= 64 => items
                .iter()
                .map(|v| {
                    v.as_u64().filter(|n| *n <= high).ok_or_else(|| {
                        Problem::new(&field, "holds something not a number in range", expected)
                    })
                })
                .collect(),
            Some(_) => Err(Problem::new(&field, "is not a list", expected)),
        }
    };
    out.on = flag(block, "sequence.", "on")?.unwrap_or(false);
    out.opens = flag(block, "sequence.", "opens")?.unwrap_or(true);
    out.after = attacks("after")?;
    out.not_after = attacks("not_after")?;
    out.with = attacks("with")?;
    out.not_with = attacks("not_with")?;
    out.finish = numbers(
        "finish",
        9,
        "a list of finisher steps from 0 (the combo's finisher) to 9, like [1]",
    )?
    .into_iter()
    .map(|n| n as u8)
    .collect();
    out.items = numbers(
        "items",
        0xffff,
        "a list of item numbers (see: kh2create list items)",
    )?
    .into_iter()
    .map(|n| n as u16)
    .collect();
    out.conflicts = numbers(
        "conflicts",
        255,
        "a list of ability bits (see: kh2create list abilities)",
    )?
    .into_iter()
    .map(|n| n as u16)
    .collect();
    Ok(out)
}

/// The conditions of `when` no record field carries (the rewrite checks
/// them): `drive_form`, `drive_at_least`, `hp_below`, `mp_at_least`.
fn gates(when: &Map<String, Value>) -> Result<Vec<data::creations::Gate>, Problem> {
    use data::creations::Gate;
    let mut out = Vec::new();
    if let Some(form) = flag(when, "when.", "drive_form")? {
        out.push(Gate::DriveForm(form));
    }
    if let Some(n) = number(when, "when.", "drive_at_least", (0, 9), false)? {
        out.push(Gate::DriveAtLeast(n as u8));
    }
    if let Some(n) = number(when, "when.", "hp_below", (1, 100), false)? {
        out.push(Gate::HpBelow(n as f32));
    }
    if let Some(n) = number(when, "when.", "mp_at_least", (0, 999), false)? {
        out.push(Gate::MpAtLeast(n as f32));
    }
    Ok(out)
}

/// A recipe's hit windows. An attack has up to eight (none: a move that
/// does not hit, a dash or a buff); a spell up to sixteen (none: its hits
/// are then its program's), and its hits without a `like` or a `shape`
/// take the spell's own row and a sphere in front. Switched-off hits
/// (`"off": true`) are left out; parts placed on a hit by its place are
/// renumbered to match (`kept_hits`).
fn hit_list(map: &Map<String, Value>, spell: bool) -> Result<Vec<Hit>, Problem> {
    let none = Vec::new();
    let hits_given = match map.get("hits") {
        None | Some(Value::Null) => &none,
        Some(Value::Array(h)) if h.len() <= if spell { 16 } else { 8 } => h,
        _ => {
            return Err(Problem::new(
                "hits",
                if spell {
                    "is not a list of up to sixteen hits"
                } else {
                    "is not a list of up to eight hits"
                },
                if spell {
                    "a list of up to sixteen hit windows"
                } else {
                    "a list of up to eight hit windows"
                },
            ));
        }
    };
    let mut hits = Vec::with_capacity(hits_given.len());
    for (i, hit) in hits_given.iter().enumerate() {
        if hit.as_object().is_some_and(switched_off) {
            continue;
        }
        let at = format!("hits[{i}].");
        let hit = hit.as_object().ok_or_else(|| {
            Problem::new(
                &format!("hits[{i}]"),
                "is not a { ... } block",
                "a { ... } block",
            )
        })?;
        let frames = pair(hit, &at, "frames")?
            .filter(|f| f[0] >= 0. && f[1] <= 30_000.)
            .ok_or_else(|| {
                Problem::new(
                    &format!("{at}frames"),
                    "is missing or out of range",
                    "the first and last frame of the hit, like [8, 20]",
                )
            })?;
        let like = if spell && hit.get("like").is_none_or(Value::is_null) {
            Pointer::Number(0)
        } else if spell {
            // (A spell hits with its own rows; a name is not looked up.)
            pointer(hit, &at, "like", (0, 65_535)).unwrap_or(Pointer::Number(0))
        } else {
            pointer(hit, &at, "like", (0, 65_535))?
        };
        let mut shape = shape(hit, &at)?;
        if spell && shape.is_none() {
            shape = Some(HitShape {
                anchor: MoveAnchor::Caster,
                offset: [0., 80., 90.],
                radius: 60.,
                height: 60.,
                travel: None,
                to: None,
            });
        }
        hits.push(Hit {
            frames: [frames[0] as i16, frames[1] as i16],
            like,
            power: number(hit, &at, "power", (0, 65_535), false)?.map(|v| v as u16),
            element: number(hit, &at, "element", (0, 255), false)?.map(|v| v as u8),
            shape,
            on_hit: OnHit {
                reaction: number(hit, &at, "reaction", (0, 255), false)?.map(|v| v as u8),
                knockback: number(hit, &at, "knockback", (-32_768, 32_767), false)?
                    .map(|v| v as i16),
                throw: number(hit, &at, "throw", (-32_768, 32_767), false)?.map(|v| v as i16),
                interval: number(hit, &at, "interval", (0, 255), false)?.map(|v| v as u8),
                hit_stop: number(hit, &at, "hit_stop", (0, 60), false)?.map(|v| v as u8),
                hp_back: number(hit, &at, "hp_back", (0, 255), false)?.map(|v| v as u8),
                drive: number(hit, &at, "drive", (0, 255), false)?.map(|v| v as u8),
            },
        });
    }
    Ok(hits)
}

/// Each recipe hit's place among the hits the move keeps (none: switched
/// off).
fn kept_hits(map: &Map<String, Value>) -> Vec<Option<u16>> {
    let mut next = 0u16;
    map.get("hits")
        .and_then(Value::as_array)
        .map(|hits| {
            hits.iter()
                .map(|h| {
                    if h.as_object().is_some_and(switched_off) {
                        None
                    } else {
                        next += 1;
                        Some(next - 1)
                    }
                })
                .collect()
        })
        .unwrap_or_default()
}

/// The parts placed on a hit by its recipe place (`"at": "hit 2"`) placed
/// on its place among the kept hits; one on a switched-off hit sits on the
/// caster.
fn renumber_hit_anchors(t: &mut MoveTimeline, kept: &[Option<u16>]) {
    let fix = |a: &mut MoveAnchor| {
        if let MoveAnchor::Hit(n) = *a {
            *a = match kept.get(usize::from(n)) {
                Some(Some(k)) => MoveAnchor::Hit(*k),
                // (A place past the list stays: the runner finds no hit.)
                None => MoveAnchor::Hit(n),
                Some(None) => MoveAnchor::Caster,
            };
        }
    };
    for e in &mut t.effects {
        fix(&mut e.anchor);
    }
}

/// What the recipe's kept hits start where they land (each hit's
/// `"on_hit": { "effect": { "file", "element", "scale" }, "sound": {
/// "bank", "sound", "volume" }, "flash": ticks, "shake": { "strength",
/// "frames" } }`).
fn landings(map: &Map<String, Value>) -> Result<Vec<data::creations::MoveLanding>, Problem> {
    let mut out = Vec::new();
    let kept = kept_hits(map);
    let Some(hits) = map.get("hits").and_then(Value::as_array) else {
        return Ok(out);
    };
    for (i, hit) in hits.iter().enumerate() {
        let (Some(Some(place)), Some(block)) =
            (kept.get(i), hit.get("on_hit").filter(|v| !v.is_null()))
        else {
            continue;
        };
        let at = format!("hits[{i}].on_hit.");
        let block = block
            .as_object()
            .ok_or_else(|| Problem::new(&at, "is not a { ... } block", "a { ... } block"))?;
        let sub = |key: &str| -> Result<Option<&Map<String, Value>>, Problem> {
            match block.get(key) {
                None | Some(Value::Null) => Ok(None),
                Some(Value::Object(m)) => Ok(Some(m)),
                Some(_) => Err(Problem::new(
                    &format!("{at}{key}"),
                    "is not a { ... } block",
                    "a { ... } block",
                )),
            }
        };
        let effect = match sub("effect")? {
            None => None,
            Some(e) => {
                let eat = format!("{at}effect.");
                let file = e
                    .get("file")
                    .and_then(Value::as_str)
                    .map(str::trim)
                    .filter(|f| !f.is_empty() && f.len() < 128)
                    .ok_or_else(|| {
                        Problem::new(
                            &format!("{eat}file"),
                            "is missing",
                            "the game's path of an effect file, like \"magic/fire_1.mag\"",
                        )
                    })?;
                Some(data::creations::LandingEffect {
                    file: file.to_owned(),
                    element: number(e, &eat, "element", (0, 1023), false)?.map(|v| v as u16),
                    scale: real(e, &eat, "scale", (0.05, 20.), 1.)? as f32,
                })
            }
        };
        let sound = match sub("sound")? {
            None => None,
            Some(s) => {
                let sat = format!("{at}sound.");
                Some((
                    number(s, &sat, "bank", (0, 999), true)?.unwrap_or(0) as u16,
                    number(s, &sat, "sound", (0, 999), true)?.unwrap_or(0) as u16,
                    real(s, &sat, "volume", (0., 4.), 1.)? as f32,
                ))
            }
        };
        let shake = match sub("shake")? {
            None => None,
            Some(s) => {
                let sat = format!("{at}shake.");
                Some((
                    real(s, &sat, "strength", (0., 200.), 10.)? as f32,
                    number(s, &sat, "frames", (1, 600), false)?.unwrap_or(12) as u16,
                ))
            }
        };
        let landing = data::creations::MoveLanding {
            hit: *place,
            effect,
            sound,
            flash: number(block, &at, "flash", (0, 120), false)?.unwrap_or(0) as u8,
            shake,
        };
        if landing.effect.is_some()
            || landing.sound.is_some()
            || landing.flash > 0
            || landing.shake.is_some()
        {
            out.push(landing);
        }
    }
    Ok(out)
}

/// Three numbers written as a list (`[x, y, z]`), each within `most` of 0.
fn three(map: &Map<String, Value>, at: &str, key: &str, most: f64) -> Result<[f32; 3], Problem> {
    let bad = || {
        Problem::new(
            &format!("{at}{key}"),
            "is not three numbers in range",
            &format!("a list like [0, 0, 0], each from -{most} to {most}"),
        )
    };
    match map.get(key) {
        None | Some(Value::Null) => Ok([0.; 3]),
        Some(Value::Array(items)) if items.len() == 3 => {
            let mut out = [0f32; 3];
            for (o, v) in out.iter_mut().zip(items) {
                *o = v.as_f64().filter(|v| v.abs() <= most).ok_or_else(bad)? as f32;
            }
            Ok(out)
        }
        Some(_) => Err(bad()),
    }
}

/// A plain number within a range, or `default` when it is not given.
fn real(
    map: &Map<String, Value>,
    at: &str,
    key: &str,
    (low, high): (f64, f64),
    default: f64,
) -> Result<f64, Problem> {
    match map.get(key) {
        None | Some(Value::Null) => Ok(default),
        Some(v) => v
            .as_f64()
            .filter(|v| (low..=high).contains(v))
            .ok_or_else(|| {
                Problem::new(
                    &format!("{at}{key}"),
                    "is not a number in range",
                    &format!("a number from {low} to {high}"),
                )
            }),
    }
}

fn anchor(map: &Map<String, Value>, at: &str) -> Result<MoveAnchor, Problem> {
    let anchor = MoveAnchor::parse(map.get("at").unwrap_or(&Value::Null)).ok_or_else(|| {
        Problem::new(
            &format!("{at}at"),
            "is not a place on the character",
            "\"caster\", \"hand\", \"tip\", \"last hit\" or a bone's number",
        )
    })?;
    Ok(match anchor {
        MoveAnchor::LastHit(_) => MoveAnchor::LastHit(within(map, at)?),
        other => other,
    })
}

/// How long ago the last hit may be for a part to act on the enemy it
/// struck: `within` seconds (0 to 30, left out 2), in ticks.
fn within(map: &Map<String, Value>, at: &str) -> Result<u16, Problem> {
    Ok((real(map, at, "within", (0., 30.), 2.)? * 60.).round() as u16)
}

/// A window of frames `[first, last]` within the game's range.
fn frames(map: &Map<String, Value>, at: &str) -> Result<[i16; 2], Problem> {
    pair(map, at, "frames")?
        .filter(|f| f[0] >= 0. && f[1] <= 30_000.)
        .map(|f| [f[0] as i16, f[1] as i16])
        .ok_or_else(|| {
            Problem::new(
                &format!("{at}frames"),
                "is missing or out of range",
                "the first and last frame, like [8, 20]",
            )
        })
}

/// A hit's own volume (the move builder's), when it has one.
fn shape(hit: &Map<String, Value>, at: &str) -> Result<Option<HitShape>, Problem> {
    let Some(block) = hit.get("shape").filter(|v| !v.is_null()) else {
        return Ok(None);
    };
    let at = format!("{at}shape.");
    let block = block
        .as_object()
        .ok_or_else(|| Problem::new(&at, "is not a { ... } block", "a { ... } block"))?;
    let radius = real(block, &at, "radius", (1., 2000.), 40.)? as f32;
    Ok(Some(HitShape {
        anchor: anchor(block, &at)?,
        offset: three(block, &at, "offset", 5000.)?,
        radius,
        height: real(block, &at, "height", (1., 2000.), f64::from(radius))? as f32,
        travel: match block.get("travel").filter(|v| !v.is_null()) {
            None => None,
            Some(t) => {
                let tat = format!("{at}travel.");
                let t = t.as_object().ok_or_else(|| {
                    Problem::new(
                        &tat,
                        "is not a { ... } block",
                        "{ \"speed\": 12, \"direction\": [0, 0, 1], \"homing\": 0.05 }",
                    )
                })?;
                let mut direction = if t.contains_key("direction") {
                    three(t, &tat, "direction", 1000.)?
                } else {
                    [0., 0., 1.]
                };
                let l = direction.iter().map(|v| v * v).sum::<f32>().sqrt();
                if l < 1e-4 {
                    direction = [0., 0., 1.];
                } else {
                    direction = direction.map(|v| v / l);
                }
                Some(data::creations::Travel {
                    speed: real(t, &tat, "speed", (0., 200.), 12.)? as f32,
                    direction,
                    homing: real(t, &tat, "homing", (0., 1.), 0.)? as f32,
                })
            }
        },
        // A capsule's far end: a place on the caster (not a hit, not the
        // last-hit enemy).
        to: match block.get("to").filter(|v| !v.is_null()) {
            None => None,
            Some(word) => Some(
                MoveAnchor::parse(word)
                    .filter(|a| !matches!(a, MoveAnchor::LastHit(_) | MoveAnchor::Hit(_)))
                    .ok_or_else(|| {
                        Problem::new(
                            &format!("{at}to"),
                            "is not a place on the character",
                            "\"caster\", \"hand\", \"shaft\", \"tip\" or a bone's number",
                        )
                    })?,
            ),
        },
    }))
}

/// A list of `{ ... }` blocks under `key` (none: empty).
fn blocks<'a>(
    map: &'a Map<String, Value>,
    key: &str,
) -> Result<Vec<&'a Map<String, Value>>, Problem> {
    match map.get(key) {
        None | Some(Value::Null) => Ok(Vec::new()),
        Some(Value::Array(items)) if items.len() <= 64 => items
            .iter()
            .enumerate()
            .map(|(i, v)| {
                v.as_object().ok_or_else(|| {
                    Problem::new(
                        &format!("{key}[{i}]"),
                        "is not a { ... } block",
                        "a { ... } block",
                    )
                })
            })
            .collect(),
        Some(_) => Err(Problem::new(
            key,
            "is not a list",
            "a list of up to 64 { ... } blocks",
        )),
    }
}

/// The move's own mix of animations (`"animations"`, the Ability
/// Builder's animation clips): each an animation of the character's own
/// set or of another body's (`{ "set", "number" }`), where it plays
/// (`frames`), where in it it starts (`from`), its `speed` and its fades.
/// Switched-off ones are left out.
pub fn layers(map: &Map<String, Value>) -> Result<Vec<data::motion_mix::Layer>, Problem> {
    let mut out = Vec::new();
    for (i, e) in blocks(map, "animations")?.into_iter().enumerate() {
        if switched_off(e) {
            continue;
        }
        let at = format!("animations[{i}].");
        let (set, number) = match e.get("animation") {
            Some(Value::Object(from)) => {
                let set = from
                    .get("set")
                    .and_then(Value::as_str)
                    .filter(|s| {
                        s.starts_with("obj/")
                            && s.ends_with(".mset")
                            && s.len() < 64
                            && !s.contains("..")
                    })
                    .ok_or_else(|| {
                        Problem::new(
                            &format!("{at}animation.set"),
                            "is not one of the game's motion sets",
                            "a path like \"obj/P_EX100_BTLF.mset\"",
                        )
                    })?;
                let number = from
                    .get("number")
                    .and_then(Value::as_u64)
                    .filter(|n| *n < 4000)
                    .ok_or_else(|| {
                        Problem::new(
                            &format!("{at}animation.number"),
                            "is missing",
                            "the motion's number in that set",
                        )
                    })?;
                (Some(set.to_owned()), number as u16)
            }
            other => {
                let number = other
                    .and_then(Value::as_u64)
                    .filter(|n| *n < 4000)
                    .ok_or_else(|| {
                        Problem::new(
                            &format!("{at}animation"),
                            "is not an animation's number",
                            "a whole number from 0 to 3999",
                        )
                    })?;
                (None, number as u16)
            }
        };
        let f = frames(e, &at)?;
        let real = |key: &str, low: f64, high: f64, default: f64| -> Result<f32, Problem> {
            match e.get(key) {
                None | Some(Value::Null) => Ok(default as f32),
                Some(v) => v
                    .as_f64()
                    .filter(|v| (low..=high).contains(v))
                    .map(|v| v as f32)
                    .ok_or_else(|| {
                        Problem::new(
                            &format!("{at}{key}"),
                            "is out of range",
                            &format!("a number from {low} to {high}"),
                        )
                    }),
            }
        };
        out.push(data::motion_mix::Layer {
            set,
            number,
            frames: [f32::from(f[0]), f32::from(f[1].max(f[0] + 1))],
            from: real("from", 0., 30_000., 0.)?,
            speed: real("speed", 0.1, 4., 1.)?,
            fade_in: real("fade_in", 0., 600., 0.)?,
            fade_out: real("fade_out", 0., 600., 0.)?,
        });
    }
    if out.len() > 16 {
        return Err(Problem::new(
            "animations",
            "has more than 16 animations",
            "at most 16",
        ));
    }
    Ok(out)
}

/// A clip the Ability Builder switched off (`"off": true`): it stays in the
/// recipe and is left out of the move.
fn switched_off(block: &Map<String, Value>) -> bool {
    block.get("off").and_then(Value::as_bool) == Some(true)
}

/// What the move builder adds: `effects`, `sounds`, `movement`, `rules`.
fn timeline(map: &Map<String, Value>) -> Result<MoveTimeline, Problem> {
    let mut t = MoveTimeline::default();
    for (i, e) in blocks(map, "effects")?.into_iter().enumerate() {
        if switched_off(e) {
            continue;
        }
        let at = format!("effects[{i}].");
        let file = e
            .get("file")
            .and_then(Value::as_str)
            .filter(|f| !f.trim().is_empty() && f.len() < 128)
            .ok_or_else(|| {
                Problem::new(
                    &format!("{at}file"),
                    "is missing",
                    "the game's path of an effect file, like \"magic/fire_1.mag\"",
                )
            })?;
        let tint = match e.get("tint") {
            Some(Value::Array(c)) if c.len() == 4 => {
                let mut out = [1f32; 4];
                for (o, v) in out.iter_mut().zip(c) {
                    *o = v
                        .as_f64()
                        .filter(|v| (0. ..=4.).contains(v))
                        .ok_or_else(|| {
                            Problem::new(
                                &format!("{at}tint"),
                                "is not four numbers from 0 to 4",
                                "[red, green, blue, opacity]",
                            )
                        })? as f32;
                }
                out
            }
            None | Some(Value::Null) => [1.; 4],
            Some(_) => {
                return Err(Problem::new(
                    &format!("{at}tint"),
                    "is not four numbers",
                    "[red, green, blue, opacity]",
                ));
            }
        };
        t.effects.push(MoveEffect {
            file: file.trim().to_owned(),
            element: number(e, &at, "element", (0, 1023), false)?.map(|v| v as u16),
            frames: frames(e, &at)?,
            anchor: anchor(e, &at)?,
            offset: three(e, &at, "offset", 5000.)?,
            scale: real(e, &at, "scale", (0.05, 20.), 1.)? as f32,
            tint,
            follow: !matches!(e.get("stay"), Some(Value::Bool(true))),
        });
    }
    for (i, e) in blocks(map, "sounds")?.into_iter().enumerate() {
        if switched_off(e) {
            continue;
        }
        let at = format!("sounds[{i}].");
        let frame = match e.get("frame") {
            Some(_) => number(e, &at, "frame", (0, 30_000), true)?.unwrap_or(0) as i16,
            None => frames(e, &at)?[0],
        };
        let shape = data::creations::SoundShape {
            volume: real(e, &at, "volume", (0., 4.), 1.)? as f32,
            start: real(e, &at, "start", (0., 60.), 0.)? as f32,
            fade_in: real(e, &at, "fade_in", (0., 600.), 0.)? as f32,
            fade_out: real(e, &at, "fade_out", (0., 600.), 0.)? as f32,
            end: match e.get("cut") {
                Some(Value::Bool(true)) => Some(frames(e, &at)?[1]),
                _ => None,
            },
        };
        let plain = shape.volume == 1.
            && shape.start == 0.
            && shape.fade_in == 0.
            && shape.fade_out == 0.
            && shape.end.is_none();
        t.sounds.push(MoveSound {
            bank: number(e, &at, "bank", (0, 999), true)?.unwrap_or(0) as u16,
            sound: number(e, &at, "sound", (0, 999), true)?.unwrap_or(0) as u16,
            frame,
            shaped: (!plain).then_some(shape),
        });
    }
    for (i, e) in blocks(map, "movement")?.into_iter().enumerate() {
        if switched_off(e) {
            continue;
        }
        let at = format!("movement[{i}].");
        t.pushes.push(MovePush {
            frames: frames(e, &at)?,
            by: three(e, &at, "push", 3000.)?,
        });
    }
    for (i, e) in blocks(map, "last_hit")?.into_iter().enumerate() {
        if switched_off(e) {
            continue;
        }
        let at = format!("last_hit[{i}].");
        let act = match e.get("do").and_then(Value::as_str) {
            None | Some("pull") => {
                // `to`: "point" (a spot by Sora, fixed as the pull begins)
                // or a place on him; left out, Sora (`stay` fixes it).
                let (to, fixed) = match e.get("to") {
                    None => (MoveAnchor::Caster, e.get("stay") == Some(&Value::Bool(true))),
                    Some(Value::String(s)) if s == "point" => (MoveAnchor::Caster, true),
                    Some(word) => (
                        MoveAnchor::parse(word)
                            .filter(|a| !matches!(a, MoveAnchor::LastHit(_) | MoveAnchor::Hit(_)))
                            .ok_or_else(|| {
                                Problem::new(
                                    &format!("{at}to"),
                                    "is not a place the kit pulls the enemy to",
                                    "\"point\", \"caster\", \"hand\", \"shaft\", \"tip\" or a bone's number",
                                )
                            })?,
                        false,
                    ),
                };
                data::creations::LastHitAct::Pull {
                    to,
                    offset: three(e, &at, "offset", 5000.)?,
                    fixed,
                    ticks: (real(e, &at, "time", (0., 30.), 0.5)? * 60.).round() as u16,
                }
            }
            Some("home") => data::creations::LastHitAct::Home,
            Some("teleport") => data::creations::LastHitAct::Teleport,
            Some("face") => data::creations::LastHitAct::Face,
            Some("hold") => data::creations::LastHitAct::Hold,
            Some(_) => {
                return Err(Problem::new(
                    &format!("{at}do"),
                    "is not something the kit does to the last-hit enemy",
                    "\"pull\", \"home\", \"teleport\", \"face\" or \"hold\"",
                ));
            }
        };
        use data::creations::{LastHitPick, Release};
        let pick = match e.get("enemy").and_then(Value::as_str) {
            None | Some("last hit") | Some("last_hit") => LastHitPick::LastHit,
            Some("locked") | Some("target") => LastHitPick::Locked,
            Some("nearest") => LastHitPick::Nearest,
            Some("all hit") | Some("all_hit") | Some("every") => LastHitPick::AllHit,
            Some(_) => {
                return Err(Problem::new(
                    &format!("{at}enemy"),
                    "is not an enemy the kit picks",
                    "\"last hit\", \"locked\", \"nearest\" or \"all hit\"",
                ));
            }
        };
        let release = match e.get("release").and_then(Value::as_str) {
            None | Some("let go") | Some("let_go") => Release::LetGo,
            Some("drop") => Release::Drop,
            Some("fling") => Release::Fling(real(e, &at, "fling", (0., 200.), 20.)? as f32),
            Some("knock down") | Some("knock_down") => Release::KnockDown,
            Some(_) => {
                return Err(Problem::new(
                    &format!("{at}release"),
                    "is not a way the kit lets the enemy go",
                    "\"let go\", \"drop\", \"fling\" or \"knock down\"",
                ));
            }
        };
        t.last_hit.push(data::creations::MoveLastHit {
            frames: frames(e, &at)?,
            within: within(e, &at)?,
            act,
            speed: real(e, &at, "speed", (0., 200.), 10.)? as f32,
            near: real(e, &at, "near", (0., 2000.), 60.)? as f32,
            pick,
            release,
            every: flag(e, &at, "every")?.unwrap_or(false),
        });
    }
    for (i, e) in blocks(map, "camera")?.into_iter().enumerate() {
        if switched_off(e) {
            continue;
        }
        let at = format!("camera[{i}].");
        let shake = match e.get("kind").and_then(Value::as_str) {
            Some("shake") => true,
            Some("look") => false,
            _ => {
                return Err(Problem::new(
                    &format!("{at}kind"),
                    "is not a camera window the kit knows",
                    "\"look\" (at the locked target) or \"shake\"",
                ));
            }
        };
        t.camera.push(data::creations::MoveCamera {
            frames: frames(e, &at)?,
            shake,
            strength: real(e, &at, "strength", (0., 200.), 10.)? as f32,
        });
    }
    for (i, e) in blocks(map, "rules")?.into_iter().enumerate() {
        if switched_off(e) {
            continue;
        }
        let at = format!("rules[{i}].");
        let trigger = match e.get("kind").and_then(Value::as_str) {
            Some("invincible") => data::creations::RULE_INVINCIBLE,
            Some("next_press") => data::creations::RULE_NEXT_PRESS,
            Some("can_act") => data::creations::RULE_CAN_ACT,
            _ => {
                return Err(Problem::new(
                    &format!("{at}kind"),
                    "is not a rule the kit knows",
                    "\"invincible\", \"next_press\" or \"can_act\"",
                ));
            }
        };
        t.rules.push(MoveRule {
            frames: frames(e, &at)?,
            trigger,
        });
    }
    t.landings = landings(map)?;
    renumber_hit_anchors(&mut t, &kept_hits(map));
    Ok(t)
}

/// A starter attack recipe: Sora's first ground swing with more power.
pub fn starter_attack(name: &str) -> String {
    let name = serde_json::to_string(name).unwrap_or_else(|_| "\"New Attack\"".into());
    format!(
        "{{\n  \"name\": {name},\n  \"for\": \"sora\",\n  \"animation\": \"ground-5\",\n  \"like\": \"ground-5\",\n  \"when\": {{ \"air\": false, \"finisher\": false }},\n  \"hits\": [\n    {{ \"frames\": [15, 23], \"like\": \"ground-5\", \"power\": 200 }}\n  ]\n}}\n"
    )
}

/// The JSON Schema of an attack recipe, for editors and assistants.
pub const ATTACK_SCHEMA: &str = r#"{
  "$schema": "https://json-schema.org/draft/2020-12/schema",
  "title": "Creator Kit attack recipe",
  "type": "object",
  "required": ["animation", "like"],
  "additionalProperties": false,
  "properties": {
    "effects": { "type": "array", "description": "Move builder: effect files started at frames, placed at an anchor (caster, hand, tip, a bone number, hit N), sized, tinted; `stay` keeps one where it started." },
    "sounds": { "type": "array", "description": "Move builder: a bank's sound at a frame (`bank`, `sound`, `frames`, `volume`)." },
    "movement": { "type": "array", "description": "Move builder: pushes of the caster over windows (`frames`, `push` [side, up, forward])." },
    "rules": { "type": "array", "description": "Move builder: windows of `invincible`, `next_press` or `can_act`." },
    "camera": { "type": "array", "description": "Move builder: camera windows (`kind` look or shake)." },
    "last_hit": { "type": "array", "description": "Move builder: Last hit windows (`frames`, `within` seconds, `do` pull, home, teleport, face or hold; a pull's `to` point, caster, hand, shaft, tip or a bone number, `offset`, `time` seconds to get there; home's `speed`; `near`; `enemy` last hit, locked, nearest or all hit; `release` let go, drop, fling (`fling` units a frame) or knock down; `every` true asks every frame): if Sora hit an enemy at most `within` seconds ago, what the move does to it for the rest of the window (rewrite)." },
    "animations": {
      "type": "array", "maxItems": 16,
      "description": "Move builder: the move's own mix of animations (the Ability Builder's animation clips), played in place of `animation`. Switched-off ones (`off`) are left out.",
      "items": {
        "type": "object",
        "required": ["animation", "frames"],
        "properties": {
          "animation": { "type": ["integer", "object"], "minimum": 0, "maximum": 3999, "properties": { "set": { "type": "string", "description": "Another body's motion set with the character's skeleton, like \"obj/P_EX100_BTLF.mset\"." }, "number": { "type": "integer", "minimum": 0, "maximum": 3999 } }, "description": "An animation of the character's own set by its number, or `{ \"set\", \"number\" }`." },
          "frames": { "type": "array", "items": { "type": "number", "minimum": 0 }, "minItems": 2, "maxItems": 2, "description": "Where in the move it plays, like [0, 40]." },
          "from": { "type": "number", "minimum": 0, "maximum": 30000, "description": "Where in the animation it starts. Left out: 0." },
          "speed": { "type": "number", "minimum": 0.1, "maximum": 4, "description": "How fast it plays. Left out: 1." },
          "fade_in": { "type": "number", "minimum": 0, "maximum": 600, "description": "Frames it blends in over." },
          "fade_out": { "type": "number", "minimum": 0, "maximum": 600, "description": "Frames it blends out over." },
          "off": { "type": "boolean", "description": "true: switched off in the builder, left out of the move." },
          "filler": { "type": "boolean", "description": "Studio only: the stand-in a move with no animation of its own plays (Sora's idle, hidden on the timeline)." },
          "lane": { "type": "integer", "minimum": 0, "description": "Studio only: the Ability Builder's track (0 the first). The game passes over it." },
          "group": { "type": "integer", "minimum": 0, "description": "Studio only: the place in `groups` of the group this clip is in. The game passes over it." },
          "locked": { "type": "boolean", "description": "Studio only: the clip is locked on the timeline (a drag can't move it). The game passes over it." }
        }
      }
    },
    "imported_animation": { "type": ["object", "null"], "properties": { "file": { "type": "string", "description": "The mod's file, like \"animations/swing.glb\"." }, "clip": { "type": "string", "description": "The clip's name in it. Left out: the first." }, "bones": { "type": "object", "additionalProperties": { "type": "integer", "minimum": 0 }, "description": "Joints put on bones by hand: joint name to bone number." } }, "description": "Rewrite: an animation of the mod's own (glTF) played in place of `animation`. null: the game's animation." },
    "looks": { "type": "array", "description": "Studio only (preview): how Sora's body looks over windows (`frames`, `kind` invisible, fade or shadow, `opacity` for fade, `keyblade` false keeps the Keyblade seen). The game has no carrier yet and passes over it." },
    "groups": { "type": "array", "items": { "type": "object", "properties": { "name": { "type": "string" } } }, "description": "Studio only: the Ability Builder's groups of clips, by name; a clip names its group by its place here (`group`). The game passes over it." },
    "animation_lane": { "type": "integer", "minimum": 0, "description": "Studio only: the Ability Builder's track of the move's animation clip (left out: the first). The game passes over it." },
    "markers": { "type": "array", "items": { "type": "object", "properties": { "frame": { "type": "number", "minimum": 0 }, "name": { "type": "string" } } }, "description": "Studio only: named frames on the Ability Builder's ruler (`frame`, `name`). The game passes over it." },
    "name": { "type": "string", "description": "The attack's name, for messages. Defaults to the file's name." },
    "for": { "enum": ["sora"], "description": "Whose attack it is." },
    "animation": { "type": ["integer", "string", "object"], "minimum": 0, "maximum": 3999, "properties": { "set": { "type": "string", "description": "A Drive form's (or another body's) motion set with the character's skeleton, like \"obj/P_EX100_BTLF.mset\"." }, "number": { "type": "integer", "minimum": 0, "maximum": 3999, "description": "The motion's number in that set." } }, "description": "The existing animation it plays a copy of: an attack's name for that attack's animation, an animation's number, or `{ \"set\", \"number\" }` for another body's. See `kh2create list attacks` and `kh2create list animations`." },
    "speed": { "type": "number", "minimum": 0.25, "maximum": 4, "description": "How many times as fast as in the game the animation plays: 2 is twice as fast, 0.5 half as fast. Left out: 1. Hit frames stay written in the game's own frames; the kit moves them." },
    "like": { "type": ["integer", "string"], "minimum": 0, "maximum": 255, "description": "The existing attack whose conditions it starts from, by name or by id. The new attack is chosen ahead of that one wherever both fit." },
    "when": {
      "type": "object",
      "additionalProperties": false,
      "description": "What differs from the attack it is like. Leave a field out to keep that attack's value.",
      "properties": {
        "air": { "type": "boolean", "description": "true: only in the air. false: only on the ground." },
        "finisher": { "type": "boolean", "description": "true: only as the combo's last hit. false: only before it." },
        "distance": { "type": "array", "items": { "type": "number" }, "minItems": 2, "maxItems": 2, "description": "Nearest and farthest distance to the target, like [0, 300]." },
        "target": { "type": "boolean", "description": "true: only against the locked target (the record's kind 1)." },
        "drive_form": { "type": "boolean", "description": "Rewrite test room: true only in a Drive form, false only outside one." },
        "drive_at_least": { "type": "integer", "minimum": 0, "maximum": 9, "description": "Rewrite test room: at least so many full Drive bars." },
        "hp_below": { "type": "integer", "minimum": 1, "maximum": 100, "description": "Rewrite test room: HP below this percent of the maximum." },
        "mp_at_least": { "type": "integer", "minimum": 0, "maximum": 999, "description": "Rewrite test room: at least this much MP." },
        "held": { "type": "boolean", "description": "Preview only: the attack button held." }
      }
    },
    "sequence": {
      "type": "object",
      "additionalProperties": false,
      "description": "Rewrite test room: the Master Attack Sequence, the attack's place in a combo, used while `on` is true. Attacks are named as `like` names them, or by another created attack's name. Left out or off: the game's combo rules.",
      "properties": {
        "on": { "type": "boolean", "description": "true: the sequence takes over from the game's combo rules for this attack (where it holds, the attack plays ahead of the game's attacks, whatever the combo's length and the target's distance). Left out or false: kept, not used." },
        "opens": { "type": "boolean", "description": "false: never a combo's first attack. Left out: true." },
        "after": { "type": "array", "items": { "type": ["string", "integer"] }, "description": "Only right after one of these attacks." },
        "not_after": { "type": "array", "items": { "type": ["string", "integer"] }, "description": "Never right after one of these attacks." },
        "with": { "type": "array", "items": { "type": ["string", "integer"] }, "description": "Only in a combo that already holds one of these attacks." },
        "not_with": { "type": "array", "items": { "type": ["string", "integer"] }, "description": "Never in a combo that already holds one of these attacks." },
        "finish": { "type": "array", "items": { "type": "integer", "minimum": 0, "maximum": 9 }, "description": "The finisher steps it plays at: 0 the combo's own finisher, 1 the one the first Finishing Plus allows, 2 the second's. Makes it a finisher." },
        "items": { "type": "array", "items": { "type": "integer", "minimum": 0, "maximum": 65535 }, "description": "Item numbers (Keyblades, armour, accessories) of which one must be worn, such as the Keyblade whose Finishing Plus it stands for." },
        "conflicts": { "type": "array", "items": { "type": "integer", "minimum": 0, "maximum": 255 }, "description": "Ability bits that turn it off while Sora has one of them." }
      }
    },
    "variant": { "type": "string", "description": "Move builder: this recipe's tab name (a variant of another attack)." },
    "variant_of": { "type": "string", "description": "Move builder: the file (without .json) this is a variant of." },
    "unlock": {
      "type": "object",
      "required": ["ability"],
      "additionalProperties": false,
      "description": "A new ability the attack needs. The player finds it under Abilities in the menu and turns it on. Left out: the attack is always available. Attacks of one mod with the same ability name share one ability.",
      "properties": {
        "ability": { "type": "string", "minLength": 1, "maxLength": 24, "description": "The ability's name in the menu." },
        "help": { "type": "string", "maxLength": 120, "description": "The line of help shown for it." },
        "ap": { "type": "integer", "minimum": 0, "maximum": 99, "description": "What it costs to turn on. Left out: 1." }
      }
    },
    "hits": {
      "type": "array", "minItems": 0, "maxItems": 8,
      "description": "The windows of frames in which the weapon hits. Left out or empty: the move does not hit (a dash, a buff).",
      "items": {
        "type": "object",
        "required": ["frames", "like"],
        "additionalProperties": false,
        "properties": {
          "frames": { "type": "array", "items": { "type": "integer", "minimum": 0 }, "minItems": 2, "maxItems": 2, "description": "First and last frame of the window, like [15, 23]." },
          "like": { "type": ["integer", "string"], "minimum": 0, "maximum": 65535, "description": "The existing damage row this hit copies: an attack's name for that attack's first hit (name#2 for its second), or a row's number. See `kh2create list attacks`." },
          "power": { "type": "integer", "minimum": 0, "maximum": 65535, "description": "Damage strength. Left out: the copied row's." },
          "element": { "type": "integer", "minimum": 0, "maximum": 255, "description": "Element number. Left out: the copied row's." },
          "shape": { "type": "object", "description": "Move builder: a volume of its own (`at`, `offset`, `radius`, `height`, `travel`; `to` a place on Sora such as tip makes it a capsule from `at` to there) tested by the rewrite's move runner in place of the Keyblade's." },
          "off": { "type": "boolean", "description": "Move builder: switched off; left out of the move (parts on later hits are renumbered)." },
          "on_hit": { "type": "object", "description": "Rewrite: what starts where it lands (`effect` { file, element, scale }, `sound` { bank, sound, volume }, `flash` frames of a white flash, `shake` { strength, frames })." },
          "hp_back": { "type": "integer", "minimum": 0, "maximum": 255, "description": "HP Sora gets back when it lands (the row's HpDrain, +0x2f). Left out: the copied row's." },
          "drive": { "type": "integer", "minimum": 0, "maximum": 255, "description": "Drive gauge Sora gains when it lands on an enemy (the row's DriveDrain, +0x29; less on small enemies). Left out: the copied row's." },
          "reaction": { "type": "integer", "minimum": 0, "maximum": 255, "description": "What the enemy does when it lands: 0 none, 1 push back, 2 flinch, 3 flinch and push back, 4 knock away, 12 push back at half strength, 13 flinch and push back at half strength, 14 big stagger; 6, 8, 10, 16, 18 act as 3 and 7, 9, 11, 15, 17 as 4. Left out: the copied row's." },
          "knockback": { "type": "integer", "minimum": -32768, "maximum": 32767, "description": "How far the enemy slides back (about this many units), or for knock away how fast it is thrown up. Negative pulls it in. Left out: the copied row's." },
          "throw": { "type": "integer", "minimum": -32768, "maximum": 32767, "description": "Knock away: how fast the enemy is thrown back. With knockback, 0 and 0 take the enemy's own. Left out: the copied row's." },
          "interval": { "type": "integer", "minimum": 0, "maximum": 255, "description": "Frames before it may hit the same enemy again inside its window (a multi-hit); 0 hits once. Left out: the copied row's." },
          "hit_stop": { "type": "integer", "minimum": 0, "maximum": 60, "description": "Rewrite: frames Sora, the enemies and the camera hold still when it lands. Left out: none." },
          "lane": { "type": "integer", "minimum": 0, "description": "Studio only: the Ability Builder's track (0 the first). The game passes over it." },
          "group": { "type": "integer", "minimum": 0, "description": "Studio only: the place in `groups` of the group this clip is in. The game passes over it." },
          "locked": { "type": "boolean", "description": "Studio only: the clip is locked on the timeline (a drag can't move it). The game passes over it." }
        }
      }
    }
  }
}
"#;

/// Where a mod's spell recipes are.
pub const SPELLS: &str = "create/magic";

/// One of the game's six spells as a new spell can behave: the program it
/// runs (its magic type), the attack rows that program hits with, and the
/// numbers of the program a recipe can change (name, field of the game's
/// `magi` row, meaning), as `source/game/player/src/magic.rs` reads them.
pub struct Behaviour {
    pub name: &'static str,
    pub magic_type: u8,
    pub attacks: &'static [u16],
    pub numbers: &'static [(&'static str, usize, &'static str)],
}

pub const BEHAVIOURS: [Behaviour; 6] = [
    Behaviour {
        name: "fire",
        magic_type: 0,
        attacks: &[502],
        numbers: &[
            ("radius", 0, "how far the ring of fire reaches"),
            ("height", 1, "how tall the ring's reach is"),
            (
                "duration",
                2,
                "how many ticks the ring burns (60 ticks are a second)",
            ),
        ],
    },
    Behaviour {
        name: "blizzard",
        magic_type: 1,
        attacks: &[248],
        numbers: &[
            ("turn", 3, "how fast a shard turns toward its target"),
            ("life", 4, "how many ticks a shard flies"),
            ("speed", 5, "how far a shard flies each tick"),
            ("radius", 6, "the size of a shard's hit"),
            ("recoil", 7, "how hard the cast pushes the caster back"),
        ],
    },
    Behaviour {
        name: "thunder",
        magic_type: 2,
        attacks: &[249, 250, 251],
        numbers: &[
            (
                "ground_reach",
                8,
                "how far above the ground a bolt still strikes the ground",
            ),
            ("radius", 9, "the size of a bolt's hit"),
            ("column_height", 10, "how tall the bolt's column is"),
            ("column_radius", 11, "how wide the bolt's column is"),
            ("wait", 12, "how many ticks pass before a bolt hits"),
            ("duration", 13, "how many ticks a bolt hits for"),
        ],
    },
    Behaviour {
        name: "cure",
        magic_type: 3,
        attacks: &[708, 709],
        numbers: &[],
    },
    Behaviour {
        name: "magnet",
        magic_type: 4,
        attacks: &[658, 976],
        numbers: &[
            ("lift", 15, "how high above the ground the sphere sits"),
            ("grow", 16, "how many ticks the sphere grows"),
            ("hold", 17, "how many ticks the sphere stays"),
            ("shrink", 18, "how many ticks the sphere shrinks"),
            ("radius", 19, "the size of the sphere's hit"),
        ],
    },
    Behaviour {
        name: "reflect",
        magic_type: 5,
        attacks: &[573, 574, 576, 578, 667, 668, 669],
        numbers: &[("radius", 20, "the size of the barrier")],
    },
];

/// A spell recipe's text as a creation, `create/magic/<name>.json`:
///
/// ```json
/// {
///   "name": "Dark Firaga",
///   "like": "fire",
///   "tier": 3,
///   "cost": 30,
///   "power": 150,
///   "numbers": { "radius": 300, "duration": 80 }
/// }
/// ```
///
/// `like` is the spell whose program, animations and effects it uses,
/// `tier` which of that spell's three tiers it copies, `power` the damage
/// in percent of that tier's, and `numbers` what differs in the program.
pub fn spell(
    mod_name: &str,
    file: &str,
    recipe: &[u8],
) -> Result<data::creations::SpellCreation, Problem> {
    let recipe = recipe.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(recipe);
    let value: Value = serde_json::from_slice(recipe).map_err(|e| {
        Problem::new(
            "",
            &format!("the file is not valid JSON: {e}"),
            "one { ... } block",
        )
    })?;
    let map = value
        .as_object()
        .ok_or_else(|| Problem::new("", "the file is not a { ... } block", "one { ... } block"))?;
    let label = match map.get("name") {
        None | Some(Value::Null) => {
            data::message_write::encode_text(file).map_err(|_| {
                Problem::new(
                    "name",
                    "is missing",
                    "the spell's name in the Magic menu, 1 to 16 characters",
                )
            })?;
            file.to_owned()
        }
        Some(_) => text(map, "", "name", 16, true)?,
    };
    let known: Vec<&str> = BEHAVIOURS.iter().map(|b| b.name).collect();
    let expected = format!("one of: {}", known.join(", "));
    let like = map
        .get("like")
        .and_then(Value::as_str)
        .ok_or_else(|| Problem::new("like", "is missing", &expected))?;
    let behaviour = BEHAVIOURS
        .iter()
        .find(|b| b.name.eq_ignore_ascii_case(like.trim()))
        .ok_or_else(|| {
            Problem::new(
                "like",
                &format!("names \"{like}\", which is not one of the game's spells"),
                &expected,
            )
        })?;
    let mut numbers = Vec::new();
    match map.get("numbers") {
        None | Some(Value::Null) => {}
        Some(Value::Object(given)) => {
            let names: Vec<&str> = behaviour.numbers.iter().map(|n| n.0).collect();
            for (key, value) in given {
                let field = format!("numbers.{key}");
                let Some((_, at, _)) = behaviour.numbers.iter().find(|n| n.0 == key) else {
                    return Err(Problem::new(
                        &field,
                        &format!("is not a number of {}", behaviour.name),
                        &if names.is_empty() {
                            format!("no numbers: {} has none to change", behaviour.name)
                        } else {
                            format!("one of: {}", names.join(", "))
                        },
                    ));
                };
                let value = value
                    .as_f64()
                    .filter(|v| (0. ..=100_000.).contains(v))
                    .ok_or_else(|| {
                        Problem::new(
                            &field,
                            "is not a number in range",
                            "a number from 0 to 100000",
                        )
                    })?;
                numbers.push((*at, (value as f32).to_bits()));
            }
        }
        Some(_) => {
            return Err(Problem::new(
                "numbers",
                "is not a { ... } block",
                "a block like { \"radius\": 300 }",
            ));
        }
    }
    // Another spell's look, moves or voice: { "like": "blizzard", "tier": 2 }.
    let borrowed = |key: &str| -> Result<Option<(u8, u8)>, Problem> {
        let Some(block) = map.get(key).filter(|v| !v.is_null()) else {
            return Ok(None);
        };
        let block = block.as_object().ok_or_else(|| {
            Problem::new(
                key,
                "is not a { ... } block",
                "{ \"like\": \"blizzard\", \"tier\": 2 }",
            )
        })?;
        let name = block.get("like").and_then(Value::as_str).unwrap_or("");
        let other = BEHAVIOURS
            .iter()
            .find(|b| b.name.eq_ignore_ascii_case(name.trim()))
            .ok_or_else(|| {
                Problem::new(
                    &format!("{key}.like"),
                    "is not one of the game's spells",
                    &expected,
                )
            })?;
        let tier = number(block, &format!("{key}."), "tier", (1, 3), false)?.unwrap_or(1) as u8;
        Ok(Some((other.magic_type, tier)))
    };
    let mut tiers: Vec<(u8, Option<u8>, Option<u16>)> = Vec::new();
    match map.get("tiers") {
        None | Some(Value::Null) => {}
        Some(Value::Array(list)) => {
            for (i, t) in list.iter().enumerate() {
                let at = format!("tiers[{i}].");
                let t = t.as_object().ok_or_else(|| {
                    Problem::new(
                        &format!("tiers[{i}]"),
                        "is not a { ... } block",
                        "{ \"tier\": 2, \"cost\": 30, \"power\": 250 }",
                    )
                })?;
                let tier = number(t, &at, "tier", (1, 3), true)?.unwrap_or(1) as u8;
                if tiers.iter().any(|(n, ..)| *n == tier) {
                    return Err(Problem::new(
                        &format!("{at}tier"),
                        "is named twice",
                        "each tier once",
                    ));
                }
                tiers.push((
                    tier,
                    number(t, &at, "cost", (0, 255), false)?.map(|v| v as u8),
                    number(t, &at, "power", (0, 1000), false)?.map(|v| v as u16),
                ));
            }
            tiers.sort_by_key(|t| t.0);
        }
        Some(_) => {
            return Err(Problem::new(
                "tiers",
                "is not a list",
                "[ { \"tier\": 1, \"cost\": 20 }, ... ]",
            ));
        }
    }
    let character = &CHARACTERS[0];
    Ok(data::creations::SpellCreation {
        hits: hit_list(map, true)?,
        timeline: timeline(map)?,
        programs: {
            let mut out = Vec::new();
            for (i, p) in blocks(map, "programs")?.into_iter().enumerate() {
                let at = format!("programs[{i}].");
                let name = p.get("like").and_then(Value::as_str).unwrap_or("");
                let b = BEHAVIOURS
                    .iter()
                    .find(|b| b.name.eq_ignore_ascii_case(name.trim()))
                    .ok_or_else(|| {
                        Problem::new(
                            &format!("{at}like"),
                            "is not one of the game's spells",
                            &expected,
                        )
                    })?;
                let tier = number(p, &at, "tier", (1, 3), false)?.unwrap_or(1) as u8;
                out.push((frames(p, &at)?[0], b.magic_type, tier));
            }
            out
        },
        look: borrowed("looks_like")?,
        moves: borrowed("moves_like")?,
        voice: borrowed("sounds_like")?,
        tiers,
        name: format!("{mod_name}: {label}"),
        label,
        battle_file: character.battle_file.to_owned(),
        system_file: character.system_file.to_owned(),
        message_files: LANGUAGES
            .iter()
            .map(|code| format!("msg/{code}/sys.bar"))
            .collect(),
        base: behaviour.magic_type,
        tier: number(map, "", "tier", (1, 3), false)?.unwrap_or(1) as u8,
        cost: number(map, "", "cost", (0, 255), false)?.map(|v| v as u8),
        attacks: behaviour.attacks.to_vec(),
        power: number(map, "", "power", (0, 1000), false)?.map(|v| v as u16),
        element: number(map, "", "element", (0, 255), false)?.map(|v| v as u8),
        numbers,
    })
}

/// A starter spell recipe: a stronger, dearer copy of the first Fire.
pub fn starter_spell(name: &str) -> String {
    let name = serde_json::to_string(name).unwrap_or_else(|_| "\"New Spell\"".into());
    format!(
        "{{\n  \"name\": {name},\n  \"like\": \"fire\",\n  \"tier\": 1,\n  \"cost\": 20,\n  \"power\": 200,\n  \"numbers\": {{ \"duration\": 60 }}\n}}\n"
    )
}

/// The JSON Schema of a spell recipe.
pub const SPELL_SCHEMA: &str = r#"{
  "$schema": "https://json-schema.org/draft/2020-12/schema",
  "title": "Creator Kit spell recipe",
  "type": "object",
  "required": ["like"],
  "additionalProperties": false,
  "properties": {
    "effects": { "type": "array", "description": "Move builder: effect files started at frames, placed at an anchor (caster, hand, tip, a bone number, hit N), sized, tinted; `stay` keeps one where it started." },
    "sounds": { "type": "array", "description": "Move builder: a bank's sound at a frame (`bank`, `sound`, `frames`, `volume`)." },
    "movement": { "type": "array", "description": "Move builder: pushes of the caster over windows (`frames`, `push` [side, up, forward])." },
    "rules": { "type": "array", "description": "Move builder: windows of `invincible`, `next_press` or `can_act`." },
    "camera": { "type": "array", "description": "Move builder: camera windows (`kind` look or shake)." },
    "last_hit": { "type": "array", "description": "Move builder: Last hit windows (`frames`, `within` seconds, `do` pull, home, teleport, face or hold; a pull's `to` point, caster, hand, shaft, tip or a bone number, `offset`, `time` seconds to get there; home's `speed`; `near`; `enemy` last hit, locked, nearest or all hit; `release` let go, drop, fling (`fling` units a frame) or knock down; `every` true asks every frame): if Sora hit an enemy at most `within` seconds ago, what the move does to it for the rest of the window (rewrite)." },
    "hits": { "type": "array", "description": "Move builder: hit volumes counted from the cast's start; a spell with a timeline runs it in place of the program of the spell it is like." },
    "programs": { "type": "array", "description": "Move builder: game moves, one of the game's spells (`like`, `tier`) whose program starts at `frames[0]`." },
    "animations": { "type": "array", "description": "Studio only for spells: the Ability Builder's animation clips. The spell reader does not play them yet (a cast plays the copied spell's motion)." },
    "looks": { "type": "array", "description": "Studio only (preview): how Sora's body looks over windows. The game passes over it." },
    "groups": { "type": "array", "items": { "type": "object", "properties": { "name": { "type": "string" } } }, "description": "Studio only: the Ability Builder's groups of clips. The game passes over it." },
    "animation_lane": { "type": "integer", "minimum": 0, "description": "Studio only: the Ability Builder's track of the animation clip. The game passes over it." },
    "markers": { "type": "array", "items": { "type": "object", "properties": { "frame": { "type": "number", "minimum": 0 }, "name": { "type": "string" } } }, "description": "Studio only: named frames on the Ability Builder's ruler. The game passes over it." },
    "looks_like": { "type": "object" }, "moves_like": { "type": "object" }, "sounds_like": { "type": "object" }, "tiers": { "type": "array" },
    "name": { "type": "string", "minLength": 1, "maxLength": 16, "description": "The spell's name in the Magic menu. Defaults to the file's name." },
    "like": { "enum": ["fire", "blizzard", "thunder", "cure", "magnet", "reflect"], "description": "The game's spell it behaves and looks like." },
    "tier": { "type": "integer", "minimum": 1, "maximum": 3, "description": "Which tier of that spell it copies (1 Fire, 2 Fira, 3 Firaga). Left out: 1." },
    "cost": { "type": "integer", "minimum": 0, "maximum": 255, "description": "MP cost; 255 uses all MP, as Cure does. Left out: the copied tier's." },
    "power": { "type": "integer", "minimum": 0, "maximum": 1000, "description": "Damage (or healing) in percent of the copied spell's. Left out: 100." },
    "element": { "type": "integer", "minimum": 0, "maximum": 255, "description": "Element number of its hits. Left out: the copied spell's." },
    "numbers": {
      "type": "object",
      "description": "What differs in how the spell runs. The names depend on `like`; see `kh2create list spells` for each spell's numbers and their values.",
      "additionalProperties": { "type": "number", "minimum": 0, "maximum": 100000 }
    }
  }
}
"#;

/// One of a mod's files by its path in the mod: none when it is not there.
pub type ModFile<'a> = dyn Fn(&str) -> Option<Result<Vec<u8>, String>> + 'a;

/// The animation an attack recipe imports (`"imported_animation": { "file":
/// "animations/x.glb", "clip": "Swing", "bones": { "joint": 12 } }`): the
/// clip of that name in the mod's file (the first when none is named),
/// with the joints put on bones by hand. `file` reads one of the mod's
/// files by its path in the mod (none: it is not there). [rewrite design]
pub fn imported_clip(
    text: &[u8],
    file: &ModFile,
) -> Result<Option<data::clip_import::Clip>, Problem> {
    let text = text.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(text);
    let Ok(v) = serde_json::from_slice::<Value>(text) else {
        return Ok(None);
    };
    let Some(block) = v.get("imported_animation").filter(|b| b.is_object()) else {
        return Ok(None);
    };
    let problem = |why: &str| {
        Problem::new(
            "imported_animation",
            why,
            "{ \"file\": \"animations/<name>.glb\", \"clip\": \"<its name>\" }",
        )
    };
    let name = block
        .get("file")
        .and_then(Value::as_str)
        .ok_or_else(|| problem("names no file"))?;
    let bytes = file(name)
        .ok_or_else(|| problem(&format!("names {name}, which is not in the mod")))?
        .map_err(|e| problem(&format!("{name} could not be read: {e}")))?;
    let model = crate::import::read_gltf(&bytes).map_err(|e| problem(&e))?;
    let wanted = block.get("clip").and_then(Value::as_str);
    let index = match wanted {
        Some(clip) => model
            .clips
            .iter()
            .position(|c| c.name == clip)
            .ok_or_else(|| problem(&format!("{name} has no animation named {clip}")))?,
        None => 0,
    };
    let mut clip = crate::import::clip(&model, index).map_err(|e| problem(&e))?;
    if let Some(bones) = block.get("bones").and_then(Value::as_object) {
        clip.map = bones
            .iter()
            .filter_map(|(name, b)| Some((name.clone(), usize::try_from(b.as_u64()?).ok()?)))
            .collect();
    }
    Ok(Some(clip))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A move's own mix of animations is read: numbers, another set,
    /// timings and fades; a switched-off one is left out; a bad one is
    /// named by its place.
    #[test]
    fn a_mix_of_animations_is_read() {
        let text = br#"{ "name": "New", "like": 5, "animation": 151,
            "hits": [ { "frames": [8, 20], "like": 130 } ],
            "animations": [
                { "animation": 151, "frames": [0, 40], "from": 6 },
                { "animation": { "set": "obj/P_EX100_BTLF.mset", "number": 12 },
                  "frames": [30, 80], "speed": 1.5, "fade_in": 8, "fade_out": 4 },
                { "animation": 153, "frames": [80, 90], "off": true } ] }"#;
        let a = attack("m", "a", text).unwrap();
        assert_eq!(a.layers.len(), 2);
        assert_eq!(a.layers[0].frames, [0., 40.]);
        assert_eq!(a.layers[0].from, 6.);
        assert_eq!(a.layers[1].set.as_deref(), Some("obj/P_EX100_BTLF.mset"));
        assert_eq!((a.layers[1].speed, a.layers[1].fade_in), (1.5, 8.));
        let bad = br#"{ "name": "New", "like": 5, "animation": 151,
            "hits": [ { "frames": [8, 20], "like": 130 } ],
            "animations": [ { "animation": 151, "frames": [0, 40], "speed": 9 } ] }"#;
        assert_eq!(
            attack("m", "a", bad).unwrap_err().field,
            "animations[0].speed"
        );
    }

    /// An animation of another body's set is read with its set.
    #[test]
    fn an_animation_of_another_set_is_read() {
        let text = br#"{ "name": "New", "like": 5,
            "animation": { "set": "obj/P_EX100_BTLF.mset", "number": 12 },
            "hits": [ { "frames": [8, 20], "like": 130 } ] }"#;
        let a = attack("m", "a", text).unwrap();
        assert_eq!(a.animation, Pointer::Number(12));
        assert_eq!(a.animation_set.as_deref(), Some("obj/P_EX100_BTLF.mset"));
        let own = attack("m", "a", starter_attack("Old").as_bytes()).unwrap();
        assert_eq!(own.animation_set, None);
        let bad = br#"{ "name": "New", "like": 5,
            "animation": { "set": "../x.mset", "number": 12 },
            "hits": [ { "frames": [8, 20], "like": 130 } ] }"#;
        assert_eq!(attack("m", "a", bad).unwrap_err().field, "animation.set");
    }

    /// A clip switched off in the Ability Builder is left out of the move,
    /// and the ones after it are read as before.
    #[test]
    fn a_switched_off_clip_is_left_out() {
        let text = br#"{ "name": "New", "animation": 165, "like": 5,
            "hits": [ { "frames": [8, 20], "like": 130 } ],
            "effects": [ { "file": "magic/fire_1.mag", "frames": [10, 40], "off": true },
                { "file": "magic/blizzard_1.mag", "frames": [12, 30], "label": "Ice", "colour": "blue" } ],
            "sounds": [ { "bank": 500, "sound": 3, "frames": [12, 52], "off": true } ],
            "movement": [ { "frames": [0, 10], "push": [0, 0, 120], "off": false } ],
            "rules": [ { "frames": [0, 20], "kind": "invincible", "off": true } ] }"#;
        let a = attack("m", "a", text).unwrap();
        assert_eq!(a.timeline.effects.len(), 1);
        assert_eq!(a.timeline.effects[0].frames, [12, 30]);
        assert!(a.timeline.sounds.is_empty());
        assert_eq!(a.timeline.pushes.len(), 1);
        assert!(a.timeline.rules.is_empty());
    }

    /// The move builder's fields read into the creation; an old recipe
    /// without them still reads, with an empty timeline and no shapes.
    #[test]
    fn move_builder_fields_read_and_old_recipes_still_do() {
        let old = attack("m", "a", starter_attack("Old").as_bytes()).unwrap();
        assert!(old.timeline.is_empty());
        assert!(old.hits.iter().all(|h| h.shape.is_none()));
        let text = br#"{ "name": "New", "animation": 165, "like": 5,
            "hits": [ { "frames": [8, 20], "like": 130,
                "shape": { "at": "tip", "offset": [0, 10, 40], "radius": 50, "height": 80 } } ],
            "effects": [ { "file": "magic/fire_1.mag", "frames": [10, 40], "at": 74,
                "offset": [0, 5, 0], "scale": 1.5 } ],
            "sounds": [ { "bank": 500, "sound": 3, "frames": [12, 52] } ],
            "movement": [ { "frames": [0, 10], "push": [0, 0, 120] } ],
            "rules": [ { "frames": [0, 20], "kind": "invincible" } ] }"#;
        let a = attack("m", "a", text).unwrap();
        let s = a.hits[0].shape.unwrap();
        assert_eq!(s.anchor, MoveAnchor::Tip);
        assert_eq!((s.offset, s.radius, s.height), ([0., 10., 40.], 50., 80.));
        let e = &a.timeline.effects[0];
        assert_eq!(
            (e.anchor, e.frames, e.scale),
            (MoveAnchor::Bone(74), [10, 40], 1.5)
        );
        assert_eq!(e.tint, [1.; 4]);
        assert_eq!(
            a.timeline.sounds[0],
            MoveSound {
                bank: 500,
                sound: 3,
                frame: 12,
                shaped: None,
            }
        );
        assert_eq!(a.timeline.pushes[0].by, [0., 0., 120.]);
        assert_eq!(
            a.timeline.rules[0].trigger,
            data::creations::RULE_INVINCIBLE
        );
        let bad =
            br#"{ "animation": 165, "like": 5, "hits": [ { "frames": [8, 20], "like": 130 } ],
            "rules": [ { "frames": [0, 20], "kind": "fly" } ] }"#;
        assert_eq!(attack("m", "a", bad).unwrap_err().field, "rules[0].kind");
    }

    /// A variant's conditions: the locked target goes into the record, the
    /// rest become the rewrite's gates, which hold or not.
    #[test]
    fn attack_conditions_read_as_record_kind_and_gates() {
        use data::creations::Gate;
        let text = br#"{ "animation": 165, "like": 5, "hits": [ { "frames": [8, 20], "like": 130 } ],
            "variant_of": "base", "variant": "Low HP",
            "when": { "target": true, "drive_form": false, "hp_below": 30, "mp_at_least": 20, "held": true } }"#;
        let a = attack("m", "a", text).unwrap();
        assert_eq!(a.target, Some(true));
        assert_eq!(
            a.gates,
            vec![
                Gate::DriveForm(false),
                Gate::HpBelow(30.),
                Gate::MpAtLeast(20.)
            ]
        );
        assert!(Gate::HpBelow(30.).holds(false, 0, 5., 20., 0.));
        assert!(!Gate::HpBelow(30.).holds(false, 0, 20., 20., 0.));
        assert!(!Gate::DriveAtLeast(2).holds(false, 1, 1., 1., 0.));
    }

    /// A Master Attack Sequence reads; finisher steps make the attack a
    /// finisher, and a plain attack's steps are a mistake.
    #[test]
    fn an_attack_sequence_reads() {
        let text = br#"{ "animation": 165, "like": 5,
            "sequence": { "on": true, "opens": false, "after": ["ground-1", 7], "not_with": ["Sky Breaker"],
                "finish": [1], "items": [71], "conflicts": [150] } }"#;
        let a = attack("m", "a", text).unwrap();
        let q = &a.sequence;
        assert!(q.on && !q.opens && q.finish == [1] && q.items == [71] && q.conflicts == [150]);
        assert_eq!(
            q.after,
            vec![Pointer::Name("ground-1".into()), Pointer::Number(7)]
        );
        assert_eq!(a.finisher, Some(true));
        assert!(
            attack("m", "a", br#"{ "animation": 165, "like": 5 }"#)
                .unwrap()
                .sequence
                .is_empty()
        );
        let plain = br#"{ "animation": 165, "like": 5, "when": { "finisher": false },
            "sequence": { "finish": [0] } }"#;
        assert_eq!(
            attack("m", "a", plain).unwrap_err().field,
            "sequence.finish"
        );
    }

    /// A spell's timeline reads (a hit without a shape becomes a sphere in
    /// front); a spell without one has none and runs its program.
    #[test]
    fn a_spell_timeline_reads_and_old_spells_have_none() {
        let old = spell("m", "s", starter_spell("Old").as_bytes()).unwrap();
        assert!(!old.has_timeline());
        let text = br#"{ "name": "Dark", "like": "fire",
            "hits": [ { "frames": [20, 30], "like": "ground-5", "power": 120 } ],
            "effects": [ { "file": "magic/fire_1.mag", "frames": [0, 9], "at": "hand" },
                { "file": "magic/fire_1.mag", "frames": [0, 9], "stay": true } ],
            "programs": [ { "like": "thunder", "tier": 2, "frames": [30, 90] } ],
            "sounds": [ { "bank": 500, "sound": 53, "frames": [20, 50] } ] }"#;
        let s = spell("m", "s", text).unwrap();
        // A game move: Thunder's program (magic type 2), tier 2, at 30.
        assert_eq!(s.programs, vec![(30, 2, 2)]);
        // Effects follow their anchor unless told to stay.
        assert!(s.timeline.effects[0].follow && !s.timeline.effects[1].follow);
        assert!(s.has_timeline());
        let shape = s.hits[0].shape.unwrap();
        assert_eq!((shape.anchor, shape.radius), (MoveAnchor::Caster, 60.));
        assert_eq!(s.timeline.sounds[0].frame, 20);
    }

    /// A "Last hit" block reads: `within` in seconds becomes ticks, and a
    /// pull keeps its offset and whether it stays.
    #[test]
    fn a_last_hit_pull_reads() {
        use data::creations::LastHitAct;
        let text = br#"{ "animation": 165, "like": 5, "hits": [ { "frames": [8, 20], "like": 130 } ],
            "last_hit": [ { "do": "pull", "within": 2, "to": "point", "offset": [0, 0, 150], "time": 1, "frames": [0, 30] },
                { "within": 1, "to": "shaft", "frames": [0, 30] } ] }"#;
        let a = attack("m", "a", text).unwrap();
        let w = a.timeline.last_hit[0];
        assert_eq!((w.within, w.frames), (120, [0, 30]));
        assert_eq!(
            w.act,
            LastHitAct::Pull {
                to: MoveAnchor::Caster,
                offset: [0., 0., 150.],
                fixed: true,
                ticks: 60,
            }
        );
        assert_eq!(
            a.timeline.last_hit[1].act,
            LastHitAct::Pull {
                to: MoveAnchor::Shaft,
                offset: [0., 0., 0.],
                fixed: false,
                ticks: 30,
            }
        );
        let bad =
            br#"{ "animation": 165, "like": 5, "hits": [ { "frames": [8, 20], "like": 130 } ],
            "last_hit": [ { "to": "last hit", "frames": [0, 30] } ] }"#;
        assert!(attack("m", "a", bad).is_err());
    }

    /// A move may have no hit; a switched-off hit is left out and the
    /// parts on later hits follow them (one on the switched-off hit sits
    /// on the caster); a hit's On hit, capsule end, HP and Drive read; and
    /// a Last hit's enemy, release, keep checking and new acts read.
    #[test]
    fn hits_switch_off_and_carry_their_extras() {
        use data::creations::{LastHitAct, LastHitPick, Release};
        let none = br#"{ "animation": 165, "like": 5 }"#;
        assert!(attack("m", "a", none).unwrap().hits.is_empty());
        let text = br#"{ "animation": 165, "like": 5, "hits": [
              { "frames": [0, 4], "like": 130, "off": true },
              { "frames": [8, 20], "like": 130, "hp_back": 3, "drive": 7,
                "shape": { "at": "hand", "to": "tip", "radius": 25 },
                "on_hit": { "effect": { "file": "magic/fire_1.mag", "scale": 2 },
                  "sound": { "bank": 500, "sound": 3 }, "flash": 6, "shake": { "strength": 8 } } } ],
            "effects": [ { "file": "magic/fire_1.mag", "frames": [0, 9], "at": "hit 2" },
                { "file": "magic/fire_1.mag", "frames": [0, 9], "at": "hit 1" } ],
            "last_hit": [ { "do": "hold", "enemy": "all hit", "release": "fling", "fling": 30,
                "every": true, "frames": [0, 30] },
                { "do": "teleport", "enemy": "locked", "frames": [0, 30] } ] }"#;
        let a = attack("m", "a", text).unwrap();
        assert_eq!(a.hits.len(), 1);
        let h = &a.hits[0];
        assert_eq!((h.on_hit.hp_back, h.on_hit.drive), (Some(3), Some(7)));
        assert_eq!(h.shape.unwrap().to, Some(MoveAnchor::Tip));
        let t = &a.timeline;
        assert_eq!(t.effects[0].anchor, MoveAnchor::Hit(0));
        assert_eq!(t.effects[1].anchor, MoveAnchor::Caster);
        let l = &t.landings[0];
        assert_eq!(l.hit, 0);
        assert_eq!(l.effect.as_ref().unwrap().scale, 2.);
        assert_eq!(
            (l.sound, l.flash, l.shake),
            (Some((500, 3, 1.)), 6, Some((8., 12)))
        );
        let w = t.last_hit[0];
        assert_eq!(
            (w.act, w.pick, w.release, w.every),
            (
                LastHitAct::Hold,
                LastHitPick::AllHit,
                Release::Fling(30.),
                true
            )
        );
        let w = t.last_hit[1];
        assert_eq!(
            (w.act, w.pick, w.release, w.every),
            (
                LastHitAct::Teleport,
                LastHitPick::Locked,
                Release::LetGo,
                false
            )
        );
    }
}

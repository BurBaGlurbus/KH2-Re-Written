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
use data::creations::{AttackCreation, Hit, Pointer, Unlock};
use serde_json::{Map, Value};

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
    let hits_given = map
        .get("hits")
        .and_then(Value::as_array)
        .filter(|h| !h.is_empty() && h.len() <= 8)
        .ok_or_else(|| {
            Problem::new(
                "hits",
                "is missing or empty",
                "a list of one to eight hit windows",
            )
        })?;
    let mut hits = Vec::with_capacity(hits_given.len());
    for (i, hit) in hits_given.iter().enumerate() {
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
        hits.push(Hit {
            frames: [frames[0] as i16, frames[1] as i16],
            like: pointer(hit, &at, "like", (0, 65_535))?,
            power: number(hit, &at, "power", (0, 65_535), false)?.map(|v| v as u16),
            element: number(hit, &at, "element", (0, 255), false)?.map(|v| v as u8),
        });
    }
    Ok(AttackCreation {
        name: format!("{mod_name}: {name}"),
        battle_file: character.battle_file.to_owned(),
        body_set: character.body_set.to_owned(),
        weapon_set: character.weapon_set.to_owned(),
        record_set: character.record_set,
        system_file: character.system_file.to_owned(),
        names_file: NAMES_FILE.to_owned(),
        animation: pointer(map, "", "animation", (0, 3999))?,
        like_record: pointer(map, "", "like", (0, 255))?,
        air: flag(when, "when.", "air")?,
        finisher: flag(when, "when.", "finisher")?,
        distance: pair(when, "when.", "distance")?.map(|d| [d[0] as f32, d[1] as f32]),
        hits,
        unlock: unlock(map, mod_name, character)?,
        clip: None,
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
  "required": ["animation", "like", "hits"],
  "additionalProperties": false,
  "properties": {
    "name": { "type": "string", "description": "The attack's name, for messages. Defaults to the file's name." },
    "for": { "enum": ["sora"], "description": "Whose attack it is." },
    "animation": { "type": ["integer", "string"], "minimum": 0, "maximum": 3999, "description": "The existing animation it plays a copy of: an attack's name for that attack's animation, or an animation's number. See `kh2create list attacks` and `kh2create list animations`." },
    "speed": { "type": "number", "minimum": 0.25, "maximum": 4, "description": "How many times as fast as in the game the animation plays: 2 is twice as fast, 0.5 half as fast. Left out: 1. Hit frames stay written in the game's own frames; the kit moves them." },
    "like": { "type": ["integer", "string"], "minimum": 0, "maximum": 255, "description": "The existing attack whose conditions it starts from, by name or by id. The new attack is chosen ahead of that one wherever both fit." },
    "when": {
      "type": "object",
      "additionalProperties": false,
      "description": "What differs from the attack it is like. Leave a field out to keep that attack's value.",
      "properties": {
        "air": { "type": "boolean", "description": "true: only in the air. false: only on the ground." },
        "finisher": { "type": "boolean", "description": "true: only as the combo's last hit. false: only before it." },
        "distance": { "type": "array", "items": { "type": "number" }, "minItems": 2, "maxItems": 2, "description": "Nearest and farthest distance to the target, like [0, 300]." }
      }
    },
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
      "type": "array", "minItems": 1, "maxItems": 8,
      "description": "The windows of frames in which the weapon hits.",
      "items": {
        "type": "object",
        "required": ["frames", "like"],
        "additionalProperties": false,
        "properties": {
          "frames": { "type": "array", "items": { "type": "integer", "minimum": 0 }, "minItems": 2, "maxItems": 2, "description": "First and last frame of the window, like [15, 23]." },
          "like": { "type": ["integer", "string"], "minimum": 0, "maximum": 65535, "description": "The existing damage row this hit copies: an attack's name for that attack's first hit (name#2 for its second), or a row's number. See `kh2create list attacks`." },
          "power": { "type": "integer", "minimum": 0, "maximum": 65535, "description": "Damage strength. Left out: the copied row's." },
          "element": { "type": "integer", "minimum": 0, "maximum": 255, "description": "Element number. Left out: the copied row's." }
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

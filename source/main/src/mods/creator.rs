//! Creator Kit recipes in a mod (docs/creator-kit.md): the files under a
//! mod's `create` folder, read into what `data::creations` builds.
//! [rewrite design: the original has no such tool]
//!
//! An attack recipe, `create/attacks/<name>.json`:
//!
//! ```json
//! {
//!   "name": "Sky Breaker",
//!   "for": "sora",
//!   "animation": 165,
//!   "like": 5,
//!   "when": { "air": false, "finisher": false, "distance": [0, 300] },
//!   "hits": [ { "frames": [8, 20], "like": 130, "power": 300 } ]
//! }
//! ```
//!
//! `animation` is the motion it plays a copy of, `like` the existing
//! attack whose conditions it starts from (and ahead of which it is
//! chosen), `when` what differs from those, and each of `hits` a window of
//! frames with the attack row it copies and what differs from that. A
//! recipe holds none of the new numbers; `data::creations` picks them.
//! A recipe with a mistake is left out and the Mods screen says why.
use super::Contents;
use data::creations::{AttackCreation, Hit};
use serde_json::{Map, Value};

/// Where a mod's recipes are.
pub const FOLDER: &str = "create";
const RECIPE_LIMIT: u64 = 256 << 10;

/// The game files of a character a recipe can be `for`.
struct Character {
    name: &'static str,
    battle_file: &'static str,
    body_set: &'static str,
    weapon_set: &'static str,
    record_set: usize,
}

/// (Sora's attack set is pointer slot 1 of `ptya`, his object's own.)
const CHARACTERS: [Character; 1] = [Character {
    name: "sora",
    battle_file: "00battle.bin",
    body_set: "obj/P_EX100.mset",
    weapon_set: "obj/W_EX010.mset",
    record_set: 1,
}];

fn number(map: &Map<String, Value>, key: &str, low: i64, high: i64) -> Result<Option<i64>, String> {
    match map.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(value) => value
            .as_i64()
            .filter(|v| (low..=high).contains(v))
            .map(Some)
            .ok_or_else(|| format!("\"{key}\" must be a whole number from {low} to {high}")),
    }
}

fn needed(map: &Map<String, Value>, key: &str, low: i64, high: i64) -> Result<i64, String> {
    number(map, key, low, high)?.ok_or_else(|| format!("\"{key}\" is missing"))
}

fn flag(map: &Map<String, Value>, key: &str) -> Result<Option<bool>, String> {
    match map.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::Bool(b)) => Ok(Some(*b)),
        Some(_) => Err(format!("\"{key}\" must be true or false")),
    }
}

/// Two numbers written as a list: `[first, last]`.
fn pair(map: &Map<String, Value>, key: &str) -> Result<Option<[f64; 2]>, String> {
    match map.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::Array(items)) if items.len() == 2 => {
            match (items[0].as_f64(), items[1].as_f64()) {
                (Some(a), Some(b)) if a <= b => Ok(Some([a, b])),
                _ => Err(format!(
                    "\"{key}\" must be two numbers, the smaller first, like [0, 300]"
                )),
            }
        }
        Some(_) => Err(format!("\"{key}\" must be two numbers, like [0, 300]")),
    }
}

/// One attack recipe's text as a creation.
fn attack(mod_name: &str, file: &str, text: &[u8]) -> Result<AttackCreation, String> {
    let value: Value = serde_json::from_slice(text.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(text))
        .map_err(|e| format!("it has a mistake: {e}"))?;
    let map = value.as_object().ok_or("it must be one { ... } block")?;
    let name = map
        .get("name")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|n| !n.is_empty())
        .unwrap_or(file);
    let who = map.get("for").and_then(Value::as_str).unwrap_or("sora");
    let character = CHARACTERS
        .iter()
        .find(|c| c.name.eq_ignore_ascii_case(who))
        .ok_or_else(|| {
            let known: Vec<&str> = CHARACTERS.iter().map(|c| c.name).collect();
            format!(
                "\"for\": \"{who}\" is not a character the kit knows ({})",
                known.join(", ")
            )
        })?;
    let empty = Map::new();
    let when = match map.get("when") {
        None | Some(Value::Null) => &empty,
        Some(Value::Object(when)) => when,
        Some(_) => return Err("\"when\" must be a { ... } block".into()),
    };
    let hits_given = map
        .get("hits")
        .and_then(Value::as_array)
        .filter(|h| !h.is_empty() && h.len() <= 8)
        .ok_or("\"hits\" must list one to eight hit windows")?;
    let mut hits = Vec::with_capacity(hits_given.len());
    for (i, hit) in hits_given.iter().enumerate() {
        let at = |e: String| format!("hit {}: {e}", i + 1);
        let hit = hit
            .as_object()
            .ok_or_else(|| at("it must be a { ... } block".into()))?;
        let frames = pair(hit, "frames")
            .map_err(at)?
            .ok_or_else(|| at("\"frames\" is missing (like [8, 20])".into()))?;
        if frames[0] < 0. || frames[1] > 30_000. {
            return Err(at("\"frames\" must be from 0 up".into()));
        }
        hits.push(Hit {
            frames: [frames[0] as i16, frames[1] as i16],
            like: needed(hit, "like", 0, 65_535).map_err(at)? as u16,
            power: number(hit, "power", 0, 65_535)
                .map_err(at)?
                .map(|v| v as u16),
            element: number(hit, "element", 0, 255).map_err(at)?.map(|v| v as u8),
        });
    }
    Ok(AttackCreation {
        name: format!("{mod_name}: {name}"),
        battle_file: character.battle_file.to_owned(),
        body_set: character.body_set.to_owned(),
        weapon_set: character.weapon_set.to_owned(),
        record_set: character.record_set,
        animation: needed(map, "animation", 0, 3999)? as u16,
        like_record: needed(map, "like", 0, 255)? as u8,
        air: flag(when, "air")?,
        finisher: flag(when, "finisher")?,
        distance: pair(when, "distance")?.map(|d| [d[0] as f32, d[1] as f32]),
        hits,
    })
}

/// The creations in a mod's `create` folder, in file-name order; a recipe
/// that cannot be read becomes a warning.
pub(super) fn read(
    mod_name: &str,
    contents: &Contents,
    warnings: &mut Vec<String>,
) -> Vec<AttackCreation> {
    let mut recipes: Vec<(&String, &data::mod_files::Source)> = contents
        .iter()
        .filter(|(path, _)| {
            let lower = path.to_ascii_lowercase();
            lower.starts_with("create/attacks/") && lower.ends_with(".json")
        })
        .map(|(path, source)| (path, source))
        .collect();
    recipes.sort_by_key(|(path, _)| path.to_lowercase());
    let mut out = Vec::new();
    for (path, source) in recipes {
        let file = path.rsplit('/').next().unwrap_or(path);
        let made = source
            .read(RECIPE_LIMIT)
            .map_err(|e| format!("it could not be read: {e}"))
            .and_then(|text| attack(mod_name, file.trim_end_matches(".json"), &text));
        match made {
            Ok(creation) => out.push(creation),
            Err(why) => warnings.push(format!("{path} was left out: {why}.")),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use data::bar::{self, Bar, BarData, BarItem};
    use data::motion_trigger::{self, MotionTriggers, RangeTrigger};

    fn archive(items: Vec<(u16, &[u8; 4], Vec<u8>)>) -> Vec<u8> {
        bar::write_bar(&Bar {
            header_field_8: 0,
            header_field_12: 1,
            items: items
                .into_iter()
                .map(|(entry_type, name, bytes)| BarItem {
                    entry_type,
                    index: 0,
                    name_bytes: *name,
                    data: BarData::Bytes(bytes),
                })
                .collect(),
            layout: None,
        })
    }

    /// A motion set of synthetic bytes with one motion, number 1, whose
    /// triggers hold one hit window for attack row 7.
    fn motion_set() -> Vec<u8> {
        let triggers = motion_trigger::write(&MotionTriggers {
            declared_frame_offset: 14,
            sequential_frame_offset: 14,
            ranges: vec![RangeTrigger {
                start_frame: 3,
                end_frame: 9,
                trigger: 10,
                parameters: vec![7, 2],
            }],
            frames: Vec::new(),
            trailing_bytes: Vec::new(),
        });
        let slot = archive(vec![
            (9, b"A001", vec![1, 2, 3, 4]),
            (16, b"A001", triggers),
        ]);
        let mut items = vec![(17, b"DUMM", Vec::new()); 4];
        items.push((17, b"A001", slot));
        archive(items)
    }

    /// A recipe read from a mod and built on synthetic game files: the new
    /// attack gets the next free numbers, its record goes in ahead of the
    /// one it is modelled on, its damage row is a changed copy, and the
    /// weapon's copy of the motion hits with that row. A recipe with a
    /// mistake is left out with the reason.
    #[test]
    fn an_attack_recipe_becomes_rows_and_motion_slots() {
        let source = |text: &str| {
            let file = std::env::temp_dir().join(format!(
                "kh2rw-recipe-{}-{}.json",
                std::process::id(),
                text.len()
            ));
            std::fs::write(&file, text).unwrap();
            data::mod_files::Source::File(file)
        };
        let contents: Contents = vec![
            (
                "create/attacks/a.json".into(),
                source(
                    r#"{"name":"Test","animation":1,"like":5,"when":{"finisher":true,"distance":[0,300]},"hits":[{"frames":[2,6],"like":7,"power":500}]}"#,
                ),
            ),
            (
                "create/attacks/b.json".into(),
                source(r#"{"animation":1,"hits":[]}"#),
            ),
        ];
        let mut warnings = Vec::new();
        let creations = read("Mod", &contents, &mut warnings);
        assert_eq!((creations.len(), warnings.len()), (1, 1));
        assert!(
            warnings[0].starts_with("create/attacks/b.json was left out"),
            "{warnings:?}"
        );
        for (_, s) in &contents {
            if let data::mod_files::Source::File(f) = s {
                let _ = std::fs::remove_file(f);
            }
        }

        // 00battle: an attack table with rows 7 and 9, and two attack sets;
        // set 1 holds records 4 and 5.
        let mut atkp = vec![6, 0, 0, 0, 2, 0, 0, 0];
        for id in [7u16, 9] {
            let mut row = [0u8; 48];
            row[2..4].copy_from_slice(&id.to_le_bytes());
            row[6] = 10;
            atkp.extend(row);
        }
        atkp.extend(b"tail");
        let record = |id: u8| {
            let mut r = [0u8; 0x44];
            r[0] = id;
            r[0x40] = 0x12;
            r
        };
        let mut ptya = vec![2, 0, 0, 0, 2, 0, 0, 0];
        ptya.extend(16u32.to_le_bytes());
        ptya.extend(88u32.to_le_bytes());
        ptya.extend(1u32.to_le_bytes());
        ptya.extend(record(1));
        ptya.extend(2u32.to_le_bytes());
        ptya.extend(record(4));
        ptya.extend(record(5));
        let battle = archive(vec![(2, b"atkp", atkp), (2, b"ptya", ptya)]);
        let set = motion_set();
        let installed = |path: &str| -> std::io::Result<Vec<u8>> {
            Ok(if path == "00battle.bin" {
                battle.clone()
            } else {
                set.clone()
            })
        };

        let made = data::creations::Set::new(creations);
        let numbers = made.number(&installed).unwrap();
        assert_eq!(
            (
                numbers[0].motion,
                numbers[0].record,
                &numbers[0].attacks[..]
            ),
            (2, 6, &[10u16][..])
        );

        let new =
            bar::parse_bar(&made.apply("00battle.bin", &battle, &installed).unwrap()).unwrap();
        let bytes = |i: usize| match &new.items[i].data {
            BarData::Bytes(b) => b.clone(),
            _ => panic!("an entry lost its bytes"),
        };
        let (atkp, ptya) = (bytes(0), bytes(1));
        // Three rows now; the new one is row 7's copy with its own id and power.
        assert_eq!(atkp[4], 3);
        assert_eq!(
            (&atkp[8 + 96 + 2..8 + 96 + 4], &atkp[8 + 96 + 6..8 + 96 + 8]),
            (&[10u8, 0][..], &[0xf4u8, 1][..])
        );
        assert!(atkp.ends_with(b"tail"));
        // Set 1 holds three records: the new one first of the two it sits
        // ahead of, playing motion 2, a finisher, needing no ability.
        let at = u32::from_le_bytes(ptya[12..16].try_into().unwrap()) as usize;
        assert_eq!(ptya[at], 3);
        let ids: Vec<u8> = (0..3).map(|i| ptya[at + 4 + i * 0x44]).collect();
        assert_eq!(ids, [4, 6, 5]);
        let new_record = &ptya[at + 4 + 0x44..at + 4 + 2 * 0x44];
        assert_eq!(
            (new_record[8], new_record[4] & 4, new_record[0x40]),
            (2, 4, 0)
        );
        assert_eq!(
            f32::from_le_bytes(new_record[0x24..0x28].try_into().unwrap()),
            300.
        );

        // The weapon's set: motion 2 is there, hitting on frames 2 to 6 with row 10.
        let weapon =
            bar::parse_bar(&made.apply("obj/W_EX010.mset", &set, &installed).unwrap()).unwrap();
        assert_eq!(weapon.items.len(), 12);
        let BarData::Bytes(slot) = &weapon.items[8].data else {
            panic!("the new slot is empty")
        };
        let triggers = motion_trigger::inspect_anb(slot).unwrap();
        let hit = &triggers[0].records.ranges[0];
        assert_eq!(
            (
                hit.start_frame,
                hit.end_frame,
                hit.trigger,
                &hit.parameters[..]
            ),
            (2, 6, 10, &[10i16, 2][..])
        );
        // The body's set gets the same motion, its own triggers untouched.
        let body =
            bar::parse_bar(&made.apply("obj/P_EX100.mset", &set, &installed).unwrap()).unwrap();
        assert_eq!(
            body.items[8].data,
            bar::parse_bar(&set).unwrap().items[4].data
        );
    }
}

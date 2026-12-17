//! A game cutscene file, `create/cutscenes/<slug>.json` of format 2: one of
//! the game's own event scripts (the type-22 entry `name` of
//! `ard/us/<world><area>.ard`, `data::event_script`) as Mythril Studio's
//! Cutscene Maker opens, edits and writes it. The mod puts the script in
//! that archive in place of the entry of that name (or adds it), and the
//! texts of its subtitles in the world's message file; the game's own
//! event player plays it as any of its scenes.
//! [rewrite design: the original has no such files]
//!
//! ```json
//! {
//!   "name": "Twilight Town 613", "format": 2,
//!   "event": { "world": "tt", "area": 19, "name": "613" },
//!   "from": "tt:19:613",
//!   "records": [ { "bytes": "2c0001000000..." }, { "command": { "Fade": { ... } } } ],
//!   "tail": "00000000",
//!   "texts": { "57344": "Where are we?" },
//!   "game_texts": { "20001": "..." }
//! }
//! ```
//!
//! Each record is the original record's bytes (as hex) while it is as the
//! game had it, or the command (`data::event_script::Command` as JSON) once
//! it was edited or added; `tail` is what followed the script's end in the
//! entry. `texts` are the subtitle texts the mod writes (by message id);
//! `game_texts` the game's own, kept to show them.
use super::Problem;
use data::event_script::Command;
use data::event_script_write;
use serde_json::{Value, json};

/// The format of a game cutscene file.
pub const FORMAT: u64 = 2;

/// The longest event name an archive holds (a BAR name).
pub const NAME_MAX: usize = 4;

/// Where a game cutscene goes: entry `name` of `ard/us/<world><area>.ard`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Target {
    pub world: String,
    pub area: u8,
    pub name: String,
}

impl Target {
    pub fn ard_path(&self) -> String {
        format!("ard/us/{}{:02}.ard", self.world, self.area)
    }

    /// `<world>:<area>:<name>`, as the event player's `--event` takes it.
    pub fn spec(&self) -> String {
        format!("{}:{}:{}", self.world, self.area, self.name)
    }

    /// The message file of its world (`msg/us/<world>.bar`).
    pub fn messages_path(&self) -> String {
        format!("msg/us/{}.bar", self.world)
    }
}

/// Whether a file's JSON is a game cutscene (format 2).
pub fn is_game(v: &Value) -> bool {
    v.get("format").and_then(Value::as_u64) == Some(FORMAT)
}

/// Whether a file's text is a game cutscene, without reading it all.
pub fn is_game_text(text: &[u8]) -> bool {
    serde_json::from_slice::<Value>(text.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(text))
        .is_ok_and(|v| is_game(&v))
}

/// Where the file says it goes (none: not said yet).
pub fn target(v: &Value) -> Option<Target> {
    let e = v.get("event")?;
    Some(Target {
        world: e.get("world")?.as_str()?.to_ascii_lowercase(),
        area: u8::try_from(e.get("area")?.as_u64()?).ok()?,
        name: e.get("name")?.as_str()?.to_owned(),
    })
}

pub fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

pub fn unhex(text: &str) -> Option<Vec<u8>> {
    if !text.len().is_multiple_of(2) {
        return None;
    }
    (0..text.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(text.get(i..i + 2)?, 16).ok())
        .collect()
}

/// One record of the file: its command, and its bytes as the game had it
/// (none: edited or added).
#[derive(Clone, Debug, PartialEq)]
pub struct Record {
    pub command: Command,
    pub bytes: Option<Vec<u8>>,
}

impl Record {
    /// The record as the file keeps it.
    pub fn json(&self) -> Value {
        match &self.bytes {
            Some(b) => json!({ "bytes": hex(b) }),
            None => {
                json!({ "command": serde_json::to_value(&self.command).unwrap_or(Value::Null) })
            }
        }
    }

    /// The whole record's bytes (the original's when it was kept).
    pub fn encode(&self) -> std::io::Result<Vec<u8>> {
        match &self.bytes {
            Some(b) => Ok(b.clone()),
            None => event_script_write::encode(&self.command),
        }
    }
}

/// The file's records, each read; the first that cannot be is the error
/// (its place and why).
pub fn records(v: &Value) -> Result<Vec<Record>, (usize, String)> {
    let Some(list) = v.get("records").and_then(Value::as_array) else {
        return Ok(Vec::new());
    };
    list.iter()
        .enumerate()
        .map(|(i, r)| {
            if let Some(text) = r.get("bytes").and_then(Value::as_str) {
                let bytes = unhex(text).ok_or((i, "its bytes are not hex".to_owned()))?;
                let command = event_script_write::decode(&bytes).map_err(|e| (i, e.to_string()))?;
                return Ok(Record {
                    command,
                    bytes: Some(bytes),
                });
            }
            let command: Command = r
                .get("command")
                .cloned()
                .ok_or((i, "it has neither bytes nor a command".to_owned()))
                .and_then(|c| serde_json::from_value(c).map_err(|e| (i, e.to_string())))?;
            Ok(Record {
                command,
                bytes: None,
            })
        })
        .collect()
}

/// The records as the file keeps them.
pub fn records_json(records: &[Record]) -> Value {
    Value::Array(records.iter().map(Record::json).collect())
}

/// The bytes after the script's end (a zero size and opcode when none).
pub fn tail(v: &Value) -> Vec<u8> {
    v.get("tail")
        .and_then(Value::as_str)
        .and_then(unhex)
        .unwrap_or_else(|| vec![0; 4])
}

/// The event script the file makes, as the archive's entry holds it.
pub fn script(v: &Value) -> Result<Vec<u8>, String> {
    let records = records(v).map_err(|(i, why)| format!("record {i}: {why}"))?;
    let bytes = records
        .iter()
        .enumerate()
        .map(|(i, r)| r.encode().map_err(|e| format!("record {i}: {e}")))
        .collect::<Result<Vec<_>, _>>()?;
    Ok(event_script_write::write(&bytes, &tail(v)))
}

/// A file made from an entry of the game's (`bytes`, the entry), opened
/// from `target`, with the game's texts of its subtitles.
pub fn from_game(
    name: &str,
    target: &Target,
    bytes: &[u8],
    game_texts: &[(u16, String)],
) -> std::io::Result<Value> {
    let (list, tail) = event_script_write::split(bytes)?;
    let records = list
        .into_iter()
        .map(|b| {
            Ok(Record {
                command: event_script_write::decode(&b)?,
                bytes: Some(b),
            })
        })
        .collect::<std::io::Result<Vec<_>>>()?;
    let texts: serde_json::Map<String, Value> = game_texts
        .iter()
        .map(|(id, t)| (id.to_string(), json!(t)))
        .collect();
    Ok(json!({
        "name": name,
        "format": FORMAT,
        "event": { "world": target.world, "area": target.area, "name": target.name },
        "from": target.spec(),
        "records": records_json(&records),
        "tail": hex(&tail),
        "texts": {},
        "game_texts": texts,
        "notes": "",
    }))
}

/// The commands of a new, empty scene of `frames` event frames (30 a
/// second) in room `area` of `world`: its name, the room, one camera
/// looking at the middle of the room and its one cut, the start and the
/// end.
pub fn blank_commands(world: &str, area: u8, name: &str, frames: i16) -> Vec<Command> {
    use data::event_script::{CameraData, CameraKey};
    let key = |value: f32| {
        vec![CameraKey {
            interpolation: 2,
            time: 0,
            value,
            tangent_in: 0.,
            tangent_out: 0.,
        }]
    };
    vec![
        Command::Project {
            memory: 0,
            version: 0,
            camera_type: 0,
            name: format!("{world}_event_{name}"),
        },
        Command::Map {
            world: world.to_owned(),
            place: i16::from(area),
        },
        Command::CameraData(CameraData {
            id: 0,
            channels: [
                key(0.),
                key(150.),
                key(-500.),
                key(0.),
                key(100.),
                key(0.),
                key(0.),
                key(40.),
            ],
        }),
        Command::Setup,
        Command::Start {
            fade_in: 0,
            field_02: 0,
        },
        Command::Camera {
            camera: 0,
            start: 0,
            end: frames,
            field_06: 0,
        },
        Command::EndFrame {
            frame: frames,
            field_02: 0,
        },
    ]
}

/// A new file: an empty scene (`blank_commands`) named `name` in the
/// Studio, for entry `event` of room `area` of `world`.
pub fn blank(name: &str, target: &Target) -> Value {
    let records: Vec<Record> = blank_commands(&target.world, target.area, &target.name, 300)
        .into_iter()
        .map(|command| Record {
            command,
            bytes: None,
        })
        .collect();
    json!({
        "name": name,
        "format": FORMAT,
        "event": { "world": target.world, "area": target.area, "name": target.name },
        "from": Value::Null,
        "records": records_json(&records),
        "tail": "00000000",
        "texts": {},
        "game_texts": {},
        "notes": "",
    })
}

/// The subtitle texts the mod writes, by message id.
pub fn texts(v: &Value) -> Vec<(u16, String)> {
    let mut out: Vec<(u16, String)> = v
        .get("texts")
        .and_then(Value::as_object)
        .map(|m| {
            m.iter()
                .filter_map(|(id, t)| Some((id.parse().ok()?, t.as_str()?.to_owned())))
                .collect()
        })
        .unwrap_or_default();
    out.sort();
    out
}

/// A motion of the mod's own that the scene's Animation records name: an
/// animation made in another program, put on a game character's skeleton
/// and kept in the mod as a game motion (`crate::person::game_motion`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OwnMotion {
    /// The name the scene's Animation records play it by (`anm_own/dance`).
    pub name: String,
    /// The game's path it is read at
    /// (`anm/us/own/H_EX510/dance.anb`: the name under the actor's).
    pub path: String,
    /// The motion's file in the mod (`create/cutscenes/motions/x.anb`).
    pub file: String,
}

/// The folder of a mod's own motions for its game cutscenes.
pub const MOTIONS: &str = "create/cutscenes/motions";

/// The file's own motions (its `motions` list), those that are whole.
pub fn motions(v: &Value) -> Vec<OwnMotion> {
    let text = |m: &Value, key: &str| m.get(key).and_then(Value::as_str).map(str::to_owned);
    v.get("motions")
        .and_then(Value::as_array)
        .map(|list| {
            list.iter()
                .filter_map(|m| {
                    Some(OwnMotion {
                        name: text(m, "name")?,
                        path: text(m, "path")?,
                        file: text(m, "file")?,
                    })
                })
                .collect()
        })
        .unwrap_or_default()
}

/// What is wrong with a game cutscene file, in plain words.
pub fn problems(v: &Value) -> Vec<Problem> {
    let mut out = Vec::new();
    match target(v) {
        None => out.push(Problem::new(
            "event",
            "does not say which room and event name the scene is",
            "{ \"world\": \"tt\", \"area\": 4, \"name\": \"m001\" }",
        )),
        Some(t) => {
            if !crate::scene::WORLDS.contains(&t.world.as_str()) {
                out.push(Problem::new(
                    "event.world",
                    &format!("is \"{}\", which is no world of the game", t.world),
                    "a world's two letters, like \"tt\"",
                ));
            }
            if t.area > 99 {
                out.push(Problem::new("event.area", "is over 99", "a room's number"));
            }
            if t.name.is_empty() || t.name.len() > NAME_MAX || !t.name.is_ascii() {
                out.push(Problem::new(
                    "event.name",
                    &format!("is \"{}\"", t.name),
                    "a name of one to four letters or digits, like \"m001\"",
                ));
            }
        }
    }
    match records(v) {
        Err((i, why)) => out.push(Problem::new(
            &format!("records[{i}]"),
            &format!("cannot be read ({why})"),
            "a record as the Studio writes it",
        )),
        Ok(records) => {
            for (i, r) in records.iter().enumerate() {
                if let Err(e) = r.encode() {
                    out.push(Problem::new(
                        &format!("records[{i}]"),
                        &format!("cannot be written ({e})"),
                        "values the game's record can hold",
                    ));
                }
            }
            if !records
                .iter()
                .any(|r| matches!(r.command, Command::EndFrame { .. }))
            {
                out.push(Problem::new(
                    "records",
                    "have no end frame, so the scene would never end",
                    "an EndFrame record",
                ));
            }
        }
    }
    let listed = v
        .get("motions")
        .and_then(Value::as_array)
        .map_or(0, Vec::len);
    let whole = motions(v);
    if whole.len() != listed {
        out.push(Problem::new(
            "motions",
            "has an entry without its name, path or file",
            "{ \"name\": \"anm_own/dance\", \"path\": \"anm/us/own/H_EX510/dance.anb\", \"file\": \"create/cutscenes/motions/dance.anb\" }",
        ));
    }
    for (i, m) in whole.iter().enumerate() {
        let inside = |p: &str| !p.contains("..") && !p.contains('\\') && !p.starts_with('/');
        if !(m.path.starts_with("anm/") && m.path.ends_with(".anb") && inside(&m.path)) {
            out.push(Problem::new(
                &format!("motions[{i}].path"),
                &format!("is \"{}\"", m.path),
                "a motion's path in the game, like \"anm/us/own/H_EX510/dance.anb\"",
            ));
        }
        if !(m.file.starts_with(&format!("{MOTIONS}/"))
            && m.file.ends_with(".anb")
            && inside(&m.file))
        {
            out.push(Problem::new(
                &format!("motions[{i}].file"),
                &format!("is \"{}\"", m.file),
                "a motion file of the mod, like \"create/cutscenes/motions/dance.anb\"",
            ));
        }
    }
    for (id, text) in texts(v) {
        let (_, missing) = crate::scene::game_text(&text);
        if !missing.is_empty() {
            out.push(Problem::new(
                &format!("texts.{id}"),
                &format!(
                    "has characters the game's font has not got: {}",
                    missing.iter().collect::<String>()
                ),
                "letters, digits and the usual marks",
            ));
        }
    }
    out
}

/// What the game must have for the scene: its room's archive (whose
/// entry it replaces or joins) and every motion file and voice it plays.
/// Paths of the installed game.
pub fn needs(v: &Value) -> Vec<String> {
    let mut out = Vec::new();
    if let Some(t) = target(v) {
        out.push(t.ard_path());
    }
    let Ok(records) = records(v) else {
        return out;
    };
    for r in &records {
        if let Command::Voices(list) = &r.command {
            for voice in list {
                out.push(format!("voice/us/event/{}.win32.scd", voice.name));
            }
        }
    }
    out.sort();
    out.dedup();
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn target() -> Target {
        Target {
            world: "tt".into(),
            area: 4,
            name: "m001".into(),
        }
    }

    #[test]
    fn a_blank_scene_is_a_script_the_game_reads() {
        let v = blank("New", &target());
        assert!(is_game(&v));
        assert!(problems(&v).is_empty(), "{:?}", problems(&v));
        let bytes = script(&v).unwrap();
        let commands = data::event_script::read(&bytes).unwrap();
        assert_eq!(commands, blank_commands("tt", 4, "m001", 300));
    }

    #[test]
    fn an_opened_entry_writes_back_byte_for_byte() {
        let records: Vec<Vec<u8>> = blank_commands("tt", 4, "m001", 90)
            .iter()
            .map(|c| event_script_write::encode(c).unwrap())
            .collect();
        let mut entry = event_script_write::write(&records, &[]);
        entry.extend_from_slice(&[0xaa, 0xbb, 0, 0]);
        let v = from_game("Opened", &target(), &entry, &[(7, "Hi".into())]).unwrap();
        assert_eq!(script(&v).unwrap(), entry);
        assert_eq!(v["game_texts"]["7"], "Hi");
        assert_eq!(needs(&v), vec!["ard/us/tt04.ard".to_owned()]);
    }

    #[test]
    fn a_bad_name_and_a_missing_end_are_said() {
        let mut v = blank("New", &target());
        v["event"]["name"] = json!("toolong");
        v["records"] = json!([]);
        let fields: Vec<String> = problems(&v).into_iter().map(|p| p.field).collect();
        assert!(fields.contains(&"event.name".to_owned()));
        assert!(fields.contains(&"records".to_owned()));
    }
}

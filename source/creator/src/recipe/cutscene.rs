//! A made cutscene recipe, `create/cutscenes/<slug>.json` (Mythril Studio's
//! Cutscene Maker writes it; `crate::scene` reads it at a frame): read as
//! the game plays it, and what is wrong with it in plain words. What needs
//! the installed game or the mod's own files (a model that is not there, a
//! sound file the mod lacks) is checked by the caller with `needs`.
//! [rewrite design: the original has no such recipes]
//!
//! ```json
//! {
//!   "name": "Meeting", "format": 1, "length": 600,
//!   "stage": { "map": { "world": "tt", "area": 4 } },
//!   "plays": { "enter": { "world": "tt", "area": 4, "once": true,
//!                         "from": { "world": "tt", "area": 2 } },
//!              "replace": "tt:19:613" },
//!   "tracks": [ { "id": 1, "kind": "camera", "keys": { ... } }, ... ]
//! }
//! ```
use super::Problem;
use crate::scene::{self, Kind, Motion, Sound};
use serde_json::Value;

/// The scene a recipe holds, brought up as the Studio opens it
/// (`scene::upgrade`), or what keeps it from being read at all.
pub fn read(text: &[u8]) -> Result<Value, Problem> {
    let text = text.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(text);
    let v: Value = serde_json::from_slice(text)
        .map_err(|e| Problem::new("", &format!("is not valid JSON ({e})"), "one { ... } block"))?;
    if !v.is_object() {
        return Err(Problem::new(
            "",
            "is not a { ... } block",
            "one { ... } block",
        ));
    }
    let format = v.get("format").and_then(Value::as_u64).unwrap_or(1);
    if format > scene::FORMAT {
        return Err(Problem::new(
            "format",
            &format!("is {format}, made by a newer Studio than this game reads"),
            &format!("a scene of format {} or older", scene::FORMAT),
        ));
    }
    Ok(scene::upgrade(&v))
}

/// Something a scene needs from outside itself.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Need {
    /// A file of the installed game (a model, a motion set or motion, a
    /// voice, bank or music, a room's map).
    Game { field: String, path: String },
    /// A file of the mod (its own sound or animation).
    Mod { field: String, path: String },
    /// One of the game's own scenes (`<world>:<area>:<event name>`).
    Event { field: String, event: String },
}

/// What is wrong with a scene read by `read`, in plain words.
pub fn problems(v: &Value) -> Vec<Problem> {
    let mut out = Vec::new();
    let tracks = scene::tracks(v);
    let mut ids = Vec::new();
    for (ti, t) in tracks.iter().enumerate() {
        let at = |rest: &str| format!("tracks[{ti}]{rest}");
        let name = scene::name_of(t);
        let id = scene::id_of(t);
        if id == 0 || ids.contains(&id) {
            out.push(Problem::new(
                &at(".id"),
                &format!("of {name} is missing or used twice"),
                "a whole number of its own",
            ));
        }
        ids.push(id);
        let Some(kind) = scene::kind_of(t) else {
            out.push(Problem::new(
                &at(".kind"),
                &format!("of {name} is not a kind of track"),
                "camera, shots, actor, prop, audio, subtitles, effect or screen",
            ));
            continue;
        };
        if let Some((to, _)) = scene::attach_of(t)
            && !scene::track(v, to)
                .and_then(scene::kind_of)
                .is_some_and(|k| matches!(k, Kind::Actor | Kind::Prop))
        {
            out.push(Problem::new(
                &at(".attach.to"),
                &format!("{name} is attached to track {to}, which is no actor or prop"),
                "an actor's or a prop's id, or no attach",
            ));
        }
        match kind {
            Kind::Actor | Kind::Prop => {
                if t.get("model")
                    .and_then(Value::as_str)
                    .is_none_or(str::is_empty)
                {
                    out.push(Problem::new(
                        &at(".model"),
                        &format!("{name} has no model"),
                        "a model of the game, like \"obj/P_EX100.mdlx\"",
                    ));
                }
                for (ci, c) in scene::clips(t, "clips").iter().enumerate() {
                    let field = at(&format!(".clips[{ci}]"));
                    match scene::motion_of(t, c) {
                        None => out.push(Problem::new(
                            &format!("{field}.animation"),
                            &format!("an animation clip of {name} plays nothing"),
                            "a motion number, { \"event\": ... } or { \"imported\": ... }",
                        )),
                        Some(Motion::Set(set, _)) if set.is_empty() => out.push(Problem::new(
                            &format!("{field}.animation"),
                            &format!("an animation clip of {name} plays a motion number, but {name} has no motion set"),
                            "the actor's \"set\", like \"obj/P_EX100.mset\"",
                        )),
                        Some(Motion::Imported { file, .. })
                            if !(file.to_ascii_lowercase().ends_with(".glb")
                                || file.to_ascii_lowercase().ends_with(".gltf")) =>
                        {
                            out.push(Problem::new(
                                &format!("{field}.animation"),
                                &format!("{name} plays {file}; the game reads only .glb or .gltf animations"),
                                "the animation saved as .glb",
                            ))
                        }
                        _ => {}
                    }
                    if scene::frames(c).is_none() {
                        out.push(frames_problem(&field, &name));
                    }
                }
                // Its looks: at an actor of the scene, or a point.
                for (ci, c) in scene::clips(t, "looks").iter().enumerate() {
                    let field = at(&format!(".looks[{ci}]"));
                    match scene::look::target_of(c) {
                        None => out.push(Problem::new(
                            &format!("{field}.target"),
                            &format!("a look of {name} looks at nothing"),
                            "{ \"actor\": <track id> } or { \"point\": [x, y, z] }",
                        )),
                        Some(scene::look::Target::Actor(to))
                            if scene::track(v, to).is_none_or(|a| {
                                !matches!(scene::kind_of(a), Some(Kind::Actor | Kind::Prop))
                            }) =>
                        {
                            out.push(Problem::new(
                                &format!("{field}.target"),
                                &format!("a look of {name} looks at track {to}, which is no actor"),
                                "the id of an actor or prop of the scene",
                            ))
                        }
                        _ => {}
                    }
                    if scene::frames(c).is_none() {
                        out.push(frames_problem(&field, &name));
                    }
                }
            }
            Kind::Shots => {
                for (ci, c) in scene::clips(t, "clips").iter().enumerate() {
                    let field = at(&format!(".clips[{ci}]"));
                    if scene::frames(c).is_none() {
                        out.push(frames_problem(&field, &name));
                    }
                    match c.get("camera").and_then(Value::as_u64) {
                        None => out.push(Problem::new(
                            &format!("{field}.camera"),
                            &format!("shot {} looks through no camera", ci + 1),
                            "a camera's id",
                        )),
                        Some(cam)
                            if scene::track(v, cam).and_then(scene::kind_of)
                                != Some(Kind::Camera) =>
                        {
                            out.push(Problem::new(
                                &format!("{field}.camera"),
                                &format!(
                                    "shot {} looks through track {cam}, which is not a camera",
                                    ci + 1
                                ),
                                "a camera's id",
                            ))
                        }
                        _ => {}
                    }
                }
            }
            Kind::Audio => {
                for (ci, c) in scene::clips(t, "clips").iter().enumerate() {
                    let field = at(&format!(".clips[{ci}]"));
                    if scene::frames(c).is_none() {
                        out.push(frames_problem(&field, &name));
                    }
                    if scene::sound_of(c).is_none() {
                        out.push(Problem::new(
                            &format!("{field}.source"),
                            &format!("a sound clip of {name} has no sound"),
                            "{ \"voice\" }, { \"bank\", \"number\" }, { \"music\" } or { \"file\" }",
                        ));
                    }
                }
            }
            Kind::Subtitles => {
                for (ci, c) in scene::clips(t, "clips").iter().enumerate() {
                    let field = at(&format!(".clips[{ci}]"));
                    if scene::frames(c).is_none() {
                        out.push(frames_problem(&field, &name));
                    }
                    let words = scene::subtitle_line(
                        c.get("speaker").and_then(Value::as_str).unwrap_or(""),
                        c.get("text").and_then(Value::as_str).unwrap_or(""),
                    );
                    let (_, missing) = scene::game_text(&words);
                    if !missing.is_empty() {
                        let list: String = missing.iter().collect();
                        out.push(Problem::new(
                            &format!("{field}.text"),
                            &format!("the subtitle \"{words}\" has characters the game cannot show ({list})"),
                            "letters, numbers and common marks",
                        ));
                    }
                }
            }
            _ => {}
        }
    }
    let p = scene::plays(v);
    if v.get("plays")
        .and_then(|p| p.get("enter"))
        .is_some_and(|e| !e.is_null())
        && p.enter.as_ref().is_none_or(|e| !e.room.world_ok())
    {
        out.push(Problem::new(
            "plays.enter",
            "names no room",
            "{ \"world\": \"tt\", \"area\": 4 }, or a made world by its own name",
        ));
    }
    if v.get("plays")
        .and_then(|p| p.get("enter"))
        .and_then(|e| e.get("from"))
        .is_some_and(|f| !f.is_null())
        && p.enter
            .as_ref()
            .is_none_or(|e| e.from.as_ref().is_none_or(|f| !f.world_ok()))
    {
        out.push(Problem::new(
            "plays.enter.from",
            "names no room",
            "{ \"world\": \"tt\", \"area\": 2 }: the room the player comes from",
        ));
    }
    if let Some(r) = &p.replace
        && scene::event_parts(r).is_none()
    {
        out.push(Problem::new(
            "plays.replace",
            &format!("\"{r}\" is not one of the game's scenes"),
            "<world>:<area>:<event name>, like \"tt:19:613\"",
        ));
    }
    let map = v.get("stage").and_then(|s| s.get("map"));
    if map.is_some_and(|m| !m.is_null()) && scene::stage_map(v).is_none_or(|r| !r.world_ok()) {
        out.push(Problem::new(
            "stage.map",
            "names no room",
            "{ \"world\": \"tt\", \"area\": 4 }, a made world by its own name, or null for the plain floor",
        ));
    }
    out
}

fn frames_problem(field: &str, name: &str) -> Problem {
    Problem::new(
        &format!("{field}.frames"),
        &format!("a clip of {name} has no first and last frame"),
        "[first, last]",
    )
}

/// The rooms of made worlds the scene names (`stage.map`, `plays.enter` and
/// its `from`), each with its field: the mod must have them.
pub fn rooms(v: &Value) -> Vec<(&'static str, scene::Room)> {
    let p = scene::plays(v);
    let from = p.enter.as_ref().and_then(|e| e.from.clone());
    [
        ("stage.map", scene::stage_map(v)),
        ("plays.enter", p.enter.map(|e| e.room)),
        ("plays.enter.from", from),
    ]
    .into_iter()
    .filter_map(|(field, room)| Some((field, room.filter(|r| !r.of_game() && r.world_ok())?)))
    .collect()
}

/// The files and scenes a scene needs, for the caller to look for.
pub fn needs(v: &Value) -> Vec<Need> {
    let mut out = Vec::new();
    let game = |out: &mut Vec<Need>, field: String, path: &str| {
        if !path.is_empty()
            && !out
                .iter()
                .any(|n| matches!(n, Need::Game { path: p, .. } if p == path))
        {
            out.push(Need::Game {
                field,
                path: path.to_owned(),
            });
        }
    };
    for (ti, t) in scene::tracks(v).iter().enumerate() {
        let at = |rest: &str| format!("tracks[{ti}]{rest}");
        // (A .glb model, a Birth by Sleep scene's actor, is the mod's own.)
        match t.get("model").and_then(Value::as_str) {
            Some(m) if scene::glb::is_glb(m) => out.push(Need::Mod {
                field: at(".model"),
                path: m.to_owned(),
            }),
            Some(m) => game(&mut out, at(".model"), m),
            None => {}
        }
        for (ci, c) in scene::clips(t, "clips").iter().enumerate() {
            let field = at(&format!(".clips[{ci}]"));
            match scene::motion_of(t, c) {
                Some(Motion::Set(set, _)) => game(&mut out, format!("{field}.animation"), &set),
                Some(Motion::Anb(p)) => game(&mut out, format!("{field}.animation"), &p),
                Some(Motion::Imported { file, .. }) => out.push(Need::Mod {
                    field: format!("{field}.animation"),
                    path: file,
                }),
                None => {}
            }
            match scene::sound_of(c).filter(|_| scene::kind_of(t) == Some(Kind::Audio)) {
                Some(Sound::Voice(p) | Sound::Bank(p, _) | Sound::Music(p)) => {
                    game(&mut out, format!("{field}.source"), &p)
                }
                Some(Sound::File(p)) => out.push(Need::Mod {
                    field: format!("{field}.source"),
                    path: p,
                }),
                None => {}
            }
        }
    }
    for (ti, t) in scene::tracks(v).iter().enumerate() {
        if scene::kind_of(t) == Some(Kind::Effect)
            && let Some(f) = t.get("file").and_then(Value::as_str)
        {
            game(&mut out, format!("tracks[{ti}].file"), f);
        }
    }
    if let Some(p) = scene::picture::picture(v) {
        out.push(Need::Mod {
            field: "picture".into(),
            path: p.to_owned(),
        });
    }
    // The pictures laid over the screen (`scene::moving`).
    for (ti, t) in scene::tracks(v).iter().enumerate() {
        for (ci, c) in scene::clips(t, "clips").iter().enumerate() {
            if scene::kind_of(t) == Some(Kind::Screen)
                && let Some(f) = scene::moving::file_of(c)
            {
                out.push(Need::Mod {
                    field: format!("tracks[{ti}].clips[{ci}].file"),
                    path: f.to_owned(),
                });
            }
        }
    }
    // A room of the game is looked for in the game; a made world's room is
    // the mod's own (`rooms` names them for who reads the mod).
    if let Some(r) = scene::stage_map(v).filter(scene::Room::of_game) {
        game(&mut out, "stage.map".into(), &r.map_path());
    }
    let p = scene::plays(v);
    if let Some(e) = &p.enter {
        if e.room.of_game() {
            game(&mut out, "plays.enter".into(), &e.room.map_path());
        }
        if let Some(f) = e.from.as_ref().filter(|f| f.of_game()) {
            game(&mut out, "plays.enter.from".into(), &f.map_path());
        }
    }
    if let Some(r) = p.replace.filter(|r| scene::event_parts(r).is_some()) {
        out.push(Need::Event {
            field: "plays.replace".into(),
            event: r,
        });
    }
    out
}

/// A need that is not met, in plain words.
pub fn missing(need: &Need) -> Problem {
    match need {
        Need::Game { field, path } => Problem::new(
            field,
            &format!("names {path}, which is not in the installed game"),
            "a file the game has",
        ),
        Need::Mod { field, path } => Problem::new(
            field,
            &format!("names {path}, which is not in the mod"),
            "a file inside the mod, like \"cutscenes/audio/line.ogg\"",
        ),
        Need::Event { field, event } => Problem::new(
            field,
            &format!("names {event}, which is not one of the game's scenes"),
            "<world>:<area>:<event name> of a scene the game has",
        ),
    }
}

/// The schema of a scene recipe (the Studio writes it; people may too).
pub const SCHEMA: &str = r##"{
  "$schema": "https://json-schema.org/draft/2020-12/schema",
  "title": "Made cutscene (create/cutscenes/<name>.json)",
  "type": "object",
  "properties": {
    "name": { "type": "string" },
    "format": { "type": "integer", "minimum": 1, "maximum": 1 },
    "length": { "type": "number", "exclusiveMinimum": 0, "description": "frames, 60 a second" },
    "notes": { "type": "string" },
    "where": { "type": "string" },
    "stage": { "type": "object", "properties": {
      "map": { "oneOf": [ { "type": "null" }, { "$ref": "#/$defs/room" } ] },
      "floor": { "type": "boolean", "description": "false: the scene's own model is its ground, no plain floor" },
      "fog": { "type": "object", "required": ["colour", "near", "far"],
        "description": "the scene's own fog on its floor, actors and props (a part marked kh2_no_fog, a sky, stays clear)",
        "properties": {
          "colour": { "type": "string", "pattern": "^#[0-9a-fA-F]{6}$" },
          "near": { "type": "number", "description": "game units from the camera where the fog starts" },
          "far": { "type": "number", "description": "where it is thickest" },
          "min": { "type": "number", "minimum": 0, "maximum": 255, "description": "how much of the picture shows where the fog is thickest, 0 to 255 (0)" },
          "max": { "type": "number", "minimum": 0, "maximum": 255, "description": "how much shows where it is thinnest, 0 to 255 (255)" } } } } },
    "plays": { "type": "object", "properties": {
      "enter": { "oneOf": [ { "type": "null" }, { "allOf": [ { "$ref": "#/$defs/room" },
        { "properties": { "once": { "type": "boolean" },
          "from": { "oneOf": [ { "type": "null" }, { "$ref": "#/$defs/room" } ],
            "description": "only when the player comes from this room" } } } ] } ] },
      "replace": { "type": ["string", "null"], "pattern": "^[a-z]{2}:[0-9]{1,3}:[^:]{1,4}$" } } },
    "markers": { "type": "array", "items": { "type": "object",
      "properties": { "frame": { "type": "number" }, "name": { "type": "string" } } } },
    "next_id": { "type": "integer" },
    "picture": { "type": "string", "description": "the Theater's picture of the scene, a 256 x 144 .png in the mod" },
    "tracks": { "type": "array", "items": { "$ref": "#/$defs/track" } }
  },
  "$defs": {
    "room": { "type": "object", "required": ["world", "area"], "properties": {
      "world": { "type": "string", "minLength": 2, "maxLength": 24,
        "description": "a world of the game by its two letters, or a made world by its own name" },
      "area": { "type": "integer", "minimum": 0, "maximum": 255 } } },
    "frames": { "type": "array", "items": { "type": "number" }, "minItems": 2, "maxItems": 2 },
    "key": { "type": "object", "required": ["frame", "value"], "properties": {
      "frame": { "type": "number" },
      "value": { "oneOf": [ { "type": "number" }, { "type": "array", "items": { "type": "number" } } ] },
      "ease": { "enum": ["linear", "in", "out", "in-out", "smooth", "hold", "back", "bounce", "elastic"] },
      "long": { "type": "boolean" } } },
    "track": { "type": "object", "required": ["id", "kind"], "properties": {
      "id": { "type": "integer", "minimum": 1 },
      "kind": { "enum": ["camera", "shots", "actor", "prop", "audio", "subtitles", "effect", "screen"] },
      "name": { "type": "string" },
      "model": { "type": "string" },
      "set": { "type": "string" },
      "keys": { "type": "object", "additionalProperties": { "type": "array", "items": { "$ref": "#/$defs/key" } } },
      "clips": { "type": "array", "items": { "type": "object", "properties": { "frames": { "$ref": "#/$defs/frames" } } } },
      "faces": { "type": "array", "items": { "type": "object", "required": ["frames", "number"],
        "properties": { "frames": { "$ref": "#/$defs/frames" }, "number": { "type": "integer" } } } },
      "looks": { "type": "array", "items": { "type": "object", "required": ["frames", "target"],
        "properties": { "frames": { "$ref": "#/$defs/frames" },
          "target": { "oneOf": [
            { "type": "object", "required": ["actor"], "properties": { "actor": { "type": "integer" } } },
            { "type": "object", "required": ["point"], "properties": { "point": { "type": "array",
              "items": { "type": "number" }, "minItems": 3, "maxItems": 3 } } } ] },
          "fade_in": { "type": "number" }, "fade_out": { "type": "number" } } } },
      "attach": { "oneOf": [ { "type": "null" }, { "type": "object", "required": ["to"],
        "properties": { "to": { "type": "integer" }, "bone": { "type": "integer" } } } ] } } }
  }
}"##;

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// A scene with a shot through no camera, a model-less actor and a
    /// subtitle the game cannot show says so; a sound file and the scene it
    /// replaces are needs; a newer format is not read.
    #[test]
    fn a_scene_says_what_is_wrong() {
        let v = read(
            json!({ "name": "Test", "tracks": [
                { "id": 1, "kind": "camera" },
                { "id": 2, "kind": "shots", "clips": [{ "frames": [0, 60] },
                    { "frames": [60, 90], "camera": 3 }] },
                { "id": 3, "kind": "actor", "name": "Sora", "clips": [
                    { "animation": 0, "frames": [0, 10] }] },
                { "id": 4, "kind": "audio", "clips": [
                    { "frames": [0, 30], "source": { "file": "cutscenes/audio/a.ogg" } }] },
                { "id": 5, "kind": "subtitles", "clips": [
                    { "frames": [0, 30], "text": "Hi ☃" }] }],
                "plays": { "replace": "tt:19:613" } })
            .to_string()
            .as_bytes(),
        )
        .unwrap();
        let words: Vec<String> = problems(&v).iter().map(Problem::sentence).collect();
        let has = |w: &str| words.iter().any(|s| s.contains(w));
        assert!(has("shot 1 looks through no camera"), "{words:?}");
        assert!(has("shot 2 looks through track 3, which is not a camera"));
        assert!(has("Sora has no model"));
        assert!(has("Sora has no motion set"));
        assert!(has("cannot show (☃)"));
        assert_eq!(words.len(), 5, "{words:?}");
        let n = needs(&v);
        assert!(n.contains(&Need::Mod {
            field: "tracks[3].clips[0].source".into(),
            path: "cutscenes/audio/a.ogg".into()
        }));
        assert!(
            n.iter()
                .any(|x| matches!(x, Need::Event { event, .. } if event == "tt:19:613"))
        );
        assert!(read(br#"{ "format": 9 }"#).is_err());
        assert!(serde_json::from_str::<Value>(SCHEMA).is_ok());
    }
}

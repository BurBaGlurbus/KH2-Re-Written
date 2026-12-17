//! An enemy recipe's attack pattern (Mythril Studio's Pattern step): its
//! `pattern` block, read and checked, and the change it makes to the
//! enemy's model file (`data::enemy_pattern`, written into the installed
//! script when the mod is applied, so the mod holds only the pattern).
//! [rewrite design: the original has no such tool]
//!
//! `"pattern": { "model": "M_EX020", "steps": [...], "approach": ..., "when_hit": ... }`:
//! `model` is the enemy's model (`obj/<model>.mdlx`, whose script it
//! changes); the rest is `data::enemy_pattern`'s.
//!
//! A new enemy's recipe (`"new": true`) may also have
//! `"object": { "id": 3000, "like": 302 }`: an object of its own, a copy of
//! the game's object `like`, that a room holds as `"object": 3000`. It
//! fights with the recipe's own row and, when the recipe has a pattern,
//! with that pattern in its own copy of the script; the game's enemies of
//! that model stay as they are (`data::enemy_pattern::Made`).
use crate::recipe::Problem;
use data::enemy_pattern::{self, Pattern};
use data::mod_files::{Change, Source};
use serde_json::Value;

/// A recipe's pattern: the model and the pattern (None without one).
pub fn read(recipe: &Value) -> Result<Option<(String, Pattern)>, Problem> {
    let Some(p) = recipe.get("pattern").filter(|p| !p.is_null()) else {
        return Ok(None);
    };
    let model = p
        .get("model")
        .and_then(Value::as_str)
        .filter(|m| {
            !m.is_empty()
                && m.len() <= 32
                && m.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
        })
        .ok_or_else(|| Problem::new("pattern.model", "is not a model's name", "\"M_EX020\""))?
        .to_owned();
    let pattern = enemy_pattern::read(p).map_err(|why| {
        let (field, what) = why.split_once(' ').unwrap_or(("pattern", why.as_str()));
        Problem::new(field, what, "a step list as docs/creator-kit.md shows")
    })?;
    Ok(Some((model, pattern)))
}

/// A new enemy's own object (None without an `object` block).
pub fn made(recipe: &Value) -> Result<Option<enemy_pattern::Made>, Problem> {
    let Some(o) = recipe.get("object").filter(|o| !o.is_null()) else {
        return Ok(None);
    };
    let number = |v: Option<&Value>, field: &str, range: [u64; 2], want: &str| {
        v.and_then(Value::as_u64)
            .filter(|n| (range[0]..=range[1]).contains(n))
            .ok_or_else(|| Problem::new(field, "is not such a number", want))
    };
    if !recipe.get("new").and_then(Value::as_bool).unwrap_or(false) {
        return Err(Problem::new(
            "object",
            "is for a new enemy only",
            "\"new\": true with a base and a row of its own",
        ));
    }
    let most = u64::from(enemy_pattern::MOST_OBJECT);
    let object = number(
        o.get("id"),
        "object.id",
        [1, most],
        "an object id the game does not use, such as 3000",
    )?;
    let like = number(
        o.get("like"),
        "object.like",
        [1, most],
        "the game's object it copies (kh2create list objects)",
    )?;
    if object == like {
        return Err(Problem::new(
            "object.id",
            "is the object it copies",
            "an id of its own",
        ));
    }
    let base = number(
        recipe.get("base"),
        "base",
        [0, 0xffff],
        "the game's row it is based on",
    )?;
    let row = number(
        recipe
            .get("records")
            .and_then(|r| r.get(0))
            .and_then(|r| r.get("Id")),
        "records[0].Id",
        [0, 0xffff],
        "the new enemy's own row",
    )?;
    Ok(Some(enemy_pattern::Made {
        object: object as u32,
        like: like as u32,
        base: base as u16,
        row: row as u16,
        pattern: read(recipe)?.map(|(_, p)| p),
    }))
}

/// The change a recipe's pattern or own object makes. With an object of
/// its own: the object table, with that object in it (its pattern goes
/// into its own copy of the script as the game makes it). Else, with a
/// pattern: its model file, and the pattern written into that file's
/// script when the mod is applied.
pub fn edit(recipe: &Value, what: &str) -> Result<Option<(String, Change)>, Problem> {
    if let Some(m) = made(recipe)? {
        let text = serde_json::json!({
            "object": m.object,
            "like": m.like,
            "base": m.base,
            "row": m.row,
            "pattern": recipe.get("pattern").cloned().unwrap_or(Value::Null),
        })
        .to_string();
        return Ok(Some((
            "00objentry.bin".to_owned(),
            Change::MadeEnemy(Source::Made {
                name: what.to_owned(),
                bytes: std::sync::Arc::new(text.into_bytes()),
            }),
        )));
    }
    let Some((model, _)) = read(recipe)? else {
        return Ok(None);
    };
    let text = recipe
        .get("pattern")
        .map(Value::to_string)
        .unwrap_or_default();
    Ok(Some((
        format!("obj/{model}.mdlx"),
        Change::EnemyPattern(Source::Made {
            name: what.to_owned(),
            bytes: std::sync::Arc::new(text.into_bytes()),
        }),
    )))
}

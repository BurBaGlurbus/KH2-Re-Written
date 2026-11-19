//! Recipes that change what the game already has, made in the Mythril
//! Workshop's Studio: an item's numbers, name and description
//! (`create/items/<name>.json`, the Keyblade and item editor) and texts of a
//! message file (`create/text/<name>.json`, the text and menu editor).
//!
//! The game reads them as the same changes an OpenKH mod's `listpatch`
//! (`item`) and `kh2msg` make (`lists` and `messages`), so nothing new is
//! asked of the game's readers. The Studio writes the game's own values
//! into each recipe (`game`), so a recipe changes only what it names and
//! keeps the rest as the game has it. [rewrite design: the original has no
//! such tool]
//!
//! ```json
//! { "name": "Brave Key", "item": 41, "description": "A key that ...",
//!   "stats": { "strength": 5, "magic": 3, "ability": 410, "ap": 0 },
//!   "game": { "stat": 1, "name_text": 18000, "description_text": 18001,
//!             "row": [1, 0, 3, 1, 0, 0, 0, 100, 100, 100, 100, 0, 100, 0] } }
//! ```
//!
//! ```json
//! { "name": "Menu wording", "file": "sys",
//!   "texts": [ { "id": 18000, "text": "Strike", "was": "Attack" } ] }
//! ```
use crate::recipe::Problem;
use serde_json::Value;

pub const ITEMS: &str = "create/items";
pub const TEXTS: &str = "create/text";

/// The item table's numbers row, field by field, as OpenKH names them
/// (`Stats` of the `item` list): the order of `game.row`.
pub const STAT_FIELDS: [&str; 14] = [
    "Id",
    "Ability",
    "Attack",
    "Magic",
    "Defense",
    "AbilityPoints",
    "Unknown08",
    "FireResistance",
    "IceResistance",
    "LightningResistance",
    "DarkResistance",
    "Unknown0d",
    "GeneralResistance",
    "Unknown",
];

/// The recipe's plain names for the numbers it can change, and the field.
pub const STAT_NAMES: [(&str, &str, i64); 4] = [
    ("strength", "Attack", 255),
    ("magic", "Magic", 255),
    ("ability", "Ability", 65535),
    ("ap", "AbilityPoints", 255),
];

/// The message files a text recipe can change (`msg/us/<file>.bar`).
pub const TEXT_FILES: [&str; 1] = ["sys"];

/// What an item recipe changes, ready for the game.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ItemChange {
    pub name: String,
    /// The numbers row as it is to be, by `STAT_FIELDS`, when any number
    /// changes.
    pub row: Option<Vec<i64>>,
    /// Message id and text, for `msg/us/sys.bar`.
    pub texts: Vec<(u16, String)>,
}

/// What a text recipe changes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextChange {
    pub name: String,
    pub file: String,
    pub texts: Vec<(u16, String)>,
}

fn read_json(text: &[u8]) -> Result<Value, Problem> {
    let text = text.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(text);
    let value: Value = serde_json::from_slice(text).map_err(|e| Problem {
        field: String::new(),
        problem: format!("is not JSON as written ({e})"),
        expected: "a { ... } block".into(),
    })?;
    if !value.is_object() {
        return Err(problem("", "is not a { ... } block", "a { ... } block"));
    }
    Ok(value)
}

fn problem(field: &str, what: &str, expected: &str) -> Problem {
    Problem {
        field: field.into(),
        problem: what.into(),
        expected: expected.into(),
    }
}

fn whole(value: &Value, field: &str, most: i64) -> Result<i64, Problem> {
    value
        .as_i64()
        .filter(|n| (0..=most).contains(n))
        .ok_or_else(|| {
            problem(
                field,
                "is not a whole number in range",
                &format!("0 to {most}"),
            )
        })
}

fn text_of(value: &Value, field: &str) -> Result<String, Problem> {
    let text = value
        .as_str()
        .ok_or_else(|| problem(field, "is not text", "text in quotes"))?;
    if text.chars().count() > 400 {
        return Err(problem(field, "is too long", "at most 400 characters"));
    }
    Ok(text.to_owned())
}

/// An item recipe as written.
pub fn item(text: &[u8]) -> Result<ItemChange, Problem> {
    let v = read_json(text)?;
    let game = v.get("game").filter(|g| g.is_object()).ok_or_else(|| {
        problem(
            "game",
            "is missing",
            "the game's own values, which the Studio writes",
        )
    })?;
    let mut texts = Vec::new();
    let name = match v.get("name") {
        Some(n) => text_of(n, "name")?,
        None => String::new(),
    };
    let mut message = |key: &str, field: &str| -> Result<(), Problem> {
        if let (Some(value), Some(id)) = (v.get(key), game.get(field)) {
            let id = whole(id, &format!("game.{field}"), 0x7fff)? as u16;
            texts.push((id, text_of(value, key)?));
        }
        Ok(())
    };
    if !name.is_empty() {
        message("name", "name_text")?;
    }
    message("description", "description_text")?;
    let row = match v
        .get("stats")
        .filter(|s| s.as_object().is_some_and(|m| !m.is_empty()))
    {
        None => None,
        Some(stats) => {
            let row = game
                .get("row")
                .and_then(Value::as_array)
                .filter(|r| r.len() == STAT_FIELDS.len())
                .ok_or_else(|| {
                    problem(
                        "game.row",
                        "is missing or the wrong length",
                        "the game's 14 numbers",
                    )
                })?;
            let mut row: Vec<i64> = row
                .iter()
                .enumerate()
                .map(|(i, n)| whole(n, &format!("game.row[{i}]"), 65535))
                .collect::<Result<_, _>>()?;
            for (key, value) in stats.as_object().into_iter().flatten() {
                let Some((_, field, most)) = STAT_NAMES.iter().find(|(n, ..)| n == key) else {
                    return Err(problem(
                        &format!("stats.{key}"),
                        "is not a number the item editor knows",
                        "strength, magic, ability or ap",
                    ));
                };
                let at = STAT_FIELDS.iter().position(|f| f == field).unwrap_or(0);
                row[at] = whole(value, &format!("stats.{key}"), *most)?;
            }
            Some(row)
        }
    };
    if row.is_none() && texts.is_empty() {
        return Err(problem(
            "",
            "changes nothing",
            "a new name, description or number",
        ));
    }
    Ok(ItemChange { name, row, texts })
}

/// A text recipe as written.
pub fn text(text: &[u8]) -> Result<TextChange, Problem> {
    let v = read_json(text)?;
    let file = v.get("file").and_then(Value::as_str).unwrap_or("sys");
    if !TEXT_FILES.contains(&file) {
        return Err(problem(
            "file",
            "is not a message file the editor knows",
            "sys",
        ));
    }
    let list = v
        .get("texts")
        .and_then(Value::as_array)
        .ok_or_else(|| problem("texts", "is missing", "a list of { \"id\", \"text\" }"))?;
    let mut texts = Vec::new();
    for (i, entry) in list.iter().enumerate() {
        let id = entry
            .get("id")
            .ok_or_else(|| problem(&format!("texts[{i}].id"), "is missing", "a message number"))?;
        let id = whole(id, &format!("texts[{i}].id"), 0x7fff)? as u16;
        let words = entry.get("text").unwrap_or(&Value::Null);
        texts.push((id, text_of(words, &format!("texts[{i}].text"))?));
    }
    Ok(TextChange {
        name: v
            .get("name")
            .and_then(Value::as_str)
            .unwrap_or("Text")
            .to_owned(),
        file: file.to_owned(),
        texts,
    })
}

/// A YAML double-quoted scalar.
fn quoted(text: &str) -> String {
    let mut out = String::from("\"");
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\t' => out.push_str("\\t"),
            c if c.is_control() => {}
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// Messages as OpenKH's `kh2msg` list, with the texts under `en`.
pub fn messages_yaml(texts: &[(u16, String)]) -> String {
    texts
        .iter()
        .map(|(id, text)| format!("- id: {id}\n  en: {}\n", quoted(text)))
        .collect()
}

/// An item's numbers row as OpenKH's `item` list.
pub fn stats_yaml(row: &[i64]) -> String {
    let mut out = String::from("Stats:\n");
    for (i, (field, value)) in STAT_FIELDS.iter().zip(row).enumerate() {
        out.push_str(if i == 0 { "- " } else { "  " });
        out.push_str(&format!("{field}: {value}\n"));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An item recipe of synthetic numbers keeps the game's row but for the
    /// numbers it names, and its texts become a message list.
    #[test]
    fn item_recipe_keeps_the_rest_of_the_row() {
        let recipe = br#"{ "name": "Brave \"Key\"", "item": 41,
            "stats": { "strength": 9 },
            "game": { "stat": 1, "name_text": 300, "description_text": 301,
                      "row": [1, 0, 3, 1, 0, 0, 0, 100, 100, 100, 100, 0, 100, 0] } }"#;
        let change = item(recipe).unwrap();
        assert_eq!(change.row.as_ref().unwrap()[2], 9);
        assert_eq!(change.row.as_ref().unwrap()[3], 1);
        assert_eq!(change.texts, vec![(300, "Brave \"Key\"".to_owned())]);
        assert!(messages_yaml(&change.texts).contains("en: \"Brave \\\"Key\\\"\""));
        assert!(stats_yaml(change.row.as_ref().unwrap()).starts_with("Stats:\n- Id: 1\n"));
    }
}

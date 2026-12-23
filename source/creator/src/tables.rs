//! Recipes that change what the game already has, made in KH2 Mod
//! Studio: an item's numbers, name and description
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
/// The seven resistances are the percent of the damage taken, as the game
/// has them (`player::equipment_stats`: 100 changes nothing, 80 takes a
/// fifth off, 0 lets none through).
pub const STAT_NAMES: [(&str, &str, i64); 12] = [
    ("strength", "Attack", 255),
    ("magic", "Magic", 255),
    ("defense", "Defense", 255),
    ("ability", "Ability", 65535),
    ("ap", "AbilityPoints", 255),
    ("physical", "Unknown08", 255),
    ("fire", "FireResistance", 255),
    ("blizzard", "IceResistance", 255),
    ("thunder", "LightningResistance", 255),
    ("dark", "DarkResistance", 255),
    ("neutral", "Unknown0d", 255),
    ("general", "GeneralResistance", 255),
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
    /// The item's own record (`Items` of the `item` list) as YAML, when the
    /// recipe's `entry` changes it: a potion's effect amount, the icon, the
    /// picture, a weapon's model entry. Absent in recipes made before.
    pub entry: Option<String>,
    /// A new item (a copy of `item`), made by `item_creation`, not a change
    /// to the game's own.
    pub new: bool,
}

/// The fields of an item's record a new item may change: OpenKH's name,
/// offset and width (`data::game_lists` ITEM; `data::item_table`).
pub const ENTRY_FIELDS: [(&str, usize, u8); 8] = [
    ("Flag1", 4, 1),
    ("Rank", 5, 1),
    ("ShopBuy", 0xc, 2),
    ("ShopSell", 0xe, 2),
    ("Command", 0x10, 2),
    ("Picture", 0x14, 2),
    ("Icon1", 0x16, 1),
    ("Icon2", 0x17, 1),
];

/// The numbers an item recipe's `stats` names, and their place in the
/// numbers row (`data::item_table::Stats`).
const STAT_OFFSETS: [(&str, usize); 11] = [
    ("strength", 4),
    ("magic", 5),
    ("defense", 6),
    ("ap", 7),
    ("physical", 8),
    ("fire", 9),
    ("blizzard", 0xa),
    ("thunder", 0xb),
    ("dark", 0xc),
    ("neutral", 0xd),
    ("general", 0xe),
];

/// What `item_creation` reads from an item recipe that makes a new item
/// (`"new": true`) or gives an item an ability an attack of the mod makes
/// (`"ability_made": "<its name>"`): the creation the game numbers with the
/// mod's other creations. None: the recipe only changes the game's item.
pub fn item_creation(
    mod_name: &str,
    file: &str,
    text: &[u8],
) -> Result<Option<data::creations::ItemCreation>, Problem> {
    use data::creations::{GivenAbility, ItemCreation};
    let change = item(text)?;
    let v = read_json(text)?;
    let made = match v.get("ability_made") {
        None | Some(Value::Null) => None,
        Some(name) => Some(text_of(name, "ability_made")?).filter(|n| !n.trim().is_empty()),
    };
    if !change.new && made.is_none() {
        return Ok(None);
    }
    let like = v
        .get("item")
        .ok_or_else(|| problem("item", "is missing", "the game's item it starts from"))?;
    let like = whole(like, "item", 0x7fff)? as u16;
    let mut stats = Vec::new();
    let mut ability = made.map(GivenAbility::Made);
    for (key, value) in v
        .get("stats")
        .and_then(Value::as_object)
        .into_iter()
        .flatten()
    {
        if key == "ability" {
            let id = whole(value, "stats.ability", 0x7fff)? as u16;
            // (A new item copies its base's ability: 0 takes it away.)
            if ability.is_none() && (id != 0 || change.new) {
                ability = Some(GivenAbility::Game(id));
            }
            continue;
        }
        if let Some((_, at)) = STAT_OFFSETS.iter().find(|(n, _)| n == key) {
            stats.push((*at, whole(value, &format!("stats.{key}"), 255)? as u8));
        }
    }
    let mut row = Vec::new();
    for (key, value) in v
        .get("entry")
        .and_then(Value::as_object)
        .into_iter()
        .flatten()
    {
        let Some((_, at, width)) = ENTRY_FIELDS.iter().find(|(n, ..)| n == key) else {
            if change.new {
                return Err(problem(
                    &format!("entry.{key}"),
                    "is not a field a new item may change",
                    "Flag1, Rank, ShopBuy, ShopSell, Command, Picture, Icon1 or Icon2",
                ));
            }
            continue;
        };
        let most = if *width == 1 { 255 } else { 65535 };
        row.push((
            *at,
            whole(value, &format!("entry.{key}"), most)? as u16,
            *width,
        ));
    }
    let game_text = |key: &str| {
        v.get("game")
            .and_then(|g| g.get(key))
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_owned()
    };
    let say = |key: &str| {
        v.get(key)
            .and_then(Value::as_str)
            .map(str::to_owned)
            .filter(|t| !t.trim().is_empty())
            .unwrap_or_else(|| game_text(key))
    };
    Ok(Some(ItemCreation {
        name: format!("{mod_name}: {file}"),
        owner: mod_name.to_owned(),
        system_file: "03system.bin".into(),
        message_files: crate::recipe::LANGUAGES
            .iter()
            .map(|code| format!("msg/{code}/sys.bar"))
            .collect(),
        like,
        new: change.new,
        label: say("name"),
        help: say("description"),
        row: if change.new { row } else { Vec::new() },
        stats: if change.new { stats } else { Vec::new() },
        ability,
    }))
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
                        "strength, magic, defense, ability, ap, physical, fire, blizzard, thunder, dark, neutral or general",
                    ));
                };
                let at = STAT_FIELDS.iter().position(|f| f == field).unwrap_or(0);
                row[at] = whole(value, &format!("stats.{key}"), *most)?;
            }
            Some(row)
        }
    };
    // The item's own record, whole, when it differs from the game's.
    let entry = match v.get("entry") {
        None | Some(Value::Null) => None,
        Some(entry) if Some(entry) == game.get("entry") => None,
        Some(Value::Object(map)) if map.is_empty() => None,
        Some(Value::Object(map)) => {
            let Some(Value::Object(was)) = game.get("entry") else {
                return Err(problem(
                    "game.entry",
                    "is missing",
                    "the game's own record of the item, which the Studio writes",
                ));
            };
            let mut whole = was.clone();
            for (key, value) in map {
                if !was.contains_key(key) {
                    return Err(problem(
                        &format!("entry.{key}"),
                        "is not a field of the item's record",
                        "a field of game.entry",
                    ));
                }
                whole.insert(key.clone(), value.clone());
            }
            let mut yaml = String::from(
                "Items:
",
            );
            records_yaml(&[Value::Object(whole)], "entry", &mut yaml)?;
            Some(yaml)
        }
        Some(_) => {
            return Err(problem("entry", "is not a block", "{ \"Icon1\": 1, ... }"));
        }
    };
    let new = v.get("new").and_then(Value::as_bool).unwrap_or(false);
    let made = v
        .get("ability_made")
        .and_then(Value::as_str)
        .is_some_and(|n| !n.trim().is_empty());
    if row.is_none() && texts.is_empty() && entry.is_none() && !new && !made {
        return Err(problem(
            "",
            "changes nothing",
            "a new name, description or number",
        ));
    }
    Ok(ItemChange {
        name,
        row,
        texts,
        entry,
        new,
    })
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

/// What an item recipe changes in the `item` list, as OpenKH's YAML: the
/// item's record and its numbers row, each when it changes.
pub fn item_yaml(change: &ItemChange) -> Option<String> {
    let mut out = change.entry.clone().unwrap_or_default();
    if let Some(row) = &change.row {
        out.push_str(&stats_yaml(row));
    }
    (!out.is_empty()).then_some(out)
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

// Recipes that start from a copy of one record of one of the game's tables
// (Mythril Studio's enemies, characters and forms, Drives, limits and
// summons): the whole record as the game has it, with the creator's changes
// in place, given to the game as the change an OpenKH `listpatch` of that
// table makes. [rewrite design]
//
// ```json
// { "name": "Tough Shadow", "list": "enmp",
//   "records": [ { "Id": 34, "Level": 1, "Health": [300, ...], ... } ],
//   "game":    [ { "Id": 34, "Level": 1, "Health": [100, ...], ... } ],
//   "texts":   [ { "id": 12345, "text": "Cure-all", "was": "Curaga" } ] }
// ```
//
// A Drive form's levels (`"list": "fmlv"`) are a map from the form to its
// levels, as OpenKH writes them: `{ "Valor": [ { "FormLevel": 2,
// "Ability": 98, "Experience": 80, "GrowthAbilityLevel": 1 } ] }`.

pub const ENEMIES: &str = "create/enemies";
pub const CHARACTERS: &str = "create/characters";
pub const DRIVES: &str = "create/drives";
pub const LIMITS: &str = "create/limits";
pub const SUMMONS: &str = "create/summons";
/// Movement and system values (`prty`, `fmab`, `sstm`): Mythril Studio's
/// Feel kind.
pub const FEEL: &str = "create/feel";
/// Levels, bonuses, drops, form levels, battle levels, chests and shops:
/// Mythril Studio's Progression kind.
pub const PROGRESSION: &str = "create/progression";
/// The folders of table recipes.
pub const TABLE_KINDS: [&str; 7] = [
    ENEMIES,
    CHARACTERS,
    DRIVES,
    LIMITS,
    SUMMONS,
    FEEL,
    PROGRESSION,
];

/// The tables a table recipe may change, and the game file each is in.
pub const TABLES: [(&str, &str); 14] = [
    ("enmp", "00battle.bin"),
    ("plrp", "00battle.bin"),
    ("fmlv", "00battle.bin"),
    ("cmd", "03system.bin"),
    // Attack rows: a limit's or summon's hits (Mythril Studio's Hits
    // step), each the game's row (SubId, Id, Switch) with its changes.
    ("atkp", "00battle.bin"),
    // Movement (Feel): in 03system.bin's preferences archive (`pref`).
    ("prty", "03system.bin"),
    ("fmab", "03system.bin"),
    ("sstm", "03system.bin"),
    // Progression.
    ("lvup", "00battle.bin"),
    ("bons", "00battle.bin"),
    ("przt", "00battle.bin"),
    ("btlv", "00battle.bin"),
    ("trsr", "03system.bin"),
    ("shop", "03system.bin"),
];

/// The tables kept in 03system.bin's preferences archive (its `pref` entry,
/// type 1), whose own entries are lists.
const IN_PREFERENCES: [&str; 3] = ["prty", "fmab", "sstm"];

/// The tables written in the shape `data::game_lists::view` gives them (a
/// map, or the shops' helper lists), not as a list of records.
const SHAPED: [&str; 7] = ["prty", "fmab", "sstm", "lvup", "bons", "trsr", "shop"];

/// What a table recipe changes, ready for the game.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TableChange {
    pub name: String,
    /// The game file (`00battle.bin`) and its table (`enmp`).
    pub file: String,
    pub list: String,
    /// The records as an OpenKH `listpatch` list.
    pub yaml: String,
    /// Message id and text, for `msg/us/sys.bar`.
    pub texts: Vec<(u16, String)>,
    /// Changes to other tables made with it (`also`: a Drive's form command
    /// beside its levels), each read as a recipe of its own.
    pub also: Vec<TableChange>,
}

/// One value of a record as YAML: a number, quoted text, or a one-line list.
fn yaml_scalar(value: &Value, field: &str) -> Result<String, Problem> {
    Ok(match value {
        Value::Number(n) => n.to_string(),
        Value::String(text) => quoted(text),
        Value::Bool(b) => b.to_string(),
        Value::Null => "0".to_owned(),
        Value::Array(items) => {
            let mut parts = Vec::with_capacity(items.len());
            for (i, item) in items.iter().enumerate() {
                if item.is_array() || item.is_object() {
                    return Err(problem(
                        &format!("{field}[{i}]"),
                        "is a list or block",
                        "a number or text",
                    ));
                }
                parts.push(yaml_scalar(item, field)?);
            }
            format!("[{}]", parts.join(", "))
        }
        Value::Object(_) => {
            return Err(problem(field, "is a block", "a number, text or a list"));
        }
    })
}

/// A list of records as YAML, each record's fields on lines of their own.
fn records_yaml(records: &[Value], field: &str, out: &mut String) -> Result<(), Problem> {
    for (i, record) in records.iter().enumerate() {
        let at = format!("{field}[{i}]");
        let map = record
            .as_object()
            .filter(|m| !m.is_empty())
            .ok_or_else(|| problem(&at, "is not a block of named values", "{ \"Id\": 1, ... }"))?;
        for (n, (key, value)) in map.iter().enumerate() {
            if key.is_empty() || !key.chars().all(|c| c.is_ascii_alphanumeric()) {
                return Err(problem(
                    &format!("{at}.{key}"),
                    "is not a field name",
                    "letters and digits",
                ));
            }
            out.push_str(if n == 0 { "- " } else { "  " });
            out.push_str(key);
            out.push_str(": ");
            out.push_str(&yaml_scalar(value, &format!("{at}.{key}"))?);
            out.push('\n');
        }
    }
    Ok(())
}

/// The change the game makes for a table recipe: its records as a
/// `listpatch` of the table's entry (a list, type 2) in the game file.
/// `what` names it in the game's messages.
pub fn list_edit(change: &TableChange, what: &str) -> data::mod_files::Change {
    use data::mod_files::{BarEdit, Change, Source};
    let edit = Change::Bar(vec![BarEdit {
        name: change.list.clone(),
        index: 0,
        // The shops are an entry of their own type.
        entry_type: if change.list == "shop" { 41 } else { 2 },
        content: Change::Lists(vec![(
            Source::Made {
                name: what.to_owned(),
                bytes: std::sync::Arc::new(change.yaml.clone().into_bytes()),
            },
            change.list.clone(),
        )]),
    }]);
    if IN_PREFERENCES.contains(&change.list.as_str()) {
        Change::Bar(vec![BarEdit {
            name: "pref".to_owned(),
            index: 0,
            entry_type: 1,
            content: edit,
        }])
    } else {
        edit
    }
}

/// The tables a recipe keeps whole (every record of the game's, beside
/// the game's copy), of which only the records that differ are given.
const WHOLE_LISTS: [&str; 2] = ["przt", "btlv"];

/// The tables whose records may be given in part (only the fields given
/// change: `game_lists::set_given`).
const PARTIAL: [&str; 2] = ["prty", "sstm"];

/// What of `records` differs from `game`: a record (a block of plain
/// values) whole, or only its fields that differ when `partial`; a block of
/// records by the ones that differ; a list of records by the ones that
/// differ from the game's in their place. None when nothing does.
fn changed(records: &Value, game: &Value, partial: bool) -> Option<Value> {
    if records == game {
        return None;
    }
    let plain =
        |v: &Value| !v.is_object() && !v.as_array().is_some_and(|a| a.iter().any(Value::is_object));
    match (records, game) {
        (Value::Object(r), Value::Object(g)) if r.values().all(plain) => {
            if !partial {
                return Some(records.clone());
            }
            let fields: serde_json::Map<String, Value> = r
                .iter()
                .filter(|(k, v)| g.get(*k) != Some(v))
                .map(|(k, v)| (k.clone(), v.clone()))
                .collect();
            Some(Value::Object(fields))
        }
        (Value::Object(r), Value::Object(g)) => {
            let out: serde_json::Map<String, Value> = r
                .iter()
                .filter_map(|(k, v)| {
                    let c = match g.get(k) {
                        Some(gv) => changed(v, gv, partial),
                        None => Some(v.clone()),
                    };
                    c.map(|c| (k.clone(), c))
                })
                .collect();
            (!out.is_empty()).then_some(Value::Object(out))
        }
        (Value::Array(r), Value::Array(g)) if r.iter().any(Value::is_object) => {
            let out: Vec<Value> = r
                .iter()
                .enumerate()
                .filter(|(i, v)| g.get(*i) != Some(v))
                .map(|(_, v)| v.clone())
                .collect();
            (!out.is_empty()).then_some(Value::Array(out))
        }
        _ => Some(records.clone()),
    }
}

/// A block of named values (and lists of them) as YAML, `indent` spaces in:
/// a value that is a block, or a list of blocks, goes on the lines after
/// its name; any other on its name's line.
fn block_yaml(value: &Value, indent: usize, field: &str, out: &mut String) -> Result<(), Problem> {
    let pad = " ".repeat(indent);
    match value {
        Value::Object(map) => {
            for (key, v) in map {
                let at = format!("{field}.{key}");
                if key.is_empty() || !key.chars().all(|c| c.is_ascii_alphanumeric()) {
                    return Err(problem(&at, "is not a name", "letters and digits"));
                }
                let nested =
                    v.is_object() || v.as_array().is_some_and(|a| a.iter().any(Value::is_object));
                if nested {
                    out.push_str(&format!(
                        "{pad}{key}:
"
                    ));
                    block_yaml(v, indent + 2, &at, out)?;
                } else {
                    out.push_str(&format!(
                        "{pad}{key}: {}
",
                        yaml_scalar(v, &at)?
                    ));
                }
            }
        }
        Value::Array(items) => {
            for (i, item) in items.iter().enumerate() {
                let mut one = String::new();
                block_yaml(item, indent + 2, &format!("{field}[{i}]"), &mut one)?;
                // The first line's indent becomes the dash.
                out.push_str(&one.replacen(&format!("{pad}  "), &format!("{pad}- "), 1));
            }
        }
        other => out.push_str(&format!(
            "{pad}{}
",
            yaml_scalar(other, field)?
        )),
    }
    Ok(())
}

/// A new enemy's rows, from an enemy recipe with `"new": true`: the game's
/// row it is based on (`base`) and its own (`records[0].Id`). None for a
/// recipe that changes one of the game's enemies.
pub fn new_enemy(text: &[u8]) -> Result<Option<(u16, u16)>, Problem> {
    let v = read_json(text)?;
    if !v.get("new").and_then(Value::as_bool).unwrap_or(false) {
        return Ok(None);
    }
    let base = whole(v.get("base").unwrap_or(&Value::Null), "base", 0xffff)? as u16;
    let id = v
        .get("records")
        .and_then(|r| r.get(0))
        .and_then(|r| r.get("Id"))
        .ok_or_else(|| problem("records[0].Id", "is missing", "the new enemy's own row"))?;
    let id = whole(id, "records[0].Id", 0xffff)? as u16;
    if id == base {
        return Err(problem(
            "records[0].Id",
            "is the row it is based on",
            "a row of its own",
        ));
    }
    Ok(Some((base, id)))
}

/// A table recipe as written.
pub fn table(text: &[u8]) -> Result<TableChange, Problem> {
    let v = read_json(text)?;
    let mut also = Vec::new();
    for (i, more) in v
        .get("also")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .enumerate()
    {
        let mut block = more.clone();
        if let Some(map) = block.as_object_mut() {
            map.remove("also");
            map.entry("name")
                .or_insert_with(|| v.get("name").cloned().unwrap_or_default());
        }
        let change = table(block.to_string().as_bytes()).map_err(|p| Problem {
            field: format!("also[{i}].{}", p.field),
            ..p
        })?;
        also.push(change);
    }
    let list = v
        .get("list")
        .and_then(Value::as_str)
        .ok_or_else(|| problem("list", "is missing", "the table's name, such as enmp"))?;
    let Some((list, file)) = TABLES.iter().find(|(l, _)| *l == list) else {
        return Err(problem(
            "list",
            "is not a table the Studio changes",
            "enmp, plrp, fmlv, cmd, atkp, prty, fmab, sstm, lvup, bons, przt, btlv, trsr or shop",
        ));
    };
    let records = v.get("records").ok_or_else(|| {
        problem(
            "records",
            "is missing",
            "the records as the game is to have them",
        )
    })?;
    let mut yaml = String::new();
    match (records, *list) {
        (Value::Object(forms), "fmlv") => {
            for (form, levels) in forms {
                let levels = levels.as_array().ok_or_else(|| {
                    problem(
                        &format!("records.{form}"),
                        "is not a list",
                        "the form's levels",
                    )
                })?;
                yaml.push_str(&format!("{form}:\n"));
                records_yaml(levels, &format!("records.{form}"), &mut yaml)?;
            }
        }
        (records @ Value::Object(_), list) if SHAPED.contains(&list) => {
            // Only what differs from the game's (the recipe keeps every
            // record whole beside the game's copy), so two recipes of one
            // table change their own parts of it.
            let changed = match v.get("game") {
                Some(game) => changed(records, game, PARTIAL.contains(&list)),
                None => Some(records.clone()),
            };
            if let Some(changed) = changed {
                block_yaml(&changed, 0, "records", &mut yaml)?;
            }
        }
        (records @ Value::Array(_), list) if WHOLE_LISTS.contains(&list) => {
            let changed = match v.get("game") {
                Some(game) => changed(records, game, false),
                None => Some(records.clone()),
            };
            if let Some(Value::Array(changed)) = changed {
                records_yaml(&changed, "records", &mut yaml)?;
            }
        }
        (Value::Array(records), list) if list != "fmlv" && !SHAPED.contains(&list) => {
            records_yaml(records, "records", &mut yaml)?;
        }
        _ => {
            return Err(problem(
                "records",
                "is not written the way this table takes it",
                "a list of records (a map for fmlv, prty, fmab, sstm, lvup, bons, trsr and shop)",
            ));
        }
    }
    // A Feel or Progression recipe that changes nothing yet gives the game
    // nothing to do (`yaml` stays empty).
    if yaml.is_empty() && !SHAPED.contains(list) && !WHOLE_LISTS.contains(list) {
        return Err(problem("records", "is empty", "at least one record"));
    }
    let mut texts = Vec::new();
    for (i, entry) in v
        .get("texts")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .enumerate()
    {
        let id = entry
            .get("id")
            .ok_or_else(|| problem(&format!("texts[{i}].id"), "is missing", "a message number"))?;
        let id = whole(id, &format!("texts[{i}].id"), 0x7fff)? as u16;
        let words = entry.get("text").unwrap_or(&Value::Null);
        texts.push((id, text_of(words, &format!("texts[{i}].text"))?));
    }
    Ok(TableChange {
        name: v
            .get("name")
            .and_then(Value::as_str)
            .unwrap_or("Change")
            .to_owned(),
        file: (*file).to_owned(),
        list: (*list).to_owned(),
        yaml,
        texts,
        also,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A table recipe of a synthetic enemy row comes back from the game's
    /// own list reader with the changed number and the rest as it was.
    #[test]
    fn table_recipe_changes_one_record() {
        // A two-row enmp table: version 2, count 2, rows of 0x5c bytes.
        let mut old = vec![2, 0, 0, 0, 2, 0, 0, 0];
        for id in [33u16, 34] {
            let mut row = vec![0u8; 0x5c];
            row[0..2].copy_from_slice(&id.to_le_bytes());
            row[2] = 1;
            row[4] = 100;
            row[0x56] = 7;
            old.extend(row);
        }
        let mut record = data::game_lists::records("enmp", &old).unwrap()[1].clone();
        record["Health"][0] = serde_json::json!(300);
        let recipe = serde_json::json!({ "name": "Tough", "list": "enmp", "records": [record] });
        let change = table(recipe.to_string().as_bytes()).unwrap();
        assert_eq!(change.file, "00battle.bin");
        let parsed = data::yaml_subset::parse(&change.yaml).unwrap();
        let new = data::game_lists::patch("enmp", &old, &parsed).unwrap();
        assert_eq!(new.len(), old.len());
        let rows = data::game_lists::records("enmp", &new).unwrap();
        assert_eq!(rows[1]["Health"][0], 300);
        assert_eq!(rows[1]["Experience"], 7);
        assert_eq!(rows[0]["Health"][0], 100);
    }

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

    /// A new item set to no ability is given none (0 over the one its copy
    /// has); one whose recipe names no ability keeps its base's.
    #[test]
    fn new_item_without_an_ability() {
        let made = |stats: Value| {
            let recipe = serde_json::json!({ "name": "Plain Key", "item": 41, "new": true,
                "stats": stats,
                "game": { "stat": 0, "name_text": 300, "description_text": 301,
                          "row": [0, 398, 3, 1, 0, 0, 100, 100, 100, 100, 100, 100, 100, 0] } });
            item_creation("mod", "plain", recipe.to_string().as_bytes())
                .unwrap()
                .unwrap()
                .ability
        };
        let none = Some(data::creations::GivenAbility::Game(0));
        assert_eq!(made(serde_json::json!({ "ability": 0 })), none);
        assert_eq!(made(serde_json::json!({ "strength": 5 })), None);
    }

    /// Defense and the resistances reach the row a change writes and the
    /// bytes a new item is given, each in its own place.
    #[test]
    fn item_recipe_sets_defense_and_resistances() {
        let recipe = |new: bool| {
            serde_json::json!({ "name": "Guard", "item": 67, "new": new,
                "stats": { "defense": 4, "physical": 90, "fire": 80, "general": 95 },
                "game": { "stat": 0, "name_text": 300, "description_text": 301,
                          "row": [0, 0, 0, 0, 1, 0, 100, 100, 100, 100, 100, 100, 100, 0] } })
            .to_string()
        };
        let change = item(recipe(false).as_bytes()).unwrap();
        assert_eq!(
            change.row.unwrap(),
            [0, 0, 0, 0, 4, 0, 90, 80, 100, 100, 100, 100, 95, 0]
        );
        let made = item_creation("mod", "guard", recipe(true).as_bytes())
            .unwrap()
            .unwrap();
        let mut stats = made.stats;
        stats.sort_unstable();
        assert_eq!(stats, [(6, 4), (8, 90), (9, 80), (0xe, 95)]);
    }
}

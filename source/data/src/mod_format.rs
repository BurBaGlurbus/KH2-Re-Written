//! The mod format's version: one definition for the game, which reads mods,
//! and Mythril Studio, which writes them (docs/modding/compatibility.md).
//! [rewrite design: the original has no mods]
//!
//! A mod of this game is a `mod.json` with what sits beside it: the
//! `files/` replacements, the `create/` recipes and a code mod's module.
//! The same folder is a mod while it is made, a `.kh2mod` (a ZIP of it)
//! when it is handed out, and a Mythril Studio project, `.mspproj` (the
//! same ZIP, with the Studio's save points under a dot name). All three are
//! one format, and `format_version` in `mod.json` says which version of it
//! the mod was written in.
//!
//! The rules, so a mod made today keeps loading:
//! - A `mod.json` with no `format_version` is version 1, the format every
//!   mod had before the field existed.
//! - Each version after 1 is reached from the one before by one step of
//!   `migrate_manifest` (and `migrate_recipe` for the recipes); an older
//!   mod is brought up to `MOD_FORMAT` as it is read. Nothing older than
//!   `OLDEST_MOD_FORMAT` is dropped while a step for it can be written.
//! - A mod newer than `MOD_FORMAT` is refused with a message saying a newer
//!   game is needed, never half read.
//! - Keys this build does not know are left alone: the game ignores them
//!   and the Studio keeps them when it saves.
//!
//! Version 1 is the format as it was when versions began (2026-11-27):
//! `name`, `author`, `version`, `description`, `logo`,
//! `enabled_by_default`, the code mod keys (`code`, `api`, `license`,
//! `source`, `permissions`, `needs`, `limits`), and the Studio's own keys
//! (`STUDIO_KEYS`).
use serde_json::{Map, Value};

/// The newest mod format this build reads and writes.
pub const MOD_FORMAT: u32 = 1;
/// The oldest mod format this build still reads (brought up to
/// `MOD_FORMAT` as it is read).
pub const OLDEST_MOD_FORMAT: u32 = 1;
/// The `mod.json` key that holds the format version.
pub const FORMAT_KEY: &str = "format_version";
/// A mod's description file.
pub const MANIFEST: &str = "mod.json";
/// The game's name in messages.
pub const GAME: &str = "Kingdom Hearts II Re:Written";

/// Keys of `mod.json` that Mythril Studio writes for its Share page. The
/// game reads one of them, `dependencies` (`main`'s `mods::dependencies`,
/// T1510M), and ignores the rest as any key it does not know: pictures,
/// tags, whether it is public, and its change notes.
pub const STUDIO_KEYS: [&str; 5] = [
    "screenshots",
    "tags",
    "dependencies",
    "visibility",
    "changelog",
];

/// Why a mod's format cannot be read by this build.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FormatError {
    /// Written by a newer game or Studio.
    Newer { found: u32 },
    /// Older than this build still reads.
    Older { found: u32 },
    /// `format_version` is not a whole number.
    Invalid(String),
}

/// The formats this build reads, in words: "format 1", "formats 1 to 3".
pub fn supported() -> String {
    if OLDEST_MOD_FORMAT == MOD_FORMAT {
        format!("format {MOD_FORMAT}")
    } else {
        format!("formats {OLDEST_MOD_FORMAT} to {MOD_FORMAT}")
    }
}

impl std::fmt::Display for FormatError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            FormatError::Newer { found } => write!(
                f,
                "This mod needs a newer {GAME} (mod format {found}; this build reads {}). \
                 Update the game, or ask the mod's author for a version made for this one.",
                supported()
            ),
            FormatError::Older { found } => write!(
                f,
                "This mod is in mod format {found}, which this build of {GAME} no longer reads \
                 (it reads {}). Ask the mod's author for a newer version.",
                supported()
            ),
            FormatError::Invalid(written) => write!(
                f,
                "\"{FORMAT_KEY}\" in {MANIFEST} is {written}; it must be a whole number like \
                 {MOD_FORMAT} (or left out for format 1)."
            ),
        }
    }
}

/// The format a `mod.json` says it is in: its `format_version`, or 1 when
/// it has none. A number written as text (`"2"`) is taken too.
pub fn manifest_format(map: &Map<String, Value>) -> Result<u32, FormatError> {
    let found = match map.get(FORMAT_KEY) {
        None | Some(Value::Null) => return Ok(1),
        Some(Value::Number(n)) => n.as_u64(),
        Some(Value::String(s)) => s.trim().parse::<u64>().ok(),
        Some(_) => None,
    };
    let written = || {
        map.get(FORMAT_KEY)
            .map_or_else(String::new, Value::to_string)
    };
    let found = found
        .and_then(|n| u32::try_from(n).ok())
        .ok_or_else(|| FormatError::Invalid(written()))?;
    if found == 0 {
        return Err(FormatError::Invalid(written()));
    }
    Ok(found)
}

/// Whether this build can read a mod of format `found`.
pub fn check_format(found: u32) -> Result<(), FormatError> {
    if found > MOD_FORMAT {
        Err(FormatError::Newer { found })
    } else if found < OLDEST_MOD_FORMAT {
        Err(FormatError::Older { found })
    } else {
        Ok(())
    }
}

/// `map` (a `mod.json`) brought up to `MOD_FORMAT`, one step a version:
/// the format it was written in. The one place a change to `mod.json`'s
/// keys is made good for older mods. A mod that needs no step is left as it
/// is (one with no `format_version` keeps having none).
///
/// When a version 2 changes a key, its step goes here, e.g.
/// `if from < 2 { rename(map, "old", "new"); }`, and `MOD_FORMAT` becomes 2.
pub fn migrate_manifest(map: &mut Map<String, Value>) -> Result<u32, FormatError> {
    let from = manifest_format(map)?;
    check_format(from)?;
    if from < MOD_FORMAT {
        // (No step yet: version 1 is the only format.)
        map.insert(FORMAT_KEY.to_owned(), Value::from(MOD_FORMAT));
    }
    Ok(from)
}

/// Whether a mod of format `from` has recipes `migrate_recipe` changes.
pub fn recipes_need_migration(from: u32) -> bool {
    from < MOD_FORMAT
}

/// A recipe's text (`path`, under `create/`) from a mod of format `from`,
/// as the current format reads it. The one place a change to a recipe's
/// keys is made good for older mods; with no step it is the text as it is.
pub fn migrate_recipe(from: u32, path: &str, text: &[u8]) -> Result<Vec<u8>, String> {
    let _ = (from, path);
    // (No step yet: version 1 is the only format.)
    Ok(text.to_vec())
}

/// `bytes` (a `mod.json` file) read as one `{ ... }` block, with Notepad's
/// UTF-8 mark left out.
pub fn read_manifest(bytes: &[u8]) -> Result<Map<String, Value>, String> {
    let text = bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(bytes);
    match serde_json::from_slice::<Value>(text) {
        Ok(Value::Object(map)) => Ok(map),
        Ok(_) => Err(format!("{MANIFEST} must be one {{ ... }} block.")),
        Err(e) => Err(format!("{MANIFEST} has a mistake: {e}.")),
    }
}

/// The format of the `mod.json` in `bytes`, when this build can read it:
/// for a tool that opens a mod or project (Mythril Studio) and must refuse
/// a newer one before it changes anything.
pub fn check_manifest(bytes: &[u8]) -> Result<u32, String> {
    let map = read_manifest(bytes)?;
    let found = manifest_format(&map).map_err(|e| e.to_string())?;
    check_format(found).map_err(|e| e.to_string())?;
    Ok(found)
}

/// Why a tool must not open the `mod.json` in `bytes`: only for a format
/// this build does not read. A `mod.json` with a mistake in it is not a
/// reason (an editor opens it so it can be put right).
pub fn format_refusal(bytes: &[u8]) -> Option<String> {
    let map = read_manifest(bytes).ok()?;
    manifest_format(&map)
        .and_then(check_format)
        .err()
        .map(|e| e.to_string())
}

/// A new mod's `mod.json`: the one definition the Studio and `kh2create`
/// make mods from, in the current format.
pub fn new_manifest(name: &str, author: &str, version: &str, description: &str) -> Value {
    let mut map = Map::new();
    map.insert(FORMAT_KEY.to_owned(), Value::from(MOD_FORMAT));
    map.insert("name".to_owned(), Value::from(name));
    map.insert("author".to_owned(), Value::from(author));
    map.insert("version".to_owned(), Value::from(version));
    map.insert("description".to_owned(), Value::from(description));
    map.insert("logo".to_owned(), Value::from("logo.png"));
    Value::Object(map)
}

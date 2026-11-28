//! OpenKH mods (docs/mods.md): a folder or archive with a `mod.yml`, as the
//! OpenKH Mods Manager installs them, dropped into the mods folder like a
//! `.kh2mod`. [rewrite design; the format is OpenKH's]
//!
//! The reading follows OpenKH's patcher (OpenKh.Patcher/Metadata.cs and
//! PatcherProcessor.cs, commit 41ac7b5fc542e92aa56b6b9b89973360877a5d96;
//! Apache-2.0, see NOTICE): `title`, `originalAuthor`, `description` and
//! `icon.png` (else `preview.png`) describe the mod, and each entry of
//! `assets` names a game file (with more names under `multi`), a `method`
//! and its `source` files.
//!
//! What is applied here:
//! - `copy`: the source file in place of the game's file, or of one of its
//!   remastered pictures when the name starts with `remastered/`;
//! - `binarc` (or `bar`): entries of the game's BAR file replaced or added,
//!   by name and type or by index, from sources of any method here
//!   (`data::mod_files::BarEdit`);
//! - `kh2msg`: messages replaced or added in a message file, from the
//!   mod's lists of texts (`data::message_write`), in the International
//!   encoding;
//! - `listpatch` (every list type), `synthpatch` and `spawnpoint`: the
//!   game's tables changed, or a spawn set written, from the mod's YAML
//!   (`data::game_lists`);
//! - `areadatascript`: an area's script programs from OpenKH's text
//!   (`data::area_script_write`);
//! - `bdscript`: an AI script from OpenKH's assembly (`data::bdscript_write`);
//! - `imgd`, `imgz`, `fac`: PS2 pictures from PNG files
//!   (`data::imgd_write`);
//! - a source of type `internal`: one of the game's own files, as
//!   installed, in another's place;
//! - a method the patcher does not know, as `copy` (its own fallback).
//!
//! What is not: the other games' methods (`bbsarc`, `kh1ardresource`),
//! Japanese and Turkish message text (refused when its file is read; an
//! install without Japanese never reads it), `raw/` files, and `scripts/` and
//! `dlls/`: Lua mods poke the original exe's memory, which this game does
//! not have, and nothing of a mod is ever run. Those are left out and the
//! Mods screen says how many and which. Assets for `platform: ps2` or
//! another game are skipped as OpenKH skips them on PC;
//! `collectionOptional` assets stay off, as they are in OpenKH until the
//! player turns them on.
use super::{Contents, Entry, Mod, ModEdits, ModFile, clean, find, own_path};
use data::mod_files::{
    BarEdit, Change, PictureMethod, PictureSource, Source, Target, bar_entry_type,
};
use serde_json::{Map, Value};
use std::collections::BTreeMap;
use std::path::PathBuf;

/// An OpenKH mod's description file.
pub const MANIFEST: &str = "mod.yml";
const MANIFEST_LIMIT: u64 = 8 << 20;

/// `map[key]`, whatever the key's capitals.
fn get<'a>(map: &'a Map<String, Value>, key: &str) -> Option<&'a Value> {
    map.iter()
        .find(|(k, _)| k.eq_ignore_ascii_case(key))
        .map(|(_, v)| v)
}

fn text<'a>(map: &'a Map<String, Value>, key: &str) -> &'a str {
    get(map, key).and_then(Value::as_str).unwrap_or("").trim()
}

fn yes(map: &Map<String, Value>, key: &str) -> bool {
    text(map, key).eq_ignore_ascii_case("true")
}

fn list<'a>(map: &'a Map<String, Value>, key: &str) -> Vec<&'a Map<String, Value>> {
    get(map, key)
        .and_then(Value::as_array)
        .map(|items| items.iter().filter_map(Value::as_object).collect())
        .unwrap_or_default()
}

/// What could not be applied, by what it is.
#[derive(Default)]
struct LeftOut {
    reasons: BTreeMap<String, usize>,
    /// Source files `mod.yml` names that the mod does not have.
    missing: Vec<String>,
}

impl LeftOut {
    fn add(&mut self, reason: &str) {
        *self.reasons.entry(reason.to_owned()).or_default() += 1;
    }
}

/// The mod's file a `source` entry names (or the game's own file, for a
/// source of type `internal`), when it can be used as it is.
fn source_file(
    contents: &Contents,
    sources: &[&Map<String, Value>],
    out: &mut LeftOut,
) -> Option<Source> {
    let Some(first) = sources.first() else {
        out.add("an entry with no source");
        return None;
    };
    let written = text(first, "name");
    if text(first, "type").eq_ignore_ascii_case("internal") {
        let path = own_path(written);
        if path.is_none() {
            out.add("a path outside the game's files");
        }
        return path.map(Source::Installed);
    }
    let found = own_path(written).and_then(|path| find(contents, &path).cloned());
    if found.is_none() {
        out.missing.push(written.to_owned());
    }
    found
}

/// The methods OpenKH's patcher knows that are not built here.
const NOT_BUILT: [&str; 2] = ["bbsarc", "kh1ardresource"];

/// What `method` with its `sources` does to a file or a BAR entry; None,
/// with the reason noted, when it cannot be done here.
fn change(
    method: &str,
    contents: &Contents,
    sources: &[&Map<String, Value>],
    out: &mut LeftOut,
) -> Option<Change> {
    match method {
        "binarc" | "bar" => {
            let edits = bar_edits(contents, sources, out);
            (!edits.is_empty()).then_some(Change::Bar(edits))
        }
        "kh2msg" => {
            let mut lists = Vec::new();
            for source in sources {
                let language = text(source, "language");
                if language.is_empty() {
                    out.add("kh2msg with no language");
                    return None;
                }
                // (Japanese and Turkish text, the patcher's other encoders,
                // is not written here. Mods give it for `msg/jp/...` files,
                // which an install without Japanese does not have and so
                // never reads: the change is kept and refused only if its
                // file is ever read, as OpenKH skips a file the game lacks.)
                let written = text(source, "name");
                let Some(file) = own_path(written).and_then(|p| find(contents, &p).cloned()) else {
                    out.missing.push(written.to_owned());
                    return None;
                };
                lists.push((file, language.to_owned()));
            }
            (!lists.is_empty()).then_some(Change::Messages(lists))
        }
        "listpatch" | "synthpatch" => {
            let known: &[&str] = if method == "listpatch" {
                &data::game_lists::KINDS
            } else {
                &data::game_lists::SYNTH_KINDS
            };
            let mut lists = Vec::new();
            for source in sources {
                let kind = text(source, "type").to_ascii_lowercase();
                if !known.contains(&kind.as_str()) {
                    out.add(&format!("{method} of \"{kind}\""));
                    continue;
                }
                let written = text(source, "name");
                match own_path(written).and_then(|p| find(contents, &p).cloned()) {
                    Some(file) => lists.push((file, kind)),
                    None => out.missing.push(written.to_owned()),
                }
            }
            (!lists.is_empty()).then_some(Change::Lists(lists))
        }
        // Pictures from the mod's PNG (or IMGD) files.
        "imgd" | "imd" | "imgz" | "imz" | "fac" => {
            let kind = match method {
                "imgd" | "imd" => PictureMethod::Imgd,
                "imgz" | "imz" => PictureMethod::Imgz,
                _ => PictureMethod::Fac,
            };
            let mut pictures = Vec::new();
            for source in sources {
                let written = text(source, "name");
                match own_path(written).and_then(|p| find(contents, &p).cloned()) {
                    Some(file) => pictures.push(PictureSource {
                        file,
                        swizzled: yes(source, "isSwizzled"),
                        index: text(source, "index").parse().unwrap_or(0),
                    }),
                    None => out.missing.push(written.to_owned()),
                }
                if kind == PictureMethod::Imgd {
                    break;
                }
            }
            (!pictures.is_empty()).then_some(Change::Pictures(kind, pictures))
        }
        // Room script programs from OpenKH's text, every source in turn.
        "areadatascript" => {
            let mut texts = Vec::new();
            for source in sources {
                let written = text(source, "name");
                match own_path(written).and_then(|p| find(contents, &p).cloned()) {
                    Some(file) => texts.push(file),
                    None => out.missing.push(written.to_owned()),
                }
            }
            (!texts.is_empty()).then_some(Change::Scripts(texts))
        }
        // The whole spawn set from the first source's YAML; the whole enemy
        // script from the first source's assembly.
        "spawnpoint" | "bdscript" => match sources.first() {
            Some(first) => {
                let written = text(first, "name");
                match own_path(written).and_then(|p| find(contents, &p).cloned()) {
                    Some(file) if method == "bdscript" => Some(Change::Bdscript(file)),
                    Some(file) => Some(Change::Lists(vec![(file, "spawnpoint".to_owned())])),
                    None => {
                        out.missing.push(written.to_owned());
                        None
                    }
                }
            }
            None => {
                out.add("an entry with no source");
                None
            }
        },
        other if NOT_BUILT.contains(&other) => {
            out.add(other);
            None
        }
        // `copy`, and any method the patcher does not know: it falls back
        // to `copy` too.
        _ => source_file(contents, sources, out).map(Change::Replace),
    }
}

/// The edits a `binarc` asset's sources make; what cannot be made is
/// noted and left out.
fn bar_edits(
    contents: &Contents,
    sources: &[&Map<String, Value>],
    out: &mut LeftOut,
) -> Vec<BarEdit> {
    let mut edits = Vec::new();
    for source in sources {
        let kind = text(source, "type");
        let Some(entry_type) = bar_entry_type(kind) else {
            out.add(&format!("entry type \"{kind}\""));
            continue;
        };
        let method = text(source, "method").to_ascii_lowercase();
        let Some(content) = change(&method, contents, &list(source, "source"), out) else {
            continue;
        };
        edits.push(BarEdit {
            name: text(source, "name").to_owned(),
            index: text(source, "index").parse().unwrap_or(0),
            entry_type,
            content,
        });
    }
    edits
}

/// The OpenKH mod that `contents` holds.
pub(super) fn read(
    id: String,
    place: PathBuf,
    packed: bool,
    contents: &Contents,
    complete: bool,
) -> Entry {
    let broken = |why: String| Entry::Broken {
        id: id.clone(),
        why,
    };
    let Some(manifest) = find(contents, MANIFEST) else {
        return broken(format!("There is no {MANIFEST} in this mod."));
    };
    let bytes = match manifest.read(MANIFEST_LIMIT) {
        Ok(b) => b,
        Err(e) => return broken(format!("{MANIFEST} could not be read: {e}.")),
    };
    let value = match data::yaml_subset::parse(&String::from_utf8_lossy(&bytes)) {
        Ok(v) => v,
        Err(e) => {
            return broken(format!(
                "{MANIFEST} could not be read: {e}. (This game reads the YAML OpenKH mods are \
                 written in, without anchors, aliases, tags or several documents in one file.)"
            ));
        }
    };
    let Some(map) = value.as_object() else {
        return broken(format!("{MANIFEST} is not a list of settings."));
    };
    // OpenKH's patcher skips a mod made for another game.
    let game = text(map, "game").to_ascii_lowercase();
    if ["kh1", "bbs", "recom", "kh3d"].contains(&game.as_str()) {
        return broken(format!(
            "This OpenKH mod is for another game ({game}), not Kingdom Hearts II."
        ));
    }
    if yes(map, "isCollection") {
        let games = get(map, "collectionGames")
            .and_then(Value::as_array)
            .map(|g| g.iter().filter_map(Value::as_str).collect::<Vec<_>>())
            .unwrap_or_default();
        if !games.iter().any(|g| g.eq_ignore_ascii_case("kh2")) {
            return broken("This OpenKH collection has nothing for Kingdom Hearts II.".to_owned());
        }
    }

    let mut out = LeftOut::default();
    let (mut files, mut edits) = (Vec::new(), Vec::new());
    let (mut changes, mut unsupported, mut optional) = (0usize, 0usize, 0usize);
    for asset in list(map, "assets") {
        let for_game = text(asset, "game");
        if text(asset, "platform").eq_ignore_ascii_case("ps2")
            || !(for_game.is_empty() || for_game.eq_ignore_ascii_case("kh2"))
        {
            continue;
        }
        if yes(asset, "collectionOptional") {
            optional += 1;
            continue;
        }
        let method = text(asset, "method").to_ascii_lowercase();
        let sources = list(asset, "source");
        let more = list(asset, "multi");
        let names = std::iter::once(text(asset, "name"))
            .chain(more.iter().map(|m| text(m, "name")))
            .filter(|n| !n.is_empty());
        for name in names {
            changes += 1;
            let before = out.reasons.values().sum::<usize>();
            let path = own_path(name).unwrap_or_default();
            let lower = path.to_ascii_lowercase();
            if path.is_empty() {
                out.add("a path outside the game's files");
            } else if lower.starts_with("scripts/")
                || lower.starts_with("dlls/")
                // (Mods that load their own DLL into the original game put
                // it under `dll/`.)
                || lower.starts_with("dll/")
                || lower.ends_with(".dll")
            {
                out.add("scripts and DLLs, which are never run");
            } else if lower.starts_with("raw/") {
                out.add("raw files");
            } else {
                match change(&method, contents, &sources, &mut out) {
                    // A whole file, or one remastered picture, replaced.
                    Some(Change::Replace(source)) => {
                        if let Some(target) = Target::of(&path) {
                            files.push(ModFile { target, source });
                        }
                    }
                    Some(_) if lower.starts_with("remastered/") => {
                        out.add("edits inside a remastered picture");
                    }
                    Some(change) => edits.push(ModEdits { path, change }),
                    None => {}
                }
            }
            if out.reasons.values().sum::<usize>() > before {
                unsupported += 1;
            }
        }
    }

    let mut warnings = Vec::new();
    if unsupported > 0 {
        let reasons: Vec<&str> = out.reasons.keys().map(String::as_str).collect();
        let n = unsupported;
        warnings.push(format!(
            "{n} of its {changes} changes {} OpenKH features this game cannot apply yet{}; {} left out.",
            if n == 1 { "uses" } else { "use" },
            if reasons.is_empty() {
                String::new()
            } else {
                format!(" ({})", reasons.join(", "))
            },
            if n == 1 { "it is" } else { "they are" },
        ));
    }
    if let Some(first) = out.missing.first() {
        let n = out.missing.len();
        warnings.push(format!(
            "{MANIFEST} names {n} file{} the mod does not have, e.g. {first}.",
            if n == 1 { "" } else { "s" }
        ));
    }
    if optional > 0 {
        warnings.push(format!(
            "{optional} optional part{} left off (OpenKH's collection options are not offered here).",
            if optional == 1 { " is" } else { "s are" }
        ));
    }
    let needs: Vec<&str> = list(map, "dependencies")
        .iter()
        .map(|d| text(d, "name"))
        .filter(|n| !n.is_empty())
        .collect();
    if !needs.is_empty() {
        warnings.push(format!(
            "It asks for these other mods: {}.",
            needs.join(", ")
        ));
    }
    if !complete {
        warnings.push("The mod has more files than are looked at; some may be missing.".to_owned());
    }

    let mut name = clean(text(map, "title"), super::NAME_CHARS, false);
    if name.is_empty() {
        name = clean(&id, super::NAME_CHARS, false);
    }
    Entry::Mod(Box::new(Mod {
        id,
        place,
        packed,
        openkh: true,
        format: 1,
        name,
        author: clean(text(map, "originalAuthor"), super::SMALL_CHARS, false),
        version: String::new(),
        description: clean(text(map, "description"), super::DESCRIPTION_CHARS, true),
        logo: find(contents, "icon.png")
            .or_else(|| find(contents, "preview.png"))
            .cloned(),
        enabled_by_default: true,
        files,
        edits,
        creations: Vec::new(),
        spells: Vec::new(),
        items: Vec::new(),
        enemies: Vec::new(),
        models: Vec::new(),
        code: None,
        warnings,
    }))
}

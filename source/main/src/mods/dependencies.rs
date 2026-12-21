//! The other mods a mod needs: `dependencies` in its `mod.json` (or in an
//! OpenKH mod's `mod.yml`). [rewrite design: the original has no mods]
//!
//! The game fetches nothing and turns nothing on or off for a need. It does
//! two things with one:
//! - the order: a mod stands after the mods it needs in the mods' list
//!   (`order`), so its code starts after theirs, and its changes to the
//!   game's files stand over theirs (`apply_order`);
//! - the Mods screen says which needed mod is not installed, cannot be
//!   read, is turned off or is older than asked for (`warnings`), and lists
//!   what a mod needs (`listed`).
//!
//! What a need names: another mod by its file or folder name in the mods
//! folder, with or without the ending of a packed mod (`.kh2mod`, `.zip`,
//! `.kh2pcpatch`), or by the name its `mod.json` gives it. Capitals and
//! spaces around it do not count. A file or folder name is looked for
//! first, then a mod's name; of several that fit, the first by file name.
//! An OpenKH mod's need is a repository (`author/repo`): its last part is
//! looked for as a file or folder name, also as GitHub names a download
//! (`repo-main`, `repo-master`).
//!
//! Versions are compared by the numbers they start with, part by part
//! (`1.10` is later than `1.9`, `1.2` is the same as `1.2.0`, a `v` in
//! front and anything after the numbers do not count).
use super::{Entry, MANIFEST, Mod, SMALL_CHARS, State, clean, text_of};
use serde_json::{Map, Value};

/// The `mod.json` key.
pub const KEY: &str = "dependencies";
/// Needs kept from one mod.
const MAX: usize = 64;
/// Characters kept of a need's name (a file name may be long).
const ID_CHARS: usize = 120;

/// Another mod a mod needs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Dependency {
    /// The other mod, as the mod names it.
    pub id: String,
    /// The lowest version of it that will do, as written; None: any.
    pub version: Option<String>,
    /// From an OpenKH mod's `mod.yml`: `id` is a repository (`author/repo`).
    pub openkh: bool,
}

/// A file or folder name as needs are compared: in small letters, without
/// a packed mod's ending.
fn key(name: &str) -> String {
    let lower = name.trim().to_lowercase();
    for ending in [super::EXTENSION, "zip", super::pcpatch::EXTENSION] {
        if let Some(stem) = lower.strip_suffix(&format!(".{ending}"))
            && !stem.is_empty()
        {
            return stem.to_owned();
        }
    }
    lower
}

/// The numbers a version starts with (`v1.2.0-beta` is 1, 2), without
/// noughts at the end, so `1.2` and `1.2.0` are the same. None for a
/// version that starts with no number.
fn numbers(version: &str) -> Option<Vec<u64>> {
    let v = version.trim();
    let v = v.strip_prefix(['v', 'V']).unwrap_or(v);
    let lead: String = v
        .chars()
        .take_while(|c| c.is_ascii_digit() || *c == '.')
        .collect();
    let mut parts = Vec::new();
    for part in lead.split('.') {
        if part.is_empty() {
            break;
        }
        parts.push(part.parse::<u64>().ok()?);
    }
    if parts.is_empty() {
        return None;
    }
    while parts.len() > 1 && parts.last() == Some(&0) {
        parts.pop();
    }
    Some(parts)
}

/// The needs a `mod.json` lists: each a name (text), or `{"id": ...,
/// "version": ...}` with the lowest version that will do. An entry that is
/// neither is left out with a warning; the mod loads all the same.
pub fn read(
    map: &Map<String, Value>,
    own_id: &str,
    own_name: &str,
    warnings: &mut Vec<String>,
) -> Vec<Dependency> {
    let list = match map.get(KEY) {
        None | Some(Value::Null) => return Vec::new(),
        Some(Value::Array(list)) => list,
        Some(_) => {
            warnings.push(format!(
                "\"{KEY}\" in {MANIFEST} must be a list of other mods' names; it was left out."
            ));
            return Vec::new();
        }
    };
    if list.len() > MAX {
        warnings.push(format!(
            "Only the first {MAX} entries of \"{KEY}\" in {MANIFEST} are used."
        ));
    }
    let mut out: Vec<Dependency> = Vec::new();
    let mut bad = 0;
    for entry in list.iter().take(MAX) {
        let (id, version) = match entry {
            Value::String(s) => (clean(s, ID_CHARS, false), None),
            Value::Object(o) => (
                o.get("id")
                    .or_else(|| o.get("name"))
                    .and_then(Value::as_str)
                    .map_or_else(String::new, |s| clean(s, ID_CHARS, false)),
                o.get("version")
                    .filter(|v| !v.is_null())
                    .map(|v| text_of(v).unwrap_or_else(|| v.to_string()))
                    .map(|v| clean(&v, SMALL_CHARS, false))
                    .filter(|v| !v.is_empty()),
            ),
            _ => (String::new(), None),
        };
        if id.is_empty() {
            bad += 1;
            continue;
        }
        if key(&id) == key(own_id) || id.to_lowercase() == own_name.trim().to_lowercase() {
            warnings.push(format!(
                "\"{KEY}\" in {MANIFEST} names the mod itself; that entry was left out."
            ));
            continue;
        }
        // Named twice: the first stands.
        if out.iter().any(|d| key(&d.id) == key(&id)) {
            continue;
        }
        let version = match version {
            Some(v) if numbers(&v).is_none() => {
                warnings.push(format!(
                    "\"{KEY}\" in {MANIFEST} asks for version \"{v}\" of \"{id}\", which is not a number like 1.2; any version is taken."
                ));
                None
            }
            v => v,
        };
        out.push(Dependency {
            id,
            version,
            openkh: false,
        });
    }
    if bad > 0 {
        warnings.push(format!(
            "{bad} of the entries of \"{KEY}\" in {MANIFEST} {} neither a mod's name nor {{\"id\": ..., \"version\": ...}}; {} left out.",
            if bad == 1 { "is" } else { "are" },
            if bad == 1 { "it was" } else { "they were" },
        ));
    }
    out
}

/// The needs an OpenKH mod's `mod.yml` lists (`dependencies`, each with a
/// `name`: the other mod's repository). No version can be asked for there.
pub fn of_openkh(names: &[&str]) -> Vec<Dependency> {
    let mut out: Vec<Dependency> = Vec::new();
    for name in names.iter().take(MAX) {
        let id = clean(name, ID_CHARS, false);
        if !id.is_empty() && !out.iter().any(|d| d.id.eq_ignore_ascii_case(&id)) {
            out.push(Dependency {
                id,
                version: None,
                openkh: true,
            });
        }
    }
    out
}

/// The name an OpenKH need is looked for by: the repository's last part.
fn repo(id: &str) -> &str {
    id.trim().rsplit('/').next().unwrap_or(id)
}

/// The place in `entries` of what the mod `own` (its id) means by the need
/// `d`: a mod by its file or folder name, else a mod by its own name, else
/// something by that file name that could not be read as a mod. Of several
/// that fit, the first by file name, whatever the list's order.
fn find(entries: &[Entry], own: &str, d: &Dependency) -> Option<usize> {
    let wanted = key(if d.openkh { repo(&d.id) } else { &d.id });
    let written = d.id.trim().to_lowercase();
    // (As GitHub names the download of a repository.)
    let download = [format!("{wanted}-main"), format!("{wanted}-master")];
    let by_file = |e: &Entry| {
        let k = key(e.id());
        k == wanted || (d.openkh && download.contains(&k))
    };
    let by_name = |e: &Entry| match e {
        Entry::Mod(m) => !d.openkh && m.name.trim().to_lowercase() == written,
        Entry::Broken { .. } => false,
    };
    let is_mod = |e: &Entry| matches!(e, Entry::Mod(_));
    first(entries, own, &|e: &Entry| is_mod(e) && by_file(e))
        .or_else(|| first(entries, own, &by_name))
        .or_else(|| first(entries, own, &|e: &Entry| !is_mod(e) && by_file(e)))
}

/// The place of the entry that fits, other than the mod `own` itself: of
/// several, the first by file name.
fn first(entries: &[Entry], own: &str, fits: &dyn Fn(&Entry) -> bool) -> Option<usize> {
    entries
        .iter()
        .enumerate()
        .filter(|(_, e)| e.id() != own && fits(e))
        .min_by_key(|(_, e)| (e.id().to_lowercase(), e.id().to_owned()))
        .map(|(i, _)| i)
}

/// Whether any mod of `entries` names a need (most folders have none).
fn any(entries: &[Entry]) -> bool {
    entries
        .iter()
        .any(|e| matches!(e, Entry::Mod(m) if !m.dependencies.is_empty()))
}

/// For each entry, by its place: the mods it needs that are here, without
/// the needs that go round in a circle (A needs B, B needs A, also through
/// others), and the other mods of its circle.
fn graph(entries: &[Entry]) -> (Vec<Vec<usize>>, Vec<Vec<usize>>) {
    let n = entries.len();
    let raw: Vec<Vec<usize>> = entries
        .iter()
        .map(|e| match e {
            Entry::Mod(m) => m
                .dependencies
                .iter()
                .filter_map(|d| find(entries, &m.id, d))
                .filter(|&i| matches!(entries[i], Entry::Mod(_)))
                .collect(),
            Entry::Broken { .. } => Vec::new(),
        })
        .collect();
    // Every mod each one needs, through others too.
    let reach: Vec<Vec<bool>> = (0..n)
        .map(|i| {
            let mut seen = vec![false; n];
            let mut todo = raw[i].clone();
            while let Some(j) = todo.pop() {
                if !seen[j] {
                    seen[j] = true;
                    todo.extend(&raw[j]);
                }
            }
            seen
        })
        .collect();
    let needs = (0..n)
        .map(|i| raw[i].iter().copied().filter(|&j| !reach[j][i]).collect())
        .collect();
    let circles = (0..n)
        .map(|i| {
            (0..n)
                .filter(|&j| j != i && reach[i][j] && reach[j][i])
                .collect()
        })
        .collect();
    (needs, circles)
}

/// `sequence` with each place moved back until everything it needs has
/// come: the first place whose needs have all come is taken, again and
/// again. A place with no need unmet before it stays where it was. Nothing
/// is dropped: were no place free (never, with the circles left out), the
/// first left is taken.
fn after_needs(sequence: Vec<usize>, needs: &[Vec<usize>]) -> Vec<usize> {
    let mut placed = vec![false; needs.len()];
    let mut out = Vec::with_capacity(sequence.len());
    while out.len() < sequence.len() {
        let free = |&i: &usize| !placed[i] && needs[i].iter().all(|&d| placed[d]);
        let next = sequence
            .iter()
            .copied()
            .find(free)
            .or_else(|| sequence.iter().copied().find(|&i| !placed[i]));
        let Some(i) = next else { break };
        placed[i] = true;
        out.push(i);
    }
    out
}

/// `names` as words: `"A"`, `"A" and "B"`, `"A", "B" and "C"`.
fn in_words(names: &[String]) -> String {
    match names {
        [] => String::new(),
        [one] => one.clone(),
        [most @ .., last] => format!("{} and {last}", most.join(", ")),
    }
}

/// An entry's name on the Mods screen, in quotes.
fn shown(entry: &Entry) -> String {
    match entry {
        Entry::Mod(m) => format!("\"{}\"", m.name),
        Entry::Broken { id, .. } => format!("\"{id}\""),
    }
}

/// Puts `entries` (the mods folder in name order) in the mods' order: each
/// mod after the mods it needs, and otherwise as it was. A mod is moved
/// only when one it needs comes after it, and then to just behind the last
/// of them. Mods whose needs go round in a circle keep their order for
/// those needs, and each gets a warning.
pub fn order(entries: &mut Vec<Entry>) {
    if !any(entries) {
        return;
    }
    let (needs, circles) = graph(entries);
    for (i, others) in circles.iter().enumerate() {
        if others.is_empty() {
            continue;
        }
        let names: Vec<String> = others.iter().map(|&j| shown(&entries[j])).collect();
        if let Entry::Mod(m) = &mut entries[i] {
            m.warnings.push(format!(
                "Its \"{KEY}\" go round in a circle with {}; their order in the list is left as it is.",
                in_words(&names)
            ));
        }
    }
    let sequence = after_needs((0..entries.len()).collect(), &needs);
    let mut slots: Vec<Option<Entry>> = std::mem::take(entries).into_iter().map(Some).collect();
    entries.extend(sequence.into_iter().filter_map(|i| slots[i].take()));
}

/// The places of `entries` in the order their changes to the game's files
/// are made: the last in the list first, so the first in the list stands
/// over the rest, as before; but a mod's changes are made after those of
/// the mods it needs, so they stand over theirs (a patch for another mod
/// wins over it, though it is lower in the list).
pub fn apply_order(entries: &[Entry]) -> Vec<usize> {
    let last_first: Vec<usize> = (0..entries.len()).rev().collect();
    if !any(entries) {
        return last_first;
    }
    after_needs(last_first, &graph(entries).0)
}

/// What the Mods screen says about the mods `m` needs: a line for each one
/// that is not installed, cannot be read, is turned off or is older than
/// asked for. Nothing is turned on or off for it.
pub fn warnings(entries: &[Entry], state: &State, m: &Mod) -> Vec<String> {
    let mut out = Vec::new();
    for d in &m.dependencies {
        let or_later = d
            .version
            .as_ref()
            .map_or_else(String::new, |v| format!(" {v} or later"));
        match find(entries, &m.id, d).map(|i| &entries[i]) {
            None if d.openkh => out.push(format!(
                "Needs \"{}\" (an OpenKH mod), which was not found here under the name \"{}\".",
                d.id,
                repo(&d.id)
            )),
            None => out.push(format!(
                "Needs \"{}\"{or_later}, which is not installed.",
                d.id
            )),
            Some(Entry::Broken { id, .. }) => out.push(format!(
                "Needs \"{id}\", which is in the mods folder but cannot be read."
            )),
            Some(Entry::Mod(other)) => {
                if !state.on(other) {
                    out.push(format!("Needs \"{}\", which is turned off.", other.name));
                }
                let Some(asked) = d.version.as_deref() else {
                    continue;
                };
                match (numbers(asked), numbers(&other.version)) {
                    (Some(want), Some(have)) if have < want => out.push(format!(
                        "Needs \"{}\" {asked} or later; {} is installed.",
                        other.name, other.version
                    )),
                    (Some(_), None) => out.push(format!(
                        "Needs \"{}\" {asked} or later; the one installed has no version number to compare.",
                        other.name
                    )),
                    _ => {}
                }
            }
        }
    }
    out
}

/// The details' line of what `m` needs, each mod by its own name when it
/// is here and as written when it is not: `Needs other mods: "A", "B" 1.2
/// or later.` None for a mod that needs none.
pub fn listed(entries: &[Entry], m: &Mod) -> Option<String> {
    let names: Vec<String> = m
        .dependencies
        .iter()
        .map(|d| {
            let name = match find(entries, &m.id, d).map(|i| &entries[i]) {
                Some(Entry::Mod(other)) => other.name.as_str(),
                _ => d.id.as_str(),
            };
            match &d.version {
                Some(v) => format!("\"{name}\" {v} or later"),
                None => format!("\"{name}\""),
            }
        })
        .collect();
    (!names.is_empty()).then(|| format!("Needs other mods: {}.", names.join(", ")))
}

#[cfg(test)]
mod tests {
    use super::super::{replacement_files, scan};
    use super::*;
    use std::fs;

    /// A mods folder of made-up mods in the system's temporary folder.
    fn folder(name: &str, mods: &[(&str, &str)]) -> std::path::PathBuf {
        let root = std::env::temp_dir().join(format!("kh2rw-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        for (id, manifest) in mods {
            let dir = root.join(id);
            fs::create_dir_all(dir.join("files/obj")).unwrap();
            fs::write(dir.join("mod.json"), manifest).unwrap();
            fs::write(dir.join("files/obj/TEST.mdlx"), id.as_bytes()).unwrap();
        }
        root
    }

    /// A mod stands after what it needs and is the only one moved; a circle
    /// keeps its order with a warning on each of its mods and drops none;
    /// and a mod keeps a file over the mod it needs, though it is lower in
    /// the list.
    #[test]
    fn a_mod_comes_after_what_it_needs_and_a_circle_keeps_its_order() {
        let root = folder(
            "needs-order",
            &[
                (
                    "a-patch",
                    r#"{"name":"Patch","dependencies":["D-BASE.kh2mod"]}"#,
                ),
                ("b-plain", r#"{"name":"Plain"}"#),
                (
                    "c-ring",
                    r#"{"name":"Ring","dependencies":[{"id":"Loop"}]}"#,
                ),
                ("d-base", r#"{"name":"Base"}"#),
                ("e-loop", r#"{"name":"Loop","dependencies":["c-ring", 7]}"#),
            ],
        );
        let entries = scan(&root);
        let ids: Vec<&str> = entries.iter().map(Entry::id).collect();
        assert_eq!(ids, ["b-plain", "c-ring", "d-base", "a-patch", "e-loop"]);
        let said = |id: &str| match entries.iter().find(|e| e.id() == id) {
            Some(Entry::Mod(m)) => m.warnings.clone(),
            _ => panic!("{id} is a mod"),
        };
        assert_eq!(
            said("c-ring"),
            [
                "Its \"dependencies\" go round in a circle with \"Loop\"; their order in the list is left as it is."
            ]
        );
        // The entry that names no mod is a warning, never a refusal.
        assert_eq!(said("e-loop").len(), 2);
        assert!(said("a-patch").is_empty() && said("b-plain").is_empty());

        // All five replace one file: the first in the list keeps it, but
        // the patch keeps it over the mod it needs.
        let state = State::default();
        let order: Vec<&str> = apply_order(&entries)
            .into_iter()
            .map(|i| entries[i].id())
            .collect();
        assert_eq!(order, ["e-loop", "d-base", "a-patch", "c-ring", "b-plain"]);
        let (_, lost) = replacement_files(&entries, &state);
        assert_eq!(lost.get("a-patch"), Some(&("Plain".to_owned(), 1)));
        assert_eq!(lost.get("d-base"), Some(&("Plain".to_owned(), 1)));
        let mut state = state;
        state.enabled.insert("b-plain".into(), false);
        state.enabled.insert("c-ring".into(), false);
        let (_, lost) = replacement_files(&entries, &state);
        assert_eq!(lost.get("d-base"), Some(&("Patch".to_owned(), 1)));
        assert_eq!(lost.get("a-patch"), None);
        let _ = fs::remove_dir_all(&root);
    }

    /// The Mods screen's words for a needed mod that is not installed, is
    /// turned off, is too old or cannot be read; a need that is met says
    /// nothing.
    #[test]
    fn unmet_needs_are_said_in_plain_words() {
        let root = folder(
            "needs-words",
            &[
                ("camera", r#"{"name":"Better Camera","version":"1.0"}"#),
                ("hud", r#"{"name":"HUD Pack","version":"v1.10.0"}"#),
                ("torn", r#"{"name":"Torn","#),
                (
                    "main",
                    r#"{"name":"Main","dependencies":[
                        {"id":"better camera","version":1.2},
                        {"id":"hud","version":"1.9"},
                        "Gone", {"id":"Gone Too","version":"2"}, "torn",
                        {"id":"HUD.zip","version":"soon"}]}"#,
                ),
            ],
        );
        let entries = scan(&root);
        let Some(Entry::Mod(main)) = entries.iter().find(|e| e.id() == "main") else {
            panic!("main is a mod")
        };
        // (The second entry for the HUD mod is the same need again.)
        assert_eq!(main.dependencies.len(), 5);
        assert!(main.warnings.is_empty(), "{:?}", main.warnings);
        let mut state = State::default();
        assert_eq!(
            warnings(&entries, &state, main),
            [
                "Needs \"Better Camera\" 1.2 or later; 1.0 is installed.",
                "Needs \"Gone\", which is not installed.",
                "Needs \"Gone Too\" 2 or later, which is not installed.",
                "Needs \"torn\", which is in the mods folder but cannot be read.",
            ]
        );
        state.enabled.insert("hud".into(), false);
        assert_eq!(
            warnings(&entries, &state, main)[1],
            "Needs \"HUD Pack\", which is turned off."
        );
        assert_eq!(
            listed(&entries, main).unwrap(),
            "Needs other mods: \"Better Camera\" 1.2 or later, \"HUD Pack\" 1.9 or later, \"Gone\", \"Gone Too\" 2 or later, \"torn\"."
        );
        let _ = fs::remove_dir_all(&root);
    }
}

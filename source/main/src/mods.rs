//! Mods (docs/mods.md): folders the player drops into the `mods` folder,
//! each with a `mod.json` (name, author, version, description, logo) and a
//! `files` folder of replacements for the installed game's files. The title's
//! MODS row lists them and turns each on or off (`screen`); what is on is
//! remembered in `mods.json` beside the launcher's settings.
//! [rewrite design: the original has no mods]
//!
//! A mod is data only: nothing in it is run. Its files are read in place of
//! the game's own by `data::mod_files` (a file by the path the game uses, a
//! remastered picture by its name under that path); the installed game is
//! never written, and its source check is unchanged. A folder that cannot be
//! read as a mod is listed with what is wrong and left out; a replacement
//! that cannot be read falls back to the game's own file.
//!
//! The enabled mods are applied once, as the game starts (`apply_at_start`):
//! parts decode and keep what they read, so a change made on the Mods screen
//! takes effect at the next start (the screen offers to restart). Unattended
//! runs (captures, tours) load no mods unless `KH2RW_MODS_DIR` names a
//! folder, so evidence runs stay on the installed files.
use data::mod_files::{ModFiles, Target};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs;
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

pub mod screen;

/// The folder mods go in, beside the game's executable.
pub const FOLDER: &str = "mods";
/// A mod's description file, in its folder.
pub const MANIFEST: &str = "mod.json";
/// A mod's replacement files, in its folder.
pub const FILES: &str = "files";
/// Which mods are on, beside the launcher's settings.
pub const STATE: &str = "mods.json";
/// Names another folder for the mods (and lets an unattended run load them).
pub const DIR_ENV: &str = "KH2RW_MODS_DIR";

const MANIFEST_LIMIT: u64 = 64 << 10;
/// Folders looked at in the mods folder, and files and depth in one mod.
const MAX_MODS: usize = 200;
const MAX_FILES: usize = 20_000;
const MAX_DEPTH: u32 = 16;
/// Text kept from a `mod.json` (characters).
const NAME_CHARS: usize = 48;
const SMALL_CHARS: usize = 40;
const DESCRIPTION_CHARS: usize = 600;

/// One replacement file of a mod.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModFile {
    pub target: Target,
    pub file: PathBuf,
}

/// A mod read from its folder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mod {
    /// The folder's name in the mods folder: what `mods.json` remembers.
    pub id: String,
    /// The folder holding `mod.json`.
    pub dir: PathBuf,
    pub name: String,
    pub author: String,
    pub version: String,
    pub description: String,
    /// The logo picture (a PNG), when the mod names one that exists.
    pub logo: Option<PathBuf>,
    pub enabled_by_default: bool,
    pub files: Vec<ModFile>,
    /// What the Mods screen says is wrong with it (it still loads).
    pub warnings: Vec<String>,
}

/// One thing found in the mods folder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Entry {
    Mod(Box<Mod>),
    /// Something that is not a usable mod: its name and why.
    Broken {
        id: String,
        why: String,
    },
}

impl Entry {
    pub fn id(&self) -> &str {
        match self {
            Entry::Mod(m) => &m.id,
            Entry::Broken { id, .. } => id,
        }
    }
}

/// Which mods are on. A mod not listed follows its `enabled_by_default`.
#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct State {
    #[serde(default)]
    pub enabled: BTreeMap<String, bool>,
}

impl State {
    pub fn on(&self, m: &Mod) -> bool {
        self.enabled
            .get(&m.id)
            .copied()
            .unwrap_or(m.enabled_by_default)
    }
}

pub fn load_state(dir: &Path) -> State {
    read_limited(&dir.join(STATE), MANIFEST_LIMIT)
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default()
}

/// Written beside and renamed over, as the launcher's settings are.
pub fn save_state(dir: &Path, state: &State) -> io::Result<()> {
    fs::create_dir_all(dir)?;
    let next = dir.join(format!("{STATE}.new"));
    fs::write(&next, serde_json::to_vec_pretty(state)?)?;
    fs::rename(next, dir.join(STATE))
}

fn read_limited(path: &Path, limit: u64) -> io::Result<Vec<u8>> {
    let mut bytes = Vec::new();
    fs::File::open(path)?
        .take(limit + 1)
        .read_to_end(&mut bytes)?;
    if bytes.len() as u64 > limit {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "the file is larger than expected",
        ));
    }
    Ok(bytes)
}

/// Where the player puts mods: `KH2RW_MODS_DIR`; on Android the shared
/// folder's `mods`; for a build run from its checkout the checkout's `mods`
/// (its `target` folder is the build's to clear); else `mods` beside the
/// executable.
pub fn mods_dir() -> PathBuf {
    if let Some(dir) = std::env::var_os(DIR_ENV).filter(|d| !d.is_empty()) {
        return PathBuf::from(dir);
    }
    if let Some(folders) = validation::host::app_folders() {
        return folders.games.join(FOLDER);
    }
    let Ok(exe) = std::env::current_exe() else {
        return crate::launcher::data_dir().join(FOLDER);
    };
    let beside = exe.parent().unwrap_or(Path::new(".")).join(FOLDER);
    if beside.is_dir() {
        return beside;
    }
    exe.ancestors()
        .skip(2)
        .take(3)
        .find(|up| up.join("Cargo.toml").is_file() && up.join("source/main").is_dir())
        .map_or(beside, |checkout| checkout.join(FOLDER))
}

/// Where `mods.json` is kept: beside the launcher's settings, or in the
/// folder `KH2RW_MODS_DIR` names (a run pointed at another folder leaves the
/// player's own choices alone).
pub fn state_dir() -> PathBuf {
    match std::env::var_os(DIR_ENV).filter(|d| !d.is_empty()) {
        Some(dir) => PathBuf::from(dir),
        None => crate::launcher::data_dir(),
    }
}

/// Text from a `mod.json` as the screen shows it: no control characters, at
/// most `limit` characters.
fn clean(text: &str, limit: usize, lines: bool) -> String {
    let mut out: String = text
        .chars()
        .map(|c| if c == '\t' { ' ' } else { c })
        .filter(|&c| !c.is_control() || (lines && c == '\n'))
        .collect();
    out = out.trim().to_owned();
    if out.chars().count() > limit {
        out = out.chars().take(limit.saturating_sub(1)).collect();
        out.push('…');
    }
    out
}

/// A `mod.json` value as text: a string, or a number written without quotes
/// (`"version": 1.2`).
fn text_of(value: &serde_json::Value) -> Option<String> {
    match value {
        serde_json::Value::String(s) => Some(s.clone()),
        serde_json::Value::Number(n) => Some(n.to_string()),
        _ => None,
    }
}

/// A path written in a `mod.json`, kept inside the mod's folder: no drive,
/// no root, no `..`.
fn inside(dir: &Path, written: &str) -> Option<PathBuf> {
    let relative = Path::new(written);
    let plain = relative
        .components()
        .all(|c| matches!(c, std::path::Component::Normal(_)));
    (plain && !written.is_empty()).then(|| dir.join(relative))
}

/// The mods folder's contents: the mods in folder-name order (the order
/// that settles which mod keeps a file two of them replace), then what
/// could not be read as one. A missing folder is empty.
pub fn scan(dir: &Path) -> Vec<Entry> {
    let mut found: Vec<(String, PathBuf, bool)> = fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let name = e.file_name().to_string_lossy().into_owned();
            let is_dir = e.file_type().ok()?.is_dir();
            // The folder's own notes and hidden files are not mods.
            let skip = name.starts_with('.') || name.to_ascii_lowercase().starts_with("readme");
            (!skip).then(|| (name, e.path(), is_dir))
        })
        .collect();
    found.sort_by_key(|(name, ..)| name.to_lowercase());
    found.truncate(MAX_MODS);
    let mut entries: Vec<Entry> = found
        .into_iter()
        .filter_map(|(id, path, is_dir)| {
            if is_dir {
                return Some(read_mod(id, &path));
            }
            // A download still packed is the usual slip.
            let packed = ["zip", "7z", "rar"].iter().any(|ext| {
                path.extension()
                    .is_some_and(|e| e.eq_ignore_ascii_case(ext))
            });
            packed.then(|| Entry::Broken {
                id,
                why: "This is still packed. Unpack it and put the folder here.".into(),
            })
        })
        .collect();
    // A stable sort: each group keeps its name order.
    entries.sort_by_key(|e| matches!(e, Entry::Broken { .. }));
    entries
}

/// The folder holding `mod.json`: `dir`, or its one subfolder that has it
/// (an archive unpacked into a folder of the same name).
fn manifest_dir(dir: &Path) -> Option<PathBuf> {
    if dir.join(MANIFEST).is_file() {
        return Some(dir.to_path_buf());
    }
    let mut inner = fs::read_dir(dir)
        .ok()?
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.join(MANIFEST).is_file());
    let first = inner.next()?;
    inner.next().is_none().then_some(first)
}

fn read_mod(id: String, folder: &Path) -> Entry {
    let broken = |why: String| Entry::Broken {
        id: id.clone(),
        why,
    };
    let Some(dir) = manifest_dir(folder) else {
        return broken(format!("There is no {MANIFEST} in this folder."));
    };
    let bytes = match read_limited(&dir.join(MANIFEST), MANIFEST_LIMIT) {
        Ok(b) => b,
        Err(e) => return broken(format!("{MANIFEST} could not be read: {e}.")),
    };
    // Notepad's UTF-8 mark is not part of the text.
    let text = bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(&bytes);
    let value: serde_json::Value = match serde_json::from_slice(text) {
        Ok(v) => v,
        Err(e) => return broken(format!("{MANIFEST} has a mistake: {e}.")),
    };
    let Some(map) = value.as_object() else {
        return broken(format!("{MANIFEST} must be one {{ ... }} block."));
    };
    let mut warnings = Vec::new();
    let mut field = |key: &str, limit: usize, lines: bool| -> String {
        match map.get(key) {
            None | Some(serde_json::Value::Null) => String::new(),
            Some(v) => match text_of(v) {
                Some(t) => clean(&t, limit, lines),
                None => {
                    warnings.push(format!(
                        "\"{key}\" in {MANIFEST} is not text; it was left out."
                    ));
                    String::new()
                }
            },
        }
    };
    let mut name = field("name", NAME_CHARS, false);
    let author = field("author", SMALL_CHARS, false);
    let version = field("version", SMALL_CHARS, false);
    let description = field("description", DESCRIPTION_CHARS, true);
    let logo_written = field("logo", 260, false);
    if name.is_empty() {
        name = clean(&id, NAME_CHARS, false);
        warnings.push(format!(
            "{MANIFEST} has no \"name\"; the folder's name is shown."
        ));
    }
    let enabled_by_default = match map.get("enabled_by_default") {
        None | Some(serde_json::Value::Null) => true,
        Some(serde_json::Value::Bool(b)) => *b,
        Some(_) => {
            warnings.push(format!(
                "\"enabled_by_default\" in {MANIFEST} must be true or false."
            ));
            true
        }
    };
    // The logo: the one named, else `logo.png` when it is there.
    let logo = if logo_written.is_empty() {
        Some(dir.join("logo.png")).filter(|p| p.is_file())
    } else {
        match inside(&dir, &logo_written) {
            Some(p) if p.is_file() => Some(p),
            Some(_) => {
                warnings.push(format!(
                    "The logo \"{logo_written}\" is not in the mod's folder."
                ));
                None
            }
            None => {
                warnings.push(
                    "The logo must be a file inside the mod's folder (no \"..\" or drive)."
                        .to_owned(),
                );
                None
            }
        }
    };
    let mut files = Vec::new();
    let mut count = 0;
    let complete = walk(&dir.join(FILES), "", MAX_DEPTH, &mut count, &mut files);
    if !complete {
        warnings.push(format!(
            "Only the first {MAX_FILES} files (or {MAX_DEPTH} folders deep) are used."
        ));
    }
    Entry::Mod(Box::new(Mod {
        id,
        dir,
        name,
        author,
        version,
        description,
        logo,
        enabled_by_default,
        files,
        warnings,
    }))
}

/// Every file under `folder` (a mod's `files`, then its subfolders) with
/// what it replaces, in name order; false when a limit cut the walk short.
fn walk(
    folder: &Path,
    prefix: &str,
    depth: u32,
    count: &mut usize,
    out: &mut Vec<ModFile>,
) -> bool {
    let mut entries: Vec<_> = fs::read_dir(folder)
        .into_iter()
        .flatten()
        .flatten()
        .collect();
    entries.sort_by_key(|e| e.file_name());
    let mut complete = true;
    for entry in entries {
        let name = entry.file_name().to_string_lossy().into_owned();
        let Ok(kind) = entry.file_type() else {
            continue;
        };
        // Notes and hidden files beside the replacements are not game files.
        if name.starts_with('.')
            || (prefix.is_empty() && name.to_ascii_lowercase().starts_with("readme"))
        {
            continue;
        }
        let relative = if prefix.is_empty() {
            name
        } else {
            format!("{prefix}/{name}")
        };
        if kind.is_dir() {
            if depth == 0 {
                complete = false;
                continue;
            }
            complete &= walk(&entry.path(), &relative, depth - 1, count, out);
        } else if kind.is_file() {
            if *count >= MAX_FILES {
                return false;
            }
            *count += 1;
            if let Some(target) = Target::of(&relative) {
                out.push(ModFile {
                    target,
                    file: entry.path(),
                });
            }
        }
    }
    complete
}

/// The files the enabled mods replace, and for each mod that lost files to
/// one above it in the list: that mod's name and how many files.
pub fn active_files(
    entries: &[Entry],
    state: &State,
) -> (ModFiles, HashMap<String, (String, usize)>) {
    let mut files = ModFiles::default();
    let mut owner: HashMap<(bool, [u8; 16], String), &str> = HashMap::new();
    let mut lost: HashMap<String, (String, usize)> = HashMap::new();
    for m in entries.iter().filter_map(|e| match e {
        Entry::Mod(m) if state.on(m) => Some(m),
        _ => None,
    }) {
        for f in &m.files {
            let key = match &f.target {
                Target::Original { .. } => (false, f.target.name_hash(), String::new()),
                Target::Remastered { name, .. } => {
                    (true, f.target.name_hash(), name.to_ascii_lowercase())
                }
            };
            if files.add(&f.target, f.file.clone()) {
                owner.insert(key, &m.name);
            } else if let Some(winner) = owner.get(&key) {
                let entry = lost
                    .entry(m.id.clone())
                    .or_insert_with(|| ((*winner).to_owned(), 0));
                entry.1 += 1;
            }
        }
    }
    (files, lost)
}

/// Adds a warning to each mod whose files name nothing the installed game
/// has (`known`: every path digest of its packages).
pub fn check_against(entries: &mut [Entry], known: &HashSet<[u8; 16]>) {
    for e in entries {
        let Entry::Mod(m) = e else { continue };
        let missing: Vec<&ModFile> = m
            .files
            .iter()
            .filter(|f| !known.contains(&f.target.name_hash()))
            .collect();
        if let Some(first) = missing.first() {
            let n = missing.len();
            m.warnings.push(format!(
                "{n} file{} match{} nothing in the game, e.g. {}. Names must match the game's exactly, capitals included.",
                if n == 1 { "" } else { "s" },
                if n == 1 { "es" } else { "" },
                first.target.path()
            ));
        }
    }
}

/// The mods this run started with (folder name and name, in list order).
static APPLIED: OnceLock<Vec<(String, String)>> = OnceLock::new();

/// The mods applied as the game started: each one's folder name and name.
pub fn applied() -> &'static [(String, String)] {
    APPLIED.get().map_or(&[], Vec::as_slice)
}

/// Every path digest of the installed packages, for `check_against`; None
/// when an index cannot be opened.
pub fn known_files(source: &data::probe_source::ProbeSource) -> Option<HashSet<[u8; 16]>> {
    let mut known = HashSet::new();
    for index in data::path_lookup::INDEXES {
        let checked = source.open_index(index).ok()?;
        known.extend(checked.inventory.entries.iter().map(|e| e.name_hash));
    }
    Some(known)
}

/// Reads the mods folder and hands the enabled mods' files to the package
/// reader, once, before the first part loads. An unattended run stays on
/// the installed files unless `KH2RW_MODS_DIR` is set.
pub fn apply_at_start(unattended: bool) {
    if APPLIED.get().is_some() {
        return;
    }
    let named = std::env::var_os(DIR_ENV).is_some_and(|d| !d.is_empty());
    if unattended && !named {
        let _ = APPLIED.set(Vec::new());
        return;
    }
    let entries = scan(&mods_dir());
    let state = load_state(&state_dir());
    let (files, _) = active_files(&entries, &state);
    let names: Vec<(String, String)> = entries
        .iter()
        .filter_map(|e| match e {
            Entry::Mod(m) if state.on(m) => Some((m.id.clone(), m.name.clone())),
            _ => None,
        })
        .collect();
    for e in &entries {
        if let Entry::Broken { id, why } = e {
            eprintln!("Mod folder \"{id}\" left out: {why}");
        }
    }
    if !names.is_empty() {
        let list: Vec<&str> = names.iter().map(|(_, name)| name.as_str()).collect();
        eprintln!(
            "Mods on: {} ({} file{} replaced).",
            list.join(", "),
            files.len(),
            if files.len() == 1 { "" } else { "s" }
        );
    }
    data::mod_files::set(Some(files));
    let _ = APPLIED.set(names);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A mods folder of synthetic bytes: a good mod, one whose `mod.json` is
    /// broken, a folder without one, an archive, and two mods replacing the
    /// same file. Nothing crashes, the bad ones are named, and the first mod
    /// in the list keeps a contested file.
    #[test]
    fn mods_folder_is_read_and_bad_mods_are_left_out() {
        let root = std::env::temp_dir().join(format!("kh2rw-mods-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let put = |path: &str, bytes: &[u8]| {
            let path = root.join(path);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, bytes).unwrap();
        };
        put(
            "a-good/mod.json",
            b"\xEF\xBB\xBF{\"name\":\"Good\",\"version\":1.5,\"logo\":\"../x.png\",\"description\":\"Line\\none\"}",
        );
        put("a-good/files/obj/TEST.mdlx", b"first");
        put("a-good/files/remastered/obj/TEST.mdlx/-0.dds", b"picture");
        put("a-good/files/README.txt", b"notes");
        put("b-second/inner/mod.json", b"{\"enabled_by_default\":false}");
        put("b-second/inner/files/obj/TEST.mdlx", b"second");
        put("c-broken/mod.json", b"{\"name\": \"Broken\",}");
        put("d-empty/readme.txt", b"no manifest");
        put("e-packed.zip", b"PK");
        put("README.txt", b"the folder's own notes");

        let mut entries = scan(&root);
        let ids: Vec<&str> = entries.iter().map(Entry::id).collect();
        assert_eq!(
            ids,
            ["a-good", "b-second", "c-broken", "d-empty", "e-packed.zip"]
        );
        let Entry::Mod(good) = &entries[0] else {
            panic!("a-good is a mod")
        };
        assert_eq!((good.name.as_str(), good.version.as_str()), ("Good", "1.5"));
        assert_eq!(good.description, "Line\none");
        // The logo outside the folder is refused; the notes are not a game file.
        assert!(good.logo.is_none() && good.warnings.len() == 1);
        assert_eq!(good.files.len(), 2);
        let Entry::Mod(second) = &entries[1] else {
            panic!("b-second is a mod, found one folder down")
        };
        assert_eq!(second.name, "b-second");
        assert!(!second.enabled_by_default);
        assert!(
            entries[2..]
                .iter()
                .all(|e| matches!(e, Entry::Broken { .. }))
        );

        // Off by default until the player turns it on; then the mod above
        // keeps the file both replace.
        let mut state = State::default();
        let (files, lost) = active_files(&entries, &state);
        assert_eq!((files.len(), lost.len()), (2, 0));
        state.enabled.insert("b-second".into(), true);
        let (files, lost) = active_files(&entries, &state);
        assert_eq!(files.len(), 2);
        assert_eq!(lost.get("b-second"), Some(&("Good".to_owned(), 1)));

        // What is on survives a save and a load.
        save_state(&root, &state).unwrap();
        assert_eq!(load_state(&root), state);

        // Files the game does not have are pointed out.
        let known = HashSet::from([data::path_lookup::md5(b"obj/OTHER.mdlx")]);
        check_against(&mut entries, &known);
        let Entry::Mod(good) = &entries[0] else {
            unreachable!()
        };
        assert!(
            good.warnings
                .last()
                .unwrap()
                .starts_with("2 files match nothing")
        );
        let _ = fs::remove_dir_all(&root);
    }
}

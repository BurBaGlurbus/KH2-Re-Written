//! Mods (docs/mods.md): `.kh2mod` files the player drops into the `mods`
//! folder. A `.kh2mod` is a ZIP archive holding a `mod.json` (name, author,
//! version, description, logo), a logo and a `files` folder of replacements
//! for the installed game's files; it is read as it is, never unpacked. The
//! same contents kept as a plain folder are a mod too (how one is made and
//! tried before it is exported). The title's MODS row lists them and turns
//! each on or off (`screen`); what is on is remembered in `mods.json` beside
//! the launcher's settings. [rewrite design: the original has no mods]
//!
//! An OpenKH mod (a folder or archive with a `mod.yml`) is taken the same
//! way; `openkh` reads it and says what of it cannot be applied.
//!
//! A mod is data only: nothing in it is run. Its files are read in place of
//! the game's own by `data::mod_files` (a file by the path the game uses, a
//! remastered picture by its name under that path); the installed game is
//! never written, and its source check is unchanged. Something that cannot
//! be read as a mod is listed with what is wrong and left out; a replacement
//! that cannot be read falls back to the game's own file.
//!
//! A mod may name other mods it needs (`dependencies`): it is put after them
//! in the mods' order, and the Mods screen says which of them is not there.
//! Nothing is fetched or turned on for it.
//!
//! The enabled mods are applied once, as the game starts (`apply_at_start`):
//! parts decode and keep what they read, so a change made on the Mods screen
//! takes effect at the next start (the screen offers to restart). Unattended
//! runs (captures, tours) load no mods unless `KH2RW_MODS_DIR` names a
//! folder, so evidence runs stay on the installed files.
use data::mod_files::{Change, ModFiles, Source, Target};
use data::{mod_format, zip_archive};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::fs;
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};

pub mod code;
pub mod creator;
pub mod dependencies;
pub mod hot_reload;
pub mod keyboard;
pub mod openkh;
pub mod pcpatch;
pub mod preload_panel;
pub mod scenes;
pub mod screen;
pub mod video;

/// The folder mods go in, beside the game's executable.
pub const FOLDER: &str = "mods";
/// A packed mod's file extension.
pub const EXTENSION: &str = "kh2mod";
/// A Mythril Studio project's extension: the same ZIP of a mod folder, with
/// the Studio's save points under a dot name (`data::mod_format`).
pub const PROJECT_EXTENSION: &str = "mspproj";
/// A mod's description file.
pub const MANIFEST: &str = "mod.json";
/// A mod's replacement files.
pub const FILES: &str = "files";
/// The folder of a mod's own new files (pictures, sounds, models and the
/// like), in subfolders by kind: `assets/images`, `assets/sounds`,
/// `assets/models`, `assets/fonts`, `assets/data`. [rewrite design]
pub const ASSETS: &str = "assets";
/// Where the Mods screen writes the `.kh2mod` of a folder mod, in the mods
/// folder (not read as a mod).
pub const EXPORTED: &str = "exported";
/// Which mods are on, beside the launcher's settings.
pub const STATE: &str = "mods.json";
/// Names another folder for the mods (and lets an unattended run load them).
pub const DIR_ENV: &str = "KH2RW_MODS_DIR";

const MANIFEST_LIMIT: u64 = 64 << 10;
/// Things looked at in the mods folder, and files and depth in one mod.
const MAX_MODS: usize = 200;
const MAX_FILES: usize = 20_000;
const MAX_DEPTH: u32 = 16;
/// The largest file an export packs (the archive stays below 4 GiB).
const EXPORT_FILE_LIMIT: u64 = 1 << 30;
/// Text kept from a `mod.json` (characters).
const NAME_CHARS: usize = 48;
const SMALL_CHARS: usize = 40;
const DESCRIPTION_CHARS: usize = 600;

/// The mods folder's own note, written once.
const README: &str = "Mods for Kingdom Hearts II Re:Written\r\n\
\r\n\
Put .kh2mod files in this folder, then choose MODS on the title screen\r\n\
to turn each one on or off. A mod shows up in the list as soon as it is\r\n\
here; a change takes effect when the game restarts.\r\n\
\r\n\
Inside a mod: mod.json (its name and description), logo.png, a \"files\"\r\n\
folder for files that replace the game's, and an \"assets\" folder for new\r\n\
files of its own (assets/images, assets/sounds and so on).\r\n\
\r\n\
A mod kept as a plain folder (with a mod.json in it) works here too, and\r\n\
so do OpenKH mods (with a mod.yml) and .kh2pcpatch patches.\r\n\
The \"exported\" folder is where the Mods screen writes the .kh2mod of a\r\n\
folder mod; nothing in it is loaded.\r\n";

/// One replacement file of a mod.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModFile {
    pub target: Target,
    pub source: Source,
}

/// A mod's change to one of the game's files as it is read (an OpenKH
/// mod's `binarc`, `kh2msg` and the like).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModEdits {
    /// The game's path of the file.
    pub path: String,
    pub change: Change,
}

/// A mod read from its `.kh2mod` or its folder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mod {
    /// Its name in the mods folder (the file's or the folder's): what
    /// `mods.json` remembers.
    pub id: String,
    /// The `.kh2mod` file, or the folder holding `mod.json`.
    pub place: PathBuf,
    /// A `.kh2mod` (or `.zip`), read in place.
    pub packed: bool,
    /// An OpenKH mod (`mod.yml`).
    pub openkh: bool,
    /// The mod format its `mod.json` was written in
    /// (`data::mod_format`; 1 when it names none, and for OpenKH mods and
    /// PC patches, whose formats are other tools').
    pub format: u32,
    pub name: String,
    pub author: String,
    pub version: String,
    pub description: String,
    /// The logo picture (a PNG), when the mod has the one it names.
    pub logo: Option<Source>,
    pub enabled_by_default: bool,
    /// The other mods it needs (`dependencies`): it stands after them in
    /// the mods' order, and the Mods screen says which is not there.
    pub dependencies: Vec<dependencies::Dependency>,
    pub files: Vec<ModFile>,
    pub edits: Vec<ModEdits>,
    /// What it adds to the game with the Creator Kit (`creator`).
    pub creations: Vec<data::creations::AttackCreation>,
    /// The spells it creates (`create/magic`).
    pub spells: Vec<data::creations::SpellCreation>,
    /// New items, and abilities made by the mod given to items.
    pub items: Vec<data::creations::ItemCreation>,
    /// New enemies: the game's row each is based on, and its own row.
    pub enemies: Vec<(u16, u16)>,
    /// Users' own models the mod's item recipes give items.
    pub models: Vec<ItemModel>,
    /// Its program, when it is a code mod (`code`).
    pub code: Option<Box<code::CodeMod>>,
    /// Its own new files (`assets/`), each by its path from there: what
    /// its code reads (host API 1.13). Its recipes and `mod.json` name
    /// them by their whole path in the mod, as they name any of its files.
    pub assets: Vec<(String, Source)>,
    /// The parts the player may add on the Mods screen (an OpenKH asset's
    /// `collectionOptional`), off until chosen (`State::options`).
    pub optional: Vec<OptionalPart>,
    /// Paths it changes only when the installed game has the file (an
    /// OpenKH asset's `required: true`); for a file the game lacks the
    /// change is left out, as OpenKH leaves it out.
    pub required: Vec<String>,
    /// How many of its changes are Lua scripts or DLLs, which are never run
    /// here (an OpenKH mod's `scripts/` and `dlls/`).
    pub never_run: usize,
    /// What the Mods screen says is wrong with it (it still loads).
    pub warnings: Vec<String>,
}

impl Mod {
    /// Only Lua scripts or DLLs: nothing of it can ever do anything here.
    pub fn lua_only(&self) -> bool {
        self.never_run > 0
            && self.files.is_empty()
            && self.edits.is_empty()
            && self.code.is_none()
            && self.creations.is_empty()
            && self.spells.is_empty()
            && self.items.is_empty()
            && self.enemies.is_empty()
    }
}

/// One optional part of a mod (OpenKH's `collectionOptional`): an asset
/// the player turns on or off by itself on the Mods screen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OptionalPart {
    /// The asset's name in `mod.yml` (its game path): what OpenKH and
    /// `mods.json` know it by.
    pub name: String,
    pub files: Vec<ModFile>,
    pub edits: Vec<ModEdits>,
    /// Paths of it kept to installed files (`Mod::required`).
    pub required: Vec<String>,
    /// It is a Lua script or a DLL, which never runs here.
    pub never_run: bool,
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
    /// The files chosen for code mods' `needs`: mod id -> need id -> path.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub needs: BTreeMap<String, BTreeMap<String, PathBuf>>,
    /// The needs the player skipped when the game asked for them at its
    /// start: mod id -> need ids (asked again only from Settings).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub skipped: BTreeMap<String, BTreeSet<String>>,
    /// The optional parts turned on: mod id -> the parts' names
    /// (`OptionalPart::name`). A part not listed is off, as in OpenKH.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub options: BTreeMap<String, BTreeSet<String>>,
}

impl State {
    pub fn on(&self, m: &Mod) -> bool {
        self.enabled
            .get(&m.id)
            .copied()
            .unwrap_or(m.enabled_by_default)
    }

    /// Whether the optional part `name` of a mod is turned on.
    pub fn option_on(&self, mod_id: &str, name: &str) -> bool {
        self.options.get(mod_id).is_some_and(|o| o.contains(name))
    }

    /// Turns the optional part `name` of a mod on or off.
    pub fn set_option(&mut self, mod_id: &str, name: &str, on: bool) {
        if on {
            self.options
                .entry(mod_id.to_owned())
                .or_default()
                .insert(name.to_owned());
        } else if let Some(o) = self.options.get_mut(mod_id) {
            o.remove(name);
            if o.is_empty() {
                self.options.remove(mod_id);
            }
        }
    }

    /// The optional parts of `m` that are turned on.
    pub fn parts_on<'a>(&'a self, m: &'a Mod) -> impl Iterator<Item = &'a OptionalPart> + 'a {
        m.optional
            .iter()
            .filter(move |p| self.option_on(&m.id, &p.name))
    }

    /// The file chosen for a mod's need.
    pub fn chosen(&self, mod_id: &str, need: &str) -> Option<&PathBuf> {
        self.needs.get(mod_id).and_then(|n| n.get(need))
    }

    pub fn skipped(&self, mod_id: &str, need: &str) -> bool {
        self.skipped.get(mod_id).is_some_and(|s| s.contains(need))
    }

    /// Remembers the file chosen for a need (no longer skipped).
    pub fn choose(&mut self, mod_id: &str, need: &str, path: PathBuf) {
        self.needs
            .entry(mod_id.to_owned())
            .or_default()
            .insert(need.to_owned(), path);
        if let Some(s) = self.skipped.get_mut(mod_id) {
            s.remove(need);
            if s.is_empty() {
                self.skipped.remove(mod_id);
            }
        }
    }

    /// Remembers that the player went on without the need's file.
    pub fn skip(&mut self, mod_id: &str, need: &str) {
        if let Some(n) = self.needs.get_mut(mod_id) {
            n.remove(need);
            if n.is_empty() {
                self.needs.remove(mod_id);
            }
        }
        self.skipped
            .entry(mod_id.to_owned())
            .or_default()
            .insert(need.to_owned());
    }
}

/// One file an enabled code mod needs, and what the player answered.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModNeed {
    pub mod_id: String,
    pub mod_name: String,
    pub need: code_mods::Need,
    pub chosen: Option<PathBuf>,
    pub skipped: bool,
}

impl ModNeed {
    /// Chosen or skipped: not asked again as the game starts.
    pub fn answered(&self) -> bool {
        self.chosen.is_some() || self.skipped
    }
}

/// The needs of the enabled code mods, in the mods' order.
pub fn mod_needs(entries: &[Entry], state: &State) -> Vec<ModNeed> {
    let mut out = Vec::new();
    for e in entries {
        let Entry::Mod(m) = e else { continue };
        let Some(code) = m.code.as_ref().filter(|_| state.on(m)) else {
            continue;
        };
        for n in &code.spec.needs {
            out.push(ModNeed {
                mod_id: m.id.clone(),
                mod_name: m.name.clone(),
                need: n.clone(),
                chosen: state.chosen(&m.id, &n.id).cloned(),
                skipped: state.skipped(&m.id, &n.id),
            });
        }
    }
    out
}

/// The enabled code mods' needs, read from the mods folder now.
pub fn current_needs() -> Vec<ModNeed> {
    mod_needs(&scan(&mods_dir()), &load_state(&state_dir()))
}

/// Saves the player's answer to a need: a file, or None (skipped).
pub fn answer_need(mod_id: &str, need: &str, path: Option<PathBuf>) -> io::Result<()> {
    let dir = state_dir();
    let mut state = load_state(&dir);
    match path {
        Some(p) => state.choose(mod_id, need, p),
        None => state.skip(mod_id, need),
    }
    save_state(&dir, &state)
}

/// Where a mod's need is, found without asking (its `"find"`): for the
/// collection's own app, the game folder the launcher bound (`game`) first,
/// then the app's install in each Steam library (the registry's Steam
/// folder, the default ones and every library `libraryfolders.vdf` lists).
/// [rewrite design: the original has no mods]
pub fn find_need(need: &code_mods::Need, game: Option<&Path>) -> Option<PathBuf> {
    let find = need.find.as_ref()?;
    let app = find.steam_app.to_string();
    let mut apps: Vec<PathBuf> = Vec::new();
    if app == crate::launcher::install::APP_ID {
        apps.extend(game.map(Path::to_path_buf));
    }
    apps.extend(crate::launcher::install::steam_app_folders(&app));
    apps.into_iter()
        .map(|folder| folder.join(&find.path))
        .find(|candidate| find.fits(candidate, need.folder))
}

/// The need's file or folder from what the player chose: the choice itself,
/// or, for a need with a `"find"`, its path inside the chosen folder (the
/// game's folder chosen in place of a folder inside it). None: neither is
/// what the mod asked for.
pub fn fit_need(need: &code_mods::Need, chosen: &Path) -> Option<PathBuf> {
    let fits = |p: &Path| match &need.find {
        Some(f) => f.fits(p, need.folder),
        None if need.folder => p.is_dir(),
        None => p.is_file(),
    };
    if fits(chosen) {
        return Some(chosen.to_path_buf());
    }
    let inside = chosen.join(&need.find.as_ref()?.path);
    fits(&inside).then_some(inside)
}

/// Each enabled code mod's need with nothing usable chosen (never chosen,
/// skipped, or moved since) that the game finds by itself (`find_need`) is
/// chosen and saved; a chosen file that is gone and not found again is
/// forgotten, so the game asks for it. Returns how many were found.
pub fn find_needs(game: Option<&Path>) -> usize {
    let dir = state_dir();
    let mut state = load_state(&dir);
    let (mut found, mut changed) = (0, false);
    for n in mod_needs(&scan(&mods_dir()), &state) {
        if let Some(p) = &n.chosen {
            match fit_need(&n.need, p) {
                Some(q) if q == *p => continue,
                Some(q) => {
                    state.choose(&n.mod_id, &n.need.id, q);
                    changed = true;
                    continue;
                }
                None => {}
            }
        }
        match find_need(&n.need, game) {
            Some(p) => {
                eprintln!(
                    "Code mod \"{}\": {} found in the Steam install.",
                    n.mod_name, n.need.title
                );
                state.choose(&n.mod_id, &n.need.id, p);
                (found, changed) = (found + 1, true);
            }
            None if n.chosen.is_some() => {
                if let Some(chosen) = state.needs.get_mut(&n.mod_id) {
                    chosen.remove(&n.need.id);
                    if chosen.is_empty() {
                        state.needs.remove(&n.mod_id);
                    }
                }
                changed = true;
            }
            None => {}
        }
    }
    if changed && let Err(e) = save_state(&dir, &state) {
        eprintln!("The mods' found files were not saved: {e}");
    }
    found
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

/// Makes what the mods need when it is not there yet: the mods folder with
/// its note, and `mods.json` with nothing chosen. Nothing that exists is
/// changed. What it made, for the log.
pub fn make_first_files(mods: &Path, state: &Path) -> Vec<String> {
    let mut made = Vec::new();
    if !mods.is_dir() && fs::create_dir_all(mods).is_ok() {
        made.push(mods.display().to_string());
    }
    let has_note = fs::read_dir(mods).into_iter().flatten().flatten().any(|e| {
        e.file_name()
            .to_string_lossy()
            .to_ascii_lowercase()
            .starts_with("readme")
    });
    let note = mods.join("README.txt");
    if mods.is_dir() && !has_note && fs::write(&note, README).is_ok() {
        made.push(note.display().to_string());
    }
    let file = state.join(STATE);
    if !file.exists() && save_state(state, &State::default()).is_ok() {
        made.push(file.display().to_string());
    }
    made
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

/// A path as a mod's own (`/` between its parts): None for one that leaves
/// the mod (a drive, a root, `..`) or names nothing.
fn own_path(written: &str) -> Option<String> {
    let path = written.replace('\\', "/");
    let plain = !path.is_empty()
        && !path.contains(':')
        && path
            .split('/')
            .all(|part| !part.is_empty() && part != ".." && part != ".");
    plain.then_some(path)
}

/// A mod's files by their path inside it (`/` between the parts).
type Contents = Vec<(String, Source)>;

/// The file of `contents` at `path`, by its exact name, else whatever the
/// capitals.
fn find<'a>(contents: &'a Contents, path: &str) -> Option<&'a Source> {
    contents
        .iter()
        .find(|(p, _)| p == path)
        .or_else(|| contents.iter().find(|(p, _)| p.eq_ignore_ascii_case(path)))
        .map(|(_, source)| source)
}

/// `contents` (a mod of format `from`) with each recipe under `create/`
/// brought up to the current format (`mod_format::migrate_recipe`). A
/// recipe that cannot be read or brought up is kept as it is: its reader
/// then says what is wrong with it.
fn migrate_recipes(from: u32, contents: &Contents) -> Contents {
    contents
        .iter()
        .map(|(path, source)| {
            let lower = path.to_ascii_lowercase();
            if !(lower.starts_with("create/") && lower.ends_with(".json")) {
                return (path.clone(), source.clone());
            }
            let migrated = source
                .read(MANIFEST_LIMIT * 64)
                .ok()
                .and_then(|text| mod_format::migrate_recipe(from, path, &text).ok());
            match migrated {
                Some(bytes) => (
                    path.clone(),
                    Source::Made {
                        name: format!("{} (from mod format {from})", source.describe()),
                        bytes: std::sync::Arc::new(bytes),
                    },
                ),
                None => (path.clone(), source.clone()),
            }
        })
        .collect()
}

/// The mods folder's contents: the mods in the mods' order, then what could
/// not be read as one. A missing folder is empty.
///
/// The mods' order is the order of their file names, but with each mod
/// after the mods it needs (`dependencies::order`). It is the one order for
/// everything: the Mods screen's list, the code mods' starts, what the mods
/// create, and which mod keeps a file two of them replace
/// (`replacement_files`).
pub fn scan(dir: &Path) -> Vec<Entry> {
    let mut found: Vec<(String, PathBuf, bool)> = fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let name = e.file_name().to_string_lossy().into_owned();
            let is_dir = e.file_type().ok()?.is_dir();
            // The folder's own notes, hidden files, the exports and code
            // mods' caches and settings (there when the data folder is the
            // mods folder) are not mods.
            let skip = name.starts_with('.')
                || name.to_ascii_lowercase().starts_with("readme")
                || (is_dir && name.eq_ignore_ascii_case(EXPORTED))
                || (is_dir && name.eq_ignore_ascii_case(code::CACHE_FOLDER))
                || (is_dir && name.eq_ignore_ascii_case(code::SETTINGS_FOLDER));
            (!skip).then(|| (name, e.path(), is_dir))
        })
        .collect();
    found.sort_by_key(|(name, ..)| name.to_lowercase());
    found.truncate(MAX_MODS);
    let mut entries: Vec<Entry> = found
        .into_iter()
        .filter_map(|(id, path, is_dir)| read_entry(id, &path, is_dir, false))
        .collect();
    // A stable sort: each group keeps its name order.
    entries.sort_by_key(|e| matches!(e, Entry::Broken { .. }));
    dependencies::order(&mut entries);
    entries
}

/// The mod at `path` (a folder, a `.kh2mod` or `.zip`, a `.kh2pcpatch`)
/// read as the mods folder reads it, by its file or folder name; a Mythril
/// Studio project (`.mspproj`, the same ZIP) is read too, as a compatibility
/// check does. None for a file that is no kind of mod.
pub fn read_path(path: &Path) -> Option<Entry> {
    let id = path.file_name()?.to_string_lossy().into_owned();
    read_entry(id, path, path.is_dir(), true)
}

fn read_entry(id: String, path: &Path, is_dir: bool, projects: bool) -> Option<Entry> {
    let is = |ext: &str| {
        path.extension()
            .is_some_and(|e| e.eq_ignore_ascii_case(ext))
    };
    if is_dir {
        Some(read_folder(id, path))
    } else if is(EXTENSION) || is("zip") || (projects && is(PROJECT_EXTENSION)) {
        // A `.zip` that holds a mod is the same thing by another name.
        Some(read_packed(id, path))
    } else if is(pcpatch::EXTENSION) {
        Some(pcpatch::read(id, path))
    } else if is("7z") || is("rar") {
        Some(Entry::Broken {
            id,
            why: format!(
                "This kind of archive cannot be read. Unpack it and put the folder (or a .{EXTENSION}) here."
            ),
        })
    } else {
        None
    }
}

/// The folder holding `mod.json`: `dir`, or its one subfolder that has it
/// (an archive unpacked into a folder of the same name).
fn manifest_dir(dir: &Path) -> Option<PathBuf> {
    let has = |p: &Path| p.join(MANIFEST).is_file() || p.join(openkh::MANIFEST).is_file();
    if has(dir) {
        return Some(dir.to_path_buf());
    }
    let mut inner = fs::read_dir(dir)
        .ok()?
        .flatten()
        .map(|e| e.path())
        .filter(|p| has(p));
    let first = inner.next()?;
    inner.next().is_none().then_some(first)
}

/// Every file under `folder` by its path from there, in name order; false
/// when a limit cut the walk short. Hidden files and folders are left out.
fn walk(folder: &Path, prefix: &str, depth: u32, out: &mut Contents) -> bool {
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
        if name.starts_with('.') {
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
            complete &= walk(&entry.path(), &relative, depth - 1, out);
        } else if kind.is_file() {
            if out.len() >= MAX_FILES {
                return false;
            }
            out.push((relative, Source::File(entry.path())));
        }
    }
    complete
}

/// A mod kept as a folder.
fn read_folder(id: String, folder: &Path) -> Entry {
    let Some(dir) = manifest_dir(folder) else {
        return Entry::Broken {
            id,
            why: format!(
                "There is no {MANIFEST} (or OpenKH {}) in this folder.",
                openkh::MANIFEST
            ),
        };
    };
    let mut contents = Contents::new();
    let complete = walk(&dir, "", MAX_DEPTH, &mut contents);
    read_mod(id, dir, false, &contents, complete)
}

/// A `.kh2mod`: its files listed from the archive's directory, with
/// `mod.json` at its top or inside its one top folder (an archive made of
/// the mod's folder rather than of what is in it).
fn read_packed(id: String, archive: &Path) -> Entry {
    let broken = |why: String| Entry::Broken {
        id: id.clone(),
        why,
    };
    let listed =
        fs::File::open(archive).and_then(|file| zip_archive::list(&mut io::BufReader::new(file)));
    let entries = match listed {
        Ok(entries) => entries,
        Err(e) => return broken(format!("This file could not be read as a mod: {e}.")),
    };
    // Where the mod starts inside the archive.
    let is_manifest = |name: &str| {
        name.eq_ignore_ascii_case(MANIFEST) || name.eq_ignore_ascii_case(openkh::MANIFEST)
    };
    let at_top = entries.iter().any(|e| is_manifest(&e.name));
    let prefix = if at_top {
        String::new()
    } else {
        // (A mod downloaded from its repository as a ZIP is one folder in.)
        let mut inner: Vec<String> = entries
            .iter()
            .filter_map(|e| {
                let (folder, rest) = e.name.split_once('/')?;
                is_manifest(rest).then(|| format!("{folder}/"))
            })
            .collect();
        inner.dedup();
        match inner.as_slice() {
            [one] => one.clone(),
            _ => {
                return broken(format!(
                    "There is no {MANIFEST} (or OpenKH {}) in this file.",
                    openkh::MANIFEST
                ));
            }
        }
    };
    let mut contents = Contents::new();
    let mut complete = true;
    for entry in entries {
        let Some(path) = entry
            .name
            .strip_prefix(&prefix)
            .and_then(own_path)
            .filter(|p| !p.split('/').any(|part| part.starts_with('.')))
        else {
            continue;
        };
        if contents.len() >= MAX_FILES || path.split('/').count() > MAX_DEPTH as usize + 1 {
            complete = false;
            continue;
        }
        contents.push((
            path,
            Source::Packed {
                archive: archive.to_path_buf(),
                entry,
            },
        ));
    }
    read_mod(id, archive.to_path_buf(), true, &contents, complete)
}

/// `contents` with the files under `made` (a code mod's made folder) that
/// stand under `create/` or `files/` and that the mod does not hold
/// itself, in name order. [rewrite design: a code mod makes a world, a
/// room's map or a recipe from the player's own files at run time, so the
/// mod ships none of a game's bytes; the game reads them as it starts]
fn with_made_files(contents: &Contents, made: &Path) -> Contents {
    let mut out = contents.clone();
    if !made.is_dir() {
        return out;
    }
    let mut found = Contents::new();
    walk(made, "", MAX_DEPTH, &mut found);
    for (path, source) in found {
        let lower = path.to_ascii_lowercase();
        let allowed = lower.starts_with("create/") || lower.starts_with(&format!("{FILES}/"));
        if allowed && find(&out, &path).is_none() && out.len() < MAX_FILES {
            out.push((path, source));
        }
    }
    out
}

/// The mod that `contents` holds.
fn read_mod(
    id: String,
    place: PathBuf,
    packed: bool,
    contents: &Contents,
    complete: bool,
) -> Entry {
    // An OpenKH mod, when it has no description of this game's own.
    if find(contents, MANIFEST).is_none() && find(contents, openkh::MANIFEST).is_some() {
        return openkh::read(id, place, packed, contents, complete);
    }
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
    let mut map = match mod_format::read_manifest(&bytes) {
        Ok(map) => map,
        Err(why) => return broken(why),
    };
    // Its format: a newer one than this build reads is refused whole, an
    // older one brought up to date (`data::mod_format`, the one place).
    let format = match mod_format::migrate_manifest(&mut map) {
        Ok(format) => format,
        Err(why) => return broken(why.to_string()),
    };
    // A code mod's made files (host API 1.8): what it wrote into its cache's
    // `made` folder from the player's own install stands as its own files.
    let with_made;
    let contents = match map.get("code") {
        Some(serde_json::Value::String(_)) => {
            with_made = with_made_files(contents, &code::made_dir(&id));
            &with_made
        }
        _ => contents,
    };
    let migrated;
    let contents = if mod_format::recipes_need_migration(format) {
        migrated = migrate_recipes(format, contents);
        &migrated
    } else {
        contents
    };
    let map = &map;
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
        // The file's name without its extension, or the folder's.
        let shown = if packed {
            Path::new(&id)
                .file_stem()
                .map_or_else(|| id.clone(), |s| s.to_string_lossy().into_owned())
        } else {
            id.clone()
        };
        name = clean(&shown, NAME_CHARS, false);
        warnings.push(format!(
            "{MANIFEST} has no \"name\"; the mod's file name is shown."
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
    let dependencies = dependencies::read(map, &id, &name, &mut warnings);
    // The logo: the one named, else `logo.png` when it is there.
    let logo = if logo_written.is_empty() {
        find(contents, "logo.png").cloned()
    } else {
        match own_path(&logo_written) {
            Some(path) => {
                let logo = find(contents, &path).cloned();
                if logo.is_none() {
                    warnings.push(format!("The logo \"{logo_written}\" is not in the mod."));
                }
                logo
            }
            None => {
                warnings.push(
                    "The logo must be a file inside the mod (no \"..\" or drive).".to_owned(),
                );
                None
            }
        }
    };
    // Its worlds first: they get their numbers here, and its files and
    // recipes name their rooms by the worlds' own names (`data::worlds`).
    creator::register_worlds(contents, &mut warnings);
    // The replacements: what is under `files`, but for a note at its top.
    let files = contents
        .iter()
        .filter_map(|(path, source)| {
            let (first, rest) = path.split_once('/')?;
            let note = !rest.contains('/') && rest.to_ascii_lowercase().starts_with("readme");
            (first.eq_ignore_ascii_case(FILES) && !note).then_some((rest, source))
        })
        .filter_map(|(rest, source)| {
            Some(ModFile {
                target: Target::of(&data::worlds::path_in_run(rest))?,
                source: source.clone(),
            })
        })
        .collect();
    if !complete {
        warnings.push(format!(
            "Only the first {MAX_FILES} files (or {MAX_DEPTH} folders deep) are used."
        ));
    }
    let creations = creator::read(&name, contents, &mut warnings);
    let spells = creator::read_spells(&name, contents, &mut warnings);
    let edits = creator::read_edits(&name, contents, &mut warnings);
    let items = creator::read_items(&name, contents, &mut warnings);
    let enemies = creator::read_enemies(&name, contents, &mut warnings);
    let models = creator::read_models(&name, contents, &mut warnings);
    let code = code::read(map, contents, &mut warnings);
    let assets = assets_of(contents);
    Entry::Mod(Box::new(Mod {
        id,
        place,
        packed,
        openkh: false,
        format,
        name,
        author,
        version,
        description,
        logo,
        enabled_by_default,
        dependencies,
        files,
        edits,
        creations,
        spells,
        items,
        enemies,
        models,
        code,
        assets,
        optional: Vec::new(),
        required: Vec::new(),
        never_run: 0,
        warnings,
    }))
}

/// The files of `contents` under `assets/`, each by its path from there. A
/// note (a file named `README`, whatever its ending) is left out.
fn assets_of(contents: &Contents) -> Vec<(String, Source)> {
    contents
        .iter()
        .filter_map(|(path, source)| {
            let (first, rest) = path.split_once('/')?;
            let name = rest.rsplit('/').next().unwrap_or(rest);
            // `README`, `README.md`: not `readme_background.png`.
            let note = name
                .split_once('.')
                .map_or(name, |(stem, _)| stem)
                .eq_ignore_ascii_case("readme");
            (first.eq_ignore_ascii_case(ASSETS) && !note).then(|| (rest.to_owned(), source.clone()))
        })
        .collect()
}

/// What a mod's `assets/` folder holds, for a check of the mod
/// (`mod_compat_check`): one line that counts its files by kind, then a
/// note for each file the game's readers would refuse where it stands (a
/// picture `texture_asset` cannot decode, a sound `sound_asset` cannot).
pub fn assets_report(m: &Mod) -> Option<(String, Vec<String>)> {
    if m.assets.is_empty() {
        return None;
    }
    let kinds = ["images", "sounds", "models", "fonts", "data"];
    let mut counts = [0usize; 6];
    let mut notes = Vec::new();
    for (path, _) in &m.assets {
        let lower = path.to_ascii_lowercase();
        let kind = lower.split_once('/').map_or("", |(k, _)| k);
        let at = kinds.iter().position(|k| *k == kind).unwrap_or(5);
        counts[at] += 1;
        let ends = |exts: &[&str]| exts.iter().any(|e| lower.ends_with(e));
        match kind {
            "images" if !ends(&[".png", ".dds"]) => notes.push(format!(
                "{ASSETS}/{path}: the game makes a texture of a .png or .dds picture only"
            )),
            "sounds" if !ends(&[".wav", ".ogg"]) => notes.push(format!(
                "{ASSETS}/{path}: the game makes a sound of a .wav or .ogg file only"
            )),
            _ => {}
        }
    }
    let mut parts: Vec<String> = kinds
        .iter()
        .zip(counts)
        .filter(|(_, n)| *n > 0)
        .map(|(k, n)| format!("{n} in {k}"))
        .collect();
    if counts[5] > 0 {
        parts.push(format!("{} elsewhere", counts[5]));
    }
    let n = m.assets.len();
    Some((
        format!(
            "{ASSETS}: {n} file{} ({})",
            if n == 1 { "" } else { "s" },
            parts.join(", ")
        ),
        notes,
    ))
}

/// Packs the folder mod at `folder` into `<name>.kh2mod` in `out_dir`,
/// replacing an earlier export of the same name: the file to hand to
/// players. Written beside and renamed over, so a failed export leaves no
/// half file.
pub fn export(folder: &Path, name: &str, out_dir: &Path) -> Result<PathBuf, String> {
    let mut contents = Contents::new();
    if !walk(folder, "", MAX_DEPTH, &mut contents) {
        return Err(format!(
            "the mod has more than {MAX_FILES} files, or folders more than {MAX_DEPTH} deep"
        ));
    }
    if find(&contents, MANIFEST).is_none() && find(&contents, openkh::MANIFEST).is_none() {
        return Err(format!("there is no {MANIFEST} in the folder"));
    }
    let stem: String = name
        .chars()
        .map(|c| {
            if c.is_control() || "\\/:*?\"<>|".contains(c) {
                '_'
            } else {
                c
            }
        })
        .collect();
    let target = out_dir.join(format!("{stem}.{EXTENSION}"));
    let part = out_dir.join(format!("{stem}.{EXTENSION}.part"));
    let write = || -> io::Result<()> {
        fs::create_dir_all(out_dir)?;
        let mut archive = zip_archive::Writer::new(io::BufWriter::new(fs::File::create(&part)?));
        for (path, source) in &contents {
            archive.add(path, &source.read(EXPORT_FILE_LIMIT)?)?;
        }
        archive.finish()?;
        fs::rename(&part, &target)
    };
    match write() {
        Ok(()) => Ok(target),
        Err(e) => {
            let _ = fs::remove_file(&part);
            Err(e.to_string())
        }
    }
}

/// The files the enabled mods replace, and for each mod that lost files to
/// one above it in the list: that mod's name and how many files.
/// What the enabled mods create, kept for `created_abilities`.
static CREATED: std::sync::OnceLock<std::sync::Arc<data::creations::Set>> =
    std::sync::OnceLock::new();

/// The items of the abilities the enabled mods created, known once the
/// game has read a file the creations change.
pub fn created_abilities() -> Vec<u16> {
    let mut items: Vec<u16> = CREATED
        .get()
        .and_then(|set| set.numbered())
        .unwrap_or_default()
        .iter()
        .filter_map(|n| n.ability.map(|a| a.item))
        .collect();
    items.dedup();
    items
}

/// One created attack's move as the rewrite's move runner plays it: its
/// motion number, how fast its copy plays, each hit's attack row with its
/// own volume (none: a Keyblade window), and what the move builder placed.
/// [rewrite design]
#[derive(Debug, Clone)]
pub struct CreatedMove {
    pub name: String,
    pub motion: u16,
    /// Its record's id and the conditions the rewrite checks for it.
    pub record: u8,
    pub gates: Vec<data::creations::Gate>,
    /// Its place in a combo (Master Attack Sequence, switched on), which
    /// takes over the attack chooser's combo rules for it, and the items of
    /// which one must be worn (none: no sequence, or switched off).
    pub sequence: Option<player::ptya::Sequence>,
    pub items: Vec<u16>,
    pub speed: f32,
    pub hits: Vec<(data::creations::Hit, u16)>,
    pub timeline: data::creations::MoveTimeline,
}

/// A created attack's sequence as the attack chooser checks it.
fn chooser_sequence(
    a: &data::creations::AttackCreation,
    n: &data::creations::Numbers,
) -> Option<player::ptya::Sequence> {
    let q = &a.sequence;
    if !q.on {
        return None;
    }
    let ids = n.sequence.as_ref()?;
    Some(player::ptya::Sequence {
        record: n.record,
        opens: q.opens,
        after: ids.after.clone(),
        not_after: ids.not_after.clone(),
        with: ids.with.clone(),
        not_with: ids.not_with.clone(),
        // A recipe counts finisher steps from 0; the combo's count from 1.
        finish: q.finish.iter().map(|f| f.saturating_add(1)).collect(),
        conflicts: q.conflicts.clone(),
    })
}

/// The enabled mods' created moves, once the game has read a file the
/// creations change (None before).
pub fn created_moves() -> Option<Vec<CreatedMove>> {
    let set = CREATED.get()?;
    let numbers = set.numbered()?;
    let again = RELOADED
        .lock()
        .ok()
        .and_then(|r| r.clone())
        .unwrap_or_default();
    Some(
        set.attacks
            .iter()
            .map(|a| again.0.iter().find(|r| r.name == a.name).unwrap_or(a))
            .zip(numbers)
            .map(|(a, n)| CreatedMove {
                name: a.name.clone(),
                motion: n.motion,
                record: n.record,
                gates: a.gates.clone(),
                sequence: chooser_sequence(a, n),
                items: if a.sequence.on {
                    a.sequence.items.clone()
                } else {
                    Vec::new()
                },
                speed: a.speed.unwrap_or(1.),
                hits: a
                    .hits
                    .iter()
                    .cloned()
                    .zip(n.attacks.iter().copied())
                    .collect(),
                timeline: a.timeline.clone(),
            })
            .collect(),
    )
}

/// Which item a mod's model is for: one of the game's, or a new item by
/// its creation's name (`data::creations::ItemCreation::name`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ItemKey {
    Game(u16),
    Made(String),
    /// A character's or an enemy's look: the game model whose skeleton
    /// moves it (`creator::look::skeleton_of`).
    Look(String),
}

/// A user's own model an item recipe gives an item (`"model"`).
#[derive(Debug, Clone)]
pub struct ItemModel {
    pub key: ItemKey,
    pub placement: crate::imported_model::Placement,
    pub source: data::mod_files::Source,
    /// A look's joints put on bones by hand.
    pub bones: Vec<(String, usize)>,
}

impl PartialEq for ItemModel {
    fn eq(&self, other: &Self) -> bool {
        self.key == other.key
            && self.placement == other.placement
            && self.source == other.source
            && self.bones == other.bones
    }
}

impl Eq for ItemModel {}

static ITEM_MODELS: std::sync::OnceLock<Vec<ItemModel>> = std::sync::OnceLock::new();
type ReadModels =
    std::sync::Mutex<HashMap<u16, Option<std::sync::Arc<::creator::import::Imported>>>>;
static READ_MODELS: std::sync::LazyLock<ReadModels> = std::sync::LazyLock::new(Default::default);

/// The user's own model the enabled mods give item `item` (a weapon's),
/// read once, with its placement. [rewrite design]
pub fn item_model(
    item: u16,
) -> Option<(
    std::sync::Arc<::creator::import::Imported>,
    crate::imported_model::Placement,
)> {
    let all = ITEM_MODELS.get()?;
    let made_id = |name: &str| -> Option<u16> {
        let set = CREATED.get()?;
        let numbers = set.numbered_items()?;
        set.items
            .iter()
            .zip(numbers)
            .find(|(c, _)| c.name == name)
            .map(|(_, n)| n.item)
    };
    let found = all.iter().rev().find(|m| match &m.key {
        ItemKey::Game(id) => *id == item,
        ItemKey::Made(name) => made_id(name) == Some(item),
        ItemKey::Look(_) => false,
    })?;
    let mut cache = READ_MODELS.lock().ok()?;
    let model = cache
        .entry(item)
        .or_insert_with(|| {
            let bytes = found.source.read(64 << 20).ok()?;
            match ::creator::import::read_gltf(&bytes) {
                Ok(m) => Some(std::sync::Arc::new(m)),
                Err(e) => {
                    eprintln!("A mod's model for item {item} could not be read: {e}");
                    None
                }
            }
        })
        .clone()?;
    Some((model, found.placement.clone()))
}

type Look = (
    std::sync::Arc<::creator::import::Imported>,
    Vec<(String, usize)>,
);
type ReadLooks = std::sync::Mutex<HashMap<String, Option<Look>>>;
static READ_LOOKS: std::sync::LazyLock<ReadLooks> = std::sync::LazyLock::new(Default::default);

/// The user's own look the enabled mods give the game model `model`
/// (`obj/NAME.mdlx`): the skinned model, read once, and its joints put on
/// bones by hand. [rewrite design]
pub fn look(model: &str) -> Option<Look> {
    let found = ITEM_MODELS
        .get()?
        .iter()
        .rev()
        .find(|m| matches!(&m.key, ItemKey::Look(name) if name == model))?;
    let mut cache = READ_LOOKS.lock().ok()?;
    cache
        .entry(model.to_owned())
        .or_insert_with(|| {
            let bytes = found.source.read(64 << 20).ok()?;
            match ::creator::import::read_gltf(&bytes) {
                Ok(m) => Some((std::sync::Arc::new(m), found.bones.clone())),
                Err(e) => {
                    eprintln!("A mod's look for {model} could not be read: {e}");
                    None
                }
            }
        })
        .clone()
}

/// The new enemies of the enabled mods: (the row each is based on, its own).
static NEW_ENEMIES: std::sync::OnceLock<Vec<(u16, u16)>> = std::sync::OnceLock::new();

/// The enemy row the test room uses for `row`: in a test of a mod's
/// creations (`KH2RW_EQUIP_CREATED`), the first new enemy based on it, so
/// an enemy whose script binds `row` fights with the new one's numbers;
/// else `row`. [rewrite design for testing: the game's own scripts bind
/// their own rows, and a new row is reached only this way]
pub fn enemy_stand_in(row: u16) -> u16 {
    if !visual::env::is_set("KH2RW_EQUIP_CREATED") {
        return row;
    }
    NEW_ENEMIES
        .get()
        .and_then(|all| all.iter().find(|(base, _)| *base == row))
        .map_or(row, |(_, new)| *new)
}

/// The new items the enabled mods created, known once the game has read a
/// file the creations change.
pub fn created_items() -> Vec<u16> {
    let Some(set) = CREATED.get() else {
        return Vec::new();
    };
    set.items
        .iter()
        .zip(set.numbered_items().unwrap_or_default())
        .filter(|(c, _)| c.new)
        .map(|(_, n)| n.item)
        .collect()
}

/// The item whose effect `item` has. The game picks an item's effect by its
/// number, so a new potion, ether or tent of a mod counts as the one of the
/// game's (Potion 1 .. Megalixir 7, Tent 0x83) it is based on; its amount
/// stays its own record's. Every other item is itself. [rewrite design]
pub fn works_as(item: u16) -> u16 {
    let base = CREATED.get().map_or(item, |set| set.works_as(item));
    if matches!(base, 1..=7 | 0x83) {
        base
    } else {
        item
    }
}

/// A spell the enabled mods created, as the game's spell code needs it.
#[derive(Debug, Clone, PartialEq)]
pub struct CreatedSpell {
    /// Its own magic type (after the game's six).
    pub magic_type: u8,
    /// The spell whose program it runs.
    pub base: u8,
    /// Each attack row the program names with this spell's own.
    pub attacks: Vec<(u16, u16)>,
    /// Its changes to the program's numbers: field and bits.
    pub numbers: Vec<(usize, u32)>,
    /// The move builder's timeline, which runs in place of the program
    /// when it has one (`move_runner`): the recipe's name, each hit with
    /// the spell's own attack row, and the rest. [rewrite design]
    pub name: String,
    pub hits: Vec<(data::creations::Hit, u16)>,
    pub timeline: data::creations::MoveTimeline,
    /// Game spells' programs it starts: frame, magic type, tier.
    pub programs: Vec<(i16, u8, u8)>,
}

impl CreatedSpell {
    /// It runs its own timeline in place of the program.
    pub fn has_timeline(&self) -> bool {
        !self.hits.is_empty() || !self.timeline.is_empty() || !self.programs.is_empty()
    }
}

/// The spells the enabled mods created, known once the game has read a
/// file the creations change.
pub fn created_spells() -> Vec<CreatedSpell> {
    let Some(set) = CREATED.get() else {
        return Vec::new();
    };
    let again = RELOADED
        .lock()
        .ok()
        .and_then(|r| r.clone())
        .unwrap_or_default();
    set.spells
        .iter()
        .map(|s| again.1.iter().find(|r| r.name == s.name).unwrap_or(s))
        .zip(set.numbered_spells().unwrap_or_default())
        .map(|(s, n)| {
            // Its hits take its own copy of the row they name among the
            // program's, else of the program's first; a hit with hit
            // effects of its own, its own copy of that (`hit_row`).
            CreatedSpell {
                magic_type: n.magic_type,
                base: s.base,
                attacks: n.attacks.clone(),
                numbers: s.numbers.clone(),
                name: s.name.clone(),
                hits: s
                    .hits
                    .iter()
                    .enumerate()
                    .map(|(i, h)| (h.clone(), n.hit_row(i, &h.like)))
                    .collect(),
                timeline: s.timeline.clone(),
                programs: s.programs.clone(),
            }
        })
        .collect()
}

/// The created attacks and spells read again while the game runs (Mythril
/// Studio's Reload changes, `reload_created`): each stands in for the one
/// of its name read at start. [rewrite design]
type Reread = (
    Vec<data::creations::AttackCreation>,
    Vec<data::creations::SpellCreation>,
);
static RELOADED: std::sync::Mutex<Option<Reread>> = std::sync::Mutex::new(None);

/// The file Mythril Studio writes anew to have the recipes read again
/// while the test room runs (its Reload changes).
pub const RELOAD_ENV: &str = "KH2RW_RELOAD_FILE";

/// What that file said when last looked at.
static RELOAD_SEEN: std::sync::Mutex<Option<String>> = std::sync::Mutex::new(None);

/// Whether the Studio asked for the recipes again since it last did
/// (looked at four times a second; nothing to look at without the
/// Studio). [rewrite design]
pub fn reload_asked(tick: u64) -> bool {
    if !tick.is_multiple_of(15) {
        return false;
    }
    let Some(file) = std::env::var_os(RELOAD_ENV).filter(|f| !f.is_empty()) else {
        return false;
    };
    let Ok(said) = fs::read_to_string(file) else {
        return false;
    };
    let Ok(mut seen) = RELOAD_SEEN.lock() else {
        return false;
    };
    if seen.as_deref() == Some(said.as_str()) {
        return false;
    }
    *seen = Some(said);
    true
}

/// A reload of the recipes: the moves and spells it took, and those it
/// could not (each with why), which the game takes only as it starts.
#[derive(Debug, Default)]
pub struct Reloaded {
    pub taken: Vec<String>,
    pub kept: Vec<(String, String)>,
}

/// `new`'s hits with what the move runner reads while the game runs put
/// back as `old` has it: an own shape's window and shape, and the hit
/// stop (a Keyblade window's frames are in the copied motion; the rest is
/// in the battle table).
fn as_started(
    old: &[data::creations::Hit],
    new: &[data::creations::Hit],
) -> Vec<data::creations::Hit> {
    new.iter()
        .zip(old)
        .map(|(n, o)| {
            let mut n = n.clone();
            if n.shape.is_some() && o.shape.is_some() {
                n.shape = o.shape;
                n.frames = o.frames;
            }
            n.on_hit.hit_stop = o.on_hit.hit_stop;
            n
        })
        .collect()
}

/// Reads the enabled mods' attack and spell recipes again. One that
/// changed only in what the move runner reads while the game runs (its
/// timeline, own hit shapes and their windows, hit stops, a spell's
/// programs) stands in for the one read at start from now on; one that
/// changed in anything else, is new or is gone is named in `kept`.
/// [rewrite design]
pub fn reload_created() -> Result<Reloaded, String> {
    let set = CREATED
        .get()
        .ok_or("the game read no created moves as it started")?;
    let entries = scan(&mods_dir());
    let state = load_state(&state_dir());
    let on: Vec<&Mod> = entries
        .iter()
        .filter_map(|e| match e {
            Entry::Mod(m) if state.on(m) => Some(&**m),
            _ => None,
        })
        .collect();
    let attacks: Vec<_> = on
        .iter()
        .flat_map(|m| m.creations.iter().cloned())
        .collect();
    let spells: Vec<_> = on.iter().flat_map(|m| m.spells.iter().cloned()).collect();
    let mut out = Reloaded::default();
    let mut guard = RELOADED.lock().map_err(|e| e.to_string())?;
    let again = guard.get_or_insert_with(Default::default);
    for old in &set.attacks {
        let Some(new) = attacks.iter().find(|a| a.name == old.name) else {
            out.kept.push((old.name.clone(), "it is gone".into()));
            continue;
        };
        let mut started = new.clone();
        started.timeline = old.timeline.clone();
        if new.hits.len() == old.hits.len() {
            started.hits = as_started(&old.hits, &new.hits);
        }
        if started != *old {
            out.kept.push((
                new.name.clone(),
                "its animation, hits or numbers changed".into(),
            ));
            continue;
        }
        let now = again.0.iter().find(|r| r.name == new.name).unwrap_or(old);
        if now != new {
            out.taken.push(new.name.clone());
        }
        again.0.retain(|r| r.name != new.name);
        again.0.push(new.clone());
    }
    for old in &set.spells {
        let Some(new) = spells.iter().find(|s| s.name == old.name) else {
            out.kept.push((old.name.clone(), "it is gone".into()));
            continue;
        };
        let mut started = new.clone();
        started.timeline = old.timeline.clone();
        started.programs = old.programs.clone();
        if new.hits.len() == old.hits.len() {
            started.hits = as_started(&old.hits, &new.hits);
        }
        if started != *old {
            out.kept
                .push((new.name.clone(), "its hits or numbers changed".into()));
            continue;
        }
        let now = again.1.iter().find(|r| r.name == new.name).unwrap_or(old);
        if now != new {
            out.taken.push(new.name.clone());
        }
        again.1.retain(|r| r.name != new.name);
        again.1.push(new.clone());
    }
    for name in attacks
        .iter()
        .map(|a| &a.name)
        .filter(|n| !set.attacks.iter().any(|o| &o.name == *n))
        .chain(
            spells
                .iter()
                .map(|s| &s.name)
                .filter(|n| !set.spells.iter().any(|o| &o.name == *n)),
        )
    {
        out.kept.push((name.clone(), "it is new".into()));
    }
    Ok(out)
}

pub fn active_files(
    entries: &[Entry],
    state: &State,
) -> (ModFiles, HashMap<String, (String, usize)>) {
    let (mut files, lost) = replacement_files(entries, state);
    // What the mods create, numbered together in list order and added to
    // each game file after every other change to it.
    let creations: Vec<data::creations::AttackCreation> = entries
        .iter()
        .filter_map(|e| match e {
            Entry::Mod(m) if state.on(m) => Some(m.creations.iter().cloned()),
            _ => None,
        })
        .flatten()
        .collect();
    let spells: Vec<data::creations::SpellCreation> = entries
        .iter()
        .filter_map(|e| match e {
            Entry::Mod(m) if state.on(m) => Some(m.spells.iter().cloned()),
            _ => None,
        })
        .flatten()
        .collect();
    let enemies: Vec<(u16, u16)> = entries
        .iter()
        .filter_map(|e| match e {
            Entry::Mod(m) if state.on(m) => Some(m.enemies.iter().copied()),
            _ => None,
        })
        .flatten()
        .collect();
    let _ = NEW_ENEMIES.set(enemies);
    // The made enemies with objects of their own (`creator::pattern::made`),
    // as their mods' edits of the object table carry them.
    data::enemy_pattern::set_made(
        entries
            .iter()
            .filter_map(|e| match e {
                Entry::Mod(m) if state.on(m) => Some(m.edits.iter()),
                _ => None,
            })
            .flatten()
            .filter_map(|e| match &e.change {
                data::mod_files::Change::MadeEnemy(text) => {
                    let text = text.read(1 << 20).ok()?;
                    data::enemy_pattern::read_made(&serde_json::from_slice(&text).ok()?).ok()
                }
                _ => None,
            })
            .collect(),
    );
    // What the rooms of the mods that are on say about story flags
    // (`data::made_story`), and the flags the program before handed on.
    crate::save_files::start_made_flags();
    data::made_story::clear_rooms();
    for edit in entries
        .iter()
        .filter_map(|e| match e {
            Entry::Mod(m) if state.on(m) => Some(m.edits.iter()),
            _ => None,
        })
        .flatten()
    {
        if let data::mod_files::Change::MadeStory { world, area, room } = &edit.change {
            data::made_story::add_room(*world, *area, room);
        }
    }
    let models: Vec<ItemModel> = entries
        .iter()
        .filter_map(|e| match e {
            Entry::Mod(m) if state.on(m) => Some(m.models.iter().cloned()),
            _ => None,
        })
        .flatten()
        .collect();
    let _ = ITEM_MODELS.set(models);
    let items: Vec<data::creations::ItemCreation> = entries
        .iter()
        .filter_map(|e| match e {
            Entry::Mod(m) if state.on(m) => Some(m.items.iter().cloned()),
            _ => None,
        })
        .flatten()
        .collect();
    if !creations.is_empty() || !spells.is_empty() || !items.is_empty() {
        let set = data::mod_files::Creations(std::sync::Arc::new(
            data::creations::Set::with_items(creations, spells, items),
        ));
        let _ = CREATED.set(set.0.clone());
        for path in set.0.files() {
            files.add_change(&path, Change::Creations(set.clone(), path.clone()));
        }
    }
    (files, lost)
}

/// The enabled mods' replacement files and their edits of the game's files
/// in list order (the first mod in the list keeps a file two replace, but a
/// mod keeps it over the mods it needs: `dependencies::apply_order`), and
/// for each mod that lost files the mod that kept them and how many: the
/// part of `active_files` with no other effect, which a reload of the mods
/// folder while the game runs builds again (`hot_reload`).
pub(crate) fn replacement_files(
    entries: &[Entry],
    state: &State,
) -> (ModFiles, HashMap<String, (String, usize)>) {
    let mut files = ModFiles::default();
    let mut owner: HashMap<(bool, [u8; 16], String), &str> = HashMap::new();
    let mut lost: HashMap<String, (String, usize)> = HashMap::new();
    // The mods that are on, in the order their changes are made: each one's
    // stand over those of the mods before it.
    let on: Vec<&Mod> = dependencies::apply_order(entries)
        .into_iter()
        .filter_map(|i| match &entries[i] {
            Entry::Mod(m) if state.on(m) => Some(&**m),
            _ => None,
        })
        .collect();
    // A file is kept by the first mod that brings it: the last of `on`.
    for &m in on.iter().rev() {
        for path in m
            .required
            .iter()
            .chain(state.parts_on(m).flat_map(|p| &p.required))
        {
            files.require_installed(path);
        }
        for f in m
            .files
            .iter()
            .chain(state.parts_on(m).flat_map(|p| &p.files))
        {
            let key = match &f.target {
                Target::Original { .. } => (false, f.target.name_hash(), String::new()),
                Target::Remastered { name, .. } => {
                    (true, f.target.name_hash(), name.to_ascii_lowercase())
                }
            };
            if files.add(&f.target, f.source.clone()) {
                owner.insert(key, &m.name);
            } else if let Some(winner) = owner.get(&key) {
                let entry = lost
                    .entry(m.id.clone())
                    .or_insert_with(|| ((*winner).to_owned(), 0));
                entry.1 += 1;
            }
        }
    }
    // Edits inside a file build on one another: the lowest mod's first, so
    // the highest mod's are made last and stand.
    for &m in &on {
        for e in m
            .edits
            .iter()
            .chain(state.parts_on(m).flat_map(|p| &p.edits))
        {
            files.add_change(&e.path, e.change.clone());
        }
    }
    (files, lost)
}

/// Adds a note to each mod whose files name nothing the installed game has
/// (`known`: every path digest of its packages). Such a file is new to the
/// game: it is read when something else (a changed table, another file of
/// the mod) points at it, and a misspelt path replaces nothing. An HD
/// picture belongs to the file its path starts with (pictures can sit in
/// folders after their file), or to a file the mod itself adds.
pub fn check_against(entries: &mut [Entry], known: &HashSet<[u8; 16]>) {
    let is_known = |path: &str| known.contains(&data::path_lookup::md5(path.as_bytes()));
    for e in entries {
        let Entry::Mod(m) = e else { continue };
        let own: HashSet<&str> = m
            .files
            .iter()
            .filter(|f| matches!(f.target, Target::Original { .. }))
            .map(|f| f.target.path())
            .chain(m.edits.iter().map(|e| e.path.as_str()))
            .collect();
        // Changes kept to installed files (`required: true`) for files this
        // install lacks are left out, as OpenKH leaves them out.
        let required: Vec<&str> = m
            .required
            .iter()
            .map(String::as_str)
            .filter(|p| !is_known(p))
            .collect();
        if let Some(first) = required.first() {
            let n = required.len();
            m.warnings.push(format!(
                "{n} of its changes {} only for files the game already has (\"required\" in mod.yml), and this install has no {first}{}; {} left out, as OpenKH leaves {}.",
                if n == 1 { "is" } else { "are" },
                if n == 1 { String::new() } else { format!(" or {} more", n - 1) },
                if n == 1 { "it is" } else { "they are" },
                if n == 1 { "it" } else { "them" },
            ));
        }
        let missing: Vec<&str> = m
            .files
            .iter()
            .filter(|f| !required.contains(&f.target.path()))
            .filter(|f| match &f.target {
                Target::Original { path } => !is_known(path),
                Target::Remastered { path, .. } => {
                    let parts: Vec<&str> = path.split('/').collect();
                    !(1..=parts.len()).any(|n| {
                        let file = parts[..n].join("/");
                        is_known(&file) || own.contains(file.as_str())
                    })
                }
            })
            .map(|f| f.target.path())
            // (A file of a region this install does not have is no
            // mistake: mods carry every region's copies, and OpenKH passes
            // them over. Nor is a change inside a file the game lacks, which
            // OpenKH skips without a word.)
            .filter(|p| {
                !["/jp/", "/fm/", "/uk/", ".a.jp", ".a.fm", ".a.uk"]
                    .iter()
                    .any(|region| p.contains(region))
            })
            .collect();
        if let Some(first) = missing.first() {
            let n = missing.len();
            m.warnings.push(format!(
                "{n} file{} match{} nothing in the game, e.g. {first}. A new file is read when something in the mod points at it; to replace a game file the name must match exactly, capitals included.",
                if n == 1 { "" } else { "s" },
                if n == 1 { "es" } else { "" },
            ));
        }
    }
}

/// The mods this run started with (id and name, in list order).
static APPLIED: OnceLock<Vec<(String, String)>> = OnceLock::new();

/// The mods applied as the game started: each one's id and name.
pub fn applied() -> &'static [(String, String)] {
    APPLIED.get().map_or(&[], Vec::as_slice)
}

/// Every path digest of the installed packages, for `check_against`; None
/// when an index cannot be opened.
pub fn known_files(source: &data::probe_source::ProbeSource) -> Option<HashSet<[u8; 16]>> {
    let mut known = HashSet::new();
    for index in data::path_lookup::INDEXES {
        let checked = source.open_index_installed(index).ok()?;
        known.extend(checked.inventory.entries.iter().map(|e| e.name_hash));
    }
    Some(known)
}

/// Reads the mods folder and hands the enabled mods' files to the package
/// reader, once, before the first part loads. An unattended run stays on
/// the installed files unless `KH2RW_MODS_DIR` is set.
/// The code mods wait for the launcher's questions about their files
/// (`start_code_mods`).
static CODE_WAITS: AtomicBool = AtomicBool::new(false);

/// The code mods are held back for the launcher's questions.
pub fn code_mods_wait() -> bool {
    CODE_WAITS.load(Ordering::Relaxed)
}

/// Starts the code mods the game's start held back for the launcher's
/// questions about their files (each need chosen or skipped by now). Once.
pub fn start_code_mods() {
    if CODE_WAITS.swap(false, Ordering::Relaxed) {
        code::start(&scan(&mods_dir()), &load_state(&state_dir()));
    }
}

/// `launcher`: the launcher is the first part, so it asks for the code
/// mods' files before they start (`start_code_mods`).
pub fn apply_at_start(unattended: bool, launcher: bool) {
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
        match e {
            Entry::Broken { id, why } => {
                eprintln!("\"{id}\" in the mods folder left out: {why}");
            }
            // What the Mods screen says about a mod that is on, in the log too.
            Entry::Mod(m) if state.on(m) => {
                let needs = dependencies::warnings(&entries, &state, m);
                for warning in m.warnings.iter().chain(&needs) {
                    eprintln!("Mod \"{}\": {warning}", m.name);
                }
            }
            Entry::Mod(_) => {}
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
    hot_reload::remember(&entries, &state);
    if launcher && !unattended {
        CODE_WAITS.store(true, Ordering::Relaxed);
    } else if !unattended && find_needs(None) > 0 {
        // Found in the Steam install (no launcher to ask).
        code::start(&entries, &load_state(&state_dir()));
    } else {
        code::start(&entries, &state);
    }
    let _ = APPLIED.set(names);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A mods folder of synthetic bytes: a folder mod, a `.kh2mod` made of a
    /// mod's folder, things that are not mods, and two mods replacing the
    /// same file. Nothing crashes, the bad ones are named, a packed mod's
    /// files are read out of it, the first mod in the list keeps a contested
    /// file, an exported folder mod reads back the same, and an OpenKH mod's
    /// copies and BAR edits are read.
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
        // A `.kh2mod` zipped from the mod's folder: everything one level in.
        let long = vec![7u8; 5000];
        let mut packed = zip_archive::Writer::new(Vec::new());
        packed
            .add("second/mod.json", b"{\"enabled_by_default\":false}")
            .unwrap();
        packed.add("second/logo.png", b"not a picture").unwrap();
        packed.add("second/files/obj/TEST.mdlx", &long).unwrap();
        packed.add("second/files/../../escape.bin", b"x").unwrap();
        put("b-second.kh2mod", &packed.finish().unwrap());
        put("c-broken/mod.json", b"{\"name\": \"Broken\",}");
        put("d-empty/readme.txt", b"no manifest");
        put("e-not-a-zip.kh2mod", b"hello");
        put("f-other.rar", b"Rar!");
        put("exported/old.kh2mod", b"ignored");
        put("README.txt", b"the folder's own notes");

        let mut entries = scan(&root);
        let ids: Vec<&str> = entries.iter().map(Entry::id).collect();
        assert_eq!(
            ids,
            [
                "a-good",
                "b-second.kh2mod",
                "c-broken",
                "d-empty",
                "e-not-a-zip.kh2mod",
                "f-other.rar"
            ]
        );
        let Entry::Mod(good) = &entries[0] else {
            panic!("a-good is a mod")
        };
        assert_eq!((good.name.as_str(), good.version.as_str()), ("Good", "1.5"));
        assert_eq!(good.description, "Line\none");
        // The logo outside the mod is refused; the notes are not a game file.
        assert!(good.logo.is_none() && good.warnings.len() == 1);
        assert_eq!(good.files.len(), 2);
        let Entry::Mod(second) = &entries[1] else {
            panic!("b-second.kh2mod is a mod")
        };
        assert_eq!(second.name, "b-second");
        assert!(second.packed && !second.enabled_by_default && second.logo.is_some());
        // Its one file reads out of the archive; the path that leaves the
        // mod is not one of its files.
        assert_eq!(second.files.len(), 1);
        assert_eq!(second.files[0].source.read(1 << 20).unwrap(), long);
        assert!(second.files[0].source.read(100).is_err());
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
        state.enabled.insert("b-second.kh2mod".into(), true);
        let (files, lost) = active_files(&entries, &state);
        assert_eq!(files.len(), 2);
        assert_eq!(lost.get("b-second.kh2mod"), Some(&("Good".to_owned(), 1)));

        // What is on survives a save and a load.
        save_state(&root, &state).unwrap();
        assert_eq!(load_state(&root), state);

        // A file the game does not have is pointed out; its HD picture
        // belongs to it.
        let known = HashSet::from([data::path_lookup::md5(b"obj/OTHER.mdlx")]);
        check_against(&mut entries, &known);
        let Entry::Mod(good) = &entries[0] else {
            unreachable!()
        };
        assert!(
            good.warnings
                .last()
                .unwrap()
                .starts_with("1 file matches nothing")
        );

        // The folder mod exported, then read as a `.kh2mod`: the same mod.
        let out = root.join("shared");
        let file = export(&root.join("a-good"), "a-good", &out).unwrap();
        assert_eq!(file, out.join("a-good.kh2mod"));
        let again = scan(&out);
        let [Entry::Mod(packed)] = again.as_slice() else {
            panic!("the export is one mod")
        };
        assert_eq!((packed.name.as_str(), packed.files.len()), ("Good", 2));
        assert_eq!(packed.files[0].source.read(100).unwrap(), b"first");

        // An OpenKH mod, written as its Mods Manager writes them: a file
        // copied under two names, an entry replaced inside a BAR, and the
        // parts that cannot be applied counted.
        put(
            "okh/k-openkh/mod.yml",
            b"title: Open Mod # a comment\noriginalAuthor:\n  'Some''one\n  else'\ndescription: >\n  First line\n  goes on.\nassets:\n- name: obj/TEST.mdlx\n  multi:\n    - name: obj/TEST2.mdlx\n  method: copy\n  source:\n  - name: files/model.bin\n- method: binarc\n  name: 00battle.bin\n  source:\n  - method: copy\n    name: atkp\n    type: List\n    source:\n    - name: files/atkp.bin\n  - index: 1 #by its place\n    method: listpatch\n    type: List\n    source:\n    - name: list.yml\n      type: localset\n- name: scripts/x.lua\n  method: copy\n  source: [{name: x.lua}]\n",
        );
        put("okh/k-openkh/files/model.bin", b"model");
        put("okh/k-openkh/files/atkp.bin", b"new atkp");
        let okh = scan(&root.join("okh"));
        let [Entry::Mod(open)] = okh.as_slice() else {
            panic!("the OpenKH folder is one mod: {okh:?}")
        };
        assert!(open.openkh);
        assert_eq!(
            (
                open.name.as_str(),
                open.author.as_str(),
                open.description.as_str()
            ),
            ("Open Mod", "Some'one else", "First line goes on.")
        );
        assert_eq!((open.files.len(), open.edits.len()), (2, 1));
        assert!(
            open.warnings[0].starts_with("1 of its 4 changes"),
            "{:?}",
            open.warnings
        );
        // A KHPCPatchManager patch: an HD picture and a file of KH2's
        // packages, another game's file counted and left out.
        let mut pc_patch = zip_archive::Writer::new(Vec::new());
        pc_patch
            .add(
                "kh2_first/remastered/menu/us/title.2ld/US_title_2ld7.png",
                b"hd",
            )
            .unwrap();
        pc_patch
            .add("kh2_first/original/obj/TEST.mdlx", b"model")
            .unwrap();
        pc_patch.add("kh1_first/original/x.bin", b"other").unwrap();
        put("pcp/Title.kh2pcpatch", &pc_patch.finish().unwrap());
        let pcp = scan(&root.join("pcp"));
        let [Entry::Mod(title)] = pcp.as_slice() else {
            panic!("the patch is one mod: {pcp:?}")
        };
        assert_eq!((title.name.as_str(), title.files.len()), ("Title", 2));
        assert!(title.files.iter().any(|f| f.target
            == Target::Remastered {
                path: "menu/us/title.2ld".into(),
                name: "US_title_2ld7.png".into()
            }));
        assert!(title.warnings[0].starts_with("1 of its files are for another game"));
        // Its edit made on a BAR of synthetic bytes: the named entry gets
        // the mod's bytes, the other stays.
        use data::bar::{Bar, BarData, BarItem};
        let item = |name: &[u8; 4], bytes: &[u8]| BarItem {
            entry_type: 2,
            index: 0,
            name_bytes: *name,
            data: BarData::Bytes(bytes.to_vec()),
        };
        let base = data::bar::write_bar(&Bar {
            header_field_8: 0,
            header_field_12: 0,
            items: vec![item(b"atkp", b"old"), item(b"enmp", b"kept as it was")],
            layout: None,
        });
        let edited = data::mod_files::apply_change(&base, &open.edits[0].change, 1 << 20).unwrap();
        let after = data::bar::parse_bar(&edited).unwrap();
        assert_eq!(after.items.len(), 2);
        assert_eq!(after.items[0].data, BarData::Bytes(b"new atkp".to_vec()));
        assert_eq!(
            after.items[1].data,
            BarData::Bytes(b"kept as it was".to_vec())
        );

        // A message in OpenKH's text syntax, written into a new message
        // file: the colour command's four bytes, a tab, the end.
        use data::message_write::{encode_text, patch_messages};
        let message = encode_text("A{:color #01020304}\tB").unwrap();
        assert_eq!(
            (message.len(), &message[1..6], message[8]),
            (9, &[7, 1, 2, 3, 4][..], 0)
        );
        let file = patch_messages(&[], &[(5, message.clone())]).unwrap();
        assert_eq!(
            file[..16],
            [1, 0, 0, 0, 1, 0, 0, 0, 5, 0, 0, 0, 16, 0, 0, 0]
        );
        assert_eq!(file[16..], message[..]);
        // The same id again replaces it; another is added in id order.
        let again = patch_messages(&file, &[(5, vec![0]), (2, vec![0])]).unwrap();
        assert_eq!(again[4..12], [2, 0, 0, 0, 2, 0, 0, 0]);
        assert_eq!(again.len(), 8 + 16 + 2);
        assert!(encode_text("\u{1f600}").is_err() && encode_text("{:nothing}").is_err());

        // A table changed as a mod's listpatch does: a new treasure, then
        // only what it holds (a record with no world keeps the rest).
        use data::game_lists::patch;
        let yaml = |text: &str| data::yaml_subset::parse(text).unwrap();
        let table = patch("trsr", &[], &yaml("5:\n  ItemId: 0x21\n  World: 2\n")).unwrap();
        assert_eq!(table, [3, 0, 1, 0, 5, 0, 0x21, 0, 0, 2, 0, 0, 0, 0, 0, 0]);
        let table = patch("trsr", &table, &yaml("5:\n  ItemId: 7\n")).unwrap();
        assert_eq!((table[6], table[9], table.len()), (7, 2, 16));
        // A keyed list: the record with the same id replaced, another added,
        // an enum by its name.
        let cmd = patch("cmd", &[], &yaml("- Id: 9\n  CmdIcon: Magic\n  Cost: 3\n")).unwrap();
        let cmd = patch("cmd", &cmd, &yaml("- Id: 9\n  Cost: 4\n- Id: 10\n")).unwrap();
        assert_eq!(
            (cmd.len(), cmd[4], cmd[8 + 7], cmd[8 + 28]),
            (8 + 96, 2, 0, 4)
        );
        assert!(patch("cmd", &[], &yaml("- Id: 1\n  CmdIcon: Nothing\n")).is_err());
        // Talk messages: an added one moves the others' lines along.
        let line = "  Contents:\n  - CodeType: 1\n    Unknown: 1\n    TextId: 0x20\n";
        let talk = patch(
            "libretto",
            &[],
            &yaml(&format!("- TalkMessageId: 7\n{line}")),
        )
        .unwrap();
        assert_eq!((talk.len(), talk[12], talk[16]), (28, 16, 1));
        let talk = patch(
            "libretto",
            &talk,
            &yaml(&format!("- TalkMessageId: 8\n{line}")),
        )
        .unwrap();
        assert_eq!((talk.len(), talk[12], talk[16], talk[20]), (48, 24, 8, 36));
        // A list by place, past its end; a story flag naming its world.
        let rooms = patch(
            "place",
            &[1, 0, 0, 0],
            &yaml("- Index: 2\n  MessageId: 5\n"),
        )
        .unwrap();
        assert_eq!(rooms, [1, 0, 0, 0, 0, 0, 0, 0, 5, 0, 0, 0]);
        let party =
            "MemtEntries:\n- Index: 0\n  CheckStoryFlag: 3\n  FlagForWorld: Twilight Town\n";
        let party = patch("memt", &[], &yaml(party)).unwrap();
        assert_eq!((party.len(), party[10], party[11]), (88, 3, 8));
        // A room script program from OpenKH's text, an `If` block holding
        // its indented command.
        use data::area_script_write::{compile, patch as put_programs};
        let text =
            "Program 0x7C\nParty DEFAULT\nBgm Default Default\nIf Entrance 2\n\tCapacity 5\n";
        let script = put_programs(&[], &compile(text).unwrap()).unwrap();
        assert_eq!(
            (
                script.len(),
                script[2],
                script[4],
                script[20],
                script[24],
                script[28]
            ),
            (40, 36, 0x0f, 0x1c, 2, 4)
        );
        // An enemy script assembled: a label, a branch back to it.
        let ai =
            "---\nName: x\nWorkSize: 4\n---\nsection .text\nstart:\n push 5\n b start\n exit\n";
        let ai = data::bdscript_write::assemble(ai).unwrap();
        assert_eq!(
            (ai.len(), ai[0], ai[16], ai[42], ai[44], ai[45], ai[46]),
            (48, b'x', 4, 7, 0xfb, 0xff, 0x49)
        );
        // A 2x1 palette PNG (stored, not compressed) made into an IMGD: the
        // indices as they are, palette alpha halved for the PS2.
        let chunk = |kind: &[u8], body: &[u8]| {
            let mut c = (body.len() as u32).to_be_bytes().to_vec();
            c.extend(kind);
            c.extend(body);
            c.extend([0; 4]);
            c
        };
        let mut png = b"\x89PNG\r\n\x1a\n".to_vec();
        png.extend(chunk(b"IHDR", &[0, 0, 0, 2, 0, 0, 0, 1, 8, 3, 0, 0, 0]));
        png.extend(chunk(b"PLTE", &[10, 20, 30, 40, 50, 60]));
        png.extend(chunk(b"tRNS", &[100]));
        let zlib = [0x78, 1, 1, 3, 0, 0xfc, 0xff, 0, 1, 0, 0, 5, 0, 2];
        png.extend(chunk(b"IDAT", &zlib));
        png.extend(chunk(b"IEND", &[]));
        let picture = data::imgd_write::from_source(&png, false).unwrap();
        assert_eq!(
            (
                picture.len(),
                picture[0x26],
                &picture[0x40..0x42],
                picture[0x45],
                picture[0x49]
            ),
            (64 + 2 + 1024, 0x13, &[1u8, 0][..], 50, 128)
        );

        // The first launch's files: made once, and what is there is kept.
        let fresh = root.join("fresh");
        let made = make_first_files(&fresh.join("mods"), &fresh);
        assert_eq!(made.len(), 3);
        assert!(fresh.join("mods/README.txt").is_file() && fresh.join(STATE).is_file());
        assert!(make_first_files(&fresh.join("mods"), &fresh).is_empty());
        let _ = fs::remove_dir_all(&root);
    }

    /// OpenKH's optional parts, `raw/` records, `required: true` and Lua-only
    /// mods, on synthetic bytes: an optional part is off until chosen (and
    /// an old `mods.json` reads), a raw record decodes to its file, a
    /// required change for a file the game lacks is named, and a mod of
    /// nothing but Lua is marked so.
    #[test]
    fn openkh_options_raw_required_and_lua_only() {
        let root = std::env::temp_dir().join(format!("kh2rw-okh-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let put = |path: &str, bytes: &[u8]| {
            let path = root.join(path);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, bytes).unwrap();
        };
        // A stored record kept plain (-2: neither packed nor scrambled):
        // decompressed length, no HD pictures, the tag, a date, the bytes.
        let mut record = Vec::new();
        for word in [8i32, 0, -2, -1] {
            record.extend_from_slice(&word.to_le_bytes());
        }
        record.extend_from_slice(b"RAWBYTES");
        put("a-mixed/raw.bin", &record);
        put("a-mixed/opt.bin", b"optional");
        put("a-mixed/req.bin", b"required");
        put(
            "a-mixed/mod.yml",
            b"title: Mixed
assets:
- name: raw/obj/RAW.bin
  method: copy
  source:
  - name: raw.bin
- name: obj/OPT.bin
  method: copy
  collectionOptional: true
  source:
  - name: opt.bin
- name: obj/REQ.bin
  method: copy
  required: true
  source:
  - name: req.bin
- name: scripts/x.lua
  method: copy
  source:
  - name: x.lua
",
        );
        put(
            "b-lua/mod.yml",
            b"title: Lua
assets:
- name: scripts/a.lua
  method: copy
  source:
  - name: a.lua
- name: dlls/b.dll
  method: copy
  source:
  - name: b.dll
",
        );
        let mut entries = scan(&root);
        let mods: Vec<&Mod> = entries
            .iter()
            .filter_map(|e| match e {
                Entry::Mod(m) => Some(&**m),
                Entry::Broken { .. } => None,
            })
            .collect();
        let (mixed, lua) = (mods[0], mods[1]);
        assert!(matches!(
            mixed.edits.as_slice(),
            [ModEdits { path, change: Change::Record(_) }] if path == "obj/RAW.bin"
        ));
        assert_eq!(mixed.optional.len(), 1);
        assert_eq!(mixed.optional[0].name, "obj/OPT.bin");
        assert_eq!(mixed.required, ["obj/REQ.bin"]);
        assert_eq!((mixed.never_run, mixed.lua_only()), (1, false));
        assert!(lua.lua_only() && lua.warnings[0].starts_with("Lua only"));
        let Change::Record(source) = &mixed.edits[0].change else {
            unreachable!()
        };
        let (file, pictures) =
            data::mod_files::decode_record(&source.read(1 << 20).unwrap(), 1 << 20).unwrap();
        assert!(file == b"RAWBYTES" && pictures.is_empty());

        // An old mods.json has no options: every part stays off.
        let mut state: State = serde_json::from_str("{\"enabled\":{}}").unwrap();
        let off = active_files(&entries, &state).0.len();
        state.set_option(&mixed.id, "obj/OPT.bin", true);
        assert_eq!(active_files(&entries, &state).0.len(), off + 1);
        assert!(serde_json::to_string(&State::default()).unwrap() == "{\"enabled\":{}}");

        // An install with none of these files: the required one is named.
        check_against(&mut entries, &HashSet::new());
        let Entry::Mod(mixed) = &entries[0] else {
            unreachable!()
        };
        assert!(mixed.warnings.iter().any(|w| w.contains("obj/REQ.bin")));
        let _ = fs::remove_dir_all(&root);
    }

    /// A need with a `"find"` takes the folder itself or, chosen one level
    /// up (the game's folder), the folder inside it; a folder without its
    /// files is not it. Synthetic folders only.
    #[test]
    fn a_need_fits_its_folder_or_the_game_folder_above() {
        let root = std::env::temp_dir().join(format!("kh2rw-fit-need-{}", std::process::id()));
        let dt = root.join("Image").join("dt");
        fs::create_dir_all(&dt).expect("synthetic folders");
        let need = code_mods::Need {
            id: "dt".into(),
            title: "dt".into(),
            folder: true,
            why: String::new(),
            find: Some(code_mods::Find {
                steam_app: 1,
                path: PathBuf::from("Image").join("dt"),
                has: vec![PathBuf::from("a.hed")],
            }),
        };
        assert_eq!(fit_need(&need, &dt), None, "no a.hed yet");
        fs::write(dt.join("a.hed"), [0u8; 4]).expect("a synthetic file");
        assert_eq!(fit_need(&need, &dt).as_deref(), Some(dt.as_path()));
        assert_eq!(fit_need(&need, &root).as_deref(), Some(dt.as_path()));
        assert_eq!(fit_need(&need, &root.join("Image")), None);
        let _ = fs::remove_dir_all(&root);
    }
}

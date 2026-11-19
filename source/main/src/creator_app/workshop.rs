//! What the Mythril Workshop keeps besides the mods themselves: its own
//! settings and profiles (`mythril-workshop.json` beside `mods.json`), the
//! Library read from the mods folder, which mods fight over a file, restore
//! points, the mods it set aside, and putting a dropped `.kh2mod` in place.
//! Nothing here writes a `.kh2mod` or changes its format: a profile is
//! carried to the game as `mods.json` (which mods are on, and their order).
//! [rewrite design: the original has no mod manager]
use crate::mods::{self, Entry, Mod, State};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

/// The Workshop's own file, beside `mods.json`.
pub const STORE: &str = "mythril-workshop.json";
/// Restore points, beside `mods.json`.
pub const RESTORE: &str = ".mythril-workshop-restore";
/// Where removed mods are kept, in the mods folder (a name with a dot in
/// front: the game does not read it as a mod).
pub const SET_ASIDE: &str = ".workshop-removed";
/// Where a dropped file waits for its question, in the mods folder.
pub const INCOMING: &str = ".workshop-incoming";
/// Restore points kept.
const KEEP_POINTS: usize = 20;
/// The profile a first run starts with.
pub const FIRST_PROFILE: &str = "My mods";

/// One saved set of mods and their order.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Profile {
    pub name: String,
    /// On or off, by the mod's id (its name in the mods folder).
    #[serde(default)]
    pub enabled: BTreeMap<String, bool>,
    /// Load order, top first: a mod higher keeps a file both replace.
    #[serde(default)]
    pub order: Vec<String>,
    /// Fights the player settled ("winner", "loser"): no longer a warning.
    #[serde(default)]
    pub settled: Vec<[String; 2]>,
}

/// "Follow Windows", on or off.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Motion {
    #[default]
    System,
    Reduced,
    Full,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Store {
    #[serde(default)]
    pub first_run_done: bool,
    #[serde(default)]
    pub active: String,
    #[serde(default)]
    pub profiles: Vec<Profile>,
    #[serde(default)]
    pub motion: Motion,
    #[serde(default)]
    pub sound: bool,
    /// Raw data, recipe text and the other deeper parts are shown.
    #[serde(default)]
    pub advanced: bool,
    #[serde(default = "yes")]
    pub library_grid: bool,
    #[serde(default)]
    pub tips_dismissed: Vec<String>,
    /// The project (a mod folder) last opened in the Studio.
    #[serde(default)]
    pub last_project: Option<PathBuf>,
    /// Text size, 100 = as designed (90 to 130).
    #[serde(default = "hundred")]
    pub text_scale: u32,
}

fn yes() -> bool {
    true
}

fn hundred() -> u32 {
    100
}

impl Default for Store {
    fn default() -> Self {
        Self {
            first_run_done: false,
            active: FIRST_PROFILE.into(),
            profiles: Vec::new(),
            motion: Motion::System,
            sound: false,
            advanced: false,
            library_grid: true,
            tips_dismissed: Vec::new(),
            last_project: None,
            text_scale: 100,
        }
    }
}

pub fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

/// "just now", "5 minutes ago", "3 days ago".
pub fn ago(when: SystemTime) -> String {
    let secs = SystemTime::now()
        .duration_since(when)
        .map_or(0, |d| d.as_secs());
    let (n, unit) = match secs {
        0..60 => return "just now".into(),
        60..3600 => (secs / 60, "minute"),
        3600..86_400 => (secs / 3600, "hour"),
        _ => (secs / 86_400, "day"),
    };
    format!("{n} {unit}{} ago", if n == 1 { "" } else { "s" })
}

impl Store {
    pub fn load(dir: &Path) -> Self {
        let mut store: Store = fs::read(dir.join(STORE))
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default();
        if store.profiles.is_empty() {
            // The first profile is what the game has on now.
            let state = mods::load_state(dir);
            store.profiles.push(Profile {
                name: FIRST_PROFILE.into(),
                enabled: state.enabled,
                order: state.order,
                settled: Vec::new(),
            });
            store.active = FIRST_PROFILE.into();
        }
        if !store.profiles.iter().any(|p| p.name == store.active) {
            store.active = store.profiles[0].name.clone();
        }
        store.text_scale = store.text_scale.clamp(90, 130);
        store
    }

    /// Written beside and renamed over.
    pub fn save(&self, dir: &Path) -> Result<(), String> {
        fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        let next = dir.join(format!("{STORE}.new"));
        let bytes = serde_json::to_vec_pretty(self).map_err(|e| e.to_string())?;
        fs::write(&next, bytes).map_err(|e| e.to_string())?;
        fs::rename(next, dir.join(STORE)).map_err(|e| e.to_string())
    }

    pub fn profile(&self) -> &Profile {
        self.profiles
            .iter()
            .find(|p| p.name == self.active)
            .unwrap_or(&self.profiles[0])
    }

    pub fn profile_mut(&mut self) -> &mut Profile {
        let at = self
            .profiles
            .iter()
            .position(|p| p.name == self.active)
            .unwrap_or(0);
        &mut self.profiles[at]
    }

    /// A name no profile has: `wanted`, else `wanted 2`, `wanted 3`...
    pub fn free_name(&self, wanted: &str) -> String {
        let taken = |n: &str| self.profiles.iter().any(|p| p.name.eq_ignore_ascii_case(n));
        if !taken(wanted) {
            return wanted.to_owned();
        }
        (2..)
            .map(|i| format!("{wanted} {i}"))
            .find(|n| !taken(n))
            .unwrap_or_default()
    }
}

/// The active profile carried to the game: `mods.json` with its on and off
/// mods and its order. A mod the profile does not name follows its own
/// default, as before.
pub fn apply_profile(store: &Store, dir: &Path) -> Result<(), String> {
    let p = store.profile();
    let state = State {
        enabled: p.enabled.clone(),
        order: p.order.clone(),
    };
    mods::save_state(dir, &state).map_err(|e| e.to_string())
}

/// Green, yellow or red, always shown with a word and a mark.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Health {
    Good,
    Attention,
    Broken,
}

impl Health {
    pub fn word(self) -> &'static str {
        match self {
            Health::Good => "All good",
            Health::Attention => "Needs a look",
            Health::Broken => "Broken",
        }
    }
}

/// The Library's kinds of mod, for filters and the cards' marks.
pub const TAGS: [&str; 6] = [
    "Gameplay",
    "Visual",
    "Audio",
    "Text",
    "Boss",
    "Quality-of-life",
];

/// One mod as the Library shows it.
#[derive(Debug, Clone)]
pub struct Card {
    pub id: String,
    pub name: String,
    pub author: String,
    pub version: String,
    pub description: String,
    pub place: PathBuf,
    /// A folder (a project that can be opened in the Studio).
    pub folder: bool,
    pub openkh: bool,
    pub logo: Option<data::mod_files::Source>,
    /// Whole files it replaces, edits inside files, things it creates.
    pub files: usize,
    pub edits: usize,
    pub creations: usize,
    pub tags: Vec<String>,
    pub dependencies: Vec<String>,
    pub updated: Option<SystemTime>,
    /// What cannot be used as a mod (red), and why.
    pub broken: Option<String>,
    pub warnings: Vec<String>,
    pub size: u64,
}

impl Card {
    pub fn on(&self, p: &Profile, by_default: bool) -> bool {
        self.broken.is_none() && p.enabled.get(&self.id).copied().unwrap_or(by_default)
    }
}

/// Two mods that change the same thing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fight {
    pub winner: String,
    pub loser: String,
    /// Whole files both replace: only the winner's is used.
    pub files: usize,
    /// One of them, in words.
    pub example: String,
    /// Edits both make inside one file: these merge (both apply, the
    /// winner's last).
    pub merged: usize,
}

/// The mods folder as the Library shows it, in the profile's order.
pub struct Library {
    pub cards: Vec<Card>,
    /// `enabled_by_default` of each mod.
    pub defaults: HashMap<String, bool>,
    pub fights: Vec<Fight>,
}

/// The kinds a mod is, from its `mod.json` `tags` (a field the game reads
/// past), else from what it changes.
fn tags_of(m: &Mod, declared: &[String]) -> Vec<String> {
    if !declared.is_empty() {
        return declared.to_vec();
    }
    let mut tags = Vec::new();
    let mut add = |t: &str| {
        if !tags.iter().any(|x: &String| x == t) {
            tags.push(t.to_owned());
        }
    };
    if !m.creations.is_empty() || !m.spells.is_empty() {
        add("Gameplay");
    }
    let paths = m
        .files
        .iter()
        .map(|f| f.target.path())
        .chain(m.edits.iter().map(|e| e.path.as_str()));
    for path in paths {
        let lower = path.to_ascii_lowercase();
        if lower.starts_with("msg/") {
            add("Text");
        } else if lower.contains("bgm") || lower.starts_with("se/") || lower.ends_with(".scd") {
            add("Audio");
        } else if lower.starts_with("obj/")
            || lower.starts_with("map/")
            || lower.ends_with(".2ld")
            || lower.ends_with(".dds")
            || lower.ends_with(".png")
            || lower.starts_with("menu/")
            || lower.starts_with("effect/")
        {
            add("Visual");
        } else if lower.ends_with(".bin") || lower.starts_with("ard/") {
            add("Gameplay");
        }
    }
    tags
}

/// A game path in words, for a card about two mods changing it.
pub fn path_in_words(path: &str) -> String {
    let lower = path.to_ascii_lowercase();
    let file = path.rsplit('/').next().unwrap_or(path);
    let what = if lower.starts_with("obj/") && lower.ends_with(".mdlx") {
        "the model"
    } else if lower.starts_with("obj/") && lower.ends_with(".mset") {
        "the animations"
    } else if lower.starts_with("msg/") {
        "the text"
    } else if lower.contains("bgm") {
        "the music"
    } else if lower.starts_with("se/") || lower.ends_with(".scd") {
        "the sounds"
    } else if lower.starts_with("menu/") {
        "the menu pictures"
    } else if lower.starts_with("map/") {
        "the map"
    } else if lower == "00battle.bin" {
        return "the battle tables (00battle)".into();
    } else if lower == "03system.bin" {
        return "the item and command tables (03system)".into();
    } else {
        "the file"
    };
    format!("{what} {file}")
}

fn newest_change(place: &Path) -> Option<SystemTime> {
    let meta = fs::metadata(place).ok()?;
    let mut newest = meta.modified().ok();
    if meta.is_dir() {
        let mut stack = vec![place.to_path_buf()];
        let mut looked = 0;
        while let Some(dir) = stack.pop() {
            for e in fs::read_dir(&dir).into_iter().flatten().flatten() {
                looked += 1;
                if looked > 4000 {
                    return newest;
                }
                let Ok(m) = e.metadata() else { continue };
                if m.is_dir() {
                    stack.push(e.path());
                } else if let Ok(t) = m.modified() {
                    newest = Some(newest.map_or(t, |n| n.max(t)));
                }
            }
        }
    }
    newest
}

fn size_of(place: &Path) -> u64 {
    let Ok(meta) = fs::metadata(place) else {
        return 0;
    };
    if !meta.is_dir() {
        return meta.len();
    }
    let mut total = 0;
    let mut stack = vec![place.to_path_buf()];
    while let Some(dir) = stack.pop() {
        for e in fs::read_dir(&dir).into_iter().flatten().flatten() {
            match e.metadata() {
                Ok(m) if m.is_dir() => stack.push(e.path()),
                Ok(m) => total += m.len(),
                Err(_) => {}
            }
        }
    }
    total
}

/// The `mod.json` fields the game reads past that the Workshop uses.
fn extra_fields(m: &Mod) -> (Vec<String>, Vec<String>) {
    let manifest = if m.packed {
        (|| -> std::io::Result<Vec<u8>> {
            let mut file = std::io::BufReader::new(fs::File::open(&m.place)?);
            let listed = data::zip_archive::list(&mut file)?;
            let entry = listed
                .iter()
                .filter(|e| {
                    let name = e.name.rsplit('/').next().unwrap_or(&e.name);
                    name.eq_ignore_ascii_case(mods::MANIFEST) && e.name.matches('/').count() <= 1
                })
                .min_by_key(|e| e.name.len())
                .ok_or_else(|| std::io::Error::other("no mod.json"))?;
            data::zip_archive::read(&mut file, entry, 64 << 10)
        })()
        .ok()
    } else {
        fs::read(m.place.join(mods::MANIFEST)).ok()
    };
    let value: serde_json::Value = manifest
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default();
    let list = |key: &str| -> Vec<String> {
        value
            .get(key)
            .and_then(|v| v.as_array())
            .map(|a| {
                a.iter()
                    .filter_map(|v| v.as_str())
                    .map(|s| s.chars().take(40).collect())
                    .take(12)
                    .collect()
            })
            .unwrap_or_default()
    };
    (list("tags"), list("dependencies"))
}

fn card_of(entry: &Entry) -> Card {
    match entry {
        Entry::Mod(m) => {
            let (declared, dependencies) = extra_fields(m);
            Card {
                id: m.id.clone(),
                name: m.name.clone(),
                author: m.author.clone(),
                version: m.version.clone(),
                description: m.description.clone(),
                place: m.place.clone(),
                folder: !m.packed,
                openkh: m.openkh,
                logo: m.logo.clone(),
                files: m.files.len(),
                edits: m.edits.len(),
                creations: m.creations.len() + m.spells.len(),
                tags: tags_of(m, &declared),
                dependencies,
                updated: newest_change(&m.place),
                broken: None,
                warnings: m.warnings.clone(),
                size: size_of(&m.place),
            }
        }
        Entry::Broken { id, why } => Card {
            id: id.clone(),
            name: id.clone(),
            author: String::new(),
            version: String::new(),
            description: String::new(),
            place: PathBuf::new(),
            folder: false,
            openkh: false,
            logo: None,
            files: 0,
            edits: 0,
            creations: 0,
            tags: Vec::new(),
            dependencies: Vec::new(),
            updated: None,
            broken: Some(why.clone()),
            warnings: Vec::new(),
            size: 0,
        },
    }
}

/// Which on mods fight over files, in the profile's order (higher wins).
pub fn fights(entries: &[Entry], on: &dyn Fn(&Mod) -> bool) -> Vec<Fight> {
    let mut owner: HashMap<(String, String), &str> = HashMap::new();
    let mut found: Vec<Fight> = Vec::new();
    let mut edited: HashMap<String, &str> = HashMap::new();
    let mods_on = entries.iter().filter_map(|e| match e {
        Entry::Mod(m) if on(m) => Some(m),
        _ => None,
    });
    for m in mods_on {
        for f in &m.files {
            let key = match &f.target {
                data::mod_files::Target::Original { path } => {
                    (path.to_ascii_lowercase(), String::new())
                }
                data::mod_files::Target::Remastered { path, name } => {
                    (path.to_ascii_lowercase(), name.to_ascii_lowercase())
                }
            };
            match owner.get(&key) {
                Some(winner) if *winner != m.id => {
                    let winner = winner.to_string();
                    match found
                        .iter_mut()
                        .find(|x| x.winner == winner && x.loser == m.id)
                    {
                        Some(x) => x.files += 1,
                        None => found.push(Fight {
                            winner,
                            loser: m.id.clone(),
                            files: 1,
                            example: path_in_words(f.target.path()),
                            merged: 0,
                        }),
                    }
                }
                Some(_) => {}
                None => {
                    owner.insert(key, &m.id);
                }
            }
        }
        for e in &m.edits {
            let key = e.path.to_ascii_lowercase();
            match edited.get(&key) {
                Some(first) if *first != m.id => {
                    let first = first.to_string();
                    match found
                        .iter_mut()
                        .find(|x| x.winner == first && x.loser == m.id)
                    {
                        Some(x) => x.merged += 1,
                        None => found.push(Fight {
                            winner: first,
                            loser: m.id.clone(),
                            files: 0,
                            example: path_in_words(&e.path),
                            merged: 1,
                        }),
                    }
                }
                Some(_) => {}
                None => {
                    edited.insert(key, &m.id);
                }
            }
        }
    }
    found
}

/// The mods folder read for the Library, in the active profile's order.
/// New mods (not in the order yet) are added at its end.
pub fn read_library(mods_dir: &Path, store: &mut Store) -> Library {
    let mut entries = mods::scan(mods_dir);
    let profile = store.profile_mut();
    for e in &entries {
        if !profile.order.iter().any(|id| id == e.id()) && !matches!(e, Entry::Broken { .. }) {
            profile.order.push(e.id().to_owned());
        }
    }
    // Mods gone from the folder leave the order (they are remembered while
    // set aside, by their restore point).
    profile
        .order
        .retain(|id| entries.iter().any(|e| e.id() == id));
    let state = State {
        enabled: profile.enabled.clone(),
        order: profile.order.clone(),
    };
    state.arrange(&mut entries);
    let defaults: HashMap<String, bool> = entries
        .iter()
        .filter_map(|e| match e {
            Entry::Mod(m) => Some((m.id.clone(), m.enabled_by_default)),
            _ => None,
        })
        .collect();
    let all_fights = fights(&entries, &|m| state.on(m));
    let cards = entries.iter().map(card_of).collect();
    Library {
        cards,
        defaults,
        fights: all_fights,
    }
}

impl Library {
    pub fn on(&self, card: &Card, p: &Profile) -> bool {
        card.on(p, self.defaults.get(&card.id).copied().unwrap_or(true))
    }

    /// The fights a card loses that the player has not settled.
    pub fn open_fights<'a>(&'a self, card: &Card, p: &Profile) -> Vec<&'a Fight> {
        self.fights
            .iter()
            .filter(|f| f.loser == card.id && f.files > 0)
            .filter(|f| {
                !p.settled
                    .iter()
                    .any(|[w, l]| *w == f.winner && *l == f.loser)
            })
            .collect()
    }

    pub fn missing_dependencies(&self, card: &Card) -> Vec<String> {
        card.dependencies
            .iter()
            .filter(|d| {
                !self
                    .cards
                    .iter()
                    .any(|c| c.name.eq_ignore_ascii_case(d) || c.id.eq_ignore_ascii_case(d))
            })
            .cloned()
            .collect()
    }

    pub fn health(&self, card: &Card, p: &Profile) -> Health {
        if card.broken.is_some() {
            Health::Broken
        } else if !card.warnings.is_empty()
            || !self.open_fights(card, p).is_empty()
            || !self.missing_dependencies(card).is_empty()
        {
            Health::Attention
        } else {
            Health::Good
        }
    }

    /// The one line on why a card's place in the order matters.
    pub fn order_reason(&self, card: &Card) -> Option<String> {
        let name = |id: &str| {
            self.cards
                .iter()
                .find(|c| c.id == id)
                .map_or(id.to_owned(), |c| c.name.clone())
        };
        if let Some(f) = self
            .fights
            .iter()
            .find(|f| f.winner == card.id && f.files > 0)
        {
            return Some(format!(
                "Loads before {}, so its own {} is used",
                name(&f.loser),
                f.example.trim_start_matches("the ")
            ));
        }
        if let Some(f) = self
            .fights
            .iter()
            .find(|f| f.loser == card.id && f.files > 0)
        {
            return Some(format!(
                "Loads after {}, whose {} is used",
                name(&f.winner),
                f.example.trim_start_matches("the ")
            ));
        }
        None
    }
}

/// A file or folder moved into `to` (a free name there), made as needed.
fn move_into(from: &Path, to: &Path) -> Result<PathBuf, String> {
    fs::create_dir_all(to).map_err(|e| e.to_string())?;
    let name = from
        .file_name()
        .ok_or("the mod has no name")?
        .to_string_lossy()
        .into_owned();
    let mut target = to.join(&name);
    let mut n = 2;
    while target.exists() {
        let (stem, ext) = match name.rsplit_once('.') {
            Some((s, e)) if !from.is_dir() => (s.to_owned(), format!(".{e}")),
            _ => (name.clone(), String::new()),
        };
        target = to.join(format!("{stem} ({n}){ext}"));
        n += 1;
    }
    fs::rename(from, &target).map_err(|e| e.to_string())?;
    Ok(target)
}

/// A restore point: the profiles and `mods.json` as they were, and which
/// mods were in the folder.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Point {
    pub when: u64,
    pub why: String,
    pub store: Store,
    pub state: State,
    pub mods: Vec<String>,
}

/// Makes a restore point before a change; the oldest past `KEEP_POINTS`
/// are let go.
pub fn make_point(dir: &Path, mods_dir: &Path, store: &Store, why: &str) -> Result<(), String> {
    let folder = dir.join(RESTORE);
    fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
    let mods: Vec<String> = mods::scan(mods_dir)
        .iter()
        .map(|e| e.id().to_owned())
        .collect();
    let point = Point {
        when: now_secs(),
        why: why.to_owned(),
        store: store.clone(),
        state: mods::load_state(dir),
        mods,
    };
    let mut name = format!("{}.json", point.when);
    let mut n = 2;
    while folder.join(&name).exists() {
        name = format!("{}-{n}.json", point.when);
        n += 1;
    }
    let bytes = serde_json::to_vec_pretty(&point).map_err(|e| e.to_string())?;
    fs::write(folder.join(name), bytes).map_err(|e| e.to_string())?;
    let mut all = points(dir);
    while all.len() > KEEP_POINTS {
        if let Some((file, _)) = all.pop() {
            let _ = fs::remove_file(file);
        }
    }
    Ok(())
}

/// The restore points, newest first.
pub fn points(dir: &Path) -> Vec<(PathBuf, Point)> {
    let mut all: Vec<(PathBuf, Point)> = fs::read_dir(dir.join(RESTORE))
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let point = serde_json::from_slice(&fs::read(e.path()).ok()?).ok()?;
            Some((e.path(), point))
        })
        .collect();
    all.sort_by(|a, b| b.1.when.cmp(&a.1.when).then(b.0.cmp(&a.0)));
    all
}

/// Goes back to a restore point: its profiles and `mods.json`; a mod added
/// since is set aside, and a mod set aside since comes back. What was done,
/// in words.
pub fn restore(dir: &Path, mods_dir: &Path, point: &Point) -> Result<String, String> {
    let now: Vec<String> = mods::scan(mods_dir)
        .iter()
        .map(|e| e.id().to_owned())
        .collect();
    let mut moved = 0;
    for id in now.iter().filter(|id| !point.mods.contains(id)) {
        let aside = mods_dir.join(SET_ASIDE).join(now_secs().to_string());
        move_into(&mods_dir.join(id), &aside)?;
        moved += 1;
    }
    let mut back = 0;
    for id in point.mods.iter().filter(|id| !now.contains(id)) {
        // The newest copy set aside under that name comes back.
        let mut kept: Vec<PathBuf> = fs::read_dir(mods_dir.join(SET_ASIDE))
            .into_iter()
            .flatten()
            .flatten()
            .map(|e| e.path().join(id))
            .filter(|p| p.exists())
            .collect();
        kept.sort();
        if let Some(found) = kept.pop() {
            fs::rename(&found, mods_dir.join(id)).map_err(|e| e.to_string())?;
            back += 1;
        }
    }
    point.store.save(dir)?;
    mods::save_state(dir, &point.state).map_err(|e| e.to_string())?;
    Ok(format!(
        "Back to how it was before \"{}\"{}{}.",
        point.why,
        if moved > 0 {
            format!(
                "; {moved} mod{} set aside",
                if moved == 1 { "" } else { "s" }
            )
        } else {
            String::new()
        },
        if back > 0 {
            format!(
                "; {back} mod{} brought back",
                if back == 1 { "" } else { "s" }
            )
        } else {
            String::new()
        }
    ))
}

/// Removes a mod from the folder by setting it aside (it can come back
/// with Undo or a restore point).
pub fn set_aside(mods_dir: &Path, card: &Card) -> Result<PathBuf, String> {
    let place = if card.place.as_os_str().is_empty() {
        mods_dir.join(&card.id)
    } else {
        card.place.clone()
    };
    move_into(
        &place,
        &mods_dir.join(SET_ASIDE).join(now_secs().to_string()),
    )
}

/// A file dropped on the window, read for its preview card.
#[derive(Debug, Clone)]
pub struct Incoming {
    /// The copy waiting in the mods folder's incoming folder.
    pub waiting: PathBuf,
    pub card: Card,
    pub from: PathBuf,
}

/// Reads a dropped `.kh2mod` (or `.zip`, or a mod's folder) for its preview:
/// a copy waits in the incoming folder until the player says yes.
pub fn take_in(mods_dir: &Path, from: &Path) -> Result<Incoming, String> {
    let name = from
        .file_name()
        .ok_or("that is not a file")?
        .to_string_lossy()
        .into_owned();
    let lower = name.to_ascii_lowercase();
    let folder = from.is_dir();
    if !folder && !(lower.ends_with(".kh2mod") || lower.ends_with(".zip")) {
        return Err(format!(
            "\"{name}\" is not a mod file. Mods end in .kh2mod (a .zip with a mod.json or mod.yml works too)."
        ));
    }
    let waiting_dir = mods_dir.join(INCOMING);
    let _ = fs::remove_dir_all(&waiting_dir);
    fs::create_dir_all(&waiting_dir).map_err(|e| e.to_string())?;
    let waiting = waiting_dir.join(&name);
    if folder {
        copy_folder(from, &waiting).map_err(|e| e.to_string())?;
    } else {
        fs::copy(from, &waiting).map_err(|e| e.to_string())?;
    }
    let entry = mods::scan(&waiting_dir)
        .into_iter()
        .next()
        .ok_or("nothing in it could be read as a mod")?;
    let card = card_of(&entry);
    if let Some(why) = &card.broken {
        let _ = fs::remove_dir_all(&waiting_dir);
        return Err(why.clone());
    }
    Ok(Incoming {
        waiting,
        card,
        from: from.to_path_buf(),
    })
}

/// Puts a previewed mod in the mods folder (a free name there): its id.
pub fn install(mods_dir: &Path, incoming: &Incoming) -> Result<String, String> {
    let placed = move_into(&incoming.waiting, mods_dir)?;
    let _ = fs::remove_dir_all(mods_dir.join(INCOMING));
    Ok(placed
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default())
}

pub fn copy_folder(from: &Path, to: &Path) -> std::io::Result<()> {
    fs::create_dir_all(to)?;
    for entry in fs::read_dir(from)? {
        let entry = entry?;
        let target = to.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            copy_folder(&entry.path(), &target)?;
        } else {
            fs::copy(entry.path(), target)?;
        }
    }
    Ok(())
}

const B64: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";

fn encode64(bytes: &[u8]) -> String {
    let mut out = String::new();
    for chunk in bytes.chunks(3) {
        let n = chunk
            .iter()
            .enumerate()
            .fold(0u32, |n, (i, b)| n | u32::from(*b) << (16 - 8 * i));
        for i in 0..=chunk.len() {
            out.push(B64[(n >> (18 - 6 * i) & 63) as usize] as char);
        }
    }
    out
}

fn decode64(text: &str) -> Option<Vec<u8>> {
    let values: Vec<u32> = text
        .bytes()
        .filter(|b| !b.is_ascii_whitespace())
        .map(|b| B64.iter().position(|c| *c == b).map(|v| v as u32))
        .collect::<Option<_>>()?;
    let mut out = Vec::new();
    for chunk in values.chunks(4) {
        if chunk.len() < 2 {
            return None;
        }
        let n = chunk
            .iter()
            .enumerate()
            .fold(0u32, |n, (i, v)| n | v << (18 - 6 * i));
        for i in 0..chunk.len() - 1 {
            out.push((n >> (16 - 8 * i)) as u8);
        }
    }
    Some(out)
}

/// The start of a profile code.
const CODE_HEAD: &str = "MW1-";

/// A profile as a code to paste to a friend: which mods are on and off, and
/// their order (names only; the mods themselves are not in it).
pub fn profile_code(p: &Profile) -> String {
    let body = serde_json::json!({ "name": p.name, "enabled": p.enabled, "order": p.order });
    format!("{CODE_HEAD}{}", encode64(body.to_string().as_bytes()))
}

/// The profile a code holds.
pub fn read_code(code: &str) -> Result<Profile, String> {
    let body = code
        .trim()
        .strip_prefix(CODE_HEAD)
        .ok_or("a profile code starts with MW1-")?;
    let bytes = decode64(body).ok_or("the code is cut short or has a typo")?;
    let value: serde_json::Value =
        serde_json::from_slice(&bytes).map_err(|_| "the code is cut short or has a typo")?;
    let mut p: Profile = serde_json::from_value(value).map_err(|_| "the code is not a profile")?;
    p.name = p.name.chars().take(32).collect();
    if p.name.trim().is_empty() {
        p.name = "Imported".into();
    }
    Ok(p)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Two synthetic folder mods replacing the same file: the profile's
    /// order decides the winner, `mods.json` carries that order to the game
    /// (`State::arrange`), and a profile survives its code.
    #[test]
    fn profile_order_decides_fights_and_survives_its_code() {
        let dir = std::env::temp_dir().join(format!("mw-test-{}", now_secs()));
        let _ = fs::remove_dir_all(&dir);
        for name in ["alpha", "beta"] {
            let m = dir.join(name);
            fs::create_dir_all(m.join("files/obj")).unwrap();
            fs::write(m.join("mod.json"), format!("{{\"name\": \"{name}\"}}")).unwrap();
            fs::write(m.join("files/obj/P_EX100.mdlx"), name).unwrap();
        }
        let mut store = Store::load(&dir);
        let lib = read_library(&dir, &mut store);
        assert_eq!(lib.fights.len(), 1);
        assert_eq!(lib.fights[0].winner, "alpha");
        store.profile_mut().order = vec!["beta".into(), "alpha".into()];
        let lib = read_library(&dir, &mut store);
        assert_eq!(lib.fights[0].winner, "beta");
        assert!(lib.order_reason(&lib.cards[0]).is_some());
        apply_profile(&store, &dir).unwrap();
        let mut entries = mods::scan(&dir);
        mods::load_state(&dir).arrange(&mut entries);
        assert_eq!(entries[0].id(), "beta");
        let back = read_code(&profile_code(store.profile())).unwrap();
        assert_eq!(back.order, store.profile().order);
        let _ = fs::remove_dir_all(&dir);
    }
}

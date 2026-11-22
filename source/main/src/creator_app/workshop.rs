//! What Mythril Studio keeps besides the projects themselves: its own
//! settings and panel layout (`kh2-mod-studio.json` beside `mods.json`),
//! and the user's projects: the folder mods in the mods folder that hold a
//! `mod.json`, with their names, when they were last changed and their
//! covers, and duplicating, renaming and deleting them. A deleted project
//! is moved aside, not erased. Nothing here writes a `.kh2mod`, changes its
//! format, or turns mods on or off: the Studio makes mods, it does not
//! manage them. [rewrite design: the original has no mod maker]
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

/// Recent projects remembered.
const RECENT_KEPT: usize = 12;
/// The folder the quickstart offers in Documents, and its two parts.
pub const HOME_FOLDER: &str = "Mythril Studio";
/// The Studio's own file, beside `mods.json`.
pub const STORE: &str = "kh2-mod-studio.json";
/// The file an earlier build (the Mythril Workshop) kept its settings in.
const OLD_STORE: &str = "mythril-workshop.json";
/// Where deleted projects are kept, in the mods folder (a name with a dot
/// in front: the game does not read it as a mod).
pub const DELETED: &str = ".deleted-projects";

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
    /// The quickstart (game, projects folder, exports folder) was gone
    /// through; a Studio set up before it shows it once.
    #[serde(default)]
    pub quickstart_done: bool,
    /// Where projects are made and listed (None: the mods folder).
    #[serde(default)]
    pub projects_dir: Option<PathBuf>,
    /// Where exported projects are written (None: `exported` in the
    /// projects folder).
    #[serde(default)]
    pub exports_dir: Option<PathBuf>,
    /// The projects opened last, newest first (from any folder).
    #[serde(default)]
    pub recent: Vec<PathBuf>,
    /// The sidebar is folded away (View, or its own button).
    #[serde(default)]
    pub sidebar_hidden: bool,
    /// Sounds play as the timeline's playhead is dragged over them.
    #[serde(default)]
    pub scrub_sound: bool,
    /// The 3D views' frames a second (0: the display's refresh rate).
    #[serde(default)]
    pub view_fps: u32,
    #[serde(default)]
    pub motion: Motion,
    #[serde(default)]
    pub sound: bool,
    /// Raw data, recipe text and the other deeper parts are shown.
    #[serde(default)]
    pub advanced: bool,
    #[serde(default)]
    pub tips_dismissed: Vec<String>,
    /// The project (a mod folder) last opened.
    #[serde(default)]
    pub last_project: Option<PathBuf>,
    /// Text size, 100 = as designed (90 to 130).
    #[serde(default = "hundred")]
    pub text_scale: u32,
    /// The panels shown (View menu).
    #[serde(default = "yes")]
    pub show_explorer: bool,
    #[serde(default = "yes")]
    pub show_properties: bool,
    #[serde(default = "yes")]
    pub show_output: bool,
    /// The panels were hidden once for the linear creation flow.
    #[serde(default)]
    pub flow_layout: bool,
    /// The many-panel editor in place of the flow (View, Classic editor).
    #[serde(default)]
    pub classic: bool,
    /// Panel sizes dragged by their edges, in logical pixels (the dock's
    /// split and the step page's preview as a share in %; 0 = automatic).
    #[serde(default = "side_default")]
    pub side_w: u32,
    #[serde(default = "dock_default")]
    pub dock_w: u32,
    #[serde(default = "output_default")]
    pub output_h: u32,
    #[serde(default = "split_default")]
    pub dock_split: u32,
    #[serde(default)]
    pub preview_share: u32,
    /// The asset Explorer's list width (0 = automatic).
    #[serde(default)]
    pub assets_list_w: u32,
    /// Where the window was and how big, to open there again.
    #[serde(default)]
    pub window: Option<WindowPlace>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct WindowPlace {
    pub x: i32,
    pub y: i32,
    /// Logical pixels.
    pub w: u32,
    pub h: u32,
    #[serde(default)]
    pub maximized: bool,
}

fn side_default() -> u32 {
    188
}

fn dock_default() -> u32 {
    360
}

fn output_default() -> u32 {
    136
}

fn split_default() -> u32 {
    46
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
            quickstart_done: false,
            projects_dir: None,
            exports_dir: None,
            recent: Vec::new(),
            sidebar_hidden: false,
            scrub_sound: false,
            view_fps: 0,
            motion: Motion::System,
            sound: false,
            advanced: false,
            tips_dismissed: Vec::new(),
            last_project: None,
            text_scale: 100,
            show_explorer: false,
            show_properties: false,
            show_output: false,
            flow_layout: true,
            classic: false,
            side_w: side_default(),
            dock_w: dock_default(),
            output_h: output_default(),
            dock_split: split_default(),
            preview_share: 0,
            assets_list_w: 0,
            window: None,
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
        let mut store: Store = [STORE, OLD_STORE]
            .iter()
            .find_map(|name| {
                let bytes = fs::read(dir.join(name)).ok()?;
                serde_json::from_slice(&bytes).ok()
            })
            .unwrap_or_default();
        store.text_scale = store.text_scale.clamp(90, 130);
        // (A file from before the list: the project last opened starts it.)
        if store.recent.is_empty() {
            store.recent.extend(store.last_project.clone());
        }
        store
    }

    /// `folder` was opened: it goes to the front of the recent projects.
    /// Whether the list changed.
    pub fn opened(&mut self, folder: &Path) -> bool {
        if self.recent.first().is_some_and(|f| f == folder) {
            return false;
        }
        self.recent.retain(|f| f != folder);
        self.recent.insert(0, folder.to_path_buf());
        self.recent.truncate(RECENT_KEPT);
        true
    }

    /// Written beside and renamed over.
    pub fn save(&self, dir: &Path) -> Result<(), String> {
        fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        let next = dir.join(format!("{STORE}.new"));
        let bytes = serde_json::to_vec_pretty(self).map_err(|e| e.to_string())?;
        fs::write(&next, bytes).map_err(|e| e.to_string())?;
        fs::rename(next, dir.join(STORE)).map_err(|e| e.to_string())
    }

    /// The panels back as they start: all three shown.
    pub fn reset_layout(&mut self) {
        self.show_explorer = true;
        self.show_properties = true;
        self.show_output = true;
        self.side_w = side_default();
        self.dock_w = dock_default();
        self.output_h = output_default();
        self.dock_split = split_default();
        self.preview_share = 0;
        self.assets_list_w = 0;
    }
}

/// One of the user's projects, as the Projects page shows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Project {
    /// Where it is worked on: a `.msp`'s unpacked copy, or a folder project.
    pub folder: PathBuf,
    /// Its project file (`.msp`); None for a folder (the synthetic tests).
    pub file: Option<PathBuf>,
    pub name: String,
    /// The newest change to any of its files.
    pub edited: Option<SystemTime>,
    /// Its cover picture (`mod.json`'s `logo`), when the file is there.
    pub cover: Option<PathBuf>,
    /// How many attacks, spells, item and text changes it holds.
    pub parts: usize,
}

const PARTS: [&str; 4] = [
    "create/attacks",
    "create/magic",
    "create/items",
    "create/text",
];

fn manifest(folder: &Path) -> serde_json::Value {
    fs::read(folder.join("mod.json"))
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default()
}

fn newest_change(place: &Path) -> Option<SystemTime> {
    let mut newest = fs::metadata(place).and_then(|m| m.modified()).ok();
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
    newest
}

/// The projects in the mods folder: every folder with a `mod.json`, newest
/// change first. Folders whose name starts with a dot are left out.
pub fn projects(mods_dir: &Path) -> Vec<Project> {
    use super::project_file as pf;
    let entries: Vec<PathBuf> = fs::read_dir(mods_dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            !p.file_name()
                .is_some_and(|n| n.to_string_lossy().starts_with('.'))
        })
        .collect();
    let mut found: Vec<Project> = if pf::ready() {
        // Project files; a folder project made before them gets its `.msp`
        // beside it (the folder is left as it is) and is listed by that.
        let mut files: Vec<PathBuf> = entries
            .iter()
            .filter(|p| pf::is_msp(p) && p.is_file())
            .cloned()
            .collect();
        for folder in entries.iter().filter(|p| p.join("mod.json").is_file()) {
            if pf::beside(folder).is_some_and(|f| f.is_file()) {
                continue;
            }
            if let Ok(file) = pf::convert(folder) {
                files.push(file);
            }
        }
        files.iter().filter_map(|f| opened_project(f)).collect()
    } else {
        entries
            .into_iter()
            .filter(|p| p.join("mod.json").is_file())
            .map(project)
            .collect()
    };
    found.sort_by(|a, b| {
        b.edited
            .cmp(&a.edited)
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });
    found
}

/// What Home lists: the projects opened last (from any folder, those still
/// there), then the rest of the projects folder as `listed` has them.
pub fn recent(opened: &[PathBuf], listed: &[Project]) -> Vec<Project> {
    let mut out: Vec<Project> = opened
        .iter()
        .filter_map(|f| {
            listed
                .iter()
                .find(|p| p.key() == f.as_path())
                .cloned()
                .or_else(|| opened_project(f))
        })
        .collect();
    out.extend(
        listed
            .iter()
            .filter(|p| !opened.iter().any(|f| f.as_path() == p.key()))
            .cloned(),
    );
    out
}

/// The `Personal` line of the shell's folder list (`reg query`'s output):
/// its value, as written (it may hold `%NAME%`s).
fn shell_folder(text: &str) -> Option<&str> {
    text.lines()
        .find(|l| l.trim_start().starts_with("Personal"))
        .and_then(|l| {
            l.split_once("REG_EXPAND_SZ")
                .or_else(|| l.split_once("REG_SZ"))
        })
        .map(|(_, value)| value.trim())
        .filter(|v| !v.is_empty())
}

/// `%NAME%`s of `value` filled in from `var`; one it does not know stays.
fn expand(value: &str, var: impl Fn(&str) -> Option<String>) -> String {
    let mut out = String::new();
    let mut rest = value;
    while let Some(start) = rest.find('%') {
        out.push_str(&rest[..start]);
        let after = &rest[start + 1..];
        match after.find('%') {
            Some(end) => {
                match var(&after[..end]) {
                    Some(v) => out.push_str(&v),
                    None => out.push_str(&rest[start..start + end + 2]),
                }
                rest = &after[end + 1..];
            }
            None => {
                out.push_str(&rest[start..]);
                rest = "";
            }
        }
    }
    out.push_str(rest);
    out
}

/// The user's Documents folder: where Windows' shell says it is (it may be
/// inside OneDrive), else `Documents` in the home folder.
pub fn documents_dir() -> Option<PathBuf> {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let out = std::process::Command::new("reg")
            .args([
                "query",
                r"HKCU\Software\Microsoft\Windows\CurrentVersion\Explorer\User Shell Folders",
                "/v",
                "Personal",
            ])
            .creation_flags(0x0800_0000)
            .output();
        if let Ok(out) = out {
            let text = String::from_utf8_lossy(&out.stdout);
            if let Some(value) = shell_folder(&text) {
                let folder = PathBuf::from(expand(value, |name| std::env::var(name).ok()));
                if folder.is_dir() {
                    return Some(folder);
                }
            }
        }
        std::env::var_os("USERPROFILE")
            .map(|home| PathBuf::from(home).join("Documents"))
            .filter(|d| d.is_dir())
    }
    #[cfg(not(windows))]
    {
        std::env::home_dir().map(|home| home.join("Documents"))
    }
}

/// Where the quickstart offers to keep projects and exports:
/// `Mythril Studio\Projects` and `Mythril Studio\Exports` in Documents.
pub fn default_folders() -> Option<(PathBuf, PathBuf)> {
    let home = documents_dir()?.join(HOME_FOLDER);
    Some((home.join("Projects"), home.join("Exports")))
}

/// One project folder as the lists show it.
fn project(folder: PathBuf) -> Project {
    let m = manifest(&folder);
    let name = m
        .get("name")
        .and_then(|v| v.as_str())
        .filter(|n| !n.trim().is_empty())
        .map(str::to_owned)
        .unwrap_or_else(|| {
            folder
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default()
        });
    let cover = folder.join(m.get("logo").and_then(|v| v.as_str()).unwrap_or("logo.png"));
    let parts = PARTS
        .iter()
        .map(|kind| {
            fs::read_dir(folder.join(kind))
                .into_iter()
                .flatten()
                .flatten()
                .filter(|e| {
                    e.path()
                        .extension()
                        .is_some_and(|x| x.eq_ignore_ascii_case("json"))
                })
                .count()
        })
        .sum();
    let file = super::project_file::file_of(&folder);
    Project {
        edited: file
            .as_deref()
            .and_then(|f| fs::metadata(f).and_then(|m| m.modified()).ok())
            .or_else(|| newest_change(&folder)),
        cover: cover.is_file().then_some(cover),
        name,
        parts,
        folder,
        file,
    }
}

impl Project {
    /// What it is known by in the recent list: its file, else its folder.
    pub fn key(&self) -> &Path {
        self.file.as_deref().unwrap_or(&self.folder)
    }
}

/// The copy of a project file to work in (a folder project as it is).
fn opened_project(path: &Path) -> Option<Project> {
    if super::project_file::is_msp(path) {
        super::project_file::unpack(path).ok().map(project)
    } else {
        path.join("mod.json")
            .is_file()
            .then(|| project(path.to_path_buf()))
    }
}

/// A folder name in the mods folder no project has, made from `name`.
pub fn free_folder(mods_dir: &Path, name: &str) -> PathBuf {
    let base = creator::kit::slug(name);
    let mut folder = mods_dir.join(&base);
    let mut n = 2;
    while folder.exists() {
        folder = mods_dir.join(format!("{base}-{n}"));
        n += 1;
    }
    folder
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

/// A project's name changed in its `mod.json` (its folder keeps its name).
pub fn rename(folder: &Path, name: &str) -> Result<(), String> {
    let name = name.trim();
    if name.is_empty() {
        return Err("a project needs a name".into());
    }
    let mut m = manifest(folder);
    let map = m
        .as_object_mut()
        .ok_or("the project's mod.json is not a list of details")?;
    map.insert("name".into(), serde_json::json!(name));
    let text = serde_json::to_string_pretty(&m).map_err(|e| e.to_string())?;
    fs::write(folder.join("mod.json"), text + "\n").map_err(|e| e.to_string())
}

/// A copy of a project, named "<name> copy", in a folder of its own.
pub fn duplicate(mods_dir: &Path, project: &Project) -> Result<PathBuf, String> {
    let name = format!("{} copy", project.name);
    if let Some(file) = &project.file {
        // A project file: its copy saved first, then copied as a new file.
        let _ = super::project_file::save_if_changed(&project.folder);
        let to = super::project_file::free_file(file.parent().unwrap_or(mods_dir), &name);
        fs::copy(file, &to).map_err(|e| e.to_string())?;
        let work = super::project_file::unpack(&to)?;
        rename(&work, &name)?;
        super::project_file::save_if_changed(&work)?;
        return Ok(to);
    }
    let to = free_folder(mods_dir, &name);
    copy_folder(&project.folder, &to).map_err(|e| e.to_string())?;
    rename(&to, &name)?;
    Ok(to)
}

/// A project moved out of the mods folder into its `.deleted-projects`
/// folder (kept, so it can be brought back by hand): where it went.
pub fn delete(mods_dir: &Path, folder: &Path) -> Result<PathBuf, String> {
    let aside = mods_dir.join(DELETED).join(now_secs().to_string());
    fs::create_dir_all(&aside).map_err(|e| e.to_string())?;
    if let Some(file) = super::project_file::file_of(folder) {
        // A project file: it goes aside; its copy is let go.
        let _ = super::project_file::save_if_changed(folder);
        let to = aside.join(file.file_name().ok_or("the project file has no name")?);
        fs::rename(&file, &to)
            .or_else(|_| fs::copy(&file, &to).and_then(|_| fs::remove_file(&file)))
            .map_err(|e| e.to_string())?;
        let _ = fs::remove_dir_all(folder);
        return Ok(to);
    }
    let name = folder.file_name().ok_or("the project has no folder")?;
    let to = aside.join(name);
    fs::rename(folder, &to).map_err(|e| e.to_string())?;
    Ok(to)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Synthetic projects: the list finds folders with a `mod.json` only,
    /// with their names and parts; a duplicate, a rename and a delete
    /// (moved aside, not erased) show in it.
    #[test]
    fn project_list_duplicate_rename_delete() {
        let dir = std::env::temp_dir().join(format!("kh2ms-test-{}", now_secs()));
        let _ = fs::remove_dir_all(&dir);
        let first = dir.join("first");
        fs::create_dir_all(first.join("create/attacks")).unwrap();
        fs::write(first.join("mod.json"), r#"{"name": "First"}"#).unwrap();
        fs::write(first.join("create/attacks/a.json"), "{}").unwrap();
        fs::create_dir_all(dir.join("not-a-project")).unwrap();
        fs::create_dir_all(dir.join(".hidden")).unwrap();
        fs::write(dir.join(".hidden/mod.json"), "{}").unwrap();
        let list = projects(&dir);
        assert_eq!(list.len(), 1);
        assert_eq!((list[0].name.as_str(), list[0].parts), ("First", 1));
        let copy = duplicate(&dir, &list[0]).unwrap();
        assert_eq!(copy, dir.join("first-copy"));
        rename(&copy, "Second").unwrap();
        let names: Vec<String> = projects(&dir).into_iter().map(|p| p.name).collect();
        assert!(names.contains(&"Second".to_owned()) && names.contains(&"First".to_owned()));
        let kept = delete(&dir, &first).unwrap();
        assert!(kept.join("mod.json").is_file() && !first.exists());

        // Recent projects: the ones opened last come first, from any
        // folder; one that is gone is left out; the rest follow.
        let elsewhere = dir.join("elsewhere/far");
        fs::create_dir_all(&elsewhere).unwrap();
        fs::write(elsewhere.join("mod.json"), r#"{"name": "Far"}"#).unwrap();
        let mut store = Store::default();
        assert!(store.opened(&dir.join("gone")));
        assert!(store.opened(&elsewhere));
        assert!(!store.opened(&elsewhere));
        let listed = projects(&dir);
        let names: Vec<String> = recent(&store.recent, &listed)
            .into_iter()
            .map(|p| p.name)
            .collect();
        assert_eq!(names.first().map(String::as_str), Some("Far"));
        assert_eq!(names.len(), listed.len() + 1);

        // The shell's Documents line, with its names filled in.
        let line = "HKEY_CURRENT_USER\\...\\User Shell Folders\r\n    Personal    REG_EXPAND_SZ    %USERPROFILE%\\OneDrive\\Documents\r\n";
        let value = shell_folder(line).unwrap();
        assert_eq!(value, "%USERPROFILE%\\OneDrive\\Documents");
        let home = |name: &str| (name == "USERPROFILE").then(|| "C:\\Users\\A".to_owned());
        assert_eq!(expand(value, home), "C:\\Users\\A\\OneDrive\\Documents");
        assert_eq!(expand("50% %NOPE% x", home), "50% %NOPE% x");
        let left = projects(&dir);
        assert_eq!(left.len(), 1);
        assert_eq!(left[0].name, "Second");
        let _ = fs::remove_dir_all(&dir);
    }
}

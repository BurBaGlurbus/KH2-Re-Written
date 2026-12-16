//! Saves of the original game dropped on the window [rewrite design]: a
//! Steam save container (`KHIIFM.png`, `KHIIFM_WW.png`: a picture whose
//! `sqEX` chunk holds the Load Game slots) or one `KH2RW_NN` file becomes
//! the rewrite's `KH2RW_NN` files, slot for slot (`save::slot_files`). A
//! rewrite save already in a slot is kept as `KH2RW_NN.bak` before it is
//! replaced. A notice says which slots came in.
//!
//! The Load list's "Import save" reads the same files through the system's
//! file picker ([`Picker`]) and lists their saves ([`ImportList`]) so the
//! player picks the ones to bring in ([`import_slots`]).

use save::{
    data::SaveData,
    menu::Backend,
    slot_files::{self, Origin},
    slots::{SLOT_COUNT, Slot, Summary},
};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

/// One save found in a file to import.
#[derive(Clone)]
pub struct Found {
    /// 0-based: the slot it becomes (`KH2RW_NN`).
    pub slot: usize,
    pub data: SaveData,
    /// When it was saved (`time_t`), from the container's directory entry
    /// or the file's time.
    pub modified: i64,
    /// A save image the original's Load Game never lists ("New save").
    pub unnamed: bool,
    /// Its checksum was wrong and has been sealed again.
    pub resealed: bool,
}

/// The saves in `file`: a Steam save container (every slot) or one
/// `KH2RW_NN` file (its slot). Drops and the picker read files the same
/// way.
pub fn read_saves(file: &Path) -> Result<Vec<Found>, String> {
    let bytes = std::fs::read(file).map_err(|e| format!("{}: {e}", file.display()))?;
    let name = file.file_name().and_then(|n| n.to_str()).unwrap_or("");
    if let Some(slot) = slot_files::slot_of(name) {
        let (data, resealed) =
            slot_files::read_file(&bytes).map_err(|e| format!("{name} is no save ({e})"))?;
        let modified = std::fs::metadata(file)
            .and_then(|m| m.modified())
            .ok()
            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
            .map_or(0, |d| d.as_secs() as i64);
        return Ok(vec![Found {
            slot,
            data,
            modified,
            unnamed: false,
            resealed,
        }]);
    }
    let (found, skipped) = slot_files::read_container(&bytes)
        .map_err(|e| format!("{name} is not a KH2 save file ({e})"))?;
    for (what, why) in &skipped.files {
        eprintln!("{name}: {what} is no save ({why})");
    }
    if found.is_empty() {
        return Err(format!("{name} holds no saves"));
    }
    Ok(found
        .into_iter()
        .map(|s| Found {
            slot: s.slot,
            data: s.data,
            modified: s.modified,
            unnamed: s.origin == Origin::Unnamed,
            resealed: s.resealed,
        })
        .collect())
}

/// What one dropped file did.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Outcome {
    /// Slots written (0-based).
    pub written: Vec<usize>,
    /// Slots whose earlier save was kept, and the copy's file name.
    pub backed_up: Vec<(usize, String)>,
    /// Slots that already held the same save.
    pub same: Vec<usize>,
    /// Slots taken from save images the original's menu never shows
    /// ("New save" files), numbered after its own slots.
    pub unnamed: Vec<usize>,
    /// Saves whose checksum was wrong and was sealed again.
    pub resealed: Vec<usize>,
}

/// Whether `path` looks like a save this importer takes (by name and the
/// first bytes), so other files dropped on the window are left to the
/// part that wants them (the launcher's folder pick).
pub fn is_save_file(path: &Path) -> bool {
    let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
    if slot_files::slot_of(name).is_some() {
        return true;
    }
    let png = path
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("png"));
    png && std::fs::read(path).is_ok_and(|b| b.windows(4).take(0x2000).any(|w| w == b"sqEX"))
}

/// The first `KH2RW_NN.bak`, `.bak2`, ... that does not exist yet.
fn backup_path(dir: &Path, slot: usize) -> PathBuf {
    let base = slot_files::file_name(slot);
    (1..)
        .map(|n| {
            dir.join(if n == 1 {
                format!("{base}.bak")
            } else {
                format!("{base}.bak{n}")
            })
        })
        .find(|p| !p.exists())
        .expect("a free backup name")
}

/// Writes `image` as `slot`'s file in `dir` with the time it was saved,
/// keeping a different save already there as a backup.
fn put(dir: &Path, slot: usize, image: &[u8], saved: i64, out: &mut Outcome) -> Result<(), String> {
    let path = dir.join(slot_files::file_name(slot));
    match std::fs::read(&path) {
        Ok(old) if old == image => {
            out.same.push(slot);
            return Ok(());
        }
        Ok(_) => {
            let backup = backup_path(dir, slot);
            std::fs::copy(&path, &backup).map_err(|e| format!("{}: {e}", backup.display()))?;
            let name = backup
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            out.backed_up.push((slot, name));
        }
        Err(_) => {}
    }
    crate::save_files::write_atomic(&path, image)
        .map_err(|e| format!("{}: {e}", path.display()))?;
    crate::save_files::set_file_time(&path, saved);
    out.written.push(slot);
    Ok(())
}

/// Imports every save in the file at `file` into the save folder `dir`.
pub fn import(file: &Path, dir: &Path) -> Result<Outcome, String> {
    let found = read_saves(file)?;
    let all: Vec<usize> = found.iter().map(|s| s.slot).collect();
    import_slots(file, &found, &all, dir)
}

/// Imports the saves of `found` (read from `file`) whose slots `picks`
/// names into the save folder `dir`.
pub fn import_slots(
    file: &Path,
    found: &[Found],
    picks: &[usize],
    dir: &Path,
) -> Result<Outcome, String> {
    let mut out = Outcome::default();
    // A `KH2RW_NN` file of the save folder itself: nothing to do.
    let own = file
        .file_name()
        .and_then(|n| n.to_str())
        .and_then(slot_files::slot_of)
        .is_some()
        && file.parent().is_some_and(|p| same_dir(p, dir));
    if own {
        out.same.extend(picks);
        return Ok(out);
    }
    // The folder's own saves first become files (an old container's), so
    // a slot they hold is kept as a backup below.
    crate::save_files::prepare_save_folder(dir);
    for s in found.iter().filter(|s| picks.contains(&s.slot)) {
        if s.unnamed {
            out.unnamed.push(s.slot);
        }
        if s.resealed {
            out.resealed.push(s.slot);
        }
        put(dir, s.slot, s.data.bytes(), s.modified, &mut out)?;
    }
    Ok(out)
}

/// The import list's store: the saves of the chosen file in their slots
/// (read only; the host writes the picked ones with [`import_slots`]).
pub struct ImportList {
    pub file: PathBuf,
    pub found: Vec<Found>,
    slots: Vec<Slot>,
}

impl ImportList {
    pub fn new(file: PathBuf, found: Vec<Found>) -> Self {
        let mut slots = vec![Slot::Empty; SLOT_COUNT];
        for s in &found {
            if let Some(slot) = slots.get_mut(s.slot) {
                *slot = Slot::Valid {
                    summary: Summary::of(&s.data),
                    modified: s.modified,
                };
            }
        }
        Self { file, found, slots }
    }
}

impl Backend for ImportList {
    fn slots(&self) -> Vec<Slot> {
        self.slots.clone()
    }
    fn load(&mut self, _slot: usize) -> Option<SaveData> {
        None
    }
    fn save(&mut self, _slot: usize, _data: &SaveData) -> bool {
        false
    }
    fn delete(&mut self, _slot: usize) -> bool {
        false
    }
    fn capture(&mut self) -> SaveData {
        SaveData::blank()
    }
}

/// The system's file picker for a save file, on its own thread so the game
/// keeps drawing while it is open: `None` while it is, then the file chosen
/// (or `None` again when it was closed without one). Windows only.
pub struct Picker {
    answer: Arc<Mutex<Option<Option<PathBuf>>>>,
}

/// Whether this system has the picker.
pub const PICKER: bool = cfg!(windows);

/// `KH2RW_TEST_IMPORT=<file>` [test aid]: the picker answers this file at
/// once instead of opening.
pub const TEST_IMPORT: &str = "KH2RW_TEST_IMPORT";

impl Picker {
    pub fn open() -> Self {
        let answer = Arc::new(Mutex::new(None));
        if let Some(file) = std::env::var_os(TEST_IMPORT).filter(|v| !v.is_empty()) {
            *answer.lock().expect("new lock") = Some(Some(PathBuf::from(file)));
            return Self { answer };
        }
        let slot = answer.clone();
        std::thread::spawn(move || {
            let chosen = pick(start_folder().as_deref());
            if let Ok(mut s) = slot.lock() {
                *s = Some(chosen);
            }
        });
        Self { answer }
    }

    /// The answer once the picker has closed.
    pub fn take(&self) -> Option<Option<PathBuf>> {
        self.answer.lock().ok().and_then(|mut a| a.take())
    }
}

/// Where the picker opens: the Steam account's save folder of the
/// original when there is one account, else the folder of all of them,
/// else Documents.
fn start_folder() -> Option<PathBuf> {
    let documents = std::env::var_os("USERPROFILE").map(|p| PathBuf::from(p).join("Documents"));
    let Some(steam) = save::store::original_folder(&crate::launcher::install::game_documents())
    else {
        return documents;
    };
    let accounts: Vec<PathBuf> = std::fs::read_dir(&steam)
        .map(|entries| {
            entries
                .filter_map(Result::ok)
                .map(|e| e.path())
                .filter(|p| {
                    p.is_dir()
                        && p.file_name()
                            .and_then(|n| n.to_str())
                            .is_some_and(|n| n.bytes().all(|b| b.is_ascii_digit()))
                })
                .collect()
        })
        .unwrap_or_default();
    match accounts.as_slice() {
        [one] => Some(one.clone()),
        _ => Some(steam),
    }
}

#[cfg(windows)]
fn pick(start: Option<&Path>) -> Option<PathBuf> {
    let mut dialog = rfd::FileDialog::new()
        .set_title("Import save")
        .add_filter("KH2 save files (*.png)", &["png"])
        .add_filter("All files", &["*"]);
    if let Some(start) = start.filter(|p| p.is_dir()) {
        dialog = dialog.set_directory(crate::launcher::plain(start));
    }
    dialog.pick_file()
}

#[cfg(not(windows))]
fn pick(_start: Option<&Path>) -> Option<PathBuf> {
    None
}

fn same_dir(a: &Path, b: &Path) -> bool {
    match (std::fs::canonicalize(a), std::fs::canonicalize(b)) {
        (Ok(a), Ok(b)) => a == b,
        _ => a == b,
    }
}

/// The notice's lines for one dropped file.
pub fn notice_lines(file: &Path, result: &Result<Outcome, String>) -> Vec<String> {
    use crate::save_files::slot_numbers;
    let name = file
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let out = match result {
        Ok(out) => out,
        Err(e) => return vec![format!("Save import failed: {e}")],
    };
    let mut lines = Vec::new();
    if out.written.is_empty() {
        lines.push(format!(
            "Saves from {name}: already here (slots {})",
            slot_numbers(&out.same)
        ));
        return lines;
    }
    lines.push(format!(
        "Imported {name}: slots {} (files KH2RW_NN)",
        slot_numbers(&out.written)
    ));
    if !out.same.is_empty() {
        lines.push(format!("Already here: {}", slot_numbers(&out.same)));
    }
    for (slot, backup) in &out.backed_up {
        lines.push(format!(
            "Slot {:02} held another save: kept as {backup}",
            slot + 1
        ));
    }
    if !out.unnamed.is_empty() {
        lines.push(format!(
            "Extra saves the original's Load Game does not list: slots {}",
            slot_numbers(&out.unnamed)
        ));
    }
    if !out.resealed.is_empty() {
        lines.push(format!(
            "Checksum repaired: {}",
            slot_numbers(&out.resealed)
        ));
    }
    lines
}

/// Files dropped on the game's window, in any part: saves are imported
/// into the save folder and the notice says which slots came in; other
/// files are left to the part (the launcher takes a dropped game folder).
pub fn dropped(
    mut drops: bevy::ecs::message::MessageReader<bevy::window::FileDragAndDrop>,
    mut notice: bevy::ecs::system::ResMut<crate::mods::hot_reload::Notice>,
    mut frames: bevy::ecs::system::Local<u64>,
) {
    // `KH2RW_TEST_DROP=<file>` [test aid]: the file is taken as if dropped
    // on the window at frame `KH2RW_TEST_DROP_FRAME` (default 120) of the
    // process, whatever part runs then.
    *frames += 1;
    let at = std::env::var("KH2RW_TEST_DROP_FRAME")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(120);
    let test = (*frames == at)
        .then(|| std::env::var_os("KH2RW_TEST_DROP"))
        .flatten()
        .map(PathBuf::from);
    let paths = drops
        .read()
        .filter_map(|d| match d {
            bevy::window::FileDragAndDrop::DroppedFile { path_buf, .. } => Some(path_buf.clone()),
            _ => None,
        })
        .chain(test);
    for path_buf in paths {
        let path_buf = &path_buf;
        if !is_save_file(path_buf) {
            continue;
        }
        let dir = crate::save_files::save_folder();
        let result = import(path_buf, &dir);
        match &result {
            Ok(out) => eprintln!(
                "Save import from {}: written {}, kept {:?}, same {}",
                path_buf.display(),
                crate::save_files::slot_numbers(&out.written),
                out.backed_up,
                crate::save_files::slot_numbers(&out.same)
            ),
            Err(e) => eprintln!("Save import from {} failed: {e}", path_buf.display()),
        }
        if result.as_ref().is_ok_and(|o| !o.written.is_empty()) {
            crate::save_files::note_folder_changed();
        }
        notice.show(notice_lines(path_buf, &result));
    }
}

//! The system's own folder picker for the game folder, on its own thread so
//! the launcher keeps drawing while it is open. Windows only (the dialog of
//! File Explorer); elsewhere the launcher's in-window browser is used.
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

/// A picker that is open: `None` while it is, then the folder chosen (or
/// `None` again when it was closed without one).
pub struct Picker {
    answer: Arc<Mutex<Option<Option<PathBuf>>>>,
}

impl Picker {
    /// The answer once the picker has closed.
    pub fn take(&self) -> Option<Option<PathBuf>> {
        self.answer.lock().ok().and_then(|mut a| a.take())
    }
}

/// Whether this system has the picker.
pub const AVAILABLE: bool = cfg!(windows);

/// Opens the picker on `start` (the folder found or remembered).
pub fn open(title: &str, start: Option<&Path>) -> Picker {
    let answer = Arc::new(Mutex::new(None));
    let slot = answer.clone();
    let (title, start) = (title.to_owned(), start.map(Path::to_path_buf));
    std::thread::spawn(move || {
        let chosen = pick(&title, start.as_deref());
        if let Ok(mut s) = slot.lock() {
            *s = Some(chosen);
        }
    });
    Picker { answer }
}

/// The file picker on `start`, listing files with the extensions `kinds`
/// (the Skate 3 disc: an ISO or `default.xex`).
pub fn open_file(title: &str, start: Option<&Path>, kinds: &[&str]) -> Picker {
    let answer = Arc::new(Mutex::new(None));
    let slot = answer.clone();
    let (title, start) = (title.to_owned(), start.map(Path::to_path_buf));
    let kinds: Vec<String> = kinds.iter().map(|k| (*k).to_owned()).collect();
    std::thread::spawn(move || {
        let chosen = pick_file(&title, start.as_deref(), &kinds);
        if let Ok(mut s) = slot.lock() {
            *s = Some(chosen);
        }
    });
    Picker { answer }
}

/// The file picker listing files of the extensions `kinds`, under the
/// filter's name `label` (a mod, a picture).
pub fn open_file_named(title: &str, start: Option<&Path>, label: &str, kinds: &[&str]) -> Picker {
    let answer = Arc::new(Mutex::new(None));
    let slot = answer.clone();
    let (title, start, label) = (
        title.to_owned(),
        start.map(Path::to_path_buf),
        label.to_owned(),
    );
    let kinds: Vec<String> = kinds.iter().map(|k| (*k).to_owned()).collect();
    std::thread::spawn(move || {
        let chosen = pick_file_named(&title, start.as_deref(), &label, &kinds);
        if let Ok(mut s) = slot.lock() {
            *s = Some(chosen);
        }
    });
    Picker { answer }
}

#[cfg(windows)]
fn pick_file_named(
    title: &str,
    start: Option<&Path>,
    label: &str,
    kinds: &[String],
) -> Option<PathBuf> {
    let mut dialog = rfd::FileDialog::new()
        .set_title(title)
        .add_filter(label, kinds);
    if let Some(start) = start.filter(|p| p.is_dir()) {
        dialog = dialog.set_directory(crate::launcher::plain(start));
    }
    dialog.pick_file()
}

#[cfg(not(windows))]
fn pick_file_named(
    _title: &str,
    _start: Option<&Path>,
    _label: &str,
    _kinds: &[String],
) -> Option<PathBuf> {
    None
}

#[cfg(windows)]
fn pick_file(title: &str, start: Option<&Path>, kinds: &[String]) -> Option<PathBuf> {
    let mut dialog = rfd::FileDialog::new()
        .set_title(title)
        .add_filter("Skate 3 disc", kinds);
    if let Some(start) = start.filter(|p| p.is_dir()) {
        dialog = dialog.set_directory(crate::launcher::plain(start));
    }
    dialog.pick_file()
}

#[cfg(not(windows))]
fn pick_file(_title: &str, _start: Option<&Path>, _kinds: &[String]) -> Option<PathBuf> {
    None
}

#[cfg(windows)]
fn pick(title: &str, start: Option<&Path>) -> Option<PathBuf> {
    let mut dialog = rfd::FileDialog::new().set_title(title);
    if let Some(start) = start.filter(|p| p.is_dir()) {
        dialog = dialog.set_directory(crate::launcher::plain(start));
    }
    dialog.pick_folder()
}

#[cfg(not(windows))]
fn pick(_title: &str, _start: Option<&Path>) -> Option<PathBuf> {
    None
}

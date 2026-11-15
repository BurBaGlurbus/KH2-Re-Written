//! Where the Android app keeps the game copy, settings and saves
//! (docs/ANDROID.md). Android deletes an app's own folders when it is
//! uninstalled, so with the All files access permission everything lives in
//! one folder of the phone's shared storage, `Internal storage/KH2RW`, which
//! stays. Without the permission the app uses its own folders as before.
//!
//! Files found in the old places are moved over once: the game folder by
//! rename only (it is 15 GiB; a copy is left to the player), settings and
//! saves by copy (they are small, and the app's internal folder is another
//! disk to Android). Nothing that already exists in the shared folder is
//! overwritten, and nothing in the old places is deleted.
use crate::launcher::install::{self, find_game_below, has_executable};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

/// The shared folder's name, under the phone's internal storage.
pub const SHARED_FOLDER: &str = "KH2RW";
/// The engine's data folder, under the app's data folder (as on desktop).
pub const DATA_FOLDER: &str = "KH2FinalRewrite";
/// The collection's folder name, for a copy that sat straight in the old folder.
pub const GAME_FOLDER: &str = "KINGDOM HEARTS -HD 1.5+2.5 ReMIX-";

/// The app's own folders: `internal` (`/data/user/0/<package>/files`) and
/// `external` (`<storage>/Android/data/<package>/files`).
#[derive(Debug, Clone)]
pub struct OldFolders {
    pub internal: PathBuf,
    pub external: PathBuf,
}

/// The folders chosen for this run, what to tell the player, and what to
/// write to the log once it is open.
#[derive(Debug, Default)]
pub struct Settled {
    pub data: PathBuf,
    pub games: PathBuf,
    /// Where `KH2RW-log.txt` goes.
    pub log_dir: PathBuf,
    /// Lines for the launcher's storage screen; empty: nothing to say.
    pub notice: Vec<String>,
    /// The notice asks for All files access.
    pub ask: bool,
    pub log: Vec<String>,
}

/// The phone's shared storage from the app's external files folder:
/// `<root>/Android/data/<package>/files` gives `<root>`.
pub fn shared_storage_root(external: &Path) -> Option<PathBuf> {
    let names: Vec<_> = external
        .components()
        .rev()
        .take(4)
        .map(|c| c.as_os_str().to_string_lossy().into_owned())
        .collect();
    let [files, _package, data, android] = names.as_slice() else {
        return None;
    };
    (files == "files" && data == "data" && android == "Android")
        .then(|| external.ancestors().nth(4).map(Path::to_path_buf))
        .flatten()
}

/// The game folder in or under `dir`, if one is there.
fn game_in(dir: &Path) -> Option<PathBuf> {
    if has_executable(dir) {
        Some(dir.to_path_buf())
    } else {
        find_game_below(dir)
    }
}

/// Chooses this run's folders. `access` is whether the app may use shared
/// storage (All files access; None where Android has no such permission);
/// `shared` is the shared folder (`<storage>/KH2RW`).
pub fn settle(old: &OldFolders, shared: Option<&Path>, access: Option<bool>) -> Settled {
    let fallback = |notice: Vec<String>, ask: bool, log: Vec<String>| Settled {
        data: old.internal.clone(),
        games: old.external.clone(),
        log_dir: old.external.clone(),
        notice,
        ask,
        log,
    };
    let Some(shared) = shared else {
        return fallback(
            Vec::new(),
            false,
            vec!["no shared storage path; using the app's own folders".into()],
        );
    };
    match access {
        None => {
            return fallback(
                Vec::new(),
                false,
                vec!["Android before 11: using the app's own folders".into()],
            );
        }
        Some(false) => {
            return fallback(
                vec![
                    format!(
                        "Uninstalling the app deletes its own folder and the game files in it. To keep them, the app can keep the game, settings and saves in Internal storage/{SHARED_FOLDER}."
                    ),
                    "Tap Allow, turn on \"Allow access to manage all files\", then come back."
                        .into(),
                    "Continue uses the app's own folder for now.".into(),
                ],
                true,
                vec!["All files access not granted; using the app's own folders".into()],
            );
        }
        Some(true) => {}
    }
    if let Err(e) = fs::create_dir_all(shared) {
        return fallback(
            vec![format!(
                "Internal storage/{SHARED_FOLDER} could not be made ({e}). The app uses its own folder for now, which uninstalling deletes."
            )],
            false,
            vec![format!("could not make {}: {e}", shared.display())],
        );
    }
    let mut s = Settled {
        data: shared.to_path_buf(),
        games: shared.to_path_buf(),
        log_dir: shared.to_path_buf(),
        ..Settled::default()
    };

    // Settings, manifests and saves.
    let data_from = old.internal.join(DATA_FOLDER);
    let data_to = shared.join(DATA_FOLDER);
    match copy_new(&data_from, &data_to) {
        Ok(true) => s.log.push(format!(
            "copied {} to {}",
            data_from.display(),
            data_to.display()
        )),
        Ok(false) => {}
        Err(e) => {
            s.log
                .push(format!("could not copy {}: {e}", data_from.display()));
            s.notice.push(format!(
                "Settings and saves could not be copied to {SHARED_FOLDER} ({e}); they stay in the app's own folder this time."
            ));
            s.data = old.internal.clone();
        }
    }

    // The game copy.
    let mut moved: Vec<(PathBuf, PathBuf)> = Vec::new();
    if let Some(found) = game_in(shared) {
        s.log.push(format!("game folder: {}", found.display()));
    } else if let Some(found) = game_in(&old.external) {
        if found == old.external {
            // The files sit straight in the app's folder: no single folder
            // to rename, so the player moves them.
            s.games = old.external.clone();
            s.notice.push(
                "The game files are in the app's own folder, which uninstalling deletes, and not in a folder of their own, so the app cannot move them.".into(),
            );
            s.notice.push(how_to_move());
        } else {
            let name = found
                .file_name()
                .map_or_else(|| GAME_FOLDER.into(), |n| n.to_string_lossy().into_owned());
            let target = shared.join(&name);
            let canonical = fs::canonicalize(&found).unwrap_or_else(|_| found.clone());
            match move_new(&found, &target) {
                Ok(()) => {
                    s.log
                        .push(format!("moved {} to {}", found.display(), target.display()));
                    moved = vec![(found, target.clone()), (canonical, target)];
                }
                Err(e) => {
                    s.log
                        .push(format!("could not move {}: {e}", found.display()));
                    s.games = old.external.clone();
                    s.notice.push(format!(
                        "The game files are still in the app's own folder, which uninstalling deletes. The app could not move them ({e}) and uses them there for now."
                    ));
                    s.notice.push(how_to_move());
                }
            }
        }
    } else {
        s.log.push(format!(
            "no game folder yet; copy it into {}",
            shared.display()
        ));
    }

    // The launcher remembers the folder and manifest it last used; point
    // them at their new places (the manifest's own record of the folder is
    // left alone, so a moved folder is checked again in full).
    if s.data == shared {
        let mut maps = vec![(old.internal.clone(), shared.to_path_buf())];
        if let Ok(c) = fs::canonicalize(&old.internal) {
            maps.push((c, shared.to_path_buf()));
        }
        maps.extend(moved);
        let dir = data_to;
        let mut settings = install::load_settings(&dir);
        let mut changed = false;
        for slot in [&mut settings.game_folder, &mut settings.manifest] {
            if let Some(path) = slot.as_ref().and_then(|p| repoint(p, &maps)) {
                *slot = Some(path);
                changed = true;
            }
        }
        if changed && let Err(e) = install::save_settings(&dir, &settings) {
            s.log.push(format!("could not update the settings: {e}"));
        }
    }
    s
}

/// `path` under the first `(from, to)` that holds it, moved under `to`.
fn repoint(path: &Path, maps: &[(PathBuf, PathBuf)]) -> Option<PathBuf> {
    maps.iter()
        .find_map(|(from, to)| path.strip_prefix(from).ok().map(|rest| to.join(rest)))
}

/// My Files cannot open `Android/data` on Android 11 and later; a PC over
/// USB (MTP) can.
fn how_to_move() -> String {
    format!(
        "Use a PC: connect the phone over USB, and in File Explorer move the {GAME_FOLDER} folder from Android/data/io.github.kh2rewritten/files into {SHARED_FOLDER} (My Files cannot open that folder). Or copy it from the PC into {SHARED_FOLDER} again."
    )
}

/// Moves `from` to `to` by renaming, only when `to` does not exist. Never
/// copies.
pub fn move_new(from: &Path, to: &Path) -> io::Result<()> {
    if to.symlink_metadata().is_ok() {
        return Err(io::Error::new(
            io::ErrorKind::AlreadyExists,
            format!("{} already exists", to.display()),
        ));
    }
    fs::rename(from, to)
}

/// Copies the folder `from` to `to` when `from` exists and `to` does not:
/// into a `.part` folder first, renamed into place once complete. Ok(false):
/// nothing to do.
pub fn copy_new(from: &Path, to: &Path) -> io::Result<bool> {
    if !from.is_dir() || to.symlink_metadata().is_ok() {
        return Ok(false);
    }
    let mut part = to.as_os_str().to_owned();
    part.push(".part");
    let part = PathBuf::from(part);
    if part.symlink_metadata().is_ok() {
        fs::remove_dir_all(&part)?;
    }
    copy_tree(from, &part)?;
    fs::rename(&part, to)?;
    Ok(true)
}

fn copy_tree(from: &Path, to: &Path) -> io::Result<()> {
    fs::create_dir_all(to)?;
    for entry in fs::read_dir(from)? {
        let entry = entry?;
        let kind = entry.file_type()?;
        let dest = to.join(entry.file_name());
        if kind.is_dir() {
            copy_tree(&entry.path(), &dest)?;
        } else if kind.is_file() {
            fs::copy(entry.path(), dest)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use validation::KH2_EXECUTABLE;

    /// The shared folder wins over the old one; the old game folder is moved
    /// only when the shared folder has none, and never over a folder there.
    #[test]
    fn shared_folder_choice_and_moves() {
        let root = std::env::temp_dir().join(format!("kh2rw-storage-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let old = OldFolders {
            internal: root.join("internal"),
            external: root.join("storage/Android/data/pkg/files"),
        };
        let shared = shared_storage_root(&old.external)
            .expect("storage root")
            .join(SHARED_FOLDER);
        assert_eq!(shared, root.join("storage").join(SHARED_FOLDER));
        let make_game = |dir: &Path, tag: &str| {
            fs::create_dir_all(dir).unwrap();
            fs::write(dir.join(KH2_EXECUTABLE), tag).unwrap();
        };
        let old_game = old.external.join(GAME_FOLDER);
        make_game(&old_game, "old");
        fs::create_dir_all(old.internal.join(DATA_FOLDER).join("saves")).unwrap();
        fs::write(old.internal.join(DATA_FOLDER).join("saves/a.sav"), "save").unwrap();
        let settings = install::Settings {
            game_folder: Some(old_game.clone()),
            ..Default::default()
        };
        install::save_settings(&old.internal.join(DATA_FOLDER), &settings).unwrap();

        // No permission: the old folders, and a request.
        let s = settle(&old, Some(&shared), Some(false));
        assert!(s.ask && s.games == old.external && s.data == old.internal);
        assert!(!shared.exists());

        // Permission: the game is moved, data copied, settings repointed.
        let s = settle(&old, Some(&shared), Some(true));
        assert!(s.notice.is_empty(), "{:?}", s.notice);
        assert_eq!((s.games.as_path(), s.data.as_path()), (&*shared, &*shared));
        assert!(has_executable(&shared.join(GAME_FOLDER)) && !old_game.exists());
        assert_eq!(
            fs::read_to_string(shared.join(DATA_FOLDER).join("saves/a.sav")).unwrap(),
            "save"
        );
        let moved = install::load_settings(&shared.join(DATA_FOLDER));
        assert_eq!(moved.game_folder, Some(shared.join(GAME_FOLDER)));

        // Both present: the shared one is used and nothing is touched.
        make_game(&old_game, "old again");
        fs::write(old.internal.join(DATA_FOLDER).join("saves/a.sav"), "newer").unwrap();
        let s = settle(&old, Some(&shared), Some(true));
        assert_eq!(s.games, shared);
        assert_eq!(
            fs::read_to_string(old_game.join(KH2_EXECUTABLE)).unwrap(),
            "old again"
        );
        assert_eq!(
            fs::read_to_string(shared.join(GAME_FOLDER).join(KH2_EXECUTABLE)).unwrap(),
            "old"
        );
        assert_eq!(
            fs::read_to_string(shared.join(DATA_FOLDER).join("saves/a.sav")).unwrap(),
            "save"
        );

        // A move never replaces what is there.
        let other = root.join("other");
        fs::create_dir_all(&other).unwrap();
        assert!(move_new(&other, &shared.join(GAME_FOLDER)).is_err());
        assert!(other.exists());
        let _ = fs::remove_dir_all(&root);
    }
}

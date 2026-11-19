//! Files from the player's enabled mods, read in place of the installed
//! game's own (docs/mods.md). [rewrite design: the original has no mods]
//!
//! A mod replaces a file the game already has, named by the path the game
//! itself uses (`obj/P_EX100.mdlx`): the installed packages index their
//! files by the MD5 of that path, so a replacement is found by the same
//! digest when the package reader is asked for the entry. A remastered
//! picture stored after a file (the PC textures drawn over its PS2 images)
//! is replaced by its own name under that file's path.
//!
//! The installed source is still bound and verified as always; nothing of
//! it is written. A replacement that cannot be read is skipped with a
//! warning and the game's own bytes are used. With no table set (the
//! default, and every unattended run) the readers behave exactly as before.
use std::collections::HashMap;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, RwLock};

/// Where mod files start inside a mod's `files` folder for remastered
/// pictures: `remastered/<the file's path>/<the picture's name>`.
pub const REMASTERED: &str = "remastered";

/// The enabled mods' files, by what they replace.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct ModFiles {
    /// A file's bytes, by the MD5 of its path.
    originals: HashMap<[u8; 16], PathBuf>,
    /// A remastered picture, by the MD5 of its file's path and its own name
    /// (lowercase).
    remastered: HashMap<([u8; 16], String), PathBuf>,
}

/// What a mod file replaces.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Target {
    /// The file at this path.
    Original { path: String },
    /// The remastered picture `name` stored after the file at `path`.
    Remastered { path: String, name: String },
}

impl Target {
    /// What `relative` (a path under a mod's `files` folder, `/` between its
    /// parts) replaces; None for a path that names nothing (empty, or
    /// `remastered/` without a file path and a picture name).
    pub fn of(relative: &str) -> Option<Self> {
        let parts: Vec<&str> = relative.split('/').filter(|p| !p.is_empty()).collect();
        match parts.as_slice() {
            [] => None,
            [first, middle @ .., name] if first.eq_ignore_ascii_case(REMASTERED) => {
                if middle.is_empty() {
                    return None;
                }
                Some(Self::Remastered {
                    path: middle.join("/"),
                    name: (*name).to_owned(),
                })
            }
            parts => Some(Self::Original {
                path: parts.join("/"),
            }),
        }
    }

    /// The path of the installed file this is about.
    pub fn path(&self) -> &str {
        match self {
            Self::Original { path } | Self::Remastered { path, .. } => path,
        }
    }

    /// The package index's key for that file.
    pub fn name_hash(&self) -> [u8; 16] {
        crate::path_lookup::md5(self.path().as_bytes())
    }
}

impl ModFiles {
    /// Adds `file` for `target` unless an earlier mod already replaces it
    /// (the first mod in the list wins); false when it was already taken.
    pub fn add(&mut self, target: &Target, file: PathBuf) -> bool {
        let hash = target.name_hash();
        match target {
            Target::Original { .. } => match self.originals.entry(hash) {
                std::collections::hash_map::Entry::Occupied(_) => false,
                std::collections::hash_map::Entry::Vacant(v) => {
                    v.insert(file);
                    true
                }
            },
            Target::Remastered { name, .. } => {
                match self.remastered.entry((hash, name.to_ascii_lowercase())) {
                    std::collections::hash_map::Entry::Occupied(_) => false,
                    std::collections::hash_map::Entry::Vacant(v) => {
                        v.insert(file);
                        true
                    }
                }
            }
        }
    }

    pub fn len(&self) -> usize {
        self.originals.len() + self.remastered.len()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

static ACTIVE: RwLock<Option<Arc<ModFiles>>> = RwLock::new(None);
/// Files already warned about (one line each, not one a read).
static WARNED: Mutex<Vec<PathBuf>> = Mutex::new(Vec::new());

/// The files every read of this process uses from now on; None or an empty
/// table: the installed game's own.
pub fn set(files: Option<ModFiles>) {
    let files = files.filter(|f| !f.is_empty()).map(Arc::new);
    if let Ok(mut active) = ACTIVE.write() {
        *active = files;
    }
}

/// How many files the table set replaces.
pub fn active_count() -> usize {
    active().map_or(0, |a| a.len())
}

fn active() -> Option<Arc<ModFiles>> {
    ACTIVE.read().ok()?.clone()
}

/// `file`'s bytes when it is a regular file of at most `limit` bytes; a
/// warning (once a file) and None otherwise.
fn read(file: &Path, limit: u64) -> Option<Vec<u8>> {
    let result = (|| -> std::io::Result<Vec<u8>> {
        let handle = std::fs::File::open(file)?;
        let len = handle.metadata()?.len();
        if len > limit {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                format!("{len} bytes is over the {limit} byte limit for this file"),
            ));
        }
        let mut bytes = Vec::with_capacity(len as usize);
        handle.take(limit + 1).read_to_end(&mut bytes)?;
        if bytes.len() as u64 > limit {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                "the file grew past its limit while it was read",
            ));
        }
        Ok(bytes)
    })();
    match result {
        Ok(bytes) => Some(bytes),
        Err(e) => {
            if let Ok(mut warned) = WARNED.lock()
                && !warned.iter().any(|w| w == file)
            {
                warned.push(file.to_path_buf());
                eprintln!(
                    "Mod file skipped (the game's own is used): {}: {e}",
                    file.display()
                );
            }
            None
        }
    }
}

/// The enabled mods' bytes for the file whose path hashes to `name_hash`.
pub fn original(name_hash: &[u8; 16], limit: u32) -> Option<Vec<u8>> {
    let active = active()?;
    read(active.originals.get(name_hash)?, u64::from(limit))
}

/// The enabled mods' bytes for the remastered picture `name` (a package
/// record's 32 name bytes) of the file whose path hashes to `name_hash`.
pub fn remastered(name_hash: &[u8; 16], name: &[u8; 32], limit: u32) -> Option<Vec<u8>> {
    let active = active()?;
    if active.remastered.is_empty() {
        return None;
    }
    let end = name.iter().position(|&b| b == 0).unwrap_or(name.len());
    let name = std::str::from_utf8(&name[..end]).ok()?.to_ascii_lowercase();
    // A record's name may carry folders of its own; a mod names the picture
    // by the whole name or by its last part.
    let last = name.rsplit(['/', '\\']).next().unwrap_or(&name).to_owned();
    let file = active
        .remastered
        .get(&(*name_hash, name))
        .or_else(|| active.remastered.get(&(*name_hash, last)))?;
    read(file, u64::from(limit))
}

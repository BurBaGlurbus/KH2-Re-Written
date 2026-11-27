//! A code mod's private cache folder, `<data folder>/mod-cache/<mod>`, with
//! a size cap. Names are relative paths of plain parts; nothing outside the
//! folder can be named.

use std::fs;
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

pub struct Cache {
    root: PathBuf,
    limit: u64,
    /// Bytes in the folder (counted once, then kept up to date).
    used: Option<u64>,
}

/// The longest name, and parts deep.
const NAME_LIMIT: usize = 240;
const DEPTH_LIMIT: usize = 16;

/// `name` as a path under the folder, when every part is plain: letters,
/// digits, `-`, `_` and `.`, not starting with `.`.
pub fn plain_path(name: &str) -> Option<PathBuf> {
    if name.is_empty() || name.len() > NAME_LIMIT {
        return None;
    }
    let parts: Vec<&str> = name.split('/').collect();
    if parts.len() > DEPTH_LIMIT {
        return None;
    }
    let mut path = PathBuf::new();
    for part in parts {
        let plain = !part.is_empty()
            && !part.starts_with('.')
            && part
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'));
        if !plain {
            return None;
        }
        path.push(part);
    }
    Some(path)
}

fn folder_size(dir: &Path, depth: usize) -> u64 {
    let Ok(read) = fs::read_dir(dir) else {
        return 0;
    };
    read.flatten()
        .map(|e| match e.file_type() {
            Ok(t) if t.is_dir() && depth > 0 => folder_size(&e.path(), depth - 1),
            Ok(t) if t.is_file() => e.metadata().map_or(0, |m| m.len()),
            _ => 0,
        })
        .sum()
}

impl Cache {
    pub fn new(root: PathBuf, limit: u64) -> Cache {
        Cache {
            root,
            limit,
            used: None,
        }
    }

    pub fn limit(&self) -> u64 {
        self.limit
    }

    pub fn used(&mut self) -> u64 {
        *self
            .used
            .get_or_insert_with(|| folder_size(&self.root, DEPTH_LIMIT))
    }

    fn path(&self, name: &str) -> Option<PathBuf> {
        plain_path(name).map(|p| self.root.join(p))
    }

    pub fn size(&self, name: &str) -> Option<u64> {
        let path = self.path(name)?;
        fs::metadata(path)
            .ok()
            .filter(|m| m.is_file())
            .map(|m| m.len())
    }

    /// Up to `out.len()` bytes from `offset`; how many were read.
    pub fn read(&self, name: &str, offset: u64, out: &mut [u8]) -> Result<usize, i32> {
        let path = self.path(name).ok_or(crate::ERR_ARG)?;
        let mut f = fs::File::open(path).map_err(|_| crate::ERR_MISSING)?;
        f.seek(SeekFrom::Start(offset)).map_err(|_| crate::ERR_IO)?;
        let mut n = 0;
        while n < out.len() {
            match f.read(&mut out[n..]) {
                Ok(0) => break,
                Ok(k) => n += k,
                Err(_) => return Err(crate::ERR_IO),
            }
        }
        Ok(n)
    }

    /// Writes (or with `append`, adds to) the file, within the cap.
    pub fn write(&mut self, name: &str, bytes: &[u8], append: bool) -> Result<(), i32> {
        let path = self.path(name).ok_or(crate::ERR_ARG)?;
        let before = if append {
            0
        } else {
            fs::metadata(&path).map_or(0, |m| m.len())
        };
        let used = self.used();
        if used.saturating_sub(before) + bytes.len() as u64 > self.limit {
            return Err(crate::ERR_LIMIT);
        }
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|_| crate::ERR_IO)?;
        }
        let mut f = fs::OpenOptions::new()
            .create(true)
            .write(true)
            .append(append)
            .truncate(!append)
            .open(&path)
            .map_err(|_| crate::ERR_IO)?;
        f.write_all(bytes).map_err(|_| crate::ERR_IO)?;
        self.used = Some(used.saturating_sub(before) + bytes.len() as u64);
        Ok(())
    }

    pub fn delete(&mut self, name: &str) -> Result<(), i32> {
        let path = self.path(name).ok_or(crate::ERR_ARG)?;
        let meta = fs::metadata(&path).map_err(|_| crate::ERR_MISSING)?;
        if meta.is_dir() {
            fs::remove_dir_all(&path).map_err(|_| crate::ERR_IO)?;
            self.used = None;
        } else {
            fs::remove_file(&path).map_err(|_| crate::ERR_IO)?;
            if let Some(u) = self.used.as_mut() {
                *u = u.saturating_sub(meta.len());
            }
        }
        Ok(())
    }
}

//! Projects as `.msp` files (the owner's rule, 2026-11-22): a project is one
//! file, a ZIP of its mod folder (`mod.json`, `create/`, its own files);
//! exports stay `.kh2mod`. While the Studio works on one it unpacks it into
//! a copy of its own under the state folder's `.projects` (every page, the
//! checks, Play and Export keep working on a folder) and writes that copy
//! back into the `.msp` a moment after each change (`save_if_changed`).
//!
//! The copy holds `.msp-source.json`: the file it belongs to, that file's
//! size and time when the copy last matched it, and the newest change it
//! held then. A file changed elsewhere since is unpacked again; a copy
//! changed since (unsaved when the Studio stopped) is kept and written.

use std::{
    fs,
    io::{BufReader, BufWriter},
    path::{Path, PathBuf},
    sync::OnceLock,
    time::{SystemTime, UNIX_EPOCH},
};

use serde::{Deserialize, Serialize};

/// A project file's extension.
pub const EXT: &str = "msp";
/// The copy's note of its file (a dot name: packs and listings skip it).
const SOURCE: &str = ".msp-source.json";
/// The most one file of a project may hold.
const MOST: u64 = 1 << 30;

static ROOT: OnceLock<PathBuf> = OnceLock::new();

#[cfg(test)]
thread_local! {
    /// A test's own place for the copies (other tests see none).
    static TEST_ROOT: std::cell::RefCell<Option<PathBuf>> = const { std::cell::RefCell::new(None) };
}

/// Where the unpacked copies are kept (the state folder's `.projects`).
pub fn init(state_dir: &Path) {
    let _ = ROOT.set(state_dir.join(".projects"));
}

fn root() -> Option<PathBuf> {
    #[cfg(test)]
    if let Some(r) = TEST_ROOT.with(|r| r.borrow().clone()) {
        return Some(r);
    }
    ROOT.get().cloned()
}

/// Whether `.msp` files are in use (not in the synthetic tests).
pub fn ready() -> bool {
    root().is_some()
}

/// Whether `path` names a project file.
pub fn is_msp(path: &Path) -> bool {
    path.extension()
        .is_some_and(|x| x.eq_ignore_ascii_case(EXT))
}

#[derive(Serialize, Deserialize, Clone)]
struct Source {
    file: PathBuf,
    len: u64,
    modified: u128,
    /// The newest change of the copy when it last matched the file.
    saved: u128,
}

fn nanos(t: SystemTime) -> u128 {
    t.duration_since(UNIX_EPOCH).map_or(0, |d| d.as_nanos())
}

/// The file's size and time.
fn stamp(file: &Path) -> Option<(u64, u128)> {
    let m = fs::metadata(file).ok()?;
    Some((m.len(), nanos(m.modified().ok()?)))
}

/// A path written the same way each time (absolute, no `\\?\`).
fn plain(path: &Path) -> PathBuf {
    let path = std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf());
    let text = path.to_string_lossy();
    PathBuf::from(text.strip_prefix(r"\\?\").unwrap_or(&text))
}

/// The copy's folder for `msp`: a name from its path (FNV-1a), then the
/// file's own name, so the folder is named as the project.
pub fn work_of(msp: &Path) -> Option<PathBuf> {
    let root = root()?;
    let msp = plain(msp);
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in msp.to_string_lossy().to_lowercase().bytes() {
        h = (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3);
    }
    let stem = msp.file_stem()?.to_string_lossy().into_owned();
    Some(root.join(format!("{h:016x}")).join(stem))
}

fn read_source(work: &Path) -> Option<Source> {
    serde_json::from_slice(&fs::read(work.join(SOURCE)).ok()?).ok()
}

fn write_source(work: &Path, s: &Source) -> Result<(), String> {
    let bytes = serde_json::to_vec_pretty(s).map_err(|e| e.to_string())?;
    fs::write(work.join(SOURCE), bytes).map_err(|e| e.to_string())
}

/// The `.msp` a copy belongs to.
pub fn file_of(work: &Path) -> Option<PathBuf> {
    read_source(work).map(|s| s.file)
}

/// Every file of a folder by its path from there, dot names left out.
fn walk(folder: &Path, prefix: &str, out: &mut Vec<(String, PathBuf)>) {
    let mut entries: Vec<_> = fs::read_dir(folder)
        .into_iter()
        .flatten()
        .flatten()
        .collect();
    entries.sort_by_key(|e| e.file_name());
    for entry in entries {
        let name = entry.file_name().to_string_lossy().into_owned();
        if name.starts_with('.') {
            continue;
        }
        let path = if prefix.is_empty() {
            name
        } else {
            format!("{prefix}/{name}")
        };
        match entry.file_type() {
            Ok(kind) if kind.is_dir() => walk(&entry.path(), &path, out),
            Ok(kind) if kind.is_file() => out.push((path, entry.path())),
            _ => {}
        }
    }
}

/// The newest change in a folder (dot names left out; a folder's own time
/// counts, so a file taken away does too).
fn newest(folder: &Path) -> u128 {
    let mut out = 0;
    let mut stack = vec![folder.to_path_buf()];
    while let Some(dir) = stack.pop() {
        if let Ok(t) = fs::metadata(&dir).and_then(|m| m.modified()) {
            out = out.max(nanos(t));
        }
        for e in fs::read_dir(&dir).into_iter().flatten().flatten() {
            if e.file_name().to_string_lossy().starts_with('.') {
                continue;
            }
            match e.file_type() {
                Ok(kind) if kind.is_dir() => stack.push(e.path()),
                _ => {
                    if let Ok(t) = e.metadata().and_then(|m| m.modified()) {
                        out = out.max(nanos(t));
                    }
                }
            }
        }
    }
    out
}

/// `folder` written as the project file `msp` (beside and renamed over).
fn pack(folder: &Path, msp: &Path) -> Result<(), String> {
    let mut files = Vec::new();
    walk(folder, "", &mut files);
    let part = msp.with_extension("msp.part");
    let write = || -> std::io::Result<()> {
        if let Some(dir) = msp.parent() {
            fs::create_dir_all(dir)?;
        }
        let mut archive = data::zip_archive::Writer::new(BufWriter::new(fs::File::create(&part)?));
        for (path, file) in &files {
            archive.add(path, &fs::read(file)?)?;
        }
        archive.finish()?;
        fs::rename(&part, msp)
    };
    write().map_err(|e| {
        let _ = fs::remove_file(&part);
        format!("{}: {e}", msp.display())
    })
}

/// Notes that the copy and its file match now.
fn matched(work: &Path, msp: &Path) -> Result<(), String> {
    let (len, modified) = stamp(msp).ok_or_else(|| format!("{} is not there", msp.display()))?;
    let mut note = Source {
        file: plain(msp),
        len,
        modified,
        saved: 0,
    };
    // Written once so the folder's own time takes the new note, then again
    // with the newest change (a file rewritten leaves its folder's time).
    write_source(work, &note)?;
    note.saved = newest(work);
    write_source(work, &note)
}

/// The copy of `msp` to work in: unpacked when there is none or the file
/// changed elsewhere since.
pub fn unpack(msp: &Path) -> Result<PathBuf, String> {
    let work = work_of(msp).ok_or("project files are not in use")?;
    let now = stamp(msp).ok_or_else(|| format!("{} is not there", msp.display()))?;
    if let Some(s) = read_source(&work)
        && (s.len, s.modified) == now
        && work.join("mod.json").is_file()
    {
        return Ok(work);
    }
    let _ = fs::remove_dir_all(&work);
    fs::create_dir_all(&work).map_err(|e| e.to_string())?;
    let mut f = BufReader::new(fs::File::open(msp).map_err(|e| e.to_string())?);
    let entries = data::zip_archive::list(&mut f)
        .map_err(|e| format!("{} is not a Mythril Studio project ({e})", msp.display()))?;
    for e in &entries {
        // Only plain paths inside the copy.
        let parts: Vec<&str> = e
            .name
            .split(['/', '\\'])
            .filter(|p| !p.is_empty())
            .collect();
        if parts.is_empty()
            || parts
                .iter()
                .any(|p| *p == ".." || *p == "." || p.contains(':'))
        {
            continue;
        }
        let bytes = data::zip_archive::read(&mut f, e, MOST).map_err(|e| e.to_string())?;
        let to = parts.iter().fold(work.clone(), |p, part| p.join(part));
        if let Some(dir) = to.parent() {
            fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        }
        fs::write(&to, bytes).map_err(|e| e.to_string())?;
    }
    if !work.join("mod.json").is_file() {
        let _ = fs::remove_dir_all(&work);
        return Err(format!(
            "{} is not a Mythril Studio project (no mod.json inside)",
            msp.display()
        ));
    }
    matched(&work, msp)?;
    Ok(work)
}

/// A project made in `work` (its copy) becomes the file `msp`.
pub fn adopt(work: &Path, msp: &Path) -> Result<(), String> {
    pack(work, msp)?;
    matched(work, msp)
}

/// Writes the copy into its `.msp` when something in it changed since the
/// two last matched. Whether it wrote.
pub fn save_if_changed(work: &Path) -> Result<bool, String> {
    let Some(s) = read_source(work) else {
        return Ok(false);
    };
    if !work.join("mod.json").is_file() || newest(work) <= s.saved {
        return Ok(false);
    }
    pack(work, &s.file)?;
    matched(work, &s.file)?;
    Ok(true)
}

/// A free project file in `dir` for `name` (no file and no folder by it).
pub fn free_file(dir: &Path, name: &str) -> PathBuf {
    // Named as the project, less what Windows does not allow in a name.
    let kept: String = name
        .chars()
        .filter(|c| !r#"<>:"/\|?*"#.contains(*c) && !c.is_control())
        .collect();
    let kept = kept.trim().trim_end_matches('.').trim();
    let base = if kept.is_empty() {
        creator::kit::slug(name)
    } else {
        kept.to_owned()
    };
    let mut n = 1;
    loop {
        let stem = if n == 1 {
            base.clone()
        } else {
            format!("{base}-{n}")
        };
        let file = dir.join(format!("{stem}.{EXT}"));
        if !file.exists() && !dir.join(&stem).exists() {
            return file;
        }
        n += 1;
    }
}

/// The project file beside a project folder made before `.msp` files.
pub fn beside(folder: &Path) -> Option<PathBuf> {
    let name = folder.file_name()?.to_string_lossy().into_owned();
    Some(folder.parent()?.join(format!("{name}.{EXT}")))
}

/// A project folder made before `.msp` files gets its `.msp` beside it (the
/// folder itself is left as it is): the file.
pub fn convert(folder: &Path) -> Result<PathBuf, String> {
    let msp = beside(folder).ok_or("the folder has no name")?;
    if !msp.is_file() {
        pack(folder, &msp)?;
    }
    Ok(msp)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Synthetic: a project folder packed into a `.msp`, unpacked into its
    /// copy, a change written back, and the file changed elsewhere unpacked
    /// again.
    #[test]
    fn a_project_file_round_trips() {
        let base = std::env::temp_dir().join(format!("msp-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        TEST_ROOT.with(|r| *r.borrow_mut() = Some(base.join("state").join(".projects")));
        let folder = base.join("projects").join("my-mod");
        fs::create_dir_all(folder.join("create/attacks")).unwrap();
        fs::write(folder.join("mod.json"), b"{\"name\":\"My mod\"}").unwrap();
        fs::write(folder.join("create/attacks/a.json"), b"{\"x\":1}").unwrap();
        let msp = convert(&folder).unwrap();
        assert!(msp.ends_with("my-mod.msp"));
        let work = unpack(&msp).unwrap();
        assert!(work.ends_with("my-mod"));
        assert_eq!(
            fs::read(work.join("create/attacks/a.json")).unwrap(),
            b"{\"x\":1}"
        );
        assert_eq!(file_of(&work), Some(plain(&msp)));
        assert!(!save_if_changed(&work).unwrap());
        std::thread::sleep(std::time::Duration::from_millis(30));
        fs::write(work.join("create/attacks/a.json"), b"{\"x\":2}").unwrap();
        assert!(save_if_changed(&work).unwrap());
        // The file now holds the change: a fresh copy reads it.
        fs::remove_dir_all(&work).unwrap();
        let work = unpack(&msp).unwrap();
        assert_eq!(
            fs::read(work.join("create/attacks/a.json")).unwrap(),
            b"{\"x\":2}"
        );
        // The folder made before is left as it was.
        assert_eq!(
            fs::read(folder.join("create/attacks/a.json")).unwrap(),
            b"{\"x\":1}"
        );
        let _ = fs::remove_dir_all(&base);
    }
}

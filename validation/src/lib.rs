//! Read-only source identity. Detection is evidence, not build qualification.

pub mod host;

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    fs::{self, File},
    io::{self, Read},
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
    time::{SystemTime, UNIX_EPOCH},
};

pub const KH2_EXECUTABLE: &str = "KINGDOM HEARTS II FINAL MIX.exe";
const PACKAGES: [&str; 6] = ["first", "second", "third", "fourth", "fifth", "sixth"];

/// A game of the KINGDOM HEARTS HD 1.5+2.5 ReMIX collection: its program
/// and the name its packages start with (`Image/<folder>/PREFIX_first.hed`
/// and its `.pkg`, or `PREFIX.hed` alone). The packages themselves are
/// found on disk (`find_packages`), not listed here.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Game {
    pub id: &'static str,
    pub name: &'static str,
    pub executable: &'static str,
    pub prefix: &'static str,
    /// The manifest's product text.
    pub product: &'static str,
    pub executable_role: &'static str,
    pub package_role: &'static str,
}

pub const KH1: Game = Game {
    id: "kh1",
    name: "KINGDOM HEARTS FINAL MIX",
    executable: "KINGDOM HEARTS FINAL MIX.exe",
    prefix: "kh1",
    product: "KINGDOM HEARTS FINAL MIX (Steam collection candidate)",
    executable_role: "kh1_executable_candidate",
    package_role: "kh1_package_candidate",
};

pub const RECOM: Game = Game {
    id: "recom",
    name: "KINGDOM HEARTS Re:Chain of Memories",
    executable: "KINGDOM HEARTS Re_Chain of Memories.exe",
    prefix: "Recom",
    product: "KINGDOM HEARTS Re:Chain of Memories (Steam collection candidate)",
    executable_role: "recom_executable_candidate",
    package_role: "recom_package_candidate",
};

pub const KH2: Game = Game {
    id: "kh2",
    name: "KINGDOM HEARTS II FINAL MIX",
    executable: KH2_EXECUTABLE,
    prefix: "kh2",
    product: "KINGDOM HEARTS II FINAL MIX (Steam collection candidate)",
    executable_role: "kh2_executable_candidate",
    package_role: "kh2_package_candidate",
};

pub const BBS: Game = Game {
    id: "bbs",
    name: "KINGDOM HEARTS Birth by Sleep FINAL MIX",
    executable: "KINGDOM HEARTS Birth by Sleep FINAL MIX.exe",
    prefix: "bbs",
    product: "KINGDOM HEARTS Birth by Sleep FINAL MIX (Steam collection candidate)",
    executable_role: "bbs_executable_candidate",
    package_role: "bbs_package_candidate",
};

/// The movie player: only movies (and one package of its menus).
pub const THEATER: Game = Game {
    id: "theater",
    name: "KINGDOM HEARTS Theater",
    executable: "KINGDOM HEARTS Theater.exe",
    prefix: "Theater",
    product: "KINGDOM HEARTS Theater (Steam collection candidate)",
    executable_role: "theater_executable_candidate",
    package_role: "theater_package_candidate",
};

/// The collection's games, in the collection's own order.
pub static GAMES: [Game; 5] = [KH1, RECOM, KH2, BBS, THEATER];

/// The game with this id (`kh1`, `recom`, `kh2`, `bbs`, `theater`).
pub fn game(id: &str) -> Option<&'static Game> {
    GAMES.iter().find(|g| g.id == id)
}

/// Package names in the order the games read them.
const ORDER: [&str; 10] = [
    "first", "second", "third", "fourth", "fifth", "sixth", "seventh", "eighth", "ninth", "tenth",
];

/// Where a package's stem (`kh2_first`) sorts among `prefix`'s, None when
/// it is not one of them: the prefix alone first, then first, second ...
/// tenth, then any other name.
fn package_key(prefix: &str, stem: &str) -> Option<(usize, String)> {
    let head = stem.get(..prefix.len())?;
    if !head.eq_ignore_ascii_case(prefix) {
        return None;
    }
    let rest = &stem[prefix.len()..];
    if rest.is_empty() {
        return Some((0, String::new()));
    }
    let rest = rest.strip_prefix('_')?.to_ascii_lowercase();
    Some(match ORDER.iter().position(|o| *o == rest) {
        Some(n) => (n + 1, rest),
        None => (ORDER.len() + 1, rest),
    })
}

/// Every `Image/<any folder>/PREFIX_*.hed` of `game` under `root` that has
/// its `.pkg` beside it, as relative paths in the order the game reads
/// them (first, second, third ... then any other names). For KH2 on a
/// whole install this is `required_files`' six indexes, in their order.
pub fn find_packages(root: &Path, game: &Game) -> Vec<String> {
    let mut found: Vec<((usize, String), String, String)> = Vec::new();
    for folder in fs::read_dir(root.join("Image")).into_iter().flatten().flatten() {
        if !folder.file_type().is_ok_and(|t| t.is_dir()) {
            continue;
        }
        let folder_name = folder.file_name().to_string_lossy().into_owned();
        for file in fs::read_dir(folder.path()).into_iter().flatten().flatten() {
            let name = file.file_name().to_string_lossy().into_owned();
            let Some(stem) = name.strip_suffix(".hed") else {
                continue;
            };
            let Some(key) = package_key(game.prefix, stem) else {
                continue;
            };
            if !file.file_type().is_ok_and(|t| t.is_file())
                || !folder.path().join(format!("{stem}.pkg")).is_file()
            {
                continue;
            }
            let path = format!("Image/{folder_name}/{name}");
            found.push((key, folder_name.clone(), path));
        }
    }
    found.sort();
    found.into_iter().map(|(_, _, path)| path).collect()
}

/// `game`'s files to scan: its program, then each found index with its
/// package. KH2 keeps its fixed set (`required_files`), so manifests made
/// before still bind.
pub fn game_files(root: &Path, game: &Game) -> Vec<(String, &'static str)> {
    if game.id == KH2.id {
        return required_files();
    }
    let mut files = vec![(game.executable.to_owned(), game.executable_role)];
    for hed in find_packages(root, game) {
        let pkg = format!("{}.pkg", hed.trim_end_matches(".hed"));
        files.push((hed, game.package_role));
        files.push((pkg, game.package_role));
    }
    files
}

/// Whether `root` is the KINGDOM HEARTS HD 1.5+2.5 ReMIX collection: the
/// KH2 program and its six packages as this build reads them, and at least
/// Birth by Sleep's packages. Err says what is missing.
pub fn collection_check(root: &Path) -> Result<(), String> {
    let wanted = "Choose the \"KINGDOM HEARTS -HD 1.5+2.5 ReMIX-\" folder Steam installed (in Steam: right-click the game, Manage, Browse local files).";
    if !root.join(KH2_EXECUTABLE).is_file() {
        return Err(format!(
            "There is no \"{KH2_EXECUTABLE}\" in this folder. {wanted}"
        ));
    }
    let kh2: Vec<String> = required_files()
        .into_iter()
        .map(|(path, _)| path)
        .filter(|path| path.ends_with(".hed"))
        .collect();
    if find_packages(root, &KH2) != kh2 {
        return Err(format!(
            "KINGDOM HEARTS II FINAL MIX's packages here are not the six it reads (Image/dt/kh2_first to kh2_sixth). Verify the game's files in Steam. {wanted}"
        ));
    }
    if find_packages(root, &BBS).is_empty() {
        return Err(format!(
            "This folder has no Birth by Sleep packages (Image/dt/bbs_*.hed), so it is not the whole KINGDOM HEARTS HD 1.5+2.5 ReMIX collection. {wanted}"
        ));
    }
    Ok(())
}
/// Schema 2 also records the SHA-256 of every CHUNK_SIZE-byte chunk, so a
/// session can verify exactly the bytes it reads against the full scan.
pub const SCHEMA: u32 = 2;
pub const CHUNK_SIZE: u64 = 1 << 20;

#[derive(Debug, Serialize, Deserialize)]
pub struct SourceFile {
    pub relative_path: String,
    pub size: u64,
    pub modified_unix_nanos: u128,
    pub sha256: String,
    pub role: String,
    /// SHA-256 (hex) of each CHUNK_SIZE chunk in order (schema 2).
    #[serde(default)]
    pub chunks: Vec<String>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct SourceManifest {
    pub schema_version: u32,
    /// Binds every file's chunk digests (schema 2); see `chunk_identity`.
    #[serde(default)]
    pub chunk_identity: String,
    pub canonical_source_path: PathBuf,
    pub product: String,
    pub observed_app_id: Option<String>,
    pub observed_build_id: Option<String>,
    pub observed_steam_language: Option<String>,
    pub qualification: String,
    pub edition_confidence: String,
    pub content_identity: String,
    pub files: Vec<SourceFile>,
    pub unknowns: Vec<String>,
}

fn invalid(message: impl Into<String>) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message.into())
}

fn timestamp(time: SystemTime) -> io::Result<u128> {
    Ok(time
        .duration_since(UNIX_EPOCH)
        .map_err(|_| invalid("timestamp predates Unix epoch"))?
        .as_nanos())
}

/// Hash a regular file using bounded memory, rejecting metadata changes during reading.
pub fn inspect_file(root: &Path, relative: &str, role: &str) -> io::Result<SourceFile> {
    inspect_file_with(root, relative, role, true)
}

/// `inspect_file`; `chunks` = false skips the per-chunk digests (a check
/// against an existing manifest needs only the whole-file hash).
pub fn inspect_file_with(
    root: &Path,
    relative: &str,
    role: &str,
    with_chunks: bool,
) -> io::Result<SourceFile> {
    inspect_file_counted(root, relative, role, with_chunks, None)
}

/// A small file read whole by `read_file_whole`.
pub struct WholeFile {
    pub size: u64,
    pub modified_unix_nanos: u128,
    pub bytes: Vec<u8>,
}

/// Reads a small regular file whole (at most `limit` bytes) with
/// `inspect_file`'s checks: the path stays inside the root, it is a file,
/// and its size and time do not change while it is read. The caller checks
/// (hashes or compares) exactly the bytes it then uses.
pub fn read_file_whole(root: &Path, relative: &str, limit: u64) -> io::Result<WholeFile> {
    let path = root.join(relative);
    let resolved = fs::canonicalize(&path)?;
    if !resolved.starts_with(root) {
        return Err(invalid("source link escapes the selected installation"));
    }
    let before = fs::metadata(&resolved)?;
    if !before.is_file() {
        return Err(invalid(format!("expected a file: {relative}")));
    }
    if before.len() > limit {
        return Err(invalid(format!("{relative} exceeds its read limit")));
    }
    let mut file = File::open(&resolved)?;
    let mut bytes = Vec::with_capacity(before.len() as usize);
    (&mut file).take(limit + 1).read_to_end(&mut bytes)?;
    let after = file.metadata()?;
    let path_after = fs::metadata(&resolved)?;
    if bytes.len() as u64 != before.len()
        || after.len() != before.len()
        || after.modified()? != before.modified()?
        || path_after.len() != before.len()
        || path_after.modified()? != before.modified()?
    {
        return Err(invalid(format!(
            "source changed during scan: {relative}; finish Steam updates and retry"
        )));
    }
    Ok(WholeFile {
        size: bytes.len() as u64,
        modified_unix_nanos: timestamp(before.modified()?)?,
        bytes,
    })
}

/// `inspect_file_with`, adding each hashed chunk's length to `progress`.
fn inspect_file_counted(
    root: &Path,
    relative: &str,
    role: &str,
    with_chunks: bool,
    progress: Option<&AtomicU64>,
) -> io::Result<SourceFile> {
    let path = root.join(relative);
    let resolved = fs::canonicalize(&path)?;
    if !resolved.starts_with(root) {
        return Err(invalid("source link escapes the selected installation"));
    }
    let before = fs::metadata(&resolved)?;
    if !before.is_file() {
        return Err(invalid(format!("expected a file: {relative}")));
    }
    let mut file = File::open(&resolved)?;
    let mut hash = Sha256::new();
    let mut buffer = vec![0; CHUNK_SIZE as usize];
    let mut bytes = 0u64;
    let mut chunks = Vec::new();
    loop {
        // Fill a whole chunk (short reads are legal) so chunk bounds are
        // fixed multiples of CHUNK_SIZE.
        let mut filled = 0;
        while filled < buffer.len() {
            let count = file.read(&mut buffer[filled..])?;
            if count == 0 {
                break;
            }
            filled += count;
        }
        if filled == 0 {
            break;
        }
        hash.update(&buffer[..filled]);
        if with_chunks {
            chunks.push(format!("{:x}", Sha256::digest(&buffer[..filled])));
        }
        bytes += filled as u64;
        if let Some(progress) = progress {
            progress.fetch_add(filled as u64, Ordering::Relaxed);
        }
        if filled < buffer.len() {
            break;
        }
    }
    let after = file.metadata()?;
    let path_after = fs::metadata(&resolved)?;
    if bytes != before.len()
        || after.len() != before.len()
        || after.modified()? != before.modified()?
        || path_after.len() != before.len()
        || path_after.modified()? != before.modified()?
    {
        return Err(invalid(format!(
            "source changed during scan: {relative}; finish Steam updates and retry"
        )));
    }
    Ok(SourceFile {
        relative_path: relative.replace('\\', "/"),
        size: bytes,
        modified_unix_nanos: timestamp(before.modified()?)?,
        sha256: format!("{:x}", hash.finalize()),
        role: role.into(),
        chunks,
    })
}

/// SHA-256 over every file's chunk digests in path order, so the chunk
/// records cannot drift from the manifest they came with.
pub fn chunk_identity(files: &[SourceFile]) -> String {
    let mut sorted: Vec<_> = files.iter().collect();
    sorted.sort_by(|a, b| a.relative_path.cmp(&b.relative_path));
    let mut hash = Sha256::new();
    hash.update(b"kh2-source-chunks-v1\0");
    hash.update(CHUNK_SIZE.to_le_bytes());
    for file in sorted {
        hash.update((file.relative_path.len() as u64).to_le_bytes());
        hash.update(file.relative_path.as_bytes());
        hash.update((file.chunks.len() as u64).to_le_bytes());
        for c in &file.chunks {
            hash.update(c.as_bytes());
        }
    }
    format!("{:x}", hash.finalize())
}

/// `inspect_file` for every listed file, several at a time.
pub fn inspect_files(
    root: &Path,
    list: &[(String, &str)],
    with_chunks: bool,
) -> io::Result<Vec<SourceFile>> {
    inspect_files_counted(root, list, with_chunks, None)
}

fn inspect_files_counted(
    root: &Path,
    list: &[(String, &str)],
    with_chunks: bool,
    progress: Option<&AtomicU64>,
) -> io::Result<Vec<SourceFile>> {
    let workers = std::thread::available_parallelism()
        .map_or(4, |n| n.get())
        .min(list.len().max(1));
    let next = std::sync::atomic::AtomicUsize::new(0);
    let results: Vec<std::sync::Mutex<Option<io::Result<SourceFile>>>> =
        list.iter().map(|_| std::sync::Mutex::new(None)).collect();
    std::thread::scope(|s| {
        for _ in 0..workers {
            s.spawn(|| {
                loop {
                    let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    let Some((relative, role)) = list.get(i) else {
                        break;
                    };
                    let r = inspect_file_counted(root, relative, role, with_chunks, progress);
                    *results[i].lock().unwrap() = Some(r);
                }
            });
        }
    });
    results
        .into_iter()
        .zip(list)
        .map(|(r, (relative, _))| {
            r.into_inner()
                .unwrap()
                .unwrap_or_else(|| Err(invalid("scan worker stopped")))
                .map_err(|e| invalid(format!("cannot inspect {relative}: {e}; select the collection install root and finish/verify the installation in Steam")))
        })
        .collect()
}

/// Identity excludes machine-specific root paths and timestamps; names and content remain binding.
pub fn content_identity(files: &[SourceFile]) -> String {
    let mut sorted: Vec<_> = files.iter().collect();
    sorted.sort_by(|a, b| a.relative_path.cmp(&b.relative_path));
    let mut hash = Sha256::new();
    hash.update(b"kh2-source-identity-v1\0");
    for file in sorted {
        hash.update((file.relative_path.len() as u64).to_le_bytes());
        hash.update(file.relative_path.as_bytes());
        hash.update(file.size.to_le_bytes());
        hash.update(file.sha256.as_bytes());
    }
    format!("{:x}", hash.finalize())
}

pub fn required_files() -> Vec<(String, &'static str)> {
    let mut files = vec![(KH2_EXECUTABLE.into(), "kh2_executable_candidate")];
    for package in PACKAGES {
        for extension in ["hed", "pkg"] {
            files.push((
                format!("Image/dt/kh2_{package}.{extension}"),
                "kh2_package_candidate",
            ));
        }
    }
    files
}

/// Scan the observed local layout, fail on missing files, and leave unsupported sources quarantined.
pub fn scan(root: &Path) -> io::Result<SourceManifest> {
    scan_with(root, true)
}

/// `scan`; without chunk digests when only whole-file hashes are compared.
pub fn scan_with(root: &Path, with_chunks: bool) -> io::Result<SourceManifest> {
    scan_counted(root, with_chunks, None)
}

/// Total size of the required files, for `scan_with_progress` (missing
/// files count as 0; the scan itself reports them).
pub fn required_bytes(root: &Path) -> u64 {
    required_files()
        .iter()
        .filter_map(|(relative, _)| fs::metadata(root.join(relative)).ok())
        .map(|m| m.len())
        .sum()
}

/// `scan_with`, adding hashed bytes to `progress` as the scan runs (compare
/// with `required_bytes`).
pub fn scan_with_progress(
    root: &Path,
    with_chunks: bool,
    progress: &AtomicU64,
) -> io::Result<SourceManifest> {
    scan_counted(root, with_chunks, Some(progress))
}

/// The scan of one game of the collection (`game_files`): KH2's is `scan`.
pub fn scan_game(
    root: &Path,
    game: &Game,
    with_chunks: bool,
    progress: Option<&AtomicU64>,
) -> io::Result<SourceManifest> {
    if game.id == KH2.id {
        return scan_counted(root, with_chunks, progress);
    }
    let canonical = fs::canonicalize(root)?;
    let files = game_files(&canonical, game);
    if files.len() < 3 {
        return Err(invalid(format!(
            "no {} packages (Image/*/{}_*.hed with its .pkg) in this folder",
            game.name, game.prefix
        )));
    }
    scan_files(root, &files, game.product, with_chunks, progress)
}

/// Total size of `game`'s files (`required_bytes` for any game).
pub fn game_bytes(root: &Path, game: &Game) -> u64 {
    game_files(root, game)
        .iter()
        .filter_map(|(relative, _)| fs::metadata(root.join(relative)).ok())
        .map(|m| m.len())
        .sum()
}

fn scan_counted(
    root: &Path,
    with_chunks: bool,
    progress: Option<&AtomicU64>,
) -> io::Result<SourceManifest> {
    scan_files(root, &required_files(), KH2.product, with_chunks, progress)
}

fn scan_files(
    root: &Path,
    list: &[(String, &str)],
    product: &str,
    with_chunks: bool,
    progress: Option<&AtomicU64>,
) -> io::Result<SourceManifest> {
    let root = fs::canonicalize(root)?;
    if !root.is_dir() {
        return Err(invalid(
            "select the installed game folder, not a file or cache",
        ));
    }
    let files = inspect_files_counted(&root, list, with_chunks, progress)?;
    if let Some(empty) = files.iter().find(|f| f.size == 0) {
        return Err(invalid(format!(
            "empty required candidate file: {}; finish/verify the Steam installation",
            empty.relative_path
        )));
    }
    let acf = root
        .parent()
        .and_then(Path::parent)
        .map(|p| p.join("appmanifest_2552430.acf"));
    let metadata = match acf.filter(|p| p.is_file()) {
        Some(path) => fs::read_to_string(path)?,
        None => String::new(),
    };
    let steam_matches = vdf_value(&metadata, "appid").as_deref() == Some("2552430")
        && vdf_value(&metadata, "installdir").is_some_and(|dir| {
            root.file_name()
                .is_some_and(|name| name == std::ffi::OsStr::new(&dir))
        });
    Ok(SourceManifest {
        schema_version: SCHEMA,
        chunk_identity: chunk_identity(&files),
        canonical_source_path: root,
        product: product.into(),
        observed_app_id: steam_matches
            .then(|| vdf_value(&metadata, "appid"))
            .flatten(),
        observed_build_id: steam_matches
            .then(|| vdf_value(&metadata, "buildid"))
            .flatten(),
        observed_steam_language: steam_matches
            .then(|| vdf_value(&metadata, "language"))
            .flatten(),
        qualification: "quarantined_unqualified".into(),
        edition_confidence:
            "Steam language and package names are clues; edition not independently verified".into(),
        content_identity: content_identity(&files),
        files,
        unknowns: vec![
            "No independently qualified supported-build profile yet".into(),
            "Clean/modded status not established by hashes alone".into(),
            "Shared launcher, language, font, movie and audio dependency coverage incomplete"
                .into(),
            "English/Japanese content and edition equivalence unverified".into(),
        ],
    })
}

// Deliberately bounded: extracts simple manifest scalar clues, not a full VDF parser.
pub fn vdf_value(text: &str, key: &str) -> Option<String> {
    text.lines().find_map(|line| {
        let fields: Vec<_> = line.split('"').collect();
        (fields.len() >= 5 && fields[1] == key).then(|| fields[3].to_owned())
    })
}

/// Resolve an output directory first, to prevent scanner output mutating the source tree.
pub fn safe_output(root: &Path, output: &Path) -> io::Result<PathBuf> {
    let root = fs::canonicalize(root)?;
    let parent = output
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let parent = fs::canonicalize(parent)?;
    if parent.starts_with(&root) {
        return Err(invalid(
            "manifest output must be outside the Steam installation",
        ));
    }
    if parent.ancestors().any(|dir| dir.join(".git").exists()) {
        return Err(invalid(
            "private source records must be outside Git checkouts",
        ));
    }
    let name = output
        .file_name()
        .ok_or_else(|| invalid("output must name a new file"))?;
    let output = parent.join(name);
    if output.exists() {
        return Err(invalid("output already exists; choose a new manifest path"));
    }
    Ok(output)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// KH2's found packages, in any order on disk, sort to the six this
    /// build has always read, in their order.
    #[test]
    fn kh2_found_order_is_the_old_six() {
        let mut stems = vec![
            "kh2_sixth",
            "kh2_third",
            "kh2_first",
            "kh2_fifth",
            "kh2_second",
            "kh2_fourth",
            "bbs_first",
            "Recom",
        ];
        stems.retain(|s| package_key(KH2.prefix, s).is_some());
        stems.sort_by_key(|s| package_key(KH2.prefix, s));
        let old: Vec<String> = required_files()
            .into_iter()
            .map(|(p, _)| p)
            .filter(|p| p.ends_with(".hed"))
            .collect();
        let found: Vec<String> = stems
            .iter()
            .map(|s| format!("Image/dt/{s}.hed"))
            .collect();
        assert_eq!(found, old);
        assert_eq!(package_key(RECOM.prefix, "Recom"), Some((0, String::new())));
        assert_eq!(package_key(BBS.prefix, "kh2_first"), None);
    }
}

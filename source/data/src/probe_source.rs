//! Common source binding for developer probes; it never qualifies gameplay.
use crate::{IndexInventory, MAX_INDEX_BYTES, read_hed};
use sha2::{Digest, Sha256};
use std::{
    fs::{self, File, Metadata},
    io::{Read, Seek, SeekFrom},
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
    time::UNIX_EPOCH,
};
use validation::SourceManifest;

type ProbeResult<T> = Result<T, Box<dyn std::error::Error>>;

const MANIFEST_LIMIT: u64 = 8 * 1024 * 1024;

pub struct ProbeSource {
    root: PathBuf,
    manifest: SourceManifest,
    /// The game of the collection this source is (KH2 unless bound with
    /// `bind_game`), and the files its manifest must list.
    game: &'static validation::Game,
    files: Vec<(String, &'static str)>,
    // Set only by `bind_session`: one admission (full scan, or the session
    // check with per-chunk verification of every read) serves the session.
    session: Option<std::sync::OnceLock<()>>,
    /// Each index as last opened and checked: its bytes (hashed against the
    /// bound manifest) and their parsed records.
    indexes: Mutex<Vec<OpenedIndex>>,
    /// The first index with the enabled mods' new files as records after
    /// its own (`with_added`), for one table of mods (`mod_files`' count).
    added: Mutex<Option<(u64, Option<Arc<IndexInventory>>)>>,
}

struct OpenedIndex {
    relative: String,
    bytes: Vec<u8>,
    inventory: Arc<IndexInventory>,
}

pub struct CheckedIndex {
    pub inventory: Arc<IndexInventory>,
    pub reader: SourceReader,
    package: PathBuf,
    before: Metadata,
}

/// A package reader. With chunk digests (a session on a schema 2 manifest)
/// every byte served comes from a CHUNK_SIZE chunk that was just read and
/// matched against the full-scan record; a mismatch fails the read. A
/// recording reader (`recording`) takes a chunk with no record yet as it
/// is first read and keeps its digest for the next session's check.
pub struct SourceReader {
    file: File,
    len: u64,
    pos: u64,
    expected: Vec<Option<[u8; 32]>>,
    /// Chunks with no record are recorded on their first read (else such a
    /// read fails).
    recording: bool,
    /// A chunk was recorded since the reader opened.
    recorded: bool,
    /// Verified chunks kept for reuse (index, bytes), most recent last.
    cache: Vec<(u64, Arc<Vec<u8>>)>,
}

const CACHED_CHUNKS: usize = 8;

/// Chunks already checked against their recorded digest, shared by every
/// reader in the process, by digest, most recent last. A reader still reads
/// each chunk from its file; when the bytes read equal bytes stored here
/// under the digest it expects, they hash to that digest and need not be
/// hashed again. Loads read the same chunks from many readers (one chunk of
/// the first package 85 times in one area load), and a chunk's SHA-256
/// costs far more than comparing it. The chunks are let go once reads have
/// stopped for a while (`release_idle_chunks`), so play holds none.
static CHECKED: Mutex<Checked> = Mutex::new(Checked {
    chunks: Vec::new(),
    used: None,
});

struct Checked {
    chunks: Vec<([u8; 32], Arc<Vec<u8>>)>,
    /// When a chunk was last looked up or added.
    used: Option<std::time::Instant>,
}

const CHECKED_CHUNKS: usize = 24;

/// How long after the last chunk read the shared chunks are kept.
const CHECKED_IDLE: std::time::Duration = std::time::Duration::from_secs(2);

fn checked_chunk(digest: &[u8; 32]) -> Option<Arc<Vec<u8>>> {
    let mut checked = CHECKED.lock().ok()?;
    checked.used = Some(std::time::Instant::now());
    let i = checked.chunks.iter().position(|(d, _)| d == digest)?;
    let hit = checked.chunks.remove(i);
    let bytes = hit.1.clone();
    checked.chunks.push(hit);
    Some(bytes)
}

fn note_checked(digest: [u8; 32], bytes: &Arc<Vec<u8>>) {
    if let Ok(mut checked) = CHECKED.lock() {
        checked.used = Some(std::time::Instant::now());
        if checked.chunks.iter().any(|(d, _)| *d == digest) {
            return;
        }
        if checked.chunks.len() == CHECKED_CHUNKS {
            checked.chunks.remove(0);
        }
        checked.chunks.push((digest, bytes.clone()));
    }
}

/// Lets the shared checked chunks go once no chunk has been read for
/// `CHECKED_IDLE` (a load has ended). Cheap enough to call every frame.
pub fn release_idle_chunks() {
    if let Ok(mut checked) = CHECKED.lock()
        && !checked.chunks.is_empty()
        && checked.used.is_none_or(|t| t.elapsed() >= CHECKED_IDLE)
    {
        checked.chunks = Vec::new();
    }
}

fn digest_bytes(hex: &str) -> Option<[u8; 32]> {
    let mut out = [0; 32];
    if hex.len() != 64 {
        return None;
    }
    for (i, b) in out.iter_mut().enumerate() {
        *b = u8::from_str_radix(hex.get(2 * i..2 * i + 2)?, 16).ok()?;
    }
    Some(out)
}

impl SourceReader {
    pub(crate) fn new(file: File, len: u64, chunks: &[String]) -> std::io::Result<Self> {
        let expected = chunks
            .iter()
            .map(|h| {
                digest_bytes(h).map(Some).ok_or_else(|| {
                    std::io::Error::new(std::io::ErrorKind::InvalidData, "chunk digest")
                })
            })
            .collect::<std::io::Result<_>>()?;
        Ok(Self {
            file,
            len,
            pos: 0,
            expected,
            recording: false,
            recorded: false,
            cache: Vec::new(),
        })
    }

    /// A reader whose chunks recorded as "" are recorded on their first
    /// read (one entry per CHUNK_SIZE chunk of `len`).
    pub fn recording(file: File, len: u64, chunks: &[String]) -> std::io::Result<Self> {
        let n = len.div_ceil(validation::CHUNK_SIZE) as usize;
        if chunks.len() != n {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                "chunk list length",
            ));
        }
        let expected = chunks
            .iter()
            .map(|h| match h.as_str() {
                "" => Ok(None),
                h => digest_bytes(h).map(Some).ok_or_else(|| {
                    std::io::Error::new(std::io::ErrorKind::InvalidData, "chunk digest")
                }),
            })
            .collect::<std::io::Result<_>>()?;
        Ok(Self {
            file,
            len,
            pos: 0,
            expected,
            recording: true,
            recorded: false,
            cache: Vec::new(),
        })
    }

    /// The chunk digests as now known (hex; "" for none), and whether any
    /// was recorded since the reader opened.
    pub fn chunk_record(&self) -> (Vec<String>, bool) {
        let hex = |d: &[u8; 32]| d.iter().map(|b| format!("{b:02x}")).collect::<String>();
        (
            self.expected
                .iter()
                .map(|d| d.as_ref().map(hex).unwrap_or_default())
                .collect(),
            self.recorded,
        )
    }

    pub fn metadata(&self) -> std::io::Result<Metadata> {
        self.file.metadata()
    }

    /// Chunk `k`, read whole and checked against its recorded digest.
    fn chunk(&mut self, k: u64) -> std::io::Result<usize> {
        if let Some(i) = self.cache.iter().position(|(c, _)| *c == k) {
            let hit = self.cache.remove(i);
            self.cache.push(hit);
            return Ok(self.cache.len() - 1);
        }
        let start = k * validation::CHUNK_SIZE;
        let size = (self.len - start).min(validation::CHUNK_SIZE) as usize;
        let mut bytes = vec![0; size];
        self.file.seek(SeekFrom::Start(start))?;
        self.file.read_exact(&mut bytes)?;
        if let Some(Some(digest)) = self.expected.get(k as usize)
            && let Some(known) = checked_chunk(digest)
            && *known == bytes
        {
            return Ok(self.keep(k, known));
        }
        let digest: [u8; 32] = Sha256::digest(&bytes).into();
        match self.expected.get_mut(k as usize) {
            Some(Some(d)) if *d == digest => {}
            Some(slot @ None) if self.recording => {
                *slot = Some(digest);
                self.recorded = true;
            }
            _ => {
                return Err(std::io::Error::new(
                    std::io::ErrorKind::InvalidData,
                    "package bytes differ from the full-scan record; source rejected",
                ));
            }
        }
        let bytes = Arc::new(bytes);
        note_checked(digest, &bytes);
        Ok(self.keep(k, bytes))
    }

    /// Keeps verified chunk `k`; returns its place in the cache.
    fn keep(&mut self, k: u64, bytes: Arc<Vec<u8>>) -> usize {
        if self.cache.len() == CACHED_CHUNKS {
            self.cache.remove(0);
        }
        self.cache.push((k, bytes));
        self.cache.len() - 1
    }
}

impl Read for SourceReader {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        if self.expected.is_empty() {
            // Schema 1 (research probes): admitted by a full rescan.
            self.file.seek(SeekFrom::Start(self.pos))?;
            let n = self.file.read(buf)?;
            self.pos += n as u64;
            return Ok(n);
        }
        if self.pos >= self.len || buf.is_empty() {
            return Ok(0);
        }
        let k = self.pos / validation::CHUNK_SIZE;
        let at = (self.pos % validation::CHUNK_SIZE) as usize;
        let i = self.chunk(k)?;
        let data = &self.cache[i].1[at..];
        let n = data.len().min(buf.len());
        buf[..n].copy_from_slice(&data[..n]);
        self.pos += n as u64;
        Ok(n)
    }
}

impl Seek for SourceReader {
    fn seek(&mut self, to: SeekFrom) -> std::io::Result<u64> {
        let next = match to {
            SeekFrom::Start(p) => Some(p),
            SeekFrom::End(d) => self.len.checked_add_signed(d),
            SeekFrom::Current(d) => self.pos.checked_add_signed(d),
        };
        self.pos = next.ok_or_else(|| {
            std::io::Error::new(std::io::ErrorKind::InvalidInput, "seek before start")
        })?;
        Ok(self.pos)
    }
}

/// The folder and manifest of the session bound last.
static LAST_BOUND: Mutex<Option<(PathBuf, PathBuf)>> = Mutex::new(None);
/// The packages opened for `read_installed`, and the folder and manifest
/// they were opened from.
type InstalledLibrary = ((PathBuf, PathBuf), crate::path_lookup::Library);
static INSTALLED: Mutex<Option<InstalledLibrary>> = Mutex::new(None);

/// The installed file at `path` (the game's own bytes, whatever mods are
/// on), from the source this process bound last, bound and admitted again
/// for this reader. For a mod that puts one game file in another's place.
pub(crate) fn read_installed(path: &str, limit: u32) -> std::io::Result<Vec<u8>> {
    let other = |e: Box<dyn std::error::Error>| std::io::Error::other(e.to_string());
    let key = LAST_BOUND
        .lock()
        .ok()
        .and_then(|b| b.clone())
        .ok_or_else(|| std::io::Error::other("no game source is bound yet"))?;
    let mut installed = INSTALLED
        .lock()
        .map_err(|_| std::io::Error::other("the installed-file reader is unavailable"))?;
    if installed.as_ref().is_none_or(|(k, _)| *k != key) {
        let source = ProbeSource::bind_session(&key.0, &key.1).map_err(other)?;
        source.verify_session().map_err(other)?;
        let library = crate::path_lookup::Library::open(&source).map_err(other)?;
        *installed = Some((key, library));
    }
    let (_, library) = installed.as_mut().expect("set above");
    // One of the game's own HD pictures, as mod tools name them:
    // `remastered/<the file's path>/<the picture's name>`.
    if let Some(rest) = path.strip_prefix("remastered/") {
        let parts: Vec<&str> = rest.split('/').collect();
        let picture = crate::mod_files::as_installed(|| {
            (1..parts.len()).rev().find_map(|n| {
                library
                    .read_replacement_named(&parts[..n].join("/"), &parts[n..].join("/"))
                    .transpose()
            })
        });
        return match picture {
            Some(Ok(bytes)) if bytes.len() as u64 <= u64::from(limit) => Ok(bytes),
            Some(Ok(_)) => Err(std::io::Error::other("the picture is over its size limit")),
            Some(Err(e)) => Err(other(e)),
            None => Err(std::io::Error::new(
                std::io::ErrorKind::NotFound,
                format!("{path} is not in the installed packages"),
            )),
        };
    }
    crate::mod_files::as_installed(|| library.read_limited(path, limit)).map_err(other)
}

impl ProbeSource {
    pub fn bind(root: &Path, manifest_path: &Path) -> ProbeResult<Self> {
        Self::bind_game(root, manifest_path, &validation::KH2)
    }

    /// `bind` for any game of the collection: its manifest (made by
    /// `validation::scan_game`) must list exactly the game's files found
    /// in the folder now (`validation::game_files`; KH2's fixed set).
    pub fn bind_game(
        root: &Path,
        manifest_path: &Path,
        game: &'static validation::Game,
    ) -> ProbeResult<Self> {
        let root = fs::canonicalize(root)?;
        let mut bytes = Vec::new();
        // Schema 2 lists ~16k chunk digests for the whole collection.
        File::open(manifest_path)?
            .take(MANIFEST_LIMIT + 1)
            .read_to_end(&mut bytes)?;
        if bytes.len() as u64 > MANIFEST_LIMIT {
            return Err("source manifest exceeds inspection limit".into());
        }
        let manifest: SourceManifest = serde_json::from_slice(&bytes)?;
        let required = validation::game_files(&root, game);
        let chunks_ok = manifest.schema_version == 1
            || (manifest.schema_version == validation::SCHEMA
                && validation::chunk_identity(&manifest.files) == manifest.chunk_identity
                && manifest
                    .files
                    .iter()
                    .all(|f| f.chunks.len() as u64 == f.size.div_ceil(validation::CHUNK_SIZE)));
        if !chunks_ok
            || manifest.canonical_source_path != root
            || manifest.qualification != "quarantined_unqualified"
            || validation::content_identity(&manifest.files) != manifest.content_identity
            || manifest.files.len() != required.len()
            || required.iter().any(|(path, _)| {
                manifest
                    .files
                    .iter()
                    .filter(|f| f.relative_path == *path)
                    .count()
                    != 1
            })
        {
            return Err(
                "source manifest identity/path/schema/candidate layout is inconsistent".into(),
            );
        }
        Ok(Self {
            root,
            manifest,
            game,
            files: required,
            session: None,
            indexes: Mutex::new(Vec::new()),
            added: Mutex::new(None),
        })
    }

    /// Binds one interactive session. The first `verify_full_source` still
    /// rehashes every candidate file; later admissions in the same process
    /// reuse that result, and per-index metadata checks still run.
    pub fn bind_session(root: &Path, manifest_path: &Path) -> ProbeResult<Self> {
        let mut source = Self::bind(root, manifest_path)?;
        source.session = Some(std::sync::OnceLock::new());
        source.note_bound(root, manifest_path);
        Ok(source)
    }

    /// `bind_session` for any game of the collection (`bind_game`). Only a
    /// KH2 source is where `read_installed` reads from.
    pub fn bind_game_session(
        root: &Path,
        manifest_path: &Path,
        game: &'static validation::Game,
    ) -> ProbeResult<Self> {
        let mut source = Self::bind_game(root, manifest_path, game)?;
        source.session = Some(std::sync::OnceLock::new());
        if game.id == validation::KH2.id {
            source.note_bound(root, manifest_path);
        }
        Ok(source)
    }

    /// The game of the collection this source is.
    pub fn game(&self) -> &'static validation::Game {
        self.game
    }

    /// The source's indexes (`.hed`), in the order the game reads them.
    pub fn indexes(&self) -> Vec<String> {
        self.files
            .iter()
            .filter(|(path, _)| path.ends_with(".hed"))
            .map(|(path, _)| path.clone())
            .collect()
    }

    fn note_bound(&self, root: &Path, manifest_path: &Path) {
        // Where `read_installed` reads from, should a mod ask for one of
        // the game's own files.
        if let Ok(mut bound) = LAST_BOUND.lock() {
            let key = (root.to_path_buf(), manifest_path.to_path_buf());
            if bound.as_ref() != Some(&key) {
                *bound = Some(key);
            }
        }
    }

    pub fn content_identity(&self) -> &str {
        &self.manifest.content_identity
    }

    /// Rehash the selected candidate, retaining quarantine. Research viewers
    /// must call this at startup; matching cached metadata is insufficient.
    pub fn verify_full_source(&self) -> ProbeResult<()> {
        if self.session.as_ref().is_some_and(|s| s.get().is_some()) {
            return Ok(());
        }
        let fresh = validation::scan_game(&self.root, self.game, false, None)?;
        if fresh.content_identity != self.manifest.content_identity
            || fresh.files.iter().any(|observed| {
                self.manifest
                    .files
                    .iter()
                    .find(|expected| expected.relative_path == observed.relative_path)
                    .is_none_or(|expected| {
                        observed.sha256 != expected.sha256
                            || observed.size != expected.size
                            || observed.modified_unix_nanos != expected.modified_unix_nanos
                    })
            })
        {
            return Err(
                "selected source differs from the bound manifest; full scan rejected".into(),
            );
        }
        if let Some(session) = &self.session {
            let _ = session.set(());
        }
        Ok(())
    }

    /// Admission of a play session on a schema 2 manifest: the executable
    /// and every index are rehashed whole, every package's size and time
    /// must match, and each package byte the session reads is verified by
    /// its chunk (`SourceReader`) against the full-scan record. A schema 1
    /// manifest falls back to the full rescan.
    pub fn verify_session(&self) -> ProbeResult<()> {
        if self.session.as_ref().is_some_and(|s| s.get().is_some()) {
            return Ok(());
        }
        if self.manifest.schema_version < validation::SCHEMA {
            return self.verify_full_source();
        }
        let whole: Vec<(String, &str)> = self
            .files
            .iter()
            .filter(|(p, _)| !p.ends_with(".pkg"))
            .cloned()
            .collect();
        let fresh = validation::inspect_files(&self.root, &whole, false)?;
        for observed in &fresh {
            let expected = self.expected(&observed.relative_path)?;
            if observed.sha256 != expected.sha256
                || observed.size != expected.size
                || observed.modified_unix_nanos != expected.modified_unix_nanos
            {
                return Err(format!(
                    "{} differs from the bound manifest; source rejected",
                    observed.relative_path
                )
                .into());
            }
        }
        for (relative, _) in &self.files {
            if !relative.ends_with(".pkg") {
                continue;
            }
            let expected = self.expected(relative)?;
            let meta = fs::metadata(self.root.join(relative))?;
            if meta.len() != expected.size
                || meta.modified()?.duration_since(UNIX_EPOCH)?.as_nanos()
                    != expected.modified_unix_nanos
            {
                return Err(format!(
                    "{relative} size/time differs from the bound manifest; rescan fully"
                )
                .into());
            }
        }
        if let Some(session) = &self.session {
            let _ = session.set(());
        }
        Ok(())
    }

    fn expected(&self, relative: &str) -> ProbeResult<&validation::SourceFile> {
        self.manifest
            .files
            .iter()
            .find(|f| f.relative_path == relative)
            .ok_or_else(|| format!("{relative} absent from the bound manifest").into())
    }

    pub fn output_path(&self, path: &Path) -> std::io::Result<PathBuf> {
        validation::safe_output(&self.root, path)
    }

    /// `relative` opened and checked, as `open_index_installed`; the first
    /// index also lists the files the enabled mods add to the game, after
    /// its own records, so a new file is found and read by index, ordinal
    /// and name like any other (`mod_files::is_added` tells the readers to
    /// take it from the mod).
    pub fn open_index(&self, relative: &str) -> ProbeResult<CheckedIndex> {
        let mut checked = self.open_index_installed(relative)?;
        if relative == crate::path_lookup::INDEXES[0]
            && let Some(inventory) = self.with_added(&checked.inventory)
        {
            checked.inventory = inventory;
        }
        Ok(checked)
    }

    /// `base` (the first index's records) with a record for each file the
    /// enabled mods bring that no package has; None when there is none.
    /// Each new record sits on the first record's bytes in the package:
    /// they are never read for it.
    fn with_added(&self, base: &Arc<IndexInventory>) -> Option<Arc<IndexInventory>> {
        let (generation, hashes) = crate::mod_files::provided()?;
        if let Ok(kept) = self.added.lock()
            && let Some((of, inventory)) = kept.as_ref()
            && *of == generation
        {
            return inventory.clone();
        }
        let mut installed = Vec::new();
        for index in crate::path_lookup::INDEXES {
            installed.push(self.open_index_installed(index).ok()?.inventory);
        }
        let added: Vec<[u8; 16]> = hashes
            .into_iter()
            .filter(|hash| installed.iter().all(|i| i.first_ordinal(hash).is_none()))
            .collect();
        let inventory = base
            .entries
            .first()
            .filter(|_| !added.is_empty())
            .map(|host| {
                let mut entries = base.entries.clone();
                entries.extend(added.iter().map(|&name_hash| crate::HedEntry {
                    name_hash,
                    ..host.clone()
                }));
                Arc::new(IndexInventory {
                    record_count: base.record_count,
                    duplicate_name_hashes: base.duplicate_name_hashes,
                    unaligned_offsets: base.unaligned_offsets,
                    overlapping_ranges: base.overlapping_ranges,
                    name_resolution: base.name_resolution.clone(),
                    entries,
                    first_ordinals: Default::default(),
                })
            });
        crate::mod_files::set_added(generation, added.into_iter().collect());
        if let Ok(mut kept) = self.added.lock() {
            *kept = Some((generation, inventory.clone()));
        }
        inventory
    }

    /// `relative` opened and checked against the bound manifest: the
    /// installed index's own records.
    pub fn open_index_installed(&self, relative: &str) -> ProbeResult<CheckedIndex> {
        if self.session.as_ref().is_some_and(|s| s.get().is_none()) {
            return Err("session source not admitted yet (verify_session)".into());
        }
        if !self
            .files
            .iter()
            .any(|(name, _)| name == relative && name.ends_with(".hed"))
        {
            return Err("index is outside the inspected candidate set".into());
        }
        let expected = self
            .manifest
            .files
            .iter()
            .find(|f| f.relative_path == relative)
            .ok_or("missing bound index")?;
        let hed = fs::canonicalize(self.root.join(relative))?;
        if !hed.starts_with(&self.root) {
            return Err("index escapes source".into());
        }
        if expected.size > MAX_INDEX_BYTES as u64
            || fs::metadata(&hed)?.len() > MAX_INDEX_BYTES as u64
        {
            return Err("index exceeds inspection limit before hashing".into());
        }
        // One read per open, and the bytes checked are the bytes parsed.
        // Bytes equal to an earlier open's (hashed against the manifest
        // then) reuse its records; other bytes are hashed and parsed.
        let read = validation::read_file_whole(&self.root, relative, MAX_INDEX_BYTES as u64)?;
        if read.size != expected.size || read.modified_unix_nanos != expected.modified_unix_nanos {
            return Err("index differs from bound source manifest".into());
        }
        let known = self.indexes.lock().ok().and_then(|indexes| {
            indexes
                .iter()
                .find(|o| o.relative == relative && o.bytes == read.bytes)
                .map(|o| o.inventory.clone())
        });
        if known.is_none() && format!("{:x}", Sha256::digest(&read.bytes)) != expected.sha256 {
            return Err("index differs from bound source manifest".into());
        }
        let package_relative = relative
            .strip_suffix(".hed")
            .ok_or("index extension")?
            .to_owned()
            + ".pkg";
        // Pair by the manifest's logical path even when the HED is an in-root link.
        let package = fs::canonicalize(self.root.join(&package_relative))?;
        if !package.starts_with(&self.root) {
            return Err("package escapes source".into());
        }
        let expected = self
            .manifest
            .files
            .iter()
            .find(|f| f.relative_path == package_relative)
            .ok_or("missing bound package")?;
        let file = File::open(&package)?;
        let before = file.metadata()?;
        let reader = SourceReader::new(file, expected.size, &expected.chunks)?;
        if !before.is_file()
            || before.len() != expected.size
            || before.modified()?.duration_since(UNIX_EPOCH)?.as_nanos()
                != expected.modified_unix_nanos
        {
            return Err("package metadata differs from source manifest; rescan fully".into());
        }
        let inventory = match known {
            Some(inventory) => inventory,
            None => {
                let inventory = Arc::new(read_hed(&read.bytes, before.len())?);
                if let Ok(mut indexes) = self.indexes.lock() {
                    indexes.retain(|o| o.relative != relative);
                    indexes.push(OpenedIndex {
                        relative: relative.to_owned(),
                        bytes: read.bytes,
                        inventory: inventory.clone(),
                    });
                }
                inventory
            }
        };
        Ok(CheckedIndex {
            inventory,
            reader,
            package,
            before,
        })
    }
}

/// The largest executable read whole (the installed one is about 8.3 MiB).
const MAX_EXECUTABLE_BYTES: u64 = 64 << 20;

impl ProbeSource {
    /// The bound executable's bytes, hashed against the manifest.
    pub fn read_executable(&self) -> ProbeResult<Vec<u8>> {
        if self.session.as_ref().is_some_and(|s| s.get().is_none()) {
            return Err("session source not admitted yet (verify_session)".into());
        }
        let relative = self.game.executable;
        let expected = self
            .manifest
            .files
            .iter()
            .find(|f| f.relative_path == relative)
            .ok_or("missing bound executable")?;
        let read = validation::read_file_whole(&self.root, relative, MAX_EXECUTABLE_BYTES)?;
        if read.size != expected.size
            || format!("{:x}", Sha256::digest(&read.bytes)) != expected.sha256
        {
            return Err("executable differs from bound source manifest".into());
        }
        Ok(read.bytes)
    }

    /// A pre-rendered movie of the bound installation,
    /// `STEAM/juefigs/KH2ReSource/zmovie/<language>/<name>.mp4` (the path
    /// event op 0x44 builds, FUN_1402db1c0). The movies are outside the
    /// manifest's files: the caller checks each one's header deciphers to
    /// an MP4 (`movie_cipher`) and only reads it.
    pub fn movie_path(&self, language: &str, name: &str) -> ProbeResult<PathBuf> {
        let plain = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_alphanumeric());
        if !plain(language) || !plain(name) {
            return Err("movie name outside the installed naming".into());
        }
        let path = self
            .root
            .join("STEAM/juefigs/KH2ReSource/zmovie")
            .join(language)
            .join(format!("{name}.mp4"));
        let resolved = fs::canonicalize(&path)?;
        if !resolved.starts_with(&self.root) || !fs::metadata(&resolved)?.is_file() {
            return Err("movie escapes the selected installation".into());
        }
        Ok(resolved)
    }
}

impl CheckedIndex {
    pub fn verify_unchanged(&self) -> ProbeResult<()> {
        for after in [self.reader.metadata()?, fs::metadata(&self.package)?] {
            if after.len() != self.before.len() || after.modified()? != self.before.modified()? {
                return Err("package changed during source inspection".into());
            }
        }
        Ok(())
    }
}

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
    // Set only by `bind_session`: one admission (full scan, or the session
    // check with per-chunk verification of every read) serves the session.
    session: Option<std::sync::OnceLock<()>>,
    /// Each index as last opened and checked: its bytes (hashed against the
    /// bound manifest) and their parsed records.
    indexes: Mutex<Vec<OpenedIndex>>,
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

impl ProbeSource {
    pub fn bind(root: &Path, manifest_path: &Path) -> ProbeResult<Self> {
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
        let required = validation::required_files();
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
            session: None,
            indexes: Mutex::new(Vec::new()),
        })
    }

    /// Binds one interactive session. The first `verify_full_source` still
    /// rehashes every candidate file; later admissions in the same process
    /// reuse that result, and per-index metadata checks still run.
    pub fn bind_session(root: &Path, manifest_path: &Path) -> ProbeResult<Self> {
        let mut source = Self::bind(root, manifest_path)?;
        source.session = Some(std::sync::OnceLock::new());
        Ok(source)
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
        let fresh = validation::scan_with(&self.root, false)?;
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
        let whole: Vec<(String, &str)> = validation::required_files()
            .into_iter()
            .filter(|(p, _)| !p.ends_with(".pkg"))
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
        for (relative, _) in validation::required_files() {
            if !relative.ends_with(".pkg") {
                continue;
            }
            let expected = self.expected(&relative)?;
            let meta = fs::metadata(self.root.join(&relative))?;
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

    pub fn open_index(&self, relative: &str) -> ProbeResult<CheckedIndex> {
        if self.session.as_ref().is_some_and(|s| s.get().is_none()) {
            return Err("session source not admitted yet (verify_session)".into());
        }
        if !validation::required_files()
            .iter()
            .any(|(name, _)| name == relative && name.ends_with(".hed"))
        {
            return Err("index is outside the inspected KH2 candidate set".into());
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
        let relative = validation::KH2_EXECUTABLE;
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_recording_reader_records_chunks_once_and_the_next_one_checks_them() {
        let dir = std::env::temp_dir().join(format!("kh2-record-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("pkg");
        let len = validation::CHUNK_SIZE * 2 + 17;
        let bytes: Vec<u8> = (0..len).map(|i| (i * 7 % 251) as u8).collect();
        fs::write(&path, &bytes).unwrap();
        let none = vec![String::new(); 3];
        let mut r = SourceReader::recording(File::open(&path).unwrap(), len, &none).unwrap();
        // 20 bytes of chunk 1 and 10 of chunk 2 (17 long).
        let mut got = vec![0; 30];
        r.seek(SeekFrom::Start(validation::CHUNK_SIZE * 2 - 20))
            .unwrap();
        r.read_exact(&mut got).unwrap();
        assert_eq!(
            got,
            bytes[(validation::CHUNK_SIZE * 2 - 20) as usize..][..30]
        );
        let (record, recorded) = r.chunk_record();
        assert!(recorded);
        assert_eq!(record[0], "");
        assert_eq!(record[1].len(), 64);
        assert_eq!(record[2].len(), 64);
        // The next session checks what was recorded; an unrecorded chunk
        // is recorded then, a changed one fails.
        let mut r = SourceReader::recording(File::open(&path).unwrap(), len, &record).unwrap();
        r.seek(SeekFrom::Start(validation::CHUNK_SIZE * 2)).unwrap();
        r.read_exact(&mut got[..17]).unwrap();
        assert!(!r.chunk_record().1);
        let mut changed = bytes.clone();
        changed[(validation::CHUNK_SIZE * 2 + 3) as usize] ^= 1;
        fs::write(&path, &changed).unwrap();
        let mut r = SourceReader::recording(File::open(&path).unwrap(), len, &record).unwrap();
        r.seek(SeekFrom::Start(validation::CHUNK_SIZE * 2)).unwrap();
        assert!(r.read_exact(&mut got[..17]).is_err());
        // A strict reader never records.
        let mut r = SourceReader::new(File::open(&path).unwrap(), len, &[]).unwrap();
        r.read_exact(&mut got[..4]).unwrap();
        assert!(SourceReader::new(File::open(&path).unwrap(), len, &none).is_err());
        fs::remove_dir_all(&dir).unwrap();
    }
    use std::{
        sync::atomic::{AtomicU64, Ordering},
        time::SystemTime,
    };

    static NEXT_FIXTURE: AtomicU64 = AtomicU64::new(0);

    struct Fixture {
        base: PathBuf,
        root: PathBuf,
        manifest: PathBuf,
    }
    impl Fixture {
        fn new() -> Self {
            Self::with_stamp(
                SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .unwrap()
                    .as_nanos(),
            )
        }

        fn with_stamp(stamp: u128) -> Self {
            let base = std::env::temp_dir().join(format!(
                "kh2-probe-{}-{}-{}",
                std::process::id(),
                stamp,
                NEXT_FIXTURE.fetch_add(1, Ordering::Relaxed),
            ));
            let root = base.join("source");
            fs::create_dir_all(root.join("Image/dt")).unwrap();
            for (relative, _) in validation::required_files() {
                let data = if relative.ends_with(".hed") {
                    let mut record = vec![0; 24];
                    record.extend(16i32.to_le_bytes());
                    record.extend(0i32.to_le_bytes());
                    record
                } else {
                    vec![0; 16]
                };
                fs::write(root.join(relative), data).unwrap();
            }
            let manifest = base.join("manifest.json");
            fs::write(
                &manifest,
                serde_json::to_vec(&validation::scan(&root).unwrap()).unwrap(),
            )
            .unwrap();
            Self {
                base,
                root,
                manifest,
            }
        }
    }
    impl Drop for Fixture {
        fn drop(&mut self) {
            fs::remove_dir_all(&self.base).unwrap();
        }
    }

    #[test]
    fn fixtures_remain_isolated_when_clock_values_repeat() {
        let first = Fixture::with_stamp(42);
        let second = Fixture::with_stamp(42);
        assert_ne!(first.base, second.base);
        drop(first);
        ProbeSource::bind(&second.root, &second.manifest)
            .unwrap()
            .verify_full_source()
            .unwrap();
    }

    #[test]
    fn binding_rejects_changed_indexes_packages_and_unlisted_inputs() {
        let fixture = Fixture::new();
        let source = ProbeSource::bind(&fixture.root, &fixture.manifest).unwrap();
        let checked = source.open_index("Image/dt/kh2_first.hed").unwrap();
        assert_eq!(checked.inventory.record_count, 1);
        checked.verify_unchanged().unwrap();
        assert!(source.open_index("../outside.hed").is_err());
        fs::write(fixture.root.join("Image/dt/kh2_first.pkg"), [0; 17]).unwrap();
        assert!(checked.verify_unchanged().is_err());
        assert!(source.open_index("Image/dt/kh2_first.hed").is_err());
        let hed = fixture.root.join("Image/dt/kh2_second.hed");
        let mut bytes = fs::read(&hed).unwrap();
        bytes[0] = 1;
        fs::write(hed, bytes).unwrap();
        assert!(source.open_index("Image/dt/kh2_second.hed").is_err());
        File::create(fixture.root.join("Image/dt/kh2_third.hed"))
            .unwrap()
            .set_len(MAX_INDEX_BYTES as u64 + 1)
            .unwrap();
        assert!(
            source
                .open_index("Image/dt/kh2_third.hed")
                .err()
                .unwrap()
                .to_string()
                .contains("before hashing")
        );
    }

    #[test]
    fn binding_rejects_incomplete_recomputed_manifest_and_wrong_root() {
        let fixture = Fixture::new();
        assert!(ProbeSource::bind(&fixture.base, &fixture.manifest).is_err());
        let mut manifest: SourceManifest =
            serde_json::from_slice(&fs::read(&fixture.manifest).unwrap()).unwrap();
        manifest.files.pop();
        manifest.content_identity = validation::content_identity(&manifest.files);
        fs::write(&fixture.manifest, serde_json::to_vec(&manifest).unwrap()).unwrap();
        assert!(ProbeSource::bind(&fixture.root, &fixture.manifest).is_err());
    }

    #[test]
    fn sessions_verify_each_package_byte_read_against_its_chunk() {
        let fixture = Fixture::new();
        let source = ProbeSource::bind_session(&fixture.root, &fixture.manifest).unwrap();
        // Nothing opens before the session check.
        assert!(source.open_index("Image/dt/kh2_first.hed").is_err());
        source.verify_session().unwrap();
        let mut checked = source.open_index("Image/dt/kh2_first.hed").unwrap();
        let mut bytes = Vec::new();
        checked.reader.read_to_end(&mut bytes).unwrap();
        assert_eq!(bytes, vec![0; 16]);
        // Same size and time, different bytes: the read fails.
        let pkg = fixture.root.join("Image/dt/kh2_first.pkg");
        let time = fs::metadata(&pkg).unwrap().modified().unwrap();
        fs::write(&pkg, [7; 16]).unwrap();
        File::options()
            .write(true)
            .open(&pkg)
            .unwrap()
            .set_modified(time)
            .unwrap();
        let mut checked = source.open_index("Image/dt/kh2_first.hed").unwrap();
        checked.reader.seek(SeekFrom::Start(4)).unwrap();
        let mut one = [0; 1];
        assert!(checked.reader.read(&mut one).is_err());
        // A changed executable fails a fresh session.
        let source = ProbeSource::bind_session(&fixture.root, &fixture.manifest).unwrap();
        fs::write(fixture.root.join(validation::KH2_EXECUTABLE), [1; 16]).unwrap();
        assert!(source.verify_session().is_err());
    }

    #[test]
    fn full_validation_checks_the_executable_as_bytes_without_loading_it() {
        let fixture = Fixture::new();
        let source = ProbeSource::bind(&fixture.root, &fixture.manifest).unwrap();
        source.verify_full_source().unwrap();
        fs::write(fixture.root.join(validation::KH2_EXECUTABLE), [1; 16]).unwrap();
        assert!(source.verify_full_source().is_err());
    }

    #[test]
    fn model_inspection_rejects_stale_unselected_executable_before_decoding() {
        let fixture = Fixture::new();
        let mut plain_empty_header = [0u8; 16];
        plain_empty_header[8..12].copy_from_slice(&(-2i32).to_le_bytes());
        fs::write(
            fixture.root.join("Image/dt/kh2_first.pkg"),
            plain_empty_header,
        )
        .unwrap();
        fs::write(
            &fixture.manifest,
            serde_json::to_vec(&validation::scan(&fixture.root).unwrap()).unwrap(),
        )
        .unwrap();
        let source = ProbeSource::bind(&fixture.root, &fixture.manifest).unwrap();
        let path = fixture.base.join("selection.json");
        let mut selection = serde_json::json!({"schema_version":1,
            "source_content_identity":source.content_identity(),"inspect_model_geometry":true,
            "model_pose_profiles":["openkh_legacy_bind_fma_v1"],
            "selections":[{"index":"Image/dt/kh2_first.hed","ordinal":0,"name_hash":vec![0u8;16]}]});
        fs::write(&path, serde_json::to_vec(&selection).unwrap()).unwrap();
        let decoding_error = crate::model_inspection::read_selected_models(&source, &path)
            .err()
            .unwrap()
            .to_string();
        assert!(decoding_error.contains("invalid BAR"), "{decoding_error}");
        fs::write(fixture.root.join(validation::KH2_EXECUTABLE), [1; 16]).unwrap();
        assert!(
            crate::model_inspection::read_selected_models(&source, &path)
                .err()
                .unwrap()
                .to_string()
                .contains("full scan rejected")
        );
        selection["model_pose_profiles"] = serde_json::json!([]);
        fs::write(&path, serde_json::to_vec(&selection).unwrap()).unwrap();
        assert!(
            crate::model_inspection::read_selected_models(&source, &path)
                .err()
                .unwrap()
                .to_string()
                .contains("explicit profiles invalid")
        );
    }

    /// Writes `bytes` to `path` and gives it back its old modification time.
    fn write_keeping_time(path: &Path, bytes: &[u8]) {
        let time = fs::metadata(path).unwrap().modified().unwrap();
        fs::write(path, bytes).unwrap();
        File::options()
            .write(true)
            .open(path)
            .unwrap()
            .set_modified(time)
            .unwrap();
    }

    #[test]
    fn an_index_opened_again_reuses_its_records_only_while_its_bytes_match() {
        let fixture = Fixture::new();
        let source = ProbeSource::bind_session(&fixture.root, &fixture.manifest).unwrap();
        source.verify_session().unwrap();
        let first = source.open_index("Image/dt/kh2_first.hed").unwrap();
        let again = source.open_index("Image/dt/kh2_first.hed").unwrap();
        assert!(Arc::ptr_eq(&first.inventory, &again.inventory));
        // Same size and time, different bytes: the open fails, as it did
        // when every open hashed the index.
        let hed = fixture.root.join("Image/dt/kh2_first.hed");
        let original = fs::read(&hed).unwrap();
        let mut changed = original.clone();
        changed[0] ^= 1;
        write_keeping_time(&hed, &changed);
        assert!(source.open_index("Image/dt/kh2_first.hed").is_err());
        // The original bytes open again, with the same records.
        write_keeping_time(&hed, &original);
        let back = source.open_index("Image/dt/kh2_first.hed").unwrap();
        assert!(Arc::ptr_eq(&first.inventory, &back.inventory));
        assert_eq!(back.inventory.record_count, 1);
    }

    #[test]
    fn readers_share_a_checked_chunk_and_still_check_what_they_read() {
        let dir = std::env::temp_dir().join(format!("kh2-shared-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("pkg");
        // Bytes no other test writes, so the digest is this test's own.
        let len = validation::CHUNK_SIZE + 5;
        let bytes: Vec<u8> = (0..len).map(|i| (i * 13 % 241) as u8 ^ 0x5a).collect();
        fs::write(&path, &bytes).unwrap();
        let digests: Vec<String> = bytes
            .chunks(validation::CHUNK_SIZE as usize)
            .map(|c| format!("{:x}", Sha256::digest(c)))
            .collect();
        let mut a = SourceReader::new(File::open(&path).unwrap(), len, &digests).unwrap();
        let mut got = vec![0; 8];
        a.read_exact(&mut got).unwrap();
        let mut b = SourceReader::new(File::open(&path).unwrap(), len, &digests).unwrap();
        b.read_exact(&mut got).unwrap();
        assert_eq!(got, bytes[..8]);
        // The second reader read its chunk and found it equal to the one
        // the first had hashed: both hold the same bytes.
        assert!(Arc::ptr_eq(&a.cache[0].1, &b.cache[0].1));
        // A changed file (same size and time) fails a new reader.
        let mut changed = bytes.clone();
        changed[100] ^= 1;
        write_keeping_time(&path, &changed);
        let mut c = SourceReader::new(File::open(&path).unwrap(), len, &digests).unwrap();
        assert!(c.read_exact(&mut got).is_err());
        fs::remove_dir_all(&dir).unwrap();
    }
}

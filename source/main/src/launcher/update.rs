//! The launcher's updater. As the game starts it asks GitHub for the
//! repository's latest release, and offers one newer than this build. Only
//! the player's yes downloads anything: the release's executable is written
//! beside this one, checked against the release's `.sha256` file, and put in
//! this one's place; then the game starts again.
//!
//! The running executable cannot be overwritten, but Windows lets it be
//! renamed: it becomes `<name>.old`, which the next start deletes. Nothing
//! else is touched: not the game folder, the saves or the settings.
//!
//! Windows only, as the releases are. A build run from its checkout never
//! asks. How to publish a release: docs/release/publishing.md.
use super::install::{CONFIG_LIMIT, read_limited};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

pub const AVAILABLE: bool = cfg!(windows);

const LATEST: &str = "https://api.github.com/repos/BurBaGlurbus/KH2-Re-Written/releases/latest";
/// Where the release's files must be; any other address is refused.
const DOWNLOADS: &str = "https://github.com/BurBaGlurbus/KH2-Re-Written/releases/download/";
/// The release's executable (GitHub writes the space of `KH2RW Launcher.exe`
/// as a dot), and its hash beside it with `.sha256` added.
const ASSET: &str = "KH2RW.Launcher.exe";
/// The last answer, in the launcher's data folder.
const CACHE: &str = "update-check.json";
/// GitHub is asked at most this often (it allows an address 60 an hour).
const CACHE_SECONDS: u64 = 60 * 60;
/// The longest the start of the game waits for GitHub's answer. A later one
/// is kept for the next start.
const PATIENCE: Duration = Duration::from_millis(1500);
/// Far above any release so far (about 100 MB).
const SIZE_LIMIT: u64 = 1 << 30;

/// A release's version, executable and hash file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Release {
    pub tag: String,
    exe: String,
    sha256: String,
    pub size: u64,
}

impl Release {
    /// The version as people write it (`1.2`).
    pub fn version(&self) -> &str {
        self.tag.trim_start_matches('v')
    }

    fn newer_than(&self, own: &str) -> bool {
        matches!((parse(&self.tag), parse(own)), (Some(a), Some(b)) if a > b)
    }
}

/// `v1.2` or `1.2.0`; a missing part is 0. Anything else (`v1.2-beta`) is no
/// version and never offered.
fn parse(tag: &str) -> Option<[u32; 3]> {
    let mut version = [0; 3];
    for (i, part) in tag.strip_prefix('v').unwrap_or(tag).split('.').enumerate() {
        *version.get_mut(i)? = part.parse().ok()?;
    }
    Some(version)
}

/// GitHub's description of a release, read down to what the updater needs.
fn read_release(json: &[u8], downloads: &str) -> Result<Release, String> {
    #[derive(Deserialize)]
    struct Answer {
        tag_name: String,
        assets: Vec<Asset>,
    }
    #[derive(Deserialize)]
    struct Asset {
        name: String,
        size: u64,
        browser_download_url: String,
    }
    let answer: Answer = serde_json::from_slice(json).map_err(|e| e.to_string())?;
    let find = |name: &str| {
        answer
            .assets
            .iter()
            .find(|a| a.name == name && a.browser_download_url.starts_with(downloads))
            .ok_or_else(|| format!("release {} has no {name}", answer.tag_name))
    };
    let exe = find(ASSET)?;
    let sha256 = find(&format!("{ASSET}.sha256"))?;
    Ok(Release {
        exe: exe.browser_download_url.clone(),
        sha256: sha256.browser_download_url.clone(),
        size: exe.size,
        tag: answer.tag_name,
    })
}

/// The hash a `.sha256` file starts with (`<64 hex digits>  <file name>`).
fn read_hash(text: &str) -> Option<String> {
    let hash = text
        .trim_start_matches('\u{feff}')
        .split_whitespace()
        .next()?;
    (hash.len() == 64 && hash.bytes().all(|b| b.is_ascii_hexdigit()))
        .then(|| hash.to_ascii_lowercase())
}

/// The latest release's address, where its files must be, and whether only
/// HTTPS is allowed. A debug build can be pointed at a test server
/// (`KH2RW_UPDATE_TEST_SERVER=http://127.0.0.1:<port>/`); a release build
/// cannot.
fn addresses() -> (String, String, bool) {
    #[cfg(debug_assertions)]
    if let Some(server) = visual::env::var("KH2RW_UPDATE_TEST_SERVER") {
        return (format!("{server}latest"), server.to_owned(), false);
    }
    (LATEST.into(), DOWNLOADS.into(), true)
}

enum GetError {
    /// The server answered, with this status.
    Status(u16),
    Failed(String),
}

impl std::fmt::Display for GetError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Status(s) => write!(f, "GitHub answered with status {s}"),
            Self::Failed(why) => f.write_str(why),
        }
    }
}

/// `url`'s contents. The request says only the program's name and version.
#[cfg(windows)]
fn get(url: &str, https_only: bool) -> Result<impl Read + use<>, GetError> {
    use ureq::tls::{RootCerts, TlsConfig, TlsProvider};
    let agent = ureq::Agent::config_builder()
        .https_only(https_only)
        .user_agent(concat!("KH2RW/", env!("CARGO_PKG_VERSION")))
        .timeout_connect(Some(Duration::from_secs(10)))
        .timeout_per_read(Some(Duration::from_secs(30)))
        .tls_config(
            TlsConfig::builder()
                .provider(TlsProvider::NativeTls)
                .root_certs(RootCerts::PlatformVerifier)
                .build(),
        )
        .build()
        .new_agent();
    match agent.get(url).call() {
        Ok(answer) => Ok(answer.into_body().into_reader()),
        Err(ureq::Error::StatusCode(s)) => Err(GetError::Status(s)),
        Err(e) => Err(GetError::Failed(e.to_string())),
    }
}

#[cfg(not(windows))]
fn get(_url: &str, _https_only: bool) -> Result<io::Empty, GetError> {
    Err(GetError::Failed("Windows only".into()))
}

/// `get`, whole, for an answer of at most `limit` bytes.
fn get_small(url: &str, https_only: bool, limit: u64) -> Result<Vec<u8>, GetError> {
    let mut bytes = Vec::new();
    get(url, https_only)?
        .take(limit + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| GetError::Failed(e.to_string()))?;
    if bytes.len() as u64 > limit {
        return Err(GetError::Failed(format!("{url} is larger than expected")));
    }
    Ok(bytes)
}

#[derive(Default, Serialize, Deserialize)]
struct Cache {
    /// When GitHub last answered, in seconds since 1970.
    asked: u64,
    release: Option<Release>,
}

/// The latest release, from the last answer while that is fresh.
fn latest(dir: &Path) -> Option<Release> {
    let path = dir.join(CACHE);
    let mut cache: Cache = read_limited(&path, CONFIG_LIMIT)
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default();
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |t| t.as_secs());
    if now
        .checked_sub(cache.asked)
        .is_some_and(|age| age < CACHE_SECONDS)
    {
        return cache.release;
    }
    let (url, downloads, https_only) = addresses();
    match get_small(&url, https_only, CONFIG_LIMIT) {
        Ok(json) => match read_release(&json, &downloads) {
            Ok(release) => cache.release = Some(release),
            Err(why) => {
                eprintln!("Update check: {why}");
                cache.release = None;
            }
        },
        // Refused (too many requests from this address): asked again when
        // the cache is old, not at every start.
        Err(why @ GetError::Status(_)) => eprintln!("Update check: {why}"),
        // No connection: nothing to spare GitHub, so the next start asks.
        Err(why) => {
            eprintln!("Update check: {why}");
            return cache.release;
        }
    }
    cache.asked = now;
    let saved = serde_json::to_vec_pretty(&cache)
        .map_err(io::Error::from)
        .and_then(|bytes| fs::write(&path, bytes));
    if let Err(e) = saved {
        eprintln!("Update check not saved: {e}");
    }
    cache.release
}

/// Whether this executable sits in the checkout it was built in: the build
/// replaces it there, not the updater.
fn in_checkout(exe: &Path) -> bool {
    exe.ancestors()
        .skip(1)
        .take(5)
        .any(|up| up.join("Cargo.toml").is_file() && up.join("source/main").is_dir())
}

/// A check for a newer release, running on its own thread.
pub struct Check {
    started: Instant,
    answer: Mutex<mpsc::Receiver<Release>>,
}

impl Check {
    /// Starts the check; `None` where there is nothing to update.
    pub fn start(dir: &Path) -> Option<Self> {
        let exe = std::env::current_exe().ok()?;
        if !AVAILABLE || in_checkout(&exe) {
            return None;
        }
        let (tell, answer) = mpsc::channel();
        let dir = dir.to_path_buf();
        std::thread::spawn(move || {
            if let Some(release) = latest(&dir)
                && release.newer_than(env!("CARGO_PKG_VERSION"))
            {
                let _ = tell.send(release);
            }
        });
        Some(Self {
            started: Instant::now(),
            answer: Mutex::new(answer),
        })
    }

    /// The newer release, if there is one; waits until the check has had
    /// `PATIENCE`.
    pub fn wait(self) -> Option<Release> {
        let left = PATIENCE.saturating_sub(self.started.elapsed());
        self.answer.into_inner().ok()?.recv_timeout(left).ok()
    }
}

/// `exe` with `ending` added to its whole name.
fn beside(exe: &Path, ending: &str) -> PathBuf {
    let mut name = exe.as_os_str().to_owned();
    name.push(ending);
    name.into()
}

/// Deletes what an update left beside the executable: the version before
/// (still closing for a moment after it started this one), and a download
/// that was cut off.
pub fn clean_up() {
    if !AVAILABLE {
        return;
    }
    let Ok(exe) = std::env::current_exe() else {
        return;
    };
    let _ = fs::remove_file(beside(&exe, ".new"));
    let old = beside(&exe, ".old");
    if !old.exists() {
        return;
    }
    std::thread::spawn(move || {
        for _ in 0..60 {
            if fs::remove_file(&old).is_ok() {
                return;
            }
            std::thread::sleep(Duration::from_millis(500));
        }
        eprintln!("The version before could not be deleted: {}", old.display());
    });
}

/// A release's executable on its way, on its own thread.
pub struct Download {
    pub done_bytes: Arc<AtomicU64>,
    pub total_bytes: u64,
    cancelled: Arc<AtomicBool>,
    result: Arc<Mutex<Option<Result<(), String>>>>,
}

impl Download {
    pub fn start(release: Release) -> Self {
        let job = Self {
            done_bytes: Arc::default(),
            total_bytes: release.size,
            cancelled: Arc::default(),
            result: Arc::default(),
        };
        let (done, cancelled, result) = (
            job.done_bytes.clone(),
            job.cancelled.clone(),
            job.result.clone(),
        );
        std::thread::spawn(move || {
            let got = std::env::current_exe()
                .map_err(|e| e.to_string())
                .and_then(|exe| {
                    let new = beside(&exe, ".new");
                    let got = fetch(&release, &new, &done, &cancelled);
                    if got.is_err() {
                        let _ = fs::remove_file(&new);
                    }
                    got
                });
            if let Ok(mut slot) = result.lock() {
                *slot = Some(got);
            }
        });
        job
    }

    pub fn cancel(&self) {
        self.cancelled.store(true, Ordering::Relaxed);
    }

    /// How it ended, once it has: downloaded and checked, or why not.
    pub fn take(&self) -> Option<Result<(), String>> {
        self.result.lock().ok()?.take()
    }
}

/// Writes the release's executable to `new` and checks it. An `Err` leaves
/// a file that must not be used.
fn fetch(
    release: &Release,
    new: &Path,
    done: &AtomicU64,
    cancelled: &AtomicBool,
) -> Result<(), String> {
    if release.size > SIZE_LIMIT {
        return Err("The update is larger than expected.".into());
    }
    let (_, _, https_only) = addresses();
    let failed = |why: String| format!("The download failed: {why}");
    let hash =
        get_small(&release.sha256, https_only, 4096).map_err(|why| failed(why.to_string()))?;
    let hash = read_hash(&String::from_utf8_lossy(&hash))
        .ok_or("The release's .sha256 file holds no SHA-256 hash.")?;
    let mut file = File::create(new).map_err(|e| {
        format!("The launcher's folder cannot be written to ({e}). Move the launcher to a folder of your own, such as Documents.")
    })?;
    let body = get(&release.exe, https_only).map_err(|why| failed(why.to_string()))?;
    // One byte over the size tells a file that is too long.
    let mut body = body.take(release.size + 1);
    let (mut sha, mut size, mut buffer) = (Sha256::new(), 0, vec![0; 1 << 16]);
    loop {
        if cancelled.load(Ordering::Relaxed) {
            return Err("Cancelled.".into());
        }
        let n = body.read(&mut buffer).map_err(|e| failed(e.to_string()))?;
        if n == 0 {
            break;
        }
        sha.update(&buffer[..n]);
        file.write_all(&buffer[..n])
            .map_err(|e| failed(e.to_string()))?;
        size += n as u64;
        done.store(size, Ordering::Relaxed);
    }
    file.sync_all().map_err(|e| failed(e.to_string()))?;
    if size != release.size || format!("{:x}", sha.finalize()) != hash {
        return Err(
            "The downloaded file does not match the release's SHA-256 hash, so it was deleted."
                .into(),
        );
    }
    Ok(())
}

/// Puts the checked download in this executable's place and starts it. The
/// caller closes the game after `Ok`; after an `Err` this version is back in
/// its place.
pub fn install() -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    swap(&exe).map_err(|e| format!("The launcher could not be replaced: {e}"))?;
    // No pipes of this process: they close with it.
    let started = std::process::Command::new(&exe)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn();
    if let Err(e) = started {
        // `rename` replaces the new version, which is not running.
        let back = fs::rename(beside(&exe, ".old"), &exe);
        return Err(match back {
            Ok(()) => format!("The new version could not start: {e}"),
            Err(b) => format!(
                "The new version could not start ({e}), and this one is now named {} ({b}).",
                beside(&exe, ".old").display()
            ),
        });
    }
    Ok(())
}

/// `exe` becomes `<exe>.old` and `<exe>.new` becomes `exe`, or nothing
/// changes.
fn swap(exe: &Path) -> io::Result<()> {
    let (new, old) = (beside(exe, ".new"), beside(exe, ".old"));
    // `rename` replaces an older `.old`.
    fs::rename(exe, &old)?;
    fs::rename(&new, exe).inspect_err(|_| {
        if let Err(e) = fs::rename(&old, exe) {
            eprintln!("This version is now named {} ({e})", old.display());
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Which release is offered, what is read from GitHub's answer, and the
    /// two renames.
    #[test]
    fn offers_a_newer_release_and_swaps_it_in() {
        let answer = |tag: &str, hash_name: &str| {
            format!(
                r#"{{"tag_name":"{tag}","assets":[
                {{"name":"KH2RW-Android.apk","size":1,"browser_download_url":"{DOWNLOADS}{tag}/KH2RW-Android.apk"}},
                {{"name":"{ASSET}","size":3,"browser_download_url":"{DOWNLOADS}{tag}/{ASSET}"}},
                {{"name":"{hash_name}","size":84,"browser_download_url":"{DOWNLOADS}{tag}/{hash_name}"}}]}}"#
            )
        };
        let hash_name = format!("{ASSET}.sha256");
        let newer = |tag: &str, own: &str| {
            read_release(answer(tag, &hash_name).as_bytes(), DOWNLOADS)
                .unwrap()
                .newer_than(own)
        };
        assert!(newer("v1.2", "1.1.0") && newer("v1.10.0", "1.9.3"));
        assert!(!newer("v1.1", "1.1.0") && !newer("v1.0", "1.1.0") && !newer("v1.2-beta", "1.1.0"));
        // No hash file, or files from another place: no release to offer.
        assert!(read_release(answer("v1.2", "notes.txt").as_bytes(), DOWNLOADS).is_err());
        assert!(
            read_release(
                answer("v1.2", &hash_name).as_bytes(),
                "https://example.com/"
            )
            .is_err()
        );

        let hash = "AB".repeat(32);
        assert_eq!(
            read_hash(&format!("{hash}  {ASSET}\r\n")),
            Some(hash.to_lowercase())
        );
        assert_eq!(read_hash("<html>"), None);

        let dir = std::env::temp_dir().join(format!("kh2rw-update-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let exe = dir.join("KH2RW Launcher.exe");
        fs::write(&exe, "one").unwrap();
        // Nothing downloaded: nothing changes.
        assert!(swap(&exe).is_err());
        assert_eq!(fs::read(&exe).unwrap(), b"one");
        fs::write(beside(&exe, ".new"), "two").unwrap();
        swap(&exe).unwrap();
        assert_eq!(fs::read(&exe).unwrap(), b"two");
        assert_eq!(fs::read(beside(&exe, ".old")).unwrap(), b"one");
        fs::remove_dir_all(&dir).unwrap();
    }
}

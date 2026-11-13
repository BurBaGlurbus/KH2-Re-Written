//! Preloading (the launcher's "Preload all assets" setting): before the game
//! starts, every file the six KH2 packages hold is read once, so the rooms,
//! effects, menus and music read later come from memory instead of the disk.
//!
//! Only the copy the game reads of each name is read (the last package that
//! holds it, `data::path_lookup::Library::find`), in package order, as one
//! sequential pass per package. Nothing is kept in this process: the bytes
//! stay in the system's file cache, so the game's own memory does not grow.
//! A PC with less memory than the packages reads only as much as fits
//! beside the game (`budget`).
//!
//! [launcher design, not the original's: the original reads on demand.]
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

/// The six KH2 packages, in the order the game first needs them: the maps,
/// system and battle files, the models, the menus, effects and music, then
/// the rest.
const ORDER: [usize; 6] = [0, 5, 4, 1, 2, 3];
const READ_CHUNK: usize = 4 << 20;
/// Memory left to the game and the system when deciding how much to read.
const HEADROOM: u64 = 6 << 30;
/// Ranges closer than this are read as one.
const JOIN_GAP: u64 = 1 << 20;

/// Set by the launcher when the setting is on; a part run as a child
/// process of the developer list has `KH2RW_PRELOAD` instead.
static WANTED: AtomicBool = AtomicBool::new(false);
pub const ENV: &str = "KH2RW_PRELOAD";

pub fn set_wanted(on: bool) {
    WANTED.store(on, Ordering::Relaxed);
}

/// Whether the parts read ahead what they would load on first use (the
/// room builds every Drive form's kit while it plays).
pub fn wanted() -> bool {
    WANTED.load(Ordering::Relaxed) || std::env::var_os(ENV).is_some()
}

/// One preload pass, on its own thread.
pub struct Preload {
    pub done_bytes: Arc<AtomicU64>,
    pub total_bytes: u64,
    pub finished: Arc<AtomicBool>,
    cancel: Arc<AtomicBool>,
    /// Bytes the memory budget left out.
    pub skipped_bytes: u64,
}

impl Preload {
    pub fn progress(&self) -> f32 {
        (self.done_bytes.load(Ordering::Relaxed) as f64 / self.total_bytes.max(1) as f64) as f32
    }

    pub fn is_finished(&self) -> bool {
        self.finished.load(Ordering::Relaxed)
    }

    /// Stops after the current read (the launcher's skip).
    pub fn cancel(&self) {
        self.cancel.store(true, Ordering::Relaxed);
    }
}

/// An index record: package, offset, stored length, name hash.
pub type Record = (usize, u64, u64, [u8; 16]);

/// A byte range of one package.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Span {
    pub package: usize,
    pub start: u64,
    pub end: u64,
}

/// The ranges to read from the six indexes' records (`(package, offset,
/// stored length, name hash)`): the last copy of each name, joined where
/// they nearly touch, in `ORDER`.
pub fn spans(records: &[Record]) -> Vec<Span> {
    let mut last = std::collections::HashMap::new();
    for &(package, offset, len, hash) in records {
        last.insert(hash, (package, offset, len));
    }
    let mut ranges: Vec<(usize, u64, u64)> = last.into_values().filter(|r| r.2 > 0).collect();
    let rank = |p: usize| ORDER.iter().position(|&o| o == p).unwrap_or(ORDER.len());
    ranges.sort_by_key(|&(p, start, _)| (rank(p), start));
    let mut out: Vec<Span> = Vec::new();
    for (package, start, len) in ranges {
        let end = start + len;
        match out.last_mut() {
            Some(s) if s.package == package && start <= s.end + JOIN_GAP => s.end = s.end.max(end),
            _ => out.push(Span {
                package,
                start,
                end,
            }),
        }
    }
    out
}

/// The first spans that fit in `budget` bytes, and the bytes left out.
pub fn within(spans: Vec<Span>, budget: u64) -> (Vec<Span>, u64) {
    let mut used = 0;
    let mut skipped = 0;
    let mut kept = Vec::new();
    for s in spans {
        let len = s.end - s.start;
        if used + len <= budget {
            used += len;
            kept.push(s);
        } else {
            skipped += len;
        }
    }
    (kept, skipped)
}

fn package_path(root: &Path, i: usize) -> PathBuf {
    root.join(data::path_lookup::INDEXES[i].replace(".hed", ".pkg"))
}

fn records(root: &Path) -> Result<Vec<Record>, String> {
    let mut out = Vec::new();
    for (i, index) in data::path_lookup::INDEXES.iter().enumerate() {
        let hed = std::fs::read(root.join(index)).map_err(|e| format!("{index}: {e}"))?;
        let len = std::fs::metadata(package_path(root, i))
            .map_err(|e| format!("{index}: {e}"))?
            .len();
        let inventory = data::read_hed(&hed, len).map_err(|e| format!("{index}: {e}"))?;
        out.extend(
            inventory
                .entries
                .iter()
                .map(|e| (i, e.package_offset, u64::from(e.stored_length), e.name_hash)),
        );
    }
    Ok(out)
}

/// Starts reading the packages of the game folder `root`.
pub fn start(root: &Path) -> Result<Preload, String> {
    let all = spans(&records(root)?);
    // A phone ends an app that holds gigabytes, so Android reads nothing
    // ahead until its own limit is measured (docs/ANDROID.md).
    let budget = if cfg!(target_os = "android") {
        0
    } else {
        audio::memory::physical_memory().map_or(u64::MAX, |m| m.saturating_sub(HEADROOM))
    };
    let (spans, skipped_bytes) = within(all, budget);
    let total_bytes = spans.iter().map(|s| s.end - s.start).sum();
    let done_bytes = Arc::new(AtomicU64::new(0));
    let finished = Arc::new(AtomicBool::new(false));
    let cancel = Arc::new(AtomicBool::new(false));
    let (done, fin, stop, root) = (
        done_bytes.clone(),
        finished.clone(),
        cancel.clone(),
        root.to_path_buf(),
    );
    std::thread::Builder::new()
        .name("preload".into())
        .spawn(move || {
            let started = std::time::Instant::now();
            if let Err(e) = read_spans(&root, &spans, &done, &stop) {
                eprintln!("Preload stopped: {e}");
            }
            eprintln!(
                "Preloaded {:.2} GiB in {:.1} s.",
                done.load(Ordering::Relaxed) as f64 / (1u64 << 30) as f64,
                started.elapsed().as_secs_f64()
            );
            fin.store(true, Ordering::Relaxed);
        })
        .map_err(|e| e.to_string())?;
    Ok(Preload {
        done_bytes,
        total_bytes,
        finished,
        cancel,
        skipped_bytes,
    })
}

fn read_spans(
    root: &Path,
    spans: &[Span],
    done: &AtomicU64,
    stop: &AtomicBool,
) -> std::io::Result<()> {
    let mut buffer = vec![0u8; READ_CHUNK];
    let mut open: Option<(usize, File)> = None;
    for s in spans {
        if open.as_ref().is_none_or(|(p, _)| *p != s.package) {
            open = Some((s.package, File::open(package_path(root, s.package))?));
        }
        let Some((_, file)) = open.as_mut() else {
            continue;
        };
        file.seek(SeekFrom::Start(s.start))?;
        let mut left = s.end - s.start;
        while left > 0 {
            if stop.load(Ordering::Relaxed) {
                return Ok(());
            }
            let want = left.min(READ_CHUNK as u64) as usize;
            let got = file.read(&mut buffer[..want])?;
            if got == 0 {
                break;
            }
            left -= got as u64;
            done.fetch_add(got as u64, Ordering::Relaxed);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_last_copy_of_each_name_is_read_in_the_games_order() {
        let a = [1u8; 16];
        let b = [2u8; 16];
        let c = [3u8; 16];
        let records = [
            (0, 0, 100, a),
            // A later package's copy of `a` replaces the first.
            (5, 4096, 50, a),
            (0, 200, 10, b),
            (1, 0, 30, c),
        ];
        let got = spans(&records);
        assert_eq!(
            got,
            [
                Span {
                    package: 0,
                    start: 200,
                    end: 210
                },
                Span {
                    package: 5,
                    start: 4096,
                    end: 4146
                },
                Span {
                    package: 1,
                    start: 0,
                    end: 30
                },
            ]
        );
    }

    #[test]
    fn nearby_ranges_join_and_far_ones_stay_apart() {
        let records = [
            (0, 0, 10, [1; 16]),
            (0, 10 + JOIN_GAP, 10, [2; 16]),
            (0, 100 + 3 * JOIN_GAP, 10, [3; 16]),
        ];
        let got = spans(&records);
        assert_eq!(got.len(), 2);
        assert_eq!(got[0].end, 20 + JOIN_GAP);
    }

    #[test]
    fn the_budget_keeps_the_first_spans() {
        let s = |start: u64, end: u64| Span {
            package: 0,
            start,
            end,
        };
        let (kept, skipped) = within(vec![s(0, 60), s(100, 150), s(200, 230)], 100);
        assert_eq!(kept, [s(0, 60), s(200, 230)]);
        assert_eq!(skipped, 50);
    }
}

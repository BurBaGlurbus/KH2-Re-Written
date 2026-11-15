//! Area read-ahead: while Sora is in an area, the maps its exits lead to
//! (their models, textures, map objects and map effects) are read and decoded
//! on a background thread, so walking through a door only runs the next
//! area's scripts instead of decoding its map while the screen holds black.
//!
//! What is kept depends only on the map's name and the selected source (the
//! story state, the entrance and the programs are still read at the door), so
//! a read-ahead copy is the same as the one the door would decode. The cache
//! is bounded: only the current area's neighbours are kept, at most
//! `MAX_ENTRIES` of them and `budget()` bytes; an entry is handed over (not
//! copied) when its area loads. The room cleanup (`test_room::cleanup`) and
//! the effect sweep never see it: it lives outside the game's objects and is
//! replaced as Sora moves on.
//!
//! It runs with the launcher's "Preload all assets" setting
//! (`crate::preload::wanted`, `KH2RW_PRELOAD=1` for a part started alone);
//! `KH2RW_NO_READ_AHEAD=1` turns it off (for before/after measurements);
//! `KH2RW_READ_AHEAD_LOG=1` prints each read-ahead and hand-over.
//!
//! [rewrite design, not the original's: the exe reads an area at its door.]
use data::{
    object_effect::Pax, path_lookup::Library, probe_source::ProbeSource,
    replacement_payload::ReplacementSample,
};
use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex, OnceLock};
use std::time::{Duration, Instant};
use visual::{room::LoadedRoom, scenery::LoadedBobs};

/// Neighbours kept decoded at once (most areas have two to four exits).
const MAX_ENTRIES: usize = 6;
/// Upper bound of the cache's bytes on a PC with plenty of memory.
const MAX_BYTES: u64 = 512 << 20;
/// Wait after an area loads before reading its neighbours, so the load's
/// own first frames (GPU uploads, the working-set trim and the pages coming
/// back after it) run first.
const SETTLE: Duration = Duration::from_millis(2500);
/// Rest between two maps, so the reads spread out over the next seconds
/// instead of taking every core's memory traffic at once.
const REST: Duration = Duration::from_millis(300);

/// One area map, decoded.
pub struct MapParts {
    pub map: Vec<u8>,
    pub replacements: Vec<ReplacementSample>,
    pub room: Result<LoadedRoom, String>,
    pub bobs: LoadedBobs,
    pub pax: Option<Arc<Pax>>,
    pub occluders: Option<Arc<::effect::occlusion::Occluders>>,
    /// Estimated memory held (bytes).
    pub bytes: u64,
    /// Decode time (ms).
    pub ms: f64,
}

/// Decodes `map/<name>.map` and what the area loader builds from it alone.
pub fn decode(library: &mut Library, name: &str) -> Result<MapParts, String> {
    let started = Instant::now();
    let path = format!("map/{name}.map");
    let map = library.read(&path).map_err(|e| e.to_string())?;
    let replacements = library.read_map_replacements(&path).unwrap_or_default();
    Ok(decode_bytes(name, map, replacements, started))
}

/// `decode` of map bytes already read.
pub fn decode_bytes(
    name: &str,
    map: Vec<u8>,
    replacements: Vec<ReplacementSample>,
    started: Instant,
) -> MapParts {
    let low = audio::memory::this_thread_lowered();
    let (room, bobs) = std::thread::scope(|s| {
        let room = s.spawn(|| {
            if low {
                audio::memory::lower_this_thread();
            }
            visual::room::load_room_archive(&map, None, &replacements).map_err(|e| e.to_string())
        });
        let bobs = visual::scenery::load(&map, &replacements).unwrap_or_else(|e| {
            eprintln!("{name}: map objects not loaded: {e}");
            LoadedBobs {
                models: Vec::new(),
                placements: Vec::new(),
            }
        });
        (
            room.join().unwrap_or_else(|_| Err("room thread".into())),
            bobs,
        )
    });
    let pax = super::map_pax(&map, &replacements).map(Arc::new);
    let occluders = super::map_occluders(&map).map(Arc::new);
    let bytes = estimate(&map, &replacements, room.as_ref().ok());
    MapParts {
        map,
        replacements,
        room,
        bobs,
        pax,
        occluders,
        bytes,
        ms: started.elapsed().as_secs_f64() * 1e3,
    }
}

/// The map, its remaster images and the room's decoded textures, twice
/// over for the map objects' textures and the meshes.
fn estimate(map: &[u8], replacements: &[ReplacementSample], room: Option<&LoadedRoom>) -> u64 {
    let textures: usize = room.map_or(0, |r| {
        r.rooms
            .iter()
            .flat_map(|room| room.textures.iter().chain(room.hd.iter().flatten()))
            .map(|t| t.pixels_rgba.len() + t.packed_indices.len() + t.clut_rgba.len())
            .sum()
    });
    let hd: usize = replacements.iter().map(|r| r.bytes.len()).sum();
    (map.len() + hd + 2 * textures) as u64
}

enum Slot {
    /// Waiting for the reader thread.
    Queued,
    /// Being decoded now.
    Reading,
    Ready(Box<MapParts>),
}

#[derive(Default)]
struct Cache {
    /// Keyed by the source (its address) and the map name.
    slots: HashMap<(usize, String), Slot>,
    /// The order maps were asked for (oldest first), for eviction.
    order: Vec<(usize, String)>,
    /// Bumped by every `want`, so an old reader thread stops.
    generation: u64,
}

struct Shared {
    cache: Mutex<Cache>,
    changed: Condvar,
    /// The ready entries' bytes and count, for the census (read without
    /// the lock: the game's thread never waits on the cache).
    bytes: AtomicU64,
    entries: AtomicU64,
}

impl Cache {
    /// Recounts the ready entries into `shared`'s readout.
    fn publish(&self, shared: &Shared) {
        let (b, n) = self.slots.values().fold((0, 0), |(b, n), slot| match slot {
            Slot::Ready(p) => (b + p.bytes, n + 1),
            _ => (b, n),
        });
        shared.bytes.store(b, Ordering::Relaxed);
        shared.entries.store(n, Ordering::Relaxed);
    }
}

fn shared() -> &'static Shared {
    static SHARED: OnceLock<Shared> = OnceLock::new();
    SHARED.get_or_init(|| Shared {
        cache: Mutex::new(Cache::default()),
        changed: Condvar::new(),
        bytes: AtomicU64::new(0),
        entries: AtomicU64::new(0),
    })
}

fn key(source: &Arc<ProbeSource>, name: &str) -> (usize, String) {
    (Arc::as_ptr(source) as usize, name.to_string())
}

fn log_on() -> bool {
    visual::env::is_set("KH2RW_READ_AHEAD_LOG")
}

/// Whether read-ahead runs here: with the Preload setting, not when turned
/// off, not on a phone (its memory limit is not measured, as
/// `crate::preload`), and only with 8 GiB or more.
pub fn enabled() -> bool {
    static FITS: OnceLock<bool> = OnceLock::new();
    crate::preload::wanted()
        && *FITS.get_or_init(|| {
            !visual::env::is_set("KH2RW_NO_READ_AHEAD")
                && !cfg!(target_os = "android")
                && audio::memory::physical_memory().is_none_or(|m| m >= 8 << 30)
        })
}

/// The cache's byte limit: an eighth of the PC's memory, at most `MAX_BYTES`.
fn budget() -> u64 {
    audio::memory::physical_memory().map_or(MAX_BYTES, |m| (m / 8).min(MAX_BYTES))
}

/// The map `name` if it was read ahead: waits while the reader is decoding
/// it, and returns None (the caller decodes it) when it is only queued.
pub fn take(source: &Arc<ProbeSource>, name: &str) -> Option<MapParts> {
    if !enabled() {
        return None;
    }
    let k = key(source, name);
    let s = shared();
    let mut cache = s.cache.lock().ok()?;
    let waited = Instant::now();
    loop {
        match cache.slots.get(&k) {
            Some(Slot::Reading) => {
                cache = s.changed.wait(cache).ok()?;
            }
            Some(Slot::Ready(_)) => {
                let Some(Slot::Ready(parts)) = cache.slots.remove(&k) else {
                    unreachable!()
                };
                cache.order.retain(|o| *o != k);
                cache.publish(s);
                if log_on() {
                    eprintln!(
                        "read-ahead: {name} handed over ({:.0} MiB, decoded in {:.0} ms, waited {:.0} ms)",
                        parts.bytes as f64 / (1u64 << 20) as f64,
                        parts.ms,
                        waited.elapsed().as_secs_f64() * 1e3
                    );
                }
                return Some(*parts);
            }
            Some(Slot::Queued) => {
                cache.slots.remove(&k);
                cache.order.retain(|o| *o != k);
                return None;
            }
            None => return None,
        }
    }
}

/// Asks for the maps `names` (the current area's neighbours) and drops the
/// ones read for an earlier area. `skip` (the area just loaded) is not read.
pub fn want(source: &Arc<ProbeSource>, names: Vec<String>, skip: &str) {
    if !enabled() {
        return;
    }
    let mut names: Vec<String> = names.into_iter().filter(|n| n != skip).collect();
    names.dedup();
    names.truncate(MAX_ENTRIES);
    let s = shared();
    let Ok(mut cache) = s.cache.lock() else {
        return;
    };
    let wanted: Vec<_> = names.iter().map(|n| key(source, n)).collect();
    // A map no longer next door goes, unless the reader is on it (it goes
    // when the reader finishes and finds it unwanted). It is freed after
    // the lock is let go.
    let gone: Vec<_> = cache
        .slots
        .extract_if(|k, slot| !wanted.contains(k) && !matches!(slot, Slot::Reading))
        .collect();
    cache.order.retain(|k| wanted.contains(k));
    cache.publish(s);
    let mut queue = Vec::new();
    for k in wanted {
        if !cache.slots.contains_key(&k) {
            cache.slots.insert(k.clone(), Slot::Queued);
            cache.order.push(k.clone());
            queue.push(k.1);
        }
    }
    cache.generation += 1;
    let generation = cache.generation;
    drop(cache);
    drop(gone);
    if queue.is_empty() {
        return;
    }
    let source = Arc::clone(source);
    let spawned = std::thread::Builder::new()
        .name("area read-ahead".into())
        .spawn(move || read(source, queue, generation));
    if let Err(e) = spawned {
        eprintln!("Area read-ahead not started: {e}");
    }
}

/// The reader: decodes the queued maps one at a time, stopping when a newer
/// `want` has replaced its list or the budget is spent.
fn read(source: Arc<ProbeSource>, queue: Vec<String>, generation: u64) {
    audio::memory::lower_this_thread();
    std::thread::sleep(SETTLE);
    let s = shared();
    let mut library = None;
    for name in queue {
        let k = key(&source, &name);
        {
            let Ok(mut cache) = s.cache.lock() else {
                return;
            };
            if cache.generation != generation {
                return;
            }
            let used: u64 = cache
                .slots
                .values()
                .map(|slot| match slot {
                    Slot::Ready(p) => p.bytes,
                    _ => 0,
                })
                .sum();
            if used >= budget() {
                if log_on() {
                    eprintln!("read-ahead: budget spent, {name} left to its door");
                }
                cache.slots.remove(&k);
                cache.order.retain(|o| *o != k);
                continue;
            }
            match cache.slots.get_mut(&k) {
                Some(slot @ Slot::Queued) => *slot = Slot::Reading,
                _ => continue,
            }
        }
        if library.is_none() {
            library = Library::open(&source).ok();
        }
        let parts = match library.as_mut() {
            Some(l) => decode(l, &name),
            None => Err("indexes not opened".into()),
        };
        let Ok(mut cache) = s.cache.lock() else {
            return;
        };
        let still_wanted = cache.order.contains(&k);
        let mut unwanted = None;
        match parts {
            Ok(parts) if still_wanted && parts.room.is_ok() => {
                if log_on() {
                    eprintln!(
                        "read-ahead: {name} ready ({:.0} MiB, {:.0} ms)",
                        parts.bytes as f64 / (1u64 << 20) as f64,
                        parts.ms
                    );
                }
                cache.slots.insert(k, Slot::Ready(Box::new(parts)));
            }
            Ok(parts) => {
                unwanted = Some(parts);
                cache.slots.remove(&k);
                cache.order.retain(|o| *o != k);
            }
            other => {
                // (An exit to an area this install has no map for.)
                if let Err(e) = other
                    && log_on()
                {
                    eprintln!("read-ahead: {name}: {e}");
                }
                cache.slots.remove(&k);
                cache.order.retain(|o| *o != k);
            }
        }
        cache.publish(s);
        drop(cache);
        drop(unwanted);
        s.changed.notify_all();
        std::thread::sleep(REST);
    }
}

/// The maps of the areas `exits` leads to in world `code`.
pub fn neighbour_maps(code: &str, here: u8, exits: impl Iterator<Item = u8>) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for area in exits.filter(|&a| a != here) {
        let name = format!("{code}{area:02}");
        if !out.contains(&name) {
            out.push(name);
        }
    }
    out
}

/// The bytes the cache holds and its entries (for the memory readout).
pub fn held() -> (u64, u64) {
    let s = shared();
    (
        s.bytes.load(Ordering::Relaxed),
        s.entries.load(Ordering::Relaxed),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn neighbours_skip_here_and_repeats() {
        let maps = neighbour_maps("tt", 5, [4, 5, 6, 4, 13].into_iter());
        assert_eq!(maps, ["tt04", "tt06", "tt13"]);
    }
}

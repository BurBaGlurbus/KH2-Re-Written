//! Sound banks as the exe registers them (sound-01): a request id selects
//! bank `id / 1000` and sound `id % 1000` in that bank's SCD. Banks come
//! from `se/seNNN.win32.scd` entries or from an object archive's
//! `se/obj/seNNN` replacement asset.
use audio::Clip;
use data::{original_payload, probe_source::ProbeSource, replacement_payload, scd};
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;

/// Reads a bank: the entry's original payload, or its named replacement.
/// A mod's bank that does not read leaves the game's own in use.
pub fn load_bank(
    source: &ProbeSource,
    index: &str,
    ordinal: usize,
    name_hash: [u8; 16],
    replacement_name: Option<&str>,
) -> Result<Vec<u8>, Box<dyn std::error::Error>> {
    data::mod_files::or_installed(&name_hash, "sound bank", || {
        load_bank_as_read(source, index, ordinal, name_hash, replacement_name)
    })
}

fn load_bank_as_read(
    source: &ProbeSource,
    index: &str,
    ordinal: usize,
    name_hash: [u8; 16],
    replacement_name: Option<&str>,
) -> Result<Vec<u8>, Box<dyn std::error::Error>> {
    let mut checked = source.open_index(index)?;
    let entry = checked
        .inventory
        .entries
        .get(ordinal)
        .filter(|e| e.name_hash == name_hash)
        .ok_or("sound bank entry mismatch")?;
    let bytes = match replacement_name {
        None => original_payload::read_original(&mut checked.reader, entry)?.bytes,
        Some(name) => {
            replacement_payload::read_all_replacements(&mut checked.reader, entry)?
                .into_iter()
                .find(|r| {
                    let n = &r.metadata.name_bytes;
                    let end = n.iter().position(|&b| b == 0).unwrap_or(n.len());
                    &n[..end] == name.as_bytes()
                })
                .ok_or("sound bank replacement absent")?
                .bytes
        }
    };
    checked.verify_unchanged()?;
    scd::read(&bytes)?;
    Ok(bytes)
}

/// The sound bank an object archive carries: its `se/obj/seNNN` replacement
/// asset, which the exe loads together with the object (FUN_14039e900 →
/// FUN_1401dcef0). `None` when the archive has none.
pub fn object_bank(
    source: &ProbeSource,
    index: &str,
    ordinal: usize,
    name_hash: [u8; 16],
) -> Option<Vec<u8>> {
    object_asset(source, index, ordinal, name_hash, b"se/obj/se")
}

/// The voice bank an object archive carries: the replacement asset its
/// type-34 record names (`voice/battle/us/<name>`), which the object's
/// voice object YS::VOICE_EE plays its lines from (FUN_1403da940).
pub fn object_voice_bank(
    source: &ProbeSource,
    index: &str,
    ordinal: usize,
    name_hash: [u8; 16],
) -> Option<Vec<u8>> {
    object_asset(source, index, ordinal, name_hash, b"voice/")
}

fn object_asset(
    source: &ProbeSource,
    index: &str,
    ordinal: usize,
    name_hash: [u8; 16],
    prefix: &[u8],
) -> Option<Vec<u8>> {
    let mut checked = source.open_index(index).ok()?;
    let entry = checked
        .inventory
        .entries
        .get(ordinal)
        .filter(|e| e.name_hash == name_hash)?;
    let bank = replacement_payload::read_all_replacements(&mut checked.reader, entry)
        .ok()?
        .into_iter()
        .find(|r| r.metadata.name_bytes.starts_with(prefix))?
        .bytes;
    checked.verify_unchanged().ok()?;
    scd::read(&bank).ok()?;
    Some(bank)
}

/// One resolved request: its layers, its gain when it plays without a
/// position (`volume`), the sound's own volume (`raw`), loop flag, bus and
/// whether it is music (attribute bit 5).
pub struct Request {
    pub layers: Vec<Clip>,
    pub volume: f32,
    pub raw: f32,
    pub looped: bool,
    pub bus: u8,
    pub music: bool,
}

/// The engine config's 3D buses (`KHHD2.8.config` BUS chunk, byte 2 bit 0;
/// IsBusAdapted3D FUN_14008fe00): 2, 3, 7 and 8. A sound on one is a
/// PointSound heard from where it is (or, with no position, from the
/// listener: full volume, centred).
pub fn bus_3d(bus: u8) -> bool {
    matches!(bus, 2 | 3 | 7 | 8)
}

impl Request {
    pub fn positional(&self) -> bool {
        bus_3d(self.bus)
    }

    /// The gain and stereo gains a layer plays at for a placement's volume
    /// and pan (`audio::spatial::Listener::place`): 3D buses take them,
    /// others play centred at full volume; the volume goes through the
    /// game's curve.
    pub fn placed(&self, (v, pan): (f32, [f32; 2])) -> (f32, [f32; 2]) {
        if !self.positional() {
            return (self.volume, [1., 1.]);
        }
        (audio::spatial::curve(self.raw * v, self.music), pan)
    }
}

/// A request's gain without a position: the curve of its volume, and on a
/// 3D bus the panner's centre (the listener's own place, FUN_1401deb50),
/// which for both channels alike is that factor.
pub fn unplaced_gain(raw: f32, bus: u8, music: bool) -> f32 {
    let v = audio::spatial::curve(raw, music);
    if bus_3d(bus) {
        v * audio::spatial::centred()[0]
    } else {
        v
    }
}

/// Streams at most this long (encoded) are decoded ahead when their bank is
/// registered (`Banks::warm_fresh`): effects and voice lines, not the long
/// ambient and music streams.
const WARM_STREAM_MAX: usize = 1 << 20;
/// Decoded bytes one warm pass may add (the clip trim keeps the total).
const WARM_BUDGET: usize = 64 << 20;

/// A warm thread starts after this (past a load's first frames) and rests
/// between streams, so it stays out of the game's way.
const WARM_SETTLE: std::time::Duration = std::time::Duration::from_millis(2500);
const WARM_REST: std::time::Duration = std::time::Duration::from_millis(2);

/// Clips a warm thread decoded, waiting to be taken in.
type Warmed = Arc<Mutex<Vec<((u16, usize), Option<Clip>)>>>;

#[derive(Default)]
pub struct Banks {
    banks: HashMap<u16, Arc<Vec<u8>>>,
    /// Banks registered since the last `warm_fresh`.
    fresh: Vec<u16>,
    /// Streams decoded or handed to a warm thread already.
    asked: HashSet<(u16, usize)>,
    warmed: Warmed,
    /// Streams being decoded since a load (`decode_ahead`), which `request`
    /// waits for instead of decoding them again.
    ahead: HashMap<(u16, usize), JoinHandle<std::io::Result<Option<Clip>>>>,
    /// Streams `request` had to decode itself, and their time (ms).
    main_decodes: (u64, f64),
    decoded: HashMap<(u16, usize), Option<Clip>>,
    /// When each decoded clip was last asked for (a counter of requests).
    used: HashMap<(u16, usize), u64>,
    requests: u64,
    /// A bank's last pick per random or order sound (its vtable +0xb8 /
    /// +0xc0): the random's track, the order's item index.
    picks: HashMap<(u16, usize), i32>,
    /// The picks' random numbers [I: the engine's lagged-Fibonacci
    /// sequence is shared with other users, so any uniform source serves].
    random: u32,
}

/// Stream `audio` of a bank, as the banks keep it: by stream, whole. The
/// request sets its sound's bus and drops the loop of a sound that has none.
fn decode_clip(bank: &[u8], audio: usize) -> std::io::Result<Option<Clip>> {
    let pcm = scd::read(bank)?.decode(audio)?;
    Ok(pcm.map(|pcm| Clip {
        channels: pcm.channels,
        rate: pcm.rate,
        loop_frames: Some((pcm.loop_start, pcm.loop_end)),
        samples: pcm.samples.into(),
        bus: 0,
    }))
}

impl Banks {
    /// Registers a bank under the number in its own table header.
    pub fn insert(&mut self, bytes: Vec<u8>) -> Result<u16, Box<dyn std::error::Error>> {
        let number = scd::read(&bytes)?.number;
        self.banks.insert(number, Arc::new(bytes));
        self.fresh.push(number);
        // New bytes under the number: its old clips are not its own.
        self.asked.retain(|k| k.0 != number);
        self.ahead.retain(|k, _| k.0 != number);
        Ok(number)
    }

    /// The streams of `ids` not decoded or asked for yet: every layer of a
    /// normal sound, and with `picks` every item a random or order sound
    /// may pick.
    fn streams_of(&self, ids: &[u32], picks: bool) -> Vec<(u16, usize, Arc<Vec<u8>>)> {
        let mut out: Vec<(u16, usize, Arc<Vec<u8>>)> = Vec::new();
        for &id in ids {
            let (number, no) = ((id / 1000) as u16, (id % 1000) as usize);
            let Some(bytes) = self.banks.get(&number) else {
                continue;
            };
            let Ok(Some(sound)) = scd::read(bytes).and_then(|b| b.sound(no)) else {
                continue;
            };
            let items = sound.items.iter().filter(|_| picks).filter_map(|i| i.audio);
            for audio in sound.audio.iter().copied().chain(items) {
                let key = (number, audio as usize);
                if !self.decoded.contains_key(&key)
                    && !self.asked.contains(&key)
                    && !out.iter().any(|o| (o.0, o.1) == key)
                {
                    out.push((key.0, key.1, Arc::clone(bytes)));
                }
            }
        }
        out
    }

    /// Starts decoding the sound `id` at once, each stream on a thread of
    /// its own: for a long bed that plays as soon as a load ends, which
    /// would otherwise be decoded on the game's thread in its first tick.
    /// No pick is made, so what plays does not change.
    pub fn decode_ahead(&mut self, id: u32) {
        for (number, audio, bytes) in self.streams_of(&[id], true) {
            let job = std::thread::Builder::new()
                .name("sound ahead".into())
                .spawn(move || decode_clip(&bytes, audio));
            if let Ok(job) = job {
                self.asked.insert((number, audio));
                self.ahead.insert((number, audio), job);
            }
        }
    }

    /// Decodes the layers of the sounds `ids` now, on several threads.
    /// A stream that fails is left for its `request` to report.
    pub fn decode_now(&mut self, ids: &[u32]) {
        let jobs = self.streams_of(ids, false);
        let done = crate::par::map_indexed(jobs.len(), |i| {
            Ok::<_, ()>(decode_clip(&jobs[i].2, jobs[i].1).ok())
        })
        .unwrap_or_default();
        for ((number, audio, _), clip) in jobs.iter().zip(done) {
            if let Some(clip) = clip {
                self.decoded.insert((*number, *audio), clip);
            }
        }
    }

    /// Decodes, on a background thread, the short streams of the banks
    /// registered since the last call and every stream of the sounds `ids`
    /// (an area's ambient beds), so their first play does not decode on the
    /// game's thread. What it decodes is taken in by `request`.
    /// Nothing is decoded ahead when `on` is false (the launcher's Preload
    /// setting is off) or with `KH2RW_NO_SOUND_WARM=1`.
    pub fn warm_fresh(&mut self, ids: &[u32], on: bool) {
        let fresh = std::mem::take(&mut self.fresh);
        if !on || (fresh.is_empty() && ids.is_empty()) || crate::env::is_set("KH2RW_NO_SOUND_WARM")
        {
            return;
        }
        let mut jobs: Vec<(u16, usize, Arc<Vec<u8>>)> = Vec::new();
        let mut add =
            |asked: &mut HashSet<(u16, usize)>, number: u16, audio: usize, bytes: &Arc<Vec<u8>>| {
                if asked.insert((number, audio)) {
                    jobs.push((number, audio, Arc::clone(bytes)));
                }
            };
        for &id in ids {
            let (number, no) = ((id / 1000) as u16, (id % 1000) as usize);
            let Some(bytes) = self.banks.get(&number) else {
                continue;
            };
            let Ok(Some(sound)) = scd::read(bytes).and_then(|b| b.sound(no)) else {
                continue;
            };
            let streams = sound
                .audio
                .iter()
                .copied()
                .chain(sound.items.iter().filter_map(|i| i.audio));
            for audio in streams {
                if !self.decoded.contains_key(&(number, audio as usize)) {
                    add(&mut self.asked, number, audio as usize, bytes);
                }
            }
        }
        for number in fresh {
            let Some(bytes) = self.banks.get(&number) else {
                continue;
            };
            let Ok(bank) = scd::read(bytes) else {
                continue;
            };
            for audio in 0..bank.audio_count() {
                if bank
                    .stream_size(audio)
                    .is_some_and(|n| n <= WARM_STREAM_MAX)
                    && !self.decoded.contains_key(&(number, audio))
                {
                    add(&mut self.asked, number, audio, bytes);
                }
            }
        }
        if jobs.is_empty() {
            return;
        }
        let out = Arc::clone(&self.warmed);
        let spawned = std::thread::Builder::new()
            .name("sound warm".into())
            .spawn(move || {
                audio::memory::lower_this_thread();
                std::thread::sleep(WARM_SETTLE);
                let mut used = 0;
                for (number, audio, bytes) in jobs {
                    if used > WARM_BUDGET {
                        break;
                    }
                    std::thread::sleep(WARM_REST);
                    let Ok(clip) = decode_clip(&bytes, audio) else {
                        continue;
                    };
                    used += clip
                        .as_ref()
                        .map_or(0, |c| c.samples.len() * size_of::<i16>());
                    if let Ok(mut out) = out.lock() {
                        out.push(((number, audio), clip));
                    }
                }
            });
        if let Err(e) = spawned {
            eprintln!("Sound warm not started: {e}");
        }
    }

    /// Takes in what the warm threads decoded (newest in the clip trim's
    /// order, so a trim drops it after older clips).
    fn take_warm(&mut self) {
        let Ok(mut warmed) = self.warmed.try_lock() else {
            return;
        };
        if warmed.is_empty() {
            return;
        }
        for (key, clip) in warmed.drain(..) {
            if self.banks.contains_key(&key.0) && self.asked.contains(&key) {
                self.decoded.entry(key).or_insert(clip);
                self.used.entry(key).or_insert(self.requests);
            }
        }
    }

    /// Past `budget` bytes the clips asked for longest ago are dropped (a
    /// playing voice keeps its own reference; the next request decodes
    /// again). Returns how many.
    pub fn trim_clips(&mut self, budget: usize) -> usize {
        let bytes = |c: &Option<Clip>| c.as_ref().map_or(0, |c| c.samples.len() * size_of::<i16>());
        let mut total: usize = self.decoded.values().map(bytes).sum();
        if total <= budget {
            return 0;
        }
        let mut order: Vec<((u16, usize), u64)> = self
            .decoded
            .keys()
            .map(|k| (*k, self.used.get(k).copied().unwrap_or(0)))
            .collect();
        order.sort_by_key(|o| o.1);
        let mut dropped = 0;
        for (key, _) in order {
            if total <= budget {
                break;
            }
            if let Some(clip) = self.decoded.remove(&key) {
                total -= bytes(&clip);
                dropped += 1;
            }
            self.used.remove(&key);
        }
        dropped
    }

    /// Banks held and their bytes, sounds decoded and their bytes.
    pub fn census(&self) -> (usize, usize, usize, usize) {
        let bank_bytes = self.banks.values().map(|b| b.len()).sum();
        let clip_bytes = self
            .decoded
            .values()
            .flatten()
            .map(|c| c.samples.len() * size_of::<i16>())
            .sum();
        (self.banks.len(), bank_bytes, self.decoded.len(), clip_bytes)
    }

    /// Streams decoded on the caller's thread at their first play, and
    /// their total time (ms).
    pub fn main_decodes(&self) -> (u64, f64) {
        self.main_decodes
    }

    pub fn numbers(&self) -> Vec<u16> {
        let mut n: Vec<_> = self.banks.keys().copied().collect();
        n.sort_unstable();
        n
    }

    /// Resolves `id`; None when its bank is not loaded or the sound is
    /// outside it (the engine drops such requests).
    pub fn request(&mut self, id: u32) -> Result<Option<Request>, Box<dyn std::error::Error>> {
        self.take_warm();
        let (number, no) = ((id / 1000) as u16, (id % 1000) as usize);
        let Some(bytes) = self.banks.get(&number) else {
            return Ok(None);
        };
        let bank = scd::read(bytes)?;
        let Some(sound) = bank.sound(no)? else {
            return Ok(None);
        };
        // The layers this start plays: a normal sound's all; a random or
        // order sound's pick (FUN_1400c2910 / FUN_1400c3c40).
        let audio_list: Vec<u16> = match sound.kind {
            scd::Kind::Normal => sound.audio.clone(),
            scd::Kind::Random => {
                self.random ^= self.random << 13;
                self.random ^= self.random >> 17;
                self.random ^= self.random << 5;
                if self.random == 0 {
                    self.random = 0x9a31_9039;
                }
                let r = ((self.random & 0xffff) * 100) >> 16;
                let last = self.picks.get(&(number, no)).map(|&t| t as u16);
                let play = scd::pick_random(&sound.items, r, last);
                if let Some(&first) = play.first() {
                    self.picks
                        .insert((number, no), i32::from(sound.items[first].track));
                }
                play.iter().filter_map(|&i| sound.items[i].audio).collect()
            }
            scd::Kind::Order => {
                let last = self.picks.get(&(number, no)).map(|&i| i as usize);
                let (play, next) = scd::pick_order(&sound.items, last);
                self.picks.insert((number, no), next as i32);
                play.iter().filter_map(|&i| sound.items[i].audio).collect()
            }
            scd::Kind::Silent => Vec::new(),
        };
        let mut layers = Vec::new();
        self.requests += 1;
        for &audio in &audio_list {
            self.used.insert((number, audio as usize), self.requests);
            let decoded = match self.decoded.entry((number, audio as usize)) {
                std::collections::hash_map::Entry::Occupied(e) => e.into_mut(),
                std::collections::hash_map::Entry::Vacant(e) => {
                    let started = std::time::Instant::now();
                    let ahead = self.ahead.remove(&(number, audio as usize));
                    let clip = match ahead.and_then(|job| job.join().ok()) {
                        Some(clip) => clip?,
                        None => {
                            self.main_decodes.0 += 1;
                            decode_clip(bytes, audio as usize)?
                        }
                    };
                    // (A wait for a stream decoded ahead counts here too.)
                    self.main_decodes.1 += started.elapsed().as_secs_f64() * 1e3;
                    e.insert(clip)
                }
            };
            if let Some(clip) = decoded {
                let mut clip = clip.clone();
                if !sound.looped {
                    clip.loop_frames = None;
                }
                clip.bus = sound.bus;
                layers.push(clip);
            }
        }
        Ok(Some(Request {
            layers,
            volume: unplaced_gain(sound.volume, sound.bus, sound.music()),
            raw: sound.volume,
            looped: sound.looped,
            bus: sound.bus,
            music: sound.music(),
        }))
    }
}

/// A decoded music clip with its level and decode statistics.
pub struct Music {
    pub clip: audio::Clip,
    pub volume: f32,
    pub stats: serde_json::Value,
}

/// Decodes a music SCD (sound 0, codec 6) with level statistics.
pub fn decode_music(bytes: Vec<u8>) -> Result<Music, String> {
    let started = std::time::Instant::now();
    let bank = data::scd::read(&bytes).map_err(|e| e.to_string())?;
    let sound = bank
        .sound(0)
        .map_err(|e| e.to_string())?
        .ok_or("music sound absent")?;
    let audio = *sound.audio.first().ok_or("music audio absent")?;
    let pcm = bank
        .decode(audio as usize)
        .map_err(|e| e.to_string())?
        .ok_or("empty music stream")?;
    let ch = pcm.channels as usize;
    let mut peak = vec![0i32; ch];
    let mut energy = vec![0f64; ch];
    for (i, &v) in pcm.samples.iter().enumerate() {
        peak[i % ch] = peak[i % ch].max((v as i32).abs());
        energy[i % ch] += (v as f64) * (v as f64);
    }
    let frames = pcm.frames();
    let rms: Vec<f64> = energy
        .iter()
        .map(|e| (e / frames.max(1) as f64).sqrt())
        .collect();
    let stats = serde_json::json!({"channels":ch,"rate":pcm.rate,"frames":frames,
        "loop":[pcm.loop_start,pcm.loop_end],"looped":sound.looped,"volume":sound.volume,
        "peak":peak,"rms":rms,"decode_ms":started.elapsed().as_millis() as u64});
    Ok(Music {
        clip: audio::Clip {
            channels: pcm.channels,
            rate: pcm.rate,
            loop_frames: sound.looped.then_some((pcm.loop_start, pcm.loop_end)),
            samples: pcm.samples.into(),
            bus: sound.bus,
        },
        volume: sound.volume,
        stats,
    })
}

/// Where a background music decode leaves its result.
pub type MusicSlot = std::sync::Arc<std::sync::Mutex<Option<Result<Music, String>>>>;

/// Decodes `bytes` on its own thread (the exe streams; a whole-track
/// decode takes about a second here).
pub fn decode_music_in_background(bytes: Vec<u8>) -> MusicSlot {
    let slot = MusicSlot::default();
    let out = slot.clone();
    std::thread::spawn(move || {
        let decoded = decode_music(bytes);
        if let Ok(mut r) = out.lock() {
            *r = Some(decoded);
        }
    });
    slot
}

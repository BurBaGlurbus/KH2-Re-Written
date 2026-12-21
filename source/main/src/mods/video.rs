//! Code mods' videos (host API 1.19: `video_open`, `video_open_game`): a
//! file of the mod's own or one of the game's movies, decoded by the
//! `movie` part on its own thread, its pictures put on one of the mod's
//! textures by whichever presentation draws the mods' HUD and its sound
//! mixed with the mods' streams. One list for the field and the screens
//! outside it, so a video goes on across a screen's change.
//! [rewrite design: the original has no mods]

use code_mods::frame::{FileSource, VideoOp, VideoView};
use data::probe_source::ProbeSource;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, TryRecvError};
use std::sync::{Arc, Mutex};

/// A mod's own file as the decoder reads it.
struct Bytes(Arc<Vec<u8>>);

impl movie::Source for Bytes {
    fn len(&self) -> u64 {
        self.0.len() as u64
    }

    fn read_at(&mut self, offset: u64, buf: &mut [u8]) -> std::io::Result<usize> {
        let from = usize::try_from(offset)
            .unwrap_or(usize::MAX)
            .min(self.0.len());
        let n = buf.len().min(self.0.len() - from);
        buf[..n].copy_from_slice(&self.0[from..from + n]);
        Ok(n)
    }
}

enum Playing {
    /// Being opened on its thread.
    Opening(Receiver<Result<movie::Movie, String>>),
    Open(movie::Movie),
    /// Could not be opened, or stopped with an error.
    Failed,
}

struct Video {
    slot: usize,
    id: u32,
    texture: u32,
    gain: f32,
    playing: Playing,
    ended: bool,
    /// The newest picture (BGRA rows, alpha full) and its number.
    picture: Arc<Vec<u8>>,
    serial: u64,
    ms: u32,
}

/// A video's sound for the mixer: mod, video, gain and the source.
type Sound = (usize, u32, f32, Box<dyn FnMut(&mut [f32]) + Send>);

static VIDEOS: Mutex<Vec<Video>> = Mutex::new(Vec::new());
static SOUNDS: Mutex<Vec<Sound>> = Mutex::new(Vec::new());
/// Counts the mixer's pulls of the videos' sound (`mix`).
static PULLS: AtomicU64 = AtomicU64::new(0);
static PULLS_SEEN: AtomicU64 = AtomicU64::new(0);

/// One of the mods' videos for a presentation: its mod and texture, its
/// size, and its newest picture with its number.
pub struct Picture {
    pub slot: usize,
    pub texture: u32,
    pub size: [u32; 2],
    pub bgra: Arc<Vec<u8>>,
    pub serial: u64,
}

fn open(source: Option<Arc<ProbeSource>>, from: FileSource) -> Playing {
    let (tx, rx) = std::sync::mpsc::channel();
    let spawned = std::thread::Builder::new()
        .name("mod video open".into())
        .spawn(move || {
            let opened = match from {
                FileSource::Asset(bytes) => {
                    movie::Movie::open(Box::new(Bytes(bytes))).map_err(|e| e.to_string())
                }
                FileSource::Game(name) => match source {
                    Some(s) => crate::movie_player::open(&s, &name).map_err(|e| e.to_string()),
                    None => Err("the game's files are not open here".into()),
                },
            };
            let _ = tx.send(opened);
        });
    match spawned {
        Ok(_) => Playing::Opening(rx),
        Err(_) => Playing::Failed,
    }
}

/// A video's decoder ends on a thread of its own (its `drop` waits for the
/// decoding thread).
fn close(v: Video) {
    if let Ok(mut s) = SOUNDS.lock() {
        s.retain(|x| (x.0, x.1) != (v.slot, v.id));
    }
    let _ = std::thread::Builder::new()
        .name("mod video close".into())
        .spawn(move || drop(v));
}

/// The mods' asks of a tick. `source`: the game's files, where the screen
/// has them (the field).
pub fn ops(source: Option<&Arc<ProbeSource>>, ops: Vec<(usize, VideoOp)>) {
    if ops.is_empty() {
        return;
    }
    let Ok(mut videos) = VIDEOS.lock() else {
        return;
    };
    for (slot, op) in ops {
        match op {
            VideoOp::Open {
                id,
                texture,
                source: from,
                gain,
            } => {
                let game = matches!(from, FileSource::Game(_));
                eprintln!(
                    "Code mods: video {id} of mod {slot} opens ({}).",
                    if game {
                        "a movie of the game's"
                    } else {
                        "a file of the mod's"
                    }
                );
                videos.push(Video {
                    slot,
                    id,
                    texture,
                    gain,
                    playing: open(source.cloned(), from),
                    ended: false,
                    picture: Arc::new(Vec::new()),
                    serial: 0,
                    ms: 0,
                });
            }
            VideoOp::Close(id) => {
                if let Some(i) = videos.iter().position(|v| (v.slot, v.id) == (slot, id)) {
                    close(videos.swap_remove(i));
                }
            }
        }
    }
}

/// The videos of the mods in `slots` end (None: every mod's).
pub fn drop_mods(slots: Option<&[usize]>) {
    let Ok(mut videos) = VIDEOS.lock() else {
        return;
    };
    let mut i = 0;
    while i < videos.len() {
        if slots.is_none_or(|s| s.contains(&videos[i].slot)) {
            close(videos.swap_remove(i));
        } else {
            i += 1;
        }
    }
}

/// Once a mods' tick: videos that opened start, the newest pictures are
/// taken, ended ones are marked. What the mods read of them.
pub fn tick() -> Arc<Vec<VideoView>> {
    let Ok(mut videos) = VIDEOS.lock() else {
        return Arc::default();
    };
    if videos.is_empty() {
        return Arc::default();
    }
    // No mixer pulls the sound (no output, or another stream holds it):
    // the videos' clocks are moved on here, a tick's worth, unheard.
    let pulls = PULLS.load(Ordering::Relaxed);
    if PULLS_SEEN.swap(pulls, Ordering::Relaxed) == pulls
        && let Ok(mut sounds) = SOUNDS.lock()
    {
        let mut scratch = [0f32; 1600];
        for s in sounds.iter_mut() {
            (s.3)(&mut scratch);
        }
    }
    for v in videos.iter_mut() {
        if let Playing::Opening(rx) = &v.playing {
            match rx.try_recv() {
                Ok(Ok(m)) => {
                    eprintln!(
                        "Code mods: video {} of mod {} plays ({}x{}).",
                        v.id, v.slot, m.format.width, m.format.height
                    );
                    if let Ok(mut s) = SOUNDS.lock() {
                        s.push((v.slot, v.id, v.gain, Box::new(m.sound())));
                    }
                    v.playing = Playing::Open(m);
                }
                Ok(Err(why)) => {
                    eprintln!(
                        "Code mods: video {} of mod {} cannot be played: {why}.",
                        v.id, v.slot
                    );
                    v.playing = Playing::Failed;
                }
                Err(TryRecvError::Empty) => {}
                Err(TryRecvError::Disconnected) => v.playing = Playing::Failed,
            }
        }
        let Playing::Open(m) = &v.playing else {
            continue;
        };
        if let Some(p) = m.picture() {
            let mut bgra = p.bgra;
            // (The decoder leaves the fourth byte as it comes.)
            for a in bgra.iter_mut().skip(3).step_by(4) {
                *a = 255;
            }
            v.picture = Arc::new(bgra);
            v.serial += 1;
        }
        if !v.ended {
            v.ms = (m.clock() * 1000.) as u32;
        }
        if let Some(why) = m.error() {
            eprintln!(
                "Code mods: video {} of mod {} stopped: {why}.",
                v.id, v.slot
            );
            v.playing = Playing::Failed;
        } else if m.finished() && !v.ended {
            v.ended = true;
            if let Ok(mut s) = SOUNDS.lock() {
                s.retain(|x| (x.0, x.1) != (v.slot, v.id));
            }
        }
    }
    Arc::new(
        videos
            .iter()
            .filter_map(|v| {
                let (state, size) = match &v.playing {
                    Playing::Opening(_) => return None,
                    Playing::Failed => (-4, [0, 0]),
                    Playing::Open(m) => (
                        if v.ended { 2 } else { 1 },
                        [m.format.width, m.format.height],
                    ),
                };
                Some(VideoView {
                    slot: v.slot,
                    id: v.id,
                    state,
                    width: size[0],
                    height: size[1],
                    ms: v.ms,
                })
            })
            .collect(),
    )
}

/// The videos that have a picture, for a presentation.
pub fn pictures() -> Vec<Picture> {
    let Ok(videos) = VIDEOS.lock() else {
        return Vec::new();
    };
    videos
        .iter()
        .filter_map(|v| {
            let Playing::Open(m) = &v.playing else {
                return None;
            };
            let size = [m.format.width, m.format.height];
            (v.serial > 0 && v.picture.len() == (size[0] * size[1] * 4) as usize).then(|| Picture {
                slot: v.slot,
                texture: v.texture,
                size,
                bgra: v.picture.clone(),
                serial: v.serial,
            })
        })
        .collect()
}

/// The videos' sound, added to `out` (interleaved stereo at the mixer's
/// rate): called by the mods' stream on the output's thread.
pub fn mix(out: &mut [f32], scratch: &mut Vec<f32>) {
    PULLS.fetch_add(1, Ordering::Relaxed);
    let Ok(mut sounds) = SOUNDS.try_lock() else {
        return;
    };
    for (_, _, gain, source) in sounds.iter_mut() {
        scratch.clear();
        scratch.resize(out.len(), 0.);
        source(scratch);
        for (o, s) in out.iter_mut().zip(scratch.iter()) {
            *o += s * *gain;
        }
    }
}

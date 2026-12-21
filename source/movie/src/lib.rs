//! Pre-rendered movies: decodes an MP4 (H.264 video, AAC audio) read through
//! a [`Source`] on a worker thread, and hands out BGRA frames by time and the
//! sound as stereo samples at the mixer's rate.
//!
//! The original plays its movies through `Axa::CCipherMovie` (vtable
//! 0x1405ae6d0), which decodes the deciphered stream with the system's own
//! Media Foundation; here the same decoders are used (Windows only). The
//! cipher itself is `data::movie_cipher`.
use std::{
    collections::VecDeque,
    io,
    sync::{
        Arc, Condvar, Mutex,
        atomic::{AtomicBool, AtomicU64, Ordering},
    },
};

#[cfg(windows)]
mod windows_decoder;

/// The rate the sound is delivered at (the mixer's).
pub const RATE: u32 = 48_000;
/// Decoded pictures kept ahead of the clock.
#[cfg_attr(not(windows), allow(dead_code))] // only the Windows decoder feeds the player
const FRAMES_AHEAD: usize = 6;

/// Random access to a movie file's plain bytes.
pub trait Source: Send + 'static {
    fn len(&self) -> u64;
    fn read_at(&mut self, offset: u64, buf: &mut [u8]) -> io::Result<usize>;
    fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

/// One decoded picture: rows of BGRA, top row first.
pub struct Frame {
    /// Presentation time in seconds.
    pub time: f64,
    pub bgra: Vec<u8>,
}

#[derive(Default)]
struct Pictures {
    queue: VecDeque<Frame>,
    ended: bool,
}

/// What the decoder thread and the player share.
pub(crate) struct Shared {
    pictures: Mutex<Pictures>,
    room: Condvar,
    /// Interleaved stereo i16 at `RATE`, not yet played.
    sound: Mutex<VecDeque<i16>>,
    sound_ended: AtomicBool,
    /// Stereo frames handed to the output so far: the movie's clock.
    played: AtomicU64,
    stop: AtomicBool,
    pub(crate) has_sound: AtomicBool,
    error: Mutex<Option<String>>,
}

impl Shared {
    fn new() -> Self {
        Self {
            pictures: Mutex::default(),
            room: Condvar::new(),
            sound: Mutex::default(),
            sound_ended: AtomicBool::new(false),
            played: AtomicU64::new(0),
            stop: AtomicBool::new(false),
            has_sound: AtomicBool::new(false),
            error: Mutex::new(None),
        }
    }

    /// Queues a picture, waiting while the queue is full. False once the
    /// player has stopped.
    #[cfg_attr(not(windows), allow(dead_code))] // only the Windows decoder feeds the player
    pub(crate) fn push_picture(&self, frame: Frame) -> bool {
        let Ok(mut p) = self.pictures.lock() else {
            return false;
        };
        while p.queue.len() >= FRAMES_AHEAD && !self.stop.load(Ordering::Relaxed) {
            p = match self
                .room
                .wait_timeout(p, std::time::Duration::from_millis(50))
            {
                Ok((p, _)) => p,
                Err(_) => return false,
            };
        }
        if self.stop.load(Ordering::Relaxed) {
            return false;
        }
        p.queue.push_back(frame);
        true
    }

    #[cfg_attr(not(windows), allow(dead_code))] // only the Windows decoder feeds the player
    pub(crate) fn push_sound(&self, samples: &[i16]) {
        if let Ok(mut s) = self.sound.lock() {
            s.extend(samples.iter().copied());
        }
    }

    pub(crate) fn end(&self, error: Option<String>) {
        if let Ok(mut p) = self.pictures.lock() {
            p.ended = true;
        }
        self.sound_ended.store(true, Ordering::Relaxed);
        if let (Some(e), Ok(mut slot)) = (error, self.error.lock()) {
            *slot = Some(e);
        }
    }

    #[cfg_attr(not(windows), allow(dead_code))] // only the Windows decoder feeds the player
    pub(crate) fn stopped(&self) -> bool {
        self.stop.load(Ordering::Relaxed)
    }
}

/// The picture size and the frame rate, known once the stream is open.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Format {
    pub width: u32,
    pub height: u32,
    pub fps: f64,
}

/// A playing movie.
pub struct Movie {
    shared: Arc<Shared>,
    pub format: Format,
    /// The clock when there is no sound: seconds of wall time.
    started: std::time::Instant,
    /// The seconds the clock has gone by wall time, with no sound to go
    /// by, and when the stretch it is in began (None: the sound leads).
    sound_over: std::sync::Mutex<(f64, Option<std::time::Instant>)>,
    thread: Option<std::thread::JoinHandle<()>>,
}

impl Movie {
    /// Opens `source` and starts decoding. Fails at once when the stream is
    /// not a playable movie (or on systems without the decoder).
    pub fn open(source: Box<dyn Source>) -> io::Result<Self> {
        let shared = Arc::new(Shared::new());
        let (tx, rx) = std::sync::mpsc::channel();
        let worker = shared.clone();
        let thread = std::thread::Builder::new()
            .name("movie".into())
            .spawn(move || run(source, worker, tx))?;
        let format = rx
            .recv()
            .map_err(|_| io::Error::other("movie decoder stopped"))??;
        Ok(Self {
            shared,
            format,
            started: std::time::Instant::now(),
            sound_over: std::sync::Mutex::new((0., None)),
            thread: Some(thread),
        })
    }

    /// Seconds into the movie: the sound played so far, or wall time for a
    /// movie with no sound. A movie whose sound is shorter than its
    /// pictures goes on by wall time while there is no sound to go by:
    /// the sound is played out and either the file is at its end or the
    /// decoder waits with a full queue of pictures (it reads no further
    /// until one is shown, so no sound can come). The sound's clock stands
    /// still there, and the pictures left would never come due.
    pub fn clock(&self) -> f64 {
        if self.shared.has_sound.load(Ordering::Relaxed) {
            let played = self.shared.played.load(Ordering::Relaxed) as f64 / f64::from(RATE);
            let Ok(mut over) = self.sound_over.lock() else {
                return played;
            };
            let no_sound = self.shared.sound.lock().map_or(true, |s| s.is_empty())
                && (self.shared.sound_ended.load(Ordering::Relaxed)
                    || self
                        .shared
                        .pictures
                        .lock()
                        .map_or(true, |p| p.queue.len() >= FRAMES_AHEAD));
            match (no_sound, over.1) {
                (true, Some(since)) => played + over.0 + since.elapsed().as_secs_f64(),
                (true, None) => {
                    over.1 = Some(std::time::Instant::now());
                    played + over.0
                }
                (false, Some(since)) => {
                    over.0 += since.elapsed().as_secs_f64();
                    over.1 = None;
                    played + over.0
                }
                (false, None) => played + over.0,
            }
        } else {
            self.started.elapsed().as_secs_f64()
        }
    }

    /// The newest picture due at the clock, dropping older ones; None while
    /// the current one is still shown.
    pub fn picture(&self) -> Option<Frame> {
        let now = self.clock();
        let mut p = self.shared.pictures.lock().ok()?;
        let mut due = None;
        while p.queue.front().is_some_and(|f| f.time <= now) {
            due = p.queue.pop_front();
        }
        if due.is_some() {
            self.shared.room.notify_all();
        }
        due
    }

    /// True once every picture and sample has been shown and played.
    pub fn finished(&self) -> bool {
        let pictures_done = self
            .shared
            .pictures
            .lock()
            .map_or(true, |p| p.ended && p.queue.is_empty());
        let sound_done = !self.shared.has_sound.load(Ordering::Relaxed)
            || (self.shared.sound_ended.load(Ordering::Relaxed)
                && self.shared.sound.lock().map_or(true, |s| s.is_empty()));
        pictures_done && sound_done
    }

    /// Why decoding stopped early, if it did.
    pub fn error(&self) -> Option<String> {
        self.shared.error.lock().ok().and_then(|e| e.clone())
    }

    /// A sound source for the mixer: fills interleaved stereo f32 (-1..1)
    /// and advances the clock by what it hands out. Silence while the
    /// decoder is behind keeps the clock still.
    pub fn sound(&self) -> impl FnMut(&mut [f32]) + Send + 'static {
        let shared = self.shared.clone();
        move |out: &mut [f32]| {
            let Ok(mut s) = shared.sound.lock() else {
                out.fill(0.);
                return;
            };
            let n = out.len().min(s.len()) & !1;
            for (o, v) in out.iter_mut().zip(s.drain(..n)) {
                *o = f32::from(v) / 32768.;
            }
            out[n..].fill(0.);
            shared.played.fetch_add(n as u64 / 2, Ordering::Relaxed);
        }
    }
}

impl Drop for Movie {
    fn drop(&mut self) {
        self.shared.stop.store(true, Ordering::Relaxed);
        self.shared.room.notify_all();
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

#[cfg(windows)]
fn run(
    source: Box<dyn Source>,
    shared: Arc<Shared>,
    format: std::sync::mpsc::Sender<io::Result<Format>>,
) {
    windows_decoder::run(source, shared, format);
}

#[cfg(not(windows))]
fn run(
    _source: Box<dyn Source>,
    shared: Arc<Shared>,
    format: std::sync::mpsc::Sender<io::Result<Format>>,
) {
    shared.end(None);
    let _ = format.send(Err(io::Error::new(
        io::ErrorKind::Unsupported,
        "movies play only on Windows (Media Foundation)",
    )));
}

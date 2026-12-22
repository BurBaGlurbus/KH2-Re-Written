//! `KH2RW_STORY_SPEED=<n>` [Test aid]: an unattended test runs faster than
//! real time. Every frame is one simulation tick and the frames come `n`
//! times as fast (`max`: as fast as the PC draws them; `1`: the same rule at
//! the original's rate). Only the time between ticks shrinks: what a tick
//! does is the same.
//!
//! What goes by the sound's clock goes by the ticks then too: no device is
//! opened, and each frame every open output renders one tick's worth of
//! samples and drops them ([`advance`]).
//!
//! What waits on a worker thread takes real time whatever the ticks do.
//! While the game waits for one ([`Worker`], or a held screen) the frames
//! come at the original's rate, so the work takes no more ticks than in play.
//!
//! Without the variable nothing here does anything.
use std::sync::{
    Mutex, OnceLock,
    atomic::{AtomicU32, AtomicU64, Ordering},
};

/// How fast the test runs.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Speed {
    /// This many times real time.
    Times(f64),
    /// No cap.
    Max,
}

fn parse(text: &str) -> Option<Speed> {
    let text = text.trim();
    if text.eq_ignore_ascii_case("max") {
        return Some(Speed::Max);
    }
    let n: f64 = text.parse().ok()?;
    (n.is_finite() && n > 0.).then_some(Speed::Times(n))
}

/// The speed asked for, read once; `None` in every normal run.
pub fn speed() -> Option<Speed> {
    static SPEED: OnceLock<Option<Speed>> = OnceLock::new();
    *SPEED.get_or_init(|| parse(&std::env::var("KH2RW_STORY_SPEED").ok()?))
}

pub fn on() -> bool {
    speed().is_some()
}

/// Workers the game is waiting for.
static WORKERS: AtomicU32 = AtomicU32::new(0);

/// Counted from its making until it is dropped: move it into the worker.
pub struct Worker(());

impl Worker {
    pub fn start() -> Self {
        WORKERS.fetch_add(1, Ordering::Relaxed);
        Self(())
    }
}

impl Drop for Worker {
    fn drop(&mut self) {
        WORKERS.fetch_sub(1, Ordering::Relaxed);
    }
}

/// Whether a [`Worker`] is at work.
pub fn working() -> bool {
    WORKERS.load(Ordering::Relaxed) > 0
}

type Fill = Box<dyn FnMut(&mut [i16]) + Send>;

/// The open outputs, in place of the device.
static FEEDS: Mutex<Vec<(u64, Fill)>> = Mutex::new(Vec::new());

/// An output's place among the feeds; dropping it takes it out.
pub(crate) struct Feed(u64);

impl Feed {
    pub(crate) fn open(fill: impl FnMut(&mut [i16]) + Send + 'static) -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let id = NEXT.fetch_add(1, Ordering::Relaxed);
        feeds().push((id, Box::new(fill)));
        Self(id)
    }
}

impl Drop for Feed {
    fn drop(&mut self) {
        // (The fill goes after the list is free: it may own the mixer.)
        let gone = {
            let mut feeds = feeds();
            let at = feeds.iter().position(|(id, _)| *id == self.0);
            at.map(|i| feeds.swap_remove(i))
        };
        drop(gone);
    }
}

fn feeds() -> std::sync::MutexGuard<'static, Vec<(u64, Fill)>> {
    FEEDS.lock().unwrap_or_else(|e| e.into_inner())
}

/// One tick's sound (a 60th of a second) from every open output.
pub fn advance() {
    let mut buffer = [0i16; crate::RATE as usize / 60 * 2];
    for (_, fill) in feeds().iter_mut() {
        fill(&mut buffer);
    }
}

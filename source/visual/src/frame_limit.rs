//! A frame cap. The main app sleeps at the very end of each update until the
//! next frame is due, so winit reads the input that arrived during the wait
//! just before the next update starts. Deadlines advance by whole intervals,
//! so the average rate holds the cap exactly; a late frame moves the schedule
//! instead of bunching up the frames after it.
//!
//! While frames arrive on the tick's interval, each one runs exactly one
//! simulation tick, as the original's frame loop does: scheduling jitter would
//! otherwise show as frames of none and of two ticks. The clock stays within
//! `TICK_LOCK` of real time; past that it catches up by the real time passed.
//!
//! A test faster than real time (`audio::test_pace`) goes by neither: every
//! frame is one tick, and the frames come as fast as it asks.
use audio::test_pace::{self, Speed};
use bevy::prelude::*;
use bevy::time::TimeUpdateStrategy;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

/// How far the clock may run from real time while frames hold one tick each.
const TICK_LOCK: Duration = Duration::from_millis(4);

/// The original's frame rate: one simulation tick per frame.
pub const ORIGINAL_FPS: u16 = 60;

#[derive(Resource, Default)]
pub struct FrameLimit {
    /// Frames per second to hold; None or 0 = no limit.
    pub fps: Option<u16>,
    next: Option<Instant>,
    /// How long the last frame slept for the cap (for the `--perf` record:
    /// a frame's busy time is its length minus this).
    pub slept: Duration,
}

impl FrameLimit {
    pub fn new(fps: u16) -> Self {
        Self {
            fps: Some(fps),
            next: None,
            slept: Duration::ZERO,
        }
    }
}

/// Runs after every other system of the app's `Last` schedule.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct FrameLimitSet;

pub struct FrameLimitPlugin;

impl Plugin for FrameLimitPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<FrameLimit>()
            .add_systems(Last, (wait, lock_ticks).chain().in_set(FrameLimitSet));
        if test_pace::on() {
            // (The unfocused window's updates come 60 times a second at most
            // otherwise.)
            app.insert_resource(bevy::winit::WinitSettings::continuous());
        }
    }
}

/// When the frame after one ending at `now` is due, given the schedule's
/// `next` deadline: the deadline itself while it is ahead or less than one
/// interval behind, otherwise `now` (the schedule restarts).
fn due(next: Option<Instant>, now: Instant, interval: Duration) -> Instant {
    match next {
        Some(at) if at + interval > now => at,
        _ => now,
    }
}

/// The game waits on real time for something outside the ticks (a part's or
/// an area's decode under the black screen): set each frame by the host.
static HELD: AtomicBool = AtomicBool::new(false);

/// Whether a test faster than real time keeps the original's rate for now.
pub fn hold_real(held: bool) {
    HELD.store(held, Ordering::Relaxed);
}

/// Whether the frames come at the original's rate for a wait just now.
pub(crate) fn held() -> bool {
    HELD.load(Ordering::Relaxed) || test_pace::working()
}

/// The time from one frame to the next (None: no cap).
fn interval(fps: Option<u16>) -> Option<Duration> {
    let rate = match test_pace::speed() {
        Some(_) if held() => ORIGINAL_FPS.into(),
        Some(Speed::Max) => return None,
        Some(Speed::Times(n)) => f64::from(ORIGINAL_FPS) * n,
        None => fps.filter(|&f| f > 0)?.into(),
    };
    Some(Duration::from_secs_f64(1. / rate))
}

fn wait(mut limit: ResMut<FrameLimit>) {
    if test_pace::on() {
        test_pace::advance();
    }
    let Some(interval) = interval(limit.fps) else {
        limit.next = None;
        limit.slept = Duration::ZERO;
        return;
    };
    let at = due(limit.next, Instant::now(), interval);
    // A wake a little late stays on the schedule, so nothing here spins.
    let left = at.saturating_duration_since(Instant::now());
    let slept_from = Instant::now();
    if !left.is_zero() {
        std::thread::sleep(left);
    }
    limit.slept = slept_from.elapsed();
    limit.next = Some(at + interval);
}

/// Whether the next frame, starting at `now`, is a tick after the clock's
/// `last` update, within `TICK_LOCK`.
fn on_tick(last: Instant, tick: Duration, now: Instant) -> bool {
    let next = last + tick;
    now.saturating_duration_since(next) < TICK_LOCK
        && next.saturating_duration_since(now) < TICK_LOCK
}

/// Sets how the next frame's clock advances: by one tick, or to real time.
fn lock_ticks(
    real: Option<Res<Time<Real>>>,
    fixed: Option<Res<Time<Fixed>>>,
    strategy: Option<ResMut<TimeUpdateStrategy>>,
) {
    let (Some(real), Some(fixed), Some(mut strategy)) = (real, fixed, strategy) else {
        return;
    };
    let tick = fixed.timestep();
    let locked = test_pace::on()
        || real
            .last_update()
            .is_some_and(|last| on_tick(last, tick, Instant::now()));
    *strategy = if locked {
        TimeUpdateStrategy::ManualDuration(tick)
    } else {
        TimeUpdateStrategy::Automatic
    };
}

/// A rate for a picture that moves every frame on a display of `display`
/// frames a second: the display's rate divided by 1 to 4, the fastest whose
/// frame time holds `busy` (seconds a frame's work takes, without the cap's
/// sleep) with room (x1.15), so the frames come on an even beat of the
/// display rather than on one refresh and then two in turn, which reads as
/// judder. A faster one is taken back only with more room (x1.4), so it
/// does not flap. Never under 30. `step` is the divisor kept between calls.
/// [rewrite design, from Mythril Studio's views]
pub fn even_rate(display: u32, busy: f32, step: &mut u32) -> u32 {
    let fits = |d: u32, room: f32| d as f32 / display as f32 >= busy * room;
    let slowest = (1..=4).filter(|d| display / d >= 30).max().unwrap_or(1);
    *step = (*step).clamp(1, slowest);
    while *step < slowest && !fits(*step, 1.15) {
        *step += 1;
    }
    while *step > 1 && fits(*step - 1, 1.4) {
        *step -= 1;
    }
    (display / *step).max(30)
}

//! [Test aid] What a test faster than real time (`audio::test_pace`) draws:
//! ten pictures a second, not one for each tick. Windows shows a covered or
//! unfocused window at the monitor's rate or less, and a frame that waits
//! for it holds the ticks to that rate. The other frames leave the window
//! out of the renderer: the cameras that draw to it have no target there,
//! so nothing is drawn and nothing waited for. The game's own systems run
//! every frame as ever; the renderer gets their picture of the world every
//! other frame ([`every_other`]).
//!
//! A frame a capture is taken of is always drawn, and so is every frame
//! while the game keeps the original's rate for a load.
//!
//! It also says every ten seconds how the frames went (`test pace:`).
use bevy::prelude::*;
use bevy::render::pipelined_rendering::RenderExtractApp;
use bevy::render::view::screenshot::Screenshot;
use bevy::render::view::window::{ExtractedWindows, create_surfaces, prepare_windows};
use bevy::render::{Extract, ExtractSchedule, Render, RenderApp};
use bevy::time::TimeSender;
use std::time::{Duration, Instant};

/// The time between two pictures.
const EVERY: Duration = Duration::from_millis(100);
/// The time between two lines of the log.
const REPORT: Duration = Duration::from_secs(10);
/// A frame this long is counted as slow.
const SLOW: Duration = Duration::from_millis(40);

/// Whether this frame is drawn.
#[derive(Resource, Default)]
struct Drawn {
    now: bool,
    last: Option<Instant>,
}

fn choose(mut drawn: ResMut<Drawn>, captures: Extract<Query<(), With<Screenshot>>>) {
    let due = drawn.last.is_none_or(|last| last.elapsed() >= EVERY);
    drawn.now = due || super::frame_limit::held() || !captures.is_empty();
    if drawn.now {
        drawn.last = Some(Instant::now());
    }
}

/// Hands the world to the renderer every other frame while the test runs
/// free. (Not more seldom: what tells it of a changed asset or a removed
/// part is kept for two frames.) The game's per-frame uploads of the frames
/// between are lost, so a picture can show a part a frame old. The renderer
/// also sends the clock's time each frame; it is sent here for a frame it
/// does not get (the clock itself goes on by ticks).
fn every_other(app: &mut App) {
    let clock = app
        .get_sub_app(RenderApp)
        .and_then(|render| render.world().get_resource::<TimeSender>())
        .map(|sender| sender.0.clone());
    let Some(sub) = app.get_sub_app_mut(RenderExtractApp) else {
        return;
    };
    let Some(mut extract) = sub.take_extract() else {
        return;
    };
    let mut skipped = false;
    sub.set_extract(move |main, render| {
        skipped = !skipped && !super::frame_limit::held();
        if !skipped {
            extract(main, render);
        } else if let Some(clock) = &clock
            && clock.is_empty()
        {
            let _ = clock.try_send(Instant::now());
        }
    });
}

/// (The next extraction puts the window back.)
fn leave_out(drawn: Res<Drawn>, mut windows: ResMut<ExtractedWindows>) {
    if !drawn.now {
        windows.windows.clear();
    }
}

/// The frames since the last line: how many, how many of them held, the time
/// in the game's own systems and in the frames slower than [`SLOW`].
#[derive(Resource, Default)]
struct Pace {
    from: Option<Instant>,
    start: Option<Instant>,
    frames: u32,
    held: u32,
    systems: Duration,
    slow: u32,
    in_slow: Duration,
}

fn start(mut pace: ResMut<Pace>) {
    let now = Instant::now();
    if let Some(before) = pace.start.replace(now) {
        let took = now - before;
        if took >= SLOW {
            pace.slow += 1;
            pace.in_slow += took;
        }
    }
}

fn report(mut pace: ResMut<Pace>) {
    let from = *pace.from.get_or_insert_with(Instant::now);
    pace.frames += 1;
    pace.held += u32::from(super::frame_limit::held());
    let systems = pace.start.map_or(Duration::ZERO, |at| at.elapsed());
    pace.systems += systems;
    let took = from.elapsed();
    if took >= REPORT {
        eprintln!(
            "test pace: {} frames in {:.1} s ({:.1}x), {} held at 1x, {:.1} s in systems, {} slow frames {:.1} s",
            pace.frames,
            took.as_secs_f64(),
            f64::from(pace.frames) / took.as_secs_f64() / 60.,
            pace.held,
            pace.systems.as_secs_f64(),
            pace.slow,
            pace.in_slow.as_secs_f64(),
        );
        *pace = Pace {
            start: pace.start,
            ..default()
        };
    }
}

pub struct TestDrawPlugin;

impl Plugin for TestDrawPlugin {
    fn build(&self, app: &mut App) {
        if !audio::test_pace::on() {
            return;
        }
        app.init_resource::<Pace>()
            .add_systems(First, start)
            .add_systems(Last, report.before(super::frame_limit::FrameLimitSet));
        let Some(render) = app.get_sub_app_mut(RenderApp) else {
            return;
        };
        render
            .init_resource::<Drawn>()
            .add_systems(ExtractSchedule, choose)
            .add_systems(
                Render,
                leave_out.before(create_surfaces).before(prepare_windows),
            );
    }

    fn finish(&self, app: &mut App) {
        if audio::test_pace::on() {
            every_other(app);
        }
    }
}

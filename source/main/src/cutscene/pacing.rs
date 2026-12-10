//! How often an event is drawn and which frame each picture shows. The
//! event clock steps on the 60 Hz tick (two ticks an event frame); every
//! picture shows the event at its own moment between two ticks (the fixed
//! clock's overstep), so the motions, the script's moves and turns, the
//! camera, the fades and the subtitles move on every frame drawn.
//!
//! How fast is the Graphics page's Cutscene Frame Rate (the settings file,
//! read again when it changes): Monitor (the default) draws at the
//! display's refresh rate, as Mythril Studio's stage plays a game cutscene
//! (its views at the display's rate, divided so the frames come on an even
//! beat: `visual::frame_limit::even_rate`); Frame Rate holds the Frame Rate
//! setting's cap, as in the field; a number holds that rate. The original
//! holds 60; with the raw motions sampled between their stored poses
//! (`data::raw_motion`) a faster display shows the in-between poses.
//! [rewrite design]
//!
//! Aids: `KH2RW_EVENT_RATE=N` draws at N frames a second (an unattended
//! run keeps 60 without it or a settings file named by
//! `KH2RW_SETTINGS_FILE`); `KH2RW_EVENT_FPS=N` holds the picture between
//! N pictures a second (the Studio's "Cutscene frame rate");
//! `KH2RW_EVENT_FRAME_LOG=1` prints each drawn frame's event frame and
//! wall time (`event_drawn` lines), to see the pacing.
use super::{EVENT_FPS, Event, TICK_HZ, collide};
use bevy::prelude::*;
use std::path::PathBuf;
use std::time::{Duration, Instant, SystemTime};
use visual::frame_limit::{FrameLimit, ORIGINAL_FPS, even_rate};
use visual::settings::{CUTSCENE_DISPLAY, CUTSCENE_FRAME_RATE, Settings};

/// `KH2RW_EVENT_FPS=N`: the frame drawn holds between N pictures a second.
static EVENT_PICTURES: std::sync::LazyLock<Option<f32>> = std::sync::LazyLock::new(|| {
    let n: f32 = std::env::var("KH2RW_EVENT_FPS").ok()?.trim().parse().ok()?;
    (n >= 1.).then_some(n)
});

/// `KH2RW_EVENT_RATE=N`: draw at N frames a second; `display`: at the
/// display's rate, as an attended run does (0 here).
static EVENT_RATE: std::sync::LazyLock<Option<u16>> = std::sync::LazyLock::new(|| {
    let v = std::env::var("KH2RW_EVENT_RATE").ok()?;
    let v = v.trim();
    if v == "display" {
        return Some(0);
    }
    let n: u16 = v.parse().ok()?;
    (n >= 1).then_some(n)
});

/// The refresh rate of the monitor the window stands on, in whole hertz
/// (the monitor holding the window's middle; before the window has a place,
/// the primary monitor's), 30..360; 60 when none says.
fn display_rate(
    window: Option<&Window>,
    monitors: &Query<(&bevy::window::Monitor, Has<bevy::window::PrimaryMonitor>)>,
) -> u32 {
    let middle = window.and_then(|w| match w.position {
        WindowPosition::At(at) => Some(at + (w.physical_size() / 2).as_ivec2()),
        _ => None,
    });
    let holds = |m: &bevy::window::Monitor, p: IVec2| {
        let size = IVec2::new(m.physical_width as i32, m.physical_height as i32);
        p.cmpge(m.physical_position).all() && p.cmplt(m.physical_position + size).all()
    };
    let on = middle
        .and_then(|p| monitors.iter().find(|(m, _)| holds(m, p)))
        .or_else(|| monitors.iter().find(|(_, primary)| *primary));
    on.and_then(|(m, _)| m.refresh_rate_millihertz)
        .map_or(u32::from(ORIGINAL_FPS), |mhz| (mhz + 500) / 1000)
        .clamp(30, 360)
}

static FRAME_LOG: std::sync::LazyLock<bool> =
    std::sync::LazyLock::new(|| visual::env::is_set("KH2RW_EVENT_FRAME_LOG"));

/// Ticks of the event clock past the last one at this picture (0..1).
pub(super) fn ahead(fixed: &Time<Fixed>) -> f32 {
    fixed.overstep_fraction().clamp(0., 1.)
}

/// The event frame a picture shows: the clock's last tick and the part of a
/// tick since, held to `KH2RW_EVENT_FPS`'s pictures when that is set, and
/// no later than the event's end.
pub(super) fn drawn_frame(event: &Event, fixed: &Time<Fixed>) -> f32 {
    let frame = event.frame + ahead(fixed) * (EVENT_FPS / TICK_HZ as f32);
    let frame = match *EVENT_PICTURES {
        Some(n) => (frame * n / EVENT_FPS + 1e-3).floor() * EVENT_FPS / n,
        None => frame,
    };
    frame.min(event.timeline.end_frame.max(1) as f32)
}

/// Before the presenter: how far past the last tick the picture is, for the
/// objects the map collision moves (`collide::Grounds::ahead`).
pub(super) fn grounds_ahead(fixed: Res<Time<Fixed>>, mut grounds: ResMut<collide::Grounds>) {
    let ahead = if EVENT_PICTURES.is_some() {
        0.
    } else {
        ahead(&fixed)
    };
    if grounds.ahead != ahead {
        grounds.ahead = ahead;
    }
}

/// The player's Cutscene Frame Rate and Frame Rate, from the settings file
/// the rooms keep (`KH2RW_SETTINGS_FILE` first; an unattended run reads
/// none without it), read again when the file changes.
#[derive(Default)]
pub(super) struct Chosen {
    path: Option<PathBuf>,
    started: bool,
    modified: Option<SystemTime>,
    checked: Option<Instant>,
    settings: Option<Settings>,
}

impl Chosen {
    fn refresh(&mut self, unattended: bool) -> Option<&Settings> {
        if !self.started {
            self.started = true;
            self.path = std::env::var_os("KH2RW_SETTINGS_FILE")
                .map(PathBuf::from)
                .or_else(|| {
                    (!unattended)
                        .then(|| crate::launcher::install::data_dir().join("kh2fm-settings.json"))
                });
        }
        let path = self.path.as_ref()?;
        let now = Instant::now();
        if self
            .checked
            .is_none_or(|at| now - at >= Duration::from_millis(500))
        {
            self.checked = Some(now);
            let modified = std::fs::metadata(path).and_then(|m| m.modified()).ok();
            if self.settings.is_none() || modified != self.modified {
                self.modified = modified;
                self.settings = Some(Settings::load(path));
            }
        }
        self.settings.as_ref()
    }
}

/// The frame cap while the event plays (None: no cap): by the Cutscene
/// Frame Rate setting, Monitor being the refresh rate of the window's
/// monitor on an even beat (`even_rate`, from the frame's own work; the
/// Studio takes the fastest monitor's, which on a 60 Hz screen beside a
/// faster one made frames of uneven length); the original's 60 for an
/// unattended run, `KH2RW_EVENT_RATE` when set. Once the event is over the
/// cap goes back to the original's, for the part that follows.
#[allow(clippy::too_many_arguments)]
pub(super) fn rate(
    event: Res<Event>,
    fixed: Res<Time<Fixed>>,
    mut limit: ResMut<FrameLimit>,
    windows: Query<&Window, With<bevy::window::PrimaryWindow>>,
    monitors: Query<(&bevy::window::Monitor, Has<bevy::window::PrimaryMonitor>)>,
    mut last: Local<Option<std::time::Instant>>,
    mut busy: Local<f32>,
    mut step: Local<u32>,
    mut logged: Local<u64>,
    mut chosen: Local<Chosen>,
) {
    let now = std::time::Instant::now();
    let measured = last.map_or(0., |at| (now - at).as_secs_f32());
    *last = Some(now);
    // (A frame that waited on a load says nothing of the work.)
    if measured > 0. && measured < 0.25 {
        let work = (measured - limit.slept.as_secs_f32()).max(0.);
        *busy += (work - *busy) * (measured / 0.5).min(1.);
    }
    let display = display_rate(windows.single().ok(), &monitors);
    let settings = chosen.refresh(event.autoplay.is_some());
    let mut monitor = || Some(even_rate(display, *busy, &mut step) as u16);
    let fps = match (*EVENT_RATE, settings) {
        _ if event.finished => Some(ORIGINAL_FPS),
        (Some(n), _) if n > 0 => Some(n),
        (Some(_), _) => monitor(),
        (None, None) if event.autoplay.is_some() => Some(ORIGINAL_FPS),
        (None, None) => monitor(),
        (None, Some(s)) => match s.cutscene_rate {
            CUTSCENE_DISPLAY => monitor(),
            CUTSCENE_FRAME_RATE => s.frame_limit(),
            n => Some(n),
        },
    };
    if limit.fps != fps {
        limit.fps = fps;
    }
    if *FRAME_LOG {
        *logged += 1;
        eprintln!(
            "{}",
            serde_json::json!({"event":"event_drawn","n":*logged,"tick":event.tick,
                "frame":drawn_frame(&event, &fixed),"ms":measured * 1000.,
                "busy_ms":*busy * 1000.,"fps":fps,"display":display})
        );
    }
}

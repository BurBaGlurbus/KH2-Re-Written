//! One state machine per minigame. The host supplies what the object/action code
//! (not translated here) decides: pickups, hits, contacts, script messages and the
//! camera path samples. Each `step` returns the events of that frame.

use crate::pooh::formats::{BounceTuning, Course, RescueTuning, SliderTuning};
use crate::pooh::mission::{Mission, SIGNAL_CLEAR, ScoreRecord};
use crate::pooh::{Event, Game, Mode, PRIZE_POINTS};

/// The per-frame step multiplier the games scale by (DAT_140717480; 1.0 in the image).
pub const FRAME_STEP: f32 = 1.0;
/// DAT_140623a4c.
const HALF: f32 = 0.5;

// MiniGame vt+0x48 for the three classes: points = [10,5,1][kind] * count to counter
// 0. FUN_140543730 (Oarashi) always; FUN_140545b40 / FUN_140547ce0 only when the start
// argument is 2.
fn prize_points(m: &mut Mission, kind: u8, count: i32, always: bool, out: &mut Vec<Event>) {
    let Some(&p) = PRIZE_POINTS.get(kind as usize) else {
        return;
    };
    if always || m.mode == Mode::Free {
        m.add(0, p * count, out);
    }
}

// ---------------------------------------------------------------- A Blustery Rescue

/// MGOarashi's camera scroll along its TIAFPBIN path (+0x94 position, +0x9c speed).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Scroll {
    pub pos: f32,
    pub speed: f32,
    /// MCF2 +0x00.
    pub base: f32,
    /// +0x140: the scroll is held (cleared by message 0x1f0).
    pub held: bool,
}

/// DAT_1406016a8 / DAT_140623bc8 / DAT_140623bc0 * DAT_1406016ac.
const SCROLL_ACCEL: f32 = 4.0 / 3.0;
const SCROLL_MAX: f32 = 20.0;
const LOOK_AHEAD: f32 = 15.0 * 11.0;

impl Scroll {
    /// Where FUN_1405422b0 samples the path the second time.
    pub fn look_ahead(&self) -> f32 {
        self.base * LOOK_AHEAD + self.pos
    }

    // FUN_1405422b0 (scroll part): `here` / `ahead` are the second components of
    // FUN_140558490's samples at `pos` and `look_ahead()`; `len` is path +4.
    pub fn step(&mut self, here: f32, ahead: f32, dt: f32, len: i32) {
        if self.held {
            return;
        }
        if HALF <= ahead.abs() {
            if HALF < here.abs() && self.speed < SCROLL_MAX {
                self.speed += SCROLL_ACCEL;
            }
        } else if 0.0 < self.speed {
            self.speed -= SCROLL_ACCEL;
        }
        self.speed = self.speed.clamp(0.0, SCROLL_MAX);
        self.pos += (self.speed + 1.0) * self.base * dt * HALF;
        if len - 1 <= self.pos as i32 {
            self.pos = len as f32;
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct RescueInput {
    pub frames: i32,
    /// Prize kinds picked up this frame.
    pub prizes: Vec<u8>,
    /// A message the MGOarashi player handler got (FUN_14054a1e0 / FUN_14054a7f0).
    pub message: Option<u16>,
    pub here: f32,
    pub ahead: f32,
    pub path_len: i32,
}

pub struct BlusteryRescue {
    pub mission: Mission,
    pub scroll: Scroll,
}

impl BlusteryRescue {
    pub fn new(mission: Mission, tuning: RescueTuning) -> Self {
        BlusteryRescue {
            mission,
            scroll: Scroll {
                pos: 0.0,
                speed: 0.0,
                base: tuning.scroll,
                held: false,
            },
        }
    }

    pub fn begin(&mut self, saved: ScoreRecord) -> Vec<Event> {
        let mut out = Vec::new();
        self.mission.begin(saved, &mut out);
        out
    }

    pub fn step(&mut self, input: &RescueInput) -> Vec<Event> {
        let mut out = Vec::new();
        for &k in &input.prizes {
            prize_points(&mut self.mission, k, 1, true, &mut out);
        }
        match input.message {
            // FUN_14054a1e0: 0x1f0 drops the scroll hold and relinks the carried object.
            Some(0x1f0) => self.scroll.held = false,
            // 0x1f1: the rescue is done.
            Some(0x1f1) => {
                let start = out.len();
                out.push(Event::Signal {
                    signal: SIGNAL_CLEAR,
                    arg: 0,
                });
                self.mission.drain_from(&mut out, start);
            }
            _ => {}
        }
        let dt = FRAME_STEP * input.frames as f32;
        self.scroll
            .step(input.here, input.ahead, dt, input.path_len);
        self.mission.tick(input.frames, &mut out);
        out
    }
}

// --------------------------------------------------------------------- Hunny Slider

#[derive(Clone, Debug, Default, PartialEq)]
pub struct SliderInput {
    pub frames: i32,
    /// Sora took a hit this frame (FUN_14054c8c0: FUN_140544ec0 > 0, not in state 0xe).
    pub sora_hit: bool,
    /// Pooh took a hit (FUN_14055c5e0).
    pub pooh_hit: bool,
    /// Pod (prize) kinds collected this frame.
    pub prizes: Vec<u8>,
}

pub struct HunnySlider {
    pub mission: Mission,
    pub courses: Vec<Course>,
    /// MCF2 records by course - 1.
    pub tuning: Vec<SliderTuning>,
    /// +0xb4: the MPOP record being slid.
    pub index: usize,
    /// +0xb8 / +0xbc.
    pub pos: f32,
    pub prev: f32,
    /// +0xd8 (segment kind 1) and +0xdc (kinds 6..8), refreshed every frame.
    pub inside_kind1: bool,
    pub zone: i32,
    /// +0x94: the clear signal went out; +0x1f2: the slide stopped at the end.
    cleared: bool,
    stopped: bool,
    /// Per kind: taken (+0x88) and placed (FUN_140553560).
    pub taken: [i32; 3],
    pub placed: [i32; 3],
    pub pooh_cooldown: f32,
}

/// FUN_140545b40's motions for object 0x65e by MPOP record when every pod is taken.
const ALL_PODS_MOTION: [u8; 8] = [0x18, 0, 0x19, 0x1a, 0, 0, 0x17, 0];

impl HunnySlider {
    // FUN_1405460d0 with param_4 & 0xfff = `start` (0 for the minigame).
    pub fn new(
        mission: Mission,
        courses: Vec<Course>,
        tuning: Vec<SliderTuning>,
        start: usize,
        placed: [i32; 3],
    ) -> Self {
        let pos = courses.get(start).map_or(0.0, |c| c.start as f32);
        HunnySlider {
            mission,
            courses,
            tuning,
            index: start,
            pos,
            prev: pos - 1.0,
            inside_kind1: false,
            zone: -1,
            cleared: false,
            stopped: false,
            taken: [0; 3],
            placed,
            pooh_cooldown: 0.0,
        }
    }

    pub fn begin(&mut self, saved: ScoreRecord) -> Vec<Event> {
        let mut out = Vec::new();
        self.mission.begin(saved, &mut out);
        out
    }

    fn tuning(&self) -> Option<SliderTuning> {
        let c = self.courses.get(self.index)?;
        self.tuning
            .get((c.course as usize).checked_sub(1)?)
            .copied()
    }

    // FUN_1405464a0: the current record's segments against (prev, pos].
    fn segments(&mut self, out: &mut Vec<Event>) {
        self.inside_kind1 = false;
        self.zone = -1;
        let Some(c) = self.courses.get(self.index) else {
            return;
        };
        let mut clear = false;
        for s in &c.segments {
            if s.start < 0 {
                break;
            }
            let start = s.start as f32;
            let frames = (s.end - s.start) * 2 + 2;
            let inside = start <= self.pos && self.pos <= s.end as f32;
            let crossed = self.prev < start && start <= self.pos;
            if inside {
                if s.kind == 1 {
                    self.inside_kind1 = true;
                } else if (6..=8).contains(&s.kind) {
                    self.zone = s.kind as i32 - 6;
                }
            }
            if crossed {
                match s.kind {
                    2..=5 | 0xb => out.push(Event::Segment {
                        kind: s.kind,
                        arg: s.arg,
                        frames,
                    }),
                    0xc => clear = true,
                    _ => {}
                }
            }
        }
        if clear && !self.cleared {
            self.cleared = true;
            let start = out.len();
            out.push(Event::Signal {
                signal: SIGNAL_CLEAR,
                arg: 0,
            });
            self.mission.drain_from(out, start);
        }
    }

    // FUN_140545f20: slide on; past the record's end take the next record, after the
    // last one clear once and hold at the end.
    fn advance(&mut self, dt: f32, out: &mut Vec<Event>) {
        if self.stopped {
            return;
        }
        let Some(t) = self.tuning() else {
            return;
        };
        self.prev = self.pos;
        self.pos += dt * t.speed * HALF;
        let end = self.courses[self.index].end as f32;
        if self.pos <= end {
            return;
        }
        if self.index + 1 < self.courses.len() {
            self.index += 1;
            // FUN_1405462b0 is not translated; it re-runs the course set-up.
            self.pos = self.courses[self.index].start as f32;
            self.prev = self.pos - 1.0;
            out.push(Event::Course(self.index));
        } else {
            if !self.cleared {
                self.cleared = true;
                let start = out.len();
                out.push(Event::Signal {
                    signal: SIGNAL_CLEAR,
                    arg: 0,
                });
                self.mission.drain_from(out, start);
            }
            self.stopped = true;
            self.pos = end;
        }
    }

    pub fn step(&mut self, input: &SliderInput) -> Vec<Event> {
        let mut out = Vec::new();
        let dt = FRAME_STEP * input.frames as f32;
        // FUN_14054c8c0 / FUN_14055c5e0: a hit costs a counter-0 point in MS201 only.
        if input.sora_hit && self.mission.mode == Mode::Story {
            self.mission.add(0, -1, &mut out);
        }
        if input.pooh_hit && self.pooh_cooldown <= 0.0 {
            self.pooh_cooldown = self.tuning().map_or(0.0, |t| t.pooh_hit_cooldown);
            if self.mission.mode == Mode::Story {
                self.mission.add(0, -1, &mut out);
            }
        } else if self.pooh_cooldown > 0.0 {
            // [I] where +0xe64 counts down is not decompiled.
            self.pooh_cooldown -= dt;
        }
        for &k in &input.prizes {
            if let Some(n) = self.taken.get_mut(k as usize) {
                *n += 1;
            }
            // FUN_140545b40: every pod taken -> object 0x65e's motion for this record.
            if self.taken.iter().sum::<i32>() == self.placed.iter().sum::<i32>()
                && let Some(&m) = ALL_PODS_MOTION.get(self.index)
                && m != 0
            {
                out.push(Event::AllPodsMotion(m));
            }
            prize_points(&mut self.mission, k, 1, false, &mut out);
        }
        self.segments(&mut out);
        self.advance(dt, &mut out);
        self.mission.tick(input.frames, &mut out);
        out
    }
}

// ------------------------------------------------------------------- Balloon Bounce

/// The launch FUN_140555920 gives the bounced Pooh (positions in metres: * 0.01).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Launch {
    /// MCF2 table index used.
    pub index: usize,
    /// +0x1c: the height the arc is aimed at.
    pub target: f32,
    /// +0x20 / +0x28: the start height.
    pub start: f32,
    /// +0x24: the launch speed (table B).
    pub speed: f32,
    /// +0x64: the gravity that makes the arc reach the height.
    pub gravity: f32,
    /// +0x6c: frames to the apex.
    pub apex_frames: f32,
}

/// DAT_140601840 / DAT_1406239d8.
const BOUNCE_BASE: f32 = 300.0;
const CM: f32 = 0.01;

// FUN_140555920's launch: `special` is Some(flag +0x7ea4) when the bouncer action's
// balloon is up (FUN_140563030), `y` the action's +0x58, `top` FUN_140562fc0.
pub fn launch(
    t: &BounceTuning,
    bouncer: u8,
    good: bool,
    special: Option<bool>,
    y: f32,
    top: f32,
) -> Launch {
    let (index, target, reach) = match special {
        None => {
            let i = good as usize + 2 + bouncer as usize * 2;
            let reach = (t.height[i] + (top - y)) * CM;
            (i, reach - (BOUNCE_BASE + top) * CM, reach)
        }
        Some(flag) => {
            let i = 10 + flag as usize;
            let target = t.height[i] * CM;
            (i, target, target - (-top - BOUNCE_BASE) * CM)
        }
    };
    let speed = t.speed[index];
    let gravity = (speed * speed) / (reach + reach);
    Launch {
        index,
        target,
        start: (BOUNCE_BASE + top) * -CM,
        speed,
        gravity,
        apex_frames: speed / gravity,
    }
}

/// Pooh on a bouncer this frame.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Contact {
    /// Action +0x5c (0..3).
    pub bouncer: u8,
    /// The timed press (+0x122 bit 0, sets +0x35).
    pub pressed: bool,
    /// Some(flag) when the balloon is up.
    pub special: Option<bool>,
    pub y: f32,
    pub top: f32,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct BounceInput {
    pub frames: i32,
    pub contact: Option<Contact>,
    /// Pooh came down on the ground (FUN_140556000).
    pub landed: bool,
    pub prizes: Vec<u8>,
}

pub struct BalloonBounce {
    pub mission: Mission,
    pub tuning: BounceTuning,
    /// MGJump +0x7eac.
    pub combo: i32,
    /// The bouncer action's hover timer (+0x30).
    pub hover: f32,
}

impl BalloonBounce {
    pub fn new(mission: Mission, tuning: BounceTuning) -> Self {
        BalloonBounce {
            mission,
            tuning,
            combo: 0,
            hover: 0.0,
        }
    }

    pub fn begin(&mut self, saved: ScoreRecord) -> Vec<Event> {
        let mut out = Vec::new();
        self.mission.begin(saved, &mut out);
        out
    }

    pub fn step(&mut self, input: &BounceInput) -> Vec<Event> {
        let mut out = Vec::new();
        let dt = FRAME_STEP * input.frames as f32;
        for &k in &input.prizes {
            prize_points(&mut self.mission, k, 1, false, &mut out);
        }
        if let Some(c) = input.contact {
            let pressed = c.special.is_none() && c.pressed;
            if self.tuning.window <= self.hover || pressed {
                out.push(Event::Launch(launch(
                    &self.tuning,
                    c.bouncer,
                    pressed,
                    c.special,
                    c.y,
                    c.top,
                )));
                self.hover = 0.0;
                // FUN_1405472a0: the combo; MS301 counts bounces on counter 0.
                self.combo += 1;
                out.push(Event::Combo(self.combo));
                if self.mission.mode == Mode::Story {
                    self.mission.add(0, 1, &mut out);
                }
            } else {
                self.hover += dt;
            }
        }
        if input.landed {
            // FUN_140556000: a landing after a chain costs a life in FREE.
            if self.combo > 0 && self.mission.mode == Mode::Free {
                self.mission.add(1, -1, &mut out);
            }
            self.combo = 0;
            out.push(Event::Combo(0));
        }
        self.mission.tick(input.frames, &mut out);
        out
    }
}

/// Convenience: the game for each state machine.
pub fn game_of(m: &Mission) -> Game {
    m.game
}

#[cfg(test)]
mod tests;

//! Event look-at (opcode 0x36, FUN_1402d0fd0), translated from the PC
//! executable (Steam build 15194255). A record either starts a look in a
//! direction (FUN_1403e56f0, controller mode 3) or releases it
//! (FUN_1403e4f70). The controller's weight ramps linearly over
//! `frames × 2` ticks (FUN_1403b7810: 2 ticks or fewer become one), steps
//! each object tick (FUN_1403e4d80 -> FUN_1403b77c0) and reaches the pose
//! eased, `(1 - cos(π t)) / 2`. A new start always restarts the weight at
//! 0; a release ramps from the current weight to 0 and keeps the direction.
//!
//! The direction is `(0, 1, 0)` turned by the record's two angles,
//! `(-cos a · sin b, cos a · cos b, sin a)` with a = +8 and b = +c in
//! radians wrapped to [-π, π]: in the look bone's parent frame levelled by
//! `model_pose::fix_frame`, so b is the pitch (positive looks down) and a
//! turns toward the side axis.

use data::event_script::Command;

/// Event frames (30 a second) to object ticks (DAT_1405b18ec).
const TICKS_PER_FRAME: f32 = 2.;

/// The ramp (FUN_1403b7810 / FUN_1403b77c0).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Ramp {
    t: f32,
    rate: f32,
}

impl Ramp {
    fn start(&mut self, from: f32, to: f32, ticks: f32) {
        let ticks = if ticks <= 2. { 1. } else { ticks };
        self.t = from;
        self.rate = (to - from) / ticks;
    }

    fn advance(&mut self, ticks: f32) {
        if self.rate == 0. || ticks <= 0. {
            return;
        }
        self.t += self.rate * ticks;
        if self.t > 0. {
            if self.t >= 1. {
                self.t = 1.;
                self.rate = 0.;
            }
        } else {
            self.t = 0.;
            self.rate = 0.;
        }
    }
}

fn wrap(a: f32) -> f32 {
    use std::f32::consts::{PI, TAU};
    let a = (a + PI).rem_euclid(TAU) - PI;
    if a < -PI { a + TAU } else { a }
}

/// The record's direction from its angles in degrees.
pub fn direction(yaw_deg: f32, pitch_deg: f32) -> [f32; 3] {
    let (a, b) = (wrap(yaw_deg.to_radians()), wrap(pitch_deg.to_radians()));
    [-a.cos() * b.sin(), a.cos() * b.cos(), a.sin()]
}

/// `actor`'s look at event frame `frame`: its direction and eased weight,
/// replaying the actor's 0x36 records up to that frame in file order. None
/// while no look holds the head.
pub fn look(commands: &[Command], actor: i16, frame: f32) -> Option<([f32; 3], f32)> {
    let mut ramp = Ramp::default();
    let mut dir = None;
    let mut at = None::<f32>;
    for c in commands {
        let Command::LookAt {
            frame: f,
            actor: a,
            yaw,
            pitch,
            frames,
            release,
        } = *c
        else {
            continue;
        };
        if a != actor || f as f32 > frame {
            continue;
        }
        if let Some(prev) = at {
            ramp.advance((f as f32 - prev) * TICKS_PER_FRAME);
        }
        at = Some(f as f32);
        let ticks = f32::from(frames) * TICKS_PER_FRAME;
        if release {
            ramp.start(ramp.t, 0., ticks);
        } else {
            dir = Some(direction(yaw, pitch));
            ramp.start(0., 1., ticks);
        }
    }
    let (dir, from) = (dir?, at?);
    ramp.advance((frame - from) * TICKS_PER_FRAME);
    (ramp.t > 0.).then(|| (dir, (1. - (std::f32::consts::PI * ramp.t).cos()) * 0.5))
}

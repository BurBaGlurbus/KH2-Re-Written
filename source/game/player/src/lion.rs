//! Lion Sora's dash: `YS::ACTION_LKDASH` (action 0x16) and
//! `YS::ACTION_LKDASH_JUMP` (0x1a).
//!
//! Lion Sora keeps `YS::SORA`'s class; his kind (obj+0xde0) is 7, from
//! P_LK100's objentry +0x57. The Square handler FUN_1403a81f0 tries the dash
//! before any growth ability or Square attack. The dash has three phases on
//! obj+0x124: bit 4 while Square is held (a forced run at PRTY +0x24), the
//! trot after release (SSTM +0xcc for SSTM +0xc0 ticks), and bit 5, the stop.

/// The lion's kind at obj+0xde0.
pub use crate::player_class::LION_KIND as KIND;

/// Ability bit 166 (ability item 0x20e): FUN_1403a81f0 tests the ability
/// record's +0x14 bit 6 before it starts the dash.
pub const DASH_ABILITY: u16 = 166;

/// The dash motions (field variant 2 of P_LK100.mset): the loop, the
/// burst, and the skids to the left and to the right.
pub mod motion {
    pub const LOOP: u16 = 201;
    pub const BURST: u16 = 202;
    pub const SKID_LEFT: u16 = 203;
    pub const SKID_RIGHT: u16 = 204;
    /// The jump start (motion 3), fall (4) and land (5) the dash jump plays.
    pub const LAND: u16 = 5;
}

/// The skid effect FUN_1403a92c0 holds while motion 203 or 204 plays.
pub const SKID_EFFECT: u16 = 0x2711;

/// Blends FUN_140423ef0 changes the motion with (`DAT_140623bbc`,
/// `DAT_140623bac`).
pub const SKID_BLEND: f32 = 12.;
pub const LOOP_BLEND: f32 = 8.;

/// The numbers the dash reads: PRTY words 9 and 10 of the lion's record
/// (objentry +0x4e = 7) and the SSTM record's +0xbc..+0xcc.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tuning {
    /// PRTY +0x24: the burst and the held run's speed (32).
    pub speed: f32,
    /// PRTY +0x28: the held run's inertia and drag (0.94).
    pub inertia: f32,
    /// SSTM +0xbc: a turn whose cosine is at most this skids (cos 35°).
    pub skid_cos: f32,
    /// SSTM +0xc0: the timer the dash starts with (60 ticks).
    pub time: f32,
    /// SSTM +0xc4: the trot's inertia and drag (0.95).
    pub trot_inertia: f32,
    /// SSTM +0xc8: the stop's drag (0.9).
    pub stop_drag: f32,
    /// SSTM +0xcc: the trot's speed (12).
    pub trot_speed: f32,
}

impl Tuning {
    /// From the PRTY record's 13 words and the SSTM record (the bytes at
    /// the SSTM pointer). None when the record is too short.
    pub fn read(prty: &[u32; 13], sstm: &[u8]) -> Option<Self> {
        let f = |at: usize| {
            sstm.get(at..at + 4)
                .map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]]))
        };
        Some(Self {
            speed: f32::from_bits(prty[9]),
            inertia: f32::from_bits(prty[10]),
            skid_cos: f(0xbc)?,
            time: f(0xc0)?,
            trot_inertia: f(0xc4)?,
            stop_drag: f(0xc8)?,
            trot_speed: f(0xcc)?,
        })
    }
}

/// The dash's state (obj+0x124 bits 4 and 5, the timer obj+0x108, the
/// velocity obj+0x20).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Dash {
    /// Bit 4: Square still held since the dash began.
    pub held: bool,
    /// Bit 5: the timer ran out; the dash is stopping.
    pub stopping: bool,
    pub timer: f32,
    pub velocity: [f32; 2],
    /// The last move request's direction (obj+0x10), which the held run
    /// keeps when the stick is let go.
    pub direction: [f32; 2],
    /// In `ACTION_LKDASH_JUMP` (a jump taken while held, or a walk off a
    /// ledge): the air keeps the dash speed and the landing dashes again.
    pub air: bool,
    /// Bit 19 of the dash jump: a spell started (bit 18), so the forward
    /// speed is 0 (FUN_140424330).
    pub cut: bool,
}

impl Dash {
    /// FUN_140424240: the burst along the request, the held phase, the
    /// timer. The caller plays motion 202 and queues 201.
    pub fn start(direction: [f32; 2], t: &Tuning) -> Self {
        Self {
            held: true,
            stopping: false,
            timer: t.time,
            velocity: [direction[0] * t.speed, direction[1] * t.speed],
            direction,
            air: false,
            cut: false,
        }
    }

    /// FUN_140423d20 → FUN_1403b7ad0: one physics step of `dt` ticks with
    /// the stick's `request` (unit direction, or None when centred).
    /// Returns the displacement, and true when the timer ran out this step
    /// (the caller changes to the burst motion and queues the stop).
    pub fn step(&mut self, request: Option<[f32; 2]>, dt: f32, t: &Tuning) -> ([f32; 3], bool) {
        if let Some(d) = request {
            self.direction = d;
        }
        let mut ran_out = false;
        let (speed, inertia, drag) = if self.held {
            // The held run is forced at the dash speed, stick or not.
            (t.speed, t.inertia, t.inertia)
        } else if !self.stopping {
            self.timer -= dt;
            if self.timer <= 0. {
                self.stopping = true;
                ran_out = true;
            }
            let speed = if request.is_some() { t.trot_speed } else { 0. };
            (speed, t.trot_inertia, t.trot_inertia)
        } else {
            (0., t.stop_drag, t.stop_drag)
        };
        self.velocity =
            crate::actor_physics::steer(self.velocity, self.direction, speed, inertia, drag);
        ([self.velocity[0] * dt, 0., self.velocity[1] * dt], ran_out)
    }

    /// FUN_140423ef0's choice while held and the motion's range 0 is open:
    /// a turn of at least 35° from the velocity skids (203 to the left,
    /// 204 to the right, blend 12), else the loop (201, blend 8).
    pub fn turn_motion(&self, request: [f32; 2], t: &Tuning) -> (u16, f32) {
        let v = self.velocity;
        let len = v[0].hypot(v[1]);
        let (f, c) = if len > 0. {
            let n = [v[0] / len, v[1] / len];
            // dot and the cross product's y (x, z plane, Y up).
            (
                n[0] * request[0] + n[1] * request[1],
                n[1] * request[0] - n[0] * request[1],
            )
        } else {
            (1., 0.)
        };
        if f <= t.skid_cos {
            (skid(c), SKID_BLEND)
        } else {
            (motion::LOOP, LOOP_BLEND)
        }
    }

    /// FUN_140423ef0 on release (controller +0xc bit 2 clear): the trot
    /// starts; the burst plays again and the skid after it, by the turn's
    /// side.
    pub fn release(&mut self, request: [f32; 2]) -> u16 {
        self.held = false;
        let v = self.velocity;
        let c = v[1] * request[0] - v[0] * request[1];
        skid(c)
    }

    /// FUN_1404241b0: a Jump press. While held, the dash jump: forward at
    /// the dash speed and `ACTION_LKDASH_JUMP` at the take-off (obj+0x648 =
    /// 5). Returns the take-off speed, or None for a plain jump.
    pub fn jump(&mut self, t: &Tuning) -> Option<f32> {
        if self.held {
            self.air = true;
            self.cut = false;
            Some(t.speed)
        } else {
            None
        }
    }

    /// FUN_140424330: the dash jump's forward request: the dash speed along
    /// the stick (the facing when it is centred), 0 after a spell.
    pub fn air_speed(&self, t: &Tuning) -> f32 {
        if self.cut { 0. } else { t.speed }
    }
}

/// Cross product's y > 0 picks 204 (FUN_140423ef0: `203 + (c > 0)`).
fn skid(c: f32) -> u16 {
    if c > 0. {
        motion::SKID_RIGHT
    } else {
        motion::SKID_LEFT
    }
}

/// FUN_1403a81f0's dash test (and FUN_1403a9bd0): the lion, on the ground in
/// the ground-move action, a command window open, the stick pushed, ability
/// bit 166.
pub fn can_dash(
    lion: bool,
    grounded_move: bool,
    window: bool,
    moving: bool,
    ability: bool,
) -> bool {
    lion && grounded_move && window && moving && ability
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tuning() -> Tuning {
        Tuning {
            speed: 32.,
            inertia: 0.94,
            skid_cos: 0.819_152,
            time: 60.,
            trot_inertia: 0.95,
            stop_drag: 0.9,
            trot_speed: 12.,
        }
    }

    #[test]
    fn the_dash_bursts_then_holds_its_speed_without_the_stick() {
        let t = tuning();
        let mut d = Dash::start([0., 1.], &t);
        assert_eq!(d.velocity, [0., 32.]);
        let (disp, out) = d.step(None, 2., &t);
        assert!(!out);
        assert!((disp[2] - 64.).abs() < 1e-3);
        // Held runs ignore the timer.
        assert_eq!(d.timer, 60.);
    }

    #[test]
    fn release_trots_for_the_timer_then_stops() {
        let t = tuning();
        let mut d = Dash::start([0., 1.], &t);
        assert_eq!(d.release([1., 0.]), motion::SKID_RIGHT);
        let mut ticks = 0;
        loop {
            let (_, out) = d.step(Some([0., 1.]), 2., &t);
            ticks += 2;
            if out {
                break;
            }
        }
        assert_eq!(ticks, 60);
        // The trot eases toward 12.
        assert!(d.velocity[1] < 32. && d.velocity[1] > 12.);
        let before = d.velocity[1];
        d.step(Some([0., 1.]), 2., &t);
        assert!((d.velocity[1] - before * 0.9).abs() < 1e-3);
    }

    #[test]
    fn a_sharp_turn_skids_and_a_slight_one_loops() {
        let t = tuning();
        let d = Dash::start([0., 1.], &t);
        assert_eq!(d.turn_motion([0.2, 0.98], &t), (motion::LOOP, LOOP_BLEND));
        assert_eq!(d.turn_motion([-1., 0.], &t).0, motion::SKID_LEFT);
        assert_eq!(
            d.turn_motion([1., 0.], &t),
            (motion::SKID_RIGHT, SKID_BLEND)
        );
    }

    #[test]
    fn only_a_held_dash_jumps_forward() {
        let t = tuning();
        let mut d = Dash::start([0., 1.], &t);
        assert_eq!(d.jump(&t), Some(32.));
        assert!(d.air);
        d.cut = true;
        assert_eq!(d.air_speed(&t), 0.);
        let mut trot = Dash::start([0., 1.], &t);
        trot.release([0., 1.]);
        assert_eq!(trot.jump(&t), None);
    }

    #[test]
    fn the_tuning_reads_prty_words_and_sstm_fields() {
        let mut prty = [0u32; 13];
        prty[9] = 32f32.to_bits();
        prty[10] = 0.94f32.to_bits();
        let mut sstm = vec![0u8; 0xd0];
        for (at, v) in [
            (0xbc, 0.819_152f32),
            (0xc0, 60.),
            (0xc4, 0.95),
            (0xc8, 0.9),
            (0xcc, 12.),
        ] {
            sstm[at..at + 4].copy_from_slice(&v.to_le_bytes());
        }
        assert_eq!(Tuning::read(&prty, &sstm), Some(tuning()));
        assert_eq!(Tuning::read(&prty, &sstm[..0xc0]), None);
    }
}

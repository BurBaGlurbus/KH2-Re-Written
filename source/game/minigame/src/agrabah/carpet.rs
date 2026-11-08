//! Field magic-carpet riding: YS::ACTION_CARPET (state 10), CARPETJUMP
//! (0x14), CARPETBLOW (0x15) for Sora, and CARPETOBJ (0x13) for the carpet
//! object. Std only; +Y is down, so "higher" means a smaller y.
//!
//! Who enters these states [O]:
//! - Sora's spawn/reset (FUN_1403d6470, FUN_1403d4bd0) -> state 10 when his
//!   objentry id is 0x4ff (P_EX100_AL_CARPET).
//! - The carpet object's ctor (FUN_140406940) remembers the object whose
//!   objentry +0x4c is 0x1390 (N_AL010_BTL / AL14_CARPET) in DAT_142ae9ac0;
//!   its init (FUN_140406630 / FUN_140406a40) and the script trap
//!   obj_carpet_obj_idle (table 6 #62 = FUN_14053ee20) -> state 0x13.
//! - Jump requests (slots 3/4) and motion trigger 4 (FUN_14040dd70) -> 0x14.
//! - A blow (FUN_140409d30) while the state flag word has bit 5 (CARPET,
//!   CARPETJUMP, CARPETBLOW) -> 0x15.
//! - Landing from 0x14 or 0x15 -> 10.

use crate::course::math::*;

/// G (DAT_1405ce184) [O].
pub const GRAVITY: f32 = 0.408_163_28;
/// |bump| above this halves the speed (DAT_140623bac) [O 140422e40].
pub const BUMP_MIN: f32 = 8.0;
/// Bump against the facing below this resets the boost (DAT_1405d4fe4) [O].
pub const BUMP_REVERSE_DOT: f32 = -0.866;
/// Speed share kept on a bump (DAT_140623a4c) [O].
pub const BUMP_KEEP: f32 = 0.5;
/// Motion blend frames for the ride motions (DAT_140623bbc) [O].
pub const MOTION_BLEND: f32 = 12.0;
/// Carpet jump horizontal inertia/drag (DAT_1405c5d7c, 0x1405c5d80) [O].
pub const JUMP_INERTIA: f32 = 0.9;
pub const JUMP_DRAG: f32 = 0.95;
/// Minimum clearance above the floor when coming down (DAT_140623be4) [O].
pub const FLOOR_CLEARANCE: f32 = 100.0;
/// Below this horizontal speed the "moving" flag (+0x124 bit 27) clears
/// (DAT_1406239b4) [O].
pub const MOVING_EPSILON: f32 = 1.0e-4;

/// Ride motion numbers passed to FUN_1403c6dc0 for Sora and the carpet.
pub const MOTION_RIDE: u32 = 0;
pub const MOTION_BOOST: u32 = 2;

/// SSTM fields the carpet reads (DAT_142ae5760, 03system pref/sstm).
/// Installed values [O, installed data]: 0x18 0.8, 0x1c 0.1,
/// 0x20 0.8, 0xac 0.866025, 0xb0 60, 0xb4 0.98, 0xb8 0.98.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CarpetSstm {
    /// +0x18 BlowBrakeXZ
    pub blow_brake_xz: f32,
    /// +0x1c BlowMinXZ
    pub blow_min_xz: f32,
    /// +0x20 BlowBrakeUp
    pub blow_brake_up: f32,
    /// +0xac: velocity . wish_dir above this keeps the boost timer running
    pub boost_align: f32,
    /// +0xb0: boost after this many ticks of aligned running
    pub boost_after: f32,
    /// +0xb4 / +0xb8: inertia and drag while boosting
    pub boost_inertia: f32,
    pub boost_drag: f32,
}

impl CarpetSstm {
    pub fn read(record: &[u8]) -> Option<Self> {
        let f = |at: usize| {
            record
                .get(at..at + 4)
                .map(|b| f32::from_le_bytes(b.try_into().unwrap()))
        };
        Some(CarpetSstm {
            blow_brake_xz: f(0x18)?,
            blow_min_xz: f(0x1c)?,
            blow_brake_up: f(0x20)?,
            boost_align: f(0xac)?,
            boost_after: f(0xb0)?,
            boost_inertia: f(0xb4)?,
            boost_drag: f(0xb8)?,
        })
    }
}

/// Per-object values: obj+0x128 walk speed, obj+0x138 fall max and the
/// object's PRTY record (obj+0x148) +0x24 / +0x28 / +0x2c. The PRTY
/// values of P_EX100_AL_CARPET were not read [U].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RideParams {
    pub walk: f32,
    pub fall_max: f32,
    /// PRTY +0x24: the wish length while boosting
    pub boost_speed: f32,
    /// PRTY +0x28 / +0x2c: normal inertia and drag
    pub inertia: f32,
    pub drag: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State {
    Ride,
    Jump,
    Blow,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rider {
    pub state: State,
    pub pos: Vec3,
    /// obj+0x20
    pub vel: Vec3,
    /// obj+0x10: unit direction + length (FUN_1403a8fa0 output)
    pub wish: Vec4,
    /// +0x108 aligned-running timer
    pub boost_time: f32,
    /// +0x100 hover height recorded when a jump/blow starts on the carpet
    pub hover_y: f32,
    /// +0x10c / +0x110 blow minimum speed and time
    pub blow_min_speed: f32,
    pub blow_time: f32,
    /// +0xf0 / +0xf4 / +0xf8 / +0xfc jump arc: time, peak time, base, height
    pub arc: Arc,
    /// +0x124 bit 27
    pub moving: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Arc {
    pub t: f32,
    pub peak: f32,
    pub base: f32,
    pub height: f32,
}

impl Arc {
    // FUN_1403cb100 vertical part: t += dt; rise on sin(sin(u*pi/2)*pi/2)
    // until the peak time, then fall on G/2 (t - peak)^2; the step is the
    // difference to the current y, capped at dt * fall_max.
    pub fn step(&mut self, y: f32, fall_max: f32, dt: f32) -> f32 {
        self.t += dt;
        let target = if self.peak <= self.t {
            let d = self.t - self.peak;
            self.height + self.base + GRAVITY * d * d * 0.5
        } else {
            let u = if self.peak != 0.0 {
                self.t / self.peak
            } else {
                self.t
            };
            let half_pi = std::f32::consts::PI * 0.5;
            ((u * half_pi).sin() * half_pi).sin() * self.height + self.base
        };
        (target - y).min(dt * fall_max)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum RideEvent {
    /// FUN_1403c6dc0(motion, blend 12) on Sora and on the carpet object.
    Motion(u32),
    /// Back to ACTION_CARPET (FUN_1403cb2a0 / FUN_140422700 with 10).
    Landed,
}

/// FUN_1403b7ad0: v = target*(1-inertia) + v*inertia with a wish,
/// v *= drag without; returns v * dt.
pub fn velocity_step(vel: &mut Vec3, wish: Vec4, inertia: f32, drag: f32, dt: f32) -> Vec3 {
    if wish[3] <= 0.0 {
        *vel = [vel[0] * drag, vel[1] * drag, vel[2] * drag];
    } else {
        let t = [wish[0] * wish[3], wish[1] * wish[3], wish[2] * wish[3]];
        *vel = [
            t[0] * (1.0 - inertia) + vel[0] * inertia,
            t[1] * (1.0 - inertia) + vel[1] * inertia,
            t[2] * (1.0 - inertia) + vel[2] * inertia,
        ];
    }
    [vel[0] * dt, vel[1] * dt, vel[2] * dt]
}

/// Landing test shared by FUN_140422d20 and FUN_140422b90, used when the
/// step goes down (dy > 0): stop at the hover height, or freeze dy at 0
/// within 100 of the floor. Returns (dy, landed).
pub fn descend(y: f32, dy: f32, hover_y: f32, floor_y: f32) -> (f32, bool) {
    if dy <= 0.0 {
        return (dy, false);
    }
    let ny = y + dy;
    if ny < floor_y - FLOOR_CLEARANCE {
        if ny < hover_y {
            (dy, false)
        } else {
            (hover_y - y, true)
        }
    } else {
        (0.0, true)
    }
}

impl Rider {
    // ACTION_CARPET enter, FUN_140423270: velocity 0, boost timer 0
    // (+0x124 |= 0x200 on Sora and his two attachments, meaning [U]).
    pub fn new(pos: Vec3) -> Self {
        Rider {
            state: State::Ride,
            pos,
            vel: [0.0; 3],
            wish: [0.0; 4],
            boost_time: 0.0,
            hover_y: pos[1],
            blow_min_speed: 0.0,
            blow_time: 0.0,
            arc: Arc::default(),
            moving: false,
        }
    }

    fn enter_ride(&mut self) {
        self.state = State::Ride;
        self.vel = [0.0; 3];
        self.boost_time = 0.0;
    }

    // ACTION_CARPET slot 7, FUN_140422e40. `bump` = obj+0xa78 and
    // `facing` = FUN_1403b56e0 (obj+0x680..); what +0xa78 holds is [U].
    // The exe plays the returned motion only while +0x18c bit 2 is set.
    pub fn ride_tick(
        &mut self,
        s: &CarpetSstm,
        p: &RideParams,
        bump: Vec3,
        facing: Vec3,
        dt: f32,
    ) -> Vec<RideEvent> {
        let mut b = bump;
        if normalize(&mut b) > BUMP_MIN {
            if dot(b, facing) < BUMP_REVERSE_DOT {
                self.boost_time = 0.0;
            }
            self.vel = [
                self.vel[0] * BUMP_KEEP,
                self.vel[1] * BUMP_KEEP,
                self.vel[2] * BUMP_KEEP,
            ];
        }
        let h = [self.vel[0], 0.0, self.vel[2]];
        let mut motion = MOTION_RIDE;
        if p.walk < self.wish[3] {
            if s.boost_after <= self.boost_time {
                motion = MOTION_BOOST;
                self.wish[3] = p.boost_speed;
                return vec![RideEvent::Motion(motion)];
            }
            let along = dot(h, [self.wish[0], self.wish[1], self.wish[2]]);
            if s.boost_align < along {
                self.boost_time += dt;
                return vec![RideEvent::Motion(motion)];
            }
        }
        self.boost_time = 0.0;
        vec![RideEvent::Motion(motion)]
    }

    // ACTION_CARPET slot 8, FUN_140422c30: inertia/drag from PRTY, or the
    // SSTM boost pair once boosting; no vertical motion of its own.
    pub fn ride_move(&mut self, s: &CarpetSstm, p: &RideParams, dt: f32) -> Vec3 {
        let h = (self.vel[0] * self.vel[0] + self.vel[2] * self.vel[2]).sqrt();
        self.moving = h > MOVING_EPSILON;
        let (k, d) = if s.boost_after <= self.boost_time {
            (s.boost_inertia, s.boost_drag)
        } else {
            (p.inertia, p.drag)
        };
        velocity_step(&mut self.vel, self.wish, k, d, dt)
    }

    // CARPETJUMP enter, FUN_1404232c0: from the (non-air) ride state the
    // current y becomes the hover height; then the generic jump start
    // FUN_1403cbd30 (arc base += y). `arc` comes from the generic jump
    // request FUN_1403cbb00 / FUN_1403cbc30 (already in the rewrite's
    // actor physics); the base is given relative to the start y here.
    pub fn start_jump(&mut self, mut arc: Arc) {
        if self.state == State::Ride {
            self.hover_y = self.pos[1];
        }
        arc.base += self.pos[1];
        self.arc = arc;
        self.state = State::Jump;
    }

    // CARPETJUMP slot 8, FUN_140422d20 -> FUN_1403cb100(dt, 0.9, 0.95).
    pub fn jump_move(&mut self, p: &RideParams, floor_y: f32, dt: f32) -> (Vec3, Vec<RideEvent>) {
        self.wish[1] = 0.0;
        let mut mv = velocity_step(&mut self.vel, self.wish, JUMP_INERTIA, JUMP_DRAG, dt);
        mv[1] = self.arc.step(self.pos[1], p.fall_max, dt);
        let (dy, landed) = descend(self.pos[1], mv[1], self.hover_y, floor_y);
        mv[1] = dy;
        let h = (mv[0] * mv[0] + mv[1] * mv[1] + mv[2] * mv[2]).sqrt();
        self.moving = h > MOVING_EPSILON;
        let mut ev = Vec::new();
        if landed {
            // slot 6 FUN_140423200 -> FUN_1403cb2a0(.., 10)
            self.enter_ride();
            ev.push(RideEvent::Landed);
        }
        (mv, ev)
    }

    // CARPETBLOW enter, FUN_140423cd0 + FUN_1404228b0.
    pub fn start_blow(&mut self, s: &CarpetSstm) {
        if self.state == State::Ride {
            self.hover_y = self.pos[1];
        }
        let h = (self.vel[0] * self.vel[0] + self.vel[2] * self.vel[2]).sqrt();
        self.blow_min_speed = h * s.blow_min_xz;
        self.blow_time = 0.0;
        self.state = State::Blow;
    }

    // CARPETBLOW slot 8, FUN_140423bc0 -> FUN_140422780 then FUN_140422b90.
    pub fn blow_move(
        &mut self,
        s: &CarpetSstm,
        p: &RideParams,
        floor_y: f32,
        dt: f32,
    ) -> (Vec3, Vec<RideEvent>) {
        self.blow_time += dt;
        let mut d = [self.vel[0], 0.0, self.vel[2]];
        let speed = (normalize(&mut d) * s.blow_brake_xz).max(self.blow_min_speed);
        self.vel[0] = speed * d[0];
        self.vel[2] = speed * d[2];
        let mut vy = self.vel[1];
        if vy < 0.0 {
            vy *= s.blow_brake_up;
        }
        self.vel[1] = (vy + GRAVITY).min(p.fall_max);
        let mut mv = [self.vel[0] * dt, self.vel[1] * dt, self.vel[2] * dt];
        let (dy, landed) = descend(self.pos[1], mv[1], self.hover_y, floor_y);
        mv[1] = dy;
        let mut ev = Vec::new();
        if landed {
            // slot 6 FUN_140423cc0 -> slot 10 FUN_140422700(obj, 10)
            self.enter_ride();
            ev.push(RideEvent::Landed);
        }
        (mv, ev)
    }
}

/// CARPETOBJ slot 7, FUN_140422fd0: where the carpet object goes when Sora
/// is airborne (jump/blow): under Sora, never higher than it already is.
/// While Sora is not airborne the carpet is placed by FUN_1403b6760(carpet,
/// Sora, 0), not traced [U]; this returns None then.
pub fn carpet_follow(carpet_pos: Vec3, sora_pos: Vec3, sora_airborne: bool) -> Option<Vec3> {
    if !sora_airborne {
        return None;
    }
    let y = if sora_pos[1] <= carpet_pos[1] {
        carpet_pos[1]
    } else {
        sora_pos[1]
    };
    Some([sora_pos[0], y, sora_pos[2]])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sstm() -> CarpetSstm {
        CarpetSstm {
            blow_brake_xz: 0.8,
            blow_min_xz: 0.1,
            blow_brake_up: 0.8,
            boost_align: 0.866025,
            boost_after: 60.0,
            boost_inertia: 0.98,
            boost_drag: 0.98,
        }
    }

    fn params() -> RideParams {
        RideParams {
            walk: 2.0,
            fall_max: 16.0,
            boost_speed: 20.0,
            inertia: 0.5,
            drag: 0.5,
        }
    }

    #[test]
    fn sstm_reader_uses_offsets() {
        let mut rec = vec![0u8; 0xbc];
        rec[0xb0..0xb4].copy_from_slice(&60.0f32.to_le_bytes());
        rec[0x18..0x1c].copy_from_slice(&0.8f32.to_le_bytes());
        let s = CarpetSstm::read(&rec).unwrap();
        assert_eq!(s.boost_after, 60.0);
        assert_eq!(s.blow_brake_xz, 0.8);
        assert!(CarpetSstm::read(&rec[..0xb0]).is_none());
    }

    #[test]
    fn boost_after_sixty_aligned_ticks() {
        let (s, p) = (sstm(), params());
        let mut r = Rider::new([0.0; 3]);
        r.vel = [8.0, 0.0, 0.0];
        for _ in 0..60 {
            r.wish = [1.0, 0.0, 0.0, 8.0];
            assert_eq!(
                r.ride_tick(&s, &p, [0.0; 3], [1.0, 0.0, 0.0], 1.0),
                vec![RideEvent::Motion(MOTION_RIDE)]
            );
        }
        r.wish = [1.0, 0.0, 0.0, 8.0];
        assert_eq!(
            r.ride_tick(&s, &p, [0.0; 3], [1.0, 0.0, 0.0], 1.0),
            vec![RideEvent::Motion(MOTION_BOOST)]
        );
        assert_eq!(r.wish[3], 20.0);
    }

    #[test]
    fn walking_or_bump_resets() {
        let (s, p) = (sstm(), params());
        let mut r = Rider::new([0.0; 3]);
        r.boost_time = 30.0;
        r.wish = [1.0, 0.0, 0.0, 1.0];
        r.ride_tick(&s, &p, [0.0; 3], [1.0, 0.0, 0.0], 1.0);
        assert_eq!(r.boost_time, 0.0);
        r.vel = [10.0, 0.0, 0.0];
        r.ride_tick(&s, &p, [-9.0, 0.0, 0.0], [1.0, 0.0, 0.0], 1.0);
        assert_eq!(r.vel[0], 5.0);
    }

    #[test]
    fn descend_stops_at_hover_or_floor() {
        assert_eq!(descend(-500.0, 10.0, -495.0, 0.0), (5.0, true));
        assert_eq!(descend(-500.0, 3.0, -495.0, 0.0), (3.0, false));
        assert_eq!(descend(-150.0, 60.0, 0.0, 0.0), (0.0, true));
        assert_eq!(descend(-150.0, -5.0, 0.0, 0.0), (-5.0, false));
    }

    #[test]
    fn jump_returns_to_hover_height() {
        let p = params();
        let mut r = Rider::new([0.0, -300.0, 0.0]);
        r.start_jump(Arc {
            t: 0.0,
            peak: 10.0,
            base: 0.0,
            height: -50.0,
        });
        let mut landed = false;
        for _ in 0..200 {
            let (mv, ev) = r.jump_move(&p, 0.0, 1.0);
            r.pos[1] += mv[1];
            if ev.contains(&RideEvent::Landed) {
                landed = true;
                break;
            }
        }
        assert!(landed);
        assert!((r.pos[1] + 300.0).abs() < 1e-3);
        assert_eq!(r.state, State::Ride);
    }

    #[test]
    fn blow_brakes_and_lands() {
        let (s, p) = (sstm(), params());
        let mut r = Rider::new([0.0, -300.0, 0.0]);
        r.vel = [10.0, -8.0, 0.0];
        r.start_blow(&s);
        assert!((r.blow_min_speed - 1.0).abs() < 1e-6);
        let (mv, _) = r.blow_move(&s, &p, 0.0, 1.0);
        assert!((mv[0] - 8.0).abs() < 1e-5);
        assert!((r.vel[1] - (-6.4 + GRAVITY)).abs() < 1e-5);
        let mut n = 0;
        loop {
            n += 1;
            let (mv, ev) = r.blow_move(&s, &p, 0.0, 1.0);
            r.pos[1] += mv[1];
            if ev.contains(&RideEvent::Landed) || n > 500 {
                break;
            }
        }
        assert!(n < 500);
        assert!((r.pos[1] + 300.0).abs() < 1e-3);
    }

    #[test]
    fn carpet_stays_below_jumping_sora() {
        assert_eq!(
            carpet_follow([0.0, -100.0, 0.0], [5.0, -150.0, 6.0], true),
            Some([5.0, -100.0, 6.0])
        );
        assert_eq!(
            carpet_follow([0.0, -100.0, 0.0], [5.0, -80.0, 6.0], true),
            Some([5.0, -80.0, 6.0])
        );
        assert_eq!(carpet_follow([0.0; 3], [1.0; 3], false), None);
    }
}

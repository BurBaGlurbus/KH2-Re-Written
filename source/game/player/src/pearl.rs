//! King Mickey's Pearl, translated from his own BDX program `mickey`
//! (P_EX200.mdlx 'mick', trigger 16; Steam build 15194255). Motion 0xc2's
//! frame trigger 1 with argument 1 (frame 40) starts element 1 at the weapon
//! tip and sends event 0x10: trap 1:276 (FUN_14042be40 -> FUN_1403d7e90)
//! spends the cost the press stored (obj+0xd58), and a spawner thread fires
//! one orb. The orb is element 2 carried by a script ATTACK_MAGIC of ATKP
//! 1151 (sphere radius 80): it leaves 20° off Mickey's facing and 10° up,
//! starts at speed 0 and gains 1 a frame up to 120, flies straight for 10
//! frames and then homes, its turn rate growing 0.2° a frame up to 30°.
//! Hitting its own target ends that attack: a new one starts at speed 0,
//! aimed at the nearest enemy within 2000 of Mickey it has not visited (ten
//! remembered). Its life is one budget of 150 frames across every bounce,
//! then a 16-frame fade during which it still hits.
//!
//! The map ends it: its YS::ATTACK_MAGIC (FUN_1404371b0, flags bit 8, so a
//! hit on an actor does not stop the test) runs FUN_1403d0bb0 in its update
//! (FUN_1404376b0) whenever it moved more than two units since the last
//! frame (bit 2, FUN_140437a80); ATKP 1151 has flags bit 0 and no reach.
//! A contact (FUN_1403d1960) sets the wall or floor bit and starts the hit
//! element of the owner's container on that surface; the next frame the
//! flight sees `attack_is_hit_bg`, kills the orb's effect at once (no fade)
//! and the thread ends. A reflect never ends it: FUN_1403d2140 sets an
//! attack's reflected bit (9) only when its row's RefactSelf (+0x13) is not
//! 2, and both rows of ATKP 1151 have 2.
//!
//! Positions and directions are in the room's scene space (y up). The
//! engine's y-down "up" components (-tan 10°, -tan 5°) are +y here.

use crate::Vec3;

/// ATKP 1151 (Magic stat; power 200, then 1 on later hits in a row).
pub const ATKP: u16 = 1151;
/// attack_set_radius(atk, 80.0, 0.0).
pub const RADIUS: f32 = 80.;
/// The life budget and the fade (effect_fadeout(fx, 16.0, 0)).
pub const LIFE: f32 = 150.;
pub const FADE: f32 = 16.;
/// Speed: +1 a frame from 0, at most 120.
pub const SPEED_STEP: f32 = 1.;
pub const MAX_SPEED: f32 = 120.;
/// Frames of straight flight before homing starts.
pub const HOMING_DELAY: f32 = 10.;
/// The homing rate: +0.2° a frame, at most 30° a frame.
pub const RATE_STEP: f32 = 0.003_491;
pub const MAX_RATE: f32 = std::f32::consts::FRAC_PI_6;
/// The launch: 20° off the facing (vector_roty by +0.349066 in the engine,
/// whose yaw runs the other way to the scene's), tan 10° up.
pub const LAUNCH_TURN: f32 = 0.349_066;
pub const LAUNCH_RISE: f32 = 0.176_327;
/// A bounce's new direction rises tan 5°.
pub const RETARGET_RISE: f32 = 0.087_489;
/// The searcher's reach from Mickey and its memory.
pub const SEARCH_FAR: f32 = 2000.;
pub const MEMORY: usize = 10;
/// Mickey's PAX: the muzzle (element 1) and the orb (element 2).
pub const MUZZLE_ELEMENT: u16 = 1;
pub const ORB_ELEMENT: u16 = 2;
/// Motion 0xc2's frame trigger 1 argument that fires the orb (TR16 n = 1).
pub const TRIGGER: i16 = 1;
/// FUN_140437a80: a move longer than twice the frame time sets the attack's
/// bit 2, which lets FUN_1404376b0 test the map.
pub const MOVE_STEP: f32 = 2.;

/// One enemy the orb may aim at: its key and target point.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Candidate {
    pub key: u64,
    pub centre: Vec3,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Pearl {
    /// The current attack's key (a new one on each bounce).
    pub key: u64,
    /// The orb effect's key: element 2 lives across the bounces.
    pub fx: u64,
    pub pos: Vec3,
    /// The flight direction (unit once it has moved).
    pub dir: Vec3,
    pub speed: f32,
    rate: f32,
    delay: f32,
    homing: bool,
    life: f32,
    fade: f32,
    pub target: Option<u64>,
    visited: Vec<u64>,
    previous: Option<Vec3>,
    /// The attack met the map (flags bits 3/4): the flight ends next frame.
    on_map: bool,
}

fn len(v: Vec3) -> f32 {
    (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt()
}

fn unit(v: Vec3) -> Vec3 {
    let l = len(v);
    if l > 1e-6 { v.map(|c| c / l) } else { v }
}

/// vector_homing (0:46): turn `dir` toward `to` by at most `rate` radians;
/// the result is a unit vector.
fn home(dir: Vec3, to: Vec3, rate: f32) -> Vec3 {
    let (d, t) = (unit(dir), unit(to));
    let cos = (d[0] * t[0] + d[1] * t[1] + d[2] * t[2]).clamp(-1., 1.);
    let angle = cos.acos();
    if angle <= rate || angle < 1e-6 {
        return t;
    }
    let s = angle.sin();
    let (a, b) = ((angle - rate).sin() / s, rate.sin() / s);
    unit([0, 1, 2].map(|k| d[k] * a + t[k] * b))
}

/// searcher_search (FUN_14053fb80 as Mickey's thread calls it: nearest,
/// height ignored, all around, 0..2000 from `from`), skipping `visited`.
pub fn nearest(from: Vec3, candidates: &[Candidate], visited: &[u64]) -> Option<Candidate> {
    candidates
        .iter()
        .filter(|c| !visited.contains(&c.key))
        .map(|c| {
            let (dx, dz) = (c.centre[0] - from[0], c.centre[2] - from[2]);
            (c, (dx * dx + dz * dz).sqrt())
        })
        .filter(|(_, d)| *d <= SEARCH_FAR)
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(c, _)| *c)
}

impl Pearl {
    /// The spawner thread (L78): from the muzzle, 20° off Mickey's facing
    /// (`yaw`, scene) and 10° up, at the lock-on target or else the nearest
    /// enemy within 2000 of Mickey.
    pub fn launch(
        key: u64,
        muzzle: Vec3,
        yaw: f32,
        mickey: Vec3,
        lock: Option<u64>,
        candidates: &[Candidate],
    ) -> Self {
        let turn = yaw - LAUNCH_TURN;
        let dir = [turn.sin(), LAUNCH_RISE, turn.cos()];
        let target = lock.or_else(|| nearest(mickey, candidates, &[]).map(|c| c.key));
        Pearl {
            key,
            fx: key,
            pos: muzzle,
            dir,
            speed: 0.,
            rate: 0.,
            delay: HOMING_DELAY,
            homing: false,
            life: LIFE,
            fade: FADE,
            target,
            // searcher_add_target: the first target counts as visited.
            visited: target.into_iter().collect(),
            previous: None,
            on_map: false,
        }
    }

    /// One frame of `fly` (L924). `target` is the own target's point this
    /// frame, when it still exists. False once the effect is gone.
    pub fn step(&mut self, target: Option<Vec3>) -> bool {
        if self.life <= 0. {
            self.fade -= 1.;
            if self.fade <= 0. {
                return false;
            }
        }
        if self.homing
            && let Some(t) = target
        {
            let v = [0, 1, 2].map(|k| t[k] - self.pos[k]);
            self.dir = home(self.dir, v, self.rate);
        }
        self.previous = Some(self.pos);
        // vector_addf: along the normalised direction.
        let d = unit(self.dir);
        for (p, d) in self.pos.iter_mut().zip(d) {
            *p += d * self.speed;
        }
        self.speed = (self.speed + SPEED_STEP).min(MAX_SPEED);
        if self.homing {
            self.rate = (self.rate + RATE_STEP).min(MAX_RATE);
        } else if self.delay > 0. {
            self.delay -= 1.;
            if self.delay <= 0. {
                self.homing = true;
            }
        }
        if self.life > 0. {
            self.life -= 1.;
        }
        true
    }

    /// The hit callback (L894) saw its own target struck: the attack ends
    /// and a new one (`key`) flies from here at speed 0 to the nearest
    /// unvisited enemy within 2000 of Mickey, its direction kept but rising
    /// tan 5° when there is one. The life budget runs on.
    pub fn bounce(&mut self, key: u64, mickey: Vec3, candidates: &[Candidate]) {
        self.key = key;
        self.speed = 0.;
        self.rate = 0.;
        self.delay = HOMING_DELAY;
        self.homing = false;
        self.previous = None;
        let next = nearest(mickey, candidates, &self.visited);
        self.target = next.map(|c| c.key);
        if let Some(c) = next {
            if self.visited.len() == MEMORY {
                self.visited.remove(0);
            }
            self.visited.push(c.key);
            let d = unit(self.dir);
            self.dir = [d[0], RETARGET_RISE, d[2]];
        }
    }

    /// The fade has begun (`effect_fadeout`).
    pub fn fading(&self) -> bool {
        self.life <= 0.
    }

    pub fn previous(&self) -> Option<Vec3> {
        self.previous
    }

    /// The segment FUN_1403d0bb0 tests this frame: from last frame's place
    /// to this one, when the move was longer than [`MOVE_STEP`] and the
    /// attack has not met the map yet.
    pub fn map_segment(&self) -> Option<(Vec3, Vec3)> {
        let from = self.previous.filter(|_| !self.on_map)?;
        let d = [0, 1, 2].map(|k| self.pos[k] - from[k]);
        (len(d) > MOVE_STEP).then_some((from, self.pos))
    }

    /// FUN_1403d1960: the attack met the map.
    pub fn met_map(&mut self) {
        self.on_map = true;
    }

    /// `attack_is_hit_bg` seen by the flight: it ends with its effect killed.
    pub fn on_map(&self) -> bool {
        self.on_map
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn foe(key: u64, x: f32, z: f32) -> Candidate {
        Candidate {
            key,
            centre: [x, 0., z],
        }
    }

    #[test]
    fn the_orb_waits_a_frame_flies_straight_then_homes() {
        let mut p = Pearl::launch(1, [0.; 3], 0., [0.; 3], None, &[foe(7, 500., 0.)]);
        assert_eq!(p.target, Some(7));
        let d0 = p.dir;
        // 20° off +z (the scene's yaw runs opposite the engine's), 10° up.
        assert!((d0[0] + LAUNCH_TURN.sin()).abs() < 1e-5);
        assert_eq!(d0[1], LAUNCH_RISE);
        // Frame 1: speed 0, no move.
        assert!(p.step(Some([500., 0., 0.])));
        assert_eq!(p.pos, [0.; 3]);
        // Ten more frames: straight (homing starts with a rate of 0).
        for _ in 0..10 {
            p.step(Some([500., 0., 0.]));
        }
        let straight = unit(d0);
        for (a, b) in unit(p.dir).into_iter().zip(straight) {
            assert!((a - b).abs() < 1e-5);
        }
        assert_eq!(p.speed, 11.);
        // Homing now: it turns toward +x a little more each frame.
        p.step(Some([500., 0., 0.]));
        let after = p.dir;
        assert!(after[0] > straight[0]);
    }

    #[test]
    fn rate_and_speed_cap_and_the_life_ends_after_the_fade() {
        let mut p = Pearl::launch(1, [0.; 3], 0., [0.; 3], None, &[]);
        assert_eq!(p.target, None);
        let mut frames = 0;
        while p.step(None) {
            frames += 1;
        }
        assert_eq!(frames, 150 + 15);
        assert_eq!(p.speed, MAX_SPEED);
    }

    #[test]
    fn the_map_is_tested_only_on_moves_longer_than_two_and_once() {
        let mut p = Pearl::launch(1, [0.; 3], 0., [0.; 3], None, &[]);
        assert_eq!(p.map_segment(), None);
        // Moves of 0, 1 and 2 leave bit 2 clear; the fourth frame moves 3.
        for _ in 0..3 {
            p.step(None);
            assert_eq!(p.map_segment(), None);
        }
        p.step(None);
        let (from, to) = p.map_segment().unwrap();
        assert!((len([0, 1, 2].map(|k| to[k] - from[k])) - 3.).abs() < 1e-4);
        p.met_map();
        assert!(p.on_map());
        p.step(None);
        assert_eq!(p.map_segment(), None);
    }

    #[test]
    fn a_bounce_restarts_the_attack_toward_the_nearest_unvisited() {
        let foes = [foe(1, 100., 0.), foe(2, 300., 0.), foe(3, 3000., 0.)];
        let mut p = Pearl::launch(10, [0.; 3], 0., [0.; 3], None, &foes);
        assert_eq!(p.target, Some(1));
        for _ in 0..20 {
            p.step(None);
        }
        p.bounce(11, [0.; 3], &foes);
        assert_eq!((p.key, p.target, p.speed), (11, Some(2), 0.));
        assert_eq!(p.dir[1], RETARGET_RISE);
        // Foe 3 is out of reach; no one left.
        p.bounce(12, [0.; 3], &foes);
        assert_eq!(p.target, None);
        // A lock-on target wins over the nearest.
        let q = Pearl::launch(20, [0.; 3], 0., [0.; 3], Some(2), &foes);
        assert_eq!(q.target, Some(2));
    }
}

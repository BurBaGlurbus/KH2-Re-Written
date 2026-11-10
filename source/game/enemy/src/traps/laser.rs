//! Table 8 traps 3 to 5: the final Xemnas's crowd of lasers (B_EX170_LAST,
//! `atk_crowd_laser`). `special_last_xemnus_laser_start` (FUN_140537f30 ->
//! FUN_140538730) makes the manager DAT_142b59250 (FUN_1405380c0, 0xe28
//! bytes, +0xde0 its owner) and the task FUN_1405383f0 that runs it every
//! frame; `..._laser_attack` (FUN_1405383a0) sets its state 3 and clears its
//! clock, `..._laser_end` (FUN_1405383d0) its state 7, which ends the task.
//!
//! The crowd is 405 beams in 15 rings of 6 + 3k round the arena's centre
//! (FUN_14053a3f0). Each beam record (0x2c bytes) keeps its home position
//! (+0) and direction (+0x10), its segment (+0x20), state (+0x24) and timer
//! (+0x28); the segment (0x40 bytes) its velocity (+0x20), position (+0x30)
//! and alpha (+0x3c). Positions are the engine's (+Y down) and absolute: the
//! crowd is built round the world's origin, as the arena is.
//!
//! What the effects draw (FUN_14053a3f0 hands them over): element 0xe the
//! segments (a beam's look bytes, segment +0x3c..+0x3f), elements 0x46,
//! 0x45 and 0x46 the spark lists at +0 (where beams struck), +0xa0 (where
//! Reflect turned them back) and +0x140 (where beams went out). The host
//! starts those elements and passes the lists ([`Crowd::marks`]).
//!
//! Translated from the executable (Steam build 15194255). [U] The depth
//! sort of the lists (FUN_14053a7b0), the crowd's hum (FUN_1401de0c0
//! 0x5b518, faded out by FUN_1401de500 0x78) is not played, and the
//! executable's random stream DAT_140783ca0 is shared with other code: the
//! crowd keeps one of its own from 1.

use crate::script::{Fault, Memory, Slot};
use crate::traps::flare::{self, Shape};
use crate::world::{Ctx, Lcg, ObjId};

type Args = [Slot; 16];
type Vec3 = [f32; 3];

/// FUN_1405380c0: 5 × (6 + 9k) + (6 + 6 + 9k) + (3 + 6 + 9k) for k 0..5.
pub const BEAMS: usize = 405;
/// FUN_140538920: the attack a beam makes on what it touches (0x477).
pub const ATTACK: i32 = 0x477;
/// The beam's two spheres (kind 3): what Reflect turns back, what it hits.
const REFLECT_RADIUS: f32 = 200.;
const HIT_RADIUS: f32 = 50.;
/// The motion ids (+0x180) of Reflect's captures (254..=256) and of the
/// laser's own capture (270, 271).
const REFLECTING: std::ops::RangeInclusive<u32> = 254..=256;
const CAUGHT: std::ops::RangeInclusive<u32> = 270..=271;
/// Sounds (FUN_1401de150): a hit (0x5b51f), a reflected beam (0x5b531 when
/// the target's +0x6c8 bit 7 is set, 0x5b532 otherwise).
pub const HIT_SOUND: i32 = 0x5b51f;
pub const REFLECT_SOUND: i32 = 0x5b531;

/// Constants FUN_1405383f0 and its callees read.
const ACTIVATE_EVERY: f32 = 0.25; // 0x140623a1c
const ACTIVATE_AFTER: f32 = 140.0; // 0x140623be8
const ACTIVATE_HELD: f32 = 25.0; // 0x41c80000
const ATTACK_DELAY: f32 = 20.0; // 0x140623bc8
const FIRE_START: f32 = 10.0; // 0x41200000
const FIRE_SPEEDUP: f32 = 0.04; // 0x1406239e0
const FIRE_FLOOR_LATE: f32 = 0.15; // 0x1405b5328
const FIRE_FLOOR: f32 = 0.5; // 0x140623a4c
const LATE: f32 = 900.0; // 0x1405ff214
const DIE_AFTER: f32 = 1560.0; // 0x140601240
const DIE_SPEEDUP: f32 = 0.05; // 0x1406239e4
const DIE_MIN: f32 = 0.01; // 0x1406239d8
const DIE_MAX: f32 = 10.0; // 0x140623bb4
const SPEED: f32 = 40.0; // 0x1405b53a4
const FLY_FOR: f32 = 60.0; // 0x140623bd4
const DRIFT_FOR: f32 = 30.0; // 0x140623bcc
const RINGS: usize = 15;
const RING_RADIUS: f32 = 700.0; // 0x1405b560c
const RING_TOP: f32 = -700.0; // 0x140601248
const RING_STEP: f32 = 46.666_668; // 0x14060123c
const RING_TILT: f32 = 1.483_529_8; // 0x1405b6990
const RING_TILT_STEP: f32 = -0.098_901_99; // 0x140601244
/// 0x140601250: the point every beam starts out facing.
const CENTRE: Vec3 = [0., -100., 0.];

/// One beam: its record and its segment.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Beam {
    pub home: Vec3,
    pub home_direction: Vec3,
    /// +0x24: 0 out, 1 fading in, 2 shown, 3 flying, 4 drifting, 5 going,
    /// 6 back home.
    pub state: u8,
    pub timer: f32,
    pub position: Vec3,
    pub velocity: Vec3,
    /// Segment +0x3c, the look's first byte.
    pub alpha: u8,
    /// Segment +0x3d..+0x3f: the look's frame, turn and size bytes. The
    /// segment starts as an identity matrix, so the look first reads as the
    /// float 1.0 (FUN_14053a3f0); the fade-in writes 0, 0 and 10.
    pub marks: [u8; 3],
}

impl Beam {
    /// Segment +0x3c..+0x3f as the effect reads them.
    pub fn look(&self) -> [u8; 4] {
        [self.alpha, self.marks[0], self.marks[1], self.marks[2]]
    }

    /// What the effect's draw wrote back (the frame, and the alpha a shape
    /// that does not loop clears).
    pub fn set_look(&mut self, look: [u8; 4]) {
        self.alpha = look[0];
        self.marks = [look[1], look[2], look[3]];
    }
}

/// A 0x10-byte entry of the crowd's spark lists: a point (engine frame) and
/// its look (alpha, frame, turn, size in tenths).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Mark {
    pub at: Vec3,
    pub look: [u8; 4],
}

/// +0: 10 marks where beams struck; +0xa0: 10 where Reflect turned them;
/// +0x140: 200 where beams went out.
pub const STRUCK_MARKS: usize = 10;
pub const REFLECTED_MARKS: usize = 10;
pub const GONE_MARKS: usize = 200;
/// The look a new mark takes: alpha 0x80, size 3 (FUN_140538920) or 6
/// (FUN_1405393e0).
const MARK_ALPHA: u8 = 0x80;
const MARK_SIZE: u8 = 30;
const GONE_SIZE: u8 = 60;
/// The exe's `rand / 0x1010102`: a byte from the shared random draw.
const TURN_DIVISOR: u32 = 0x0101_0102;

/// What a beam can reach (FUN_1403ba720 holds): its OBJ shape (kind 1, the
/// first FUN_1403b5650 finds) in the engine frame, absolute, the point it is
/// aimed at (FUN_1403b5cb0), its motion id (+0x180) with whether that motion
/// has played out (FUN_1403c7e70), and whether it is the player (+0x6c8 bit
/// 7, for the reflect sound).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Target {
    pub id: ObjId,
    pub body: Shape,
    pub aim: Vec3,
    pub motion: Option<(u32, bool)>,
    pub player: bool,
}

impl Target {
    fn caught(&self) -> bool {
        self.motion.is_some_and(|(m, _)| CAUGHT.contains(&m))
    }
}

/// A beam that touched a target this frame, where it was.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Contact {
    /// Reflect's capture turned it back (its sound is `sound`).
    Reflected { target: ObjId, at: Vec3, sound: i32 },
    /// It struck: attack [`ATTACK`] of the owner hits the target, then the
    /// owner's OBJ_ATTACK hears of it (vt+0xc0 then vt+0xe0).
    Struck { target: ObjId, at: Vec3 },
}

/// The manager DAT_142b59250.
#[derive(Clone, Debug, PartialEq)]
pub struct Crowd {
    /// +0xde0.
    pub owner: ObjId,
    /// +0xdc0: 0 build, 1 fade the beams in, 2 wait, 3 about to fire,
    /// 4 fire, 5 all at once, 6 wait, 7 end.
    pub state: u8,
    pub beams: Vec<Beam>,
    /// The spark lists (+0, +0xa0, +0x140; FUN_1405380c0 clears them).
    pub struck: Vec<Mark>,
    pub reflected: Vec<Mark>,
    pub gone: Vec<Mark>,
    /// +0xe08, +0xe0c: the clocks.
    clock: f32,
    pub age: f32,
    /// +0xe10: beams left to fade in.
    left: usize,
    /// +0xe18: ticks between shots; +0xe1c, +0xe20: between beams going out.
    fire_every: f32,
    die_every: f32,
    die_clock: f32,
    rng: Lcg,
}

impl Crowd {
    /// FUN_1405380c0.
    pub fn new(owner: ObjId) -> Self {
        Crowd {
            owner,
            state: 0,
            beams: vec![Beam::default(); BEAMS],
            struck: vec![Mark::default(); STRUCK_MARKS],
            reflected: vec![Mark::default(); REFLECTED_MARKS],
            gone: vec![Mark::default(); GONE_MARKS],
            clock: 0.,
            age: 0.,
            left: 0,
            fire_every: 0.,
            die_every: 0.,
            die_clock: 0.,
            rng: Lcg::default(),
        }
    }

    /// DAT_140783ca0's step and FUN_1405393e0's pick: `rand / ((n - 1 +
    /// 2^32) / n)`.
    fn pick(&mut self) -> usize {
        let n = self.beams.len() as u64;
        let r = u64::from(self.rng.step());
        (r / (1u64 << 32).div_ceil(n)) as usize
    }

    /// FUN_14053a3f0: the rings, each beam facing the centre from home.
    fn build(&mut self) {
        let (mut count, mut y, mut tilt, mut k) = (6usize, RING_TOP, RING_TILT, 0usize);
        for _ in 0..RINGS {
            let z = tilt.cos() * RING_RADIUS;
            for i in 0..count {
                let a = i as f32 * (std::f32::consts::TAU / count as f32);
                // FUN_1401aad20: a turn about Y. [I] Its sign.
                let (s, c) = a.sin_cos();
                let p = [z * s, y, z * c];
                let d = normalize(sub(CENTRE, p));
                if let Some(b) = self.beams.get_mut(k) {
                    b.position = p;
                    b.velocity = d;
                }
                k += 1;
            }
            count += 3;
            y += RING_STEP;
            tilt += RING_TILT_STEP;
        }
        for b in &mut self.beams {
            b.home = b.position;
            b.home_direction = b.velocity;
            b.set_look(1f32.to_le_bytes());
        }
    }

    /// Puts a mark at the first free entry of a list (alpha 0); a full list
    /// takes none.
    fn mark(list: &mut [Mark], at: Vec3, look: [u8; 4]) {
        if let Some(m) = list.iter_mut().find(|m| m.look[0] == 0) {
            *m = Mark { at, look };
        }
    }

    /// FUN_1405387a0 / FUN_140539700's choice: the partner when the player
    /// is caught, the player when the partner is, else either at even odds
    /// (a draw that is not negative takes the partner).
    fn aim(&mut self, index: usize, targets: &[Option<Target>; 2]) {
        let target = match targets {
            [Some(p), None] => Some(p),
            [None, Some(f)] => Some(f),
            [None, None] => None,
            [Some(p), Some(f)] => Some(if p.caught() {
                f
            } else if f.caught() || (self.rng.step() as i32) < 0 {
                p
            } else {
                f
            }),
        };
        let Some(b) = self.beams.get_mut(index) else {
            return;
        };
        if let Some(t) = target {
            b.velocity = normalize(sub(t.aim, b.position));
        }
        b.state = 3;
        b.timer = 0.;
    }

    /// FUN_1405383f0, one frame of `dt` ticks: the manager's state, then
    /// every beam (FUN_140539ab0). Returns what the beams touched.
    pub fn step(
        &mut self,
        dt: f32,
        owner_valid: bool,
        targets: &[Option<Target>; 2],
    ) -> Vec<Contact> {
        if !owner_valid {
            self.state = 7;
        }
        match self.state {
            0 => {
                self.build();
                self.state = 1;
                self.clock = 0.;
                self.age = 0.;
                self.left = self.beams.len();
            }
            1 if self.age >= ACTIVATE_AFTER => {
                while self.clock >= ACTIVATE_EVERY {
                    if self.left == 0 {
                        self.state = 2;
                        self.clock = 0.;
                        self.age = 0.;
                        break;
                    }
                    self.left -= 1;
                    self.beams[self.left].state = 1;
                    self.clock -= ACTIVATE_EVERY;
                }
            }
            1 => self.clock = ACTIVATE_HELD,
            3 if self.clock >= ATTACK_DELAY => {
                self.state = 4;
                self.clock = 0.;
                self.age = 0.;
                self.fire_every = FIRE_START;
                self.die_every = FIRE_START;
                self.die_clock = 0.;
            }
            4 => self.fire(dt, targets),
            5 => self.all_at_once(targets),
            _ => {}
        }
        let contacts = self.beams_step(dt, targets);
        self.clock += dt;
        self.age += dt;
        contacts
    }

    /// FUN_1405393e0: a shown beam flies at a target every `fire_every`
    /// ticks, sooner as the attack goes on; after 1560 ticks beams also go
    /// out, sooner and sooner.
    fn fire(&mut self, dt: f32, targets: &[Option<Target>; 2]) {
        let mut every = self.fire_every;
        if every <= self.clock {
            loop {
                for _ in 0..self.beams.len() {
                    let i = self.pick();
                    if self.beams[i].state == 2 {
                        self.aim(i, targets);
                        break;
                    }
                }
                every = self.fire_every;
                self.clock -= every;
                if self.clock < every {
                    break;
                }
            }
        }
        every -= dt * FIRE_SPEEDUP;
        let floor = if self.age >= LATE {
            FIRE_FLOOR_LATE
        } else {
            FIRE_FLOOR
        };
        self.fire_every = every.max(floor);
        if self.age <= DIE_AFTER {
            return;
        }
        while self.die_every <= self.die_clock {
            for _ in 0..self.beams.len() {
                let i = self.pick();
                if matches!(self.beams[i].state, 1..=3) {
                    // A mark where it goes, its turn from the shared draw.
                    if let Some(m) = self.gone.iter_mut().find(|m| m.look[0] == 0) {
                        let turn = (self.rng.step() / TURN_DIVISOR) as u8;
                        *m = Mark {
                            at: self.beams[i].position,
                            look: [MARK_ALPHA, 0, turn, GONE_SIZE],
                        };
                    }
                    self.beams[i].state = 5;
                    self.beams[i].timer = 0.;
                    break;
                }
            }
            self.die_clock -= self.die_every;
        }
        self.die_clock += dt;
        self.die_every = (self.die_every - dt * DIE_SPEEDUP).clamp(DIE_MIN, DIE_MAX);
    }

    /// FUN_140539700: once every beam is shown they all fly, and the
    /// manager waits (state 6). No trap in this build sets state 5.
    fn all_at_once(&mut self, targets: &[Option<Target>; 2]) {
        if self.beams.iter().any(|b| b.state != 2) {
            return;
        }
        for i in 0..self.beams.len() {
            self.aim(i, targets);
        }
        self.clock = 0.;
        self.fire_every = 0.;
        self.state = 6;
    }

    /// FUN_140539ab0.
    fn beams_step(&mut self, dt: f32, targets: &[Option<Target>; 2]) -> Vec<Contact> {
        let mut contacts = Vec::new();
        let firing = matches!(self.state, 4 | 5);
        let Self {
            beams,
            struck,
            reflected,
            rng,
            ..
        } = self;
        for b in beams.iter_mut() {
            match b.state {
                1 if b.alpha < 0x80 => {
                    b.alpha = b.alpha.saturating_add(10).min(0x80);
                    b.marks = [0, 0, 10];
                }
                1 => b.state = 2,
                3 => {
                    advance(b, dt);
                    let hit = targets.iter().flatten().find_map(|t| touch(b, t));
                    match hit {
                        Some(c) => {
                            b.state = 6;
                            // FUN_140538920: a mark where it touched; a
                            // strike's turn takes a step of the shared draw.
                            match c {
                                Contact::Struck { at, .. } => {
                                    if let Some(m) = struck.iter_mut().find(|m| m.look[0] == 0) {
                                        let turn = (rng.step() / TURN_DIVISOR) as u8;
                                        *m = Mark {
                                            at,
                                            look: [MARK_ALPHA, 0, turn, MARK_SIZE],
                                        };
                                    }
                                }
                                Contact::Reflected { at, .. } => {
                                    Self::mark(reflected, at, [MARK_ALPHA, 0, 0, MARK_SIZE])
                                }
                            }
                            contacts.push(c);
                        }
                        None if b.timer < FLY_FOR => b.timer += dt,
                        None => {
                            b.state = 6;
                            b.timer = 0.;
                        }
                    }
                }
                4 => {
                    advance(b, dt);
                    if b.timer < DRIFT_FOR {
                        b.timer += dt;
                    } else {
                        b.state = 6;
                        b.timer = 0.;
                    }
                }
                5 => {
                    b.alpha = 0;
                    b.state = 0;
                }
                6 => {
                    b.position = b.home;
                    b.velocity = b.home_direction;
                    b.alpha = 0;
                    b.state = if firing { 1 } else { 0 };
                }
                _ => {}
            }
        }
        contacts
    }

    /// The beams that are out where they can hit (state 3), for a probe.
    pub fn flying(&self) -> usize {
        self.beams.iter().filter(|b| b.state == 3).count()
    }
}

/// FUN_14053a060: the beam moves 40 units a tick along its velocity.
fn advance(b: &mut Beam, dt: f32) {
    for k in 0..3 {
        b.position[k] += b.velocity[k] * SPEED * dt;
    }
}

/// FUN_140538920: a beam within 200 of a target playing one of Reflect's
/// captures (254..256) that has not played out is turned back; else one
/// within 50 strikes. Either way the beam goes home (state 6).
fn touch(b: &Beam, t: &Target) -> Option<Contact> {
    let sphere = |r| Shape {
        kind: flare::SPHERE,
        radius: r,
        height: r,
        center: [b.position[0], b.position[1], b.position[2], 1.],
    };
    let reflecting = t
        .motion
        .is_some_and(|(m, ended)| REFLECTING.contains(&m) && !ended);
    if reflecting && flare::overlap(&sphere(REFLECT_RADIUS), &t.body) {
        let sound = REFLECT_SOUND + i32::from(!t.player);
        return Some(Contact::Reflected {
            target: t.id,
            at: b.position,
            sound,
        });
    }
    flare::overlap(&sphere(HIT_RADIUS), &t.body).then_some(Contact::Struck {
        target: t.id,
        at: b.position,
    })
}

fn sub(a: Vec3, b: Vec3) -> Vec3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

/// FUN_140142080 (a zero vector stays zero).
fn normalize(v: Vec3) -> Vec3 {
    let l = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    if l > 0. { v.map(|x| x / l) } else { v }
}

/// 8:3 FUN_140537f30: the crowd for the AI object's owner (a new one
/// replaces any other, as DAT_142b59250 is).
pub fn start(ctx: &mut Ctx<'_>, m: &mut Memory<'_>, args: &mut Args) -> Result<(), Fault> {
    let owner = ctx.sys_of_ai(m, args[0].value)?;
    ctx.world.laser = Some(Crowd::new(owner));
    Ok(())
}

/// 8:4 FUN_1405383a0.
pub fn attack(ctx: &mut Ctx<'_>, _: &mut Memory<'_>, _: &mut Args) -> Result<(), Fault> {
    if let Some(c) = ctx.world.laser.as_mut() {
        c.state = 3;
        c.clock = 0.;
    }
    Ok(())
}

/// 8:5 FUN_1405383d0: the task ends on its next run.
pub fn end(ctx: &mut Ctx<'_>, _: &mut Memory<'_>, _: &mut Args) -> Result<(), Fault> {
    if let Some(c) = ctx.world.laser.as_mut() {
        c.state = 7;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sora(at: Vec3, motion: Option<(u32, bool)>) -> Target {
        Target {
            id: 7,
            body: Shape {
                kind: flare::CYLINDER,
                radius: 35.,
                height: 55.,
                center: [at[0], at[1], at[2], 1.],
            },
            aim: at,
            motion,
            player: true,
        }
    }

    fn run_to_firing(c: &mut Crowd, t: &[Option<Target>; 2]) {
        for _ in 0..400 {
            c.step(1., true, t);
        }
        assert_eq!(c.state, 2, "every beam faded in");
        assert!(c.beams.iter().all(|b| b.state == 2));
        c.state = 3;
        c.clock = 0.;
        for _ in 0..21 {
            c.step(1., true, t);
        }
        assert_eq!(c.state, 4);
    }

    #[test]
    fn the_crowd_is_built_in_rings_facing_the_centre() {
        let mut c = Crowd::new(1);
        c.step(1., true, &[None, None]);
        assert_eq!(c.beams.len(), 405);
        let b = c.beams[0];
        assert!((b.position[1] + 700.).abs() < 1e-3);
        let r = b.position[0].hypot(b.position[2]);
        assert!((r - RING_TILT.cos() * 700.).abs() < 1e-2);
        let to_centre = normalize(sub(CENTRE, b.position));
        assert!((0..3).all(|k| (b.velocity[k] - to_centre[k]).abs() < 1e-5));
        // The last ring: 48 beams.
        let last = c.beams[405 - 48];
        assert!((last.position[1] - (-700. + 14. * RING_STEP)).abs() < 1e-2);
    }

    #[test]
    fn beams_carry_their_look_and_contacts_leave_marks() {
        let t = [Some(sora([0., -85., 0.], None)), None];
        let mut c = Crowd::new(1);
        c.step(1., true, &t);
        // Built segments are identity matrices: the look reads as 1.0.
        assert_eq!(c.beams[0].look(), 1f32.to_le_bytes());
        run_to_firing(&mut c, &t);
        assert_eq!(c.beams[0].look(), [0x80, 0, 0, 10]);
        let mut hit = None;
        for _ in 0..600 {
            if let Some(Contact::Struck { at, .. }) = c.step(1., true, &t).first() {
                hit = Some(*at);
                break;
            }
        }
        let at = hit.expect("a beam struck");
        let m = c.struck[0];
        assert_eq!(m.at, at);
        assert_eq!((m.look[0], m.look[1], m.look[3]), (0x80, 0, 30));
        let t = [Some(sora([0., -85., 0.], Some((255, false)))), None];
        for _ in 0..200 {
            if !c.step(1., true, &t).is_empty() {
                break;
            }
        }
        assert_eq!(c.reflected[0].look, [0x80, 0, 0, 30]);
    }

    #[test]
    fn fired_beams_strike_sora_and_reflect_turns_them_back() {
        let t = [Some(sora([0., -85., 0.], None)), None];
        let mut c = Crowd::new(1);
        run_to_firing(&mut c, &t);
        let mut struck = 0;
        for _ in 0..600 {
            for hit in c.step(1., true, &t) {
                assert!(matches!(hit, Contact::Struck { target: 7, .. }));
                struck += 1;
            }
        }
        assert!(struck > 10, "{struck} beams struck");
        let t = [Some(sora([0., -85., 0.], Some((255, false)))), None];
        let mut reflected = 0;
        for _ in 0..200 {
            for hit in c.step(1., true, &t) {
                assert!(matches!(
                    hit,
                    Contact::Reflected {
                        target: 7,
                        sound: REFLECT_SOUND,
                        ..
                    }
                ));
                reflected += 1;
            }
        }
        assert!(reflected > 0);
    }

    #[test]
    fn an_owner_gone_ends_the_crowd() {
        let mut c = Crowd::new(1);
        c.step(1., false, &[None, None]);
        assert_eq!(c.state, 7);
    }
}

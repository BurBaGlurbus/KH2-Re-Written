//! Shared pieces: vectors, the CRT `rand()` the games draw from, the random motion pick
//! (FUN_14055e110), the reaction commands the three games offer, and the event list.

pub type V3 = [f32; 3];

pub fn add(a: V3, b: V3) -> V3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
pub fn sub(a: V3, b: V3) -> V3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
pub fn scale(a: V3, s: f32) -> V3 {
    [a[0] * s, a[1] * s, a[2] * s]
}
pub fn dot(a: V3, b: V3) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
pub fn len(a: V3) -> f32 {
    dot(a, a).sqrt()
}
/// FUN_140142080: normalise in place, return the old length (zero stays zero).
pub fn normalize(a: &mut V3) -> f32 {
    let l = len(*a);
    if l > 0.0 {
        *a = scale(*a, 1.0 / l);
    }
    l
}

/// The game step (DAT_140717480 = 1.0 per frame).
pub const FRAME: f32 = 1.0;
/// DAT_1406239d8 / DAT_1405b60d4 / DAT_1405b22e8: centimetres <-> metres.
pub const CM: f32 = 0.01;

/// MSVC `rand()` (the games call it through FUN_14019bf20 / FUN_14019bf50 / FUN_14019be90).
#[derive(Clone, Debug)]
pub struct Rand {
    pub state: u32,
}

impl Rand {
    pub fn new(seed: u32) -> Self {
        Rand { state: seed }
    }
    pub fn rand(&mut self) -> i32 {
        self.state = self.state.wrapping_mul(214013).wrapping_add(2531011);
        ((self.state >> 16) & 0x7fff) as i32
    }
    /// FUN_14019bf20(x): `rand() * x / 32768` (DAT_1405b2ba0 = 1/32768).
    pub fn unit(&mut self, x: f32) -> f32 {
        self.rand() as f32 * x * (1.0 / 32768.0)
    }
    /// FUN_14019bf50(a, b).
    pub fn range(&mut self, a: f32, b: f32) -> f32 {
        self.rand() as f32 * (b - a) * (1.0 / 32768.0) + a
    }
    /// FUN_14019be90(n): 0..n-1.
    pub fn index(&mut self, n: u32) -> usize {
        (self.rand() as f32 * n as f32 * (1.0 / 32768.0)) as usize
    }
}

/// A motion list as the exe stores it: byte 0 is the blend handed to the class's
/// motion slot (vt+0xa0), the rest are motion numbers.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MotionList {
    pub blend: u8,
    pub motions: &'static [u8],
}

/// FUN_14055e110(obj, n, list, chance): with probability `chance` (always when
/// chance >= 1) one motion of the list, chosen uniformly.
pub fn pick_motion(rng: &mut Rand, list: &MotionList, chance: f32) -> Option<(u8, u8)> {
    if chance < 1.0 && chance < rng.unit(1.0) {
        return None;
    }
    let i = rng.index(list.motions.len() as u32);
    Some((list.motions[i], list.blend))
}

/// Reaction commands offered through FUN_1403b2850(manager, 1, cmd, target, 1, 100).
/// Names from the installed `msg/us/sys.bar` (cmd table, rc-enemies inventory).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Command {
    /// 461 "Save" (Hunny Slider: Pooh is out of reach).
    Save = 461,
    /// 496 "Grab" (A Blustery Rescue: take Pooh's hand).
    GrabPooh = 496,
    /// 497 "Rescue" (A Blustery Rescue: reach Piglet while holding Pooh).
    Rescue = 497,
    /// 498 "Grab" (Hunny Slider: the gopher).
    GrabGopher = 498,
    /// 565 "Bounce" (Balloon Bounce: the timed press).
    Bounce = 565,
    /// 578 "Wee Tornado".
    WeeTornado = 578,
    /// 579 "Giant Tornado".
    GiantTornado = 579,
}

/// Who an event is about.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Who {
    Player,
    Pooh,
    /// Hunny Slider's sled object 0x661 (player +0xe90).
    Sled,
    Piglet,
    /// An index into the game's object list.
    Object(usize),
}

#[derive(Clone, Debug, PartialEq)]
pub enum ObjEvent {
    /// Offer a reaction command this frame.
    Offer(Command),
    /// Play a motion now (FUN_1403c86a0 / FUN_1403c6dc0 / class vt+0xa0).
    Motion { who: Who, motion: u16, blend: f32 },
    /// Queue a motion after the current one (FUN_1403c8310).
    QueueMotion { who: Who, motion: u16 },
    /// Signal to the mission script (FUN_1403aabe0).
    Signal(i32),
    /// Add to a mission counter (FUN_1403fb2b0(delta, counter)).
    Score { counter: u8, delta: i32 },
    /// MGJump +0x7eac moved (FUN_1405472a0 / FUN_140548010).
    Combo(i32),
    /// Switch the player's physics mode (FUN_1403b4da0).
    PhysicsMode(u32),
    /// Spawn the area's spawn groups with these names (FUN_1405537c0 -> FUN_1403a5230).
    SpawnGroups(Vec<[u8; 4]>),
    /// A prize burst (FUN_140562c50 -> FUN_140428710 per prize).
    Prizes(Vec<Prize>),
    /// Remove an object (flags 4 | 0x4000 on +0xd48).
    Remove(Who),
    /// A sound / effect number played on an object (class vt+0x98).
    Effect { who: Who, id: u32 },
}

/// One prize thrown by a popped balloon (the fields FUN_140562c50 writes).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Prize {
    /// Prize kind 0/1/2 (10 / 5 / 1 points).
    pub kind: u8,
    pub pos: V3,
    /// +0x138: fan angle `i * 2pi / n - pi`.
    pub angle: f32,
    /// +0xf8: ring number * MCF2 +0xbc.
    pub ring_speed: f32,
    /// +0x140 MCF2 +0xc4, +0x14c MCF2 +0xc0, +0x100 MCF2 +0xc8, +0xfc 120.0.
    pub tilt: f32,
    pub lift: f32,
    pub spread: f32,
    pub up: f32,
}

impl Prize {
    /// FUN_1404290d0, one frame of a thrown prize: after its start delay
    /// (+0xf8, here `ring_speed`) the angle (+0x138) turns by +0x140 (`tilt`)
    /// and the radius (+0x144, `radius`) grows by +0x14c (`lift`); the prize
    /// sits on the circle (cos, sin, 0) * radius about the balloon (+0x108,
    /// `centre`). It may be taken once its age passes +0x100 (`spread`) and
    /// is gone at +0xfc (`up`, 120). Returns false when it is gone.
    pub fn step(&mut self, centre: V3, age: &mut f32, radius: &mut f32) -> bool {
        if self.ring_speed <= *age {
            self.angle += FRAME * self.tilt;
            *radius += FRAME * self.lift;
        }
        let a = wrap_angle(self.angle);
        self.angle = a;
        self.pos = add(centre, scale([a.cos(), a.sin(), 0.0], *radius));
        *age += FRAME;
        *age < self.up
    }

    /// FUN_1404290d0's test before the pickup (FUN_140429610).
    pub fn takeable(&self, age: f32) -> bool {
        self.spread <= age && age != self.spread
    }
}

/// FUN_14055bbe0 and its inline copies: an angle back into -pi..pi.
pub fn wrap_angle(mut a: f32) -> f32 {
    use std::f32::consts::{PI, TAU};
    if a <= 0.0 {
        while a < -PI {
            a += TAU;
        }
    } else {
        while PI < a {
            a -= TAU;
        }
    }
    a
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prize_waits_then_spins_out_and_ends() {
        let mut p = Prize {
            kind: 0,
            pos: [0.0; 3],
            angle: 0.0,
            ring_speed: 2.0,
            tilt: 0.5,
            lift: 10.0,
            spread: 1.0,
            up: 4.0,
        };
        let (mut age, mut r) = (0.0, 0.0);
        assert!(p.step([100.0, 0.0, 0.0], &mut age, &mut r));
        assert_eq!((age, r), (1.0, 0.0));
        assert!(p.step([100.0, 0.0, 0.0], &mut age, &mut r));
        assert!(p.takeable(age));
        assert!(p.step([100.0, 0.0, 0.0], &mut age, &mut r));
        assert_eq!(r, 10.0);
        assert!((p.pos[0] - (100.0 + 10.0 * 0.5f32.cos())).abs() < 1e-4);
        assert!(!p.step([100.0, 0.0, 0.0], &mut age, &mut r));
    }

    #[test]
    fn rand_matches_msvc() {
        let mut r = Rand::new(1);
        assert_eq!(r.rand(), 41);
        assert_eq!(r.rand(), 18467);
    }

    #[test]
    fn motion_pick_is_from_the_list() {
        static M: [u8; 3] = [4, 5, 0x0a];
        let l = MotionList {
            blend: 1,
            motions: &M,
        };
        let mut r = Rand::new(7);
        for _ in 0..50 {
            let (m, b) = pick_motion(&mut r, &l, 1.0).unwrap();
            assert!(M.contains(&m));
            assert_eq!(b, 1);
        }
    }
}

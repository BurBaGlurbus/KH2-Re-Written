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

/// A voice list as the exe stores it: byte 0 is the priority, the rest are
/// line numbers. Every class of the three games forwards its vt+0xa0 to
/// FUN_1403dad90, which asks the object's YS::VOICE_EE (+0xbb4) for the
/// line (FUN_1403ce580); these are not motions.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct VoiceList {
    pub priority: u8,
    pub lines: &'static [u8],
}

/// FUN_14055e110(obj, n, list, chance): with probability `chance` (always
/// when chance >= 1) one line of the list, chosen uniformly, with the list's
/// priority.
pub fn pick_voice(rng: &mut Rand, list: &VoiceList, chance: f32) -> Option<(u8, u8)> {
    if chance < 1.0 && chance < rng.unit(1.0) {
        return None;
    }
    let i = rng.index(list.lines.len() as u32);
    Some((list.lines[i], list.priority))
}

/// An object's chatter (FUN_14055e1d0 registers it, FUN_14055e040 runs
/// them all each frame): every `min..max` frames (drawn anew each time) a
/// line of its list at the list's priority.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Chatter {
    pub list: &'static VoiceList,
    min: f32,
    max: f32,
    left: f32,
}

impl Chatter {
    pub fn new(list: &'static VoiceList, min: f32, max: f32, rng: &mut Rand) -> Self {
        Chatter {
            list,
            min,
            max,
            left: rng.range(min, max),
        }
    }

    /// One frame; the line asked for, when the wait ran out.
    pub fn step(&mut self, rng: &mut Rand) -> Option<(u8, u8)> {
        self.left -= FRAME;
        if 0.0 < self.left {
            return None;
        }
        let i = rng.index(self.list.lines.len() as u32);
        self.left = rng.range(self.min, self.max);
        Some((self.list.lines[i], self.list.priority))
    }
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
    /// Play a motion now (FUN_1403c86a0 / FUN_1403c6dc0).
    Motion { who: Who, motion: u16, blend: f32 },
    /// Ask the object's voice for a line (class vt+0xa0 -> FUN_1403dad90).
    Voice { who: Who, line: u16, priority: i32 },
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

/// What a thrown prize did this frame (FUN_1404290d0).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PrizeStep {
    /// Still flying out.
    Flying,
    /// The player took it: it flies in (`PrizeFlight`) and scores now.
    Taken,
    /// Its life (+0xfc) is over; the game's slot 7 (vt+0x38) decides
    /// whether it goes (FUN_140549a10).
    Expired,
}

/// The pickup sound (descriptor DAT_1405d5780 +0xc, FUN_1401de150).
pub const PRIZE_SOUND: u32 = 10007;
/// DAT_140755070: the frames a taken prize flies in. MGOarashi's ctor sets
/// it to MCF2 +0x24 and MGHachimitsu to the course's +0x24
/// (FUN_14042a6c0); MGJump leaves it, so 80 until another game sets it.
pub const PRIZE_FLIGHT: f32 = 80.0;
/// FUN_1402e2e10: the place prizes fly to is the player's position plus
/// his rotation of (0, -80, 0) (player +0xe38, reached through his
/// vt+0x188 +0x30), 80 above his feet.
pub const PRIZE_TARGET_LIFT: f32 = 80.0;

impl Prize {
    /// FUN_1404290d0, one frame of a thrown prize: after its start delay
    /// (+0xf8, here `ring_speed`) the angle (+0x138) turns by +0x140 (`tilt`)
    /// and the radius (+0x144, `radius`) grows by +0x14c (`lift`); the prize
    /// sits on the circle (cos, sin, 0) * radius about the balloon (+0x108,
    /// `centre`). Once its age is past +0x100 (`spread`) the player's test
    /// (FUN_140429610 -> his vt+0x198) is asked; then the age counts on to
    /// +0xfc (`up`, 120).
    pub fn step(
        &mut self,
        centre: V3,
        age: &mut f32,
        radius: &mut f32,
        touch: impl FnOnce(V3) -> bool,
    ) -> PrizeStep {
        if self.ring_speed <= *age {
            self.angle += FRAME * self.tilt;
            *radius += FRAME * self.lift;
        }
        let a = wrap_angle(self.angle);
        self.angle = a;
        self.pos = add(centre, scale([a.cos(), a.sin(), 0.0], *radius));
        if self.spread <= *age && *age != self.spread && touch(self.pos) {
            return PrizeStep::Taken;
        }
        *age += FRAME;
        if self.up <= *age {
            PrizeStep::Expired
        } else {
            PrizeStep::Flying
        }
    }
}

/// A taken prize flying in to the player (FUN_140428af0, swapped in by
/// FUN_1404290d0 when the player takes it).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PrizeFlight {
    pub kind: u8,
    pub pos: V3,
    angle: f32,
    tilt: f32,
    radius: f32,
    /// +0x108..: the balloon's offset from the player at the take,
    /// normalised, and its length (+0x114).
    dir: V3,
    dist: f32,
    /// +0x3c: frames left, from `total`.
    left: f32,
    total: f32,
    /// +0x16: the prize's alpha, 255 * left / total.
    pub alpha: u8,
}

impl PrizeFlight {
    /// At the take: the balloon centre less the player's target,
    /// normalised (FUN_140142080), and the frames reset to `total`.
    pub fn new(prize: &Prize, centre: V3, radius: f32, target: V3, total: f32) -> Self {
        let mut dir = sub(centre, target);
        let dist = normalize(&mut dir);
        PrizeFlight {
            kind: prize.kind,
            pos: prize.pos,
            angle: prize.angle,
            tilt: prize.tilt,
            radius,
            dir,
            dist,
            left: total,
            total,
            alpha: 255,
        }
    }

    /// FUN_140428af0: one frame less; the circle and the balloon's offset
    /// both shrink by left / total about the player's target; the angle
    /// keeps turning. Returns false when the frames run out.
    pub fn step(&mut self, target: V3) -> bool {
        self.left -= FRAME;
        if self.left <= 0.0 {
            return false;
        }
        self.angle += FRAME * self.tilt;
        let f = self.left / self.total;
        let a = wrap_angle(self.angle);
        let ring = scale([a.cos(), a.sin(), 0.0], f * self.radius);
        self.pos = add(ring, add(scale(self.dir, self.dist * f), target));
        self.alpha = (f * 255.0) as i32 as u8;
        true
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
        let c = [100.0, 0.0, 0.0];
        // Not asked before its age passes +0x100.
        let never = |_| -> bool { panic!("asked too early") };
        assert_eq!(p.step(c, &mut age, &mut r, never), PrizeStep::Flying);
        assert_eq!((age, r), (1.0, 0.0));
        assert_eq!(p.step(c, &mut age, &mut r, never), PrizeStep::Flying);
        assert_eq!(p.step(c, &mut age, &mut r, |_| false), PrizeStep::Flying);
        assert_eq!(r, 10.0);
        assert!((p.pos[0] - (100.0 + 10.0 * 0.5f32.cos())).abs() < 1e-4);
        assert_eq!(p.step(c, &mut age, &mut r, |_| false), PrizeStep::Expired);
    }

    #[test]
    fn taken_prize_flies_in_to_the_target() {
        let p = Prize {
            kind: 1,
            pos: [110.0, 0.0, 0.0],
            angle: 0.0,
            ring_speed: 0.0,
            tilt: 0.0,
            lift: 0.0,
            spread: 0.0,
            up: 120.0,
        };
        let mut f = PrizeFlight::new(&p, [100.0, 0.0, 0.0], 10.0, [0.0, -80.0, 0.0], 4.0);
        assert!(f.step([0.0, -80.0, 0.0]));
        // 3/4 of the ring (7.5) and of the offset (sqrt(100^2 + 80^2)).
        let off = (100.0f32 * 100.0 + 80.0 * 80.0).sqrt() * 0.75;
        let want = [
            7.5 + 100.0 / (100.0f32.hypot(80.0)) * off,
            -80.0 + 80.0 / 100.0f32.hypot(80.0) * off,
        ];
        assert!((f.pos[0] - want[0]).abs() < 1e-3 && (f.pos[1] - want[1]).abs() < 1e-3);
        assert_eq!(f.alpha, 191);
        assert!(f.step([0.0, -80.0, 0.0]) && f.step([0.0, -80.0, 0.0]));
        assert!(!f.step([0.0, -80.0, 0.0]));
    }

    #[test]
    fn rand_matches_msvc() {
        let mut r = Rand::new(1);
        assert_eq!(r.rand(), 41);
        assert_eq!(r.rand(), 18467);
    }

    #[test]
    fn voice_pick_is_from_the_list() {
        static M: [u8; 3] = [4, 5, 0x0a];
        let l = VoiceList {
            priority: 1,
            lines: &M,
        };
        let mut r = Rand::new(7);
        for _ in 0..50 {
            let (m, b) = pick_voice(&mut r, &l, 1.0).unwrap();
            assert!(M.contains(&m));
            assert_eq!(b, 1);
        }
    }

    #[test]
    fn chatter_speaks_once_its_wait_runs_out() {
        static L: VoiceList = VoiceList {
            priority: 1,
            lines: &[4, 5],
        };
        let mut r = Rand::new(3);
        let mut c = Chatter::new(&L, 10.0, 20.0, &mut r);
        let mut said = Vec::new();
        for t in 0..200 {
            if let Some((line, p)) = c.step(&mut r) {
                assert!(L.lines.contains(&line) && p == 1);
                said.push(t);
            }
        }
        assert!(said.len() >= 9 && said.len() <= 20, "{said:?}");
        assert!(said.windows(2).all(|w| (9..=21).contains(&(w[1] - w[0]))));
    }
}

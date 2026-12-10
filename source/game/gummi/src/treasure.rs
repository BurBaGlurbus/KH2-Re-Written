//! The treasures of a Gummi flight (gb::TREASURE_ITEM).
//!
//! An enemy may carry a treasure: obj+0x21c, the last word of the 32-byte
//! block its spawn slot copies to obj+0x200 (FUN_1401e74b0). When it is
//! destroyed (FUN_140214350) or its script drops its prizes (3:166,
//! FUN_1402146a0), a carried treasure whose treasure.bin row
//! (FUN_140208240: the route, the level without EX, the place = the carried
//! number) is not yet obtained in the save (FUN_1402087c0) flies to the ship
//! instead of the prizes (FUN_140208a70 makes it, FUN_140208cd0 runs it).
//! Picked up, the item window shows its item (FUN_140233820), the row goes
//! on the flight's found list (FUN_1402081e0, DAT_140af5330) with sound
//! 0xf36d1, and the save write sets its bit (FUN_1402080f0).
//!
//! At the goal (FUN_140207400's state 2) the prizes the run earned go on the
//! same list: the first clear's prize (FUN_1402082e0(0)) and, past a route's
//! first level-1 flight (FUN_140209980), the rank prizes up to the rank
//! reached, each unless the save has it.
//!
//! Places are in the rail's frame (FUN_1401e8300 at the start; the effect is
//! drawn through FUN_1401e8140), where the ship's own place is
//! (FUN_1401e6c20).

/// obj+0x21c: the treasure an enemy carries (0 none), the spawn block's
/// +0x1c.
pub fn carried(params: &[u8; 32]) -> u32 {
    u32::from_le_bytes([params[0x1c], params[0x1d], params[0x1e], params[0x1f]])
}

/// FUN_140208cd0 state 0: the effect element, 0x29, or 0x2a when the row's
/// flag (+0xc) has bit 0.
pub fn effect_element(flag: u32) -> u16 {
    0x29 + (flag & 1) as u16
}

/// The pick-up sound (FUN_140212650(0xf36d1)).
pub const PICKUP_SOUND: u32 = 0xf36d1;

/// The most the found list holds (DAT_140af5330, 0x80 pointers).
pub const FOUND_MAX: usize = 0x80;

/// DAT_1405b2300: the most the way turns a frame (10 degrees).
pub const TURN: f32 = 0.174_532_92;
/// DAT_140623bf8 / DAT_1405b5580: the distances the speed and size are
/// read between; DAT_1405b557c their span.
pub const NEAR: f32 = 300.;
pub const FAR: f32 = 1500.;
const SPAN: f32 = 1200.;
/// Speed 15 + 25 f (DAT_140623bc0, DAT_1405b5574) and size 0.7 + 1.3 f
/// (DAT_140623a54, DAT_1405b5570), f the distance's share of the span.
const SPEED: (f32, f32) = (15., 25.);
const SIZE: (f32, f32) = (0.7, 1.3);
/// DAT_1405b5578: within this the treasure is caught.
pub const CATCH: f32 = 150.;
/// The catch's frames (0x41f00000) and each frame's keep (DAT_1405b137c):
/// the place keeps 0.6 of itself and takes 0.4 of the ship's, the size
/// keeps 0.6.
pub const CATCH_FRAMES: f32 = 30.;
const KEEP: f32 = 0.6;

fn sub(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn norm(v: [f32; 3]) -> ([f32; 3], f32) {
    let l = dot(v, v).sqrt();
    if l > 0. {
        ([v[0] / l, v[1] / l, v[2] / l], l)
    } else {
        (v, 0.)
    }
}

/// FUN_140217fa0: `v` turned toward `target` by their angle, at most `max`
/// (radians), about the axis across both; unit length. A way that already
/// points at the target, or one with no axis across, stays.
pub fn turn_toward(v: [f32; 3], target: [f32; 3], max: f32) -> [f32; 3] {
    let (v, _) = norm(v);
    let (t, lt) = norm(target);
    if lt == 0. {
        return v;
    }
    let c = dot(v, t);
    if c >= 1. {
        return v;
    }
    let angle = c.max(-1.).acos().min(max);
    let (k, lk) = norm(cross(v, t));
    if lk == 0. {
        return v;
    }
    // Rodrigues: k is across v, so k (k . v) drops out.
    let kv = cross(k, v);
    let (s, cs) = angle.sin_cos();
    norm([
        v[0] * cs + kv[0] * s,
        v[1] * cs + kv[1] * s,
        v[2] * cs + kv[2] * s,
    ])
    .0
}

/// One treasure in flight (gb::TREASURE_ITEM, 0x50 bytes).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Item {
    /// +0x30: 0 made, 1 flying, 2 caught, 3 picked up, 4 done.
    pub state: u8,
    /// +8: the place.
    pub at: [f32; 3],
    /// +0x18: the way (unit once it has flown a frame).
    pub dir: [f32; 3],
    /// +0x34: the effect's size.
    pub scale: f32,
    /// +0x38: the catch's frames left.
    pub timer: f32,
}

/// What a frame did to a treasure.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    Flying,
    /// State 3: the item window, the found list and the sound.
    PickedUp,
    Done,
}

impl Item {
    /// FUN_140208a70: at the enemy's place, its way first away from the
    /// ship (place - ship).
    pub fn new(at: [f32; 3], ship: [f32; 3]) -> Self {
        Item {
            state: 0,
            at,
            dir: sub(at, ship),
            scale: 0.,
            timer: 0.,
        }
    }

    /// FUN_140208cd0 for one frame of `dt` against the ship's place. State
    /// 0 (the effect's start, the caller's) flies on the same frame.
    pub fn tick(&mut self, ship: [f32; 3], dt: f32) -> Step {
        match self.state {
            0 | 1 => {
                self.state = 1;
                let (_, dist) = norm(sub(ship, self.at));
                self.dir = turn_toward(self.dir, sub(ship, self.at), TURN * dt);
                let f = (dist.clamp(NEAR, FAR) - NEAR) / SPAN;
                let speed = f * SPEED.1 + SPEED.0;
                for (at, dir) in self.at.iter_mut().zip(self.dir) {
                    *at += dir * speed * dt;
                }
                self.scale = f * SIZE.1 + SIZE.0;
                if dist < CATCH {
                    self.state = 2;
                    self.timer = CATCH_FRAMES;
                }
            }
            2 => {
                // FUN_140140230(place, place, ship, 0.6).
                for (at, ship) in self.at.iter_mut().zip(ship) {
                    *at = ship * (1. - KEEP) + *at * KEEP;
                }
                self.scale *= KEEP;
                if self.timer <= 0. {
                    self.state = 3;
                }
            }
            3 => {
                self.state = 4;
                return Step::PickedUp;
            }
            _ => return Step::Done,
        }
        self.timer -= dt;
        Step::Flying
    }
}

/// FUN_140207400's state 2: the prizes (FUN_1402082e0's argument: 0 the
/// first clear's, 1..=6 the rank prizes) a run that reached `ranks` rank
/// steps (DAT_140af4204) earns; only the first clear's on a route's first
/// level-1 flight (`first`, FUN_140209980).
pub fn goal_prizes(first: bool, ranks: u32) -> Vec<usize> {
    if first {
        vec![0]
    } else {
        (0..=6).take_while(|&n| n as u32 <= ranks).collect()
    }
}

/// FUN_1402082e0's argument for a prize the result's panel hands out, in
/// its order (DAT_140623d10 then DAT_1405b62f0: 0..=6, ended by -1).
pub const RESULT_PRIZE_ORDER: [usize; 7] = [0, 1, 2, 3, 4, 5, 6];

/// The item window's three looks (HUD +0x2a8, FUN_140233580): SEQD 8
/// groups (appear, loop, close).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Notice {
    /// A treasure picked up in flight (FUN_140233820).
    Treasure,
    /// A rank prize (FUN_1402337d0, +0x1d).
    Prize,
    /// The first clear's prize (FUN_140233870, +0x1c).
    FirstClear,
}

impl Notice {
    pub fn groups(self) -> [i32; 3] {
        match self {
            Notice::Treasure => [0x11, 0x12, 0x10],
            Notice::Prize => [0xe, 0xf, 0xd],
            Notice::FirstClear => [0x17, 0x18, 0x16],
        }
    }
}

/// The item window's time up (+0x14 = 120.0).
pub const NOTICE_FRAMES: f32 = 120.;

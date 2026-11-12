//! Crowds: the objentry type 0x16 objects whose members are not objects but
//! records of one shared sprite pool (YS::MASSOBJ, FUN_1404128d0): each
//! member is a point the crowd object's own effect draws (the program 203
//! point draw, FUN_140412450 → FUN_1404d7ed0). Translated from the executable
//! (Steam build 15194255).
//!
//! FUN_1404129d0 picks the class by the objentry's sub type: 2 is
//! YS::CROWD_M_EX660 (FUN_140425990), 3 YS::CROWD_M_EX760 (FUN_140427570).
//! Every spawn of one of these adds its members to the one pool object of
//! its objentry (FUN_14041f7c0). Positions here are the engine's (+Y down).
//!
//! A member is a small state machine (its record's callback, `State`): it
//! stands, runs in, scatters, leaves the crowd, is thrown, or turns into a
//! real enemy of the kind its table names (FUN_14041ea20 through the object
//! factory). The M_EX760 crowd keeps the 1000-Heartless count
//! (FUN_140427d30); the M_EX660 crowd, in its charge (spawn argument 2 =
//! 100), sends its nearest members at Sora as its enemies fall and raises
//! signal 0x9d when the last is gone (FUN_140425200). What the host owns
//! (the view, the factory, the enemy list, the floor) is the [`Host`].
use crate::world::Lcg;

/// FUN_1404129d0's sub types.
pub const SUB_M_EX660: u8 = 2;
pub const SUB_M_EX760: u8 = 3;
/// The objentry type of a crowd (FUN_1403df930 case 0x16).
pub const OBJECT_TYPE: u8 = 0x16;
/// The pools' record counts (FUN_14041f5f0's last argument).
pub const POOL_M_EX660: usize = 1500;
pub const POOL_M_EX760: usize = 2000;
/// DAT_1405b4d30: the generator's words as a unit float.
const UNIT: f32 = 1.0 / 4_294_967_296.0;
/// FUN_1403f3dd0(p, p, 1000, 200, 4): the floor is looked for from 200 over
/// the point to 1200 under it, in collision mask 4.
pub const FLOOR_UP: f32 = 200.;
pub const FLOOR_DOWN: f32 = 1000.;
pub const FLOOR_MASK: u32 = 4;

/// What a member's table says (DAT_140754ea0, DAT_140755020, DAT_140755030):
/// the sprite group, the objentry of the real enemy it becomes and that
/// enemy's height over the member.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Kind {
    pub group: u8,
    pub enemy: u32,
    pub height: f32,
}

pub const M_EX660_KIND: Kind = Kind {
    group: 0,
    enemy: 0x558,
    height: 64.,
};
pub const M_EX760_KIND: Kind = Kind {
    group: 0,
    enemy: 0x5bc,
    height: 115.2,
};
pub const M_EX760_RARE: Kind = Kind {
    group: 1,
    enemy: 0x5bd,
    height: 115.2,
};

/// One record of the pool.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Member {
    /// Where it stands (FUN_14041e940's +0x28) and where it is drawn (+0).
    pub base: [f32; 3],
    pub position: [f32; 3],
    pub kind: Kind,
    /// +0x14: the sprite group it is drawn with (its kind's at first).
    pub sprite: u8,
    /// +0x15: the alpha byte (0 hides it, 0x80 full).
    pub alpha: u8,
    /// +0x17: the flip-book frame byte (0xff starts a loop at random,
    /// FUN_1404118e0). A mode 0 pool (FUN_140411840's type; FUN_14041f660
    /// passes 0) hands it to the point draw as the point's +0xf, which
    /// FUN_1404d7ed0 steps, and FUN_140411ea0 copies the stepped byte back
    /// each frame. (+0x16, 0xff from FUN_14041e940, goes to the point's
    /// +0xe, which the program 203 draw does not read.)
    pub frame: u8,
    /// +0x49: the M_EX660 sway phase (0..8).
    pub phase: u8,
    /// +0x4a: the M_EX760 group (its spawn).
    pub group: u8,
    /// +0x50: the callback.
    pub state: State,
    /// +0x38: the velocity a callback moves it by.
    pub velocity: [f32; 3],
    /// +0x44: a timer in frames.
    pub timer: f32,
    /// +0x48: a frame count.
    pub count: u8,
    /// +0x58: argument 1 of the real enemy it makes (M_EX660: its lift).
    pub arg: i32,
}

impl Member {
    fn new(at: [f32; 3], kind: Kind) -> Self {
        Member {
            base: at,
            position: at,
            kind,
            sprite: kind.group,
            alpha: 0x80,
            frame: 0xff,
            phase: 0,
            group: 0,
            state: State::Idle,
            velocity: [0.; 3],
            timer: 0.,
            count: 0,
            arg: 0,
        }
    }
}

/// The floor under a point (FUN_1403f3dd0's ray), as the host's collision
/// answers it: the point on the floor, or `None` where there is none.
pub trait Floor {
    fn floor(&self, from: [f32; 3], to: [f32; 3], mask: u32) -> Option<[f32; 3]>;
}

/// FUN_1403f3dd0: the point dropped to the floor, or left as it was.
pub fn drop_to_floor(floor: &impl Floor, p: [f32; 3]) -> [f32; 3] {
    let from = [p[0], p[1] - FLOOR_UP, p[2]];
    let to = [p[0], p[1] + FLOOR_DOWN + FLOOR_UP, p[2]];
    floor.floor(from, to, FLOOR_MASK).unwrap_or(p)
}

fn unit(word: u32) -> f32 {
    word as f32 * UNIT
}

/// FUN_140425990: an M_EX660 spawn's 49 members, a 7 x 7 grid 1000 wide
/// round the spawn, each cell moved at random within itself, dropped to the
/// floor and lifted 364 to 464 over it, with a random sway phase.
pub fn place_m_ex660(rng: &mut Lcg, at: [f32; 3], floor: &impl Floor) -> Vec<Member> {
    // DAT_1405d53b8 (1000 / 7), DAT_1405b4fe8, DAT_140623be4, DAT_140623bf8,
    // DAT_1405cca0c.
    const CELL: f32 = 142.857_15;
    const HALF: f32 = 500.;
    const LIFT_RANGE: f32 = 100.;
    const LIFT_LEAST: f32 = 300.;
    const LIFT_MORE: f32 = 64.;
    let mut out = Vec::with_capacity(49);
    for i in 0..7 {
        for j in 0..7 {
            // `rng * 0x10dcd` for z, the word after it for x.
            let z_word = rng.step();
            let x_word = rng.step();
            let p = [
                unit(x_word) * CELL + (i as f32 * CELL - HALF) + at[0],
                at[1],
                unit(z_word) * CELL + (j as f32 * CELL - HALF) + at[2],
            ];
            let mut p = drop_to_floor(floor, p);
            let lift = unit(rng.step()) * LIFT_RANGE + LIFT_LEAST;
            p[1] -= lift + LIFT_MORE;
            let mut m = Member::new(p, M_EX660_KIND);
            m.arg = lift as i32;
            m.phase = (rng.step() >> 29) as u8;
            out.push(m);
        }
    }
    out
}

/// FUN_140412820 / FUN_140412bf0: the cells of a `size` rectangle round
/// `at` for `count` members: `cols = sqrt(count / (z / x))` columns and
/// `cols * (z / x)` rows, each point moved at random within its cell.
pub fn grid(rng: &mut Lcg, at: [f32; 3], size: [f32; 3], count: u32) -> Vec<[f32; 3]> {
    let mut out = Vec::new();
    grid_each(rng, at, size, count, |_, p| out.push(p));
    out
}

/// [`grid`] as the executable walks it: FUN_140412bf0 yields one cell at a
/// time (three draws of the generator for its place) and the caller's loop
/// body (`each`, which may draw again) runs before the next cell is made.
pub fn grid_each(
    rng: &mut Lcg,
    at: [f32; 3],
    size: [f32; 3],
    count: u32,
    mut each: impl FnMut(&mut Lcg, [f32; 3]),
) {
    let ratio = size[2] / size[0];
    let cols = (count as f32 / ratio).abs().sqrt() as i32;
    let rows = (cols as f32 * ratio) as i32;
    if cols <= 0 || rows <= 0 {
        return;
    }
    let cell = [size[0] / cols as f32, size[2] / rows as f32];
    for j in 0..rows {
        for i in 0..cols {
            let mut p = [
                (i as f32 * cell[0] - size[0] * 0.5) + at[0],
                at[1],
                (j as f32 * cell[1] - size[2] * 0.5) + at[2],
            ];
            p[0] += unit(rng.step()) * cell[0];
            p[1] -= unit(rng.step()) * size[1];
            p[2] += unit(rng.step()) * cell[1];
            each(rng, p);
        }
    }
}

/// FUN_140427570: an M_EX760 spawn's members: 30 cells of a 1000 x 1000
/// grid (DAT_140755010), each dropped to the floor and kept only on the
/// spawn's own floor (within 10, DAT_140623bb4); three cells at random take
/// the rare kind, lifted 50 to 200 more.
pub fn place_m_ex760(rng: &mut Lcg, at: [f32; 3], group: u8, floor: &impl Floor) -> Vec<Member> {
    const SIZE: [f32; 3] = [1000., 0., 1000.];
    const COUNT: u32 = 30;
    const SAME_FLOOR: f32 = 10.;
    const RARE_RANGE: f32 = 150.;
    const RARE_LEAST: f32 = 50.;
    // Three different cells of 30 (rng / 0x8888889).
    let mut rare = 0u32;
    for _ in 0..3 {
        loop {
            let bit = 1u32 << (rng.step() / 0x0888_8889);
            if rare & bit == 0 {
                rare |= bit;
                break;
            }
        }
    }
    let mut out = Vec::new();
    let mut k = 0usize;
    // The rare cell's lift is drawn in the loop body, between the cells.
    grid_each(rng, at, SIZE, COUNT, |rng, p| {
        let cell = k;
        k += 1;
        let mut p = drop_to_floor(floor, p);
        if (at[1] - p[1]).abs() > SAME_FLOOR {
            return;
        }
        let kind = if rare >> (cell % 32) & 1 != 0 {
            p[1] -= unit(rng.step()) * RARE_RANGE + RARE_LEAST + M_EX760_RARE.height;
            M_EX760_RARE
        } else {
            p[1] -= M_EX760_KIND.height;
            M_EX760_KIND
        };
        let mut m = Member::new(p, kind);
        m.group = group;
        out.push(m);
    });
    out
}

/// FUN_1404129d0's sub types of YS::CROWD_EVENT (FUN_14041f140) and its
/// YS::CROWD_N_MU060 (FUN_1403e5be0, the Land of Dragons townspeople).
pub const SUB_EVENT: [u8; 3] = [10, 11, 14];
pub const SUB_N_MU060: u8 = 15;
/// Their pools' record counts (FUN_14041f660's last argument).
pub const POOL_EVENT: usize = 1000;
pub const POOL_N_MU060: usize = 6000;
/// CROWD_EVENT's kind table (obj+0xc00 = DAT_142aea948): never written, so
/// sprite group 0 and no height.
pub const EVENT_KIND: Kind = Kind {
    group: 0,
    enemy: 0,
    height: 0.,
};
/// CROWD_N_MU060's two kinds (DAT_14074d4d0 and DAT_14074d4e0): sprite
/// group 0 standing 108.8 over the floor, group 3 standing 112.
pub const N_MU060_KINDS: [Kind; 2] = [
    Kind {
        group: 0,
        enemy: 0,
        height: 108.8,
    },
    Kind {
        group: 3,
        enemy: 0,
        height: 112.,
    },
];

/// Whether sub type `sub` is an event crowd (placed by an event's SeqMob).
pub fn is_event_crowd(sub: u8) -> bool {
    SUB_EVENT.contains(&sub) || sub == SUB_N_MU060
}

/// The pool an event crowd's members share (one per objentry).
pub fn event_pool(sub: u8) -> usize {
    if sub == SUB_N_MU060 {
        POOL_N_MU060
    } else {
        POOL_EVENT
    }
}

/// The crowd's vt+0xf0, which an event's SeqMob (0x4F, FUN_1402d23b0) calls
/// once on the object it made at `at`: CROWD_EVENT's FUN_14041eed0 and
/// CROWD_N_MU060's FUN_1403e5990. The members fill a `size` rectangle round
/// the object (FUN_140412820, `count` cells); a townsperson takes one of
/// its two kinds by the generator's sign (negative: the second), drops to
/// the floor (FUN_1403f3dd0 with 1000 and 200, mask 4) and stands its kind's
/// height over it. Each record keeps its offset from the object (+0x38,
/// FUN_14013fd20) and follows the object's matrix every frame
/// ([`event_follow`], FUN_14041f100). Engine frame.
pub fn place_event(
    rng: &mut Lcg,
    sub: u8,
    at: [f32; 3],
    size: [f32; 3],
    count: u32,
    floor: &impl Floor,
) -> Vec<Member> {
    let mut out = Vec::new();
    grid_each(rng, at, size, count, |rng, p| {
        let (p, kind) = if sub == SUB_N_MU060 {
            let kind = N_MU060_KINDS[usize::from((rng.step() as i32) < 0)];
            let mut p = drop_to_floor(floor, p);
            p[1] -= kind.height;
            (p, kind)
        } else {
            (p, EVENT_KIND)
        };
        let mut m = Member::new(p, kind);
        m.velocity = sub_v(p, at);
        m.state = State::Follow;
        out.push(m);
    });
    out
}

/// The townspeople crowd's objentry (FUN_1403dfeb0(0x848)).
pub const N_MU060_OBJECT: u32 = 0x848;
/// Event tag 200 (FUN_1402dbd40 → task FUN_1402dbc80): a band 375 deep
/// across x -18000..18000 (DAT_1405b9188, DAT_1405b6488) starts at z -6850
/// and moves 375 (DAT_1405b9184) a frame for 64 frames (2 · 32,
/// DAT_1405b18ec · DAT_1405b1a00).
pub const WAVE_START_Z: f32 = -6850.;
pub const WAVE_STEP: f32 = 375.;
pub const WAVE_HALF: f32 = 187.5;
pub const WAVE_HALF_WIDTH: f32 = 18000.;
pub const WAVE_FRAMES: f32 = 64.;

/// FUN_1403e5c80: each townsperson inside the band (x, z) whose sprite group
/// is still its kind's takes the next group (+0x14 + 1) and starts that
/// group's flip-book at frame 0 (+0x17 = 0, [`Member::frame`]). Engine
/// frame.
pub fn wave(members: &mut [Member], z: f32) {
    let (z0, z1) = (z - WAVE_HALF, z + WAVE_HALF);
    for m in members {
        let p = m.position;
        if m.sprite == m.kind.group
            && (-WAVE_HALF_WIDTH..=WAVE_HALF_WIDTH).contains(&p[0])
            && (z0..=z1).contains(&p[2])
        {
            m.sprite = m.sprite.wrapping_add(1);
            m.frame = 0;
        }
    }
}

fn sub_v(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

/// FUN_14041f100: an event crowd's member stands at its offset (+0x38) in
/// the object's matrix (obj+0x40): the object's place and its yaw (engine,
/// radians; [I] the turn the event player gives its actors).
pub fn event_follow(m: &mut Member, at: [f32; 3], yaw: f32) {
    let (s, c) = yaw.sin_cos();
    let o = m.velocity;
    m.position = [
        at[0] + o[0] * c - o[2] * s,
        at[1] + o[1],
        at[2] + o[0] * s + o[2] * c,
    ];
}

/// FUN_140425ed0's eight sway offsets (DAT_140754eb0, 16 bytes each):
/// x = ±sin² a · 100, y = sin a · 50, z = ±cos² a · 100, each phase a step of
/// 6 degrees (DAT_1405d53a8) a tick from its start (k · 45 degrees).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sway {
    pub angle: [f32; 8],
    pub offset: [[f32; 3]; 8],
}

impl Default for Sway {
    fn default() -> Self {
        Sway {
            angle: std::array::from_fn(|k| k as f32 * std::f32::consts::FRAC_PI_4),
            offset: [[0.; 3]; 8],
        }
    }
}

impl Sway {
    pub fn tick(&mut self) {
        const SIDE: f32 = 100.;
        const UP: f32 = 50.;
        const STEP: f32 = 0.104_719_76;
        for k in 0..8 {
            let a = self.angle[k];
            let (s, c) = a.sin_cos();
            let signed = |v: f32| if v <= 0. { -(v * v) } else { v * v };
            self.offset[k] = [signed(s) * SIDE, s * UP, signed(c) * SIDE];
            self.angle[k] = wrap(a + STEP);
        }
    }
}

/// FUN_1403b6f20: an angle into (-pi, pi].
fn wrap(a: f32) -> f32 {
    let tau = std::f32::consts::TAU;
    let mut a = a % tau;
    if a > std::f32::consts::PI {
        a -= tau;
    } else if a <= -std::f32::consts::PI {
        a += tau;
    }
    a
}

/// FUN_140425600 outside a charge: the member at its base plus its phase's
/// sway; hidden while it is under 300 in front of the camera (`view_z`);
/// otherwise shown and, under 1200 from Sora (FUN_140142080, in three
/// axes), lifted by half of what it lacks of 1200.
pub fn m_ex660_step(m: &mut Member, sway: &Sway, view_z: f32, sora: [f32; 3]) {
    const NEAR_CAMERA: f32 = 300.;
    const NEAR_SORA: f32 = 1200.;
    let o = sway.offset[m.phase as usize & 7];
    m.position = [m.base[0] + o[0], m.base[1] + o[1], m.base[2] + o[2]];
    if view_z < NEAR_CAMERA {
        m.alpha = 0;
        return;
    }
    m.alpha = 0x80;
    let d = [
        m.position[0] - sora[0],
        m.position[1] - sora[1],
        m.position[2] - sora[2],
    ];
    let length = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
    if length < NEAR_SORA {
        m.position[1] -= (NEAR_SORA - length) * 0.5;
    }
}

/// A member's callback (its record's +0x50; none frees the record).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum State {
    /// FUN_140426c30 (M_EX760) / FUN_140425600 (M_EX660).
    #[default]
    Idle,
    /// FUN_1404267f0: hidden into the enemy it made, or running back in.
    Chase,
    /// FUN_140426ff0: running off at `velocity` for `timer` frames.
    Scatter,
    /// FUN_140426a80: thrown by a sweep.
    Thrown,
    /// FUN_140426be0: leaving the crowd sideways out of view.
    Leave,
    /// FUN_140426e50: coming back as a real enemy round the camera.
    Respawn,
    /// FUN_140425590: an M_EX660 member falling at Sora as it fades.
    Dive,
    /// FUN_14041f100: an event crowd's member, standing at its offset in
    /// its object's matrix.
    Follow,
    /// No callback: the record is freed.
    Gone,
}

/// The camera as the crowds read it (FUN_14019ce40(1)), engine frame: its
/// place and its right, down and ahead axes (the view `game_view` builds).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct View {
    pub eye: [f32; 3],
    pub right: [f32; 3],
    pub down: [f32; 3],
    pub ahead: [f32; 3],
}

fn sub(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn add(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
fn scale(a: [f32; 3], k: f32) -> [f32; 3] {
    [a[0] * k, a[1] * k, a[2] * k]
}
fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn length(a: [f32; 3]) -> f32 {
    dot(a, a).sqrt()
}
/// FUN_140142080: the length, the vector left at unit length.
fn normalize(a: [f32; 3]) -> ([f32; 3], f32) {
    let l = length(a);
    if l == 0. {
        (a, l)
    } else {
        (scale(a, 1. / l), l)
    }
}
fn flat(a: [f32; 3]) -> [f32; 3] {
    [a[0], 0., a[2]]
}

impl View {
    /// The view of a camera at `eye` looking at `look_at` (+Y down).
    pub fn look(eye: [f32; 3], look_at: [f32; 3]) -> Self {
        let (ahead, l) = normalize(sub(look_at, eye));
        let ahead = if l == 0. { [0., 0., 1.] } else { ahead };
        let (down, l) = normalize(sub([0., 1., 0.], scale(ahead, ahead[1])));
        let down = if l == 0. { [0., 1., 0.] } else { down };
        let right = [
            down[1] * ahead[2] - down[2] * ahead[1],
            down[2] * ahead[0] - down[0] * ahead[2],
            down[0] * ahead[1] - down[1] * ahead[0],
        ];
        View {
            eye,
            right,
            down,
            ahead,
        }
    }
    /// A world point in the camera's frame (x right, y down, z ahead).
    pub fn to_camera(&self, p: [f32; 3]) -> [f32; 3] {
        let d = sub(p, self.eye);
        [dot(d, self.right), dot(d, self.down), dot(d, self.ahead)]
    }
    /// A direction of the camera's frame in the world.
    pub fn turn(&self, c: [f32; 3]) -> [f32; 3] {
        add(
            add(scale(self.right, c[0]), scale(self.down, c[1])),
            scale(self.ahead, c[2]),
        )
    }
    /// A point of the camera's frame in the world.
    pub fn from_camera(&self, c: [f32; 3]) -> [f32; 3] {
        add(self.eye, self.turn(c))
    }
}

/// The attack parameter id whose attacks sweep members (FUN_140427d30's
/// `+0x18 == 0x44`): ATKP 68, the blow M_EX770 makes.
pub const SWEEP_ATTACK: i32 = 0x44;

/// What a crowd asks of the game round it.
pub trait Host: Floor {
    /// FUN_14041eb30: the box round a member (256 out, 512 up) is in view.
    fn in_view(&self, at: [f32; 3]) -> bool;
    /// FUN_1403df930 + FUN_1403b65b0: a real enemy of objentry `enemy` at
    /// `at`, turned to `yaw` (engine), with its arguments; true when made.
    fn spawn(&mut self, enemy: u32, at: [f32; 3], yaw: f32, args: [i32; 2]) -> bool;
    /// FUN_14041f730: the first enemy out of view is taken away.
    fn cull_out_of_view(&mut self);
    /// FUN_1403b3e20 (objects of one objentry) or, with `None`,
    /// FUN_1403db9d0 (every enemy).
    fn live(&self, enemy: Option<u32>) -> u32;
    /// FUN_1403ac220: an event holds the field.
    fn in_event(&self) -> bool;
    /// FUN_1403ba720 on Sora.
    fn sora_can_act(&self) -> bool;
    /// FUN_1403aabe0: a signal for the area's scripts.
    fn signal(&mut self, signal: i32);
    /// FUN_140427d30's scan of the attack list (FUN_1403cfe70) for a live
    /// attack whose parameter id (+0x18) is [`SWEEP_ATTACK`]; while one is
    /// out, members in front of Sora can be swept.
    fn sweeping(&self) -> bool {
        false
    }
}

/// An M_EX760 group (DAT_142af8410 + 0x20 g): its spawn, members still in
/// it (+0x10), members to take (+0x14), squared flat distance to Sora
/// (+0x18) and flags (+0x1c: 1 within reach, 2 in a sweep's way, 4 empty).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Group {
    pub at: [f32; 3],
    pub members: i32,
    pub take: i32,
    pub distance: f32,
    pub flags: u32,
}

/// One crowd's shared state (the class's globals).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Counts {
    /// DAT_142af8aa8 / DAT_142af8380: members placed and still counted.
    pub members: i32,
    /// DAT_142af8ab0 / DAT_142af8384: enemies of the crowd struck down.
    pub killed: i32,
    /// DAT_142af8aac: live enemies.
    pub live: i32,
    /// DAT_142af8aa4: the squared distance of Sora from the camera.
    pub camera_to_sora: f32,
    /// DAT_140755040: Sora in the camera's frame, flat and unit.
    pub sora_in_view: [f32; 3],
    /// DAT_140755050: the camera's left in the world.
    pub left: [f32; 3],
    /// DAT_142af8114: the spawns' argument 1 (M_EX660's enemies take it).
    pub arg1: i32,
    /// DAT_142af8388: the M_EX660 charge (a spawn's argument 2 = 100).
    pub charge: bool,
    /// DAT_142af8110..: the M_EX660 members nearest Sora this frame
    /// (index, taken, squared distance), 30 at most, nearest first.
    pub near: Vec<(usize, bool, f32)>,
}

/// Sora's place and the way he faces (FUN_1403b56e0), engine frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sora {
    pub at: [f32; 3],
    pub facing: [f32; 3],
}

/// The 1000 the M_EX760 count starts from.
pub const THOUSAND: i32 = 1000;

impl Group {
    pub fn new(at: [f32; 3]) -> Self {
        Group {
            at,
            members: 0,
            take: 0,
            distance: 0.,
            flags: 0,
        }
    }
}

/// FUN_140427d30's part before the pool runs: the groups' reach and sweep
/// flags, the nearest group always within reach, and the members taken
/// from the farthest groups while the crowd holds more than the 1000 less
/// the live and the struck.
pub fn m_ex760_tick(
    host: &impl Host,
    groups: &mut [Group],
    counts: &mut Counts,
    view: &View,
    sora: &Sora,
) {
    const REACH_SQUARED: f32 = 3_240_000.;
    const SWEEP_AHEAD: f32 = 1000.;
    let sweep = host.sweeping();
    counts.left = view.turn([-1., 0., 0.]);
    let c = view.to_camera(sora.at);
    counts.camera_to_sora = dot(c, c);
    counts.sora_in_view = normalize(flat(c)).0;
    let mut nearest: Option<(usize, f32)> = None;
    for (k, g) in groups.iter_mut().enumerate() {
        let mut d = f32::MAX;
        if g.flags & 4 == 0 {
            let v = flat(sub(g.at, sora.at));
            d = dot(v, v);
            g.distance = d;
            if d <= REACH_SQUARED {
                g.flags |= 1;
            } else {
                g.flags &= !1;
            }
            if sweep && dot(sora.facing, v) + SWEEP_AHEAD > 0. {
                g.flags |= 2;
            } else {
                g.flags &= !2;
            }
        }
        if nearest.is_none_or(|(_, n)| d < n) {
            nearest = Some((k, d));
        }
    }
    if let Some((k, _)) = nearest {
        groups[k].flags |= 1;
    }
    counts.live = host.live(None) as i32;
    let remaining = THOUSAND - counts.live - counts.killed;
    while remaining < counts.members {
        let Some(k) = groups
            .iter()
            .enumerate()
            .filter(|(_, g)| g.flags & 4 == 0)
            .max_by(|a, b| a.1.distance.total_cmp(&b.1.distance))
            .map(|(k, _)| k)
        else {
            break;
        };
        let g = &mut groups[k];
        let n = (counts.members - remaining).min(g.members);
        g.take = n;
        counts.members -= n;
        g.members -= n;
        if g.members == 0 {
            g.flags |= 4;
        }
        if n == 0 {
            break;
        }
    }
}

/// FUN_140427480: a member of a group with members to take leaves it, out
/// of view sideways for 10 frames, in view at once.
fn take(host: &impl Host, m: &mut Member, groups: &mut [Group], counts: &Counts) -> bool {
    let Some(g) = groups.get_mut(m.group as usize) else {
        return false;
    };
    if g.take <= 0 {
        return false;
    }
    if host.in_view(m.position) {
        m.alpha = 0;
        m.state = State::Gone;
    } else {
        m.alpha = 0x80;
        m.count = 10;
        m.velocity = scale(counts.left, 40.);
        m.state = State::Leave;
    }
    g.take -= 1;
    true
}

/// FUN_140426c30 / FUN_1404267f0's sight rule: under 1000 ahead, a member
/// nearer the camera than Sora is hidden.
fn hide_before_sora(m: &mut Member, view: &View, counts: &Counts) {
    let v = view.to_camera(m.position);
    if v[2] < 1000. {
        m.alpha = if dot(v, v) < counts.camera_to_sora {
            0
        } else {
            0x80
        };
    }
}

/// FUN_1404270b0 → FUN_14041ea20: the member makes its real enemy where it
/// stands (lowered by its table's height). Under 300 left, the enemy takes
/// argument 1 = 1000; a rare kind waits while two of it live; either way an
/// enemy out of view makes room first.
fn spawn_real(
    host: &mut impl Host,
    m: &mut Member,
    counts: &Counts,
    sora: &Sora,
    view: &View,
) -> bool {
    if THOUSAND - counts.killed < 300 {
        m.arg = THOUSAND;
        host.cull_out_of_view();
    } else if m.kind.enemy == M_EX760_RARE.enemy {
        if host.live(Some(M_EX760_RARE.enemy)) > 1 {
            return false;
        }
        host.cull_out_of_view();
    }
    let dir = if !host.in_event() {
        // [I] DAT_140755040 is in the camera's frame; turned to the world.
        view.turn(scale(counts.sora_in_view, -1.))
    } else {
        let d = flat(sub(sora.at, m.position));
        if length(d) <= 400. {
            return false;
        }
        d
    };
    let at = [m.position[0], m.position[1] + m.kind.height, m.position[2]];
    host.spawn(m.kind.enemy, at, dir[0].atan2(dir[2]), [m.arg, 0])
}

/// FUN_140427220: a member in a sweep's way, in front of Sora within 1000
/// and 200 to his side, is struck: the crowd's struck count rises and the
/// member is thrown (the journal's counters 0x404 / 0x405 and the mission
/// count, FUN_1403fb2b0, are the host's).
fn struck(m: &mut Member, groups: &[Group], counts: &mut Counts, sora: &Sora) -> bool {
    let Some(g) = groups.get(m.group as usize) else {
        return false;
    };
    if g.flags & 2 == 0 {
        return false;
    }
    let v = flat(sub(m.position, sora.at));
    let ahead = dot(sora.facing, v);
    if !(0. ..=1000.).contains(&ahead) {
        return false;
    }
    let side = [sora.facing[2], 0., -sora.facing[0]];
    let across = dot(side, v);
    if across * across > 40_000. {
        return false;
    }
    counts.killed += 1;
    // Thrown away from Sora at 60 and up at 30, for 14 frames, then hidden
    // 20 more.
    let (out, _) = normalize(v);
    m.velocity = [out[0] * 60., -30., out[2] * 60.];
    m.timer = 14.;
    m.count = 20;
    m.state = State::Thrown;
    true
}

/// One frame of an M_EX760 member (its callback).
pub fn m_ex760_step(
    host: &mut impl Host,
    m: &mut Member,
    groups: &mut [Group],
    counts: &mut Counts,
    view: &View,
    sora: &Sora,
    rng: &mut Lcg,
) {
    match m.state {
        State::Idle => {
            if take(host, m, groups, counts) || struck(m, groups, counts, sora) {
                return;
            }
            if counts.members < 50 && host.in_view(m.position) {
                m.alpha = 0;
                m.state = State::Respawn;
                return;
            }
            if groups
                .get(m.group as usize)
                .is_none_or(|g| g.flags & 1 == 0)
            {
                return;
            }
            let (dn, l) = normalize(flat(sub(sora.at, m.position)));
            if l >= 700. {
                hide_before_sora(m, view, counts);
                return;
            }
            if !spawn_real(host, m, counts, sora, view) {
                if l >= 400. {
                    hide_before_sora(m, view, counts);
                    return;
                }
                host.cull_out_of_view();
                if !spawn_real(host, m, counts, sora, view) {
                    m.velocity = scale(dn, -30.);
                    m.timer = 12.;
                    m.state = State::Scatter;
                    return;
                }
            }
            m.count = 2;
            m.state = State::Chase;
        }
        State::Chase => {
            if take(host, m, groups, counts) {
                return;
            }
            if counts.members < 50 && host.in_view(m.position) {
                m.alpha = 0;
                m.state = State::Respawn;
                return;
            }
            let (dn, l) = normalize(flat(sub(m.position, sora.at)));
            if m.count == 0 {
                let v = view.to_camera(m.position);
                if v[2] >= 1000. || dot(v, v) >= 90_000. {
                    if m.alpha != 0 {
                        // Running back in to its place.
                        m.timer -= 1.;
                        m.position = add(m.position, scale(dn, -30.));
                        if m.timer <= 0. {
                            m.state = State::Idle;
                        }
                        return;
                    }
                    if l > 860. {
                        m.position = add(m.base, scale(dn, 12. * 30.));
                        m.alpha = 0x80;
                        m.timer = 12.;
                        return;
                    }
                    if l > 400. && host.in_view(m.position) {
                        spawn_real(host, m, counts, sora, view);
                    }
                    return;
                }
            } else {
                let c = if l > 1400. { 1 } else { m.count };
                m.count = c - 1;
                if m.count != 0 {
                    return;
                }
            }
            m.alpha = 0;
        }
        State::Scatter => {
            if take(host, m, groups, counts) {
                return;
            }
            if m.timer <= 0. {
                m.count = 2;
                m.state = State::Chase;
            } else {
                m.timer -= 1.;
                m.position = add(m.position, m.velocity);
                if m.timer < 4. {
                    m.alpha = (m.timer * 0.25 * 128.) as u8;
                }
            }
        }
        State::Thrown => {
            if take(host, m, groups, counts) {
                return;
            }
            if m.timer > 0. {
                m.velocity[0] *= 0.95;
                m.velocity[2] *= 0.95;
                m.velocity[1] = (m.velocity[1] + 0.416_666_66).min(30.);
                m.position = add(m.position, m.velocity);
                if m.timer < 4. {
                    m.alpha = (m.timer * 0.25 * 128.) as u8;
                }
                m.timer -= 1.;
                return;
            }
            m.position[1] = m.base[1];
            m.alpha = 0;
            if m.count != 0 {
                m.count -= 1;
                return;
            }
            if host.in_view(m.position) {
                m.count = 2;
                m.state = State::Chase;
            }
        }
        State::Leave => {
            if !host.in_view(m.position) && m.count != 0 {
                m.count -= 1;
                m.position = add(m.position, m.velocity);
            } else {
                m.alpha = 0;
                m.state = State::Gone;
            }
        }
        State::Respawn => {
            let near = rng.step();
            let across = rng.step();
            let c = [unit(across) * 800. - 400., 0., -(unit(near) * 400.)];
            let p = view.from_camera(c);
            if let Some(hit) = host.floor([p[0], -10_000., p[2]], [p[0], 10_000., p[2]], 1) {
                m.position = [hit[0], hit[1] - M_EX760_KIND.height, hit[2]];
                if counts.live < THOUSAND - counts.killed && spawn_real(host, m, counts, sora, view)
                {
                    counts.live += 1;
                }
            }
        }
        State::Dive | State::Follow | State::Gone => {}
    }
}

/// FUN_140425600 in the charge: each member's squared distance to Sora
/// keeps the 30 nearest, nearest first (FUN_140425e10).
fn note_near(near: &mut Vec<(usize, bool, f32)>, index: usize, d: f32) {
    let at = near.iter().position(|e| d < e.2).unwrap_or(near.len());
    if at < 30 {
        near.insert(at, (index, false, d));
        near.truncate(30);
    }
}

/// One frame of an M_EX660 member.
pub fn m_ex660_member(
    m: &mut Member,
    index: usize,
    sway: &Sway,
    view: &View,
    sora: [f32; 3],
    counts: &mut Counts,
) {
    match m.state {
        State::Idle => {
            if counts.charge {
                let d = sub(m.position, sora);
                note_near(&mut counts.near, index, dot(d, d));
            }
            if m.count != 0 {
                m.count -= 1;
                let o = sway.offset[m.phase as usize & 7];
                m.position = add(m.base, o);
                return;
            }
            let ahead = view.to_camera(m.base)[2];
            m_ex660_step(m, sway, ahead, sora);
        }
        State::Dive => {
            m.position = add(m.position, m.velocity);
            if m.count != 0 {
                m.count -= 1;
                return;
            }
            m.alpha = m.alpha.saturating_sub(0x10);
            if m.alpha == 0 {
                m.state = State::Gone;
            }
        }
        _ => {}
    }
}

/// FUN_140425200, message 0x4b in the charge: the nearest member not yet
/// sent dives at Sora (from 100 left; before that it fades where it is),
/// and the crowd counts one more down; the last raises signal 0x9d.
pub fn m_ex660_fallen(
    host: &mut impl Host,
    members: &mut [Member],
    counts: &mut Counts,
    sora: [f32; 3],
) {
    if !counts.charge {
        return;
    }
    let remaining = counts.members - counts.killed;
    if let Some(e) = counts.near.iter_mut().find(|e| !e.1) {
        e.1 = true;
        if let Some(m) = members.get_mut(e.0) {
            if remaining < 0x65 {
                m.count = 10;
                let mut v = sub(sora, m.position);
                v[1] -= 1000.;
                m.velocity = scale(normalize(v).0, 20.);
            } else {
                m.count = 0;
                m.velocity = [0.; 3];
            }
            m.state = State::Dive;
        }
    }
    counts.killed += 1;
    if counts.members == counts.killed {
        host.signal(0x9d);
    }
}

/// FUN_140425ed0's spawn: while fewer M_EX660_RAW live than the crowd has
/// left, one try a frame round Sora: a point the camera's way 500 across,
/// 300 to 500 ahead and 1000 up, dropped to the floor (mask 2) and raised
/// 1000 again, half the time (`rand()`; here the engine generator [I]).
pub fn m_ex660_spawn(
    host: &mut impl Host,
    counts: &Counts,
    view: &View,
    sora: [f32; 3],
    rng: &mut Lcg,
) {
    let remaining = counts.members - counts.killed;
    if host.in_event()
        || !host.sora_can_act()
        || host.live(Some(M_EX660_KIND.enemy)) as i32 >= remaining
    {
        return;
    }
    let ahead_word = rng.step();
    let across_word = rng.step();
    let c = [
        unit(across_word) * 1000. - 500.,
        -1000.,
        unit(ahead_word) * 200. + 300.,
    ];
    let p = add(view.turn(c), sora);
    let Some(mut at) = host.floor(p, [p[0], p[1] + 2000., p[2]], 2) else {
        return;
    };
    let from = [sora[0], sora[1] - 100., sora[2]];
    if rng.step() >> 24 <= 0x7f || host.floor(from, [at[0], at[1] + 1e-4, at[2]], 2).is_none() {
        return;
    }
    at[1] += -1e-4 - 1000.;
    let arg2 = if remaining < 50 {
        500
    } else if remaining > 99 {
        0
    } else {
        1000
    };
    host.spawn(M_EX660_KIND.enemy, at, 0., [counts.arg1, arg2]);
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Flat(f32);
    impl Floor for Flat {
        fn floor(&self, from: [f32; 3], to: [f32; 3], _: u32) -> Option<[f32; 3]> {
            (from[1] <= self.0 && self.0 <= to[1]).then_some([from[0], self.0, from[2]])
        }
    }

    #[test]
    fn an_m_ex660_spawn_makes_49_members_lifted_over_the_floor() {
        let mut rng = Lcg(1);
        let m = place_m_ex660(&mut rng, [0., 0., 0.], &Flat(0.));
        assert_eq!(m.len(), 49);
        for x in &m {
            assert!((-500.0..=500.0).contains(&x.base[0]), "{:?}", x.base);
            assert!((-464.0..=-364.0).contains(&x.base[1]), "{:?}", x.base);
            assert!(x.phase < 8);
        }
        // Four words a member.
        assert_eq!(
            rng.0,
            Lcg(1).0.wrapping_mul(0x10dcd_u32.wrapping_pow(4 * 49))
        );
    }

    #[test]
    fn the_grid_has_five_by_five_cells_for_thirty() {
        let mut rng = Lcg(7);
        let g = grid(&mut rng, [0., 0., 0.], [1000., 0., 1000.], 30);
        assert_eq!(g.len(), 25);
        assert!(g.iter().all(|p| (-500.0..=500.0).contains(&p[0])));
        assert!(g[0][0] < -300. && g[24][0] > 300.);
    }

    #[test]
    fn an_event_crowd_fills_its_box_and_follows_its_object() {
        let mut rng = Lcg(3);
        let at = [100., -100., 2000.];
        let ms = place_event(
            &mut rng,
            SUB_EVENT[2],
            at,
            [1600., 0., 1000.],
            100,
            &Flat(0.),
        );
        // cols = sqrt(100 / (1000 / 1600)) = 12, rows = 12 * 0.625 = 7.
        assert_eq!(ms.len(), 84);
        assert!(
            ms.iter()
                .all(|m| m.kind == EVENT_KIND && m.state == State::Follow)
        );
        assert!(ms.iter().all(|m| m.position[1] == at[1]));
        let mut m = ms[0];
        event_follow(&mut m, at, 0.);
        assert_eq!(m.position, m.base);
        // A half turn puts the offset on the other side of the object.
        event_follow(&mut m, at, std::f32::consts::PI);
        let o = m.velocity;
        assert!((m.position[0] - (at[0] - o[0])).abs() < 0.01);
        assert!((m.position[2] - (at[2] - o[2])).abs() < 0.01);
    }

    #[test]
    fn the_wave_turns_each_townsperson_once() {
        let mut rng = Lcg(5);
        let mut ms = place_event(
            &mut rng,
            SUB_N_MU060,
            [0., 0., -9000.],
            [1000., 0., 1000.],
            40,
            &Flat(0.),
        );
        let mut z = WAVE_START_Z;
        let mut t = WAVE_FRAMES;
        while t > 0. {
            wave(&mut ms, z);
            z -= WAVE_STEP;
            t -= 1.;
        }
        assert!(ms.iter().all(|m| m.sprite == m.kind.group + 1));
        // Each starts its new group's flip-book at frame 0.
        assert!(ms.iter().all(|m| m.frame == 0));
    }

    #[test]
    fn townspeople_stand_their_kinds_height_over_the_floor() {
        let mut rng = Lcg(11);
        let ms = place_event(
            &mut rng,
            SUB_N_MU060,
            [0., -500., 0.],
            [2000., 0., 2000.],
            60,
            &Flat(0.),
        );
        assert!(!ms.is_empty());
        for m in &ms {
            assert!(N_MU060_KINDS.contains(&m.kind));
            assert_eq!(m.position[1], -m.kind.height);
        }
        assert!(ms.iter().any(|m| m.kind.group == 3) && ms.iter().any(|m| m.kind.group == 0));
        assert_eq!(event_pool(SUB_N_MU060), 6000);
        assert!(is_event_crowd(14) && !is_event_crowd(SUB_M_EX760));
    }

    #[test]
    fn m_ex760_members_keep_to_the_spawns_floor() {
        let mut rng = Lcg(3);
        let m = place_m_ex760(&mut rng, [0., 0., 0.], 2, &Flat(0.));
        assert_eq!(m.len(), 25);
        assert!(m.iter().all(|x| x.group == 2));
        let rare = m.iter().filter(|x| x.kind == M_EX760_RARE).count();
        assert!(rare <= 3);
        // No floor near the spawn's height: none are kept.
        let mut rng = Lcg(3);
        assert!(place_m_ex760(&mut rng, [0., 0., 0.], 0, &Flat(50.)).is_empty());
    }

    #[test]
    fn the_sway_starts_each_phase_45_degrees_on() {
        let mut s = Sway::default();
        s.tick();
        // Phase 2 starts at 90 degrees: all side, up 50.
        assert!((s.offset[2][0] - 100.).abs() < 1e-3);
        assert!((s.offset[2][1] - 50.).abs() < 1e-3);
        assert!(s.offset[2][2].abs() < 1e-3);
        assert!((s.angle[0] - 0.104_719_76).abs() < 1e-6);
    }

    #[test]
    fn an_m_ex660_member_hides_near_the_camera_and_rises_near_sora() {
        let s = Sway::default();
        let mut m = Member::new([0., 0., 0.], M_EX660_KIND);
        m_ex660_step(&mut m, &s, 100., [0.; 3]);
        assert_eq!(m.alpha, 0);
        m_ex660_step(&mut m, &s, 400., [200., 0., 0.]);
        assert_eq!(m.alpha, 0x80);
        assert!((m.position[1] + 500.).abs() < 1e-3);
    }

    struct Fake {
        visible: bool,
        made: Vec<(u32, [f32; 3], [i32; 2])>,
        allow: bool,
        live: u32,
        signals: Vec<i32>,
        culls: u32,
    }
    impl Floor for Fake {
        fn floor(&self, from: [f32; 3], _: [f32; 3], _: u32) -> Option<[f32; 3]> {
            Some([from[0], 0., from[2]])
        }
    }
    impl Host for Fake {
        fn in_view(&self, _: [f32; 3]) -> bool {
            self.visible
        }
        fn spawn(&mut self, enemy: u32, at: [f32; 3], _: f32, args: [i32; 2]) -> bool {
            if self.allow {
                self.made.push((enemy, at, args));
            }
            self.allow
        }
        fn cull_out_of_view(&mut self) {
            self.culls += 1;
        }
        fn live(&self, _: Option<u32>) -> u32 {
            self.live
        }
        fn in_event(&self) -> bool {
            false
        }
        fn sora_can_act(&self) -> bool {
            true
        }
        fn signal(&mut self, s: i32) {
            self.signals.push(s);
        }
    }
    fn fake(allow: bool) -> Fake {
        Fake {
            visible: false,
            made: Vec::new(),
            allow,
            live: 0,
            signals: Vec::new(),
            culls: 0,
        }
    }
    fn setup() -> (Vec<Group>, Counts, View, Sora) {
        let mut g = Group::new([0., 0., 0.]);
        g.members = 25;
        let counts = Counts {
            members: 25,
            ..Default::default()
        };
        let view = View::look([0., -200., -1500.], [0., 0., 0.]);
        let sora = Sora {
            at: [0., 0., -300.],
            facing: [0., 0., 1.],
        };
        (vec![g], counts, view, sora)
    }

    #[test]
    fn a_near_member_makes_its_enemy_and_hides_two_frames_on() {
        let (mut groups, mut counts, view, sora) = setup();
        let mut host = fake(true);
        m_ex760_tick(&host, &mut groups, &mut counts, &view, &sora);
        let mut m = Member::new([0., -115.2, 0.], M_EX760_KIND);
        let mut rng = Lcg(1);
        m_ex760_step(
            &mut host,
            &mut m,
            &mut groups,
            &mut counts,
            &view,
            &sora,
            &mut rng,
        );
        assert_eq!(m.state, State::Chase);
        assert_eq!(host.made.len(), 1);
        assert!((host.made[0].1[1] - 0.).abs() < 1e-3, "on the floor");
        m_ex760_step(
            &mut host,
            &mut m,
            &mut groups,
            &mut counts,
            &view,
            &sora,
            &mut rng,
        );
        assert_eq!(m.alpha, 0x80);
        m_ex760_step(
            &mut host,
            &mut m,
            &mut groups,
            &mut counts,
            &view,
            &sora,
            &mut rng,
        );
        assert_eq!(m.alpha, 0);
    }

    #[test]
    fn with_no_enemy_made_a_near_member_scatters_then_runs_back() {
        let (mut groups, mut counts, view, mut sora) = setup();
        let mut host = fake(false);
        m_ex760_tick(&host, &mut groups, &mut counts, &view, &sora);
        let mut m = Member::new([0., -115.2, 0.], M_EX760_KIND);
        let mut rng = Lcg(1);
        m_ex760_step(
            &mut host,
            &mut m,
            &mut groups,
            &mut counts,
            &view,
            &sora,
            &mut rng,
        );
        assert_eq!(m.state, State::Scatter);
        assert_eq!(host.culls, 1);
        for _ in 0..13 {
            m_ex760_step(
                &mut host,
                &mut m,
                &mut groups,
                &mut counts,
                &view,
                &sora,
                &mut rng,
            );
        }
        assert_eq!(m.state, State::Chase);
        // Away from Sora, past 860, it comes back at its place 360 out.
        sora.at = [0., 0., -5000.];
        for _ in 0..3 {
            m_ex760_step(
                &mut host,
                &mut m,
                &mut groups,
                &mut counts,
                &view,
                &sora,
                &mut rng,
            );
        }
        assert_eq!(m.alpha, 0x80);
        for _ in 0..12 {
            m_ex760_step(
                &mut host,
                &mut m,
                &mut groups,
                &mut counts,
                &view,
                &sora,
                &mut rng,
            );
        }
        assert_eq!(m.state, State::Idle);
        assert!(length(sub(m.position, m.base)) < 1.);
    }

    #[test]
    fn the_crowd_gives_up_members_past_the_thousand() {
        let (mut groups, mut counts, view, sora) = setup();
        groups.push(Group {
            members: 25,
            ..Group::new([0., 0., 5000.])
        });
        counts.members = 50;
        counts.killed = 960;
        let host = fake(false);
        m_ex760_tick(&host, &mut groups, &mut counts, &view, &sora);
        // 40 remain: 10 are taken from the farther group.
        assert_eq!(counts.members, 40);
        assert_eq!((groups[1].take, groups[1].members), (10, 15));
        assert_eq!(groups[0].take, 0);
    }

    #[test]
    fn the_last_fallen_raises_signal_0x9d() {
        let mut host = fake(false);
        let mut members = vec![Member::new([0., -400., 0.], M_EX660_KIND); 2];
        let mut counts = Counts {
            members: 2,
            charge: true,
            ..Default::default()
        };
        counts.near = vec![(1, false, 4.), (0, false, 9.)];
        m_ex660_fallen(&mut host, &mut members, &mut counts, [0.; 3]);
        assert_eq!(members[1].state, State::Dive);
        assert_eq!(members[1].count, 10);
        assert!(host.signals.is_empty());
        m_ex660_fallen(&mut host, &mut members, &mut counts, [0.; 3]);
        assert_eq!(members[0].state, State::Dive);
        assert_eq!(host.signals, vec![0x9d]);
    }

    #[test]
    fn the_view_round_trips_its_points() {
        let v = View::look([100., -200., -1500.], [0., 0., 0.]);
        let p = [30., -40., 50.];
        let c = v.to_camera(p);
        let q = v.from_camera(c);
        assert!(length(sub(p, q)) < 1e-2);
        assert!(v.to_camera([0., 0., 0.])[2] > 0.);
    }
}

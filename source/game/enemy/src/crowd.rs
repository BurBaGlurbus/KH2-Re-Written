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
//! [Not built] A member that comes close becomes a real enemy of the kind
//! its table names (FUN_14041eb30, FUN_1404270b0), the M_EX760 crowd keeps
//! the 1000-Heartless count (FUN_140427d30) and is struck by attacks of
//! kind 0x44 (FUN_140427220); the M_EX660 crowd charges on argument 2 = 100
//! (FUN_140425370, FUN_140425e10). Those wait for the area's own enemies.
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
    /// +0x15: the alpha byte (0 hides it, 0x80 full).
    pub alpha: u8,
    /// +0x16: the flip-book frame byte (0xff starts a loop at random).
    pub frame: u8,
    /// +0x49: the M_EX660 sway phase (0..8).
    pub phase: u8,
    /// +0x4a: the M_EX760 group (its spawn).
    pub group: u8,
}

impl Member {
    fn new(at: [f32; 3], kind: Kind) -> Self {
        Member {
            base: at,
            position: at,
            kind,
            alpha: 0x80,
            frame: 0xff,
            phase: 0,
            group: 0,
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
    let ratio = size[2] / size[0];
    let cols = (count as f32 / ratio).abs().sqrt() as i32;
    let rows = (cols as f32 * ratio) as i32;
    if cols <= 0 || rows <= 0 {
        return Vec::new();
    }
    let cell = [size[0] / cols as f32, size[2] / rows as f32];
    let mut out = Vec::with_capacity((cols * rows) as usize);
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
            out.push(p);
        }
    }
    out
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
    for (k, p) in grid(rng, at, SIZE, COUNT).into_iter().enumerate() {
        let mut p = drop_to_floor(floor, p);
        if (at[1] - p[1]).abs() > SAME_FLOOR {
            continue;
        }
        let kind = if rare >> (k % 32) & 1 != 0 {
            p[1] -= unit(rng.step()) * RARE_RANGE + RARE_LEAST + M_EX760_RARE.height;
            M_EX760_RARE
        } else {
            p[1] -= M_EX760_KIND.height;
            M_EX760_KIND
        };
        let mut m = Member::new(p, kind);
        m.group = group;
        out.push(m);
    }
    out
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

/// FUN_140426c30 for a member far from Sora (700 or more, DAT_1405b560c), in
/// a group within reach (its bit 0): hidden while it stands nearer the
/// camera than Sora does, if it is under 1000 in front of the camera.
pub fn m_ex760_far(m: &mut Member, view: [f32; 3], camera_to_sora: f32) {
    const AHEAD: f32 = 1000.;
    if view[2] < AHEAD {
        let length = (view[0] * view[0] + view[1] * view[1] + view[2] * view[2]).sqrt();
        m.alpha = if length < camera_to_sora { 0 } else { 0x80 };
    }
}

/// FUN_140427d30: a group is within reach when its spawn is within 1800 of
/// Sora on the flat (DAT_1405d5740 is the square), and the nearest group
/// always is.
pub fn groups_in_reach(groups: &[[f32; 3]], sora: [f32; 3]) -> Vec<bool> {
    const REACH_SQUARED: f32 = 3_240_000.;
    let d2 = |g: &[f32; 3]| {
        let (x, z) = (g[0] - sora[0], g[2] - sora[2]);
        x * x + z * z
    };
    let mut out: Vec<bool> = groups.iter().map(|g| d2(g) <= REACH_SQUARED).collect();
    if let Some((k, _)) = groups
        .iter()
        .enumerate()
        .min_by(|a, b| d2(a.1).total_cmp(&d2(b.1)))
    {
        out[k] = true;
    }
    out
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

    #[test]
    fn the_nearest_group_is_always_in_reach() {
        let r = groups_in_reach(&[[5000., 0., 0.], [9000., 0., 0.], [100., 0., 0.]], [0.; 3]);
        assert_eq!(r, vec![false, false, true]);
        let r = groups_in_reach(&[[5000., 0., 0.], [9000., 0., 0.]], [0.; 3]);
        assert_eq!(r, vec![true, false]);
    }
}

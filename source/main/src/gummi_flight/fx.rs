//! The flight's effects: `60gb_effect.bar`'s first PAX (FUN_1401f00b0 /
//! FUN_1401f0180 -> DAT_140aea388), drawn with the world map's effect
//! player ([`crate::world_map::effects`]), which runs PAX elements in the
//! same engine space.
//!
//! The prizes are element 0x28 (FUN_14020dea0 starts it): its one program
//! is 203, the prize sprite draw (FUN_1404d7ed0, [`::effect::prize`]). Each
//! frame FUN_14020d760 hands it one 16-byte point per live prize, nearest
//! first (FUN_1402bebe0): the place, then the prize's bytes +0x95 (the
//! group, its kind), +0x97 (the alpha), +0x96 and +0x98 (the flip-book
//! frame); the draw steps the frame and FUN_14020e260 copies it back into
//! +0x98. The rewrite draws those points itself, as the field draws the
//! Trinity Limit's points of the same program (`test_room::drive_fx`).

use super::{Flight, in_frame};
use crate::world_map::effects::{self, Effects, Start, Step};
use ::effect::prize::Prize;
use bevy::prelude::*;
use data::object_effect::{Dpd, Pax};
use std::sync::Arc;

/// The prizes' element (FUN_1402c6b30(container, 0x28)).
pub const PRIZE_ELEMENT: u16 = 0x28;
/// The archive FUN_1401f00b0 loads (its folder taken as `gumibattle`).
const ARCHIVES: [&str; 2] = ["gumibattle/60gb_effect.bar", "60gb_effect.bar"];

/// The prize element's DPD, its program 203 groups and texture mask.
type Sprites = (Arc<Dpd>, Arc<Prize>, [u8; 16]);

/// The shots' categories (FUN_1401f0020 with FUN_1401efea0's bit for the
/// kind): 0x1_0000_0000 the shot, 0x2_0000_0000 its gun's flash
/// (FUN_1401f1110).
const SHOT_CATEGORY: u64 = 0x1_0000_0000;
const FLASH_CATEGORY: u64 = 0x2_0000_0000;
/// The handles of the pooled kinds' elements (0x21's points, the lasers'
/// and ring lasers' matrices); a shot's own element runs under
/// `SHOT_HANDLES` + its number, a flash under `FLASH_HANDLES` + n.
const POINTS_HANDLE: u64 = 2;
const LASERS_HANDLE: u64 = 3;
const RINGS_HANDLE: u64 = 4;
/// The clear sequence's goal effect (element 0x33).
const GOAL_HANDLE: u64 = 5;
const SHOT_HANDLES: u64 = 0x1_0000_0000;
/// The ship's hit effect (element 1), one instance per hit, under
/// `SHIP_HIT_HANDLES` + n.
const SHIP_HIT_ELEMENT: u16 = 1;
/// The ship's destruction (FUN_1401fe240: FUN_1402c6e00(container, 2,
/// start, 1, 0, 0) on the ship's matrix, as the hit's).
const SHIP_DESTROY_ELEMENT: u16 = 2;
/// The ship back from the revive (FUN_140200150: element 5 on the ship's
/// matrix).
const SHIP_REVIVE_ELEMENT: u16 = 5;
const SHIP_HIT_HANDLES: u64 = 0x3_0000_0000;
/// The opening's effect (element 0x32, FUN_14020ff40), which follows the
/// ship (FUN_1402102b0) until it is freed.
const OPENING_HANDLE: u64 = 6;
const FLASH_HANDLES: u64 = 0x2_0000_0000;
/// A treasure in flight's element (0x29 or 0x2a) under `TREASURE_HANDLES` +
/// its number.
const TREASURE_HANDLES: u64 = 0x4_0000_0000;
/// The engines' flames, one per mount, under `FLAME_HANDLES` + its index.
const FLAME_HANDLES: u64 = 0x5_0000_0000;
/// The flame's start (FUN_14023eba0's record for FUN_1402c6e00): no
/// move, the turn (0, -π/2, 0) (DAT_1405b2e48), scale 1 (DAT_1405b51d0).
const FLAME_TURN: [f32; 3] = [0., -std::f32::consts::FRAC_PI_2, 0.];

/// The pools that hand one element a list (FUN_14021ea80, FUN_14021f7c0,
/// FUN_1402209c0): the kind, its handle and the list's length.
const POOLS: [(u8, u64, usize); 3] = [
    (0x21, POINTS_HANDLE, 0x300),
    (0x22, LASERS_HANDLE, 0x200),
    (0x24, RINGS_HANDLE, 0x80),
];

/// The player shots' pools (FUN_140222100): the kind, its handle and the
/// list's length; their elements are in the third container
/// (DAT_140aea3b8, FUN_1401f0080).
const PLAYER_POOLS: [(u8, u64, usize); 4] = [
    (0x40, 7, 0x100),
    (0x41, 8, 0x80),
    (0x42, 9, 0x80),
    (0x43, 10, 0x80),
];

/// The hit sparks' list (FUN_140222100: DAT_140af8548, 0x40 entries, given
/// to element category 0x8_0000_0000 and kind 0x40's bit, DAT_140af8550)
/// and its handle.
const SPARKS: usize = 0x40;
const SPARKS_HANDLE: u64 = 11;
const SPARK_CATEGORY: u64 = 0x8_0000_0000;

/// Kind 0x49's bombs: element 5 of the third container, given a 0x100
/// point list (FUN_140218870), and its handle.
const BOMB_POOL_ELEMENT: u16 = 5;
const BOMB_POOL_HANDLE: u64 = 12;
const BOMB_POOL_LENGTH: usize = 0x100;
/// Kinds 0x4a/0x4b's own elements (FUN_14023d6e0, category
/// 0x1_0000_0000 and the kind's bit) under `BOMB_HANDLES` + the bomb's
/// number, drawn at 0.2 (DAT_1405aaa3c); every blast's element
/// (FUN_14023d5b0, category 0x10_0000_0000 and the bit) under
/// `BLAST_HANDLES` + n, drawn at 2 (DAT_140623b18, FUN_140218d90).
const BOMB_HANDLES: u64 = 0x6_0000_0000;
const BLAST_HANDLES: u64 = 0x7_0000_0000;
const BLAST_CATEGORY: u64 = 0x10_0000_0000;
const BOMB_SCALE: f32 = 0.2;
const BLAST_SCALE: f32 = 2.;

/// FUN_1401efea0's bit for a bomb kind (0x49..0x4b).
fn bomb_bit(kind: u8) -> u64 {
    match kind {
        0x49 => 0x20,
        0x4a => 0x40,
        0x4b => 0x80,
        _ => 0,
    }
}

/// The missiles' own elements (FUN_14023e270: category 0x1_0000_0000 and
/// the kind's bit, turned to the missile's way as it starts
/// (FUN_140218330) and given the rail's list (FUN_1401f0160); drawn at 2
/// for kind 0x47, 1 for 0x48, FUN_14021a440) under `MISSILE_HANDLES` + the
/// missile's number; a hit that hurts (FUN_14021a290, result 2) starts
/// category 0x4_0000_0000 at 2, one that does not (result 3)
/// 0x20_0000_0000 at 1, under `MISSILE_HIT_HANDLES` + n.
const MISSILE_HANDLES: u64 = 0x8_0000_0000;
const MISSILE_HIT_HANDLES: u64 = 0x9_0000_0000;
const MISSILE_HURT_CATEGORY: u64 = 0x4_0000_0000;
const MISSILE_SPENT_CATEGORY: u64 = 0x20_0000_0000;

/// FUN_1401efea0's bit for a missile kind.
fn missile_bit(kind: u8) -> u64 {
    match kind {
        0x47 => 0x400,
        0x48 => 0x800,
        _ => 0,
    }
}

/// FUN_1401efea0's bit for a player shot kind (0x40..0x43).
fn player_bit(kind: u8) -> u64 {
    match kind {
        0x40 => 0x1000,
        0x41 => 1,
        0x42 => 2,
        0x43 => 4,
        _ => 0,
    }
}

/// FUN_1401efea0's bit for a shot kind (0x21..0x28).
fn kind_bit(kind: u8) -> u64 {
    match kind {
        0x21 => 1,
        0x23 => 4,
        0x22 => 8,
        0x24 => 0x10,
        0x25 => 0x20,
        0x26 => 0x40,
        0x27 => 0x80,
        0x28 => 0x100,
        _ => 0,
    }
}

#[derive(Resource, Default)]
pub struct FlightFx {
    pax: Option<Arc<Pax>>,
    prizes: Option<Sprites>,
    rng: ::effect::Rng,
    /// The shots whose own element runs (their numbers), and the flashes
    /// made so far.
    shots: Vec<u32>,
    flashes: u64,
    /// A homing shot's element turn, set as it starts (FUN_14023e270 with
    /// FUN_140218330: the shot's direction as pitch and yaw).
    homing_turns: Vec<(u32, [f32; 3])>,
    /// The pools whose element runs, and the shots in each list this tick
    /// (their numbers, in list order) for the looks the draw steps.
    pools_started: Vec<u64>,
    listed: Vec<(u64, Vec<u32>)>,
    /// The ship hit effects started so far, and the running ones with
    /// their element's own transform.
    ship_hits: u64,
    ship_hit_live: Vec<(u64, ::effect::math::Mat)>,
    /// The treasures whose element runs (their numbers).
    treasures: Vec<u64>,
    /// `60gb_effect.bar`'s second PAX (container DAT_140aea3e8), and the
    /// engines' running flames with each one's element transform.
    engines: Option<Arc<Pax>>,
    flames: Vec<(u64, ::effect::math::Mat, usize)>,
    /// Its third PAX (container DAT_140aea3b8): the player shots.
    player: Option<Arc<Pax>>,
    /// The hit sparks' entries.
    sparks: Vec<::effect::UserPoint>,
    /// The 0x4a/0x4b bombs whose element runs (their numbers), the 0x49
    /// bombs in the pool's list this tick, and the blasts started so far.
    bombs: Vec<u32>,
    bomb_listed: Vec<u32>,
    blasts: u64,
    /// The missiles whose element runs (their numbers and their turn at
    /// the start), and the hit effects started so far.
    missiles: Vec<(u32, [f32; 3])>,
    missile_hits: u64,
}

/// An element of the container by category (FUN_1402c6730).
fn element_id(pax: &Pax, category: u64) -> Option<u16> {
    pax.by_category(category).map(|e| e.id)
}

/// gb::ENEMY_HOMING's kind (FUN_140221120).
const HOMING: u8 = 0x25;
/// FUN_1402217d0: the homing shot's element is drawn at twice its size
/// (DAT_140623b18 times the instance scale).
const HOMING_SCALE: f32 = 2.;

/// FUN_140218330: the pitch and yaw that turn the effect's +Z onto `d`.
fn turn_to(d: [f32; 3]) -> [f32; 3] {
    let h = (d[0] * d[0] + d[2] * d[2]).sqrt();
    [(-d[1]).atan2(h), d[0].atan2(d[2]), 0.]
}

/// FUN_1401f0160's list for an instance (FUN_1402bebd0, flag 0x80000):
/// DAT_140aea120, the rail's matrix, and DAT_140aea160, its inverse, as
/// FUN_1401e8a30 writes them each tick. A space-2 ribbon (program 241)
/// keeps its samples in the rail's space through them.
fn rail_list(matrix: &gummi::rail::Matrix) -> Vec<::effect::UserSegment> {
    let entry = |m: &::effect::math::Mat| ::effect::UserSegment {
        axes: [[m[0][0], m[0][1], m[0][2]], [m[1][0], m[1][1], m[1][2]]],
        direction: [m[2][0], m[2][1], m[2][2]],
        at: [m[3][0], m[3][1], m[3][2]],
        look: ::effect::USER_PLAIN,
    };
    vec![entry(matrix), entry(&::effect::math::inverse(matrix))]
}

/// A matrix that only moves (engine space).
fn at(p: [f32; 3]) -> ::effect::math::Mat {
    let mut m = ::effect::math::IDENTITY;
    m[3] = [p[0], p[1], p[2], 1.];
    m
}

/// The container and the shared pictures (`effect/texcommon.dpd`).
pub fn load(library: &mut data::path_lookup::Library) -> (FlightFx, Effects) {
    let common = data::object_effect::read_dpd_file(library, "effect/texcommon.dpd").ok();
    let pax = ARCHIVES.iter().find_map(|name| {
        let pax = data::object_effect::read_file_pax(library, name)?;
        eprintln!(
            "Gummi effects: {name}, {} elements, {} effects",
            pax.elements.len(),
            pax.effects.len()
        );
        Some(Arc::new(pax))
    });
    if pax.is_none() {
        eprintln!("Gummi effects: 60gb_effect.bar not found");
    }
    // FUN_1401f0180: the archive's PAX entries 0, 1 and 2 (type 0x12) fill
    // three containers; the engines use the second, the player shots the
    // third.
    let mut nth_pax = |n: usize| {
        ARCHIVES.iter().find_map(|name| {
            let bytes = library.read(name).ok()?;
            let table = data::bar::read_bar(&bytes).ok()?;
            let e = table
                .entries
                .iter()
                .filter(|e| e.entry_type == 18 && e.size > 0)
                .nth(n)?;
            let at = e.offset as usize;
            let mut pax =
                data::object_effect::read_pax(bytes.get(at..at + e.size as usize)?).ok()?;
            if let Ok(r) = library.read_replacements(name) {
                pax.attach_hd(at, &data::object_effect::hd_pages(&r));
            }
            eprintln!(
                "Gummi effects: {name} PAX {n}, elements {:?}",
                pax.elements
                    .iter()
                    .map(|e| (e.id, format!("{:#x}", e.category)))
                    .collect::<Vec<_>>()
            );
            Some(Arc::new(pax))
        })
    };
    let engines = nth_pax(1);
    let player = nth_pax(2);
    let prizes = pax.as_ref().and_then(|p| {
        let e = p.by_id(PRIZE_ELEMENT)?;
        let dpx = p.effect(e.effect_number)?;
        let dpd = p.dpds.get(dpx.dpd)?.clone();
        let mask = dpd.pdata.get(dpx.pdata)?.use_texture;
        let sprites = Prize::new(&dpd)?;
        Some((dpd, Arc::new(sprites), mask))
    });
    eprintln!(
        "Gummi effects: prize sprites {}",
        if prizes.is_some() { "read" } else { "missing" }
    );
    (
        FlightFx {
            pax,
            prizes,
            engines,
            player,
            ..Default::default()
        },
        Effects::new(common),
    )
}

/// One tick, after the flight's: the prizes' points are drawn (nearest the
/// eye first), and every running element steps against the camera.
pub fn tick(
    mut flight: ResMut<Flight>,
    mut fx: ResMut<Effects>,
    mut ffx: ResMut<FlightFx>,
    body: Option<Res<super::body::ShipBody>>,
) {
    let f = &mut *flight;
    let (Some(matrix), Some(view)) = (f.frame.as_ref().map(|fr| fr.matrix), f.view) else {
        return;
    };
    let view = effects::view(view.eye, view.look);
    let mut step = Step::default();
    shots(f, &mut fx, &mut ffx, &mut step, &matrix);
    goal(f, &mut fx, &ffx, &mut step, &matrix);
    ship_hit(f, &mut fx, &mut ffx, &mut step, &matrix);
    treasures(f, &mut fx, &mut ffx, &mut step, &matrix);
    if let Some(body) = body.as_deref() {
        flames(f, &mut fx, &mut ffx, &mut step, &body.mounts);
    }
    let FlightFx { prizes, rng, .. } = &mut *ffx;
    if let Some((dpd, sprites, mask)) = prizes.as_ref() {
        let mut order: Vec<usize> = (0..f.prizes.len()).collect();
        order.sort_by(|&a, &b| f.prizes[a].at[2].total_cmp(&f.prizes[b].at[2]));
        let mut quads = Vec::new();
        for k in order {
            let p = &mut f.prizes[k];
            // FUN_1404d7ed0 skips a point of alpha 0.
            if p.alpha == 0 {
                continue;
            }
            let kind = p.kind.byte();
            let Some((shown, next)) = sprites.point_frame(kind, p.look3, rng.unit()) else {
                continue;
            };
            p.look3 = next;
            let at = in_frame(&matrix, p.at);
            let v = ::effect::math::apply(&view, [at[0], at[1], at[2], 1.]);
            quads.extend(sprites.quads(dpd, kind, shown, [v[0], v[1], v[2]], p.alpha));
        }
        fx.add_quads(dpd.clone(), *mask, 0, quads);
    }
    fx.step(&view, &mut step);
    read_back_looks(f, &mut fx, &mut ffx);
    let tick = f.tick;
    for mut e in step.log {
        if let Some(o) = e.as_object_mut() {
            o.insert("tick".into(), tick.into());
        }
        f.log.push(e);
    }
    f.sounds.extend(step.sounds);
}

/// The player shots' pools (FUN_140222100): each kind's element of the
/// third container (category 0x1_0000_0000 and the kind's bit) is started
/// once with its matrix list (FUN_1402bebd0); each shot's entry is its
/// matrix in the world (FUN_140222c30: the rail-local place and direction
/// taken out of the rail, FUN_1401e8140).
fn player_shots(
    f: &mut Flight,
    fx: &mut Effects,
    ffx: &mut FlightFx,
    step: &mut Step,
    matrix: &gummi::rail::Matrix,
) {
    let Some(pax) = ffx.player.clone() else {
        return;
    };
    let none = |_: usize, _: i16| None;
    for (kind, handle, length) in PLAYER_POOLS {
        if !ffx.pools_started.contains(&handle)
            && let Some(id) = element_id(&pax, SHOT_CATEGORY | player_bit(kind))
        {
            ffx.pools_started.push(handle);
            fx.start(handle, &pax, Start::Object { actor: 0, id }, none, step);
            if let Some(i) = fx.instance_mut(handle) {
                i.world = ::effect::math::IDENTITY;
            }
        }
        let Some(i) = fx.instance_mut(handle) else {
            continue;
        };
        i.user.segments = f
            .shots
            .iter()
            .filter(|s| s.kind == kind)
            .take(length)
            .map(|s| {
                let d = s.direction;
                let direction = std::array::from_fn(|k| {
                    d[0] * matrix[0][k] + d[1] * matrix[1][k] + d[2] * matrix[2][k]
                });
                let b = gummi::ship::Shot::player_beam(in_frame(matrix, s.position), direction);
                ::effect::UserSegment {
                    axes: b.axes,
                    direction: b.direction,
                    at: b.at,
                    look: b.look,
                }
            })
            .collect();
    }
    // FUN_1402233f0: a hit takes the first spark entry whose alpha is 0:
    // the place, alpha 0x80, frame 0, a turn from the random number
    // (`* 0x10dcd`, `/ 0x1010102`) and size 10 (1.0). The draw steps each
    // entry's frame and clears its alpha after the last.
    if ffx.sparks.len() != SPARKS {
        ffx.sparks = vec![
            ::effect::UserPoint {
                at: [0.; 3],
                look: [0; 4],
            };
            SPARKS
        ];
    }
    for at in std::mem::take(&mut f.spark_hits) {
        let Some(e) = ffx.sparks.iter_mut().find(|e| e.look[0] == 0) else {
            continue;
        };
        let n = gummi::ship::lcg_next(&mut f.lcg);
        e.at = at;
        e.look = [0x80, 0, (n / 0x0101_0102) as u8, 10];
    }
    if !ffx.pools_started.contains(&SPARKS_HANDLE)
        && let Some(id) = element_id(&pax, SPARK_CATEGORY | player_bit(0x40))
    {
        ffx.pools_started.push(SPARKS_HANDLE);
        fx.start(
            SPARKS_HANDLE,
            &pax,
            Start::Object { actor: 0, id },
            none,
            step,
        );
        if let Some(i) = fx.instance_mut(SPARKS_HANDLE) {
            i.world = ::effect::math::IDENTITY;
        }
    }
    if let Some(i) = fx.instance_mut(SPARKS_HANDLE) {
        i.user.points = ffx.sparks.clone();
    }
    bombs(f, fx, ffx, step, matrix, &pax);
    missiles(f, fx, ffx, step, matrix, &pax);
    // FUN_1401f1110 also starts each fire's flash, the kind's element of
    // category 0x2_0000_0000 (element 0, program 239); it is given no point
    // list (FUN_1402bebf0 hands the draw none), so it draws nothing.
}

/// The bombs' looks: kind 0x49's point list (FUN_140218be0 writes each
/// bomb's place, its look set by FUN_140218dd0 and faded at its life's
/// end), kinds 0x4a/0x4b's own elements following the bomb turned to its
/// way (FUN_14023d6e0, FUN_14023d3a0) and stopped once it blasts or its
/// life ends ([I] FUN_1402be630's fade taken as the stop), and each
/// blast's element at its place.
fn bombs(
    f: &mut Flight,
    fx: &mut Effects,
    ffx: &mut FlightFx,
    step: &mut Step,
    matrix: &gummi::rail::Matrix,
    pax: &Arc<Pax>,
) {
    use gummi::ship::BombState;
    let none = |_: usize, _: i16| None;
    let world_way = |d: [f32; 3]| -> [f32; 3] {
        std::array::from_fn(|k| d[0] * matrix[0][k] + d[1] * matrix[1][k] + d[2] * matrix[2][k])
    };
    if !ffx.pools_started.contains(&BOMB_POOL_HANDLE) && pax.by_id(BOMB_POOL_ELEMENT).is_some() {
        ffx.pools_started.push(BOMB_POOL_HANDLE);
        let id = BOMB_POOL_ELEMENT;
        fx.start(
            BOMB_POOL_HANDLE,
            pax,
            Start::Object { actor: 0, id },
            none,
            step,
        );
        if let Some(i) = fx.instance_mut(BOMB_POOL_HANDLE) {
            i.world = ::effect::math::IDENTITY;
        }
    }
    ffx.bomb_listed.clear();
    let mut points = Vec::new();
    for b in f.bombs.iter().filter(|b| b.kind == 0x49) {
        if matches!(b.state, BombState::Flying | BombState::Fading)
            && points.len() < BOMB_POOL_LENGTH
        {
            ffx.bomb_listed.push(b.serial);
            points.push(::effect::UserPoint {
                at: in_frame(matrix, b.position),
                look: b.look,
            });
        }
    }
    if let Some(i) = fx.instance_mut(BOMB_POOL_HANDLE) {
        i.user.points = points;
    }
    let flying: Vec<(u32, u8, [f32; 3], [f32; 3])> = f
        .bombs
        .iter()
        .filter(|b| b.kind != 0x49 && b.state == BombState::Flying)
        .map(|b| (b.serial, b.kind, b.position, b.direction))
        .collect();
    for &n in &ffx.bombs {
        if !flying.iter().any(|&(m, ..)| m == n) {
            fx.stop(BOMB_HANDLES + u64::from(n), step);
        }
    }
    ffx.bombs.retain(|n| flying.iter().any(|&(m, ..)| m == *n));
    for (n, kind, p, d) in flying {
        let handle = BOMB_HANDLES + u64::from(n);
        if !ffx.bombs.contains(&n) {
            ffx.bombs.push(n);
            if let Some(id) = element_id(pax, SHOT_CATEGORY | bomb_bit(kind)) {
                fx.start(handle, pax, Start::Object { actor: 0, id }, none, step);
            }
        }
        if let Some(i) = fx.instance_mut(handle) {
            i.world = ::effect::instance_matrix(
                in_frame(matrix, p),
                turn_to(world_way(d)),
                [BOMB_SCALE; 3],
            );
        }
    }
    for (kind, at) in std::mem::take(&mut f.bomb_blasts) {
        let Some(id) = element_id(pax, BLAST_CATEGORY | bomb_bit(kind)) else {
            continue;
        };
        ffx.blasts += 1;
        let handle = BLAST_HANDLES + ffx.blasts;
        fx.start(handle, pax, Start::Object { actor: 0, id }, none, step);
        if let Some(i) = fx.instance_mut(handle) {
            i.world = ::effect::instance_matrix(at, [0.; 3], [BLAST_SCALE; 3]);
        }
    }
}

/// The missiles' elements and their hit effects (`MISSILE_HANDLES`).
/// [I] The alpha FUN_14021a150 writes over a missile's last 16 ticks is not
/// passed on.
fn missiles(
    f: &mut Flight,
    fx: &mut Effects,
    ffx: &mut FlightFx,
    step: &mut Step,
    matrix: &gummi::rail::Matrix,
    pax: &Arc<Pax>,
) {
    let none = |_: usize, _: i16| None;
    let world_way = |d: [f32; 3]| -> [f32; 3] {
        std::array::from_fn(|k| d[0] * matrix[0][k] + d[1] * matrix[1][k] + d[2] * matrix[2][k])
    };
    let live: Vec<(u32, u8, [f32; 3], [f32; 3])> = f
        .missiles
        .iter()
        .map(|m| (m.serial, m.kind, m.position, m.direction))
        .collect();
    for &(n, _) in &ffx.missiles {
        if !live.iter().any(|&(m, ..)| m == n) {
            fx.stop(MISSILE_HANDLES + u64::from(n), step);
        }
    }
    ffx.missiles
        .retain(|(n, _)| live.iter().any(|&(m, ..)| m == *n));
    for (n, kind, p, d) in live {
        let handle = MISSILE_HANDLES + u64::from(n);
        let turn = match ffx.missiles.iter().find(|t| t.0 == n) {
            Some(&(_, turn)) => turn,
            None => {
                let turn = turn_to(world_way(d));
                ffx.missiles.push((n, turn));
                if let Some(id) = element_id(pax, SHOT_CATEGORY | missile_bit(kind)) {
                    fx.start(handle, pax, Start::Object { actor: 0, id }, none, step);
                }
                turn
            }
        };
        if let Some(i) = fx.instance_mut(handle) {
            let scale = if kind == 0x47 { 2. } else { 1. };
            i.world = ::effect::instance_matrix(in_frame(matrix, p), turn, [scale; 3]);
            i.user.segments = rail_list(matrix);
        }
    }
    for (kind, hurt, at) in std::mem::take(&mut f.missile_hits) {
        let (category, scale) = if hurt {
            (MISSILE_HURT_CATEGORY, 2.)
        } else {
            (MISSILE_SPENT_CATEGORY, 1.)
        };
        let Some(id) = element_id(pax, category | missile_bit(kind)) else {
            continue;
        };
        ffx.missile_hits += 1;
        let handle = MISSILE_HIT_HANDLES + ffx.missile_hits;
        fx.start(handle, pax, Start::Object { actor: 0, id }, none, step);
        if let Some(i) = fx.instance_mut(handle) {
            i.world = ::effect::instance_matrix(at, [0.; 3], [scale; 3]);
        }
    }
}

/// The shots' effects (FUN_1402228b0's kinds):
/// - the pooled kinds: one entry each in their pool's element, started once
///   with the list (FUN_1402bebe0 / FUN_1402bebd0): kind 0x21's points
///   (element 7, program 239; FUN_14021f140 writes the place), the lasers'
///   (0x22) and ring lasers' (0x24) matrices (elements by category and the
///   kind's bit, program 240; FUN_14021fad0 / FUN_140220c60);
/// - the bombs (0x23) and homing shots (0x25): an element each by
///   category, following the shot (FUN_14023d4d0 keeps the container; [I]
///   the element is started at the shot and moved with it); 0x25's element
///   (FUN_1402217d0) is turned to the shot's direction as it starts, drawn
///   at twice its size, and given the rail's list (FUN_1401f0160), which
///   its ribbon (program 241, space 2) keeps its samples through;
/// - each gun's flash where the shot leaves (FUN_1401f1110).
fn shots(
    f: &mut Flight,
    fx: &mut Effects,
    ffx: &mut FlightFx,
    step: &mut Step,
    matrix: &gummi::rail::Matrix,
) {
    let Some(pax) = ffx.pax.clone() else {
        f.flashes.clear();
        return;
    };
    let none = |_: usize, _: i16| None;
    ffx.listed.clear();
    for (kind, handle, length) in POOLS {
        if !ffx.pools_started.contains(&handle)
            && let Some(id) = element_id(&pax, SHOT_CATEGORY | kind_bit(kind))
        {
            ffx.pools_started.push(handle);
            fx.start(handle, &pax, Start::Object { actor: 0, id }, none, step);
            if let Some(i) = fx.instance_mut(handle) {
                i.world = ::effect::math::IDENTITY;
            }
        }
        let Some(i) = fx.instance_mut(handle) else {
            continue;
        };
        let mut listed = Vec::new();
        let mut points = Vec::new();
        let mut segments = Vec::new();
        for s in f.enemy_flying.iter_mut().filter(|s| s.kind == kind) {
            if listed.len() == length {
                break;
            }
            listed.push(s.serial);
            if kind == 0x21 {
                points.push(::effect::UserPoint {
                    at: s.position,
                    look: s.point_look(),
                });
                continue;
            }
            let b = if kind == 0x22 {
                s.laser_beam(1.)
            } else {
                s.ring_beam(1.)
            };
            segments.push(::effect::UserSegment {
                axes: b.axes,
                direction: b.direction,
                at: b.at,
                look: b.look,
            });
        }
        i.user.points = points;
        i.user.segments = segments;
        ffx.listed.push((handle, listed));
    }
    player_shots(f, fx, ffx, step, matrix);
    // The other kinds' own elements: made, moved, and stopped with the shot.
    let live: Vec<(u32, u8, [f32; 3], [f32; 3])> = f
        .enemy_flying
        .iter()
        .filter(|s| !POOLS.iter().any(|p| p.0 == s.kind))
        .map(|s| (s.serial, s.kind, s.position, s.direction))
        .collect();
    for &n in &ffx.shots {
        if !live.iter().any(|&(m, ..)| m == n) {
            fx.stop(SHOT_HANDLES + u64::from(n), step);
        }
    }
    ffx.shots.retain(|n| live.iter().any(|&(m, ..)| m == *n));
    ffx.homing_turns
        .retain(|(n, _)| live.iter().any(|&(m, ..)| m == *n));
    for (n, kind, p, d) in live {
        let handle = SHOT_HANDLES + u64::from(n);
        if !ffx.shots.contains(&n) {
            ffx.shots.push(n);
            if let Some(id) = element_id(&pax, SHOT_CATEGORY | kind_bit(kind)) {
                fx.start(handle, &pax, Start::Object { actor: 0, id }, none, step);
            }
            if kind == HOMING {
                ffx.homing_turns.push((n, turn_to(d)));
            }
        }
        if let Some(i) = fx.instance_mut(handle) {
            match ffx.homing_turns.iter().find(|t| t.0 == n) {
                Some(&(_, turn)) => {
                    i.world = ::effect::instance_matrix(p, turn, [HOMING_SCALE; 3]);
                    i.user.segments = rail_list(matrix);
                }
                None => i.world = at(p),
            }
        }
    }
    for (kind, p) in std::mem::take(&mut f.flashes) {
        let Some(id) = element_id(&pax, FLASH_CATEGORY | kind_bit(kind)) else {
            continue;
        };
        ffx.flashes += 1;
        let handle = FLASH_HANDLES + ffx.flashes;
        fx.start(handle, &pax, Start::Object { actor: 0, id }, none, step);
        if let Some(i) = fx.instance_mut(handle) {
            i.world = at(p);
        }
    }
}

/// FUN_140210730's goal effect: element 0x33 started in state 0, then
/// placed each tick at (0, 0, ahead) in the rail frame with the frame's
/// turn and scale 0.5 (FUN_140210d30).
fn goal(
    f: &mut Flight,
    fx: &mut Effects,
    ffx: &FlightFx,
    step: &mut Step,
    matrix: &gummi::rail::Matrix,
) {
    let Some(pax) = ffx.pax.as_ref() else {
        return;
    };
    if std::mem::take(&mut f.goal_effect_start) {
        let id = gummi::goal::EFFECT_ELEMENT;
        fx.start(
            GOAL_HANDLE,
            pax,
            Start::Object { actor: 0, id },
            |_: usize, _: i16| None,
            step,
        );
    }
    if let Some(ahead) = f.goal_effect.take()
        && let Some(i) = fx.instance_mut(GOAL_HANDLE)
    {
        let s = gummi::goal::EFFECT_SCALE;
        let mut m = ::effect::math::IDENTITY;
        for (row, axis) in m.iter_mut().zip(matrix).take(3) {
            *row = [axis[0] * s, axis[1] * s, axis[2] * s, 0.];
        }
        let p = in_frame(matrix, [0., 0., ahead]);
        m[3] = [p[0], p[1], p[2], 1.];
        i.world = m;
    }
}

/// The ship's hit effect: on a hit's flag 1, the ship's next update
/// (FUN_1401fd1e0 / FUN_1401fdf90) starts element 1 with the ship's matrix
/// (+0x240) as its base (FUN_1402c6e00(container, 1, start, 1, 0, 0)), so it
/// follows the ship. [I] The flight draws no ship model, so the base is the
/// ship's place with the rail frame's axes, without its roll or bank.
fn ship_hit(
    f: &mut Flight,
    fx: &mut Effects,
    ffx: &mut FlightFx,
    step: &mut Step,
    matrix: &gummi::rail::Matrix,
) {
    let Some(pax) = ffx.pax.clone() else {
        return;
    };
    let at = in_frame(matrix, super::ship_local(f));
    let mut base = ::effect::math::IDENTITY;
    for (row, axis) in base.iter_mut().zip(matrix).take(3) {
        *row = [axis[0], axis[1], axis[2], 0.];
    }
    base[3] = [at[0], at[1], at[2], 1.];
    let mut elements: Vec<(u16, Option<u64>)> =
        vec![(SHIP_HIT_ELEMENT, None); std::mem::take(&mut f.ship_hit_effects) as usize];
    if std::mem::take(&mut f.ship_destroy_effect) {
        elements.push((SHIP_DESTROY_ELEMENT, None));
    }
    if std::mem::take(&mut f.ship_revive_effect) {
        elements.push((SHIP_REVIVE_ELEMENT, None));
    }
    match f.opening_effect.take() {
        Some(super::OpeningEffect::Start) => {
            elements.push((gummi::goal::OPENING_ELEMENT, Some(OPENING_HANDLE)));
        }
        Some(super::OpeningEffect::Release) => fx.release(OPENING_HANDLE),
        Some(super::OpeningEffect::Free) => fx.stop(OPENING_HANDLE, step),
        None => {}
    }
    for (element, own) in elements {
        let Some(e) = pax.by_id(element) else {
            step.log
                .push(serde_json::json!({"event":"gummi_ship_effect_absent","element":element}));
            continue;
        };
        let local = ::effect::instance_matrix(e.translation, e.rotation, e.scale);
        let handle = own.unwrap_or_else(|| {
            ffx.ship_hits += 1;
            SHIP_HIT_HANDLES + ffx.ship_hits - 1
        });
        fx.start(
            handle,
            &pax,
            Start::Object {
                actor: 0,
                id: element,
            },
            |_: usize, _: i16| None,
            step,
        );
        ffx.ship_hit_live.push((handle, local));
        step.log
            .push(serde_json::json!({"event":"gummi_ship_hit_effect",
            "element":element,"at":at}));
    }
    // The start's matrix is the element's base each frame: its own
    // transform rides on the ship's.
    ffx.ship_hit_live
        .retain(|(handle, local)| match fx.instance_mut(*handle) {
            Some(i) => {
                i.world = ::effect::math::mul(&base, local);
                true
            }
            None => false,
        });
}

/// FUN_14023eba0's flame: while the ship is in state 1 or 3 (FUN_1401ffe40,
/// FUN_1401ffdf0) each mount runs its element, made once and bound to the
/// part's bone; otherwise it is ended (FUN_1402be8a0). [I] The rewrite's
/// `Init` (the opening, before the flight starts) stands for state 1.
/// Each frame the element sits at the ship's matrix × the part's place ×
/// the bone (turned, for a spinning bone) × the start's turn × its own.
fn flames(
    f: &Flight,
    fx: &mut Effects,
    ffx: &mut FlightFx,
    step: &mut Step,
    mounts: &[super::body::Mount],
) {
    use gummi::ship::State;
    let Some(pax) = ffx.engines.clone() else {
        return;
    };
    let on = matches!(f.ship.state, State::Init | State::Goal);
    if !on {
        for (handle, ..) in ffx.flames.drain(..) {
            fx.stop(handle, step);
        }
        return;
    }
    let Some(ship) = super::body::engine_place(f) else {
        return;
    };
    if ffx.flames.is_empty() {
        for (k, m) in mounts.iter().enumerate() {
            let Some(e) = pax.by_id(m.element) else {
                continue;
            };
            let handle = FLAME_HANDLES + k as u64;
            fx.start(
                handle,
                &pax,
                Start::Object {
                    actor: 0,
                    id: m.element,
                },
                |_: usize, _: i16| None,
                step,
            );
            let own = ::effect::instance_matrix(e.translation, e.rotation, e.scale);
            ffx.flames.push((handle, own, k));
            step.log
                .push(serde_json::json!({"event":"gummi_engine_flame",
                "element":m.element,"mount":k}));
        }
    }
    let start = ::effect::instance_matrix([0.; 3], FLAME_TURN, [1.; 3]);
    let start = Mat4::from_cols_array_2d(&start);
    for (handle, own, k) in &ffx.flames {
        let (Some(m), Some(i)) = (mounts.get(*k), fx.instance_mut(*handle)) else {
            continue;
        };
        let turn = m.turn.map_or(Mat4::IDENTITY, |rate| {
            Mat4::from_rotation_x(rate * f.tick as f32)
        });
        let base = ship * m.part * m.bone * turn * start;
        let base = base.to_cols_array_2d();
        i.world = ::effect::math::mul(&base, own);
    }
}

/// FUN_140208cd0's effect: state 0 starts the row's element
/// ([`gummi::treasure::effect_element`]); each frame it is drawn at the
/// treasure's place through the rail frame (FUN_1401e8140) at the
/// treasure's size. [I] Its turn is the rail frame's, as the goal's; it is
/// stopped when the treasure is done.
fn treasures(
    f: &mut Flight,
    fx: &mut Effects,
    ffx: &mut FlightFx,
    step: &mut Step,
    matrix: &gummi::rail::Matrix,
) {
    let Some(pax) = ffx.pax.clone() else {
        return;
    };
    let live: Vec<(u64, u16, [f32; 3], f32)> = f
        .treasures
        .flying
        .iter()
        .map(|t| {
            let element = gummi::treasure::effect_element(t.row.flag);
            (t.serial, element, t.item.at, t.item.scale)
        })
        .collect();
    for &n in &ffx.treasures {
        if !live.iter().any(|l| l.0 == n) {
            fx.stop(TREASURE_HANDLES + n, step);
        }
    }
    ffx.treasures.retain(|n| live.iter().any(|l| l.0 == *n));
    for (n, id, at, s) in live {
        let handle = TREASURE_HANDLES + n;
        if !ffx.treasures.contains(&n) {
            ffx.treasures.push(n);
            fx.start(
                handle,
                &pax,
                Start::Object { actor: 0, id },
                |_: usize, _: i16| None,
                step,
            );
        }
        if let Some(i) = fx.instance_mut(handle) {
            let mut m = ::effect::math::IDENTITY;
            for (row, axis) in m.iter_mut().zip(matrix).take(3) {
                *row = [axis[0] * s, axis[1] * s, axis[2] * s, 0.];
            }
            let p = in_frame(matrix, at);
            m[3] = [p[0], p[1], p[2], 1.];
            i.world = m;
        }
    }
}

/// The looks the pooled lists' draws stepped (frame, cleared alpha), back
/// into their shots, as the exe's draws write into the object's list.
fn read_back_looks(f: &mut Flight, fx: &mut Effects, ffx: &mut FlightFx) {
    if let Some(i) = fx.instance_mut(SPARKS_HANDLE) {
        for (e, p) in ffx.sparks.iter_mut().zip(&i.user.points) {
            e.look = p.look;
        }
    }
    if let Some(i) = fx.instance_mut(BOMB_POOL_HANDLE) {
        for (n, p) in ffx.bomb_listed.iter().zip(&i.user.points) {
            if let Some(b) = f.bombs.iter_mut().find(|b| b.serial == *n) {
                b.look[1] = p.look[1];
            }
        }
    }
    for (handle, serials) in &ffx.listed {
        let Some(i) = fx.instance_mut(*handle) else {
            continue;
        };
        let looks: Vec<[u8; 4]> = if *handle == POINTS_HANDLE {
            i.user.points.iter().map(|p| p.look).collect()
        } else {
            i.user.segments.iter().map(|s| s.look).collect()
        };
        for (serial, look) in serials.iter().zip(looks) {
            if let Some(s) = f.enemy_flying.iter_mut().find(|s| s.serial == *serial) {
                s.look = look;
            }
        }
    }
}

/// The effects' meshes for this frame.
pub fn present(
    mut commands: Commands,
    mut fx: ResMut<Effects>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<visual::effect_draw::EffectMaterial>>,
    mut images: ResMut<Assets<Image>>,
    mut seen: Query<&mut Visibility, With<visual::effect_mesh::EffectMesh>>,
) {
    effects::present(
        &mut commands,
        &mut fx,
        None,
        &mut meshes,
        &mut materials,
        &mut images,
        &mut seen,
    );
}

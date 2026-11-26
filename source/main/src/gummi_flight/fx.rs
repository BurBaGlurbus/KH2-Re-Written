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
/// The handle of kind 0x21's point element; a shot's own element runs
/// under `SHOT_HANDLES` + its number, a flash under `FLASH_HANDLES` + n.
const POINTS_HANDLE: u64 = 2;
const SHOT_HANDLES: u64 = 0x1_0000_0000;
const FLASH_HANDLES: u64 = 0x2_0000_0000;
/// Kind 0x21's point (FUN_14021f2a0: +0xc = 0x5000080): alpha 0x80,
/// frame 0, no turn, size 0.5.
const SHOT_LOOK: [u8; 4] = [0x80, 0, 0, 5];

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
    points_started: bool,
}

/// An element of the container by category (FUN_1402c6730).
fn element_id(pax: &Pax, category: u64) -> Option<u16> {
    pax.by_category(category).map(|e| e.id)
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
            ..Default::default()
        },
        Effects::new(common),
    )
}

/// One tick, after the flight's: the prizes' points are drawn (nearest the
/// eye first), and every running element steps against the camera.
pub fn tick(mut flight: ResMut<Flight>, mut fx: ResMut<Effects>, mut ffx: ResMut<FlightFx>) {
    let f = &mut *flight;
    let (Some(matrix), Some(view)) = (f.frame.as_ref().map(|fr| fr.matrix), f.view) else {
        return;
    };
    let view = effects::view(view.eye, view.look);
    let mut step = Step::default();
    shots(f, &mut fx, &mut ffx, &mut step);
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
    let tick = f.tick;
    for mut e in step.log {
        if let Some(o) = e.as_object_mut() {
            o.insert("tick".into(), tick.into());
        }
        f.log.push(e);
    }
    f.sounds.extend(step.sounds);
}

/// The shots' effects (FUN_1402228b0's kinds):
/// - kind 0x21: one point each in its pool's element (FUN_14021ea80 starts
///   element 7 with a 0x300-point list; FUN_14021f140 writes the place);
/// - the others: an element each by category, following the shot
///   (FUN_14023d4d0 keeps the container; [I] the element is started at the
///   shot and moved with it); kinds whose element runs a program the effect
///   player lacks (240, 241) are stepped and not shown;
/// - each gun's flash where the shot leaves (FUN_1401f1110).
fn shots(f: &mut Flight, fx: &mut Effects, ffx: &mut FlightFx, step: &mut Step) {
    let Some(pax) = ffx.pax.clone() else {
        f.flashes.clear();
        return;
    };
    let none = |_: usize, _: i16| None;
    if !ffx.points_started
        && let Some(id) = element_id(&pax, SHOT_CATEGORY | kind_bit(0x21))
    {
        ffx.points_started = true;
        fx.start(
            POINTS_HANDLE,
            &pax,
            Start::Object { actor: 0, id },
            none,
            step,
        );
        if let Some(i) = fx.instance_mut(POINTS_HANDLE) {
            i.world = ::effect::math::IDENTITY;
        }
    }
    if let Some(i) = fx.instance_mut(POINTS_HANDLE) {
        i.user.points = f
            .enemy_flying
            .iter()
            .filter(|s| s.kind == 0x21)
            .take(0x300)
            .map(|s| ::effect::UserPoint {
                at: s.position,
                look: SHOT_LOOK,
            })
            .collect();
    }
    // The other kinds' own elements: made, moved, and stopped with the shot.
    let live: Vec<(u32, u8, [f32; 3])> = f
        .enemy_flying
        .iter()
        .filter(|s| s.kind != 0x21)
        .map(|s| (s.serial, s.kind, s.position))
        .collect();
    for &n in &ffx.shots {
        if !live.iter().any(|&(m, ..)| m == n) {
            fx.stop(SHOT_HANDLES + u64::from(n), step);
        }
    }
    ffx.shots.retain(|n| live.iter().any(|&(m, ..)| m == *n));
    for (n, kind, p) in live {
        let handle = SHOT_HANDLES + u64::from(n);
        if !ffx.shots.contains(&n) {
            ffx.shots.push(n);
            if let Some(id) = element_id(&pax, SHOT_CATEGORY | kind_bit(kind)) {
                fx.start(handle, &pax, Start::Object { actor: 0, id }, none, step);
            }
        }
        if let Some(i) = fx.instance_mut(handle) {
            i.world = at(p);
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

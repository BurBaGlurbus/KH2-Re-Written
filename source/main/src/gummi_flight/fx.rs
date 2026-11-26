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
use crate::world_map::effects::{self, Effects, Step};
use ::effect::prize::Prize;
use bevy::prelude::*;
use data::object_effect::Dpd;
use std::sync::Arc;

/// The prizes' element (FUN_1402c6b30(container, 0x28)).
pub const PRIZE_ELEMENT: u16 = 0x28;
/// The archive FUN_1401f00b0 loads (its folder taken as `gumibattle`).
const ARCHIVES: [&str; 2] = ["gumibattle/60gb_effect.bar", "60gb_effect.bar"];

/// The prize element's DPD, its program 203 groups and texture mask.
type Sprites = (Arc<Dpd>, Arc<Prize>, [u8; 16]);

#[derive(Resource, Default)]
pub struct FlightFx {
    prizes: Option<Sprites>,
    rng: ::effect::Rng,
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
            prizes,
            rng: Default::default(),
        },
        Effects::new(common),
    )
}

/// One tick, after the flight's: the prizes' points are drawn (nearest the
/// eye first), and every running element steps against the camera.
pub fn tick(mut flight: ResMut<Flight>, mut fx: ResMut<Effects>, mut ffx: ResMut<FlightFx>) {
    let f = &mut *flight;
    let (Some(frame), Some(view)) = (f.frame.as_ref(), f.view) else {
        return;
    };
    let view = effects::view(view.eye, view.look);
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
            let at = in_frame(&frame.matrix, p.at);
            let v = ::effect::math::apply(&view, [at[0], at[1], at[2], 1.]);
            quads.extend(sprites.quads(dpd, kind, shown, [v[0], v[1], v[2]], p.alpha));
        }
        fx.add_quads(dpd.clone(), *mask, 0, quads);
    }
    let mut step = Step::default();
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

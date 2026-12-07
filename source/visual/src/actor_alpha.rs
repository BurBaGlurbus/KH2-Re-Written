//! A character's two alpha passes, as the PC draws its actors (draw-01
//! §1.2, §4.2; draw-02 §2). The opaque pass (phase 7) alpha-tests each
//! texel: GS TEST 0x5078d, GREATER than AREF 0x78 of 0x80, which the PC's
//! pixel shader 039 takes as `alphaRef` 239.5/255 and discards below. The
//! blended pass (phase 0xb, TEST 0x5000d: alpha over 0.5/255) draws with
//! SRC_ALPHA / INV_SRC_ALPHA and no depth write. FUN_1401d0320 puts a part
//! whose mesh group word 0 has bit 0 clear in the opaque pass only, and a
//! part with bit 0 set in both; an object drawn below full alpha (a fade)
//! draws every part in the blended pass only.
//!
//! Here a part's own material is the opaque pass ([`REST`]) and an
//! [`AlphaPass`] child of a bit-0 part, sharing its mesh, is the blended one.
//! Its material follows the part's (texture, colour, tint), its render
//! layers the part's, and the child hides while the part's material blends.

use bevy::camera::visibility::RenderLayers;
use bevy::platform::collections::{HashMap, HashSet};
use bevy::prelude::*;

use crate::area_fog::FogMaterial;

/// The opaque pass's alpha test (PS 039 `alphaRef`, AREF 0x78 of 0x80).
pub const REST: AlphaMode = AlphaMode::Mask(239.5 / 255.);

/// The face an actor's triangles are culled on. FUN_1401bde90 draws a
/// skinned model's four vertex buffers: the even ones (strip function 0x00,
/// both sides) with no culling, the odd ones (0x20 / 0x30, one side) with
/// D3D11_CULL_BACK. `data::model_geometry` already gives a two-sided strip
/// entry both windings and a one-sided one its own, so culling every part
/// draws both as the PC does. Nearly every character triangle is one-sided
/// (Axel 4165 of 4208, Sora 2928 of 2976), so drawn unculled a coat or
/// sleeve showed its inside through its openings.
pub const CULL: Option<bevy::render::render_resource::Face> =
    Some(bevy::render::render_resource::Face::Back);

/// A character material's blending at object alpha `alpha` (1 = 0x80):
/// the opaque pass's test at full, the blended pass under it.
pub fn at(alpha: f32) -> AlphaMode {
    if alpha < 1. { AlphaMode::Blend } else { REST }
}

/// The blended pass of its parent part (a mesh group with word 0 bit 0).
/// Spawned as a child of the part with the part's mesh; its material is
/// given by [`ActorAlphaPlugin`].
#[derive(Component)]
pub struct AlphaPass;

/// `source` as the blended pass draws it.
fn blended(source: &FogMaterial) -> FogMaterial {
    let mut m = source.clone();
    m.base.alpha_mode = AlphaMode::Blend;
    m
}

/// Gives each blended pass the blended copy of its part's material (one per
/// part material), keeps the copy in step with the part's material, and
/// hides it while the part itself blends.
#[allow(clippy::type_complexity)]
fn follow_parts(
    mut commands: Commands,
    mut events: MessageReader<AssetEvent<FogMaterial>>,
    mut passes: Query<
        (
            Entity,
            &ChildOf,
            Option<&mut MeshMaterial3d<FogMaterial>>,
            &mut Visibility,
            Option<&RenderLayers>,
        ),
        With<AlphaPass>,
    >,
    parts: Query<(&MeshMaterial3d<FogMaterial>, Option<&RenderLayers>), Without<AlphaPass>>,
    mut materials: ResMut<Assets<FogMaterial>>,
    mut copies: Local<HashMap<AssetId<FogMaterial>, Handle<FogMaterial>>>,
) {
    let mut changed = HashSet::new();
    for event in events.read() {
        match *event {
            AssetEvent::Modified { id } => {
                changed.insert(id);
            }
            AssetEvent::Removed { id } | AssetEvent::Unused { id } => {
                copies.remove(&id);
            }
            _ => {}
        }
    }
    let mut refreshed = HashSet::new();
    for (entity, child_of, own, mut visibility, layers) in &mut passes {
        let Ok((part, part_layers)) = parts.get(child_of.parent()) else {
            continue;
        };
        // Drawn by the cameras that draw its part (a menu's model).
        if layers != part_layers {
            match part_layers {
                Some(l) => {
                    commands.entity(entity).insert(l.clone());
                }
                None => {
                    commands.entity(entity).remove::<RenderLayers>();
                }
            }
        }
        let id = part.0.id();
        let fresh =
            !copies.contains_key(&id) || (changed.contains(&id) && !refreshed.contains(&id));
        let Some(source) = materials.get(&part.0) else {
            continue;
        };
        let hidden = source.base.alpha_mode == AlphaMode::Blend;
        let fresh = fresh.then(|| blended(source));
        let copy = match (copies.get(&id).cloned(), fresh) {
            (Some(copy), Some(m)) => {
                refreshed.insert(id);
                if let Some(mut c) = materials.get_mut(&copy) {
                    *c = m;
                }
                copy
            }
            (Some(copy), None) => copy,
            (None, m) => {
                let copy = materials.add(m.expect("a new copy is made fresh"));
                copies.insert(id, copy.clone());
                copy
            }
        };
        match own {
            Some(mut own) if own.0 != copy => own.0 = copy,
            Some(_) => {}
            None => {
                commands.entity(entity).insert(MeshMaterial3d(copy));
            }
        }
        let want = if hidden {
            Visibility::Hidden
        } else {
            Visibility::Inherited
        };
        if *visibility != want {
            *visibility = want;
        }
    }
}

pub struct ActorAlphaPlugin;

impl Plugin for ActorAlphaPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(PostUpdate, follow_parts);
    }
}

//! The colour a field character is lit with, as the PC executable (Steam
//! build 15194255) picks it.
//!
//! - The light: each frame FUN_1403b9090 calls FUN_140170c10 for the object.
//!   It looks for the polygon of the map's COL_ collision (BAR type 15,
//!   `DAT_140abd458`) under the object (FUN_140173f50 gathers them,
//!   FUN_140173610 keeps the one whose plane, seen from a point 100 above the
//!   feet (`+0x6c`) on its front side, lies nearest that point vertically) and
//!   takes that polygon's first byte as an index into the area's light table
//!   (type-14 record +0x04, 16 RGBA entries, FUN_14016f650). No polygon, or no
//!   COL_, is entry 0. FUN_140171850 then scales it by the area's type-27
//!   point lights (none in Twilight Town; not ported).
//! - The colour moves toward that entry by at most 16 per channel per frame
//!   (actor `+0xa98`, FUN_1403b9090), and jumps to it when the object appears.
//! - The draw: FUN_1403cc3d0 multiplies it with the object colour (`+0x4d8`,
//!   0x80 each), `>> 7`, into the model colour `+0x8b0`, which reaches the
//!   vertex shader as cbShaderParam[1] (0x80 = 1.0) and multiplies the stored
//!   texel: a light of (0x90, 0x7b, 0x6f) warms a character by R ×1.125,
//!   G ×0.96, B ×0.87. The entry's alpha scales the shadow instead
//!   (`actor_shadow`): byte = light A × object A >> 7, then × `+0xb8c` / 128.
use crate::actor_shadow::ShadowCaster;
use crate::area_fog::FogMaterial;
use bevy::prelude::*;
use data::room_collision::RoomCollision;

/// The area's light table and COL_ floor.
#[derive(Resource, Clone, Default)]
pub struct AreaLight {
    pub lights: [[u8; 4]; 16],
    polygons: Vec<LightPolygon>,
}

#[derive(Clone)]
struct LightPolygon {
    /// Corners on the ground plane (game x, z).
    corners: Vec<[f32; 2]>,
    /// (nx, ny, nz, d), the exe's y-down space.
    plane: [f32; 4],
    light: u8,
}

/// FUN_140173f50 raises the query point by the object's `+0x6c`, 100 for
/// field objects (FUN_140170b00 writes `DAT_140623be4` there).
const QUERY_RISE: f32 = 100.;

impl AreaLight {
    /// The table from a type-14 record's bytes (+0x04, 16 × RGBA) and the
    /// COL_ collision, when the map has one.
    pub fn new(lights: [[u8; 4]; 16], floor: Option<&RoomCollision>) -> Self {
        let mut polygons = Vec::new();
        if let Some(c) = floor {
            for p in &c.polygons {
                let corner = |i: i16| {
                    let v = c.vertex_bits.get(usize::try_from(i).ok()?)?;
                    Some([f32::from_bits(v[0]), f32::from_bits(v[2])])
                };
                let mut corners = Vec::with_capacity(4);
                for &i in &p.vertices {
                    if i < 0 {
                        continue;
                    }
                    if let Some(v) = corner(i) {
                        corners.push(v);
                    }
                }
                let Some(plane) = usize::try_from(p.plane)
                    .ok()
                    .and_then(|i| c.plane_bits.get(i))
                    .map(|b| b.map(f32::from_bits))
                else {
                    continue;
                };
                if corners.len() >= 3 && plane[1] != 0. {
                    polygons.push(LightPolygon {
                        corners,
                        plane,
                        light: p.ground,
                    });
                }
            }
        }
        AreaLight { lights, polygons }
    }

    /// FUN_140173610: the light index at feet `at` (game coordinates, y
    /// down): the polygon whose plane is nearest the point 100 above them,
    /// among those that hold it over their outline with it on the front.
    pub fn index_at(&self, at: [f32; 3]) -> u8 {
        let p = [at[0], at[1] - QUERY_RISE, at[2]];
        let mut best = (f32::MAX, 0);
        for poly in &self.polygons {
            let [nx, ny, nz, d] = poly.plane;
            if p[0] * nx + p[1] * ny + p[2] * nz + d < 0. {
                continue;
            }
            if !inside(&poly.corners, [p[0], p[2]]) {
                continue;
            }
            let y = (-d - (p[2] * nz + p[0] * nx)) / ny;
            let gap = (p[1] - y).abs();
            if gap < best.0 {
                best = (gap, poly.light);
            }
        }
        best.1
    }

    /// The table entry for a light index (entry 0 past the table).
    pub fn colour(&self, index: u8) -> [u8; 4] {
        self.lights
            .get(index as usize)
            .copied()
            .unwrap_or(self.lights[0])
    }
}

/// Whether `p` lies inside the polygon's outline on the ground plane
/// (FUN_14018b8d0's test, read as a projection on x and z [I]).
fn inside(corners: &[[f32; 2]], p: [f32; 2]) -> bool {
    let mut sign = 0.;
    for i in 0..corners.len() {
        let a = corners[i];
        let b = corners[(i + 1) % corners.len()];
        let cross = (b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0]);
        if cross != 0. {
            if sign != 0. && cross.signum() != sign {
                return false;
            }
            sign = cross.signum();
        }
    }
    true
}

/// FUN_1403b9090's easing: each channel toward the target by at most 16.
pub fn ease(current: [u8; 4], target: [u8; 4]) -> [u8; 4] {
    std::array::from_fn(|i| {
        let d = (target[i] as i32 - current[i] as i32).clamp(-16, 16);
        (current[i] as i32 + d) as u8
    })
}

/// On a character's root: lit by the area's light table. Its model's
/// materials take the colour; its shadow the entry's alpha.
#[derive(Component, Default)]
pub struct LitActor {
    /// The eased colour (`+0xa98`); `None` until the first frame.
    pub colour: Option<[u8; 4]>,
}

/// Steps each lit character's colour once per game frame (60 Hz) and puts it
/// on its materials and its shadow.
fn light_actors(
    time: Res<Time>,
    mut ticks: Local<f32>,
    area: Option<Res<AreaLight>>,
    mut actors: Query<(
        Entity,
        &GlobalTransform,
        &mut LitActor,
        Option<&mut ShadowCaster>,
    )>,
    children: Query<&Children>,
    parts: Query<&MeshMaterial3d<FogMaterial>>,
    mut materials: ResMut<Assets<FogMaterial>>,
) {
    let Some(area) = area else { return };
    *ticks += time.delta_secs() * 60.;
    let steps = ticks.floor().min(8.) as u32;
    *ticks -= ticks.floor();
    for (entity, transform, mut lit, shadow) in &mut actors {
        let t = transform.translation();
        let target = area.colour(area.index_at([t.x, -t.y, -t.z]));
        let colour = match lit.colour {
            None => target,
            Some(mut c) => {
                for _ in 0..steps {
                    c = ease(c, target);
                }
                c
            }
        };
        lit.colour = Some(colour);
        if let Some(mut s) = shadow {
            let light = colour[3] as f32 / 128.;
            if s.light != light {
                s.light = light;
            }
        }
        let tint = Vec4::new(
            colour[0] as f32 / 128.,
            colour[1] as f32 / 128.,
            colour[2] as f32 / 128.,
            1.,
        );
        // Parts spawned later (an outfit, a form) take it on their first
        // frame; the others are left alone.
        for part in children.iter_descendants(entity) {
            if let Ok(handle) = parts.get(part)
                && materials
                    .get(&handle.0)
                    .is_some_and(|m| m.extension.tint != tint)
                && let Some(mut m) = materials.get_mut(&handle.0)
            {
                m.extension.tint = tint;
            }
        }
    }
}

pub struct ActorLightPlugin;

impl Plugin for ActorLightPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(PostUpdate, light_actors);
    }
}

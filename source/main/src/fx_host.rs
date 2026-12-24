//! What the effect players share: the field's (`test_room::drive_fx`,
//! `test_room::spell_fx`), the cutscenes' (`cutscene::fx`) and the world
//! map's (`world_map::effects`). Each was written with its own copy of these.

use ::effect::{ModelDraw, math::Mat};
use bevy::math::{Mat4, Vec3, Vec4};
use data::object_effect::{self, Dpd, OmdHeader, OmdMesh};
use std::collections::HashMap;
use std::sync::Arc;
use visual::effect_draw::{Blend, TexKey, model_alpha, report_missing};
use visual::effect_mesh::Vertices;

/// The exe's draw order key (FUN_1402c2720 / FUN_1402c27a0, as the event
/// presenter ranks them): odd layers behind everything, even layers in
/// front, 0 by depth.
pub fn layer_rank(layer: u8) -> i8 {
    match layer {
        0 => 0,
        v if v % 2 == 1 => -((v as i8 + 1) / 2),
        v => (v / 2) as i8,
    }
}

/// A scene matrix in the effects' y-down game space (scene = (x, -y, -z)).
pub fn scene_to_effect(m: Mat4) -> Mat {
    let flip = Mat4::from_diagonal(Vec4::new(1., -1., -1., 1.));
    (flip * m * flip).to_cols_array_2d()
}

/// The matrix's axes without their scale.
pub fn unit_axes(m: &Mat) -> Mat {
    let mut out = *m;
    for axis in out.iter_mut().take(3) {
        let v = Vec3::new(axis[0], axis[1], axis[2]).normalize_or_zero();
        *axis = [v.x, v.y, v.z, axis[3]];
    }
    out
}

/// A model's OMD header and meshes, read once per effect file and model.
pub type ParsedModel = (OmdHeader, Vec<OmdMesh>);

/// A batch's vertices, kept between ticks.
pub type Batch = Vertices;

/// What a batch is drawn with: its texture page, blend, wrap and layer.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct BatchKey {
    pub texture: Option<TexKey>,
    pub blend: Blend,
    pub repeat: bool,
    /// Draw layer rank (pppRyjMngFlag): negative behind, positive in front.
    pub layer: i8,
    /// The draw writes depth (a program 203 group with +0xb 0xff:
    /// [`visual::effect_draw::EffectMaterial::depth_write`]).
    pub depth_write: bool,
}

/// The state a model draw writes into: the parsed models, the batches, the
/// textures already reported missing and the common effect file.
pub struct ModelTarget<'a> {
    pub models: &'a mut HashMap<(usize, i16), Option<ParsedModel>>,
    pub batches: &'a mut HashMap<BatchKey, Batch>,
    pub missing: &'a mut Vec<(usize, u16)>,
    pub common: Option<&'a Arc<Dpd>>,
    /// Who draws, for the missing-texture report ("drive model", ...).
    pub label: &'static str,
}

/// A model's first matrix places it on screen. Its optional second
/// matrix supplies the depth used for occlusion. Keep the same projected
/// x/y by moving along the view ray before returning to scene space.
fn model_point(a: &Mat, b: Option<&Mat>, v: [i16; 3]) -> [f32; 3] {
    let vertex = [v[0] as f32, v[1] as f32, v[2] as f32, 1.];
    let [x, y, z, _] = ::effect::math::apply(a, vertex);
    if let Some(depth) = b
        && z > f32::EPSILON
    {
        let corrected = ::effect::math::apply(depth, vertex)[2];
        // Leave clipping at the eye to the GPU. A correction crossing
        // the eye would invert the triangle or divide by zero.
        if corrected > 0. && corrected.is_finite() && corrected != z {
            let scale = corrected / z;
            return [x * scale, y * scale, corrected];
        }
    }
    [x, y, z]
}

/// One effect model draw into its batches: the vertices through `scene`,
/// the texture page from the effect's mask, VS 005's colour
/// (sat(vertex/255 · part/128) · 255/128).
pub fn model(
    target: ModelTarget<'_>,
    dpd: &Arc<Dpd>,
    mask: &[u8; 16],
    d: &ModelDraw,
    layer: i8,
    scene: &impl Fn([f32; 3]) -> [f32; 3],
) {
    // A depth-only draw writes no colour.
    if d.depth_only {
        return;
    }
    let ModelTarget {
        models,
        batches,
        missing,
        common,
        label,
    } = target;
    let cached = models
        .entry((Arc::as_ptr(dpd) as usize, d.model))
        .or_insert_with(|| {
            let m = dpd.models.get(&d.model)?;
            let header = object_effect::omd_header(&dpd.bytes, m.hdr).ok()?;
            let meshes = object_effect::omd_meshes(&dpd.bytes, m.hdr).ok()?;
            Some((header, meshes))
        });
    let Some((header, meshes)) = cached.as_ref() else {
        return;
    };
    let vertex = |i: u16| -> Option<[f32; 3]> {
        let v = match &d.vertices {
            Some(o) => o.get(i as usize).copied(),
            None => dpd.vertex(d.model, i),
        }?;
        Some(scene(model_point(&d.a, d.b.as_ref(), v)))
    };
    let blend = Blend::of(model_alpha(header.alpha, d.mode));
    let repeat = header.flags & 4 != 0;
    let part = d.rgba.map(|c| c as f32 / 128.);
    for mesh in meshes {
        let texture = if mesh.textured {
            let Some(t) = TexKey::pick(dpd, mask, common, mesh.tex0) else {
                report_missing(missing, Arc::as_ptr(dpd) as usize, mesh.tex0, label);
                continue;
            };
            Some(t)
        } else {
            None
        };
        let shift = texture.map_or(4, |t| t.tw as u32 + 4).min(31);
        // The mesh's triangles follow the batch's earlier ones, as they did
        // when each mesh made its own batch first.
        let batch = batches
            .entry(BatchKey {
                texture,
                blend,
                repeat,
                layer,
                depth_write: false,
            })
            .or_default();
        for t in &mesh.triangles {
            let [Some(a), Some(b), Some(c)] = t.index.map(vertex) else {
                continue;
            };
            for (k, point) in [a, b, c].iter().enumerate() {
                batch.positions.push(*point);
                let (u, v) = (t.uv[k][0] as i32, t.uv[k][1] as i32);
                let su = d.scroll[0] >> shift;
                let sv = d.scroll[1] >> (texture.map_or(4, |t| t.th as u32 + 4).min(31));
                batch.uvs.push([
                    u.wrapping_add(su) as f32 / 4096.,
                    v.wrapping_add(sv) as f32 / 4096.,
                ]);
                let c = t.colour[k];
                let out: [f32; 4] = std::array::from_fn(|i| {
                    ((c[i] as f32 / 255.) * part[i]).min(1.) * (255. / 128.)
                });
                batch.colors.push(out);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn depth_matrix_moves_effect_without_displacing_its_projection() {
        let a = Mat4::from_translation(Vec3::new(0., 0., 100.)).to_cols_array_2d();
        let b = Mat4::from_translation(Vec3::new(8., -6., 90.)).to_cols_array_2d();
        let vertex = [20, -10, 0];
        assert_eq!(model_point(&a, None, vertex), [20., -10., 100.]);
        assert_eq!(model_point(&a, Some(&b), vertex), [18., -9., 90.]);
        for z in [-101, -100, -95] {
            let v = [20, -10, z];
            assert_eq!(model_point(&a, Some(&b), v), model_point(&a, None, v));
        }
    }
}

//! The Gummi Ship's body in the flight (FUN_1401fa590: FUN_14052c3e0 reads
//! the block shapes and textures, FUN_1402061d0 builds the ship's body with
//! FUN_140529ac0, `gummi::ship_model`, and its textures with
//! FUN_14052b4e0).
//!
//! The flown ship is the plan ship select left in its first slot
//! (FUN_140151c80, filled by FUN_1402437f0), handed over as `--plan`, or a
//! saved ship from the handed save (`--custom`); with none (a flight
//! started on its own) it is the Highwind blueprint's (item 0xd2) [I].
//! The plan's second-list blocks are parts with models of their own (guns,
//! engines, wings: `50gumientry.bin` objects, FUN_1401e23d0), each placed
//! on the ship by FUN_140205c20 (`gummi::ship_model::parts`) and drawn in
//! its set's first pose.
//! Engines and spinners turn (`spin`, `turn_parts`).
//! [Not built] The Teeny ships (FUN_140151cc0), the parts' colour group
//! (FUN_14052e420 hands each its group's texture, +0x270), the guns'
//! aim and the parts' own rules, the light on the body (its packets carry normals)
//! and the shared 8-bit layer of the textures (the last "pxl"/"clt"
//! entries).
use super::{Flight, to_scene};
use bevy::prelude::*;
use data::path_lookup::Library;
use visual::area_fog::{AddFogged, FogMaterial};

/// The blueprint whose ship is flown [I].
const FLOWN_BLUEPRINT: u32 = 0xd2;
/// A material's texture (FUN_14052b4e0's environment 0 of the "base"
/// template: TEX0 PSMT4, 256x128, uploaded as CT32).
const TEXTURE_SIZE: (u32, u32) = (256, 128);

/// The built body and its materials' pictures (RGBA by colour group).
#[derive(Resource)]
pub(super) struct ShipBody {
    body: gummi::ship_model::Body,
    pictures: Vec<Option<Vec<u8>>>,
    /// The parts with a model, and where each sits on the ship.
    /// With its colour group, and whether it is mirrored.
    parts: Vec<(Transform, u8, bool, std::sync::Arc<PartModel>, GunTurns)>,
    /// The single and spread gun parts (`gummi::ship::gun_blocks`) and
    /// their places on the ship.
    pub(super) guns: Vec<(u16, [f32; 3])>,
    holder: Option<Entity>,
    /// The engines that carry a flame ([`flame`]).
    pub(super) mounts: Vec<Mount>,
}

/// An engine's flame mount (FUN_14023eba0): the second flight effect
/// file's element, the part's place on the ship and the bone it rides
/// (both the exe's row-vector matrices, rows = axes, as glam columns),
/// and the bone's own turn when it is the one that spins.
#[derive(Clone, Copy, Debug)]
pub(super) struct Mount {
    pub(super) element: u16,
    pub(super) part: Mat4,
    pub(super) bone: Mat4,
    pub(super) turn: Option<f32>,
}

/// gb::DECOGUMI_ENGINE's flame (FUN_14023eba0): objects 0x247, 0x248 and
/// 0x249 start element 0, 1 and 2 of container DAT_140aea3e8
/// (`60gb_effect.bar`'s second PAX, FUN_1401f0180) on bone 0, 0 and 5
/// of their model.
pub(super) fn flame(object: u16) -> Option<(u16, usize)> {
    match object {
        0x247 => Some((0, 0)),
        0x248 => Some((1, 0)),
        0x249 => Some((2, 5)),
        _ => None,
    }
}

/// A part's place on the ship as the body's holder sees it: the exe's
/// row-vector matrix with the model's y and z negated on both sides.
fn part_transform(m: &[[f32; 4]; 4]) -> Transform {
    let flip = Vec3::new(1., -1., -1.);
    let col = |k: usize| Vec3::new(m[k][0], m[k][1], m[k][2]) * flip * flip[k];
    let t = Vec3::new(m[3][0], m[3][1], m[3][2]) * flip;
    Transform::from_matrix(Mat4::from_cols(
        col(0).extend(0.),
        col(1).extend(0.),
        col(2).extend(0.),
        t.extend(1.),
    ))
}

/// A part's model: its meshes in the bind pose (positions by corner) with
/// their UVs. The part's archive holds no texture: it wears its colour
/// group's (FUN_14052e420).
pub(super) struct PartModel {
    meshes: Vec<PartMesh>,
    /// The bind matrices of its bones (the exe's row-vector rows).
    bones: Vec<Mat4>,
    /// What turns while the ship flies, and the meshes that turn with it
    /// (all of them for a whole-part spin).
    spin: Option<(Spin, Mat4, Vec<PartMesh>)>,
}

/// An axis of the part's model space (FUN_1401aac80 X, FUN_1401aad20 Y,
/// FUN_1401aadc0 Z; their matrices, FUN_1401411b0/FUN_140141270/
/// FUN_140141320, are the usual right-handed turns).
#[derive(Clone, Copy, Debug)]
enum Axis {
    X,
    Y,
    Z,
}

/// A part that turns while the ship flies: its angle grows by `rate`
/// radians each frame (times the frame time DAT_140717480, 1 at 60 fps),
/// or, for a gun, is the guns' turn toward the field's mode.
#[derive(Clone, Copy, Debug)]
struct Spin {
    /// The bone turned, or none for the whole part.
    bone: Option<usize>,
    axis: Axis,
    rate: f32,
    /// A gun's turn toward the field's mode ([`gun_turns`]) instead of
    /// `rate`.
    gun: bool,
}

/// gb::DECOGUMI_ENGINE (FUN_14023eba0, for objects 0x247..0x24e and
/// 0x2b6) turns one bone of its model in the bone's own space each frame
/// (`rot * bone`, FUN_14013f850, written back by FUN_1401a8830); the
/// rates are DAT_1405b64f0/f4/f8. gb::DECOGUMI_PHYSICAL (FUN_14023f200,
/// 0x25b and 0x26b) turns the whole part in its own space about Z at
/// DAT_1405b50a0 and DAT_1405b22fc; 0x25c about Y at DAT_1405b50a0 times
/// `system` ([`system_rate`]).
fn spin(object: u16, system: f32) -> Option<Spin> {
    const FAST: f32 = 1.343_903_5; // DAT_1405b64f0
    const SLOW: f32 = -0.191_986_22; // DAT_1405b64f4
    const MID: f32 = -0.366_519_15; // DAT_1405b64f8
    let bone = |bone, axis, rate| {
        Some(Spin {
            bone: Some(bone),
            axis,
            rate,
            gun: false,
        })
    };
    let whole = |axis, rate| {
        Some(Spin {
            bone: None,
            axis,
            rate,
            gun: false,
        })
    };
    let gun = |bone| {
        Some(Spin {
            bone,
            axis: Axis::Y,
            rate: 0.,
            gun: true,
        })
    };
    match object {
        0x247 | 0x248 => bone(4, Axis::X, FAST),
        0x249 | 0x24d => bone(5, Axis::X, FAST),
        0x24a => bone(2, Axis::Y, MID),
        0x24b | 0x24c => bone(2, Axis::Y, SLOW),
        0x24e | 0x2b6 => bone(2, Axis::X, SLOW),
        0x25b => whole(Axis::Z, std::f32::consts::FRAC_PI_6), // DAT_1405b50a0
        0x25c => whole(Axis::Y, std::f32::consts::FRAC_PI_6 * system),
        0x26b => whole(Axis::Z, 0.052_359_88), // DAT_1405b22fc
        // FUN_140201140 marks these guns' +0x5a0 bit 1 (the whole part
        // turns) or bit 2 (bone 5 turns) for FUN_140202bd0; its other
        // guns (0x1ed, 0x1f0, 0x1f3, 0x1f9, 0x1fa) keep facing ahead.
        0x1ee | 0x1f1 | 0x1f4 => gun(None),
        0x1ef | 0x1f2 | 0x1f5 => gun(Some(5)),
        _ => None,
    }
}

/// A turning piece of a part: its pivot (the bone's bind matrix in the
/// part's model space, identity for a whole part) and its turn.
#[derive(Component)]
pub(super) struct PartSpin {
    pivot: Mat4,
    spin: Spin,
    /// A gun's quarter turn for each field mode ([`gun_turns`]), its turn
    /// now, and the flight frame it was last moved at.
    guns: GunTurns,
    turn: Quat,
    ticked: u64,
}

/// For each field mode, the quarter turn (0..3) a gun takes, or none.
type GunTurns = [Option<u8>; 4];

/// FUN_140202bd0 / FUN_140202920: in each field mode a main-ship gun takes
/// the first quarter turn `i` (`rot * base`) whose forward lies within 10°
/// (DAT_1405b2300, by FUN_1402182e0's acos) of the mode's direction: +Z,
/// -X, -Z, +X in the ship's space (the `local_e8` table).
/// - A whole gun turns about its own Y by `i * π/2`; its forward is its -Z
///   (DAT_1405abfd0) through the part's matrix. Without a match it keeps
///   its turn.
/// - A bone gun's turn is Y by `i * π/2`, then Z by π/2 (FUN_140202920's
///   second turn, by DAT_140623ab0), on the bone as FUN_1401a7950 reads it
///   (its y and z columns negated). Its forward is the bone's +X
///   (DAT_140623cb0) through that, then the part. Without a match it goes
///   back to its bone's own place.
fn gun_turns(spin: &Spin, part: Mat4, pivot: Mat4) -> GunTurns {
    const NEAR: f32 = 0.174_532_92; // DAT_1405b2300
    if !spin.gun {
        return [None; 4];
    }
    let dirs = [Vec3::Z, Vec3::NEG_X, Vec3::NEG_Z, Vec3::X];
    dirs.map(|dir| {
        (0..4u8).find(|&i| {
            let turn = Mat4::from_quat(gun_turn(spin, i));
            let flip = Mat4::from_scale(Vec3::new(1., -1., -1.));
            let forward = match spin.bone {
                None => part * turn * Vec4::new(0., 0., -1., 0.),
                Some(_) => part * flip * pivot * turn * Vec4::X,
            };
            forward
                .truncate()
                .try_normalize()
                .is_some_and(|f| f.dot(dir).clamp(-1., 1.).acos() <= NEAR)
        })
    })
}

/// A gun's quarter turn `i` in its own space ([`gun_turns`]).
fn gun_turn(spin: &Spin, i: u8) -> Quat {
    use std::f32::consts::FRAC_PI_2;
    let y = Quat::from_rotation_y(f32::from(i) * FRAC_PI_2);
    match spin.bone {
        None => y,
        Some(_) => Quat::from_rotation_z(FRAC_PI_2) * y,
    }
}

/// One mesh of a part: positions, UVs and vertex colours by corner.
type PartMesh = (Vec<[f32; 3]>, Vec<[f32; 2]>, Vec<[f32; 4]>);

/// `obj/<model>.mdlx`'s model (its type-4 entry) in its bind pose.
fn part_model(library: &mut Library, model: &str, turn: Option<Spin>) -> Option<PartModel> {
    let archive = library.read(&format!("obj/{model}.mdlx")).ok()?;
    let bar = data::bar::read_bar(&archive).ok()?;
    let entry = bar.entries.iter().find(|e| e.entry_type == 4)?;
    let at = usize::try_from(entry.offset).ok()?;
    let bytes = archive.get(at..at + entry.size as usize)?;
    let model = data::model_inspection::model_from_payload(bytes, None, &[]).ok()?;
    let geometry = data::model_geometry::read_geometry(bytes).ok()?;
    let routes = data::model_inspection_textures::read_uv_routes(
        bytes,
        &geometry,
        1,
        &[data::model_inspection_textures::UvProfile::Kkdf2IntegerTruncated],
    )
    .ok()?;
    let pose: Vec<[f32; 3]> = model
        .poses
        .first()?
        .position_bits
        .iter()
        .map(|p| p.map(f32::from_bits))
        .collect();
    let route = routes.first()?;
    let bones = model
        .poses
        .first()
        .map(|p| {
            p.matrix_bits
                .iter()
                .map(|m| Mat4::from_cols_array(&m.map(f32::from_bits)))
                .collect()
        })
        .unwrap_or_default();
    // The vertices the turned bone carries: its own and its children's
    // (the pose's parents precede their children).
    let rigid = model.skinning.rigid();
    let turned: Option<(Vec<bool>, Mat4)> = turn.and_then(|t| {
        let Some(bone) = t.bone else {
            return Some((Vec::new(), Mat4::IDENTITY));
        };
        let bones = &model.skinning.bones;
        let first = model.poses.first()?;
        let parent = |b: &data::model_skeleton::BoneRecord| match first.profile {
            data::model_pose::PoseProfile::Legacy => b.header_i32[1],
            data::model_pose::PoseProfile::Modern => i32::from(b.header_i16[2]),
        };
        let mut carried = vec![false; bones.len()];
        for (k, b) in bones.iter().enumerate() {
            let p = parent(b);
            carried[k] = k == bone || (p >= 0 && carried.get(p as usize).copied().unwrap_or(false));
        }
        let matrix = first.matrix_bits.get(bone)?.map(f32::from_bits);
        let pivot = Mat4::from_cols_array(&matrix);
        let vertices = rigid
            .as_ref()?
            .iter()
            .map(|(b, _)| carried.get(usize::from(*b)).copied().unwrap_or(false))
            .collect();
        Some((vertices, pivot))
    });
    let mut meshes = Vec::new();
    let mut turning = Vec::new();
    for (k, part) in model.parts.iter().enumerate() {
        let uvs: Vec<[f32; 2]> = route
            .parts
            .get(k)?
            .expanded_uv_bits
            .iter()
            .map(|uv| uv.map(f32::from_bits))
            .collect();
        if part.indices.is_empty() || uvs.len() != part.indices.len() {
            continue;
        }
        let positions = part
            .indices
            .iter()
            .map(|&i| pose.get(i as usize).copied())
            .collect::<Option<Vec<_>>>()?;
        let colours = if part.corner_colours.len() == part.indices.len() {
            part.corner_colours
                .iter()
                .map(|c| {
                    let v = c.map(|v| f32::from(v) / 128.);
                    [v[0], v[1], v[2], 1.]
                })
                .collect()
        } else {
            vec![[1.; 4]; part.indices.len()]
        };
        match &turned {
            // A whole part turns with all its meshes.
            Some((vertices, _)) if vertices.is_empty() => {
                turning.push((positions, uvs, colours));
            }
            // Each triangle goes with its first corner's bone.
            Some((vertices, _)) => {
                let mut kept: PartMesh = Default::default();
                let mut moved: PartMesh = Default::default();
                for (t, tri) in part.indices.chunks(3).enumerate() {
                    let to = if vertices.get(tri[0] as usize).copied().unwrap_or(false) {
                        &mut moved
                    } else {
                        &mut kept
                    };
                    for c in t * 3..(t * 3 + tri.len()) {
                        to.0.push(positions[c]);
                        to.1.push(uvs[c]);
                        to.2.push(colours[c]);
                    }
                }
                if !kept.0.is_empty() {
                    meshes.push(kept);
                }
                if !moved.0.is_empty() {
                    turning.push(moved);
                }
            }
            None => meshes.push((positions, uvs, colours)),
        }
    }
    let spin = match (turn, turned) {
        (Some(t), Some((_, pivot))) if !turning.is_empty() => Some((t, pivot, turning)),
        _ => None,
    };
    Some(PartModel {
        meshes,
        bones,
        spin,
    })
}

/// The parts' models (`50gumientry.bin`'s model name, `obj/<model>.mdlx`),
/// each with where it sits on the ship and its colour group.
#[allow(clippy::type_complexity)]
fn part_models(
    library: &mut Library,
    parts: &[gummi::ship_model::Part],
    system: f32,
) -> (
    Vec<(Transform, u8, bool, std::sync::Arc<PartModel>, GunTurns)>,
    Vec<Mount>,
) {
    let Some(objects) = library
        .read("50gumientry.bin")
        .ok()
        .and_then(|b| data::objentry::read(&b).ok())
    else {
        return Default::default();
    };
    let mut mounts = Vec::new();
    let mut models: std::collections::HashMap<u16, Option<std::sync::Arc<PartModel>>> =
        std::collections::HashMap::new();
    let mut out = Vec::new();
    for part in parts {
        let model = models
            .entry(part.object)
            .or_insert_with(|| {
                let o = objects
                    .iter()
                    .find(|o| o.object_id == u32::from(part.object))?;
                let name = String::from_utf8_lossy(&o.model_name)
                    .trim_end_matches('\0')
                    .to_string();
                let turn = spin(part.object, system);
                let model = part_model(library, &name, turn);
                match &model {
                    None => eprintln!("Gummi ship part {:#x}: no model ({name})", part.object),
                    Some(m) if turn.is_some() => eprintln!(
                        "Gummi ship part {:#x} ({name}): {:?} turns {} corners about {:?}, their middle {:?}",
                        part.object,
                        turn,
                        m.spin
                            .as_ref()
                            .map_or(0, |s| s.2.iter().map(|m| m.0.len()).sum()),
                        m.spin
                            .as_ref()
                            .map(|s| (s.1.x_axis.truncate(), s.1.w_axis.truncate())),
                        m.spin.as_ref().map(|s| {
                            let all: Vec<Vec3> =
                                s.2.iter().flat_map(|m| m.0.iter().map(|p| Vec3::from(*p))).collect();
                            all.iter().sum::<Vec3>() / all.len().max(1) as f32
                        })
                    ),
                    Some(_) => {}
                }
                model.map(std::sync::Arc::new)
            })
            .clone();
        if let (Some(model), Some((element, bone))) = (&model, flame(part.object))
            && let Some(&bind) = model.bones.get(bone)
        {
            // The spin's bone turns under the flame too (FUN_14023eba0
            // writes it back before the flame's test).
            let turn = spin(part.object, system)
                .filter(|s| s.bone == Some(bone) && matches!(s.axis, Axis::X))
                .map(|s| s.rate);
            mounts.push(Mount {
                element,
                part: Mat4::from_cols_array_2d(&part.matrix),
                bone: bind,
                turn,
            });
        }
        if let Some(model) = model {
            let guns = model.spin.as_ref().map_or([None; 4], |(spin, pivot, _)| {
                gun_turns(spin, Mat4::from_cols_array_2d(&part.matrix), *pivot)
            });
            if guns.iter().any(Option::is_some) {
                eprintln!(
                    "Gummi gun {:#x}: quarter turns by field mode {guns:?}",
                    part.object
                );
            }
            out.push((
                part_transform(&part.matrix),
                part.group,
                part.mirrored,
                model,
                guns,
            ));
        }
    }
    (out, mounts)
}

/// FUN_140206250(0): `gumibattle/systemparam.bin` (loaded by
/// FUN_140206280 into DAT_140af07c0) holds a count at +4 and 0x20-byte
/// records from +8; the one keyed 0 gives the float at its +8, which 0x25c
/// turns by. 0 when the file or the record is absent (the exe would read
/// through a null).
fn system_rate(library: &mut Library) -> f32 {
    let Ok(b) = library.read("gumibattle/systemparam.bin") else {
        return 0.;
    };
    let word = |at: usize| b.get(at..at + 4).map(|w| [w[0], w[1], w[2], w[3]]);
    let count = word(4).map_or(0, i32::from_le_bytes).max(0) as usize;
    let rate = (0..count)
        .map(|k| 8 + k * 0x20)
        .find(|&at| word(at).map(i32::from_le_bytes) == Some(0))
        .and_then(|at| word(at + 8).map(f32::from_le_bytes))
        .unwrap_or(0.);
    eprintln!("Gummi systemparam: {count} records, record 0's rate {rate}");
    rate
}

/// Material `(clt, pxl)`'s picture: the pixel entry's 4-bit indices
/// through the CLUT entry's 16 colours (0x80 = full).
fn picture(clt: &[u8], pxl: &[u8]) -> Option<Vec<u8>> {
    let (w, h) = TEXTURE_SIZE;
    let indices = data::model_texture_pixels::decode_stored_indices(pxl, w, h, 4, 0).ok()?;
    let mut out = Vec::with_capacity((w * h * 4) as usize);
    for p in 0..(w * h) as usize {
        let i = usize::from((indices[p / 2] >> if p % 2 == 0 { 4 } else { 0 }) & 15);
        let c = clt.get(i * 4..i * 4 + 4)?;
        out.extend_from_slice(&[
            c[0],
            c[1],
            c[2],
            (u16::from(c[3]) * 255 / 128).min(255) as u8,
        ]);
    }
    Some(out)
}

pub(super) fn load(library: &mut Library, flown: Option<&[u8]>) -> Option<ShipBody> {
    let blocks = library.read("gumimenu/gumiblockdata.bin").ok()?;
    let shapes = library.read("gumimenu/attachdata.bar").ok()?;
    let plans = library.read("gumimenu/us/planinfo.bar").ok()?;
    let textures = library.read("gumiblock/tex.bar").ok()?;
    let plans = gummi::blueprint::PlanInfo::read(&plans)?;
    let plan = match flown {
        Some(bytes) => gummi::blueprint::Plan(bytes),
        None => {
            let [Some(plan), ..] = plans.blueprint(FLOWN_BLUEPRINT)? else {
                return None;
            };
            plan
        }
    };
    let body = gummi::ship_model::build(plan.0, &blocks, &shapes)?;
    let entries = gummi::ship_model::bar_entries(&textures)?;
    let inner = |name: &[u8; 4]| {
        entries
            .iter()
            .find(|(n, _)| n == name)
            .and_then(|(_, b)| gummi::ship_model::bar_entries(b))
    };
    let (clt, pxl) = (inner(b"clt\0")?, inner(b"pxl\0")?);
    let pictures = (0..16u8)
        .map(|g| {
            let (c, p) = gummi::ship_model::material(plan.0, g)?;
            picture(clt.get(usize::from(c))?.1, pxl.get(usize::from(p))?.1)
        })
        .collect();
    let parts = gummi::ship_model::parts(plan.0, &blocks).unwrap_or_default();
    let system = system_rate(library);
    let (drawn, mounts) = part_models(library, &parts, system);
    eprintln!(
        "Gummi ship body: {} corners, {} strip corners, {} triangles, {} of {} parts drawn",
        body.positions.len(),
        body.strip.len(),
        body.triangles().len(),
        drawn.len(),
        parts.len()
    );
    eprintln!(
        "Gummi ship parts (object, group): {:?}",
        parts
            .iter()
            .map(|p| (format!("{:#x}", p.object), p.group))
            .collect::<Vec<_>>()
    );
    let guns = parts
        .iter()
        .filter(|p| gummi::ship::gun_blocks(p.object).is_some())
        .map(|p| (p.object, [p.matrix[3][0], p.matrix[3][1], p.matrix[3][2]]))
        .collect();
    Some(ShipBody {
        body,
        pictures,
        guns,
        parts: drawn,
        holder: None,
        mounts,
    })
}

/// The ship's place in the scene: the rail frame's axes at the ship, turned
/// by its bank and roll about the frame's forward axis [I: FUN_140200650
/// turns the ship's axes by +0x5cc + +0x5c8 about its +0x468; that axis is
/// taken as the frame's forward; the draw matrix +0x240 is not traced].
fn place(f: &Flight) -> Option<Transform> {
    let frame = f.frame.as_ref()?;
    let m = &frame.matrix;
    let at = super::ship_place(f, frame);
    // The engine's axes (rows) in the scene, each with the sign the model's
    // own axis takes there (y and z negated).
    let axis = |k: usize, sign: f32| to_scene([m[k][0], m[k][1], m[k][2]]) * sign;
    let (x, y, z) = (axis(0, 1.), axis(1, -1.), axis(2, -1.));
    let turn = Quat::from_axis_angle(z.normalize_or_zero(), -(f.ship.bank + f.ship.roll));
    let basis = Mat3::from_cols(turn * x, turn * y, turn * z);
    Some(Transform::from_matrix(Mat4::from_mat3(basis)).with_translation(to_scene(at)))
}

/// The ship's matrix in the engine's space (the effects'), as [`place`]
/// puts the body in the scene: the rail frame's axes at the ship, turned
/// by bank and roll about the forward axis (the scene's turn read back
/// through `to_scene`, a half turn about x).
pub(super) fn engine_place(f: &Flight) -> Option<Mat4> {
    let frame = f.frame.as_ref()?;
    let m = &frame.matrix;
    let at = super::ship_place(f, frame);
    let axis = |k: usize| Vec3::new(m[k][0], m[k][1], m[k][2]);
    let turn = Mat3::from_axis_angle(axis(2).normalize_or_zero(), f.ship.bank + f.ship.roll);
    Some(Mat4::from_cols(
        (turn * axis(0)).extend(0.),
        (turn * axis(1)).extend(0.),
        (turn * axis(2)).extend(0.),
        Vec3::from(at).extend(1.),
    ))
}

/// Makes the body once (a part per material) and keeps it at the ship;
/// hidden once the ship is destroyed.
pub(super) fn draw(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<FogMaterial>>,
    mut images: ResMut<Assets<Image>>,
    flight: Res<Flight>,
    body: Option<ResMut<ShipBody>>,
    mut holders: Query<(&mut Transform, &mut Visibility)>,
) {
    let Some(mut body) = body else { return };
    let Some(place) = place(&flight) else { return };
    // FUN_1401fe240 hides the ship with its destruction; the revive's
    // FUN_140200150 shows it again.
    let shown = match flight.ship.state {
        gummi::ship::State::Dead => false,
        gummi::ship::State::Revive => flight.ship.revive_time >= gummi::ship::REVIVE_BACK,
        _ => true,
    };
    if let Some(holder) = body.holder {
        if let Ok((mut t, mut v)) = holders.get_mut(holder) {
            *t = place;
            *v = if shown {
                Visibility::Inherited
            } else {
                Visibility::Hidden
            };
        }
        return;
    }
    let holder = commands.spawn((place, Visibility::default())).id();
    let triangles = body.body.triangles();
    for group in 0..16u8 {
        let corners: Vec<usize> = triangles
            .iter()
            .filter(|(m, _)| *m == group)
            .flat_map(|(_, t)| *t)
            .collect();
        if corners.is_empty() {
            continue;
        }
        let strip = &body.body.strip;
        let positions = corners
            .iter()
            .map(|&c| {
                let p = body.body.positions[usize::from(strip[c].position)];
                [p[0], -p[1], -p[2]]
            })
            .collect();
        let uvs = corners
            .iter()
            .map(|&c| strip[c].uv.map(|v| f32::from(v) / 4096.))
            .collect();
        let order: Vec<u32> = (0..corners.len() as u32).collect();
        let mesh = visual::room::part_mesh(&order, positions, uvs, vec![[1.; 4]; corners.len()]);
        let texture = body.pictures[usize::from(group)].clone().map(|rgba| {
            visual::room::rgba_image(TEXTURE_SIZE.0, TEXTURE_SIZE.1, rgba, &mut images)
        });
        let material = materials.add_fogged(StandardMaterial {
            base_color: Color::WHITE,
            base_color_texture: texture,
            unlit: true,
            cull_mode: visual::actor_alpha::CULL,
            alpha_mode: visual::actor_alpha::REST,
            ..default()
        });
        commands.spawn((
            ChildOf(holder),
            Mesh3d(meshes.add(mesh)),
            MeshMaterial3d(material),
            Transform::default(),
        ));
    }
    // Each part wears its colour group's texture.
    let mut group_materials: std::collections::HashMap<(u8, bool), Handle<FogMaterial>> =
        std::collections::HashMap::new();
    for (transform, group, mirrored, model, guns) in &body.parts {
        let material = group_materials
            .entry((*group, *mirrored))
            .or_insert_with(|| {
                let texture = body
                    .pictures
                    .get(usize::from(*group))
                    .cloned()
                    .flatten()
                    .map(|rgba| {
                        visual::room::rgba_image(TEXTURE_SIZE.0, TEXTURE_SIZE.1, rgba, &mut images)
                    });
                materials.add_fogged(StandardMaterial {
                    base_color: Color::WHITE,
                    base_color_texture: texture,
                    unlit: true,
                    // A mirrored part's faces turn round (FUN_140229ea0's +0x248 bit 3).
                    cull_mode: if *mirrored {
                        None
                    } else {
                        visual::actor_alpha::CULL
                    },
                    alpha_mode: visual::actor_alpha::REST,
                    ..default()
                })
            })
            .clone();
        let part = commands
            .spawn((ChildOf(holder), *transform, Visibility::default()))
            .id();
        let turner = model.spin.as_ref().map(|(spin, pivot, _)| {
            commands
                .spawn((
                    ChildOf(part),
                    PartSpin {
                        pivot: *pivot,
                        spin: *spin,
                        guns: *guns,
                        turn: Quat::IDENTITY,
                        ticked: 0,
                    },
                    Transform::default(),
                    Visibility::default(),
                ))
                .id()
        });
        let turning = model.spin.iter().flat_map(|s| s.2.iter());
        for (k, (positions, uvs, colours)) in model.meshes.iter().chain(turning).enumerate() {
            let order: Vec<u32> = (0..positions.len() as u32).collect();
            let mesh =
                visual::room::part_mesh(&order, positions.clone(), uvs.clone(), colours.clone());
            let parent = match turner {
                Some(t) if k >= model.meshes.len() => t,
                _ => part,
            };
            commands.spawn((
                ChildOf(parent),
                Mesh3d(meshes.add(mesh)),
                MeshMaterial3d(material.clone()),
                Transform::default(),
            ));
        }
    }
    body.holder = Some(holder);
}

/// Turns the parts that turn (`spin`): the angle is the rate times the
/// flight's frames, about the bone's own axis (`pivot * turn * pivot^-1`
/// in the part's model space, the exe's `rot * bone`).
/// A gun moves three tenths of the way to its mode's turn each flight
/// frame (FUN_140217d40 with DAT_140623a28 on its matrix, [I] taken as a
/// turn's slerp).
pub(super) fn turn_parts(flight: Res<Flight>, mut parts: Query<(&mut PartSpin, &mut Transform)>) {
    for (mut part, mut t) in &mut parts {
        let turn = if part.spin.gun {
            let target = match (
                part.guns[usize::from(flight.field.mode & 3)],
                part.spin.bone,
            ) {
                (Some(i), _) => Some(gun_turn(&part.spin, i)),
                (None, Some(_)) => Some(Quat::IDENTITY),
                (None, None) => None,
            };
            let steps = flight.tick.saturating_sub(part.ticked).min(120);
            part.ticked = flight.tick;
            if let Some(target) = target {
                for _ in 0..steps {
                    part.turn = part.turn.slerp(target, 0.3);
                }
            }
            Mat4::from_quat(part.turn)
        } else {
            let angle = part.spin.rate * flight.tick as f32;
            match part.spin.axis {
                Axis::X => Mat4::from_rotation_x(angle),
                Axis::Y => Mat4::from_rotation_y(angle),
                Axis::Z => Mat4::from_rotation_z(angle),
            }
        };
        *t = Transform::from_matrix(part.pivot * turn * part.pivot.inverse());
    }
}

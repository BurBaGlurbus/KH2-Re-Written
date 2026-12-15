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
//! [Not built] The Teeny ships (FUN_140151cc0), the parts' colour group
//! (FUN_14052e420 hands each its group's texture, +0x270), their motions
//! and their own rules, the light on the body (its packets carry normals)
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
    parts: Vec<(Transform, u8, bool, std::sync::Arc<PartModel>)>,
    holder: Option<Entity>,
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
}

/// One mesh of a part: positions, UVs and vertex colours by corner.
type PartMesh = (Vec<[f32; 3]>, Vec<[f32; 2]>, Vec<[f32; 4]>);

/// `obj/<model>.mdlx`'s model (its type-4 entry) in its bind pose.
fn part_model(library: &mut Library, model: &str) -> Option<PartModel> {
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
    let mut meshes = Vec::new();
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
        meshes.push((positions, uvs, colours));
    }
    Some(PartModel { meshes })
}

/// The parts' models (`50gumientry.bin`'s model name, `obj/<model>.mdlx`),
/// each with where it sits on the ship and its colour group.
fn part_models(
    library: &mut Library,
    parts: &[gummi::ship_model::Part],
) -> Vec<(Transform, u8, bool, std::sync::Arc<PartModel>)> {
    let Some(objects) = library
        .read("50gumientry.bin")
        .ok()
        .and_then(|b| data::objentry::read(&b).ok())
    else {
        return Vec::new();
    };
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
                let model = part_model(library, &name);
                if model.is_none() {
                    eprintln!("Gummi ship part {:#x}: no model ({name})", part.object);
                }
                model.map(std::sync::Arc::new)
            })
            .clone();
        if let Some(model) = model {
            out.push((
                part_transform(&part.matrix),
                part.group,
                part.mirrored,
                model,
            ));
        }
    }
    out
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
    let drawn = part_models(library, &parts);
    eprintln!(
        "Gummi ship body: {} corners, {} strip corners, {} triangles, {} of {} parts drawn",
        body.positions.len(),
        body.strip.len(),
        body.triangles().len(),
        drawn.len(),
        parts.len()
    );
    Some(ShipBody {
        body,
        pictures,
        parts: drawn,
        holder: None,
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
    let shown = flight.ship.state != gummi::ship::State::Dead;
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
    for (transform, group, mirrored, model) in &body.parts {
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
        for (positions, uvs, colours) in &model.meshes {
            let order: Vec<u32> = (0..positions.len() as u32).collect();
            let mesh =
                visual::room::part_mesh(&order, positions.clone(), uvs.clone(), colours.clone());
            commands.spawn((
                ChildOf(part),
                Mesh3d(meshes.add(mesh)),
                MeshMaterial3d(material.clone()),
                Transform::default(),
            ));
        }
    }
    body.holder = Some(holder);
}

//! The Gummi Ship's body in the flight (FUN_1401fa590: FUN_14052c3e0 reads
//! the block shapes and textures, FUN_1402061d0 builds the ship's body with
//! FUN_140529ac0, `gummi::ship_model`, and its textures with
//! FUN_14052b4e0).
//!
//! [I] The flown ship is the Highwind blueprint's (item 0xd2): the game
//! builds the one the ship select left in its slot (FUN_140151c80, filled
//! by FUN_1402437f0), and the select is not built.
//! [Not built] The Teeny ships (FUN_140151cc0), the plan's other blocks
//! (guns and parts with their own models, FUN_1401e23d0), the light on the
//! body (its packets carry normals) and the shared 8-bit layer of the
//! textures (the last "pxl"/"clt" entries).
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
    holder: Option<Entity>,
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

pub(super) fn load(library: &mut Library) -> Option<ShipBody> {
    let blocks = library.read("gumimenu/gumiblockdata.bin").ok()?;
    let shapes = library.read("gumimenu/attachdata.bar").ok()?;
    let plans = library.read("gumimenu/us/planinfo.bar").ok()?;
    let textures = library.read("gumiblock/tex.bar").ok()?;
    let plans = gummi::blueprint::PlanInfo::read(&plans)?;
    let [Some(plan), ..] = plans.blueprint(FLOWN_BLUEPRINT)? else {
        return None;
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
    eprintln!(
        "Gummi ship body: {} corners, {} strip corners, {} triangles",
        body.positions.len(),
        body.strip.len(),
        body.triangles().len()
    );
    Some(ShipBody {
        body,
        pictures,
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
    body.holder = Some(holder);
}

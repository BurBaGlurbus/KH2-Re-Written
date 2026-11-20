//! The live 3D preview (docs/creator-kit.md, "The preview"): what the open
//! thing is made of, drawn with the game's own models and motions read from
//! the install (and a user's imported model), rendered off-screen and pasted
//! into the step page. A drag turns it, the wheel zooms, Play and the scrub
//! bar run the animation. The game's renderer draws it: the models go
//! through the room's own part spawner, posed on the CPU each frame as the
//! journal's models are. [rewrite design: the original has no such view]
use super::Kit;
use crate::test_room::{AddFogged, FogMaterial, spawn_model};
use bevy::camera::visibility::RenderLayers;
use bevy::core_pipeline::tonemapping::{DebandDither, Tonemapping};
use bevy::prelude::*;
use bevy::render::render_resource::TextureFormat;
use bevy::render::view::NoIndirectDrawing;
use data::model_inspection::InspectionModel;
use data::motion::SelectedMotion;
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, Sender, channel};
use visual::overlay::Ui2dFrame;

/// Free of the game's (3..8 camp, overlay, blur; 30 journal; 31 board).
const LAYER: usize = 12;
/// The off-screen picture, twice the preview's size in the design space.
pub const TARGET: [u32; 2] = [1000, 760];

/// What the preview is asked to show.
#[derive(Clone, Debug, PartialEq, Default)]
pub enum Want {
    #[default]
    Nothing,
    /// A model of the game (`obj/NAME.mdlx`), with a motion of a set (the
    /// set's path, the motion's number) and a weapon in its hand.
    Model {
        model: String,
        motion: Option<(String, u16)>,
        weapon: Option<String>,
        /// The weapon is the user's own model.
        imported_weapon: Option<Imported>,
    },
    /// A user's model file alone.
    Imported(Imported),
}

/// A user's model and how it is placed.
#[derive(Clone, Debug, PartialEq)]
pub struct Imported {
    pub file: PathBuf,
    pub scale: f32,
    /// Degrees about x, y, z, and an offset in game units.
    pub rotate: [f32; 3],
    pub offset: [f32; 3],
}

/// What the page shows of the preview.
#[derive(Default)]
pub struct View {
    pub want: Want,
    /// The pasted picture, once made.
    pub sheet: Option<usize>,
    pub status: String,
    pub playing: bool,
    /// The animation's tick and length (60 a second).
    pub tick: f32,
    pub ticks: f32,
    pub yaw: f32,
    pub pitch: f32,
    pub zoom: f32,
    /// The marked frames (an attack's hits), drawn on the scrub bar.
    pub marks: Vec<[f32; 2]>,
    /// The last mouse point of a drag on the picture.
    pub drag: Option<[f32; 2]>,
    /// When the subject is next looked at.
    pub check_at: f32,
    /// An asset picked in the Explorer, shown outside the step pages.
    pub picked: Option<Want>,
}

impl View {
    pub fn new() -> Self {
        Self {
            playing: true,
            yaw: 2.7,
            pitch: 0.15,
            zoom: 1.,
            ..Default::default()
        }
    }
}

struct Loaded {
    model: Option<InspectionModel>,
    motion: Option<(SelectedMotion, f32, f32)>,
    weapon: Option<(InspectionModel, usize)>,
    imported: Option<(creator::import::Imported, Imported)>,
    imported_weapon: Option<(creator::import::Imported, Imported)>,
}

struct Shown {
    root: Entity,
    weapon_root: Option<Entity>,
    loaded: Loaded,
    centre: Vec3,
    radius: f32,
}

#[derive(Component)]
pub struct PreviewCamera;
#[derive(Component)]
pub struct PreviewRoot;
#[derive(Component)]
pub struct PreviewWeapon;
/// A part of the posed model: its ordinal.
#[derive(Component)]
pub struct PreviewPart(usize);

/// What the loader answers: the subject and what was read for it.
type Answer = (Want, Result<Loaded, String>);

/// The loader thread's queue and the shown model.
#[derive(Resource, Default)]
pub struct Preview {
    jobs: Option<Sender<Want>>,
    done: Option<std::sync::Mutex<Receiver<Answer>>>,
    asked: Want,
    shown: Option<Shown>,
    camera: Option<Entity>,
}

/// A model file of the game, decoded with its own textures.
fn read_model(game: &creator::game::Game, path: &str) -> Result<InspectionModel, String> {
    let archive = game.read(path).map_err(|e| format!("{path}: {e}"))?;
    let table = data::bar::read_bar(&archive).map_err(|e| e.to_string())?;
    let slice = |kind: u16| {
        let e = table
            .entries
            .iter()
            .find(|e| e.entry_type == kind && e.size > 0)?;
        let at = e.offset as usize;
        Some((archive.get(at..at + e.size as usize)?, at))
    };
    let (payload, _) = slice(4).ok_or_else(|| format!("{path} has no model"))?;
    let bank = slice(7).map(|(b, at)| (b, at, 0));
    let mut model = data::model_inspection::model_from_payload(payload, bank, &[])
        .map_err(|e| format!("{path}: {e}"))?;
    model.merge_parts_by_texture();
    Ok(model)
}

/// Motion `id` of the set at `path`, with its first tick and its length.
fn read_motion(
    game: &creator::game::Game,
    path: &str,
    id: u16,
) -> Result<(SelectedMotion, f32, f32), String> {
    let set = game.read(path).map_err(|e| format!("{path}: {e}"))?;
    let table = data::bar::read_bar(&set).map_err(|e| e.to_string())?;
    let present = |slot: usize| {
        table
            .entries
            .get(slot)
            .is_some_and(|e| e.offset > 0 && e.size > 0)
    };
    let slot = data::motion::motion_set_index(present, id, true, true)
        .ok_or_else(|| format!("{path} has no motion {id}"))?;
    let e = &table.entries[slot];
    let anb = set
        .get(e.offset as usize..e.offset as usize + e.size as usize)
        .ok_or("the motion runs past its set")?;
    let selected = data::motion::read_anb(anb, slot).map_err(|e| e.to_string())?;
    let (start, end, fps, _) = selected.motion.frame_window().map_err(|e| e.to_string())?;
    let fps = if (1. ..=240.).contains(&fps) {
        fps
    } else {
        60.
    };
    let ticks = |frames: f32| frames * 60. / fps;
    Ok((selected, ticks(start), ticks((end - start).max(1.))))
}

/// The weapon joint of the player object named `model`: the SKLT entry's
/// primary bone of its character, as the room picks it, else objentry's.
fn weapon_joint(game: &creator::game::Game, model: &str) -> usize {
    let objects = game
        .read("00objentry.bin")
        .ok()
        .and_then(|b| data::objentry::read(&b).ok())
        .unwrap_or_default();
    let object = objects.iter().find(|o| o.model_name == model.as_bytes());
    let sklt = game.read("03system.bin").ok().and_then(|system| {
        let table = data::bar::read_bar(&system).ok()?;
        let e = table.entries.iter().find(|e| &e.name_bytes == b"sklt")?;
        let bytes = system.get(e.offset as usize..e.offset as usize + e.size as usize)?;
        let character = u32::from(object?.character);
        data::sklt::read(bytes)
            .ok()?
            .iter()
            .find(|s| s.character_id == character)
            .and_then(|s| usize::try_from(s.primary_bone).ok())
    });
    if let Some(bone) = sklt {
        return bone;
    }
    game.read("00objentry.bin")
        .ok()
        .and_then(|b| data::objentry::read(&b).ok())
        .and_then(|objects| {
            objects
                .iter()
                .find(|o| o.model_name == model.as_bytes())
                .map(|o| usize::from(o.weapon_joint))
        })
        .unwrap_or(0)
}

fn load(game: &creator::game::Game, want: &Want) -> Result<Loaded, String> {
    let blender = crate::creator_app::blender_path();
    let mut loaded = Loaded {
        model: None,
        motion: None,
        weapon: None,
        imported: None,
        imported_weapon: None,
    };
    match want {
        Want::Nothing => {}
        Want::Imported(i) => {
            let m = creator::import::read_file(&i.file, blender.as_deref())?;
            loaded.imported = Some((m, i.clone()));
        }
        Want::Model {
            model,
            motion,
            weapon,
            imported_weapon,
        } => {
            loaded.model = Some(read_model(game, &format!("obj/{model}.mdlx"))?);
            if let Some((set, id)) = motion {
                loaded.motion = Some(read_motion(game, set, *id)?);
            }
            let joint = weapon_joint(game, model);
            if let Some(i) = imported_weapon {
                let m = creator::import::read_file(&i.file, blender.as_deref())?;
                loaded.imported_weapon = Some((m, i.clone()));
                loaded.weapon = None;
                if let Some(w) = weapon {
                    // (The game's weapon stays loaded for its joint only.)
                    let _ = w;
                }
                loaded.weapon = loaded
                    .weapon
                    .take()
                    .or(Some((InspectionModel::empty(), joint)));
            } else if let Some(w) = weapon {
                loaded.weapon = Some((read_model(game, &format!("obj/{w}.mdlx"))?, joint));
            }
        }
    }
    Ok(loaded)
}

/// The loader: binds the install once, then reads what is asked, the
/// newest only.
fn worker(jobs: Receiver<Want>, out: Sender<Answer>) {
    let game = creator::game::Game::find();
    while let Ok(mut want) = jobs.recv() {
        while let Ok(newer) = jobs.try_recv() {
            want = newer;
        }
        let result = match &game {
            Ok(game) => load(game, &want),
            Err(why) => Err(why.clone()),
        };
        if out.send((want, result)).is_err() {
            return;
        }
    }
}

/// The positions of a game model's vertices at `tick` of its motion (its
/// bind pose without one), and the bone matrices.
fn pose(l: &Loaded, tick: f32) -> Option<(Vec<Vec3>, Vec<Mat4>)> {
    let model = l.model.as_ref()?;
    let (positions, matrices) = match &l.motion {
        Some((m, start, _)) => {
            let (pose, evaluated) = model
                .skinning
                .sample_evaluated(&m.motion, start + tick)
                .ok()?;
            let root = Vec3::new(
                evaluated.root_translation[0],
                0.,
                evaluated.root_translation[2],
            );
            (
                pose.position_bits
                    .iter()
                    .map(|p| Vec3::from_array(p.map(f32::from_bits)) - root)
                    .collect(),
                pose.matrix_bits
                    .iter()
                    .map(|m| {
                        let mut m = Mat4::from_cols_array(&m.map(f32::from_bits));
                        m.w_axis -= root.extend(0.);
                        m
                    })
                    .collect(),
            )
        }
        None => {
            let pose = model.poses.first()?;
            (
                pose.position_bits
                    .iter()
                    .map(|p| Vec3::from_array(p.map(f32::from_bits)))
                    .collect(),
                pose.matrix_bits
                    .iter()
                    .map(|m| Mat4::from_cols_array(&m.map(f32::from_bits)))
                    .collect(),
            )
        }
    };
    Some((positions, matrices))
}

/// A user's model as meshes under `parent`, placed by its settings.
fn spawn_imported(
    commands: &mut Commands,
    (m, place): &(creator::import::Imported, Imported),
    parent: Entity,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<FogMaterial>,
    images: &mut Assets<Image>,
) {
    let textures: Vec<Option<Handle<Image>>> = m
        .images
        .iter()
        .map(|bytes| {
            let picture = image::load_from_memory(bytes).ok()?.into_rgba8();
            let (w, h) = picture.dimensions();
            Some(visual::room::static_rgba_image(
                w,
                h,
                picture.into_raw(),
                images,
            ))
        })
        .collect();
    let holder = commands
        .spawn((
            imported_transform(place),
            Visibility::Inherited,
            ChildOf(parent),
            RenderLayers::layer(LAYER),
        ))
        .id();
    for part in &m.parts {
        let mut mesh = Mesh::new(
            bevy::mesh::PrimitiveTopology::TriangleList,
            bevy::asset::RenderAssetUsages::RENDER_WORLD,
        );
        mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, part.positions.clone());
        if part.normals.len() == part.positions.len() {
            mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, part.normals.clone());
        }
        if part.uvs.len() == part.positions.len() {
            mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, part.uvs.clone());
        }
        mesh.insert_indices(bevy::mesh::Indices::U32(part.indices.clone()));
        let c = part.colour;
        let material = materials.add_fogged(StandardMaterial {
            base_color: Color::srgba(c[0], c[1], c[2], c[3]),
            base_color_texture: part.image.and_then(|i| textures.get(i).cloned().flatten()),
            unlit: true,
            cull_mode: None,
            double_sided: true,
            ..default()
        });
        commands.spawn((
            Mesh3d(meshes.add(mesh)),
            MeshMaterial3d(material),
            Transform::default(),
            ChildOf(holder),
            RenderLayers::layer(LAYER),
        ));
    }
}

/// An imported model's placement: scale, then turns about x, y, z, then
/// the offset.
pub fn imported_transform(place: &Imported) -> Transform {
    let [x, y, z] = place.rotate.map(f32::to_radians);
    Transform {
        translation: Vec3::from_array(place.offset),
        rotation: Quat::from_euler(EulerRot::XYZ, x, y, z),
        scale: Vec3::splat(place.scale),
    }
}

/// One frame of the preview: the camera and its target once, the newest
/// load taken and shown, the pose and the camera's turn.
#[allow(clippy::too_many_arguments)]
pub fn system(
    mut k: ResMut<Kit>,
    mut p: ResMut<Preview>,
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<FogMaterial>>,
    mut images: ResMut<Assets<Image>>,
    mut frame: ResMut<Ui2dFrame>,
    mut cameras: Query<(&mut Camera, &mut Transform), With<PreviewCamera>>,
    parts: Query<(&PreviewPart, &Mesh3d)>,
    mut weapons: Query<&mut Transform, (With<PreviewWeapon>, Without<PreviewCamera>)>,
) {
    let k = &mut *k;
    if p.jobs.is_none() {
        let (jobs, inbox) = channel();
        let (answers, done) = channel();
        let _ = std::thread::Builder::new()
            .name("kh2 mod studio preview".into())
            .spawn(move || worker(inbox, answers));
        p.jobs = Some(jobs);
        p.done = Some(std::sync::Mutex::new(done));
    }
    if p.camera.is_none() {
        let target = images.add(visual::room::render_target(
            TARGET[0],
            TARGET[1],
            TextureFormat::Rgba8UnormSrgb,
        ));
        let camera = commands
            .spawn((
                Camera3d::default(),
                bevy::light::cluster::ClusterConfig::None,
                Camera {
                    order: -3,
                    is_active: false,
                    clear_color: ClearColorConfig::Custom(Color::srgb_u8(0x1b, 0x1b, 0x1d)),
                    ..default()
                },
                bevy::camera::RenderTarget::Image(target.clone().into()),
                Projection::Perspective(PerspectiveProjection {
                    fov: 30f32.to_radians(),
                    near: 1.,
                    far: 100_000.,
                    ..default()
                }),
                Transform::from_xyz(0., 100., 400.).looking_at(Vec3::new(0., 80., 0.), Vec3::Y),
                Msaa::Off,
                Tonemapping::None,
                DebandDither::Disabled,
                NoIndirectDrawing,
                RenderLayers::layer(LAYER),
                PreviewCamera,
            ))
            .id();
        p.camera = Some(camera);
        k.preview.sheet = Some(frame.add_image(target, TARGET, true));
    }
    // A new subject: asked of the loader.
    if k.preview.want != p.asked {
        p.asked = k.preview.want.clone();
        if let Some(shown) = p.shown.take() {
            commands.entity(shown.root).despawn();
        }
        k.preview.tick = 0.;
        k.preview.ticks = 0.;
        k.preview.status = match p.asked {
            Want::Nothing => String::new(),
            _ => "Reading the model...".into(),
        };
        if p.asked != Want::Nothing
            && let Some(jobs) = &p.jobs
        {
            let _ = jobs.send(p.asked.clone());
        }
    }
    // The loader's answer to the newest question.
    let answer = p
        .done
        .as_ref()
        .and_then(|d| d.lock().ok().and_then(|r| r.try_iter().last()));
    if let Some((want, result)) = answer
        && want == p.asked
    {
        match result {
            Ok(loaded) => {
                k.preview.status.clear();
                k.preview.ticks = loaded.motion.as_ref().map_or(0., |m| m.2);
                let shown = show(
                    loaded,
                    &mut commands,
                    &mut meshes,
                    &mut materials,
                    &mut images,
                );
                p.shown = Some(shown);
            }
            Err(why) => k.preview.status = format!("Cannot show it: {why}"),
        }
    }
    let active = p.shown.is_some() && k.place == super::Place::Studio;
    if let Some(camera) = p.camera
        && let Ok((mut cam, mut t)) = cameras.get_mut(camera)
    {
        if cam.is_active != active {
            cam.is_active = active;
        }
        if let Some(s) = &p.shown {
            let v = &k.preview;
            let distance = s.radius * 4.6 / v.zoom.max(0.1);
            let eye = s.centre
                + distance
                    * Vec3::new(
                        v.yaw.sin() * v.pitch.cos(),
                        v.pitch.sin(),
                        v.yaw.cos() * v.pitch.cos(),
                    );
            *t = Transform::from_translation(eye).looking_at(s.centre, Vec3::Y);
        }
    }
    let Some(shown) = p.shown.as_ref() else {
        return;
    };
    // The clock.
    if k.preview.playing && k.preview.ticks > 0. {
        k.preview.tick = (k.preview.tick + k.dt * 60.) % k.preview.ticks;
    }
    if let Some((positions, matrices)) = pose(&shown.loaded, k.preview.tick) {
        if let Some(model) = &shown.loaded.model {
            for (part, mesh) in &parts {
                if let Some(p) = model.parts.get(part.0) {
                    visual::room::set_positions(
                        &mut meshes,
                        &mesh.0,
                        p.indices.iter().map(|&i| {
                            positions
                                .get(i as usize)
                                .copied()
                                .unwrap_or_default()
                                .to_array()
                        }),
                    );
                }
            }
        }
        if let (Some(root), Some((_, joint))) = (shown.weapon_root, &shown.loaded.weapon)
            && let (Some(hand), Ok(mut t)) = (matrices.get(*joint), weapons.get_mut(root))
        {
            *t = Transform::from_matrix(*hand);
        }
    }
}

fn show(
    loaded: Loaded,
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<FogMaterial>,
    images: &mut Assets<Image>,
) -> Shown {
    let layer = RenderLayers::layer(LAYER);
    let root = commands
        .spawn((
            Transform::default(),
            Visibility::Visible,
            layer.clone(),
            PreviewRoot,
        ))
        .id();
    let mut centre = Vec3::ZERO;
    let mut radius = 100.;
    let mut weapon_root = None;
    if let Some(model) = &loaded.model {
        let positions = pose(&loaded, 0.).map(|p| p.0).unwrap_or_default();
        for (ordinal, entity) in
            spawn_model(commands, model, &positions, root, meshes, materials, images)
        {
            if let Some(entity) = entity {
                commands
                    .entity(entity)
                    .insert((PreviewPart(ordinal), layer.clone()));
            }
        }
        (centre, radius) = sphere(&positions);
        if let Some((weapon, _)) = &loaded.weapon {
            let hand = commands
                .spawn((
                    Transform::default(),
                    Visibility::Inherited,
                    ChildOf(root),
                    layer.clone(),
                    PreviewWeapon,
                ))
                .id();
            weapon_root = Some(hand);
            if let Some(user) = &loaded.imported_weapon {
                spawn_imported(commands, user, hand, meshes, materials, images);
            } else if let Some(pose) = weapon.poses.first() {
                let positions: Vec<Vec3> = pose
                    .position_bits
                    .iter()
                    .map(|p| Vec3::from_array(p.map(f32::from_bits)))
                    .collect();
                for (_, entity) in spawn_model(
                    commands, weapon, &positions, hand, meshes, materials, images,
                ) {
                    if let Some(entity) = entity {
                        commands.entity(entity).insert(layer.clone());
                    }
                }
            }
        }
    } else if let Some(user) = &loaded.imported {
        spawn_imported(commands, user, root, meshes, materials, images);
        let t = imported_transform(&user.1);
        let (lo, hi) = user.0.bounds();
        let corners = [Vec3::from_array(lo), Vec3::from_array(hi)];
        let points: Vec<Vec3> = corners.iter().map(|c| t.transform_point(*c)).collect();
        (centre, radius) = sphere(&points);
    }
    Shown {
        root,
        weapon_root,
        loaded,
        centre,
        radius: radius.max(10.),
    }
}

/// The middle of `points` and the distance to the farthest.
fn sphere(points: &[Vec3]) -> (Vec3, f32) {
    if points.is_empty() {
        return (Vec3::ZERO, 100.);
    }
    let (lo, hi) = points.iter().fold(
        (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)),
        |(lo, hi), p| (lo.min(*p), hi.max(*p)),
    );
    let centre = (lo + hi) / 2.;
    (centre, (hi - lo).length() / 2.)
}

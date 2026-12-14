//! [Rewrite debug] The Enemies window's model preview: the enemy under the
//! cursor (or the mouse) is read from the install off the main thread, as a
//! spawn reads it (`enemy_prepare::kind`), and drawn alone by a camera of
//! its own into a picture, playing its idle motion and turning slowly (a
//! drag over the picture turns it by hand). The picture is laid over the
//! HUD in the window's pane (`compose`). A few read enemies are kept while
//! the window is open; everything goes a moment after it closes.
use super::super::enemy_catalog::{Entry, Kind};
use super::super::enemy_gallery::{self, EnemyGallery, Timeline};
use super::super::{enemy_prepare, spawn_model};
use bevy::camera::visibility::RenderLayers;
use bevy::core_pipeline::tonemapping::{DebandDither, Tonemapping};
use bevy::ecs::system::SystemParam;
use bevy::prelude::*;
use bevy::render::render_resource::TextureFormat;
use bevy::render::view::NoIndirectDrawing;
use data::{motion::SelectedMotion, probe_source::ProbeSource};
use std::{sync::Arc, thread::JoinHandle};
use visual::area_fog::FogMaterial;
use visual::overlay::Ui2dFrame;

/// Free of the camp's (3..6), the overlay's (7), the blur's (8..), the
/// held event's (27), the touch controls' (29), the journal's (30) and the
/// skateboard's (31).
const LAYER: usize = 28;
/// The picture's size in pixels (square).
const TARGET: u32 = 512;
/// Read enemies kept while the window is open.
const KEPT: usize = 6;
/// How long the cursor rests on an enemy before it is read (scrolling
/// past reads nothing).
const SETTLE: f32 = 0.12;
/// How long the preview stays after its window closes or leaves the page.
const FREE_AFTER: f32 = 2.;
/// The slow turn (radians a second), a drag's turn (radians a layout
/// unit) and the wait after a drag before the slow turn goes on.
const TURN: f32 = 0.6;
const DRAG_TURN: f32 = 0.03;
const RESUME: f32 = 2.5;
/// The picture's vertical field of view.
const FOV: f32 = 0.5;
/// Poses a second (the idle motion is sampled no faster).
const POSE_RATE: f32 = 30.;

/// An enemy read for the preview.
pub struct Loaded {
    kind: Arc<Kind>,
    /// Its idle motion and range (none: it stands in its first pose).
    motion: Option<(Arc<SelectedMotion>, Timeline)>,
    /// The vertices it first stands with, the middle of their box and the
    /// radius round it.
    first: Vec<Vec3>,
    centre: Vec3,
    radius: f32,
}

/// The enemy on show.
struct Shown {
    entry: usize,
    loaded: Arc<Loaded>,
    root: Entity,
    frame: f32,
    since_pose: f32,
}

type Reading = JoinHandle<Result<Loaded, String>>;

#[derive(Default)]
pub struct Preview {
    target: Option<Handle<Image>>,
    camera: Option<Entity>,
    shown: Option<Shown>,
    kept: Vec<(usize, Arc<Loaded>)>,
    reading: Option<(usize, Reading)>,
    failed: Vec<(usize, String)>,
    /// The enemy asked for and how long it has been asked.
    want: Option<usize>,
    want_for: f32,
    hidden_for: f32,
    yaw: f32,
    /// A drag over the picture: the mouse's last x.
    drag: Option<f32>,
    since_drag: f32,
    /// Where the picture is laid this frame (none: not shown).
    place: Option<[f32; 4]>,
    /// The camera has been seen in the world (a camera that later goes,
    /// with a room's clean-up, is made again).
    camera_seen: bool,
}

/// The preview's model root (it turns), its parts and its camera.
#[derive(Component)]
pub struct PreviewPivot;
#[derive(Component)]
pub struct PreviewPart(usize);
#[derive(Component)]
pub struct PreviewCamera;

#[derive(SystemParam)]
pub struct Params<'w, 's> {
    commands: Commands<'w, 's>,
    meshes: ResMut<'w, Assets<Mesh>>,
    materials: ResMut<'w, Assets<FogMaterial>>,
    images: ResMut<'w, Assets<Image>>,
    cameras: Query<
        'w,
        's,
        (
            &'static mut Camera,
            &'static mut Transform,
            &'static mut Projection,
        ),
        With<PreviewCamera>,
    >,
    pivots: Query<'w, 's, &'static mut Transform, (With<PreviewPivot>, Without<PreviewCamera>)>,
    parts: Query<'w, 's, (&'static PreviewPart, &'static Mesh3d)>,
}

impl Preview {
    /// The line under the enemy's name.
    pub fn note(&self, entry: Option<usize>, e: Option<&Entry>) -> String {
        let (Some(entry), Some(e)) = (entry, e) else {
            return "Move the cursor onto an enemy to see it".into();
        };
        if !e.model_available {
            return "No model for it in the install".into();
        }
        if self.failed.iter().any(|(i, _)| *i == entry) {
            return "Its model could not be shown".into();
        }
        match &self.shown {
            Some(s) if s.entry == entry && s.loaded.motion.is_none() => {
                "No idle motion: its first pose. Drag to turn".into()
            }
            Some(s) if s.entry == entry => "Drag to turn it".into(),
            _ => "Loading...".into(),
        }
    }

    /// Lays the picture over the HUD where the window's pane is.
    pub fn compose(&self, frame: &mut Ui2dFrame) {
        let (Some([l, t, r, b]), Some(target)) = (self.place, self.target.as_ref()) else {
            return;
        };
        let slot = match frame.sheets.iter().position(|s| s.image == *target) {
            Some(slot) => slot,
            None => frame.add_image(target.clone(), [TARGET; 2], true),
        };
        frame.push_fitted(
            slot,
            vec![data::sprite_sequence::Quad {
                corners: [[l, t], [r, t], [l, b], [r, b]],
                uv: [0, 0, TARGET as i32, TARGET as i32],
                colors: [[1.; 4]; 4],
                blend: 0,
            }],
        );
    }

    /// Drops the model, the camera and every read enemy (the picture's
    /// image is kept: the 2D layer holds it).
    fn free(&mut self, commands: &mut Commands) {
        if let Some(s) = self.shown.take() {
            commands.entity(s.root).try_despawn();
        }
        if let Some(c) = self.camera.take() {
            commands.entity(c).try_despawn();
        }
        self.camera_seen = false;
        self.kept.clear();
        self.failed.clear();
        self.want = None;
        self.drag = None;
        // A read still running finishes on its own; its result is dropped.
        self.reading = None;
    }
}

/// One frame: `place` is the enemy the window asks for and its picture's
/// place (none: no Enemies page shows); `pointer` is the mouse in layout
/// units.
pub fn update(
    preview: &mut Preview,
    place: Option<(usize, [f32; 4])>,
    gallery: &EnemyGallery,
    p: &mut Params,
    mouse: &ButtonInput<MouseButton>,
    pointer: Option<Vec2>,
    dt: f32,
) {
    let Some((entry, rect)) = place else {
        preview.place = None;
        preview.drag = None;
        if let Some(c) = preview.camera
            && let Ok((mut camera, ..)) = p.cameras.get_mut(c)
        {
            camera.is_active = false;
        }
        if preview.camera.is_some() || preview.shown.is_some() || !preview.kept.is_empty() {
            preview.hidden_for += dt;
            if preview.hidden_for >= FREE_AFTER {
                preview.free(&mut p.commands);
            }
        }
        return;
    };
    preview.hidden_for = 0.;
    if preview.want == Some(entry) {
        preview.want_for += dt;
    } else {
        preview.want = Some(entry);
        preview.want_for = 0.;
    }
    // A read that finished.
    if preview
        .reading
        .as_ref()
        .is_some_and(|(_, r)| r.is_finished())
        && let Some((done, reading)) = preview.reading.take()
    {
        match reading.join() {
            Ok(Ok(loaded)) => {
                preview.kept.push((done, Arc::new(loaded)));
                if preview.kept.len() > KEPT {
                    preview.kept.remove(0);
                }
            }
            Ok(Err(e)) => {
                let model = gallery
                    .catalog
                    .entries
                    .get(done)
                    .map(|e| e.model_name.as_str());
                eprintln!("Enemy preview: {} not shown: {e}", model.unwrap_or("?"));
                preview.failed.push((done, e));
            }
            Err(_) => preview.failed.push((done, "the read panicked".into())),
        }
    }
    let target = preview
        .target
        .get_or_insert_with(|| {
            p.images.add(visual::room::render_target(
                TARGET,
                TARGET,
                TextureFormat::Rgba8UnormSrgb,
            ))
        })
        .clone();
    if let Some(c) = preview.camera {
        let there = p.cameras.contains(c);
        if preview.camera_seen && !there {
            preview.camera = None;
            preview.camera_seen = false;
        } else {
            preview.camera_seen |= there;
        }
    }
    let camera = *preview.camera.get_or_insert_with(|| {
        p.commands
            .spawn((
                Camera3d::default(),
                bevy::light::cluster::ClusterConfig::None,
                Camera {
                    order: -3,
                    is_active: false,
                    clear_color: ClearColorConfig::Custom(Color::NONE),
                    ..default()
                },
                bevy::camera::RenderTarget::Image(target.into()),
                Projection::Perspective(PerspectiveProjection {
                    fov: FOV,
                    aspect_ratio: 1.,
                    near: 1.,
                    far: 100_000.,
                    ..default()
                }),
                Transform::from_xyz(0., 0., 500.).looking_at(Vec3::ZERO, Vec3::Y),
                Msaa::Off,
                Tonemapping::None,
                DebandDither::Disabled,
                NoIndirectDrawing,
                RenderLayers::layer(LAYER),
                PreviewCamera,
            ))
            .id()
    });
    // The enemy asked for: on show, kept, or read once the cursor rests.
    if preview.shown.as_ref().is_none_or(|s| s.entry != entry) {
        let kept = preview
            .kept
            .iter()
            .find(|(i, _)| *i == entry)
            .map(|(_, l)| l.clone());
        if let Some(loaded) = kept {
            show(preview, entry, loaded, p);
        } else {
            if let Some(s) = preview.shown.take() {
                p.commands.entity(s.root).try_despawn();
            }
            let e = gallery.catalog.entries.get(entry);
            if preview.reading.is_none()
                && preview.want_for >= SETTLE
                && !preview.failed.iter().any(|(i, _)| *i == entry)
                && let Some(e) = e.filter(|e| e.model_available)
            {
                let source = gallery.source.clone();
                let e = e.clone();
                preview.reading = Some((entry, std::thread::spawn(move || read(&source, &e))));
            }
        }
    }
    let shown = preview.shown.as_ref().filter(|s| s.entry == entry);
    let ready = shown.is_some();
    if let Ok((mut c, mut t, mut projection)) = p.cameras.get_mut(camera) {
        c.is_active = ready;
        // The whole model in view from the front, a little above.
        if let Some(s) = shown {
            let r = s.loaded.radius.max(1.);
            let distance = r / (FOV / 2.).sin() * 1.05;
            let at = Transform::from_xyz(0., r * 0.2, distance).looking_at(Vec3::ZERO, Vec3::Y);
            t.set_if_neq(at);
            if let Projection::Perspective(pp) = projection.as_mut() {
                pp.near = (distance - r * 1.5).max(1.);
                pp.far = distance + r * 2.;
            }
        }
    }
    if !ready {
        preview.place = None;
        return;
    }
    preview.place = Some(rect);
    // Turning: a drag over the picture, else slowly on its own.
    let over =
        pointer.is_some_and(|q| q.x >= rect[0] && q.x < rect[2] && q.y >= rect[1] && q.y < rect[3]);
    if mouse.just_pressed(MouseButton::Left) && over {
        preview.drag = pointer.map(|q| q.x);
    }
    match (preview.drag, pointer) {
        (Some(x0), Some(q)) if mouse.pressed(MouseButton::Left) => {
            preview.yaw += (q.x - x0) * DRAG_TURN;
            preview.drag = Some(q.x);
            preview.since_drag = 0.;
        }
        _ => {
            preview.drag = None;
            preview.since_drag += dt;
            if preview.since_drag >= RESUME {
                preview.yaw += TURN * dt;
            }
        }
    }
    preview.yaw %= std::f32::consts::TAU;
    let Some(shown) = preview.shown.as_mut() else {
        return;
    };
    if let Ok(mut t) = p.pivots.get_mut(shown.root) {
        t.rotation = Quat::from_rotation_y(preview.yaw);
    }
    // The idle motion plays on; its pose is taken at most `POSE_RATE` times
    // a second.
    let Some((motion, timeline)) = shown.loaded.motion.as_ref() else {
        return;
    };
    shown.frame = timeline.advance(shown.frame, dt * 60., 1., true);
    shown.since_pose += dt;
    if shown.since_pose < 1. / POSE_RATE {
        return;
    }
    shown.since_pose = 0.;
    let kind = &shown.loaded.kind;
    let Ok(sampled) = enemy_gallery::sample(kind, motion, shown.frame, false, false, true) else {
        return;
    };
    for (part, mesh) in &p.parts {
        if let Some(mut mesh) = p.meshes.get_mut(mesh.0.id())
            && let Some(m) = kind.model.parts.get(part.0)
        {
            let positions = m
                .indices
                .iter()
                .filter_map(|&i| sampled.points.get(i as usize))
                .map(|v| v.to_array());
            visual::room::update_positions(&mut mesh, positions);
        }
    }
}

/// Puts `loaded` on show: its parts under a turning root, the camera
/// framed on it.
fn show(preview: &mut Preview, entry: usize, loaded: Arc<Loaded>, p: &mut Params) {
    if let Some(s) = preview.shown.take() {
        p.commands.entity(s.root).try_despawn();
    }
    let layer = RenderLayers::layer(LAYER);
    let root = p
        .commands
        .spawn((
            Transform::from_rotation(Quat::from_rotation_y(preview.yaw)),
            Visibility::Visible,
            layer.clone(),
            PreviewPivot,
        ))
        .id();
    let model = p
        .commands
        .spawn((
            Transform::from_translation(-loaded.centre),
            Visibility::Inherited,
            layer.clone(),
            ChildOf(root),
        ))
        .id();
    for (ordinal, part) in spawn_model(
        &mut p.commands,
        &loaded.kind.model,
        &loaded.first,
        model,
        &mut p.meshes,
        &mut p.materials,
        &mut p.images,
    ) {
        if let Some(part) = part {
            p.commands
                .entity(part)
                .insert((PreviewPart(ordinal), layer.clone()));
        }
    }
    preview.shown = Some(Shown {
        entry,
        frame: loaded.motion.as_ref().map_or(0., |(_, t)| t.start),
        loaded,
        root,
        since_pose: 0.,
    });
}

/// Reads an enemy as a spawn does, with its idle motion (the action named
/// `idle`, else the set's first motion `A000`) and the box of its first
/// pose.
fn read(source: &ProbeSource, entry: &Entry) -> Result<Loaded, String> {
    let kind = enemy_prepare::kind(source, entry)?;
    // The script's idle action, else the set's `A000`, else the set's
    // motions in slot order (slot 0 is the idle in the game's sets): the
    // first that decodes and poses.
    let named = kind.unique_action_motion(b"idle").into_iter().chain(
        kind.motions
            .iter()
            .position(|m| m.status.is_none() && m.name.starts_with("A000")),
    );
    let mut by_slot: Vec<usize> = (0..kind.motions.len())
        .filter(|&c| kind.motions[c].status.is_none())
        .collect();
    by_slot.sort_by_key(|&c| kind.motions[c].slot);
    let mut why = String::from("no motions");
    let posed = named.chain(by_slot).take(8).find_map(|c| {
        let tried = || -> Result<_, String> {
            let m = kind.load_motion(c).map_err(|e| e.to_string())?;
            let t = Timeline::read(&m)?;
            let s = enemy_gallery::sample(&kind, &m, t.start, false, false, true)?;
            Ok(((m, t), s.points))
        };
        tried()
            .map_err(|e| why = format!("{}: {e}", kind.motions[c].name))
            .ok()
    });
    if posed.is_none() {
        eprintln!("Enemy preview: {} holds its bind pose ({why})", entry.name);
    }
    let (motion, first) = match posed {
        Some((motion, points)) => (Some(motion), points),
        None => (
            None,
            kind.model
                .poses
                .first()
                .ok_or("model bind pose absent")?
                .position_bits
                .iter()
                .map(|p| Vec3::from_array(p.map(f32::from_bits)))
                .collect(),
        ),
    };
    let used = kind
        .model
        .parts
        .iter()
        .flat_map(|p| p.indices.iter())
        .filter_map(|&i| first.get(i as usize))
        .filter(|v| v.is_finite());
    let (lo, hi) = used.fold(
        (Vec3::splat(f32::INFINITY), Vec3::splat(f32::NEG_INFINITY)),
        |(lo, hi), v| (lo.min(*v), hi.max(*v)),
    );
    if !lo.is_finite() || !hi.is_finite() {
        return Err("the model has no vertices to show".into());
    }
    if kind
        .model
        .parts
        .iter()
        .any(|part| part.indices.iter().any(|&i| i as usize >= first.len()))
    {
        return Err("model part references absent pose vertex".into());
    }
    Ok(Loaded {
        kind,
        motion,
        first,
        centre: (lo + hi) / 2.,
        radius: ((hi - lo) / 2.).length(),
    })
}

//! [Rewrite debug] The debug menu's model preview: the model of the row
//! under the mouse (or the cursor) on any page that views, spawns, wears or
//! holds a model (`Subject`) is read from the install off the main thread,
//! as a spawn reads it (`enemy_prepare::kind`), and drawn alone by a camera
//! of its own into a picture, playing its idle motion and turning slowly (a
//! drag over the picture turns it by hand). The picture is laid over the
//! HUD in the panel that slides out of the window's side (`compose`). A few
//! read models are kept while a panel shows; everything goes a moment after
//! the last one slides away.
use super::super::enemy_catalog::{self, Entry, Kind};
use super::super::enemy_gallery::{self, EnemyGallery, Timeline};
use super::super::room_load::bar_entry;
use super::super::{enemy_prepare, spawn_model};
use bevy::camera::visibility::RenderLayers;
use bevy::core_pipeline::tonemapping::{DebandDither, Tonemapping};
use bevy::ecs::system::SystemParam;
use bevy::prelude::*;
use bevy::render::render_resource::TextureFormat;
use bevy::render::view::NoIndirectDrawing;
use data::{motion::SelectedMotion, probe_source::ProbeSource};
use std::sync::{Arc, OnceLock};
use std::thread::JoinHandle;
use visual::area_fog::FogMaterial;
use visual::overlay::Ui2dFrame;

/// Free of the camp's (3..6), the overlay's (7), the blur's (8..), the
/// held event's (27), the touch controls' (29), the journal's (30) and the
/// skateboard's (31).
const LAYER: usize = 28;
/// The picture's size in pixels (square).
const TARGET: u32 = 512;
/// Read models kept while a panel shows.
const KEPT: usize = 6;
/// How long the cursor rests on a model's row before it is read
/// (scrolling past reads nothing).
const SETTLE: f32 = 0.12;
/// How long the preview stays after its panel slides away.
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

/// The model a row shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Subject {
    /// The enemy list's entry (`EnemyGallery::catalog`).
    Catalog(usize),
    /// An objentry record, by its index (`objects::records`).
    Record(u16),
    /// An objentry record, by its object id.
    Object(u32),
    /// A model by name: its objentry record's if it has one, else the bare
    /// model (unused models, Keyblades).
    Model(&'static str),
}

/// Where a panel wants the picture this frame.
#[derive(Clone, Debug)]
pub struct Place {
    pub subject: Subject,
    /// The enemy list's entry, for a `Subject::Catalog`.
    pub entry: Option<Entry>,
    pub picture: [f32; 4],
    /// The x range the picture may show in (its panel slides out from
    /// behind its window).
    pub clip: [f32; 2],
    pub alpha: f32,
}

/// A model read for the preview.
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

/// The model on show.
struct Shown {
    subject: Subject,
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
    kept: Vec<(Subject, Arc<Loaded>)>,
    reading: Option<(Subject, Reading)>,
    failed: Vec<(Subject, String)>,
    /// The model asked for and how long it has been asked.
    want: Option<Subject>,
    want_for: f32,
    hidden_for: f32,
    yaw: f32,
    /// A drag over the picture: the mouse's last x.
    drag: Option<f32>,
    since_drag: f32,
    /// Where the picture is laid this frame, its clip and alpha (none: not
    /// shown).
    place: Option<([f32; 4], [f32; 2], f32)>,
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
    /// The line under the model's name (`available`: the install has its
    /// model, as far as the list knows).
    pub fn note(&self, subject: Subject, available: bool) -> String {
        if !available {
            return "No model for it in the install".into();
        }
        if self.failed.iter().any(|(i, _)| *i == subject) {
            return "Its model could not be shown".into();
        }
        match &self.shown {
            Some(s) if s.subject == subject && s.loaded.motion.is_none() => {
                "No motion: its first pose. Drag to turn".into()
            }
            Some(s) if s.subject == subject => "Drag to turn it".into(),
            _ => "Loading...".into(),
        }
    }

    /// Lays the picture over the HUD in its panel, cut to the part out of
    /// its window.
    pub fn compose(&self, frame: &mut Ui2dFrame) {
        let (Some(([l, t, r, b], clip, alpha)), Some(target)) = (self.place, self.target.as_ref())
        else {
            return;
        };
        let (l2, r2) = (l.max(clip[0]), r.min(clip[1]));
        if r2 - l2 < 1. || alpha <= 0.01 {
            return;
        }
        let u = |x: f32| ((x - l) / (r - l) * TARGET as f32).round() as i32;
        let slot = match frame.sheets.iter().position(|s| s.image == *target) {
            Some(slot) => slot,
            None => frame.add_image(target.clone(), [TARGET; 2], true),
        };
        frame.push_fitted(
            slot,
            vec![data::sprite_sequence::Quad {
                corners: [[l2, t], [r2, t], [l2, b], [r2, b]],
                uv: [u(l2), 0, u(r2), TARGET as i32],
                colors: [[1., 1., 1., alpha]; 4],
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

/// One frame: `place` is the model a panel asks for and its picture's
/// place (none: no panel shows); `pointer` is the mouse in layout units.
pub fn update(
    preview: &mut Preview,
    place: Option<Place>,
    gallery: &EnemyGallery,
    p: &mut Params,
    mouse: &ButtonInput<MouseButton>,
    pointer: Option<Vec2>,
    dt: f32,
) {
    let Some(Place {
        subject,
        entry,
        picture: rect,
        clip,
        alpha,
    }) = place
    else {
        preview.place = None;
        preview.drag = None;
        // The camera goes at once: it stands only while a panel shows.
        if let Some(c) = preview.camera.take() {
            p.commands.entity(c).try_despawn();
            preview.camera_seen = false;
        }
        if preview.shown.is_some() || !preview.kept.is_empty() {
            preview.hidden_for += dt;
            if preview.hidden_for >= FREE_AFTER {
                preview.free(&mut p.commands);
            }
        }
        return;
    };
    preview.hidden_for = 0.;
    if preview.want == Some(subject) {
        preview.want_for += dt;
    } else {
        preview.want = Some(subject);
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
                eprintln!("Model preview: {done:?} not shown: {e}");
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
    // The model asked for: on show, kept, or read once the cursor rests.
    if preview.shown.as_ref().is_none_or(|s| s.subject != subject) {
        let kept = preview
            .kept
            .iter()
            .find(|(i, _)| *i == subject)
            .map(|(_, l)| l.clone());
        if let Some(loaded) = kept {
            show(preview, subject, loaded, p);
        } else {
            if let Some(s) = preview.shown.take() {
                p.commands.entity(s.root).try_despawn();
            }
            if preview.reading.is_none()
                && preview.want_for >= SETTLE
                && !preview.failed.iter().any(|(i, _)| *i == subject)
                && entry.as_ref().is_none_or(|e| e.model_available)
            {
                let source = gallery.source.clone();
                preview.reading = Some((
                    subject,
                    std::thread::spawn(move || {
                        let entry = entry_of(&source, subject, entry)?;
                        read(&source, &entry)
                    }),
                ));
            }
        }
    }
    let shown = preview.shown.as_ref().filter(|s| s.subject == subject);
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
    preview.place = Some((rect, clip, alpha));
    // Turning: a drag over the picture, else slowly on its own.
    let over = pointer.is_some_and(|q| {
        q.x >= rect[0].max(clip[0]) && q.x < rect[2].min(clip[1]) && q.y >= rect[1] && q.y < rect[3]
    });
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
fn show(preview: &mut Preview, subject: Subject, loaded: Arc<Loaded>, p: &mut Params) {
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
        subject,
        frame: loaded.motion.as_ref().map_or(0., |(_, t)| t.start),
        loaded,
        root,
        since_pose: 0.,
    });
}

/// The model of Keyblade item `item` (base Sora's WENT set, as the field
/// reads it, `keyblade_model::Keyblades`), read once.
pub fn keyblade_model(source: &ProbeSource, item: u16) -> Option<&'static str> {
    static KEYBLADES: OnceLock<Option<crate::keyblade_model::Keyblades>> = OnceLock::new();
    KEYBLADES
        .get_or_init(|| {
            let system = data::path_lookup::Library::open(source)
                .ok()?
                .read("03system.bin")
                .ok()?;
            let went = bar_entry(&system, b"went").ok()?;
            let items = bar_entry(&system, b"item").ok()?;
            let objects = super::objects::records(source);
            crate::keyblade_model::Keyblades::read(went, items, objects, "P_EX100").ok()
        })
        .as_ref()?
        .model(item)
}

/// The list entry of `subject` (the enemy list's own is `given`): its
/// objentry record's, else a bare model's.
fn entry_of(source: &ProbeSource, subject: Subject, given: Option<Entry>) -> Result<Entry, String> {
    if let Some(e) = given {
        return Ok(e);
    }
    let records = super::objects::records(source);
    let record = match subject {
        Subject::Catalog(_) => return Err("not in the enemy list".into()),
        Subject::Record(i) => records.get(usize::from(i)),
        Subject::Object(id) => records.iter().find(|r| r.object_id == id),
        Subject::Model(name) => records.iter().find(|r| r.model_name == name.as_bytes()),
    };
    match (record, subject) {
        (Some(r), _) => enemy_catalog::plain_entry(source, r).map_err(|e| e.to_string()),
        (None, Subject::Model(name)) => Ok(super::unused::bare_entry(name, name, true)),
        (None, _) => Err("no such object record".into()),
    }
}

/// Reads a model as a spawn does, with its idle motion (the action named
/// `idle`, else the set's first motion `A000`, else the first that poses)
/// and the box of its first pose.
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
        eprintln!(
            "Model preview: {} holds its bind pose ({why})",
            entry.model_name
        );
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_room::room_state::CameraOnly;

    /// T1302: the preview's camera is never the room's camera: with both
    /// standing, the room camera's query still finds the one camera.
    #[test]
    fn preview_camera_leaves_the_room_camera_alone() {
        let mut world = World::new();
        let room = world.spawn(Camera3d::default()).id();
        world.spawn((Camera3d::default(), PreviewCamera));
        let mut cameras = world.query_filtered::<Entity, CameraOnly>();
        assert_eq!(cameras.single(&world).ok(), Some(room));
    }
}

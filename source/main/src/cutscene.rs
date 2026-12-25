//! `kh2fm event`: plays one original event (cutscene) from the selected
//! installation — tt19 event 613 by default, the scene before the Roxas vs
//! Axel fight in Betwixt and Between — from the event script's own cameras,
//! actors, motions, voices, music and subtitles.
pub(crate) mod blur;
mod collide;
mod crowd_shots;
mod frame;
mod fx;
mod landing;
mod layout;
mod load;
pub mod made;
mod musical;
mod pacing;
pub mod replay;
mod root_motion;
pub(crate) mod screen;
mod slope_tilt;
mod stage;
mod texa;

use crate::test_room::{BgChunk, TexaWorkers, UvScroll, spawn_room, texa_advance, uv_scroll_apply};
use bevy::{
    app::AppExit,
    core_pipeline::tonemapping::{DebandDither, Tonemapping},
    prelude::*,
    render::render_resource::TextureFormat,
    render::view::{
        NoIndirectDrawing,
        screenshot::{Screenshot, ScreenshotCaptured},
    },
};
use data::{
    model_inspection::InspectionModel, model_inspection_textures::TextureMode,
    motion::InterpolatedMotion, probe_source::ProbeSource,
};
use event::Timeline;
use std::{collections::HashMap, fs::OpenOptions, path::PathBuf, sync::Arc};
use visual::area_fog::{AddFogged, FogMaterial};
use visual::dialogue;
use visual::field_command_menu;
use visual::hud::SystemFont;
use visual::overlay::{LayoutMaterial, Ui2dFrame};
use visual::pause_definition::Menu as PauseMenu;
use visual::room::{mesh, rgba_image};
use visual::sound;
use visual::sprite_player::Sheet as SpriteSheet;

/// Event frames per second.
pub(crate) const EVENT_FPS: f32 = 30.;
/// Simulation ticks per second.
pub(crate) const TICK_HZ: f64 = 60.;

/// Test aid: `KH2RW_NO_LOOK_AT=1` leaves out the look-at (0x36), so a capture
/// with and without it can be compared.
static NO_LOOK_AT: std::sync::LazyLock<bool> =
    std::sync::LazyLock::new(|| std::env::var_os("KH2RW_NO_LOOK_AT").is_some_and(|v| v == "1"));
/// While a look holds a head, its turn goes to stderr every this many event
/// frames (the `look_at` lines).
const LOOK_LOG_EVERY: i32 = 5;

#[derive(Component)]
struct ActorPart {
    actor: usize,
    part: usize,
}
/// A part drawn again in its model's second skin (`texture_fade`).
#[derive(Component)]
struct SecondSkin;
#[derive(Component)]
struct ActorRoot(usize);
#[derive(Component)]
struct EventCamera;
/// The root of one of the room's objects (a chest).
#[derive(Component)]
struct RoomObject;

/// An object's class value (its vtable +0x70, FUN_1403b44a0) is the layer
/// its model file was loaded at: by objentry type from the table at
/// 1405c8500 (FUN_1403e0660), 1080 for a chest (type 10), 1090 for field
/// objects (8, 13, 23), 2100 for a save point (7), a shop point (20) and a
/// puzzle piece (24), 2300 and up for the player, the party, townspeople
/// and enemies.
///
/// An event that takes the field over (`evtp` flags bit 0) removes every
/// object of layer 2000 and up once its fade is done (FUN_1403ac750 state 1
/// -> FUN_1403bf8f0(2000): vtable +0x48, FUN_1403b45c0) and unloads their
/// files (FUN_14039cca0(2000)); the ones under 2000 are put back where they
/// were made and start their `event` act when they have one. So such a
/// scene has the room's chests and none of its save points.
///
/// SeqHideObject (0x4D, FUN_1402da660): a record hides the room's objects
/// (FUN_1403bf7a0: every object under class 2000 that is not an event
/// actor: the chests, not a save point) or shows them again
/// (FUN_1403bf9d0); they show until one hides them. The last record at or
/// before `frame` holds.
fn room_objects_shown(records: &[(f32, bool)], frame: f32) -> bool {
    records
        .iter()
        .rev()
        .find(|r| r.0 <= frame)
        .is_none_or(|r| r.1)
}

/// Shows or hides the room's objects by the event's records.
fn room_objects(event: Res<Event>, mut roots: Query<&mut Visibility, With<RoomObject>>) {
    let shown = room_objects_shown(&event.objects_shown, event.frame);
    for mut visibility in &mut roots {
        let wanted = if shown {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
        if *visibility != wanted {
            *visibility = wanted;
        }
    }
}

#[derive(Clone)]
struct ActorRuntime {
    id: i16,
    name: String,
    model: Arc<InspectionModel>,
    motions: HashMap<String, Arc<InterpolatedMotion>>,
    /// Each motion's texture animation ranges (`load::Loaded::texture_ranges`).
    texture_ranges: HashMap<String, Vec<load::TextureRange>>,
    /// The actor's texture fades (0x21) in frame order: frame, from, to and
    /// length in ticks.
    texture_fades: Vec<[f32; 4]>,
    /// The object collision's look bone (event look-at, 0x36).
    look_bone: Option<usize>,
    /// Its map body (SeqBgcol 0x0C).
    body: Option<collision::Body>,
    /// Made on the event class, so its motion's root moves it
    /// (`root_motion`): every objentry type but 7, 0x16 and 0x18
    /// (FUN_1403df930), and not a crowd.
    root_motion: bool,
    /// Its second and third map bodies (`slope_tilt`).
    tilt: Option<[data::object_collision::Entry; 2]>,
    /// Its set's land motion and the one queued after it (`landing`).
    landing: Option<landing::Motions>,
    /// Its foot table (`load::foot_table`) and its SeqIk records (0x1C) in
    /// frame order: the frame and whether the feet go onto the ground from
    /// it on.
    feet: Vec<data::motion_eval::Foot>,
    foot_ik: Vec<(f32, bool)>,
    /// Its light rigs (0x4E) in record order: the first and last frame and
    /// the rig (`Light`).
    light_rigs: Vec<(f32, f32, [f32; 21])>,
}

/// An event object's light (0x4E, FUN_1402d8420 -> FUN_1401ac340): three
/// lights and an ambient colour that shade the corners of a model with
/// normals.
///
/// The record gives three positions in the y-down world and four colours.
/// FUN_1401ac340 takes each position through the inverse of the object's
/// matrix, negates y and z (the model's space) and normalises it: a
/// direction from the object's origin, the same for every vertex. The lit
/// vertex shaders (008, 015, 016, 021) turn a normal by its bone, take its
/// dot with each direction, floor it at 0, and sum the lights' colours by
/// those with the ambient colour added; that times the vertex colour and the
/// model colour, saturated, times 1.992188 is the corner's colour.
#[derive(Clone, Copy)]
struct Light {
    directions: [Vec3; 3],
    colours: [Vec3; 3],
    ambient: Vec3,
}

/// `KH2RW_NO_LIGHT_RIGS=1` draws every object unshaded (comparison aid).
static NO_LIGHT_RIGS: std::sync::LazyLock<bool> =
    std::sync::LazyLock::new(|| visual::env::is_set("KH2RW_NO_LIGHT_RIGS"));

/// The shaders' scale of a vertex colour (0x80 = 1.0); a lit corner's colour
/// saturates there.
const LIT_MAX: f32 = 1.992_188;

impl Light {
    /// The rig seen from an object placed by `root` (model space to scene).
    fn new(rig: &[f32; 21], root: &Transform) -> Self {
        let inverse = root.to_matrix().inverse();
        let vec = |k: usize| Vec3::new(rig[k], rig[k + 1], rig[k + 2]);
        Light {
            directions: std::array::from_fn(|k| {
                inverse
                    .transform_point3(frame::scene_point(vec(k * 3).to_array()))
                    .normalize_or_zero()
            }),
            colours: std::array::from_fn(|k| vec(9 + k * 3)),
            ambient: vec(18),
        }
    }

    /// A corner's colour from its normal in model space. The neutral vertex
    /// and model colours leave the sum as it is, up to the shader's cap.
    fn colour(&self, normal: Vec3) -> [f32; 4] {
        let mut c = self.ambient;
        for k in 0..3 {
            c += self.colours[k] * normal.dot(self.directions[k]).max(0.);
        }
        let c = c.clamp(Vec3::ZERO, Vec3::splat(LIT_MAX));
        [c.x, c.y, c.z, 1.]
    }
}

/// The rig an object holds at `frame`: FUN_1402d8420 hands it the entry
/// whose range holds the frame (the last such in the record), and nothing
/// takes it back after the range, so the last one held stays.
fn light_rig(rigs: &[(f32, f32, [f32; 21])], frame: f32) -> Option<&[f32; 21]> {
    rigs.iter()
        .rev()
        .find(|r| r.0 <= frame && frame < r.1)
        .or_else(|| {
            rigs.iter()
                .filter(|r| r.1 <= frame)
                .max_by(|a, b| a.1.total_cmp(&b.1))
        })
        .map(|r| &r.2)
}

/// SeqIk (0x1C, FUN_1402d0ed0): an event object is made with its ground
/// placement off (entity +0x120 bit 30); a record with `on` clears the bit
/// and one without sets it. The last record at or before `frame` holds.
fn foot_ik_on(records: &[(f32, bool)], frame: f32) -> bool {
    records
        .iter()
        .rev()
        .find(|r| r.0 <= frame)
        .is_some_and(|r| r.1)
}

/// `KH2RW_NO_FOOT_IK=1` leaves the feet where the motion has them
/// (comparison aid).
static NO_FOOT_IK: std::sync::LazyLock<bool> =
    std::sync::LazyLock::new(|| visual::env::is_set("KH2RW_NO_FOOT_IK"));

/// Where a leg chain's target goes on the map (`motion_eval::Ground`,
/// FUN_1401d3b80 with FUN_1401712b0): the target through the object's
/// placement into the y-down world; the cast from `shin` above it to the
/// foot's offset below it, and a further `shin` and offset for a foot that
/// reaches down; the target the offset above the ground met.
fn foot_on_ground(
    placement: &Transform,
    world: &collision::World,
    foot: &data::motion_eval::Foot,
    target: [f32; 3],
    shin: f32,
) -> Option<[f32; 3]> {
    let matrix = placement.to_matrix();
    let scene = matrix.transform_point3(Vec3::from_array(target));
    let point = [scene.x, -scene.y, -scene.z];
    let above = [point[0], point[1] - shin, point[2]];
    let reach = if foot.down { shin + foot.offset } else { 0. };
    let below = [point[0], point[1] + foot.offset + reach, point[2]];
    let hit = world.foot_ray(above, below)?;
    let on = Vec3::new(hit[0], -(hit[1] - foot.offset), -hit[2]);
    Some(matrix.inverse().transform_point3(on).to_array())
}

/// An event object's placement at `frame`: the script's position and turn
/// with its moves, and where the map collision left it.
fn actor_placement(
    timeline: &Timeline,
    id: i16,
    grounds: &collide::Grounds,
    index: usize,
    state: &event::timeline::ActorFrame<'_>,
    frame: f32,
) -> (
    Option<event::timeline::Placement>,
    event::actor_motion::Pose,
) {
    // Moves (0x47), paths (0x1F), turns (0x29), scale and mirroring
    // (0x28, 0x3A) between the placements (event::actor_motion).
    let moved = timeline.motion.pose(id, frame);
    let placement = match (state.placement, moved.position) {
        (Some(mut p), _) => {
            if let Some(position) = moved.position {
                p.position = position;
            }
            if let Some(ry) = moved.ry {
                p.rotation[1] = ry;
            }
            Some(p)
        }
        (None, Some(position)) => Some(event::timeline::Placement {
            frame: 0,
            position,
            rotation: [0., moved.ry.unwrap_or(0.), 0.],
            scale: 1.,
        }),
        (None, None) => None,
    };
    // SeqBgcol (0x0C): where the map collision left the object.
    let placement = placement.map(|mut p| {
        if let Some(offset) = grounds.offset(index) {
            p.position = (Vec3::from_array(p.position) + offset).to_array();
        }
        p
    });
    (placement, moved)
}

/// How far (model space) the pose a motion replaces is moved to blend into
/// the new one. `then` and `now` are the object's place just before the
/// switch and after it, `old` and `new` the two motions' travel.
///
/// An object the script sets down anew stands at the new motion's root, the
/// old pose with it: a run of 1,000 units that ends in a new placement would
/// slide back all that way in the blend. One the script leaves where it is
/// blends from where it was drawn, so nothing is moved.
pub fn old_pose_ahead(then: Option<Mat4>, now: Mat4, old: Vec3, new: Vec3) -> Vec3 {
    let ahead = new - old;
    let gap = now.transform_vector3(ahead).length();
    match then {
        // (A quarter: a script move goes on across the switch.)
        Some(then)
            if then
                .transform_point3(old)
                .distance(now.transform_point3(old))
                * 4.
                < gap =>
        {
            Vec3::ZERO
        }
        _ => ahead,
    }
}

/// An event object as the presenter draws it at an event frame
/// (`show_actor`).
struct Shown {
    /// Each vertex and each bone's matrix, in model space.
    positions: Vec<[f32; 3]>,
    bones: Vec<Mat4>,
    /// Its root in the scene (before an attachment moves it).
    transform: Transform,
    /// The motion's own travel in model space (`root_motion`), which the
    /// object carries: it stands there. None of it for one that rides
    /// another object or is not moved by its motions.
    travel: Vec3,
    /// SeqAlpha (0x0E), 0..=1.
    alpha: f32,
    /// SeqPart's visible mesh groups, where a list applies.
    groups: Option<Vec<i16>>,
    /// For the test logs: the look bone, its weight and its Y axis before
    /// and after the look; the feet put on the ground while SeqIk stands
    /// the object; the slope's pitch and its turn, in degrees.
    looked: Option<(usize, f32, [f32; 4], [f32; 4])>,
    feet_placed: Option<u32>,
    tilted: Option<(f32, f32)>,
}

/// What `show_actor` found.
enum Showing {
    /// The object is away, or has no motion to show.
    Hidden,
    /// Its pose could not be sampled: it stays as it was last drawn.
    Kept,
    Shown(Box<Shown>),
}

/// Actor `index` at event frame `frame`, as the event player draws it: its
/// record's motion (or a landing's), the look, the feet on the ground, the
/// blend from the record before, its part list, and where it stands.
fn show_actor(
    timeline: &Timeline,
    actors: &[ActorRuntime],
    grounds: &collide::Grounds,
    index: usize,
    frame: f32,
) -> Showing {
    let actor = &actors[index];
    let Some(state) = timeline.actor_at(actor.id, frame) else {
        return Showing::Hidden;
    };
    // After a landing the set's motions 5 and 0 play until the next
    // record (`landing`).
    // The record's own motion plays (not a landing's): its loop and
    // its blend lead-in apply.
    let mut record_motion = false;
    let (motion, motion_frame) = match actor
        .landing
        .as_ref()
        .and_then(|l| landing::playing(l, grounds.landed(index), state.animation.start, frame))
    {
        Some((m, start, t, _)) => (m, start + t),
        None => {
            let Some(motion) = actor.motions.get(&state.animation.name) else {
                return Showing::Hidden;
            };
            record_motion = true;
            (&**motion, state.animation.motion_frame(state.elapsed))
        }
    };
    // The motion free-runs from the record's frame at 30 motion
    // frames per second; past its end it jumps to FrameReturn (equal
    // to the end holds the last pose, earlier loops) [core-spec].
    let sample = motion_sample(motion, motion_frame);
    // Look-at (0x36): the look bone turns in the anb evaluator's per-bone
    // pass, before skinning (FUN_1401d3b80; `event::look_at`).
    let look = actor.look_bone.filter(|_| !*NO_LOOK_AT).and_then(|bone| {
        Some((
            bone,
            event::look_at::look(&timeline.other, actor.id, frame)?,
        ))
    });
    // The look bone's Y axis before and after the look (test log).
    let mut turned = None;
    // Where the object stands, for its feet and for its drawing.
    let (placement, moved) = actor_placement(timeline, actor.id, grounds, index, &state, frame);
    // SeqIk (0x1C): the leg chains' targets go onto the map (the turn
    // is the script's; the slope's tilt comes after the pose).
    let standing = placement
        .filter(|_| !*NO_FOOT_IK && !actor.feet.is_empty() && foot_ik_on(&actor.foot_ik, frame));
    let placed_feet = std::cell::Cell::new(0u32);
    let place = |foot: &data::motion_eval::Foot, target: [f32; 3], shin: f32| {
        let p = standing?;
        let at = frame::actor_transform(p.position, p.rotation, Vec3::from_array(moved.scale));
        let on = foot_on_ground(&at, grounds.world.as_ref()?, foot, target, shin)?;
        placed_feet.set(placed_feet.get() + 1);
        Some(on)
    };
    let ground = standing.map(|_| data::motion_eval::Ground {
        feet: &actor.feet,
        place: &place,
    });
    let Ok((pose, evaluated)) = actor.model.skinning.sample_evaluated_on(
        motion,
        sample,
        ground.as_ref(),
        |matrices, parents| {
            if let Some((bone, (dir, w))) = look {
                let before = matrices.get(bone).map(|m| m[1]);
                data::model_pose::apply_look_direction(matrices, parents, bone, dir, w);
                turned = before.zip(matrices.get(bone).map(|m| m[1]));
            }
        },
    ) else {
        return Showing::Kept;
    };
    // The object carries its motion's travel (`root_motion`): it stands at
    // the motion's root, which can be far from the script's place.
    let carries = actor.root_motion && !event::map_collision::attached(timeline, actor.id, frame);
    let travel = if carries {
        Vec3::from_array(evaluated.root_translation)
    } else {
        Vec3::ZERO
    };
    // SeqPlayAnimation's blend: the pose the record replaced leads into
    // its motion (`event::timeline::Animation::blend_weight`), joint by
    // joint as a motion switch blends (FUN_1401c3a30) [I: the chains
    // are not solved again].
    let lead_in = record_motion
        .then(|| state.animation.blend_weight(state.elapsed))
        .flatten()
        .and_then(|weight| {
            let before = timeline.animation_before(actor.id, state.animation)?;
            let from_motion = actor.motions.get(&before.name)?;
            let at = before.motion_frame((state.animation.start - before.start) as f32);
            let skinning = &actor.model.skinning;
            let (_, from) = skinning
                .evaluated_matrices(from_motion, motion_sample(from_motion, at))
                .ok()?;
            let n = skinning.bones.len();
            if n == 0 || from.joints.len() < n || evaluated.joints.len() < n {
                return None;
            }
            // An object the script sets down anew stands there at once:
            // the old pose is moved along (`old_pose_ahead`).
            let mut old = from.joints[..n].to_vec();
            if carries && let Some(now) = placement {
                let at = state.animation.start as f32 - 0.5;
                let then = timeline
                    .actor_at(actor.id, at)
                    .and_then(|s| actor_placement(timeline, actor.id, grounds, index, &s, at).0);
                let root = |p: event::timeline::Placement| {
                    frame::actor_transform(p.position, p.rotation, Vec3::from_array(moved.scale))
                        .to_matrix()
                };
                let ahead = old_pose_ahead(
                    then.map(root),
                    root(now),
                    Vec3::from_array(from.root_translation),
                    travel,
                );
                for joint in &mut old {
                    joint.translation = (Vec3::from_array(joint.translation) + ahead).to_array();
                }
            }
            let parents: Vec<i32> = skinning.bones.iter().map(|b| b.header_i32[1]).collect();
            let mut matrices: Vec<_> =
                data::motion_eval::blend_poses(&parents, &old, &evaluated.joints[..n], weight)
                    .iter()
                    .map(|w| w.matrix())
                    .collect();
            if let Some((bone, (dir, w))) = look {
                data::model_pose::apply_look_direction(&mut matrices, &parents, bone, dir, w);
            }
            skinning.pose_from_look_matrices(matrices).ok()
        });
    let pose = lead_in.unwrap_or(pose);
    let bones: Vec<Mat4> = pose
        .matrix_bits
        .iter()
        .map(|m| Mat4::from_cols_array(&m.map(f32::from_bits)))
        .collect();
    let positions = pose
        .position_bits
        .iter()
        .map(|p| p.map(f32::from_bits))
        .collect();
    // A part list names the VISIBLE mesh groups (bits 6..10 of the mesh
    // descriptor); every other group is hidden (screen-spec 4).
    let groups = timeline
        .actors
        .iter()
        .find(|a| a.id == actor.id)
        .and_then(|a| a.parts.iter().rev().find(|(at, _)| *at as f32 <= frame))
        .map(|(_, list)| list.iter().copied().take_while(|&g| g >= 0).collect());
    let mut transform = Transform::default();
    let mut tilted = None;
    if let Some(p) = placement {
        // The y-down script position and turn in the field's scene
        // frame (cutscene::frame), as the exe's object matrix has them.
        transform = frame::actor_transform(p.position, p.rotation, Vec3::from_array(moved.scale));
        // FUN_1403ccb90 → FUN_1403cd220: on the map, in the ground
        // action, the turn follows the floor under the 2nd and 3rd body.
        if let (Some(pair), Some(world)) = (actor.tilt.as_ref(), grounds.world.as_ref())
            && grounds.on_ground(index)
            && let Some(q) = slope_tilt::tilt(
                pair,
                &transform,
                travel,
                |i| bones.get(i).copied(),
                |a, c| world.segment(a, c, collide::EVENT_CLASS).map(|h| h.0),
            )
        {
            tilted = Some((
                (q * Vec3::Z).y.asin().to_degrees(),
                transform.rotation.angle_between(q).to_degrees(),
            ));
            // It turns about the object, which stays where it stands.
            let object = transform.transform_point(travel);
            transform.rotation = q;
            transform.translation += object - transform.transform_point(travel);
        }
    }
    Showing::Shown(Box::new(Shown {
        positions,
        bones,
        transform,
        travel,
        alpha: moved.alpha,
        groups,
        looked: look
            .zip(turned)
            .map(|((bone, (_, w)), (before, after))| (bone, w, before, after)),
        feet_placed: standing.map(|_| placed_feet.get()),
        tilted,
    }))
}

/// AttachEffect type 1 (FUN_1402d07d0 -> FUN_1403d9fe0): the child's
/// origin sits at the parent's bone; its own motion animates from there.
/// The root of actor `child` under its latest attachment at `frame`, from
/// the posed actors' bones and roots (by actor index); None: not attached,
/// or its parent is not posed.
fn attached_root(
    timeline: &Timeline,
    actors: &[ActorRuntime],
    child: i16,
    frame: f32,
    bones: &HashMap<usize, Vec<Mat4>>,
    placed: &HashMap<usize, Transform>,
) -> Option<Transform> {
    let att = timeline
        .attachments
        .iter()
        .rev()
        .find(|a| a.child == child && a.frame as f32 <= frame)?;
    let parent = actors.iter().position(|a| a.id == att.parent)?;
    let m = bones.get(&parent)?.get(att.bone as usize)?;
    let base = placed.get(&parent)?;
    // FUN_1401a7af0 reads the parent's bone matrix and negates its
    // y and z columns (DAT_140623c48 = -1.0), and the child's own
    // vertices are converted the same way before its local matrix
    // (FUN_1403ccb90: identity here, local position +0x670 zeroed by
    // FUN_1403d9fe0). The two conversions cancel in the space these
    // poses are drawn in, so the child sits at  v * M_child * M_bone.
    // Checked against the PS2 evaluator's matrices for tt19 event
    // 613 (T361): with a flip left in, Roxas's keychains stood up or
    // out sideways; without it they hang. Matrices are row-vector
    // words, hence the product order for the column-major Mat4.
    Some(*base * Transform::from_matrix(*m))
}

/// The event camera in the scene at `frame` and its field of view
/// (radians), before any shake: its keys (cutscene::frame), and while
/// SeqFollowPlayer (0x4A) runs, FUN_1402d3590 puts the camera's eye and
/// target through the player object's matrix (+0x40), so the shot rides
/// with the ship or vehicle. `placed` is the posed actors' roots by index.
fn camera_at(
    timeline: &Timeline,
    actors: &[ActorRuntime],
    placed: &HashMap<usize, Transform>,
    frame: f32,
) -> Option<(Transform, f32)> {
    let (mut transform, fov) = fx::camera_pose(timeline, frame)?;
    if timeline.follows_player(frame)
        && let Some(id) = timeline.followed_actor()
        && let Some(i) = actors.iter().position(|a| a.id == id)
        && let Some(m) = placed.get(&i)
    {
        transform.translation = m.rotation * transform.translation + m.translation;
        transform.rotation = m.rotation * transform.rotation;
    }
    Some((transform, fov))
}

#[derive(Resource)]
struct Event {
    timeline: Timeline,
    actors: Vec<ActorRuntime>,
    /// The room's chests (`area::SceneObjects`), drawn among the actors,
    /// and the event's SeqHideObject records (0x4D) in frame order: the
    /// frame and whether the room's objects show from it on.
    chests: Vec<crate::chests::Chest>,
    objects_shown: Vec<(f32, bool)>,
    /// Current event frame (fractional; 30 per second).
    frame: f32,
    tick: u64,
    finished: bool,
    /// Skip Scene ended it: the next room starts with the skip flag
    /// (`DAT_142a104a8`, FUN_1402cfcd0 → FUN_1403a5640).
    skipped: bool,
    voices_started: usize,
    autoplay: Option<PathBuf>,
    /// What this event was started with: what follows it (a room, the
    /// title, the next scene of a chain, the world map) is read from here.
    given: EventOptions,
    captures: Vec<f32>,
    captures_taken: usize,
    capture_pending: bool,
    rendered_frames: u64,
    /// The clock was let go (the start gate in `finish`).
    started: bool,
    log: Vec<serde_json::Value>,
}

/// How much later than its frame a sound must start to be heard with the
/// picture of that frame, in seconds: a frame is computed about two frames
/// before it is shown (the render runs a frame behind, then the swap
/// chain), while a sound waits only for the output's queue
/// (`audio::output_latency`). Nothing at 60 FPS and up; it grows as the
/// frame rate drops [rewrite design: the exe draws in the frame it
/// simulates].
fn sound_delay(frame_time: f32) -> f32 {
    (2. * frame_time - audio::output_latency()).clamp(0., 0.15)
}

/// The sample time of `motion` at motion frame `frame` (30 a second): past
/// its end it jumps to FrameReturn (equal to the end holds the last pose,
/// earlier loops) [core-spec].
fn motion_sample(motion: &InterpolatedMotion, frame: f32) -> f32 {
    let (_, end, fps, ret) = motion.frame_window().unwrap_or((0., 1., 30., 0.));
    let frame = if frame > end && ret < end {
        ret + (frame - end) % (end - ret)
    } else {
        frame.min(end)
    };
    frame * 60. / fps
}

/// Frames the scene draws before its clock starts.
const START_FRAMES: u64 = 3;
/// The longest frame the clock catches up on, in seconds.
const MAX_CATCH_UP: u64 = 2;

impl Event {
    /// The title after this event: the launcher's flow when it has one,
    /// else the title config this event was given; `back` sets where the
    /// title opens (the Theater's rows, the Cutscenes screen's row).
    fn back_to_title(&self, back: impl Fn(&mut crate::title::TitleOptions)) {
        let to = |next: &mut crate::host::Request| {
            if let crate::host::Request::Title(t) = next {
                back(t);
            }
        };
        if crate::host::handoff_then("Title", to) {
            return;
        }
        if let Some(config) = &self.given.then_title {
            let g = &self.given;
            let mut title =
                crate::title::TitleOptions::new(g.root.clone(), g.manifest.clone(), config.clone());
            back(&mut title);
            crate::save_files::start_part(crate::host::Request::Title(title));
        }
    }
}

#[derive(Resource)]
struct Audio {
    output: Option<audio::Output>,
    voices: HashMap<String, audio::Clip>,
    music: HashMap<i16, sound::MusicSlot>,
    /// The event's music records (0x30 SetBgm, 0x2E PlayBgm) in frame
    /// order, the next one to run, and the two BGM slots.
    music_cues: Vec<MusicCue>,
    music_next: usize,
    music_slots: [BgmSlot; 2],
    /// The field track the event started under (`load::EventId::field_bgm`)
    /// and whether it was moved to where the field had it
    /// (`crate::field_music`).
    field_track: Option<i16>,
    field_resumed: bool,
    banks: sound::Banks,
    /// The event's sound records (0x2B), in frame order.
    effects: Vec<SoundCue>,
    effects_started: usize,
    /// The mixer key of the last sound each slot (`put`) started
    /// (DAT_140b65230), and every key started, for the pause and Skip Scene.
    effect_slots: HashMap<i16, u32>,
    effect_keys: Vec<u32>,
    /// The area's ambient bed (`load::Loaded::ambient`) and where it is.
    ambient: Option<u32>,
    ambient_state: AmbientState,
    /// The event frame the bed fades out at: a recap's first subtitle
    /// record (0x15, FUN_140155260) or the movie record (0x44,
    /// FUN_140155750), whichever comes first.
    ambient_fade_at: Option<i32>,
}

/// A music record.
#[derive(Clone, Copy, Debug)]
enum MusicCue {
    /// 0x30 SetBgm (FUN_1402cf3b0): `bgm` goes into slot `slot` (2 = slot
    /// 0, with both slots' ids set).
    Set { frame: i32, slot: i16, bgm: i16 },
    /// 0x2E PlayBgm (FUN_1402cf490) on slot `slot`.
    Play {
        frame: i32,
        slot: u8,
        start: u8,
        end: u8,
        fade: u8,
    },
}

impl MusicCue {
    fn frame(&self) -> i32 {
        match self {
            MusicCue::Set { frame, .. } | MusicCue::Play { frame, .. } => *frame,
        }
    }
}

/// An actor's texture fade at `frame` (0x21 TexFade, FUN_1402d1700): the
/// last record at or before the frame sets entity +0xaa4 to `from` and moves
/// it to `to` over its length in ticks, two a frame (FUN_1403b7810: a length
/// up to 2 counts as 1, none sets `to` at once). FUN_1403cc730 keeps it in
/// 0..=1 and hands it to the model as a byte (+0x7e8). 0 before any record.
///
/// [I] What the model draws with the byte is not traced. By the data it is
/// the share of the model's second skin: every actor the installed events
/// fade that was checked (Hades' two models, the Dark Thorn, f_tr020) holds
/// a texture container of two sets, and no other event actor checked does.
fn texture_fade(fades: &[[f32; 4]], frame: f32) -> f32 {
    let Some(&[start, from, to, length]) = fades.iter().rev().find(|f| f[0] <= frame) else {
        return 0.;
    };
    let value = if length <= 0. {
        to
    } else {
        let ticks = if length <= 2. { 1. } else { length };
        from + (to - from) * ((frame - start) * 2. / ticks).min(1.)
    };
    value.clamp(0., 1.)
}

/// One of the two BGM slots under the event.
#[derive(Clone, Copy, Debug, Default)]
struct BgmSlot {
    bgm: Option<i16>,
    playing: bool,
    /// The track's own level (`sound::Music::volume`).
    track: f32,
    /// The level the last PlayBgm record left the slot at, which the BGM
    /// manager keeps for the field (FUN_140155fa0, `DAT_140abad48`).
    level: Option<u16>,
}

/// PlayBgm's levels by index (DAT_1405b8f90) and fade lengths by index
/// (DAT_1405b8f80, times 8 in FUN_1401dc290; units of 1/240 s,
/// FUN_1401df310).
const BGM_LEVELS: [u16; 3] = [0x3000, 0x1800, 0];
const BGM_FADES: [u16; 4] = [0x14, 0x28, 0x50, 1];

/// What a PlayBgm record does to its slot (FUN_1402cf490).
#[derive(Clone, Copy, Debug, PartialEq)]
enum BgmAction {
    /// Start the slot's track from the top at this level (FUN_1401dc2c0:
    /// the slot's old voice is stopped first).
    Start(u16),
    /// Fade the playing track to this level over this many seconds
    /// (FUN_1401dc290 -> FUN_1401df310).
    Fade(u16, f32),
    Nothing,
}

/// FUN_1402cf490: levels 0 and 0 start the track at 0x3000; 1 and 1 start
/// it at 0x1800, or, while slot 0 plays, fade to 0x1800 over 0x1800 * 8
/// units (the record's level is passed as the fade length, 204.8 s); any
/// other pair fades to the end level over the fade index's length. The
/// start level is not read otherwise.
fn bgm_action(start: u8, end: u8, fade: u8, slot0_playing: bool) -> BgmAction {
    match (start, end) {
        (0, 0) => BgmAction::Start(0x3000),
        (1, 1) if slot0_playing => BgmAction::Fade(0x1800, f32::from(0x1800u16) * 8. / 240.),
        (1, 1) => BgmAction::Start(0x1800),
        _ => match (BGM_LEVELS.get(end as usize), BGM_FADES.get(fade as usize)) {
            (Some(&level), Some(&units)) => BgmAction::Fade(level, f32::from(units) * 8. / 240.),
            _ => BgmAction::Nothing,
        },
    }
}

/// The event's music records in frame order.
fn music_cues(commands: &[data::event_script::Command]) -> Vec<MusicCue> {
    use data::event_script::Command;
    let mut cues: Vec<MusicCue> = commands
        .iter()
        .filter_map(|c| match c {
            Command::SetBgm { frame, bank, bgm } => Some(MusicCue::Set {
                frame: i32::from(*frame),
                slot: *bank,
                bgm: *bgm,
            }),
            Command::PlayBgm {
                frame,
                volume_start,
                volume_end,
                fade,
                bank,
                ..
            } => Some(MusicCue::Play {
                frame: i32::from(*frame),
                slot: *bank,
                start: *volume_start,
                end: *volume_end,
                fade: *fade,
            }),
            _ => None,
        })
        .collect();
    cues.sort_by_key(|c| c.frame());
    cues
}

/// A sound record (0x2B SeqSe, FUN_1402d8be0): kind 0 starts `play` in
/// slot `put` (FUN_1401dde80, a kind-3 request); any other kind fades the
/// slot's last sound out over 0xf0 (1 s, FUN_1401de500).
#[derive(Clone, Copy, Debug)]
struct SoundCue {
    frame: i32,
    put: i16,
    /// The request id; None for a stop.
    play: Option<u32>,
}

/// The event's sound records in frame order. A number up to 1000 is in the
/// bank of the last SeData (0x2A, DAT_140b65c90); a larger one is the id
/// less 1000 (se000's: 1010 is the treasure window's 10). An id of 0 or
/// below plays nothing.
fn sound_cues(commands: &[data::event_script::Command]) -> Vec<SoundCue> {
    use data::event_script::Command;
    let mut cues = Vec::new();
    let mut bank = 0i32;
    for c in commands {
        match c {
            Command::SoundData { bank: b, .. } => bank = i32::from(*b),
            Command::PlaySound {
                put,
                kind,
                number,
                frame,
                ..
            } => {
                let play = if *kind == 0 {
                    let id = if *number < 0x3e9 {
                        bank * 1000 + number
                    } else {
                        number - 1000
                    };
                    if id <= 0 {
                        continue;
                    }
                    Some(id as u32)
                } else {
                    None
                };
                cues.push(SoundCue {
                    frame: i32::from(*frame),
                    put: *put,
                    play,
                });
            }
            _ => {}
        }
    }
    cues.sort_by_key(|c| c.frame);
    cues
}

/// Every mixer key of the event's own sounds.
fn event_keys(audio: &Audio) -> Vec<u32> {
    EVENT_KEYS
        .iter()
        .chain(&audio.effect_keys)
        .copied()
        .collect()
}

/// The ambient bed under the event.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum AmbientState {
    Waiting,
    Playing,
    FadedOut,
}

/// The frame the area's ambient bed fades out at, from the event's records:
/// in a story recap (a project name in `event::project::SUMMARY`) each
/// subtitle record fades it over 0x1e0 (2 s, FUN_140155260 ->
/// FUN_1401de500); a movie record does the same and forgets the bed until
/// the next area load (FUN_140155750). No other record touches it: 0x42
/// SeqBgse only sets or clears bit 3 of +0x28 on the kind-2 requests
/// (FUN_1401df0a0 / FUN_1401df060), which FUN_1401ddd60 reads when a bed
/// starts (volume 0) and the per-tick update FUN_1401dda80 never reapplies
/// to a playing kind-2 request; its pause hook FUN_1401df730 is a stub on
/// PC.
fn ambient_fade_frame(commands: &[data::event_script::Command]) -> Option<i32> {
    use data::event_script::Command;
    let recap = commands.iter().any(|c| {
        matches!(c, Command::Project { name, .. }
            if event::project::mode(name) & event::project::RECAP_SUBTITLE != 0)
    });
    let subtitle = commands
        .iter()
        .filter_map(|c| match c {
            Command::Subtitle { frame, .. } => Some(i32::from(*frame)),
            _ => None,
        })
        .min()
        .filter(|_| recap);
    let movie = commands
        .iter()
        .filter_map(|c| match c {
            Command::Movie { frame, .. } => Some(i32::from(*frame)),
            _ => None,
        })
        .min();
    subtitle.into_iter().chain(movie).min()
}

/// The event's pause menu (audio-spec section 5): pause definition 4 on
/// `pause.2ld`; the event clock and its sounds hold while it is open.
#[derive(Resource)]
struct Pause {
    src: load::PauseSource,
    menu: Option<PauseMenu>,
    /// The row last chosen (DAT_140744cf0): the next opening's cursor.
    last: Option<usize>,
    art_sheet: Option<usize>,
    font_sheet: Option<usize>,
    /// `--pause-at`: the event frame the unattended run opens it at.
    at: Option<f32>,
    /// Ticks since it opened, and a capture the unattended run asks for.
    ticks: u32,
    snap: Option<u32>,
}

/// Results of pause definition 4's items (`FUN_14031dd70`).
const PAUSE_SKIP: u16 = 5;
/// The Theater's "Return to Menu" (0x13): the same as Skip, then back to
/// the list (FUN_14031dd70 → FUN_1403ac340).
const PAUSE_RETURN: u16 = 0x13;
const PAUSE_CONTINUE: u16 = 6;
/// Logical pad bits the list reads.
const PAD_UP: u64 = 0x10;
const PAD_DOWN: u64 = 0x20;
const PAD_DECIDE: u64 = 0x4;

/// The unattended pause (`--pause-at`), by ticks since it opened: the
/// cursor goes down to Skip Scene and back, a capture of each, then
/// Continue. [Test setup.]
fn pause_script(ticks: u32) -> (u64, Option<u32>) {
    match ticks {
        20 => (PAD_DOWN, None),
        30 => (0, Some(0)),
        40 => (PAD_UP, None),
        50 => (0, Some(1)),
        60 => (PAD_DECIDE, None),
        _ => (0, None),
    }
}

#[derive(Resource)]
struct Overlay {
    font: SystemFont,
    font_sheet: Option<usize>,
    white_sheet: Option<usize>,
    scene_sheet: Option<usize>,
    scene: Handle<Image>,
    messages: HashMap<u16, Vec<u8>>,
}

struct Startup {
    room: visual::room::LoadedRoom,
}

#[derive(Resource)]
struct StartupRes(Option<Startup>);

/// The area's background group mask when the event starts; `BgGrupe` toggles
/// bits of it as the event plays.
#[derive(Resource)]
struct BgGroups {
    initial: u64,
    shown: Option<u64>,
    /// The event fog last applied.
    fog: Option<event::screen_effects::EventFog>,
    /// The sky shown (0x4B).
    sky: bool,
}

/// SeqFocus (0x18, FUN_1402da870): a record's byte +2 is 0 for on, else off;
/// +4 the GS depth. Byte +3 picks the pass's other mode (FUN_14018a2d0), which
/// no record reaches in the events played here.
fn focus_switch(event: Res<Event>, mut cameras: Query<&mut visual::focus::Focus>) {
    let mut depth = None;
    let mut last = i32::MIN;
    for command in &event.timeline.other {
        if let data::event_script::Command::Focus {
            frame,
            off,
            distance,
            ..
        } = *command
        {
            let at = i32::from(frame);
            if at as f32 <= event.frame && at >= last {
                last = at;
                depth = (!off).then(|| distance.max(visual::focus::NEAREST_DEPTH) as f32);
            }
        }
    }
    for mut focus in &mut cameras {
        if focus.depth != depth {
            focus.depth = depth;
        }
    }
}

/// SeqGlow (0x43, FUN_1402da8d0): a record's byte +2 is 0 for on, else off;
/// event start turns it on (FUN_1401e7d30).
fn glow_switch(event: Res<Event>, mut cameras: Query<&mut visual::glow::Glow>) {
    let mut on = true;
    let mut last = i32::MIN;
    for command in &event.timeline.other {
        if let data::event_script::Command::Glow { frame, off } = *command {
            let at = i32::from(frame);
            if at as f32 <= event.frame && at >= last {
                last = at;
                on = !off;
            }
        }
    }
    for mut glow in &mut cameras {
        if glow.on != on {
            glow.on = on;
        }
    }
}

/// Shows and hides the map's chunks as the event's background groups change,
/// and runs the map's texture and UV animation on the event clock.
#[allow(clippy::too_many_arguments)]
fn room_animation(
    event: Res<Event>,
    mut bg: ResMut<BgGroups>,
    mut chunks: Query<(&BgChunk, &mut Visibility)>,
    added: Query<(), Added<BgChunk>>,
    workers: Option<ResMut<TexaWorkers>>,
    scrolls: Query<&UvScroll>,
    mut images: ResMut<Assets<Image>>,
    mut materials: ResMut<Assets<FogMaterial>>,
) {
    let mask = event.timeline.bg_mask(bg.initial, event.frame);
    // SkyOff (0x4B): the models without a background group are the sky.
    let sky = event.timeline.screen.sky(event.frame);
    if bg.shown != Some(mask) || bg.sky != sky || !added.is_empty() {
        bg.shown = Some(mask);
        bg.sky = sky;
        for (chunk, mut visibility) in &mut chunks {
            let shown = if chunk.0 == visual::room::NO_GROUP {
                sky
            } else {
                visual::room::chunk_visible(chunk.0, mask)
            };
            *visibility = if shown {
                Visibility::Inherited
            } else {
                Visibility::Hidden
            };
        }
    }
    if let Some(mut workers) = workers {
        texa_advance(&mut workers, event.tick, &mut images);
    }
    uv_scroll_apply(event.tick as i64, scrolls.iter(), &mut materials);
    // Event fog (0x49 FUN_14016f980, 0x48 FUN_14016f4a0) over the map's
    // own: the materials take the event's fog once it changes.
    let fog = event.timeline.screen.fog(event.frame);
    if fog != bg.fog {
        bg.fog = fog;
        let base = visual::area_fog::current_params();
        let params = fog.map(|f| visual::area_fog::FogParams {
            colour: f.colour,
            near: f.near,
            far: f.far.or(base.map(|b| b.far)).unwrap_or(1_000_000.),
            min: f.min,
            max: f.max,
        });
        let ext = visual::area_fog::FogExt::from_params(params.or(base));
        // Only the materials the area fogs (the sky and unfogged layers
        // keep theirs) [I: an area without fog gets none from the event].
        for (_, m) in materials.iter_mut() {
            if m.extension.colour.w > 0. {
                m.extension = visual::area_fog::FogExt {
                    unlit: m.extension.unlit,
                    tint: m.extension.tint,
                    ..ext.clone()
                };
            }
        }
    }
}

const VOICE_KEY: u32 = 8_000_000;
const MUSIC_KEY: u32 = 8_100_000;
const SE_KEY: u32 = 8_200_000;
/// The area's ambient bed.
const AMBIENT_KEY: u32 = 8_600_000;
/// Every key of the event's own sounds (held by the pause menu, stopped by
/// Skip Scene); MUSIC_KEY + 1 is BGM slot 1.
const EVENT_KEYS: [u32; 5] = [VOICE_KEY, MUSIC_KEY, MUSIC_KEY + 1, SE_KEY, AMBIENT_KEY];
/// The pause list's own sounds (they play while the event's are held).
const MENU_KEY: u32 = 8_300_000;

pub(crate) fn decode_voice(bytes: &[u8]) -> Result<audio::Clip, Box<dyn std::error::Error>> {
    let bank = data::scd::read(bytes)?;
    let sound = bank.sound(0)?.ok_or("voice sound absent")?;
    let audio = *sound.audio.first().ok_or("voice audio absent")?;
    let pcm = bank.decode(audio as usize)?.ok_or("empty voice")?;
    Ok(audio::Clip {
        channels: pcm.channels,
        rate: pcm.rate,
        loop_frames: None,
        samples: pcm.samples.into(),
        bus: sound.bus,
    })
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn setup(
    mut commands: Commands,
    mut startup: ResMut<StartupRes>,
    event: Res<Event>,
    mut overlay: ResMut<Overlay>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut fog_materials: ResMut<Assets<FogMaterial>>,
    bg: Res<BgGroups>,
    mut layout_materials: ResMut<Assets<LayoutMaterial>>,
    mut images: ResMut<Assets<Image>>,
    mut frame: ResMut<Ui2dFrame>,
    windows: Query<&Window>,
    mut pause: ResMut<Pause>,
    mut balloons: ResMut<stage::Balloons>,
) {
    let Startup { room } = startup.0.take().expect("startup data");
    if let Some(sheet) = balloons.sheet.as_ref() {
        balloons.art = Some(frame.add_sheet(
            &mut images,
            sheet.texture_rgba.clone(),
            sheet.texture_size,
            sheet.texel_scale as f32,
        ));
    }
    if let Some(plane) = balloons.icon_plane.take() {
        balloons.icons = Some(frame.add_sheet(
            &mut images,
            plane.rgba,
            plane.size,
            plane.texel_scale as f32,
        ));
    }
    // The pause list's art (pause.2ld image 0) and the system font.
    if let Some((t, scale)) = pause.src.layout.texture_for(0, 0) {
        let (rgba, size) = (t.rgba.clone(), t.size);
        pause.art_sheet = Some(frame.add_sheet(&mut images, rgba, size, scale));
    }
    let font = &pause.src.font;
    let font_sheet = frame.add_sheet(
        &mut images,
        font.rgba.clone(),
        font.size,
        font.texel_scale as f32,
    );
    pause.font_sheet = Some(font_sheet);
    let world = commands
        .spawn((Transform::default(), Visibility::default()))
        .id();
    // The map is drawn by the field's own room renderer (texture regions,
    // fog, UV scroll, TEXA, background groups).
    spawn_room(
        &mut commands,
        &mut meshes,
        &mut fog_materials,
        &mut images,
        &room,
        world,
        false,
        bg.initial,
    );
    let clear = room.environment.map_or(Color::BLACK, |e| {
        Color::srgb_u8(e.clear[0], e.clear[1], e.clear[2])
    });
    // The room's chests, as the field stands them (`test_room::chest`).
    for chest in &event.chests {
        let root = commands
            .spawn((
                ChildOf(world),
                Transform::from_translation(chest.position)
                    .with_rotation(Quat::from_rotation_y(chest.yaw)),
                Visibility::default(),
                RoomObject,
            ))
            .id();
        crate::test_room::spawn_model(
            &mut commands,
            &chest.kind.model,
            chest.pose(),
            root,
            &mut meshes,
            &mut fog_materials,
            &mut images,
        );
    }
    // One image per (actor, texture environment), shared by its parts so a
    // texture animation repaints them all.
    let mut shared: HashMap<(usize, usize), (Handle<Image>, u32)> = HashMap::new();
    // The same for a model's second skin.
    let mut second_shared: HashMap<(usize, usize), Handle<Image>> = HashMap::new();
    for (ai, actor) in event.actors.iter().enumerate() {
        let root = commands
            .spawn((
                ChildOf(world),
                Transform::default(),
                Visibility::Hidden,
                ActorRoot(ai),
            ))
            .id();
        let model = &actor.model;
        // Its shadow on the map (visual::actor_shadow); event actors spawn
        // with map collision off (+0x120 |= 0x40000003), so no height fade.
        if let Some(shadow) = &model.skinning.shadow {
            let mut caster = visual::actor_shadow::ShadowCaster::new(shadow.clone());
            caster.falloff = false;
            commands.entity(root).insert(caster);
        }
        let pose = &model.poses[0];
        eprintln!(
            "actor {} {}: mesh groups {:?}, texture patches {}",
            actor.id,
            actor.name,
            model.parts.iter().map(|p| p.mesh_group).collect::<Vec<_>>(),
            model.textures.as_ref().map_or(0, |t| t.play.len())
        );
        for (pi, part) in model.parts.iter().enumerate() {
            if part.indices.is_empty() {
                continue;
            }
            let positions = part
                .indices
                .iter()
                .map(|&i| pose.position_bits[i as usize].map(f32::from_bits))
                .collect();
            let mut uvs = vec![[0., 0.]; part.indices.len()];
            let mut texture = None;
            let mut second_texture = None;
            if let Some(set) = &model.textures {
                let route = &model.texture_routes[0].parts[pi];
                if let Some(second) = &set.second
                    && !actor.texture_fades.is_empty()
                    && let Ok(binding) = second.bind_hd_or_original(route.environment_ordinal)
                    && let Some(image) = binding.image_index
                {
                    let levels = &second.images[image].levels;
                    let handle = second_shared
                        .entry((ai, route.environment_ordinal))
                        .or_insert_with(|| model_image(levels, &mut images));
                    second_texture = Some(handle.clone());
                }
                uvs = route
                    .expanded_uv_bits
                    .iter()
                    .map(|uv| uv.map(f32::from_bits))
                    .collect();
                // An environment with texture animation (eyes, mouth) is
                // painted in its pixels: the remaster's page when its strips
                // fit it (`face_animation::remaster_page`), else the
                // original.
                let animated = set
                    .play
                    .iter()
                    .any(|p| p.patch.environment == route.environment_ordinal);
                let image = if animated {
                    crate::test_room::face_animation::remaster_page(set, route.environment_ordinal)
                        .map(|(_, image)| image)
                        .or_else(|| {
                            set.bind(route.environment_ordinal, TextureMode::OriginalIndexed)
                                .ok()
                                .and_then(|b| b.image_index)
                        })
                } else {
                    set.bind_hd_or_original(route.environment_ordinal)
                        .ok()
                        .and_then(|b| b.image_index)
                };
                if let Some(image) = image {
                    let levels = &set.images[image].levels;
                    let level = &levels[0];
                    let (handle, _) = shared
                        .entry((ai, route.environment_ordinal))
                        .or_insert_with(|| {
                            // A painted page keeps its pixels (`texa`).
                            let handle = if animated {
                                let handle = rgba_image(
                                    level.width,
                                    level.height,
                                    level.pixels_rgba.clone(),
                                    &mut images,
                                );
                                if let Some(mut image) = images.get_mut(&handle) {
                                    image.sampler = visual::room::map_sampler([false; 2]);
                                }
                                handle
                            } else {
                                model_image(levels, &mut images)
                            };
                            (handle, level.width)
                        });
                    texture = Some(handle.clone());
                }
            }
            let mut drawn = mesh(positions, uvs, vec![[1.; 4]; part.indices.len()]);
            // FUN_1401bb350: a model's opaque triangles with a vertex alpha
            // over 0x80 write the glow stencil as the map's do (the computer
            // screens of f_hb660), as the room's models (`visual::glow`).
            if part.corner_colours.len() == part.indices.len()
                && part.corner_colours.iter().any(|c| c[3] > 0x80)
            {
                let classes: Vec<[f32; 2]> = part
                    .corner_colours
                    .iter()
                    .map(|c| [if c[3] > 0x80 { 1. } else { 0. }, 0.])
                    .collect();
                drawn = drawn.with_inserted_attribute(Mesh::ATTRIBUTE_UV_1, classes);
            }
            let drawn = meshes.add(drawn);
            // A part with word 0 bit 0 draws again in the blended pass
            // (`visual::actor_alpha`).
            let blended = !part.source_is_opaque;
            // The model's second skin over the part, on the same mesh, shown
            // by the actor's texture fades.
            if let Some(image) = second_texture {
                commands.spawn((
                    ChildOf(root),
                    Mesh3d(drawn.clone()),
                    MeshMaterial3d(fog_materials.add_fogged(StandardMaterial {
                        base_color: Color::WHITE.with_alpha(0.),
                        base_color_texture: Some(image),
                        unlit: true,
                        cull_mode: visual::actor_alpha::CULL,
                        alpha_mode: AlphaMode::Blend,
                        depth_bias: 1.,
                        ..default()
                    })),
                    Transform::default(),
                    Visibility::Hidden,
                    ActorPart {
                        actor: ai,
                        part: pi,
                    },
                    SecondSkin,
                ));
            }
            let id = commands
                .spawn((
                    ChildOf(root),
                    Mesh3d(drawn.clone()),
                    // As the room's actors: the area's fog, and the glow pass's
                    // stencil of 0 for a model (FUN_1401bb350), so actors do not
                    // bloom.
                    MeshMaterial3d(fog_materials.add_fogged(StandardMaterial {
                        base_color: Color::WHITE,
                        base_color_texture: texture,
                        unlit: true,
                        cull_mode: visual::actor_alpha::CULL,
                        alpha_mode: visual::actor_alpha::REST,
                        ..default()
                    })),
                    Transform::default(),
                    ActorPart {
                        actor: ai,
                        part: pi,
                    },
                ))
                .id();
            if blended {
                commands.spawn((
                    ChildOf(id),
                    Mesh3d(drawn),
                    Transform::default(),
                    Visibility::Inherited,
                    visual::actor_alpha::AlphaPass,
                ));
            }
        }
    }
    let size = windows
        .single()
        .ok()
        .and_then(visual::overlay::view_size)
        .unwrap_or([1280, 720]);
    overlay.scene = images.add(visual::room::render_target(
        size[0],
        size[1],
        TextureFormat::Rgba8UnormSrgb,
    ));
    overlay.scene_sheet = Some(frame.add_image(overlay.scene.clone(), size, true));
    let blur = blur::Blur::spawn(
        &mut commands,
        &mut meshes,
        &mut layout_materials,
        &mut images,
        &mut frame,
        &overlay.scene,
        size,
        blur::Blur::switches(&event.timeline.other),
        blur::ZOOM,
    );
    commands.insert_resource(blur);
    commands.insert_resource(texa::Texa::new(
        &event.actors,
        &shared,
        &event.timeline.other,
    ));
    overlay.font_sheet = Some(frame.add_sheet(
        &mut images,
        overlay.font.rgba.clone(),
        overlay.font.size,
        overlay.font.texel_scale as f32,
    ));
    // The balloons draw the event font with program 5, the field talk
    // window's look (no black edge).
    if balloons.sheet.is_some() {
        let mut rgba = overlay.font.rgba.clone();
        visual::dialogue::event_font_rgba(&mut rgba);
        balloons.event_font = Some(frame.add_sheet(
            &mut images,
            rgba,
            overlay.font.size,
            overlay.font.texel_scale as f32,
        ));
    }
    overlay.white_sheet = Some(frame.add_sheet(&mut images, vec![255; 4], [1, 1], 1.));
    commands.spawn((
        Camera {
            order: -2,
            clear_color: ClearColorConfig::Custom(clear),
            ..default()
        },
        bevy::camera::RenderTarget::Image(overlay.scene.clone().into()),
        Projection::Perspective(PerspectiveProjection {
            fov: 30f32.to_radians(),
            near: 5.,
            far: 200_000.,
            ..default()
        }),
        Transform::default(),
        Msaa::Off,
        Tonemapping::None,
        DebandDither::Disabled,
        NoIndirectDrawing,
        visual::effect_draw::scene_compositing(),
        visual::glow::camera(true, Some(clear)),
        visual::focus::Focus::default(),
        EventCamera,
    ));
}

/// Holds or releases every sound of the event (the pause menu freezes
/// voices, effects and music in place, audio-spec section 5).
fn hold_audio(audio: &Audio, held: bool) {
    if let Some(out) = audio.output.as_ref()
        && let Ok(mut mixer) = out.mixer.lock()
    {
        for key in event_keys(audio) {
            mixer.hold(key, held);
        }
    }
}

/// The event clock: two simulation ticks per event frame; frozen while
/// the pause menu is open.
#[allow(clippy::too_many_arguments)]
fn tick(
    mut event: ResMut<Event>,
    keys: Res<ButtonInput<KeyCode>>,
    mut audio: ResMut<Audio>,
    mut fx: ResMut<fx::Fx>,
    mut pause: ResMut<Pause>,
    mut balloons: ResMut<stage::Balloons>,
    mut movie: ResMut<stage::MovieState>,
    overlay: Res<Overlay>,
    pads: Query<&bevy::input::gamepad::Gamepad>,
    bg: Res<BgGroups>,
    real: Res<Time<Real>>,
    mut frame_time: Local<f32>,
) {
    // The frame time, smoothed, for `sound_delay`.
    let dt = real.delta_secs();
    if dt > 0. {
        *frame_time = if *frame_time == 0. {
            dt
        } else {
            *frame_time + (dt.min(0.25) - *frame_time) * 0.05
        };
    }
    // Start (Esc on PC) opens the pause menu: Continue / Skip Scene.
    let start = keys.just_pressed(KeyCode::Escape)
        || keys.just_pressed(KeyCode::Tab)
        || pads.iter().any(|p| p.just_pressed(GamepadButton::Start));
    let cancel = keys.just_pressed(KeyCode::Backspace)
        || pads.iter().any(|p| p.just_pressed(GamepadButton::East));
    let pause = &mut *pause;
    if pause.menu.is_none() && !event.finished {
        let scripted = pause.at.is_some_and(|at| event.frame >= at);
        if start || scripted {
            pause.at = None;
            pause.ticks = 0;
            let src = &pause.src;
            pause.menu = Some(PauseMenu::new(
                &src.definition,
                src.texts.clone(),
                0,
                false,
                pause.last,
            ));
            hold_audio(&audio, true);
            stage::hold_movie(&movie, &audio, true);
            let (tick, frame) = (event.tick, event.frame);
            event
                .log
                .push(serde_json::json!({"event":"pause_open","tick":tick,"frame":frame}));
            return;
        }
    }
    if let Some(menu) = pause.menu.as_mut() {
        let mut trig = 0;
        for (keys_of, bit) in [
            ([KeyCode::ArrowUp, KeyCode::KeyW], PAD_UP),
            ([KeyCode::ArrowDown, KeyCode::KeyS], PAD_DOWN),
            ([KeyCode::Enter, KeyCode::Space], PAD_DECIDE),
        ] {
            if keys.any_just_pressed(keys_of) {
                trig |= bit;
            }
        }
        // The pad: the D-pad and the decide button.
        for (button, bit) in [
            (GamepadButton::DPadUp, PAD_UP),
            (GamepadButton::DPadDown, PAD_DOWN),
            (GamepadButton::South, PAD_DECIDE),
        ] {
            if pads.iter().any(|p| p.just_pressed(button)) {
                trig |= bit;
            }
        }
        if event.autoplay.is_some() {
            let (scripted, snap) = pause_script(pause.ticks);
            trig = scripted;
            pause.snap = pause.snap.or(snap);
        }
        let seq = &pause.src.layout.layout.sequences[0];
        menu.update_sprites(seq);
        let out = menu.frame(seq, trig, trig);
        pause.ticks += 1;
        for &id in &out.sounds {
            let request = audio.banks.request(id).ok().flatten();
            let found = request.is_some();
            if let Some(request) = request
                && let Some(output) = audio.output.as_ref()
                && let Ok(mut mixer) = output.mixer.lock()
            {
                for clip in request.layers {
                    mixer.play(clip, MENU_KEY, request.volume, 1.);
                }
            }
            let tick = event.tick;
            event
                .log
                .push(serde_json::json!({"event":"pause_sound","tick":tick,"id":id,"found":found}));
        }
        // Start and cancel close a list that is not exclusive, as Continue.
        let closed = (start || cancel) && !menu.exclusive() && pause.ticks > 1;
        let picked = out.picked.or(closed.then_some(PAUSE_CONTINUE));
        if let Some(result) = picked {
            pause.last = Some(menu.cursor());
            pause.menu = None;
            let (tick, frame) = (event.tick, event.frame);
            event.log.push(
                serde_json::json!({"event":"pause_pick","tick":tick,"frame":frame,"result":result}),
            );
            if result == PAUSE_SKIP || result == PAUSE_RETURN {
                // Skip Scene: the end-of-event path, sounds stopped.
                event.finished = true;
                event.skipped = true;
                if let Some(out) = audio.output.as_ref()
                    && let Ok(mut mixer) = out.mixer.lock()
                {
                    for key in event_keys(&audio) {
                        mixer.stop(key);
                    }
                }
            } else {
                hold_audio(&audio, false);
                stage::hold_movie(&movie, &audio, false);
            }
        }
        return;
    }
    if event.finished {
        return;
    }
    // [tour aid] `KH2RW_EVENT_SKIP_AT=<frame>`: Skip Scene at that event
    // frame, as the pause list's pick does, so an unattended chain test
    // passes each event of the ending chain quickly.
    if visual::env::var("KH2RW_EVENT_SKIP_AT")
        .and_then(|v| v.parse::<f32>().ok())
        .is_some_and(|at| event.frame >= at)
    {
        event.finished = true;
        event.skipped = true;
        if let Some(out) = audio.output.as_ref()
            && let Ok(mut mixer) = out.mixer.lock()
        {
            for key in event_keys(&audio) {
                mixer.stop(key);
            }
        }
        let (tick, frame) = (event.tick, event.frame);
        event
            .log
            .push(serde_json::json!({"event":"tour_skip","tick":tick,"frame":frame}));
        return;
    }
    // A movie event runs on the movie's clock (op 0x44).
    let movie_event = stage::movie_tick(&mut event, &mut movie, &keys, &pads);
    if !movie_event {
        // A balloon waiting to be read holds the clock (0x2D mode 2).
        let advance = stage::advance(&keys, &pads);
        if stage::balloons(
            &mut event,
            &mut balloons,
            &overlay.messages,
            &overlay.font.widths,
            advance,
            &mut audio,
        ) {
            return;
        }
        event.tick += 1;
        let before = event.frame;
        event.frame += stage::step(&event);
        stage::voice_fades(&event, &audio, before, event.frame);
    }
    let frame = event.frame;
    let Audio {
        output,
        voices,
        music,
        music_cues,
        music_next,
        music_slots,
        field_track,
        field_resumed,
        banks,
        effects,
        effects_started,
        effect_slots,
        effect_keys,
        ambient,
        ambient_state,
        ambient_fade_at,
    } = &mut *audio;
    // The area's ambient bed plays from the event's start, as the field
    // started it with the area [I: whether the event start's bit 2 (0.8,
    // FUN_1401de960 -> FUN_1401ddd60) reaches a bed that starts in the same
    // tick is not traced; full volume], and fades out over 2 s at a recap's
    // subtitle or a movie.
    if let Some(bed) = *ambient {
        if *ambient_state == AmbientState::Waiting {
            *ambient_state = AmbientState::Playing;
            let request = banks.request(bed).ok().flatten();
            let found = request.is_some();
            if let Some(r) = request
                && let Some(out) = output.as_ref()
                && let Ok(mut mixer) = out.mixer.lock()
            {
                for clip in r.layers {
                    mixer.play(clip, AMBIENT_KEY, r.volume, 1.);
                }
            }
            let tick = event.tick;
            event
                .log
                .push(serde_json::json!({"event":"ambient","tick":tick,"id":bed,"found":found}));
        }
        if *ambient_state == AmbientState::Playing
            && ambient_fade_at.is_some_and(|at| at as f32 <= frame)
        {
            *ambient_state = AmbientState::FadedOut;
            if let Some(out) = output.as_ref()
                && let Ok(mut mixer) = out.mixer.lock()
            {
                mixer.fade(AMBIENT_KEY, 0., 2., audio::FadeEnd::Stop);
            }
            let tick = event.tick;
            event
                .log
                .push(serde_json::json!({"event":"ambient_fade","tick":tick,
                "id":bed,"frame":frame}));
        }
    }
    // Voices and sound records start on their frame as it is seen: a
    // picture reaches the screen later than the sound that starts with it
    // (`sound_delay`).
    let heard = frame - sound_delay(*frame_time) * EVENT_FPS * stage::step(&event) * 2.;
    if event.tick % 60 == 1 {
        let tick = event.tick;
        let delay = sound_delay(*frame_time);
        event
            .log
            .push(serde_json::json!({"event":"sound_delay","tick":tick,
            "frame_time":*frame_time,"delay":delay}));
    }
    // Voices start on their frame.
    while let Some((at, name)) = event.timeline.voices.get(event.voices_started).cloned()
        && at as f32 <= heard
    {
        event.voices_started += 1;
        if let (Some(out), Some(clip)) = (output.as_ref(), voices.get(&name))
            && let Ok(mut mixer) = out.mixer.lock()
        {
            mixer.play(clip.clone(), VOICE_KEY, 0x3fff as f32 / 16383. * 0.8, 1.);
        }
        let tick = event.tick;
        event
            .log
            .push(serde_json::json!({"event":"voice","name":name,"frame":at,"tick":tick}));
    }
    // Sound records (FUN_1402d8be0): a start takes the slot, a stop fades
    // the slot's last sound out over 1 s.
    while let Some(&cue) = effects.get(*effects_started)
        && cue.frame as f32 <= heard
    {
        *effects_started += 1;
        let mixer = output.as_ref().and_then(|o| o.mixer.lock().ok());
        let tick = event.tick;
        match cue.play {
            Some(id) => {
                let key = SE_KEY + 1 + effect_keys.len() as u32 % (MENU_KEY - SE_KEY - 1);
                effect_slots.insert(cue.put, key);
                effect_keys.push(key);
                let request = banks.request(id).ok().flatten();
                let found = request.is_some();
                if let (Some(request), Some(mut mixer)) = (request, mixer) {
                    for clip in request.layers {
                        mixer.play(clip, key, request.volume, 1.);
                    }
                }
                event
                    .log
                    .push(serde_json::json!({"event":"sound","tick":tick,
                    "frame":cue.frame,"put":cue.put,"id":id,"found":found}));
            }
            None => {
                let key = effect_slots.get(&cue.put).copied();
                if let (Some(key), Some(mut mixer)) = (key, mixer) {
                    mixer.fade(key, 0., 1., audio::FadeEnd::Stop);
                }
                event
                    .log
                    .push(serde_json::json!({"event":"sound_stop","tick":tick,
                    "frame":cue.frame,"put":cue.put,"slot_sound":key.is_some()}));
            }
        }
    }
    // Music records: SetBgm loads a slot, PlayBgm starts or fades it. A
    // start waits for its track to be decoded (the exe waits for the load,
    // FUN_1401dc340).
    while let Some(&cue) = music_cues.get(*music_next)
        && cue.frame() as f32 <= frame
    {
        let tick = event.tick;
        let mut mixer = output.as_ref().and_then(|o| o.mixer.lock().ok());
        match cue {
            MusicCue::Set { slot, bgm, .. } => {
                // Slot 1's track stops first (FUN_140138880(1) ->
                // FUN_140138d20(1)) [U: whether a new track in a playing
                // slot 0 cuts it at once is not traced; it plays on until
                // the next start].
                if music_slots[1].playing {
                    if let Some(m) = mixer.as_mut() {
                        m.stop(MUSIC_KEY + 1);
                    }
                    music_slots[1].playing = false;
                }
                let s = if slot == 1 { 1 } else { 0 };
                music_slots[s].bgm = Some(bgm);
                event
                    .log
                    .push(serde_json::json!({"event":"bgm_set","tick":tick,"slot":slot,"bgm":bgm}));
            }
            MusicCue::Play {
                slot,
                start,
                end,
                fade,
                ..
            } => {
                let s = usize::from(slot.min(1));
                let key = MUSIC_KEY + s as u32;
                let action = bgm_action(start, end, fade, music_slots[0].playing);
                match action {
                    BgmAction::Start(level) => {
                        let loaded = music_slots[s].bgm.and_then(|b| music.get(&b));
                        let track = loaded.and_then(|slot| {
                            slot.lock().ok().and_then(|r| {
                                r.as_ref().map(|r| {
                                    r.as_ref()
                                        .map(|m| (m.clip.clone(), m.volume))
                                        .map_err(|e| e.clone())
                                })
                            })
                        });
                        match track {
                            // Not decoded yet: try again next tick.
                            None if loaded.is_some() => break,
                            Some(Ok((clip, volume))) => {
                                if let Some(m) = mixer.as_mut() {
                                    m.stop(key);
                                    m.play(clip, key, volume * f32::from(level) / 16383., 1.);
                                }
                                music_slots[s].playing = true;
                                music_slots[s].track = volume;
                                music_slots[s].level = Some(level);
                            }
                            _ => {}
                        }
                    }
                    BgmAction::Fade(level, seconds) => {
                        if music_slots[s].playing
                            && let Some(m) = mixer.as_mut()
                        {
                            let target = music_slots[s].track * f32::from(level) / 16383.;
                            m.fade(key, target, seconds, audio::FadeEnd::Hold);
                        }
                        music_slots[s].level = Some(level);
                    }
                    BgmAction::Nothing => {}
                }
                event
                    .log
                    .push(serde_json::json!({"event":"bgm_play","tick":tick,
                    "slot":slot,"start":start,"end":end,"fade":fade,"action":format!("{action:?}"),
                    "bgm":music_slots[s].bgm,"playing":music_slots[s].playing}));
            }
        }
        *music_next += 1;
    }
    // The field track goes on from where the room had it, and its place is
    // noted for the room that follows; a record that puts another track in
    // slot 0 ends that (`crate::field_music`). So does one that leaves the
    // track at level 0: the field then starts it from its top (FUN_140155980
    // with a kept level of 0: FUN_1401dc2c0(0, 0x3000, 0x3000, 0, 0, 0)). A
    // kept 0x1800 fades back to 0x3000 over 0x14 units there, which the room
    // does not do: it starts at its full level.
    if let Some(track) = field_track.and_then(|t| u16::try_from(t).ok()) {
        let slot = music_slots[0];
        if slot.bgm == i16::try_from(track).ok() && slot.playing {
            if let Some(mut mixer) = output.as_ref().and_then(|o| o.mixer.lock().ok()) {
                if !*field_resumed {
                    *field_resumed = true;
                    let at = crate::field_music::resume(track);
                    if let Some(seconds) = at {
                        mixer.seek_seconds(MUSIC_KEY, seconds);
                    }
                    let tick = event.tick;
                    event
                        .log
                        .push(serde_json::json!({"event":"field_track","tick":tick,
                        "track":track,"resumed_at":at}));
                } else if slot.level == Some(0) {
                    crate::field_music::forget();
                } else if let Some(seconds) = mixer.position_seconds(MUSIC_KEY) {
                    crate::field_music::note(track, seconds);
                }
            }
        } else if slot.bgm.is_some() && slot.bgm != i16::try_from(track).ok() {
            crate::field_music::forget();
        }
    }
    let bg_mask = event.timeline.bg_mask(bg.initial, frame);
    fx.step(frame, &event.timeline, &event.actors, bg_mask);
    let logged = std::mem::take(&mut fx.log);
    event.log.extend(logged);
    // A movie event ends with its movie, not at EndFrame (FUN_1402cf980,
    // FUN_1402db0b0).
    if !movie_event && event.timeline.end_frame > 0 && frame >= event.timeline.end_frame as f32 {
        event.finished = true;
    }
}

#[allow(clippy::type_complexity, clippy::too_many_arguments)]
fn present(
    event: Res<Event>,
    fixed: Res<Time<Fixed>>,
    mut roots: Query<(&ActorRoot, &mut Transform, &mut Visibility), Without<ActorPart>>,
    mut parts: Query<
        (
            &ActorPart,
            &Mesh3d,
            &MeshMaterial3d<FogMaterial>,
            &mut Visibility,
            Has<SecondSkin>,
        ),
        Without<ActorRoot>,
    >,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<FogMaterial>>,
    mut cameras: Query<(&mut Transform, &mut Projection), (With<EventCamera>, Without<ActorRoot>)>,
    mut look_logged: Local<std::collections::HashSet<(i16, i32)>>,
    mut shadows: Query<(&ActorRoot, &mut visual::actor_shadow::ShadowCaster)>,
    mut shadow_logged: Local<HashMap<i16, (bool, i32, bool)>>,
    grounds: Res<collide::Grounds>,
) {
    // The event at this picture's moment between two ticks
    // (`pacing::drawn_frame`).
    let frame = pacing::drawn_frame(&event, &fixed);
    let mut poses: HashMap<usize, Vec<[f32; 3]>> = HashMap::new();
    // Bone matrices and root transforms for AttachEffect type 1.
    let mut bones: HashMap<usize, Vec<Mat4>> = HashMap::new();
    let mut placed: HashMap<usize, Transform> = HashMap::new();
    let mut lights: HashMap<usize, Light> = HashMap::new();
    // Visible mesh groups per actor (SeqPart lists), where one applies.
    let mut visible_groups: HashMap<usize, Vec<i16>> = HashMap::new();
    // SeqAlpha (0x0E) per actor, 0..=1.
    let mut alphas: HashMap<usize, f32> = HashMap::new();
    for (root, mut transform, mut visibility) in &mut roots {
        let actor = &event.actors[root.0];
        let shown = match show_actor(&event.timeline, &event.actors, &grounds, root.0, frame) {
            Showing::Hidden => {
                *visibility = Visibility::Hidden;
                continue;
            }
            Showing::Kept => continue,
            Showing::Shown(shown) => *shown,
        };
        let whole = frame.floor() as i32;
        if let Some(on_ground) = shown.feet_placed
            && whole % LOOK_LOG_EVERY == 0
            && look_logged.insert((actor.id + 4000, whole))
        {
            eprintln!(
                "{}",
                serde_json::json!({"event":"event_feet","actor":actor.id,"frame":whole,
                    "feet":actor.feet.len(),"on_ground":on_ground})
            );
        }
        if let Some((bone, w, before, after)) = shown.looked
            && whole % LOOK_LOG_EVERY == 0
            && look_logged.insert((actor.id, whole))
        {
            let unit = |v: [f32; 4]| Vec3::new(v[0], v[1], v[2]).normalize_or_zero();
            let degrees = unit(before)
                .dot(unit(after))
                .clamp(-1., 1.)
                .acos()
                .to_degrees();
            eprintln!(
                "{}",
                serde_json::json!({"event":"look_at","actor":actor.id,"frame":whole,
                    "bone":bone,"weight":w,"turn_degrees":degrees})
            );
        }
        bones.insert(root.0, shown.bones);
        poses.insert(root.0, shown.positions);
        if let Some(list) = shown.groups {
            visible_groups.insert(root.0, list);
        }
        *visibility = Visibility::Inherited;
        alphas.insert(root.0, shown.alpha);
        if let Some((pitch, turn)) = shown.tilted
            && whole % LOOK_LOG_EVERY == 0
            && look_logged.insert((actor.id + 2000, whole))
        {
            eprintln!(
                "{}",
                serde_json::json!({"event":"event_tilt","actor":actor.id,"frame":whole,
                    "pitch_degrees":pitch,"turn_degrees":turn})
            );
        }
        *transform = shown.transform;
        placed.insert(root.0, *transform);
        // Light (0x4E): the rig's lights as this object sees them.
        if !*NO_LIGHT_RIGS && let Some(rig) = light_rig(&actor.light_rigs, frame) {
            lights.insert(root.0, Light::new(rig, &transform));
        }
    }
    // AttachEffect type 1: the child's origin sits at the parent's bone
    // (`attached_root`).
    for (root, mut transform, _) in &mut roots {
        if let Some(at) = attached_root(
            &event.timeline,
            &event.actors,
            event.actors[root.0].id,
            frame,
            &bones,
            &placed,
        ) {
            *transform = at;
        }
    }
    // SeqKage (0x0B), ShadowAlpha (0x37) and SeqBgcol (0x0C) on the shadows.
    for (root, mut caster) in &mut shadows {
        let id = event.actors[root.0].id;
        let state = event::shadow::state(&event.timeline.other, id, caster.kind, frame);
        caster.on = state.on;
        caster.alpha = state.alpha;
        // The height fade needs FUN_1403ba940: a map body, map collision
        // since the object was made, and no parent.
        let collides = event.actors[root.0].body.is_some()
            && event::map_collision::switched_on(&event.timeline.other, &event.timeline, id, frame)
            && !event::map_collision::attached(&event.timeline, id, frame);
        caster.falloff = collides;
        // A line per change (alpha in steps of 8), for the test logs.
        let seen = (state.on, state.alpha as i32 / 8, collides);
        if shadow_logged.insert(id, seen) != Some(seen) {
            eprintln!(
                "{}",
                serde_json::json!({"event":"event_shadow","actor":id,"frame":frame.floor() as i32,
                    "kind":caster.kind,"on":state.on,"alpha":state.alpha,
                    "map_collision":collides})
            );
        }
        if let Some(b) = bones.get(&root.0) {
            caster.matrices.clone_from(b);
        }
    }
    for (part, handle, material, mut visibility, second) in &mut parts {
        // Entity +0x4db, 0x80 opaque: a fading actor draws blended.
        let mut alpha = alphas.get(&part.actor).copied().unwrap_or(1.);
        // The second skin shows by the actor's texture fade.
        let fade = if second {
            texture_fade(&event.actors[part.actor].texture_fades, frame)
        } else {
            1.
        };
        alpha *= fade;
        if let Some(m) = materials.get(&material.0)
            && (m.base.base_color.alpha() - alpha).abs() > f32::EPSILON
            && let Some(mut m) = materials.get_mut(&material.0)
        {
            m.base.base_color.set_alpha(alpha);
            m.base.alpha_mode = if alpha < 1. || second {
                AlphaMode::Blend
            } else {
                visual::actor_alpha::REST
            };
        }
        let group = event.actors[part.actor].model.parts[part.part].mesh_group as i16;
        *visibility = match visible_groups.get(&part.actor) {
            Some(list) if !list.contains(&group) => Visibility::Hidden,
            _ if fade <= 0. => Visibility::Hidden,
            _ => Visibility::Inherited,
        };
        // The second skin is on the first skin's mesh; a hidden part is
        // written again before it next shows.
        if second || *visibility == Visibility::Hidden {
            continue;
        }
        let Some(pose) = poses.get(&part.actor) else {
            continue;
        };
        let positions = event.actors[part.actor].model.parts[part.part]
            .indices
            .iter()
            .map(|&i| pose[i as usize]);
        // A lit object's corners with normals take the rig's colour; a
        // corner without one keeps the plain colour.
        let normals = &event.actors[part.actor].model.parts[part.part].corner_normals;
        let lit = lights
            .get(&part.actor)
            .filter(|_| !normals.is_empty())
            .zip(bones.get(&part.actor))
            .map(|(light, bones)| {
                normals
                    .iter()
                    .map(|n| {
                        let direction = Vec3::from_array(n.direction);
                        if direction == Vec3::ZERO {
                            return [1.; 4];
                        }
                        light.colour(
                            bones
                                .get(usize::from(n.bone))
                                .map_or(direction, |m| m.transform_vector3(direction)),
                        )
                    })
                    .collect::<Vec<[f32; 4]>>()
            });
        visual::room::set_positions(&mut meshes, &handle.0, positions);
        if let Some(colours) = lit {
            visual::room::set_colors(&mut meshes, &handle.0, colours);
        }
    }
    // The exe's camera output negates y and z (FUN_1402d3d40) into its
    // y-down world, so the keys as stored are the scene's (cutscene::frame).
    if let Some((pose, fov)) = camera_at(&event.timeline, &event.actors, &placed, frame)
        && let Ok((mut transform, mut projection)) = cameras.single_mut()
    {
        *transform = pose;
        // SetShake (0x27, FUN_140528bc0): each axis +-amplitude/2 times the
        // envelope, a new random value every tick, added to the eye in the
        // camera's rolled frame.
        if let Some((shake, k)) = event.timeline.screen.shake(frame) {
            let mut seed = event.tick.wrapping_mul(0x9e37_79b9_7f4a_7c15) | 1;
            let mut random = || {
                seed ^= seed << 13;
                seed ^= seed >> 7;
                seed ^= seed << 17;
                (seed % 32768) as f32 / 32767.
            };
            let offset = shake.amplitude.map(|a| (random() * a - a * 0.5) * k);
            let local = transform.rotation * Vec3::from_array(offset);
            transform.translation += local;
        }
        if let Projection::Perspective(p) = projection.as_mut() {
            p.fov = fov;
        }
    }
}

/// The scene image (and the blur's pictures) follow the view in the
/// window, as the field's do (a window or mode change mid-event).
fn resize_scene(
    overlay: Res<Overlay>,
    blur: Res<blur::Blur>,
    windows: Query<&Window>,
    mut images: ResMut<Assets<Image>>,
    mut frame: ResMut<Ui2dFrame>,
) {
    let (Some(sheet), Ok(w)) = (overlay.scene_sheet, windows.single()) else {
        return;
    };
    let Some(size) = visual::overlay::view_size(w) else {
        return;
    };
    if frame.sheets[sheet].size == size {
        return;
    }
    if let Some(mut image) = images.get_mut(&overlay.scene) {
        image.resize(bevy::render::render_resource::Extent3d {
            width: size[0],
            height: size[1],
            depth_or_array_layers: 1,
        });
    }
    frame.sheets[sheet].size = size;
    blur.resize(size, &mut images, &mut frame);
}

/// The subtitles on screen at event frame `frame`, each as its glyphs of
/// the event font (`widths`) in the overlay's space; `messages` holds the
/// texts by message id.
fn subtitle_glyphs(
    timeline: &Timeline,
    messages: &HashMap<u16, Vec<u8>>,
    widths: &[u8],
    frame: f32,
) -> Vec<Vec<dialogue::Glyph>> {
    // The project name's mode: a recap's subtitles stand lower, larger and
    // unscaled (event::project).
    let mode = timeline
        .other
        .iter()
        .find_map(|c| match c {
            data::event_script::Command::Project { name, .. } => Some(event::project::mode(name)),
            _ => None,
        })
        .unwrap_or(0);
    let (scale, line) = event::project::subtitle_scale_and_line(mode);
    let mut out = Vec::new();
    for (slot, message) in timeline.subtitles_at(frame) {
        let Some(bytes) = messages.get(&message) else {
            continue;
        };
        // The window opened at the slot's last show; its text runs one
        // budget step a game frame (60 a second, two an event frame).
        let shown = timeline
            .subtitles
            .iter()
            .filter(|s| s.slot == slot && !s.hide && s.frame as f32 <= frame)
            .map(|s| s.frame)
            .max()
            .unwrap_or(0);
        let ticks = ((frame - shown as f32) * 2.).floor().max(0.) as usize + 1;
        let mut text = dialogue::Text::new(bytes.clone(), 0x80f0_f0f0, widths);
        let mut glyphs = Vec::new();
        for tick in 0..ticks.min(1 << 14) {
            // WINDOW_CREDIT's alignment 4: the page's bottom on the line
            // (FUN_1403afd90), here drawn centred half a page above it.
            let half = text.page_size().1 / 2;
            glyphs = text.draw(256, line as i32 - half, widths);
            // A subtitle turns its own pages: a page is done once its
            // delays (code 0x14 n, n game frames) have run out, and the
            // next page (after 0x10) starts. tt 13610 "...remember me this
            // time?{14 d3 00}{10}I'm SO FLATTERED." shows its second page
            // 211 game frames in;
            // a page holding only a delay keeps the window empty that long.
            if text.complete && (tick + 1 == ticks || !text.next_page(widths)) {
                break;
            }
        }
        for g in &mut glyphs {
            g.rect = [
                256. + (g.rect[0] - 256.) * scale,
                line + (g.rect[1] - line) * scale,
                256. + (g.rect[2] - 256.) * scale,
                line + (g.rect[3] - line) * scale,
            ];
        }
        out.push(glyphs);
    }
    out
}

#[allow(clippy::too_many_arguments)]
fn compose(
    event: Res<Event>,
    fixed: Res<Time<Fixed>>,
    overlay: Res<Overlay>,
    pause: Res<Pause>,
    mut frame: ResMut<Ui2dFrame>,
    blur: Res<blur::Blur>,
    balloons: Res<stage::Balloons>,
    movie: Res<stage::MovieState>,
    layouts: Res<layout::Layouts>,
) {
    let (Some(_), Some(font_sheet)) = (overlay.scene_sheet, overlay.font_sheet) else {
        return;
    };
    let movie_drawn = stage::compose_movie(&movie, &mut frame);
    // The scene with the SeqBlur feedback pass applied. The scene is the
    // field's frame (cutscene::frame), drawn without a mirror.
    if !movie_drawn {
        let sheet = blur.sheet();
        let [w, h] = frame.sheets[sheet].size;
        // Across the whole view (wider than 16:9 on an ultrawide window).
        let half = frame.view_width() / 2.;
        let (l, r) = (256. - half, 256. + half);
        frame.draws.push((
            sheet,
            vec![data::sprite_sequence::Quad {
                corners: [
                    [l, 0.],
                    [r, 0.],
                    [l, visual::overlay::HEIGHT],
                    [r, visual::overlay::HEIGHT],
                ],
                uv: [0, 0, w as i32, h as i32],
                colors: [[1.; 4]; 4],
                blend: 0,
            }],
        ));
    }
    // The fades and subtitles at the picture's frame, as the actors.
    let f = pacing::drawn_frame(&event, &fixed);
    // Fade layers B and A (no letterbox bars: none are drawn in a scene).
    let fades = &event.timeline.fades;
    let layer = |frame: &mut Ui2dFrame, index: usize| {
        let start = if index == 2 {
            event.timeline.fade_in
        } else {
            0
        };
        if let (Some(c), Some(white)) = (
            screen::layer_colour(fades, index, start, f),
            overlay.white_sheet,
        ) {
            let tone = if c.white { 1. } else { 0. };
            let (l, r) = (-86., 598.);
            frame.draws.push((
                white,
                vec![data::sprite_sequence::Quad {
                    corners: [[l, -1.], [r, -1.], [l, 417.], [r, 417.]],
                    uv: [0, 0, 1, 1],
                    colors: [[tone, tone, tone, c.alpha]; 4],
                    blend: u8::from(c.white).into(),
                }],
            ));
        }
    };
    // SeqLayout's scenes under the fades [I: priority 0x12c0 against the
    // fade layers not traced].
    layout::compose(&layouts, &mut frame);
    layer(&mut frame, 1);
    layer(&mut frame, 0);
    for glyphs in subtitle_glyphs(&event.timeline, &overlay.messages, &overlay.font.widths, f) {
        frame
            .draws
            .push((font_sheet, dialogue::glyph_quads(&glyphs)));
    }
    stage::compose_balloons(&balloons, font_sheet, &mut frame);
    // The pause list (pause.2ld SEQD 0 and the system font).
    if let (Some(menu), Some(art), Some(font_sheet)) =
        (pause.menu.as_ref(), pause.art_sheet, pause.font_sheet)
    {
        let seq = &pause.src.layout.layout.sequences[0];
        let font = field_command_menu::Font {
            widths: &pause.src.font.widths,
            pad: 1,
        };
        let draws = menu.draw(seq, &font);
        for (sheet, quads) in draws.below.into_iter().chain(draws.above) {
            let slot = match sheet {
                SpriteSheet::Art(_) => art,
                SpriteSheet::Font => font_sheet,
                SpriteSheet::Icon => continue,
            };
            frame.draws.push((slot, quads));
        }
    }
    // The event curtain (layer C): the start fade-in and types 6/7.
    layer(&mut frame, 2);
}

#[allow(clippy::too_many_arguments)]
fn finish(
    mut commands: Commands,
    mut event: ResMut<Event>,
    mut time: ResMut<Time<Virtual>>,
    mut exit: MessageWriter<AppExit>,
    mut closed: MessageReader<bevy::window::WindowCloseRequested>,
    audio: Res<Audio>,
    mut pause: ResMut<Pause>,
    mut movie: ResMut<stage::MovieState>,
) {
    // The unattended pause's captures (`--pause-at`).
    if let (Some(dir), Some(k)) = (event.autoplay.clone(), pause.snap.take()) {
        let path = dir.join(format!("event-pause-{k:02}.png"));
        let frame = event.frame;
        event
            .log
            .push(serde_json::json!({"event":"pause_capture","index":k,"frame":frame}));
        commands.spawn(Screenshot::primary_window()).observe(
            move |captured: On<ScreenshotCaptured>| {
                let image = captured
                    .image
                    .clone()
                    .try_into_dynamic()
                    .expect("pause capture");
                let mut file = OpenOptions::new()
                    .write(true)
                    .create_new(true)
                    .open(&path)
                    .expect("new private capture");
                image
                    .write_to(&mut file, image::ImageFormat::Png)
                    .expect("capture encode");
            },
        );
    }
    let music_ready = audio
        .music
        .values()
        .all(|slot| slot.lock().map_or(true, |r| r.is_some()));
    if music_ready {
        event.rendered_frames += 1;
    }
    // The clock starts once the scene has drawn a few frames with its music
    // decoded (the exe's player waits for its loads, FUN_1402cb5d0 and
    // FUN_1401dc340), so the first frames' stalls do not leave the picture
    // behind the sound. An unattended run waits longer, for steady captures.
    let settle = if event.autoplay.is_some() {
        30
    } else {
        START_FRAMES
    };
    if time.is_paused()
        && !event.capture_pending
        && event.rendered_frames >= settle
        && !event.started
    {
        event.started = true;
        time.unpause();
    }
    // (A test faster than real time takes none.)
    if audio::test_pace::on() {
        event.captures_taken = event.captures.len();
    }
    if let Some(dir) = event.autoplay.clone()
        && !event.capture_pending
        && let Some(&at) = event.captures.get(event.captures_taken)
        && event.frame >= at
    {
        event.capture_pending = true;
        time.pause();
        let index = event.captures_taken;
        let path = dir.join(format!("event-{index:02}.png"));
        let frame = event.frame;
        commands.spawn(Screenshot::primary_window()).observe(
            move |captured: On<ScreenshotCaptured>,
                  event: Option<ResMut<Event>>,
                  mut time: ResMut<Time<Virtual>>| {
                // Likewise after the event has handed over.
                let Some(mut event) = event else {
                    return;
                };
                let image = captured
                    .image
                    .clone()
                    .try_into_dynamic()
                    .expect("event capture");
                let mut file = OpenOptions::new()
                    .write(true)
                    .create_new(true)
                    .open(&path)
                    .expect("new private capture");
                image
                    .write_to(&mut file, image::ImageFormat::Png)
                    .expect("capture encode");
                event.capture_pending = false;
                event.captures_taken += 1;
                event
                    .log
                    .push(serde_json::json!({"event":"capture","index":index,"frame":frame}));
                time.unpause();
            },
        );
    }
    // A skipped event takes no more of its captures (their frames never
    // come), so an unattended run ends with it.
    let captures_done = event.captures_taken >= event.captures.len() || event.skipped;
    let window_closed = closed.read().count() > 0;
    if window_closed || (event.finished && (event.autoplay.is_none() || captures_done)) {
        stage::end_movie(&mut movie, &audio);
        for line in event.log.drain(..) {
            println!("{line}");
        }
        let g = &event.given;
        if !window_closed && let Some(config) = &g.then_room {
            let mut room = crate::test_room::RoomOptions::on_save(
                [g.root.clone(), g.manifest.clone(), config.clone()],
                crate::save_files::handoff_path(),
            );
            room.party_notice = g.party_notice;
            room.event_skipped = event.skipped;
            room.story_resume = g.resume;
            crate::save_files::start_part(crate::host::Request::Room(
                crate::host::RoomKind::Room,
                room,
            ));
        }
        if !window_closed && let Some(rows) = g.theater {
            // FUN_1403acde0: "Play all" goes on to the next scene unless the
            // player chose Return to Menu; otherwise the title opens the
            // Theater on the same rows.
            match g.theater_queue.split_first().filter(|_| !event.skipped) {
                Some((scene, rest)) => {
                    crate::save_files::start_part(crate::host::Request::Event(EventOptions {
                        event: Some(scene.clone()),
                        theater: Some(rows),
                        then_title: g.then_title.clone(),
                        theater_queue: rest.to_vec(),
                        ..EventOptions::new(g.root.clone(), g.manifest.clone())
                    }));
                }
                None => event.back_to_title(|t| t.theater_resume = Some(rows)),
            }
        }
        // A movie from the Cutscenes screen: back to that screen.
        if !window_closed && let Some(row) = g.cutscenes {
            event.back_to_title(|t| t.cutscenes_resume = Some(row));
        }
        // The idle demo: back to the title.
        if !window_closed
            && g.theater.is_none()
            && g.cutscenes.is_none()
            && !g.ending
            && g.then_title.is_some()
        {
            event.back_to_title(|_| {});
        }
        // The ending chain (eh20 signal 7 → es programs 51, 58, 60, 61):
        // each event in turn, a skip going on as the field's jump would,
        // then menu mode 0x0F (jump kind 5).
        if !window_closed && g.ending {
            let next = match g.ending_queue.split_first() {
                Some((scene, rest)) => crate::host::Request::Event(EventOptions {
                    event: Some(scene.clone()),
                    ending: true,
                    ending_queue: rest.to_vec(),
                    journal: g.journal,
                    ..EventOptions::new(g.root.clone(), g.manifest.clone())
                }),
                None => {
                    let handoff = crate::save_files::handoff_path();
                    crate::host::Request::Ending(crate::ending::EndingOptions {
                        journal: g.journal.unwrap_or(0),
                        load_image: handoff.is_file().then_some(handoff),
                        ..crate::ending::EndingOptions::new(g.root.clone(), g.manifest.clone())
                    })
                }
            };
            crate::save_files::start_part(next);
        }
        if !window_closed && let Some(config) = &g.then_map {
            crate::save_files::start_part(crate::host::Request::WorldMap(
                crate::world_map::WorldMapOptions {
                    field: Some(config.clone()),
                    load_image: Some(crate::save_files::handoff_path()),
                    ..crate::world_map::WorldMapOptions::new(g.root.clone(), g.manifest.clone())
                },
            ));
        }
        exit.write(AppExit::Success);
    }
}

/// Decodes an event for the host (`crate::host`).
/// What starts an event (the game's scene, or a mod's made scene) and what
/// follows it.
#[derive(Clone, Debug, PartialEq)]
pub struct EventOptions {
    /// The selected source: Steam root and manifest.
    pub root: PathBuf,
    pub manifest: PathBuf,
    /// `--event <world:area:name[:bgm]>` (tt:19:613 when not given), or
    /// `made:<key>`; read as the event decodes.
    pub event: Option<String>,
    /// `--made <key>`: a mod's made scene by name.
    pub made: Option<String>,
    /// `--load-only`: decode and stop.
    pub load_only: bool,
    /// `--demo`: the title's attract demo (es01 program 56), any button skips.
    pub demo: bool,
    /// `--theater`: a Theater scene, and the list's cursors to go back to.
    pub theater: Option<visual::theater::Cursors>,
    /// `--theater-queue`: the scenes "Play all" still has to play.
    pub theater_queue: Vec<String>,
    /// `--cutscenes <row>`: a movie the title's Cutscenes screen started;
    /// the title opens the screen on that row again after it.
    pub cutscenes: Option<usize>,
    /// `--party-save`: a room started the event and handed its save over:
    /// the party, the Drive form and the weapons come from it.
    pub party_save: bool,
    /// `--programs`: the programs of the room the event plays in (map, btl,
    /// evt; -1: the story table's): its objects stand in the scene.
    pub programs: Option<[i16; 3]>,
    /// `--field-kept`: the event plays over the running field (`evtp`
    /// flags bit 0 clear): the room keeps its save points too.
    pub field_kept: bool,
    /// `--ending`: the ending chain, the events still to play
    /// (`--ending-queue`), then the ending screen.
    pub ending: bool,
    pub ending_queue: Vec<String>,
    /// `--journal`: the Journal completion the ending chain carries.
    pub journal: Option<i32>,
    /// `--then-title <config>`: the title follows (the idle demo, a Theater
    /// scene), with the launcher's flow or else this config (empty: the
    /// flow's only).
    pub then_title: Option<PathBuf>,
    /// `--then-room <config>`: the room when a story event ends
    /// (FUN_1403a46e0's target, field side), on the hand-off save.
    pub then_room: Option<PathBuf>,
    /// `--then-map <field config>`: the world map starts after the event (a
    /// jump of kind 4), on the hand-off save.
    pub then_map: Option<PathBuf>,
    /// `--party-notice`: passed on to the room, an event's change of party
    /// (the row before it and its mode).
    pub party_notice: Option<([u8; 4], i16)>,
    /// `--resume`: Sora's place for a room that comes back in place after an
    /// event with no jump (the room's `story_resume`).
    pub resume: Option<([f32; 3], f32, bool)>,
    /// `--autoplay <new-capture-dir>`.
    pub autoplay: Option<PathBuf>,
    /// `--pause-at <frame>`: the unattended pause.
    pub pause_at: Option<f32>,
    /// `--bg-mask <hex>`: the map's background groups shown at the start.
    pub bg_mask: Option<u64>,
    /// `--captures f1,f2,...`: the unattended run's capture frames (the
    /// scene's own list when not given).
    pub captures: Option<Vec<f32>>,
}

impl EventOptions {
    /// An event of this source with nothing else set (tt:19:613).
    pub fn new(root: PathBuf, manifest: PathBuf) -> Self {
        Self {
            root,
            manifest,
            event: None,
            made: None,
            load_only: false,
            demo: false,
            theater: None,
            theater_queue: Vec::new(),
            cutscenes: None,
            party_save: false,
            programs: None,
            field_kept: false,
            ending: false,
            ending_queue: Vec::new(),
            journal: None,
            then_title: None,
            then_room: None,
            then_map: None,
            party_notice: None,
            resume: None,
            autoplay: None,
            pause_at: None,
            bg_mask: None,
            captures: None,
        }
    }

    /// `event`'s command line: `<Steam-root> <manifest>` and options.
    pub fn from_args(args: &[PathBuf]) -> Result<Self, String> {
        let [root, manifest, flags @ ..] = args else {
            return Err("usage: kh2fm event <Steam-root> <manifest> [--event tt:19:613] [--load-only] [--bg-mask <hex>] [--autoplay <new-capture-dir> [--pause-at <frame>]] [--captures f1,f2,...] [--then-room <config>]".into());
        };
        let mut o = Self::new(root.clone(), manifest.clone());
        o.add_flags(flags)?;
        Ok(o)
    }

    /// The options after the two paths (a later one wins).
    pub fn add_flags(&mut self, flags: &[PathBuf]) -> Result<(), String> {
        let text = |v: Option<&PathBuf>, absent: &str| -> Result<String, String> {
            v.and_then(|v| v.to_str())
                .map(str::to_owned)
                .ok_or_else(|| absent.to_owned())
        };
        let queue = |v: Option<&PathBuf>| -> Vec<String> {
            v.and_then(|v| v.to_str())
                .map(|q| q.split('|').map(str::to_owned).collect())
                .unwrap_or_default()
        };
        let mut options = flags.iter();
        while let Some(option) = options.next() {
            match option.to_str() {
                Some("--load-only") => self.load_only = true,
                Some("--demo") => self.demo = true,
                Some("--theater") => {
                    let rows = text(options.next(), "theater rows absent")?;
                    self.theater = Some(
                        crate::theater::parse_cursors(&rows)
                            .ok_or("--theater wants five numbers")?,
                    );
                }
                Some("--cutscenes") => {
                    let row = text(options.next(), "cutscenes row absent")?;
                    self.cutscenes = Some(row.parse().map_err(|_| "--cutscenes wants a row")?);
                }
                Some("--party-save") => self.party_save = true,
                Some("--programs") => {
                    self.programs = options.next().and_then(|v| v.to_str()).and_then(|v| {
                        let mut p = v.split(',').map(|n| n.parse::<i16>().ok());
                        Some([p.next()??, p.next()??, p.next()??])
                    })
                }
                Some("--field-kept") => self.field_kept = true,
                Some("--ending") => self.ending = true,
                Some("--journal") => {
                    let j = text(options.next(), "journal absent")?;
                    self.journal = Some(j.parse().map_err(|_| "--journal wants a number")?);
                }
                Some("--then-title") => {
                    self.then_title = options.next().filter(|v| v.to_str().is_some()).cloned()
                }
                Some("--ending-queue") => self.ending_queue = queue(options.next()),
                Some("--theater-queue") => self.theater_queue = queue(options.next()),
                Some("--autoplay") => self.autoplay = options.next().cloned(),
                Some("--then-room") => {
                    self.then_room = Some(options.next().cloned().ok_or("room config absent")?)
                }
                Some("--party-notice") => {
                    self.party_notice = options.next().and_then(|v| {
                        crate::test_room::party_room::parse_notice(&v.to_string_lossy())
                    })
                }
                Some("--resume") => {
                    self.resume = options.next().and_then(|v| {
                        crate::test_room::story_events::parse_resume(&v.to_string_lossy())
                    })
                }
                Some("--then-map") => {
                    self.then_map = Some(options.next().cloned().ok_or("field config absent")?)
                }
                Some("--pause-at") => {
                    let at = text(options.next(), "pause frame absent")?;
                    self.pause_at = Some(at.parse::<f32>().map_err(|e| e.to_string())?);
                }
                Some("--bg-mask") => {
                    let value = text(options.next(), "bg mask absent")?;
                    self.bg_mask = Some(
                        u64::from_str_radix(value.trim_start_matches("0x"), 16)
                            .map_err(|e| e.to_string())?,
                    );
                }
                Some("--captures") => {
                    self.captures = Some(
                        text(options.next(), "captures absent")?
                            .split(',')
                            .map(|v| v.parse::<f32>())
                            .collect::<Result<_, _>>()
                            .map_err(|e| e.to_string())?,
                    );
                }
                Some("--event") => self.event = Some(text(options.next(), "event absent")?),
                Some("--made") => self.made = Some(text(options.next(), "made scene absent")?),
                _ => return Err("unknown/duplicate event option".into()),
            }
        }
        Ok(())
    }

    /// Unattended (captures): the window stays behind the owner's.
    pub fn unattended(&self) -> bool {
        self.autoplay.is_some()
    }
}

pub fn prepare(options: EventOptions) -> Result<crate::host::Part, Box<dyn std::error::Error>> {
    // A mod's made scene (`made`): asked for by name, or in place of the
    // game's scene it replaces. None: the game's own scene, as before.
    if let Some(scene) = made::wanted(&options)? {
        return made::prepare(options, scene);
    }
    let id = match &options.event {
        Some(spec) => load::EventId::parse(spec)?,
        None => load::EventId {
            world: "tt".into(),
            area: 19,
            name: "613".into(),
            field_bgm: None,
        },
    };
    let EventOptions {
        load_only,
        demo,
        theater,
        programs,
        field_kept,
        party_save,
        pause_at,
        bg_mask,
        ..
    } = options;
    let autoplay = options.autoplay.clone();
    let bg_mask = bg_mask.unwrap_or(u64::MAX);
    let captures = options.captures.clone().unwrap_or_else(|| {
        vec![
            10., 100., 200., 300., 400., 520., 600., 700., 760., 900., 1000.,
        ]
    });
    let source = Arc::new(ProbeSource::bind_session(&options.root, &options.manifest)?);
    if let Some(dir) = &autoplay {
        source.output_path(&dir.join("event-00.png"))?;
        if !dir.is_dir() || std::fs::read_dir(dir)?.next().is_some() {
            return Err("autoplay capture directory must exist and be empty".into());
        }
    }
    eprintln!("Validating the selected KH2FM source, then decoding the event...");
    let save = party_save
        .then(|| std::fs::read(crate::save_files::handoff_path()).ok())
        .flatten()
        .and_then(|bytes| save::data::SaveData::from_bytes(&bytes).ok());
    let mut loaded = load::load(&source, &id, theater.is_some(), save.as_ref())?;
    println!("{}", loaded.summary);
    // The room's objects the event plays among, when the room that started
    // it named its programs.
    let mut chests = Vec::new();
    if let Some(request) = programs
        && let Some(world) = ::area::progress::world_index(&id.world)
    {
        let objects = crate::area::AreaSource::open(source.clone(), &[])
            .map_err(|e| e.to_string())
            .and_then(|mut area| {
                area.scene_objects(world, id.area, request, save.as_ref())
                    .map_err(|e| e.to_string())
            });
        match objects {
            Ok(mut objects) => {
                // A chest the save has opened stands open.
                for c in &mut objects.chests {
                    let opened = c.bit != 0
                        && save.as_ref().is_some_and(|s| {
                            s.u8_at(save::state::CHESTS + usize::from(c.bit) / 8) >> (c.bit % 8) & 1
                                != 0
                        });
                    c.state = if opened {
                        crate::chests::ChestState::Opened
                    } else {
                        crate::chests::ChestState::Closed
                    };
                }
                // An event that takes the field over removes the room's
                // save points as it starts (`RoomObject`).
                if !field_kept {
                    objects.save_points.clear();
                }
                println!(
                    "{}",
                    serde_json::json!({"event":"event_room_objects","programs":objects.programs,
                    "field_kept":field_kept,
                    "chests":objects.chests.len(),"save_points":objects.save_points.len()})
                );
                loaded.paxes.points = objects.save_points;
                chests = objects.chests;
            }
            Err(e) => eprintln!("The room's objects were not read: {e}"),
        }
    }
    let mut objects_shown: Vec<(f32, bool)> = loaded
        .commands
        .iter()
        .filter_map(|c| match c {
            data::event_script::Command::MapObjects { frame, show } => {
                Some((f32::from(*frame), *show))
            }
            _ => None,
        })
        .collect();
    objects_shown.sort_by(|a, b| a.0.total_cmp(&b.0));
    if load_only {
        return Ok(crate::host::Part::finished());
    }
    let timeline = Timeline::new(&loaded.commands);
    let layouts = layout::Layouts::new(loaded.layouts, &timeline);
    // Atlantica's musicals (events 900..905) run their prompts over the event.
    let musical = id
        .name
        .parse::<u16>()
        .is_ok_and(|n| (900..=905).contains(&n))
        .then(|| musical::load_layout(&source))
        .and_then(|layout| musical::Musical::new(&id.name, &timeline, layout));
    // A movie event (op 0x44): the movie opens with the event.
    let mut movie = stage::MovieState::none();
    movie.demo = demo;
    if let Some(name) = &timeline.screen.movie {
        match crate::movie_player::open(&source, name) {
            Ok(m) => {
                eprintln!("Movie {name}: {:?}", m.format);
                movie.movie = Some(m);
            }
            Err(e) => eprintln!("Movie {name} could not play: {e}"),
        }
    }
    let balloons = stage::Balloons {
        sheet: loaded.window,
        icon_plane: loaded.icons,
        tutorial_colour: loaded.tutorial_colour,
        balloon_colour: loaded.balloon_colour,
        ..Default::default()
    };
    let mut motions_by_actor: HashMap<i16, HashMap<String, Arc<InterpolatedMotion>>> =
        HashMap::new();
    for ((actor, name), m) in loaded.motions {
        motions_by_actor
            .entry(actor)
            .or_default()
            .insert(name, Arc::new(m));
    }
    let mut ranges_by_actor: HashMap<i16, HashMap<String, Vec<load::TextureRange>>> =
        HashMap::new();
    for ((actor, name), r) in loaded.texture_ranges {
        ranges_by_actor.entry(actor).or_default().insert(name, r);
    }
    let mut fades_by_actor: HashMap<i16, Vec<[f32; 4]>> = HashMap::new();
    for c in &loaded.commands {
        if let data::event_script::Command::TextureFade {
            frame,
            actor,
            from,
            to,
            duration,
        } = c
        {
            fades_by_actor.entry(*actor).or_default().push([
                f32::from(*frame),
                *from,
                *to,
                *duration,
            ]);
        }
    }
    for list in fades_by_actor.values_mut() {
        list.sort_by(|a, b| a[0].total_cmp(&b[0]));
    }
    let actors = loaded
        .actors
        .into_iter()
        .map(|a| ActorRuntime {
            foot_ik: loaded
                .commands
                .iter()
                .filter_map(|c| match c {
                    data::event_script::Command::Ik { frame, actor, on } if *actor == a.id => {
                        Some((f32::from(*frame), *on))
                    }
                    _ => None,
                })
                .collect(),
            feet: a.feet,
            light_rigs: loaded
                .commands
                .iter()
                .filter_map(|c| match c {
                    data::event_script::Command::Lights(rigs) => Some(rigs),
                    _ => None,
                })
                .flatten()
                .filter(|r| r.actor == a.id)
                .map(|r| (f32::from(r.start), f32::from(r.end), r.data))
                .collect(),
            texture_fades: fades_by_actor.remove(&a.id).unwrap_or_default(),
            motions: motions_by_actor.remove(&a.id).unwrap_or_default(),
            texture_ranges: ranges_by_actor.remove(&a.id).unwrap_or_default(),
            id: a.id,
            name: a.name,
            model: Arc::new(a.model),
            look_bone: a.look_bone,
            body: a.body,
            root_motion: a.root_motion,
            tilt: a.tilt,
            landing: a.landing.map(|(land, after)| landing::Motions {
                land: Arc::new(land),
                after: after.map(Arc::new),
            }),
        })
        .collect::<Vec<_>>();
    // The look-at records and the actors' look bones (event 0x36).
    let look_setup = serde_json::json!({"event":"look_at_setup",
        "records":timeline.other.iter().filter(|c| matches!(c, data::event_script::Command::LookAt { .. })).count(),
        "bones":actors.iter().map(|a| (a.id, a.look_bone)).collect::<Vec<_>>()});
    let lines: Vec<_> = loaded.voices.iter().collect();
    let voices: HashMap<_, _> = visual::par::map_indexed(lines.len(), |i| {
        let (name, bytes) = lines[i];
        decode_voice(bytes)
            .map(|clip| (name.clone(), clip))
            .map_err(|e| e.to_string())
    })?
    .into_iter()
    .collect();
    let music = loaded
        .music
        .into_iter()
        .map(|(id, bytes)| (id, sound::decode_music_in_background(bytes)))
        .collect();
    let output = match audio::Output::open() {
        Ok(o) => Some(o),
        Err(e) => {
            eprintln!("Sound output unavailable: {e}");
            None
        }
    };
    let mut banks = sound::Banks::default();
    for bytes in std::mem::take(&mut loaded.banks) {
        banks.insert(bytes)?;
    }
    // The ambient bed is a long stream that starts with the event: decoded
    // from now on, off the game's thread, as the room does for its area's.
    if let Some(bed) = loaded.ambient {
        banks.decode_ahead(bed);
    }
    banks.warm_fresh(&[], crate::preload::wanted());
    let effects = sound_cues(&loaded.commands);
    // The event's own sounds are decoded now, on the loading thread: a long
    // scene track decoded on the game's thread as it starts would stall the
    // frame, and the clock would fall behind the sound already playing.
    banks.decode_now(&effects.iter().filter_map(|c| c.play).collect::<Vec<_>>());
    for cue in &effects {
        if let Some(id) = cue.play
            && let Err(e) = banks.request(id)
        {
            eprintln!("Sound {id} failed to decode: {e}");
        }
    }
    // The field track playing as the event starts (slot 0).
    let field_track = id.field_bgm;
    let names: Vec<_> = actors.iter().map(|a| a.name.clone()).collect();
    eprintln!(
        "Event ready ({} actors: {names:?}). Esc pauses (Continue / Skip Scene).",
        actors.len()
    );
    let autoplaying = autoplay.is_some();
    Ok(crate::host::Part::new(
        "Kingdom Hearts II Re:Written (event; rewrite)",
        move |app| {
            app.insert_resource(Event {
                timeline,
                actors,
                chests,
                objects_shown,
                frame: 0.,
                tick: 0,
                finished: false,
                skipped: false,
                voices_started: 0,
                autoplay,
                given: options,
                captures,
                captures_taken: 0,
                capture_pending: false,
                rendered_frames: 0,
                started: false,
                log: vec![look_setup],
            })
            .insert_resource(Audio {
                output,
                voices,
                music,
                music_cues: field_track
                    .into_iter()
                    .flat_map(|bgm| {
                        [
                            MusicCue::Set {
                                frame: i32::MIN,
                                slot: 0,
                                bgm,
                            },
                            MusicCue::Play {
                                frame: i32::MIN,
                                slot: 0,
                                start: 0,
                                end: 0,
                                fade: 0,
                            },
                        ]
                    })
                    .chain(music_cues(&loaded.commands))
                    .collect(),
                music_next: 0,
                music_slots: [BgmSlot::default(); 2],
                field_track,
                field_resumed: false,
                banks,
                effects,
                effects_started: 0,
                effect_slots: HashMap::new(),
                effect_keys: Vec::new(),
                ambient: loaded.ambient,
                ambient_state: AmbientState::Waiting,
                ambient_fade_at: ambient_fade_frame(&loaded.commands),
            })
            .insert_resource(Pause {
                src: loaded.pause,
                menu: None,
                last: None,
                art_sheet: None,
                font_sheet: None,
                at: pause_at.filter(|_| autoplaying),
                ticks: 0,
                snap: None,
            })
            .insert_resource(Overlay {
                font: loaded.font,
                font_sheet: None,
                white_sheet: None,
                scene_sheet: None,
                scene: Handle::default(),
                messages: loaded.messages,
            })
            .insert_resource(fx::Fx::new(
                loaded.paxes,
                loaded.texcommon.map(Arc::new),
                &loaded.commands,
            ))
            .insert_resource(StartupRes(Some(Startup { room: loaded.room })))
            .insert_resource(balloons)
            .insert_resource(layouts)
            .insert_resource(movie)
            .insert_resource(BgGroups {
                initial: bg_mask,
                shown: None,
                fog: None,
                sky: true,
            })
            .insert_resource(collide::Grounds::new(loaded.map_collision, loaded.fall_max))
            .insert_resource(Time::<Fixed>::from_hz(TICK_HZ))
            .insert_resource(ClearColor(Color::BLACK))
            .insert_resource(visual::frame_limit::FrameLimit::new(
                visual::frame_limit::ORIGINAL_FPS,
            ))
            .add_systems(Startup, (setup, stage::setup_movie).chain())
            .add_systems(Startup, musical::setup.after(setup))
            .add_systems(Startup, layout::setup.after(setup))
            .add_systems(
                FixedUpdate,
                (
                    tick,
                    collide::step,
                    layout::tick,
                    musical::tick,
                    stage::rumble,
                )
                    .chain(),
            )
            .add_systems(
                Update,
                (
                    stage::movie_picture,
                    pacing::grounds_ahead,
                    present,
                    room_objects,
                    fx::present,
                    texa::animate,
                    blur::drive,
                    glow_switch,
                    focus_switch,
                    room_animation,
                    resize_scene,
                    compose,
                    musical::compose,
                    finish,
                    pacing::rate,
                )
                    .chain(),
            );
            if let Some(m) = musical {
                app.insert_resource(m);
            }
            // Held until the scene is ready (`finish`); a long frame later
            // on is caught up rather than dropped, so the picture keeps
            // time with the sound.
            app.add_systems(Startup, |mut time: ResMut<Time<Virtual>>| {
                time.pause();
                time.set_max_delta(std::time::Duration::from_secs(MAX_CATCH_UP));
            });
        },
    ))
}

/// Runs this program with its arguments; `interactive` = started from the
/// launcher menu.
pub fn main(args: Vec<PathBuf>, _interactive: bool) -> std::process::ExitCode {
    crate::host::run_program("event", args)
}

/// A model texture on the PC's model sampler (program 11: anisotropic 4),
/// through the remaster picture's mip chain where it has one.
fn model_image(
    levels: &[data::model_inspection_textures::TextureLevel],
    images: &mut Assets<Image>,
) -> Handle<Image> {
    let pixels: Vec<&[u8]> = levels.iter().map(|l| l.pixels_rgba.as_slice()).collect();
    visual::room::mipped_region_image(
        levels[0].width,
        levels[0].height,
        &pixels,
        [false; 2],
        images,
    )
}

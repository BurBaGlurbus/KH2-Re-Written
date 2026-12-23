//! Event effects: the script's SeqEffect records (opcode 0x09) start PAX
//! elements of the effect files ReadEffect loaded, run by `effect`, and
//! this module presents their sprite quads and OMD model draws.
//!
//! Space: effect elements are placed in the script's coordinates (the
//! actors' space; the exe's y-down game space) and the camera pose is the
//! player's. The effect VM runs against a view matrix built from that
//! camera, and the view-space output goes back through the camera into
//! the scene: `effect view (x right, y down, z forward)` to camera local
//! (x right, y up, -z forward), `game (x, y, z)` to scene `(x, -y, -z)`
//! (cutscene::frame).
use super::ActorRuntime;
use super::load::{EffectFiles, EventCrowd, FrameTrigger};
use crate::fx_host::layer_rank;
use crate::fx_host::{Batch, BatchKey, ParsedModel};
use ::effect::{Instance, ModelDraw, Quad, Rng, math::Mat};
use bevy::prelude::*;
use data::{
    event_script::Command,
    object_effect::{Dpd, Pax},
};
use event::{Timeline, event_camera};
use std::{collections::HashMap, sync::Arc};
use visual::effect_draw::{Blend, EffectMaterial, PageCache, TexKey, report_missing};
use visual::effect_mesh::{EffectMesh, EffectMeshes, clear_batches};

/// An instance's draws of one kind with its DPD, PDATA texture mask and
/// layer rank.
type Drawn<T> = (Arc<Dpd>, [u8; 16], i8, Vec<T>);

/// An effect that follows an actor: its bone's matrix (or the actor's own
/// for bone 0x4000) times the element's local transform, every tick.
struct Bind {
    actor: i16,
    bone: i16,
    local: Mat,
}

struct Running {
    instance: Instance,
    dpd: Arc<Dpd>,
    bind: Option<Bind>,
    /// Element flag 0x20000 (instance +0x70 bit 1, FUN_1402c58f0 ->
    /// FUN_1402c4da0): the element's own matrix under the camera's, again
    /// every tick, so it stays in front of the lens. The worlds' title
    /// logos are such elements of the arrival events' own effect files
    /// (`al_event_101.pax` holds Agrabah's).
    camera: Option<Mat>,
}

/// A bone's matrix and the actor's root in scene space.
struct Pose {
    root: Mat4,
    bones: Vec<Mat4>,
}

/// An actor's scene-space pose at `frame`, as the presenter poses it.
fn actor_pose(actors: &[ActorRuntime], timeline: &Timeline, id: i16, frame: f32) -> Option<Pose> {
    let actor = actors.iter().find(|a| a.id == id)?;
    let state = timeline.actor_at(id, frame)?;
    let motion = actor.motions.get(&state.animation.name)?;
    // As the presenter poses it: the record's loop, then the file's own.
    let sample = super::motion_sample(motion, state.animation.motion_frame(state.elapsed));
    // (Only the bones: nothing here reads the vertices.)
    let (matrices, _) = actor
        .model
        .skinning
        .evaluated_matrices(motion, sample)
        .ok()?;
    let bones: Vec<Mat4> = matrices.iter().map(Mat4::from_cols_array_2d).collect();
    if bones.iter().any(|m| !m.is_finite()) {
        return None;
    }
    let root = match state.placement {
        Some(p) => super::frame::actor_transform(p.position, p.rotation, Vec3::ONE).to_matrix(),
        None => Mat4::IDENTITY,
    };
    Some(Pose { root, bones })
}

/// FUN_1403b54f0 for an event actor at `frame`: the point `ratio` of the
/// bone's length along bone `bone`'s x axis (FUN_1403b50f0 gives the bone's
/// matrix and its record's +0x1c length; the y/z flip leaves x alone), in
/// scene space. Bone 0x4000 is the actor's root.
pub(super) fn bone_point(
    actors: &[ActorRuntime],
    timeline: &Timeline,
    id: i16,
    bone: i16,
    frame: f32,
    ratio: f32,
) -> Option<Vec3> {
    let pose = actor_pose(actors, timeline, id, frame)?;
    if bone == 0x4000 {
        return Some(pose.root.transform_point3(Vec3::ZERO));
    }
    let actor = actors.iter().find(|a| a.id == id)?;
    let length = actor
        .model
        .skinning
        .bones
        .get(bone as usize)
        .map_or(0., |b| f32::from_bits(b.transform_bits[3]));
    let m = pose.root * *pose.bones.get(bone as usize)?;
    Some(m.transform_point3(Vec3::X * length * ratio))
}

/// The scene matrix into the effect's y-down game space (scene = (x, -y, -z)).
fn to_game(m: Mat4) -> Mat {
    super::frame::to_world(m).to_cols_array_2d()
}

/// FUN_1402c49d0 (bound instance): the bound matrix times the element's
/// local rotation and translation; scale stays the element's.
fn bound_world(pose: &Pose, bind: &Bind) -> Option<Mat> {
    let m = if bind.bone == 0x4000 {
        pose.root
    } else {
        // FUN_1403b50f0 reads the bone through FUN_1401a7af0, which
        // negates the y and z columns (as the attached actors do).
        let flip = Mat4::from_diagonal(Vec4::new(1., -1., -1., 1.));
        pose.root * *pose.bones.get(bind.bone as usize)? * flip
    };
    Some(::effect::math::mul(&to_game(m), &bind.local))
}

#[derive(Resource)]
pub struct Fx {
    /// ReadEffect id â†’ PAX.
    paxes: HashMap<i16, Arc<Pax>>,
    common: Option<Arc<Dpd>>,
    script: Vec<Command>,
    next: usize,
    /// EffectId â†’ (PaxId, PaxEntryIndex) declared by EndType 4.
    declared: HashMap<i16, (i16, i16)>,
    running: HashMap<i16, Running>,
    /// Effects the actors' motion triggers spawned (no EffectId handle).
    spawned_effects: Vec<Running>,
    /// The map's effect container, its running elements by background
    /// group, and the group mask they were last matched to.
    map: Option<Arc<Pax>>,
    map_effects: Vec<(u8, Running)>,
    map_mask: Option<u64>,
    /// The effect containers of the room's objects (the save points'),
    /// whose elements run among `map_effects` under `OBJECT_GROUP`.
    object_paxes: Vec<Arc<Pax>>,
    /// AttachEffect type 0: EffectId â†’ the actor it is bound to (+0x4c).
    bound: HashMap<i16, i16>,
    /// Actor â†’ PaxId of the container SeqEffect type 5 / 0 gave it
    /// (`obj+0x2a0`), where its motion triggers look elements up.
    containers: HashMap<i16, i16>,
    /// Frame triggers by (actor, animation script path).
    triggers: HashMap<(i16, String), Vec<FrameTrigger>>,
    /// Last motion time seen per (actor, animation start frame).
    trigger_time: HashMap<(i16, i32), f32>,
    rng: Rng,
    models: HashMap<(usize, i16), Option<ParsedModel>>,
    batches: HashMap<BatchKey, Batch>,
    dirty: bool,
    images: PageCache,
    materials: HashMap<BatchKey, Handle<EffectMaterial>>,
    missing: Vec<(usize, u16)>,
    meshes: EffectMeshes<BatchKey>,
    reported: Vec<u32>,
    /// The crowds the event's SeqMob records make (YS::CROWD_EVENT,
    /// YS::CROWD_N_MU060), each shown from its record's frame on.
    crowds: Vec<EventCrowd>,
    /// Tag 200's band through the townspeople (z, frames left).
    waves: Vec<(f32, f32)>,
    pub log: Vec<serde_json::Value>,
}

/// The group `map_effects` keeps a room object's effect under: no
/// background group, so no group change ends it.
const OBJECT_GROUP: u8 = u8::MAX;

/// The event frame a script record waits for.
fn script_frame(c: &Command) -> i16 {
    match c {
        Command::Effect { start, .. } | Command::AttachEffect { start, .. } => *start,
        Command::Tag { frame, .. } => *frame,
        _ => 0,
    }
}

/// The camera's transform and field of view at an event frame (the exe's
/// camera output negates y and z into its y-down world, so the keys as
/// stored are the scene's; cutscene::frame).
pub fn camera_pose(timeline: &Timeline, frame: f32) -> Option<(Transform, f32)> {
    let cut = timeline.cut_at(frame)?;
    let data = timeline.camera(cut.camera)?;
    let seconds = (frame - cut.start as f32).min((cut.end - cut.start) as f32) / super::EVENT_FPS;
    let v = event_camera::view(data, seconds);
    let transform = super::frame::camera(v.eye, v.target, v.roll);
    Some((transform, v.fov.to_radians()))
}

impl Fx {
    pub fn new(files: EffectFiles, common: Option<Arc<Dpd>>, commands: &[Command]) -> Self {
        let mut script: Vec<Command> = commands
            .iter()
            .filter(|c| {
                matches!(
                    c,
                    Command::Effect { .. }
                        | Command::AttachEffect { kind: 0, .. }
                        | Command::Tag { tag: 200, .. }
                )
            })
            .cloned()
            .collect();
        script.sort_by_key(script_frame);
        // A save point's element 1 at its place, from the start (as the
        // field starts it when the area loads, FUN_140418e30).
        let mut object_paxes: Vec<Arc<Pax>> = Vec::new();
        let mut object_effects = Vec::new();
        for (at, pax) in &files.points {
            let started = pax.elements.iter().find(|e| e.id == 1).and_then(|element| {
                let dpx = pax.effect(element.effect_number)?;
                let dpd = pax.dpds.get(dpx.dpd)?.clone();
                let local = ::effect::instance_matrix([at.x, -at.y, -at.z], [0.; 3], element.scale);
                let instance = Instance::new(dpd.clone(), dpx.pdata, local, element.start_wait)?;
                Some(Running {
                    instance,
                    dpd,
                    bind: None,
                    camera: None,
                })
            });
            if let Some(running) = started {
                object_effects.push((OBJECT_GROUP, running));
            }
            if !object_paxes.iter().any(|p| Arc::ptr_eq(p, pax)) {
                object_paxes.push(pax.clone());
            }
        }
        Fx {
            paxes: files.paxes.into_iter().collect(),
            common,
            script,
            next: 0,
            declared: HashMap::new(),
            running: HashMap::new(),
            spawned_effects: Vec::new(),
            map: files.map,
            map_effects: object_effects,
            map_mask: None,
            object_paxes,
            bound: HashMap::new(),
            containers: HashMap::new(),
            triggers: files.triggers,
            trigger_time: HashMap::new(),
            rng: Rng::default(),
            models: HashMap::new(),
            batches: HashMap::new(),
            dirty: false,
            images: PageCache::default(),
            missing: Vec::new(),
            materials: HashMap::new(),
            meshes: EffectMeshes::default(),
            reported: Vec::new(),
            crowds: files.crowds,
            waves: Vec::new(),
            log: Vec::new(),
        }
    }

    /// Starts element `entry` of PAX `pax_id` (FUN_1402c6b30): at its own
    /// placement, or following `actor` when the element has the Bind flag.
    fn start_element(
        &self,
        pax_id: i16,
        entry: u16,
        actor: Option<i16>,
        frame: f32,
        label: serde_json::Value,
    ) -> Option<(Running, serde_json::Value)> {
        let pax = self.paxes.get(&pax_id)?.clone();
        let element = pax.by_id(entry)?;
        let dpx = pax.effect(element.effect_number)?;
        let local = ::effect::instance_matrix(element.translation, element.rotation, element.scale);
        // Flag 0x20000 puts the element under the camera (FUN_1402c58f0
        // tests it before the actor binding, so it wins over flag 1).
        let camera = (element.flags & 0x20000 != 0).then_some(local);
        let bind = match actor {
            Some(actor) if camera.is_none() && element.flags & 1 != 0 => Some(Bind {
                actor,
                bone: element.bone,
                local,
            }),
            _ => None,
        };
        // A bound element waits one extra tick (DAT_1406239f8, 0.1).
        let wait = element.start_wait + if bind.is_some() { 0.1 } else { 0. };
        let dpd = pax.dpds[dpx.dpd].clone();
        let instance = Instance::new(dpd.clone(), dpx.pdata, local, wait)?;
        let log = serde_json::json!({"event":"effect_start","frame":frame,
            "element":entry,"dpd":dpx.dpd,"pdata":dpx.pdata,"bound":bind.is_some(),
            "bone":element.bone,"position":element.translation,"camera":camera.is_some(),
            "source":label});
        Some((
            Running {
                instance,
                dpd,
                bind,
                camera,
            },
            log,
        ))
    }

    fn run(&mut self, command: &Command, frame: f32) {
        let (effect, pax, pax_entry, end_type, fade) = match *command {
            // Type 0 binds the record `actor` (EffectId) to actor `attach`
            // (FUN_1402d07d0; the bone is unused).
            Command::AttachEffect {
                attach,
                actor,
                kind: 0,
                ..
            } => {
                self.bound.insert(actor, attach);
                return;
            }
            // Tag 200 (FUN_1402dbd40): the band task through the townspeople.
            Command::Tag { tag: 200, .. } => {
                self.waves
                    .push((enemy::crowd::WAVE_START_Z, enemy::crowd::WAVE_FRAMES));
                self.log
                    .push(serde_json::json!({"event":"event_crowd_wave","frame":frame}));
                return;
            }
            Command::Effect {
                effect,
                pax,
                pax_entry,
                end_type,
                fade,
                ..
            } => (effect, pax, pax_entry, end_type, fade),
            _ => return,
        };
        match end_type {
            // Declare the record.
            4 => {
                self.declared.insert(effect, (pax, pax_entry));
            }
            // Start (FUN_1402d9340) or container re-bind only (type 5,
            // FUN_1402d92a0): both point the bound actor's `obj+0x2a0` at
            // the record's container, where its motion triggers look up
            // elements.
            0 | 5 => {
                let Some(&(pax_id, entry)) = self.declared.get(&effect) else {
                    return;
                };
                let actor = self.bound.get(&effect).copied();
                if let Some(actor) = actor {
                    self.containers.insert(actor, pax_id);
                }
                if end_type == 5 {
                    return;
                }
                let label = serde_json::json!({"seq_effect":effect});
                if let Some((running, log)) =
                    self.start_element(pax_id, entry as u16, actor, frame, label)
                {
                    let mut log = log;
                    log["effect"] = effect.into();
                    self.log.push(log);
                    self.running.insert(effect, running);
                }
            }
            // Stop only if the effect loops.
            1 => {
                if self
                    .running
                    .get(&effect)
                    .is_some_and(|r| r.instance.looping())
                {
                    self.running.remove(&effect);
                }
            }
            // Release: a looping effect ends once its parts are gone.
            2 => {
                if let Some(r) = self.running.get_mut(&effect) {
                    r.instance.release();
                }
            }
            // Fade out over FadeFrame (immediate stop when not positive).
            3 => {
                if fade > 0 {
                    if let Some(r) = self.running.get_mut(&effect) {
                        r.instance.fade_out(fade as f32);
                    }
                } else {
                    self.running.remove(&effect);
                }
            }
            // Stop unconditionally (FadeFrame is ignored).
            6 => {
                self.running.remove(&effect);
            }
            _ => {}
        }
    }

    /// FUN_14040e960 → FUN_14040dd70 case 1: when an actor's motion time
    /// passes a trigger frame, element `parameters[0]` of the container its
    /// SeqEffect type 5 set starts, bound to the actor.
    fn fire_triggers(&mut self, frame: f32, timeline: &Timeline, actors: &[ActorRuntime]) {
        for actor in actors {
            let Some(state) = timeline.actor_at(actor.id, frame) else {
                continue;
            };
            let Some(list) = self.triggers.get(&(actor.id, state.animation.name.clone())) else {
                continue;
            };
            // The controller's time is in 60 Hz ticks (FUN_1403c6740): the
            // trigger frames are compared in those, not in 30 Hz frames.
            let fps = actor
                .motions
                .get(&state.animation.name)
                .and_then(|m| m.frame_window().ok())
                .map_or(30., |w| w.2);
            let to_ticks = 60. / fps;
            let start = state.animation.motion_start as f32 * to_ticks;
            // The record's loop (`Animation::motion_frame`) winds the time
            // back; the triggers from the loop's start fire again then.
            let now = state.animation.motion_frame(state.elapsed) * to_ticks;
            let loop_from = state.animation.loop_start as f32 * to_ticks;
            let key = (actor.id, state.animation.start);
            // The controller starts at the animation's first motion tick.
            let before = self.trigger_time.insert(key, now).unwrap_or(start - 1.);
            let Some(&pax_id) = self.containers.get(&actor.id) else {
                continue;
            };
            let due: Vec<(u8, Vec<i16>, f32)> = list
                .iter()
                .filter(|t| {
                    if now < before {
                        t.frame > loop_from && t.frame <= now
                    } else {
                        t.frame > before && t.frame <= now
                    }
                })
                .map(|t| (t.id, t.parameters.clone(), t.frame))
                .collect();
            for (id, parameters, at) in due {
                if id != 1 {
                    continue;
                }
                let Some(&element) = parameters.first() else {
                    continue;
                };
                let label = serde_json::json!({"trigger":{"actor":actor.id,"motion_frame":at}});
                if let Some((running, log)) =
                    self.start_element(pax_id, element as u16, Some(actor.id), frame, label)
                {
                    self.log.push(log);
                    self.spawned_effects.push(running);
                }
            }
        }
    }

    /// The map's elements follow the background groups (FUN_1402c7010 per
    /// group bit, as `test_room::room_effects::start_map_effects`): a group
    /// that comes on starts its elements, in table order, each at its own
    /// placement; one that goes off loses them [I: at once; the field's
    /// visibility tests and tints are not applied here].
    fn map_groups(&mut self, mask: u64, frame: f32) {
        let before = self.map_mask.unwrap_or(0);
        if self.map_mask == Some(mask) {
            return;
        }
        self.map_mask = Some(mask);
        let Some(pax) = self.map.clone() else {
            return;
        };
        let (mut started, mut ended) = (0usize, 0usize);
        for bit in 0..64u8 {
            let (was, on) = (before >> bit & 1 != 0, mask >> bit & 1 != 0);
            if was && !on {
                let count = self.map_effects.len();
                self.map_effects.retain(|(group, _)| *group != bit);
                ended += count - self.map_effects.len();
            }
            if on && !was {
                for element in pax.elements.iter().filter(|e| e.group == bit) {
                    let Some(dpx) = pax.effect(element.effect_number) else {
                        continue;
                    };
                    let local = ::effect::instance_matrix(
                        element.translation,
                        element.rotation,
                        element.scale,
                    );
                    let dpd = pax.dpds[dpx.dpd].clone();
                    if let Some(instance) =
                        Instance::new(dpd.clone(), dpx.pdata, local, element.start_wait)
                    {
                        self.map_effects.push((
                            bit,
                            Running {
                                instance,
                                dpd,
                                bind: None,
                                camera: None,
                            },
                        ));
                        started += 1;
                    }
                }
            }
        }
        if started + ended > 0 {
            self.log
                .push(serde_json::json!({"event":"map_effects","frame":frame,
                "started":started,"ended":ended,"running":self.map_effects.len(),
                "elements":pax.elements.len()}));
        }
    }

    /// Back to the event's start: nothing declared, bound or running (the
    /// files, the pictures and the meshes stay). For a player that goes
    /// back in time (`super::replay`).
    pub(super) fn rewind(&mut self) {
        self.next = 0;
        self.declared.clear();
        self.running.clear();
        self.spawned_effects.clear();
        self.map_effects.retain(|(group, _)| *group == OBJECT_GROUP);
        self.map_mask = None;
        self.bound.clear();
        self.containers.clear();
        self.trigger_time.clear();
        self.rng = Rng::default();
        self.waves.clear();
        for c in &mut self.crowds {
            if let Some((at, yaw, members)) = c.placements.first() {
                c.at = *at;
                c.yaw = *yaw;
                c.members = members.clone();
            }
            c.shown = false;
            c.standing = false;
        }
        clear_batches(&mut self.batches);
        self.dirty = true;
    }

    /// One 60 Hz tick: due script records and motion triggers, then every
    /// instance one game frame, converted to scene-space triangles.
    pub(super) fn step(
        &mut self,
        frame: f32,
        timeline: &Timeline,
        actors: &[ActorRuntime],
        bg_mask: u64,
    ) {
        self.step_seen(frame, timeline, actors, bg_mask, None);
    }

    /// `step` seen through `camera` instead of the event's own (a viewer
    /// that looks at the scene from elsewhere, `super::replay`).
    pub(super) fn step_seen(
        &mut self,
        frame: f32,
        timeline: &Timeline,
        actors: &[ActorRuntime],
        bg_mask: u64,
        camera: Option<Transform>,
    ) {
        self.map_groups(bg_mask, frame);
        while let Some(c) = self.script.get(self.next).cloned() {
            if script_frame(&c) as f32 > frame {
                break;
            }
            self.next += 1;
            self.run(&c, frame);
        }
        self.fire_triggers(frame, timeline, actors);
        clear_batches(&mut self.batches);
        self.dirty = true;
        let Some(cam) = camera.or_else(|| camera_pose(timeline, frame).map(|c| c.0)) else {
            return;
        };
        let to_scene =
            Mat4::from_scale_rotation_translation(Vec3::ONE, cam.rotation, cam.translation)
                * Mat4::from_diagonal(Vec4::new(1., -1., -1., 1.));
        let view_m = Mat4::from_diagonal(Vec4::new(1., -1., -1., 1.))
            * Mat4::from_scale_rotation_translation(Vec3::ONE, cam.rotation, cam.translation)
                .inverse()
            * Mat4::from_diagonal(Vec4::new(1., -1., -1., 1.));
        let view: Mat = view_m.to_cols_array_2d();
        // Camera elements (flag 0x20000, FUN_1402c4da0): the camera's
        // matrix in the effect's game space times the element's own.
        let camera_m: Mat = view_m.inverse().to_cols_array_2d();
        for r in self
            .running
            .values_mut()
            .chain(self.spawned_effects.iter_mut())
        {
            if let Some(local) = &r.camera {
                r.instance.world = ::effect::math::mul(&camera_m, local);
            }
        }
        // Bound instances follow their actor's bone this tick.
        let mut poses: HashMap<i16, Option<Pose>> = HashMap::new();
        for r in self
            .running
            .values_mut()
            .chain(self.spawned_effects.iter_mut())
        {
            let Some(bind) = &r.bind else {
                continue;
            };
            let pose = poses
                .entry(bind.actor)
                .or_insert_with(|| actor_pose(actors, timeline, bind.actor, frame));
            if let Some(world) = pose.as_ref().and_then(|p| bound_world(p, bind)) {
                r.instance.world = world;
            }
        }
        let mut quads: Vec<Drawn<Quad>> = Vec::new();
        let mut draws: Vec<Drawn<ModelDraw>> = Vec::new();
        let mut finished = Vec::new();
        let ids: Vec<i16> = self.running.keys().copied().collect();
        let mut step_one = |r: &mut Running, id: i16, rng: &mut Rng| -> bool {
            let q = r.instance.frame(&view, rng);
            for &kind in &r.instance.unsupported {
                if !self.reported.contains(&kind) {
                    self.reported.push(kind);
                    self.log
                        .push(serde_json::json!({"event":"effect_unsupported",
                        "program":kind,"effect":id}));
                }
            }
            // An instance that runs a program this translation lacks is
            // stepped (so its timing holds) but not shown: a partial
            // effect would misrepresent the original.
            let complete = r.instance.unsupported.is_empty();
            let d = std::mem::take(&mut r.instance.model_draws);
            let layer = layer_rank(r.instance.layer());
            let mask = r.instance.use_texture();
            if complete && !q.is_empty() {
                quads.push((r.dpd.clone(), mask, layer, q));
            }
            if complete && !d.is_empty() {
                draws.push((r.dpd.clone(), mask, layer, d));
            }
            r.instance.finished()
        };
        for id in ids {
            let Some(r) = self.running.get_mut(&id) else {
                continue;
            };
            if step_one(r, id, &mut self.rng) {
                finished.push(id);
            }
        }
        for id in finished {
            self.running.remove(&id);
        }
        let mut alive = Vec::new();
        for mut r in std::mem::take(&mut self.spawned_effects) {
            if !step_one(&mut r, -1, &mut self.rng) {
                alive.push(r);
            }
        }
        self.spawned_effects = alive;
        let mut alive = Vec::new();
        for (group, mut r) in std::mem::take(&mut self.map_effects) {
            if !step_one(&mut r, -2, &mut self.rng) {
                alive.push((group, r));
            }
        }
        self.map_effects = alive;
        // Each crowd stands from its SeqMob to the SeqLeave on its actor; a
        // crowd made again takes that make's fresh places (crowd_shots.rs).
        for c in &mut self.crowds {
            let span = super::crowd_shots::span_at(&c.spans, frame);
            if let Some(k) = span
                && !c.standing
                && c.shown
                && let Some((at, yaw, members)) = super::crowd_shots::made(&c.placements, k)
            {
                c.at = *at;
                c.yaw = *yaw;
                c.members = members.clone();
                self.log.push(
                    serde_json::json!({"event":"event_crowd_made","actor":c.actor,
                    "frame":frame,"span":k,"members":c.members.len(),
                    "first":c.members.first().map(|m| m.position)}),
                );
            }
            c.standing = span.is_some();
        }
        // The event crowds' pools (FUN_140412b90): each record follows its
        // object (FUN_14041f100) and is a point of the object's own program
        // 203 groups (FUN_140412450 → FUN_1404d7ed0), as the field's crowds.
        // Tag 200's task (FUN_1402dbc80), once a frame: the band, then its
        // step and its time.
        for (z, left) in &mut self.waves {
            for c in self
                .crowds
                .iter_mut()
                .filter(|c| c.object == enemy::crowd::N_MU060_OBJECT && c.standing)
            {
                enemy::crowd::wave(&mut c.members, *z);
            }
            *z -= enemy::crowd::WAVE_STEP;
            *left -= 1.;
        }
        if self.waves.iter().any(|w| w.1 < 0.) {
            let turned: usize = self
                .crowds
                .iter()
                .map(|c| {
                    c.members
                        .iter()
                        .filter(|m| m.sprite != m.kind.group)
                        .count()
                })
                .sum();
            self.log.push(
                serde_json::json!({"event":"event_crowd_wave_end","frame":frame,"turned":turned}),
            );
        }
        self.waves.retain(|w| w.1 >= 0.);
        // FUN_1404d7ed0's depth rule: a group whose +0xb byte is 0xff writes
        // depth (all six of the townspeople's groups do).
        let mut depth_quads = Vec::new();
        for c in &mut self.crowds {
            if !c.standing {
                continue;
            }
            let (mut list, mut deep) = (Vec::new(), Vec::new());
            for m in &mut c.members {
                enemy::crowd::event_follow(m, c.at, c.yaw);
                if m.alpha == 0 {
                    continue;
                }
                // The point's group is the record's own (+0x14), which tag
                // 200 moves on, not its kind's.
                let Some((at, next)) = c.sprites.point_frame(m.sprite, m.frame, self.rng.unit())
                else {
                    continue;
                };
                m.frame = next;
                let p = m.position;
                let v = ::effect::math::apply(&view, [p[0], p[1], p[2], 1.]);
                let sink = if c.sprites.writes_depth(m.sprite) {
                    &mut deep
                } else {
                    &mut list
                };
                sink.extend(
                    c.sprites
                        .quads(&c.dpd, m.sprite, at, [v[0], v[1], v[2]], m.alpha),
                );
            }
            if !c.shown {
                c.shown = true;
                self.log
                    .push(serde_json::json!({"event":"event_crowd","actor":c.actor,
                    "frame":frame,"made":c.frame,"spans":c.spans.len(),"members":c.members.len(),"quads":list.len() + deep.len(),
                    "at":c.at,"first":c.members.first().map(|m| m.position),
                    "draw_flags":c.sprites.flags,"depth_writers":c.sprites.depth_writers()}));
            }
            if !list.is_empty() {
                quads.push((c.dpd.clone(), [0xff; 16], 0, list));
            }
            if !deep.is_empty() {
                depth_quads.push((c.dpd.clone(), [0xff; 16], 0, deep));
            }
        }
        visual::refraction::publish(
            visual::refraction::Host::Effects,
            to_scene,
            self.running
                .values()
                .chain(&self.spawned_effects)
                .chain(self.map_effects.iter().map(|(_, r)| r))
                .map(|r| &r.instance),
        );
        let scene = |p: [f32; 3]| to_scene.transform_point3(Vec3::from_array(p)).to_array();
        let lists = quads.into_iter().map(|d| (d, false));
        for ((dpd, mask, layer, list), depth_write) in
            lists.chain(depth_quads.into_iter().map(|d| (d, true)))
        {
            for q in list {
                let Some(key) = TexKey::pick(&dpd, &mask, self.common.as_ref(), q.tex0) else {
                    let at = Arc::as_ptr(&dpd) as usize;
                    report_missing(&mut self.missing, at, q.tex0, "cutscene sprite");
                    continue;
                };
                let size = key.size();
                let blend = Blend::of(q.blend);
                let batch = self
                    .batches
                    .entry(BatchKey {
                        texture: Some(key),
                        blend,
                        repeat: true,
                        layer,
                        depth_write,
                    })
                    .or_default();
                let grade = |c: [f32; 4]| c.map(|v| v.clamp(0., 1.99));
                for i in [0, 1, 2, 0, 2, 3] {
                    let colour = grade(q.corner_colours.map_or(q.colour, |c| c[i]));
                    batch.positions.push(scene(q.corners[i]));
                    batch
                        .uvs
                        .push([q.uv[i][0] / size[0] as f32, q.uv[i][1] / size[1] as f32]);
                    batch.colors.push(colour);
                }
            }
        }
        for (dpd, mask, layer, list) in draws {
            for d in list {
                self.model(&dpd, &mask, &d, layer, &scene);
            }
        }
    }

    fn model(
        &mut self,
        dpd: &Arc<Dpd>,
        mask: &[u8; 16],
        d: &ModelDraw,
        layer: i8,
        scene: &impl Fn([f32; 3]) -> [f32; 3],
    ) {
        let target = crate::fx_host::ModelTarget {
            models: &mut self.models,
            batches: &mut self.batches,
            missing: &mut self.missing,
            common: self.common.as_ref(),
            label: "cutscene model",
        };
        crate::fx_host::model(target, dpd, mask, d, layer, scene);
    }

    fn image(&mut self, key: TexKey, repeat: bool, images: &mut Assets<Image>) -> Handle<Image> {
        // The DPD whose pointer the key holds is a running instance's, a
        // loaded file's or the common one.
        let dpd = self
            .running
            .values()
            .map(|r| &r.dpd)
            .chain(self.paxes.values().flat_map(|p| p.dpds.iter()))
            .chain(self.map.iter().flat_map(|p| p.dpds.iter()))
            .chain(self.object_paxes.iter().flat_map(|p| p.dpds.iter()))
            .chain(self.crowds.iter().map(|c| &c.dpd))
            .chain(self.common.as_ref())
            .find(|d| Arc::as_ptr(d) as usize == key.dpd)
            .cloned();
        self.images.image(key, repeat, images, || dpd.as_deref())
    }
}

/// Puts a tick's new geometry on the batches' meshes (kept between ticks,
/// see [`EffectMeshes`]).
pub fn present(
    mut commands: Commands,
    mut fx: ResMut<Fx>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<EffectMaterial>>,
    mut images: ResMut<Assets<Image>>,
    mut seen: Query<&mut Visibility, With<EffectMesh>>,
) {
    present_under(
        &mut commands,
        &mut fx,
        None,
        &mut meshes,
        &mut materials,
        &mut images,
        &mut seen,
    );
}

/// `present` with the meshes made under `parent` (none: at the top).
pub(super) fn present_under(
    commands: &mut Commands,
    fx: &mut Fx,
    parent: Option<Entity>,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<EffectMaterial>,
    images: &mut Assets<Image>,
    seen: &mut Query<&mut Visibility, With<EffectMesh>>,
) {
    if !fx.dirty {
        return;
    }
    fx.dirty = false;
    fx.meshes.begin();
    let batches = std::mem::take(&mut fx.batches);
    for (key, batch) in &batches {
        if batch.is_empty() || fx.meshes.show(key, batch, meshes, seen) {
            continue;
        }
        let material = match fx.materials.get(key) {
            Some(m) => m.clone(),
            None => {
                let texture = key.texture.map(|t| fx.image(t, key.repeat, images));
                let m = materials.add(
                    EffectMaterial::new(key.blend, texture, key.layer as f32 * 500., true)
                        .writing_depth(key.depth_write),
                );
                fx.materials.insert(*key, m.clone());
                m
            }
        };
        fx.meshes
            .spawn(*key, batch, material, parent, commands, meshes);
    }
    fx.batches = batches;
    fx.meshes.finish(commands, seen);
}

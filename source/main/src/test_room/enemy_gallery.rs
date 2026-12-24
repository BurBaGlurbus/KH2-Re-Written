//! Source-slot inspection actors and explicitly enabled source-bound combat:
//! loading a motion does not qualify its installed action or event semantics.
//! Only live kinds and one decoded motion per actor are retained; poses are
//! evaluated on demand rather than expanding entire motion sets into frames.
use super::{
    AreaRes, SceneRoot,
    enemy_battle::SpawnRules,
    enemy_catalog::{Catalog, Kind},
    spawn_model, spawn_skinned_model,
};
use bevy::ecs::system::SystemParam;
use bevy::prelude::*;
use data::{model_pose::ModelPose, motion, motion_eval, probe_source::ProbeSource};
use std::sync::Arc;
use visual::area_fog::{AddFogged, FogMaterial};

/// How many actors the gallery holds at once. [rewrite design: the engine's
/// object list has no such cap; 64 fits the final ride's last phase, its
/// gauge enemies beside the 20 EH_G_EX120 each napalm makes (#171)]
pub const MAX_ACTORS: usize = 64;
/// The playback speeds the preview steps through.
pub const SPEEDS: [f32; 9] = [0.1, 0.25, 0.5, 0.75, 1., 1.5, 2., 3., 4.];
/// Requests waiting for the next spawn step: an area's whole placement
/// (up to [MAX_ACTORS] summons) and the fights they start. At 32, mu01's
/// thirty props left the last three of MU01_MS102's five Shadows out.
const MAX_PENDING: usize = 2 * MAX_ACTORS;

#[derive(Component)]
pub struct GalleryRoot(pub u64);

#[derive(Component)]
pub struct GalleryPart {
    /// The colour and alpha last given to the part's material.
    shown: [f32; 4],
    /// The stealth colour last given to it (w 0 when not stealth).
    stealth: Vec4,
    actor: u64,
    ordinal: usize,
    revision: u64,
}

/// The bone lines drawn over (or instead of) an actor's model.
#[derive(Component)]
pub struct GallerySkeleton {
    actor: u64,
    /// The pose revision the lines show; `u64::MAX` until first drawn.
    revision: u64,
}

/// What the preview draws besides the model.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PreviewOverlays {
    /// Bone lines, joint to parent joint.
    pub skeleton: bool,
    /// The model's meshes are hidden, so the skeleton shows alone.
    pub hide_model: bool,
}

pub struct GalleryActor {
    /// Drawn for this object of the actor that made it (its maker, its id).
    pub made: Option<(u64, u32)>,
    /// A made object's alpha and whether it is hidden.
    pub made_shown: (f32, bool),
    /// Its motion's blend runs.
    pub made_blending: bool,
    /// Made by another object's script (`made` before its fight starts).
    pub script_made: bool,
    pub battle: Option<super::enemy_battle::BattleActor>,
    pub id: u64,
    pub entry: usize,
    pub kind: Arc<Kind>,
    pub position: Vec3,
    pub yaw: f32,
    pub motion_choice: Option<usize>,
    /// Source key time, not an inferred simulation/action frame.
    pub frame: f32,
    /// Where each bone's joint sits in model space (root motion removed
    /// when `apply_root` is off), for the skeleton overlay.
    pub joints: Vec<Vec3>,
    pub paused: bool,
    pub looping: bool,
    pub rate: f32,
    pub apply_root: bool,
    pub error: Option<String>,
    root: Entity,
    selected_motion: Option<Arc<motion::SelectedMotion>>,
    timeline: Option<Timeline>,
    /// The shown vertices (empty when skinned on the GPU).
    pose: Vec<Vec3>,
    /// The shown bone matrices in the root's space.
    matrices: Vec<Mat4>,
    /// The model is skinned on the GPU (visual::skin): its root holds the
    /// matrices and its vertices are not posed on the CPU.
    gpu: bool,
    dirty: bool,
    revision: u64,
    /// Optional source-resolved idle after a one-shot appearance preview.
    preview_idle: Option<usize>,
    /// The joints last shown (root motion taken out) with the IK chains a
    /// blend from them re-solves (none when they were a blend), and the
    /// pose a running blend started from with the motion serial it belongs
    /// to.
    shown_joints: Vec<motion_eval::World>,
    shown_chains: Snapshot,
    blend_from: Option<(u64, Vec<motion_eval::World>, Snapshot)>,
    /// The motion serial of the shown battle pose.
    shown_serial: Option<u64>,
    /// The spawn record serial an area placed it with (0: summoned by hand).
    pub spawn_serial: u16,
    /// [Rewrite design, KHC-066's] The other player (by slot) this actor
    /// goes after in place of this game's Sora; None: this game's Sora, as
    /// the game does. Only the party host's game sets it.
    pub chase_slot: Option<u8>,
    pub chase_since: u64,
    /// [Rewrite design] It is that player's (None: this game's Sora's) until
    /// this tick: he took a command of its (`shared_commands`).
    pub pin: Option<(Option<u8>, u64)>,
    /// [Rewrite design] The player its script asked things of last, and what
    /// they left on for him (`boss::requests`).
    pub asked: Option<(Option<u8>, super::shared_commands::LeftOn)>,
    /// [Rewrite design] A party guest's drawn copy of one of the host's
    /// enemies: the shapes the host's game lets a Sora lock onto and its
    /// HP, from the host's newest message (`shared_enemies::follow`).
    pub drawn_lock: Option<super::shared_enemies::DrawnLock>,
    /// [Rewrite design] The same copy as this game's Sora's blows meet it
    /// (`enemy_battle_hits::drawn_takes_hit`).
    pub drawn_fight: Option<super::shared_fight::DrawnFight>,
    /// The spawn record's arguments 1 and 2 (entity +0x20, +0x24), which the
    /// object's unit arguments 1 and 2 hold (FUN_1403b3080).
    pub spawn_args: [i32; 2],
    /// The spawn record's byte +0x31 by world (FUN_1403b3080).
    pub spawn_carried: super::enemy_script::Carried,
    /// [Rewrite debug] The debug menu's spawn options (its fight takes them).
    pub rules: SpawnRules,
    /// Another player's game ran it until now (its fight's first tick takes
    /// it, `enemy_battle::tick`).
    pub resume: Option<Resume>,
}

/// A motion's playable range, in source key frames.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Timeline {
    /// First playable key frame (can be negative).
    pub start: f32,
    /// Last playable key frame.
    pub end: f32,
    /// Key frames per second.
    pub fps: f32,
    /// Where a looping motion jumps back to after `end`.
    pub loop_start: f32,
}

impl GalleryActor {
    /// The loaded motion's playable range, if a motion is loaded.
    pub fn timeline(&self) -> Option<Timeline> {
        self.timeline
    }

    /// The bones as shown (a copy drawn for another player's game, whose
    /// place carries its root), for its collision meshes.
    pub fn drawn_bones(&self) -> super::enemy_combat::ActorBones {
        super::enemy_combat::ActorBones {
            matrices: Arc::new(self.matrices.clone()),
            removed_root: Vec3::ZERO,
        }
    }

    /// The pose this tick shows; with `measure`, how far a motion switch
    /// moved it.
    pub fn battle_pose(
        &mut self,
        choice: usize,
        key: f32,
        forward_kinematics_only: bool,
        measure: bool,
    ) -> Result<Option<f32>, String> {
        let battle = self.battle.as_ref().ok_or("battle absent")?;
        let motion = battle.motion.clone();
        // `KH2RW_ENEMY_NO_BLEND` shows the held start frame instead, for
        // comparison runs.
        let weight = battle
            .brain
            .blend_weight()
            .filter(|_| !visual::env::is_set("KH2RW_ENEMY_NO_BLEND"));
        let serial = battle.brain.serial();
        let turned = battle.turns_with_root();
        let sampled = self.blended(
            &motion,
            key,
            (serial, weight),
            turned,
            forward_kinematics_only,
        )?;
        // How far the shown pose moved on a motion switch (the farthest
        // vertex), for the unattended logs.
        let jump = if !measure || self.shown_serial == Some(serial) {
            None
        } else if self.gpu {
            // Only on a switch: both poses' vertices, for the log.
            let skin = |m: &[Mat4]| {
                let m: Vec<_> = m.iter().map(Mat4::to_cols_array_2d).collect();
                self.kind.model.skinning.positions_with(&m).ok()
            };
            skin(&self.matrices)
                .zip(skin(&sampled.matrices))
                .filter(|(a, b)| a.len() == b.len())
                .map(|(a, b)| {
                    a.iter()
                        .zip(&b)
                        .map(|(a, b)| Vec3::from_array(*a).distance(Vec3::from_array(*b)))
                        .fold(0f32, f32::max)
                })
        } else {
            (self.pose.len() == sampled.points.len()).then(|| {
                self.pose
                    .iter()
                    .zip(&sampled.points)
                    .map(|(a, b)| a.distance(*b))
                    .fold(0f32, f32::max)
            })
        };
        self.shown_serial = Some(serial);
        self.pose = sampled.points;
        self.matrices = sampled.matrices;
        self.joints = sampled.joints;
        self.motion_choice = Some(choice);
        self.selected_motion = Some(motion);
        self.frame = key;
        self.revision += 1;
        self.dirty = false;
        Ok(jump)
    }

    /// The pose of `motion` at source key `key`, blended from the one shown
    /// before while the motion's blend runs (its serial, and its share).
    fn blended(
        &mut self,
        motion: &Arc<motion::SelectedMotion>,
        key: f32,
        (serial, weight): (u64, Option<f32>),
        turned: bool,
        forward_kinematics_only: bool,
    ) -> Result<Sampled, String> {
        if forward_kinematics_only {
            self.shown_joints.clear();
            self.shown_chains = Snapshot::default();
            return sample(&self.kind, motion, key, false, true, true);
        }
        // The battle's own tick has just evaluated this motion at this key.
        let skeleton = self
            .battle
            .as_mut()
            .and_then(|b| b.take_skeleton(motion, key));
        let (sampled, joints, chains) =
            sample_joints(&self.kind, motion, key, !self.gpu, turned, skeleton)?;
        // FUN_1403c73c0: while the motion's blend runs, the pose the
        // switch left turns toward the new motion's start frame, joint
        // by joint (FUN_1401c3a30, as Sora's and the party's).
        // A new motion's blend starts from what was last shown (a
        // blend cut short by another included).
        if weight.is_none() {
            self.blend_from = None;
        } else if self
            .blend_from
            .as_ref()
            .is_none_or(|(s, _, _)| *s != serial)
        {
            self.blend_from = Some((
                serial,
                std::mem::take(&mut self.shown_joints),
                std::mem::take(&mut self.shown_chains),
            ));
        }
        let shown = match (&self.blend_from, weight) {
            (Some((_, from, from_chains)), Some(w))
                if from.len() == joints.len() && !joints.is_empty() =>
            {
                Some(motion_eval::blend_poses_with_chains(
                    &bone_parents(&self.kind),
                    &bone_helpers(&self.kind),
                    &motion_eval::ChainBlend {
                        lengths: &motion_eval::bone_lengths(&self.kind.model.skinning.bones),
                        from: &from_chains.0,
                        to: &chains.0,
                        attach_from: &from_chains.1,
                        attach_to: &chains.1,
                    },
                    from,
                    &joints,
                    w,
                ))
            }
            _ => None,
        };
        Ok(match shown {
            Some(shown) => {
                let sampled = skin_joints(&self.kind, &shown, !self.gpu)?;
                self.shown_joints = shown;
                // A blended pose's snapshot holds no chains and no
                // attachment list.
                self.shown_chains = Snapshot::default();
                sampled
            }
            None => {
                self.shown_joints = joints;
                self.shown_chains = chains;
                sampled
            }
        })
    }

    /// The motion shown, for its frame triggers (`enemy_motion_fx::drawn`).
    pub fn shown_motion(&self) -> Option<&motion::SelectedMotion> {
        self.selected_motion.as_deref()
    }
}

impl Timeline {
    pub fn read(motion: &motion::SelectedMotion) -> Result<Self, String> {
        let (start, end, fps, loop_start) =
            motion.motion.frame_window().map_err(|e| e.to_string())?;
        if [start, end, fps, loop_start].iter().any(|n| !n.is_finite())
            || start.abs() > 16_777_216.
            || end < start
            || end.abs() > 16_777_216.
            || fps <= 0.
            || fps > 240.
            || loop_start.abs() > 16_777_216.
            || loop_start > end
        {
            return Err("motion frame window outside inspection profile".into());
        }
        Ok(Self {
            start,
            end,
            fps,
            // A return time before the playable start repeats at the start;
            // this is an explicit inspection playback choice.
            loop_start: loop_start.clamp(start, end),
        })
    }

    pub fn advance(self, frame: f32, ticks: f32, rate: f32, looping: bool) -> f32 {
        let next = frame + ticks * self.fps / 60. * rate;
        if next <= self.end {
            next
        } else if looping && self.loop_start < self.end {
            self.loop_start + (next - self.end).rem_euclid(self.end - self.loop_start)
        } else {
            self.end
        }
    }

    /// Key frames in the playable range.
    pub fn length(self) -> f32 {
        self.end - self.start
    }

    /// Seconds the playable range lasts at the source rate.
    pub fn seconds(self) -> f32 {
        self.length() / self.fps
    }

    /// The key frame `fraction` (0 to 1) of the way through the range.
    fn at_fraction(self, fraction: f32) -> f32 {
        self.start + self.length() * fraction.clamp(0., 1.)
    }

    /// The whole key frame one step from `frame`: forward takes the next
    /// frame boundary, back the previous one. A looping motion wraps at
    /// its ends; otherwise the step stops there.
    fn step_frame(self, frame: f32, forward: bool, looping: bool) -> f32 {
        let next = if forward {
            frame.floor() + 1.
        } else {
            frame.ceil() - 1.
        };
        if (self.start..=self.end).contains(&next) {
            next
        } else if !looping {
            next.clamp(self.start, self.end)
        } else if forward {
            self.start
        } else {
            self.end
        }
    }
}

/// [Rewrite design] An enemy another player's game ran goes on in this one
/// (`shared_left`): it is made at its spawn record's place, its home to its
/// script, and then stands where it stood with the HP it had.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Resume {
    pub home: (Vec3, f32),
    pub from: super::shared_left::Standing,
}

enum Request {
    Battle {
        actor: u64,
    },
    Summon {
        entry: usize,
        position: Vec3,
        yaw: f32,
        serial: u16,
        args: [i32; 2],
        carried: super::enemy_script::Carried,
        /// It is drawn for an object its maker's script runs.
        made: Option<(u64, u32)>,
        /// [Rewrite debug] The debug menu's spawn: its AI and combat are
        /// switched on as soon as it stands, with these options.
        fight: bool,
        rules: SpawnRules,
        /// It goes on as it stood in another player's game.
        resume: Option<Resume>,
    },
    Motion {
        actor: u64,
        choice: usize,
    },
}

#[derive(Resource)]
pub struct EnemyGallery {
    pub target_params: Option<player::targeting::Params>,
    pub lock_range: Option<f32>,
    pub source: Arc<ProbeSource>,
    pub catalog: Catalog,
    pub actors: Vec<GalleryActor>,
    pub selected: Option<u64>,
    pub status: String,
    /// Skeleton and model visibility for every actor.
    pub overlays: PreviewOverlays,
    /// Only the plain bone chain poses the model (no IK or constraints).
    pub forward_kinematics_only: bool,
    next_id: u64,
    pending: Vec<Request>,
    garbage: Vec<(u64, Entity)>,
    location: Option<(Entity, Option<(u8, u8)>)>,
    /// The object camera a fighter's script started (1:157 / 1:164 /
    /// 1:219) while it plays: the actor and the event (`boss::fighter_camera`).
    pub fighter_camera: Option<(u64, super::object_camera::Running)>,
    /// The fighter camera's view on its last tick.
    pub fighter_view: Option<super::boss::OverlayView>,
    /// Camera mode 7, the scope (`boss::scope_view`).
    pub scope: super::boss::ScopeCamera,
    /// The fighters' calls on their pictures, for `summon_picture::tick`.
    pub pictures: std::sync::Mutex<Vec<super::summon_picture::Call>>,
    /// A view `camera_cancel` (1:223) with a nonzero argument kept for the
    /// field camera, which takes it at its next update (FUN_140177f20(1)).
    pub camera_hand_over: std::sync::Mutex<Option<super::boss::OverlayView>>,
    /// The type-22 events of the object archives those cameras came from,
    /// by object entry, read once.
    pub camera_events: std::collections::HashMap<u32, super::object_camera::ArchiveEvents>,
}

impl EnemyGallery {
    /// Actors removed whose entities still wait for their despawn (the
    /// census).
    pub fn garbage_len(&self) -> usize {
        self.garbage.len()
    }

    pub fn new(source: Arc<ProbeSource>, catalog: Catalog, forward_kinematics_only: bool) -> Self {
        Self {
            target_params: None,
            lock_range: None,
            source,
            catalog,
            actors: Vec::new(),
            selected: None,
            status: "Select a source enemy and summon an inspection actor".into(),
            overlays: PreviewOverlays::default(),
            forward_kinematics_only,
            next_id: 1,
            pending: Vec::new(),
            garbage: Vec::new(),
            location: None,
            fighter_camera: None,
            fighter_view: None,
            scope: super::boss::ScopeCamera::default(),
            pictures: std::sync::Mutex::new(Vec::new()),
            camera_hand_over: std::sync::Mutex::new(None),
            camera_events: std::collections::HashMap::new(),
        }
    }

    pub fn selected_actor(&self) -> Option<&GalleryActor> {
        self.actors.iter().find(|a| Some(a.id) == self.selected)
    }

    fn selected_actor_mut(&mut self) -> Option<&mut GalleryActor> {
        self.actors.iter_mut().find(|a| Some(a.id) == self.selected)
    }

    pub fn select(&mut self, id: u64) {
        if self.actors.iter().any(|a| a.id == id) {
            self.selected = Some(id);
        }
    }

    pub fn queue_summon(&mut self, entry: usize, position: Vec3, yaw: f32) {
        self.queue_spawn(entry, position, yaw, 0);
    }

    /// A summon an area's spawn record placed: its serial goes to the
    /// object (`obj_search_by_serial` finds it by that).
    pub fn queue_spawn(&mut self, entry: usize, position: Vec3, yaw: f32, serial: u16) {
        self.queue_spawn_with(entry, position, yaw, serial, [0; 2], Default::default());
    }

    /// `queue_spawn` with rules of its own (a code mod's practice dummy).
    pub fn queue_spawn_ruled(
        &mut self,
        entry: usize,
        position: Vec3,
        yaw: f32,
        serial: u16,
        rules: SpawnRules,
    ) {
        self.queue_spawn(entry, position, yaw, serial);
        if let Some(Request::Summon { rules: r, .. }) = self.pending.last_mut() {
            *r = rules;
        }
    }

    /// `queue_spawn_with` for one that goes on as it stood in another
    /// player's game.
    pub fn queue_resume(
        &mut self,
        entry: usize,
        from: super::shared_left::Standing,
        home: (Vec3, f32),
        args: [i32; 2],
        carried: super::enemy_script::Carried,
    ) {
        let at = Vec3::from_array(from.at);
        let before = self.pending.len();
        self.queue_spawn_with(entry, at, from.yaw, from.serial, args, carried);
        if self.pending.len() > before
            && let Some(Request::Summon { resume, .. }) = self.pending.last_mut()
        {
            *resume = Some(Resume { home, from });
        }
    }

    /// `queue_spawn` with the spawn record's arguments 1 and 2.
    pub fn queue_spawn_with(
        &mut self,
        entry: usize,
        position: Vec3,
        yaw: f32,
        serial: u16,
        args: [i32; 2],
        carried: super::enemy_script::Carried,
    ) {
        if self.pending.len() >= MAX_PENDING {
            self.status = "Inspection request queue is full".into();
        } else if position.is_finite() && yaw.is_finite() {
            self.pending.push(Request::Summon {
                entry,
                position,
                yaw,
                serial,
                args,
                carried,
                made: None,
                fight: false,
                rules: SpawnRules::default(),
                resume: None,
            });
        } else {
            self.status = "Inspection placement must be finite".into();
        }
    }

    /// [Rewrite debug] The debug menu's spawn: a summon whose AI and combat
    /// start as soon as it stands (where the room has a battle session and
    /// the enemy can fight; otherwise it stays a still preview).
    pub fn queue_fighter(&mut self, entry: usize, position: Vec3, yaw: f32, rules: SpawnRules) {
        let fight = self
            .catalog
            .entries
            .get(entry)
            .is_some_and(super::enemy_battle::supported);
        if self.pending.len() >= MAX_PENDING {
            self.status = "Inspection request queue is full".into();
        } else if position.is_finite() && yaw.is_finite() {
            self.pending.push(Request::Summon {
                entry,
                position,
                yaw,
                serial: 0,
                args: [0; 2],
                carried: Default::default(),
                made: None,
                fight,
                rules,
                resume: None,
            });
        }
    }

    /// [Rewrite debug] Every actor that fights is defeated (the debug
    /// menu's Defeat all enemies).
    /// [Rewrite debug] Every fighter leaves at once, and none waiting to
    /// stand comes (the debug menu's Stop enemy spawns). Returns how many
    /// left.
    pub fn remove_fighters(&mut self) -> usize {
        let fights = |entry: usize, catalog: &Catalog| {
            catalog
                .entries
                .get(entry)
                .is_some_and(super::enemy_battle::supported)
        };
        let (gone, kept): (Vec<_>, Vec<_>) = std::mem::take(&mut self.actors)
            .into_iter()
            .partition(|a| fights(a.entry, &self.catalog));
        self.actors = kept;
        let catalog = &self.catalog;
        self.pending
            .retain(|r| !matches!(r, Request::Summon { entry, .. } if fights(*entry, catalog)));
        let ids: Vec<u64> = gone.iter().map(|a| a.id).collect();
        self.pending.retain(|r| match r {
            Request::Battle { actor } | Request::Motion { actor, .. } => !ids.contains(actor),
            Request::Summon { .. } => true,
        });
        if self.selected.is_some_and(|s| ids.contains(&s)) {
            self.selected = self.actors.last().map(|a| a.id);
        }
        self.garbage
            .extend(gone.into_iter().map(|a| (a.id, a.root)));
        ids.len()
    }

    pub fn defeat_all(&mut self) -> usize {
        let mut n = 0;
        for a in &mut self.actors {
            if let Some(b) = a.battle.as_mut()
                && b.brain.alive()
            {
                b.brain.defeat();
                n += 1;
            }
        }
        n
    }

    pub fn queue_motion(&mut self, choice: usize) {
        if let Some(actor) = self.selected
            && self.pending.len() < MAX_PENDING
        {
            self.pending.push(Request::Motion { actor, choice });
        }
    }

    /// The catalog entries of the actors asked for and not made or armed
    /// yet (a summon is made, then armed a step later).
    pub fn pending_entries(&self) -> impl Iterator<Item = usize> + '_ {
        self.pending.iter().filter_map(|r| match r {
            Request::Summon { entry, .. } => Some(*entry),
            Request::Battle { actor } => self
                .actors
                .iter()
                .find(|a| a.id == *actor && a.battle.is_none())
                .map(|a| a.entry),
            _ => None,
        })
    }

    /// An actor is still being made or armed.
    pub fn spawns_pending(&self) -> bool {
        self.pending
            .iter()
            .any(|r| matches!(r, Request::Battle { .. } | Request::Summon { .. }))
    }

    pub fn queue_battle(&mut self) {
        if let Some(actor) = self.selected
            && self.pending.len() < MAX_PENDING
        {
            self.pending.push(Request::Battle { actor });
        }
    }

    pub fn defeat_selected(&mut self) {
        if let Some(a) = self.selected_actor_mut()
            && let Some(b) = a.battle.as_mut()
        {
            b.brain.defeat();
        }
    }
    /// Every summoned actor stands again (a game-over Continue).
    pub fn respawn_all(&mut self) {
        for a in &mut self.actors {
            if let Some(b) = a.battle.as_mut() {
                b.brain.respawn();
                b.contacts = super::enemy_battle_hits::ContactState::default();
                b.error = None;
            }
            a.error = None;
        }
    }

    pub fn respawn_selected(&mut self) {
        if let Some(a) = self.selected_actor_mut()
            && let Some(b) = a.battle.as_mut()
        {
            b.brain.respawn();
            b.contacts = super::enemy_battle_hits::ContactState::default();
            b.error = None;
            a.error = None;
        }
    }

    pub fn toggle_paused(&mut self) {
        if let Some(actor) = self.selected_actor_mut() {
            actor.paused = !actor.paused;
        }
    }

    /// Plays the motion again from its first frame.
    pub fn restart(&mut self) {
        if let Some(actor) = self.selected_actor_mut()
            && let Some(timeline) = actor.timeline
        {
            actor.frame = timeline.start;
            actor.paused = false;
            actor.dirty = true;
        }
    }

    /// Moves one whole key frame, forward or back, and pauses there.
    pub fn step_frame(&mut self, forward: bool) {
        if let Some(actor) = self.selected_actor_mut()
            && let Some(timeline) = actor.timeline
        {
            actor.paused = true;
            actor.frame = timeline.step_frame(actor.frame, forward, actor.looping);
            actor.dirty = true;
        }
    }

    /// Pauses on `frame`, held inside the motion's range.
    pub fn go_to_frame(&mut self, frame: f32) {
        if frame.is_finite()
            && let Some(actor) = self.selected_actor_mut()
            && let Some(timeline) = actor.timeline
        {
            actor.paused = true;
            actor.frame = frame.clamp(timeline.start, timeline.end);
            actor.dirty = true;
        }
    }

    /// Pauses `fraction` (0 to 1) of the way through the motion.
    pub fn go_to_fraction(&mut self, fraction: f32) {
        if let Some(timeline) = self.selected_actor().and_then(|a| a.timeline) {
            self.go_to_frame(timeline.at_fraction(fraction));
        }
    }

    /// Moves the paused frame by `frames` (negative goes back).
    pub fn scrub(&mut self, frames: f32) {
        if let Some(actor) = self.selected_actor() {
            let target = actor.frame + frames;
            self.go_to_frame(target);
        }
    }

    pub fn toggle_loop(&mut self) {
        if let Some(actor) = self.selected_actor_mut() {
            actor.looping = !actor.looping;
        }
    }

    pub fn set_rate(&mut self, rate: f32) {
        if rate.is_finite()
            && let Some(actor) = self.selected_actor_mut()
        {
            actor.rate = rate.clamp(0.1, 4.);
        }
    }

    /// Moves the playback speed to the next preset above (`direction` > 0)
    /// or below the current one.
    pub fn change_speed(&mut self, direction: i32) {
        let Some(rate) = self.selected_actor().map(|a| a.rate) else {
            return;
        };
        let next = if direction > 0 {
            SPEEDS.iter().copied().find(|&s| s > rate + 1e-3)
        } else {
            SPEEDS.iter().rev().copied().find(|&s| s < rate - 1e-3)
        };
        if let Some(next) = next {
            self.set_rate(next);
        }
    }

    pub fn toggle_root(&mut self) {
        if let Some(actor) = self.selected_actor_mut() {
            actor.apply_root = !actor.apply_root;
            actor.dirty = true;
        }
    }

    pub fn remove_selected(&mut self) {
        let Some(index) = self.actors.iter().position(|a| Some(a.id) == self.selected) else {
            return;
        };
        let actor = self.actors.remove(index);
        self.pending.retain(
            |request| !matches!(request, Request::Motion { actor: id, .. } if *id == actor.id),
        );
        self.garbage.push((actor.id, actor.root));
        self.selected = self.actors.last().map(|a| a.id);
        self.status = "Inspection actor removed".into();
    }

    /// [Rewrite design, party mode] An actor drawn for another game's enemy
    /// (`shared_enemies`): its motion `choice` at source key `key` (`motion`:
    /// its serial, and its share while it blends in), where it stands and how
    /// it shows; it has no AI or combat of its own here.
    pub fn pose_shown(
        &mut self,
        id: u64,
        (choice, key): (usize, f32),
        (serial, blend, turned): (u64, Option<f32>, bool),
        (position, yaw): (Vec3, f32),
        shown: (f32, bool),
    ) -> Result<(), String> {
        let actor = self
            .actors
            .iter()
            .find(|a| a.id == id)
            .ok_or("inspection actor absent")?;
        if actor.battle.is_some() {
            return Err("AI controls motion".into());
        }
        if choice >= actor.kind.motions.len() {
            return Err(format!("no motion {choice}"));
        }
        let fresh = actor.motion_choice != Some(choice) || actor.selected_motion.is_none();
        if fresh {
            // The debug panel's line stays as it was: this is no inspection.
            let status = std::mem::take(&mut self.status);
            let loaded = load_motion(self, id, choice);
            self.status = status;
            loaded?;
        }
        let forward_only = self.forward_kinematics_only;
        let actor = self
            .actors
            .iter_mut()
            .find(|a| a.id == id)
            .ok_or("inspection actor absent")?;
        actor.position = position;
        actor.yaw = yaw;
        actor.paused = true;
        actor.apply_root = false;
        actor.made_shown = shown;
        let key = actor
            .timeline
            .map_or(key, |t| key.clamp(t.start.min(t.end), t.end));
        let blends = blend.is_some() || actor.blend_from.is_some();
        if fresh || blends || (actor.frame - key).abs() > 1e-4 || actor.revision == 0 {
            let clip = actor.selected_motion.clone().ok_or("no motion loaded")?;
            let sampled = actor.blended(&clip, key, (serial, blend), turned, forward_only)?;
            actor.shown_serial = Some(serial);
            actor.pose = sampled.points;
            actor.matrices = sampled.matrices;
            actor.joints = sampled.joints;
            actor.frame = key;
            actor.revision += 1;
            actor.dirty = false;
        }
        Ok(())
    }

    /// The actor with spawn serial `serial` leaves (a streaming point takes
    /// it away: its class's vt+0x38). Returns its id.
    pub fn remove_serial(&mut self, serial: u16) -> Option<u64> {
        let index = self.actors.iter().position(|a| a.spawn_serial == serial)?;
        let actor = self.actors.remove(index);
        self.pending.retain(
            |request| !matches!(request, Request::Motion { actor: id, .. } if *id == actor.id),
        );
        self.garbage.push((actor.id, actor.root));
        if self.selected == Some(actor.id) {
            self.selected = self.actors.last().map(|a| a.id);
        }
        Some(actor.id)
    }

    /// The area's battle actors whose object is gone leave the list, as the
    /// engine frees them (FUN_1403bfd30: a leaving object whose fade ran out
    /// goes to its class's vt+0x38 and is marked for removal, `+0x120` bit
    /// 28), so the list's places come back for later waves. Returns their
    /// ids. Actors the area did not place (spawn serial 0) stay, unless
    /// another object's script made them: Demyx's water forms in HE17_MS105
    /// come and go a hundred times, and his count of those standing waits
    /// for each new one's place.
    pub fn reap_gone(&mut self) -> Vec<u64> {
        let mut out = Vec::new();
        let mut i = 0;
        while i < self.actors.len() {
            let a = &self.actors[i];
            if (a.spawn_serial == 0 && !a.script_made)
                || !a.battle.as_ref().is_some_and(|b| b.brain.gone())
                || a.battle.as_ref().is_some_and(|b| {
                    matches!(&b.brain, super::enemy_battle::Brain::Script(s) if s.holds_player_hook())
                })
            {
                i += 1;
                continue;
            }
            let actor = self.actors.remove(i);
            self.pending.retain(
                |request| !matches!(request, Request::Motion { actor: id, .. } if *id == actor.id),
            );
            self.garbage.push((actor.id, actor.root));
            out.push(actor.id);
        }
        if self
            .selected
            .is_some_and(|s| !self.actors.iter().any(|a| a.id == s))
        {
            self.selected = self.actors.last().map(|a| a.id);
        }
        out
    }

    pub fn clear(&mut self) {
        self.pending.clear();
        self.garbage
            .extend(self.actors.drain(..).map(|a| (a.id, a.root)));
        self.selected = None;
        self.status = "Inspection actors cleared".into();
    }

    /// Whether the room change to `here` has been seen (and its clear done):
    /// actors queued before it would be cleared with the room left.
    pub fn observed(&self, here: (u8, u8)) -> bool {
        self.location.is_some_and(|(_, at)| at == Some(here))
    }

    fn observe_location(&mut self, location: (Entity, Option<(u8, u8)>)) {
        if self.location.is_some_and(|previous| previous != location) {
            self.clear();
            self.status = "Inspection actors cleared on room change".into();
        }
        self.location = Some(location);
    }
}

/// `service`'s system parameters.
#[derive(SystemParam)]
pub struct ServiceParams<'w, 's> {
    commands: Commands<'w, 's>,
    gallery: ResMut<'w, EnemyGallery>,
    world: Option<Res<'w, SceneRoot>>,
    area: Option<Res<'w, AreaRes>>,
    parts: Query<
        'w,
        's,
        (
            &'static GalleryPart,
            &'static Mesh3d,
            &'static MeshMaterial3d<FogMaterial>,
        ),
    >,
    skeletons: Query<
        'w,
        's,
        (
            &'static GallerySkeleton,
            &'static Mesh3d,
            &'static MeshMaterial3d<FogMaterial>,
        ),
    >,
    meshes: ResMut<'w, Assets<Mesh>>,
    materials: ResMut<'w, Assets<FogMaterial>>,
    images: ResMut<'w, Assets<Image>>,
    game: Option<ResMut<'w, super::Game>>,
}

/// Load requests run on the app thread through the validated source reader.
/// Each spawn gets independent meshes; live actors of a kind share CPU data.
pub fn service(params: ServiceParams) {
    let ServiceParams {
        mut commands,
        mut gallery,
        world,
        area,
        parts,
        skeletons,
        mut meshes,
        mut materials,
        mut images,
        mut game,
    } = params;
    if let Some(world) = world.as_ref() {
        gallery.observe_location((
            world.0,
            area.as_ref().map(|a| (a.current.world, a.current.area)),
        ));
    }
    // Removal is serviced after the preceding frame's spawn commands have
    // materialized, so clearing immediately after summoning also releases GPU
    // resources instead of accumulating hidden meshes/textures.
    for (id, root) in gallery.garbage.drain(..) {
        // The deleted object's slot sounds fade and its voice line stops
        // (FUN_1403dabe0, FUN_1403da540).
        if let Some(game) = game.as_mut() {
            game.forget_actor(id);
        }
        let owned = parts
            .iter()
            .map(|(part, mesh, material)| (part.actor, mesh, material))
            .chain(
                skeletons
                    .iter()
                    .map(|(lines, mesh, material)| (lines.actor, mesh, material)),
            );
        for (actor, mesh, material) in owned {
            if actor == id {
                meshes.remove(mesh.0.id());
                if let Some(material) = materials.remove(material.0.id())
                    && let Some(image) = material.base.base_color_texture
                {
                    images.remove(image.id());
                }
            }
        }
        commands.entity(root).despawn();
    }
    let Some(world) = world else { return };
    // What an area's enemies need may still be being read (`enemy_prepare`):
    // a spawn waits for it rather than read it again.
    if gallery.spawns_pending() {
        super::enemy_prepare::wait();
    }
    let pending = std::mem::take(&mut gallery.pending);
    for request in pending {
        let battle_actor = match &request {
            Request::Battle { actor } => Some(*actor),
            _ => None,
        };
        let summoned = match &request {
            Request::Summon { entry, .. } => gallery.catalog.entries.get(*entry),
            _ => None,
        }
        .map(|e| e.model_name.clone());
        let result = match request {
            Request::Battle { actor: id } => (|| {
                let game = game.as_deref_mut().ok_or("battle session absent")?;
                let rt = game
                    .enemy
                    .as_ref()
                    .ok_or("source-bound Sora combat sheet absent in this room")?;
                let link = gallery
                    .actors
                    .iter()
                    .find(|a| a.id == id)
                    .ok_or("actor absent")?
                    .made;
                // A made enemy leaves its maker's world and fights as this
                // actor; its maker still reaches it through the list.
                let adopted = link.and_then(|(maker, object)| {
                    let maker = gallery.actors.iter_mut().find(|a| a.id == maker)?;
                    match &mut maker.battle.as_mut()?.brain {
                        super::enemy_battle::Brain::Script(s) => s.take_made(object),
                        _ => None,
                    }
                });
                if link.is_some() && adopted.is_none() {
                    return Err("its maker no longer holds the made object".into());
                }
                let actor = gallery
                    .actors
                    .iter()
                    .find(|a| a.id == id)
                    .ok_or("actor absent")?;
                let mut battle = super::enemy_battle::BattleActor::load(
                    &gallery.source,
                    &gallery.catalog.entries[actor.entry],
                    &actor.kind,
                    actor.resume.map_or(actor.position, |r| r.home.0),
                    actor.resume.map_or(actor.yaw, |r| r.home.1),
                    rt.battle_level,
                    rt.difficulty,
                    super::enemy_battle::Spawned {
                        serial: actor.spawn_serial,
                        args: actor.spawn_args,
                        carried: actor.spawn_carried,
                    },
                    adopted,
                )?;
                // A boss's captures of Sora last as long as his kit's clips.
                if let super::enemy_battle::Brain::Script(a) = &mut battle.brain {
                    let object = gallery.catalog.entries[actor.entry].object_id;
                    a.set_captured(super::boss::capture_lengths(&game.clips, object));
                    a.set_captured_star(super::boss::capture_star(&game.clips, object));
                    a.set_capture_events(super::boss::capture_script_events(object));
                }
                let params = super::enemy_prepare::target_params(&gallery.source)?;
                gallery.target_params = Some(params);
                let gpu_skin = gallery.actors.iter().any(|a| a.id == id && a.gpu);
                game.event(serde_json::json!({"event":"enemy_battle_enabled","tick":game.tick,"actor":id,"source":battle.assets.summary(),"host":"generated flat arena; ordinary encounter context","gpu_skin":gpu_skin}));
                let actor = gallery
                    .actors
                    .iter_mut()
                    .find(|a| a.id == id)
                    .ok_or("actor absent")?;
                battle.rules = actor.rules;
                actor.battle = Some(battle);
                actor.made = None;
                actor.made_shown = (1., false);
                actor.paused = false;
                actor.apply_root = false;
                actor.error = None;
                gallery.status = format!("Actor {id}: AI and combat enabled");
                Ok(())
            })(),
            Request::Summon {
                entry,
                position,
                yaw,
                serial,
                args,
                carried,
                made,
                fight,
                rules,
                resume,
            } => summon(
                &mut commands,
                &mut gallery,
                entry,
                position,
                yaw,
                world.0,
                &mut meshes,
                &mut materials,
                &mut images,
            )
            .map(|()| {
                if let Some(a) = gallery.actors.last_mut() {
                    a.spawn_serial = serial;
                    a.spawn_args = args;
                    a.spawn_carried = carried;
                    a.made = made;
                    a.script_made = made.is_some();
                    a.rules = rules;
                    a.resume = resume;
                    if made.is_some() || fight {
                        let actor = a.id;
                        gallery.pending.push(Request::Battle { actor });
                    }
                }
            }),
            Request::Motion { actor, choice } => load_motion(&mut gallery, actor, choice),
        };
        if let Err(error) = result {
            if let Some(model) = summoned.as_deref() {
                super::debug_menu::note_failed(model, &error.to_string());
            }
            if let Some(id) = battle_actor
                && let Some(game) = game.as_deref_mut()
            {
                if let Some(actor) = gallery.actors.iter_mut().find(|a| a.id == id) {
                    actor.error = Some(error.to_string());
                }
                game.event(serde_json::json!({"event":"enemy_battle_rejected","actor":id,"tick":game.tick,"reason":error}));
            }
            if let Some(model) = summoned
                && let Some(game) = game.as_deref_mut()
            {
                let tick = game.tick;
                game.event(
                    serde_json::json!({"event":"enemy_summon_rejected","model":model,
                    "tick":tick,"reason":error}),
                );
            }
            gallery.status = format!("Inspection load failed: {error}");
            if let Some(kind) = gallery.selected_actor().map(|a| Arc::clone(&a.kind)) {
                append_warnings(&mut gallery.status, &kind);
            }
        }
    }
    // Debug menus pause the field schedule. Restart, root toggle and single
    // step must still show their requested pose while that menu is open.
    advance(&mut gallery, 0.);
}

#[allow(clippy::too_many_arguments)]
fn summon(
    commands: &mut Commands,
    gallery: &mut EnemyGallery,
    entry: usize,
    position: Vec3,
    yaw: f32,
    world: Entity,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<FogMaterial>,
    images: &mut Assets<Image>,
) -> Result<(), String> {
    if gallery.actors.len() >= MAX_ACTORS {
        return Err(format!(
            "maximum {MAX_ACTORS} live inspection actors; remove one first"
        ));
    }
    let kind = match gallery.actors.iter().find(|a| a.entry == entry) {
        Some(actor) => Arc::clone(&actor.kind),
        // Read once for the source (`enemy_prepare`), an area's own enemies
        // ahead as it was entered.
        None => {
            let e = gallery
                .catalog
                .entries
                .get(entry)
                .ok_or("enemy index outside catalog")?;
            super::enemy_prepare::kind(&gallery.source, e)?
        }
    };
    let pose = kind.model.poses.first().ok_or("model bind pose absent")?;
    let pose: Vec<Vec3> = pose
        .position_bits
        .iter()
        .map(|p| Vec3::from_array(p.map(f32::from_bits)))
        .collect();
    if kind
        .model
        .parts
        .iter()
        .any(|part| part.indices.iter().any(|&i| i as usize >= pose.len()))
    {
        return Err("model part references absent pose vertex".into());
    }
    let id = gallery.next_id;
    gallery.next_id += 1;
    let root = commands
        .spawn((
            GalleryRoot(id),
            ChildOf(world),
            Transform::from_translation(position).with_rotation(Quat::from_rotation_y(yaw)),
            // The mesh starts in bind pose. Present publishes visibility
            // together with the first matrices or CPU vertex update.
            Visibility::Hidden,
        ))
        .id();
    let matrices: Vec<Mat4> = kind.model.poses[0]
        .matrix_bits
        .iter()
        .map(|m| Mat4::from_cols_array(&m.map(f32::from_bits)))
        .collect();
    // GPU skinning (#37) where every vertex follows one bone.
    let skinned = kind.rigid.as_ref().filter(|_| visual::skin::enabled());
    let gpu = skinned.is_some();
    let spawned = match skinned {
        Some(rigid) => {
            commands
                .entity(root)
                .insert(visual::skin::SkinPose::new(matrices.clone()));
            spawn_skinned_model(
                commands,
                &kind.model,
                rigid,
                root,
                meshes,
                materials,
                images,
            )
        }
        None => spawn_model(
            commands,
            &kind.model,
            &pose,
            root,
            meshes,
            materials,
            images,
        ),
    };
    for (ordinal, entity) in spawned {
        if let Some(entity) = entity {
            commands.entity(entity).insert(GalleryPart {
                actor: id,
                ordinal,
                revision: 0,
                shown: [1.; 4],
                stealth: Vec4::ZERO,
            });
        }
    }
    let joints = joint_origins(&kind.model.poses[0], Vec3::ZERO);
    // A model of one bone has no bone lines, and gets no line mesh: the
    // engine's mesh allocator stores nothing for a mesh without vertices
    // and logs "Use-after-free" each time it is asked to copy one.
    let lines = skeleton_mesh(&bone_links(&kind), &joints);
    if lines.count_vertices() > 0 {
        commands.spawn((
            GallerySkeleton {
                actor: id,
                revision: u64::MAX,
            },
            ChildOf(root),
            Mesh3d(meshes.add(lines)),
            MeshMaterial3d(materials.add_plain(StandardMaterial {
                base_color: Color::WHITE,
                unlit: true,
                cull_mode: None,
                ..default()
            })),
            Transform::default(),
            Visibility::Hidden,
        ));
    }
    gallery.actors.push(GalleryActor {
        battle: None,
        id,
        entry,
        kind,
        position,
        yaw,
        motion_choice: None,
        frame: 0.,
        joints,
        paused: false,
        looping: true,
        rate: 1.,
        apply_root: true,
        error: None,
        root,
        selected_motion: None,
        timeline: None,
        pose: if gpu { Vec::new() } else { pose },
        matrices,
        gpu,
        dirty: false,
        revision: 0,
        preview_idle: None,
        shown_joints: Vec::new(),
        shown_chains: Snapshot::default(),
        blend_from: None,
        shown_serial: None,
        spawn_serial: 0,
        chase_slot: None,
        chase_since: 0,
        pin: None,
        asked: None,
        drawn_lock: None,
        drawn_fight: None,
        spawn_args: [0; 2],
        spawn_carried: Default::default(),
        made: None,
        made_shown: (1., false),
        made_blending: false,
        script_made: false,
        rules: SpawnRules::default(),
        resume: None,
    });
    gallery.selected = Some(id);
    gallery.status = format!("Summoned inspection actor {id}; select a source motion slot");
    let actor = gallery
        .actors
        .last()
        .expect("inspection actor just inserted");
    let appearance = actor.kind.unique_action_motion(b"appear");
    let idle = actor.kind.unique_action_motion(b"idle");
    append_warnings(&mut gallery.status, &actor.kind);
    if let Some(choice) = appearance {
        match load_motion(gallery, id, choice) {
            Ok(()) => {
                let actor = gallery
                    .actors
                    .last_mut()
                    .expect("inspection actor just inserted");
                actor.looping = false;
                actor.preview_idle = idle;
                gallery.status =
                    format!("Actor {id}: source appear candidate preview; gallery playback policy");
                append_warnings(&mut gallery.status, &actor.kind);
            }
            Err(error) => {
                gallery.status =
                    format!("Actor {id} bind pose; source appear candidate failed: {error}");
                let actor = gallery
                    .actors
                    .last()
                    .expect("inspection actor just inserted");
                append_warnings(&mut gallery.status, &actor.kind);
            }
        }
    }
    Ok(())
}

fn append_warnings(status: &mut String, kind: &Kind) {
    if kind.model.excluded_linked_groups != 0 {
        status.push_str(&format!(
            "; {} linked mesh groups unrendered",
            kind.model.excluded_linked_groups
        ));
    }
    if !kind.extra_models.is_empty() {
        status.push_str(&format!(
            "; {} additional archive models unrendered",
            kind.extra_models.len()
        ));
    }
    if let Some(issue) = &kind.material_issue {
        status.push_str(&format!("; {issue}"));
    }
}

fn load_motion(gallery: &mut EnemyGallery, id: u64, choice: usize) -> Result<(), String> {
    let actor = gallery
        .actors
        .iter()
        .find(|a| a.id == id)
        .ok_or("inspection actor absent")?;
    if actor.battle.is_some() {
        return Err("AI controls motion; summon another actor for previews".into());
    }
    let motion = gallery
        .actors
        .iter()
        .find(|a| a.entry == actor.entry && a.motion_choice == Some(choice))
        .and_then(|a| a.selected_motion.clone())
        .map_or_else(
            || actor.kind.load_motion(choice).map_err(|e| e.to_string()),
            Ok,
        )?;
    let timeline = Timeline::read(&motion)?;
    // Evaluate before replacing the working clip. An unsupported candidate
    // leaves the actor's previous pose/playback intact and reports the failure.
    let sampled = sample(
        &actor.kind,
        &motion,
        timeline.start,
        actor.apply_root,
        gallery.forward_kinematics_only,
        !actor.gpu,
    )?;
    let actor = gallery
        .actors
        .iter_mut()
        .find(|a| a.id == id)
        .ok_or("inspection actor absent")?;
    actor.motion_choice = Some(choice);
    actor.selected_motion = Some(motion);
    actor.timeline = Some(timeline);
    actor.frame = timeline.start;
    actor.pose = sampled.points;
    actor.matrices = sampled.matrices;
    actor.joints = sampled.joints;
    actor.revision += 1;
    actor.error = None;
    actor.dirty = false;
    actor.preview_idle = None;
    gallery.status = format!(
        "Actor {id}: source slot {} inspection playback",
        actor.kind.motions[choice].slot
    );
    append_warnings(&mut gallery.status, &actor.kind);
    Ok(())
}

/// One evaluated pose: the model's vertices and where each bone's joint is.
pub struct Sampled {
    /// Empty when the vertices were not asked for.
    pub points: Vec<Vec3>,
    joints: Vec<Vec3>,
    /// Each bone's matrix, moved back by the same offset as the points.
    pub matrices: Vec<Mat4>,
}

/// Each bone's joint position (the translation row of its matrix), moved by
/// `offset`.
fn joint_origins(pose: &ModelPose, offset: Vec3) -> Vec<Vec3> {
    pose.matrix_bits
        .iter()
        .map(|m| {
            Vec3::new(
                f32::from_bits(m[12]),
                f32::from_bits(m[13]),
                f32::from_bits(m[14]),
            ) - offset
        })
        .collect()
}

/// Pairs of (parent, child) joint indices, one per bone with a parent.
fn bone_links(kind: &Kind) -> Vec<(usize, usize)> {
    let bones = &kind.model.skinning.bones;
    bones
        .iter()
        .enumerate()
        .filter_map(|(child, bone)| {
            let parent = usize::try_from(bone.header_i32[1]).ok()?;
            (parent < bones.len() && parent != child).then_some((parent, child))
        })
        .collect()
}

/// Line segments joining each joint to its parent, orange at the parent
/// end and yellow at the child end.
fn skeleton_mesh(links: &[(usize, usize)], joints: &[Vec3]) -> Mesh {
    const PARENT_END: [f32; 4] = [1., 0.45, 0.1, 1.];
    const CHILD_END: [f32; 4] = [1., 1., 0.3, 1.];
    let mut positions = Vec::new();
    let mut colors = Vec::new();
    for &(parent, child) in links {
        if let (Some(from), Some(to)) = (joints.get(parent), joints.get(child)) {
            positions.extend([from.to_array(), to.to_array()]);
            colors.extend([PARENT_END, CHILD_END]);
        }
    }
    visual::room::line_mesh(positions, colors)
}

/// Each bone's parent (bone record +4).
fn bone_parents(kind: &Kind) -> Vec<i32> {
    kind.model
        .skinning
        .bones
        .iter()
        .map(|b| b.header_i32[1])
        .collect()
}

/// The helper joints (bone record +0xc bit 0) the blend steps over.
fn bone_helpers(kind: &Kind) -> Vec<bool> {
    kind.model
        .skinning
        .bones
        .iter()
        .map(|b| b.header_i32[3] & 1 != 0)
        .collect()
}

/// What a pose snapshot keeps for a motion switch's blend: the motion's IK
/// chains and its attachment list (FUN_1401c5d00).
type Snapshot = (Vec<motion_eval::ChainTop>, Vec<(u16, u16)>);

/// The evaluated pose at `frame` with its root motion taken out, its joints
/// moved the same way, and its IK chains (none for a raw-matrix motion) and
/// attachment list. `turned`: the object has turned with the motion's root,
/// so the pose goes without that turn too. `skeleton` is that evaluation when
/// it was made already.
#[allow(clippy::type_complexity)]
fn sample_joints(
    kind: &Kind,
    motion: &motion::SelectedMotion,
    frame: f32,
    vertices: bool,
    turned: bool,
    skeleton: Option<super::enemy_combat::Skeleton>,
) -> Result<(Sampled, Vec<motion_eval::World>, Snapshot), String> {
    let (matrices, evaluated) = match skeleton {
        Some(s) => s,
        None if turned => kind
            .model
            .skinning
            .unturned_matrices(&motion.motion, frame)
            .map_err(|e| e.to_string())?,
        None => kind
            .model
            .skinning
            .evaluated_matrices(&motion.motion, frame)
            .map_err(|e| e.to_string())?,
    };
    let root = evaluated.root_translation;
    let joints = evaluated
        .joints
        .iter()
        .take(kind.model.skinning.bones.len())
        .map(|w| motion_eval::World {
            translation: [0, 1, 2].map(|k| w.translation[k] - root[k]),
            ..*w
        })
        .collect();
    Ok((
        finish_matrices(kind, &matrices, Vec3::from_array(root), vertices)?,
        joints,
        (evaluated.chains, evaluated.attachments),
    ))
}

/// The pose of a script's object at `frame`: without its motion's root, whose
/// steps and turns the object itself has taken (all but its place while it is
/// `blending`).
pub fn sample_object(
    kind: &Kind,
    motion: &motion::SelectedMotion,
    frame: f32,
    blending: bool,
    vertices: bool,
) -> Result<Sampled, String> {
    sample_joints(kind, motion, frame, vertices, !blending, None).map(|(sampled, _, _)| sampled)
}

/// Skins joints that already have their root motion taken out (only their
/// matrices without `vertices`).
fn skin_joints(
    kind: &Kind,
    joints: &[motion_eval::World],
    vertices: bool,
) -> Result<Sampled, String> {
    let matrices = kind.model.skinning.matrices_from_worlds(joints);
    finish_matrices(kind, &matrices, Vec3::ZERO, vertices)
}

pub fn sample(
    kind: &Kind,
    motion: &motion::SelectedMotion,
    frame: f32,
    apply_root: bool,
    forward_kinematics_only: bool,
    vertices: bool,
) -> Result<Sampled, String> {
    if !forward_kinematics_only && !vertices {
        let (matrices, evaluated) = kind
            .model
            .skinning
            .evaluated_matrices(&motion.motion, frame)
            .map_err(|e| e.to_string())?;
        let root = Vec3::from_array(evaluated.root_translation);
        return finish_matrices(
            kind,
            &matrices,
            if apply_root { Vec3::ZERO } else { root },
            false,
        );
    }
    let (pose, root) = if forward_kinematics_only {
        if frame < 0. {
            return Err(
                "basic FK cannot sample negative source keys; use the evaluated profile".into(),
            );
        }
        (
            kind.model
                .skinning
                .sample_fk(&motion.motion, frame.floor() as u32)
                .map_err(|e| e.to_string())?,
            Vec3::ZERO,
        )
    } else {
        let (pose, evaluated) = kind
            .model
            .skinning
            .sample_evaluated(&motion.motion, frame)
            .map_err(|e| e.to_string())?;
        (pose, Vec3::from_array(evaluated.root_translation))
    };
    finish(kind, &pose, if apply_root { Vec3::ZERO } else { root })
}

/// A skinned pose's points and joints, moved back by `offset`.
fn finish(kind: &Kind, pose: &ModelPose, offset: Vec3) -> Result<Sampled, String> {
    if pose.position_bits.len() != kind.model.poses[0].position_bits.len() {
        return Err("motion pose vertex count differs from model".into());
    }
    let points: Vec<Vec3> = pose
        .position_bits
        .iter()
        .map(|p| Vec3::from_array(p.map(f32::from_bits)) - offset)
        .collect();
    if points.iter().any(|p| !p.is_finite()) {
        return Err("motion produced a nonfinite vertex".into());
    }
    let joints = joint_origins(pose, offset);
    if joints.iter().any(|p| !p.is_finite()) {
        return Err("motion produced a nonfinite joint".into());
    }
    let to = Mat4::from_translation(-offset);
    let matrices = pose
        .matrix_bits
        .iter()
        .map(|m| to * Mat4::from_cols_array(&m.map(f32::from_bits)))
        .collect();
    Ok(Sampled {
        points,
        joints,
        matrices,
    })
}

/// `finish` from bone matrices, skinning the vertices only when asked.
fn finish_matrices(
    kind: &Kind,
    matrices: &[[[f32; 4]; 4]],
    offset: Vec3,
    vertices: bool,
) -> Result<Sampled, String> {
    if matrices.len() != kind.model.skinning.bones.len() {
        return Err("motion bone count differs from model".into());
    }
    let points = if vertices {
        let points: Vec<Vec3> = kind
            .model
            .skinning
            .positions_with(matrices)
            .map_err(|e| e.to_string())?
            .into_iter()
            .map(|p| Vec3::from_array(p) - offset)
            .collect();
        if points.len() != kind.model.poses[0].position_bits.len() {
            return Err("motion pose vertex count differs from model".into());
        }
        if points.iter().any(|p| !p.is_finite()) {
            return Err("motion produced a nonfinite vertex".into());
        }
        points
    } else {
        Vec::new()
    };
    let to = Mat4::from_translation(-offset);
    let matrices: Vec<Mat4> = matrices
        .iter()
        .map(|m| to * Mat4::from_cols_array_2d(m))
        .collect();
    if matrices.iter().any(|m| !m.is_finite()) {
        return Err("motion produced a nonfinite joint".into());
    }
    let joints = matrices.iter().map(|m| m.w_axis.truncate()).collect();
    Ok(Sampled {
        points,
        joints,
        matrices,
    })
}

/// Called by the parent simulation with its elapsed inspection ticks. This is
/// playback at the source FPS, not a claim about the native enemy scheduler.
pub fn tick(mut gallery: ResMut<EnemyGallery>) {
    advance(&mut gallery, 1.);
}

/// Enemies a script made (M_EX870's M_EX960): an actor stands for each, posed
/// from the object its maker's script runs.
fn draw_made(gallery: &mut EnemyGallery) {
    let made: Vec<_> = gallery
        .actors
        .iter()
        .filter_map(|a| Some((a.id, a.battle.as_ref()?)))
        .filter_map(|(id, b)| match &b.brain {
            super::enemy_battle::Brain::Script(s) => Some((id, s.made_fighters())),
            _ => None,
        })
        .flat_map(|(id, list)| list.into_iter().map(move |m| (id, m)))
        .collect();
    let forward_only = gallery.forward_kinematics_only;
    for actor in &mut gallery.actors {
        let Some(link) = actor.made else {
            continue;
        };
        let Some((_, m)) = made.iter().find(|(id, m)| (*id, m.id) == link) else {
            actor.made_shown = (0., true);
            continue;
        };
        actor.position = Vec3::from_array(m.position);
        actor.yaw = m.yaw;
        actor.made_shown = (m.alpha, m.hidden);
        actor.made_blending = m.blending;
        if let Some(kind) = super::enemy_battle::made_kind(m.entry)
            && let Some((choice, motion, key)) = kind.clips.pose_key(m.slot, m.tick, m.blending)
            && let Ok(sampled) = if forward_only {
                sample(&actor.kind, &motion, key, false, true, !actor.gpu)
            } else {
                sample_object(&actor.kind, &motion, key, m.blending, !actor.gpu)
            }
        {
            actor.pose = sampled.points;
            actor.matrices = sampled.matrices;
            actor.joints = sampled.joints;
            actor.motion_choice = Some(choice);
            actor.frame = key;
            actor.revision += 1;
        }
    }
    for (parent, m) in made {
        let link = (parent, m.id);
        let exists = gallery.actors.iter().any(|a| a.made == Some(link))
            || gallery
                .pending
                .iter()
                .any(|r| matches!(r, Request::Summon { made: Some(l), .. } if *l == link));
        if exists || gallery.actors.len() >= MAX_ACTORS {
            continue;
        }
        if let Some(entry) = gallery
            .catalog
            .entries
            .iter()
            .position(|e| e.object_id == m.entry && e.model_available)
        {
            gallery.pending.push(Request::Summon {
                entry,
                position: Vec3::from_array(m.position),
                yaw: m.yaw,
                serial: 0,
                args: [0; 2],
                carried: Default::default(),
                made: Some(link),
                fight: false,
                rules: SpawnRules::default(),
                resume: None,
            });
        }
    }
}

pub fn advance(gallery: &mut EnemyGallery, ticks: f32) {
    if !ticks.is_finite() || ticks < 0. {
        return;
    }
    draw_made(gallery);
    let mut idle_previews = Vec::new();
    for actor in &mut gallery.actors {
        if actor.battle.is_some() || actor.made.is_some() {
            continue;
        }
        if !actor.paused
            && !actor.looping
            && ticks > 0.
            && actor
                .timeline
                .is_some_and(|timeline| actor.frame >= timeline.end)
            && let Some(choice) = actor.preview_idle.take()
        {
            idle_previews.push((actor.id, choice));
        }
        if let Some(timeline) = actor.timeline
            && !actor.paused
            && ticks > 0.
        {
            let next = timeline.advance(actor.frame, ticks, actor.rate, actor.looping);
            actor.dirty |= next != actor.frame;
            actor.frame = next;
        }
        if actor.dirty
            && let Some(motion) = &actor.selected_motion
        {
            match sample(
                &actor.kind,
                motion,
                actor.frame,
                actor.apply_root,
                gallery.forward_kinematics_only,
                !actor.gpu,
            ) {
                Ok(sampled) => {
                    actor.pose = sampled.points;
                    actor.matrices = sampled.matrices;
                    actor.joints = sampled.joints;
                    actor.revision += 1;
                }
                Err(error) => {
                    actor.paused = true;
                    gallery.status = format!("Actor {} playback failed: {error}", actor.id);
                    append_warnings(&mut gallery.status, &actor.kind);
                    actor.error = Some(error);
                }
            }
            actor.dirty = false;
        }
    }
    // This preview sequencing is a development-room policy. The source only
    // resolves the appearance/idle callback's motion, not their scheduling.
    for (id, choice) in idle_previews {
        match load_motion(gallery, id, choice) {
            Ok(()) => {
                let actor = gallery
                    .actors
                    .iter_mut()
                    .find(|a| a.id == id)
                    .expect("live preview actor");
                actor.looping = true;
                gallery.status =
                    format!("Actor {id}: source idle candidate preview; gallery playback policy");
                append_warnings(&mut gallery.status, &actor.kind);
            }
            Err(error) => {
                gallery.status = format!("Actor {id}: source idle preview failed: {error}");
                if let Some(actor) = gallery.actors.iter().find(|a| a.id == id) {
                    append_warnings(&mut gallery.status, &actor.kind);
                }
            }
        }
    }
}

type PartQuery = (
    Entity,
    &'static mut GalleryPart,
    &'static Mesh3d,
    &'static mut Visibility,
    &'static MeshMaterial3d<FogMaterial>,
);
type SkeletonQuery = (
    &'static mut GallerySkeleton,
    &'static Mesh3d,
    &'static mut Visibility,
);

/// A gallery actor's root as [`present`] updates it.
type RootQuery = (
    Entity,
    &'static GalleryRoot,
    &'static mut Transform,
    &'static mut Visibility,
    Option<&'static mut visual::skin::SkinPose>,
    Option<&'static mut super::face_animation::FaceAsks>,
);

pub fn present(
    mut commands: Commands,
    gallery: Res<EnemyGallery>,
    mut roots: Query<RootQuery>,
    mut parts: Query<PartQuery, (Without<GalleryRoot>, Without<GallerySkeleton>)>,
    mut skeletons: Query<SkeletonQuery, Without<GalleryRoot>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<FogMaterial>>,
) {
    for (entity, root, mut transform, mut visibility, skin, asks) in &mut roots {
        if let Some(actor) = gallery.actors.iter().find(|a| a.id == root.0) {
            // Range trigger 0x17 (FUN_14040d810 -> FUN_1403cd890): the
            // texture animation the playing motion asks for at its event
            // frame (`face_animation`).
            let asked = actor.battle.as_ref().map_or_else(Vec::new, |b| {
                super::face_animation::motion_asks(&b.motion, b.frame)
            });
            if asks.is_some() || !asked.is_empty() {
                super::face_animation::hand(&mut commands, entity, asks, &asked);
            }
            if let Some(mut skin) = skin
                && skin.revision != actor.revision
                && skin.matrices.len() == actor.matrices.len()
            {
                skin.matrices.copy_from_slice(&actor.matrices);
                skin.revision = actor.revision;
            }
            transform.translation = actor.position;
            transform.rotation = Quat::from_rotation_y(actor.yaw);
            transform.scale.y = actor.battle.as_ref().map_or(1., |b| b.brain.scale_y());
            // Area placements receive their Battle request on the next
            // field tick. A manual static preview can draw immediately.
            let awaiting_pose = actor.revision == 0 && actor.error.is_none()
                && (actor.battle.is_some()
                    || actor.spawn_serial != 0
                    || gallery.pending.iter().any(|request| {
                        matches!(request, Request::Battle { actor: id } if *id == actor.id)
                    }));
            *visibility = if awaiting_pose
                || actor.made_shown.1
                || actor
                    .battle
                    .as_ref()
                    .is_some_and(|b| b.brain.gone() || b.brain.shown().1)
            {
                Visibility::Hidden
            } else {
                Visibility::Inherited
            };
        }
    }
    let model_visibility = if gallery.overlays.hide_model {
        Visibility::Hidden
    } else {
        Visibility::Inherited
    };
    for (entity, mut part, mesh, mut visibility, material) in &mut parts {
        // The object's alpha (+0xa08), scripts' fades and frame events 0x17
        // and 0x18, and its mesh group's colour (+0xac4). A part is opaque
        // again once the fades have run out. A group `obj_set_stealth` marked
        // is drawn only as stealth, and not while its part is fully faded
        // (FUN_1401d1730's part-alpha test).
        // A part `obj_hide_part` hid is not drawn.
        let (shown, stealth, part_hidden) = gallery
            .actors
            .iter()
            .find(|a| a.id == part.actor)
            .map_or(([1.; 4], None, false), |a| {
                let Some(b) = a.battle.as_ref() else {
                    return ([1., 1., 1., a.made_shown.0], None, false);
                };
                let group = a.kind.model.parts[part.ordinal].mesh_group;
                let [r, g, b2, t] = b.brain.part_tint(group);
                (
                    [r, g, b2, t * b.brain.shown().0],
                    b.brain.stealth_tint(group),
                    b.brain.part_hidden(group),
                )
            });
        let stealth = stealth.map_or(Vec4::ZERO, |[r, g, b]| Vec4::new(r, g, b, 1.));
        visibility.set_if_neq(if part_hidden || (stealth.w > 0. && shown[3] <= 0.) {
            Visibility::Hidden
        } else {
            model_visibility
        });
        // An event's fog change rebuilds the extension (cutscene.rs).
        let stale = materials
            .get(material.0.id())
            .is_some_and(|m| m.extension.stealth != stealth);
        if part.shown != shown || part.stealth != stealth || stale {
            part.shown = shown;
            part.stealth = stealth;
            if let Some(mut m) = materials.get_mut(material.0.id()) {
                let [r, g, b, a] = shown;
                m.base.base_color = Color::srgba(r, g, b, a);
                m.base.alpha_mode = if a < 1. || stealth.w > 0. {
                    AlphaMode::Blend
                } else {
                    visual::actor_alpha::REST
                };
                m.extension.stealth = stealth;
            }
        }
        // A skinned part's vertices stay put; a see-through one still sorts
        // by its posed bounds.
        if let Some(actor) = gallery.actors.iter().find(|a| a.id == part.actor)
            && actor.gpu
        {
            if part.revision != actor.revision {
                part.revision = actor.revision;
                if part.shown[3] < 1.
                    && let Some(rigid) = &actor.kind.rigid
                {
                    let corners = &actor.kind.model.parts[part.ordinal].indices;
                    visual::mesh_upload::centre(
                        mesh.0.id(),
                        entity,
                        visual::skin::posed_centre(corners, rigid, &actor.matrices),
                    );
                }
            }
            continue;
        }
        if let Some(actor) = gallery.actors.iter().find(|a| a.id == part.actor)
            && part.revision != actor.revision
            && let Some(mut mesh) = meshes.get_mut(mesh.0.id())
        {
            let positions = actor.kind.model.parts[part.ordinal]
                .indices
                .iter()
                .map(|&i| actor.pose[i as usize].to_array());
            visual::room::update_positions(&mut mesh, positions);
            part.revision = actor.revision;
        }
    }
    let skeleton_visibility = if gallery.overlays.skeleton {
        Visibility::Inherited
    } else {
        Visibility::Hidden
    };
    for (mut lines, mesh, mut visibility) in &mut skeletons {
        visibility.set_if_neq(skeleton_visibility);
        // Hidden lines are not redrawn; they catch up when shown.
        if !gallery.overlays.skeleton {
            continue;
        }
        if let Some(actor) = gallery.actors.iter().find(|a| a.id == lines.actor)
            && lines.revision != actor.revision
            && let Some(mut mesh) = meshes.get_mut(mesh.0.id())
        {
            *mesh = skeleton_mesh(&bone_links(&actor.kind), &actor.joints);
            lines.revision = actor.revision;
        }
    }
}

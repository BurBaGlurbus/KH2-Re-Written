//! Skinned poses: skins, bone matrices, the clip poses evaluated when shown,
//! the motion clip lookup and the Keyblade's held pose.

use super::character_kit;
use super::room_sound::WEAPON_BANK;
use super::room_spawn::world_matrices;
use super::room_state::Game;
use bevy::prelude::*;
use data::motion;
use player::Clip;
use std::sync::Arc;

/// What a joint-space blend of two shown poses needs: the actor's skinning
/// and parents, and the joint carrying the Keyblade.
pub struct Skin {
    pub skinning: data::model_pose::Skinning,
    pub parents: Vec<i32>,
    /// The helper joints (bone record +0xc bit 0) and each bone's length
    /// (+0x1c), for the motion switch's blend (FUN_1401c3a30).
    pub helpers: Vec<bool>,
    pub lengths: Vec<f32>,
    pub weapon_joint: usize,
    /// The bones a motion drives (`motion_eval::evaluate_shared`).
    pub shared_bones: usize,
    /// The object's foot table (FUN_1403c8070: its collision entries of
    /// kind 10 and 11), for the leg chains' place on the ground.
    pub feet: Vec<data::motion_eval::Foot>,
}

/// Where a chain's target goes on the ground: the foot, the target with the
/// motion's root removed (as the pose is shown) and the middle joint's
/// length; the placed target in the same space, or none for no ground.
pub type PlaceFoot<'a> = &'a dyn Fn(&data::motion_eval::Foot, Vec3, f32) -> Option<Vec3>;

/// A few bones' matrices at one frame, the bones shared across a clip.
#[derive(Clone)]
pub struct BoneMatrices {
    pub bones: Arc<[usize]>,
    pub matrices: Box<[Mat4]>,
}

impl BoneMatrices {
    pub fn get(&self, bone: &usize) -> Option<&Mat4> {
        let at = self.bones.iter().position(|b| b == bone)?;
        self.matrices.get(at)
    }
}

/// A weapon's own motion and the skinning that poses its vertices.
pub struct WeaponMotion {
    pub motion: Arc<data::motion::InterpolatedMotion>,
    pub skinning: Arc<data::model_pose::Skinning>,
}

/// One clip's per-frame results, and what its pose is evaluated from.
pub struct ClipPoses {
    /// Vertex positions per frame (root motion removed), kept only for
    /// motions without evaluated joints (raw matrices, basic FK); the others
    /// are evaluated and skinned when shown (`posed`), as the original
    /// does, which keeps hundreds of megabytes of poses out of memory.
    pub frames: Vec<Vec<Vec3>>,
    /// The same frames' bone matrices (root removed), for a body skinned on
    /// the GPU.
    pub frame_bones: Vec<Vec<Mat4>>,
    /// The motion, for the frames not kept.
    pub motion: Option<Arc<data::motion::InterpolatedMotion>>,
    /// The key of frame 0.
    pub key_start: u32,
    pub skin: Option<Arc<Skin>>,
    /// Model-space matrix of the objentry weapon joint for each frame.
    pub weapon: Vec<Mat4>,
    /// The same for weapon slot 1's joint (forms with two Keyblades).
    pub weapon2: Vec<Mat4>,
    /// Each weapon slot's own motion at the same slot and key time, evaluated
    /// when shown (None when it has none).
    pub weapon_motions: [Option<WeaponMotion>; 2],
    /// Root-position curve translation for each frame (model space).
    pub root: Vec<Vec3>,
    /// Keyblade bone 2 matrix in hand-joint space per frame (attack spheres).
    pub blade: Vec<Mat4>,
    pub blade2: Vec<Mat4>,
    /// Each slot's blade bone length (FUN_1401a7af0) and reach
    /// ([`character_kit::blade_reach`]).
    pub blade_length: [f32; 2],
    pub blade_reach: [f32; 2],
    /// Attack windows from the weapon motion's range trigger 10:
    /// (start, end, ATKP id, collision group), in clip ticks; then slot 1's.
    pub hits: Vec<(u32, u32, u16, u8)>,
    pub hits2: Vec<(u32, u32, u16, u8)>,
    /// Trail windows (the weapon motion's range trigger 12), in clip ticks;
    /// then slot 1's.
    pub trails: Vec<(u32, u32)>,
    pub trails2: Vec<(u32, u32)>,
    /// The actor motion's own range-10 windows (the drive motions' ATKP
    /// 124 / 125), on the object's attack shapes.
    pub actor_hits: Vec<(u32, u32, u16, u8)>,
    /// Sora's HIT-bone matrices per frame (model space, root removed).
    pub body: Vec<BoneMatrices>,
    /// Weapon motion frame trigger 8 ("play SE"): (clip tick, sound id).
    pub sounds: Vec<(u32, u32)>,
    /// The same for slot 1's Keyblade (a form's second), gated by its own
    /// bank (`form_blade_sound`).
    pub sounds2: Vec<(u32, u32)>,
    /// The actor motion's range trigger 0x17: (start, end, texture animation
    /// number), in clip ticks (`face_animation`).
    pub faces: Vec<(u32, u32, u16)>,
}

impl ClipPoses {
    /// The clip's frame count.
    pub fn len(&self) -> usize {
        self.root.len()
    }

    /// Frame `f`'s vertex positions and joints, both with the root motion
    /// removed (clamped to the clip): the kept vertices, or one evaluation of
    /// the motion skinned as the session's first pose was (the same matrices,
    /// then the root taken off each position). The joints (None without an
    /// evaluation) are what a motion switch blends joint by joint.
    pub fn posed(&self, f: usize) -> (Vec<Vec3>, Option<Vec<data::motion_eval::World>>) {
        let (vertices, joints, _) = self.posed_with_chains(f);
        (vertices, joints)
    }

    /// [`Self::posed`] with the evaluation's IK chains, which a blend from
    /// these joints re-solves.
    #[allow(clippy::type_complexity)]
    pub fn posed_with_chains(
        &self,
        f: usize,
    ) -> (
        Vec<Vec3>,
        Option<Vec<data::motion_eval::World>>,
        Vec<data::motion_eval::ChainTop>,
    ) {
        if !self.frames.is_empty() {
            return (
                self.frames[f.min(self.frames.len() - 1)].clone(),
                None,
                Vec::new(),
            );
        }
        let (Some(skin), Some(motion)) = (&self.skin, &self.motion) else {
            return (Vec::new(), None, Vec::new());
        };
        let f = f.min(self.root.len().saturating_sub(1));
        let bones = &skin.skinning.bones;
        let key = (self.key_start as usize + f) as f32;
        let Ok(evaluated) =
            data::motion_eval::evaluate_shared(bones, motion, key, skin.shared_bones)
        else {
            return (Vec::new(), None, Vec::new());
        };
        let Some(joints) = evaluated.joints.get(..skin.parents.len()) else {
            return (Vec::new(), None, Vec::new());
        };
        let r = self.root[f].to_array();
        let vertices = skin
            .skinning
            .positions_from_worlds(joints)
            .map(|positions| {
                positions
                    .iter()
                    .map(|p| Vec3::from_array(std::array::from_fn(|i| p[i] - r[i])))
                    .collect()
            })
            .unwrap_or_default();
        let rootless = joints
            .iter()
            .map(|w| {
                let mut w = *w;
                for (t, r) in w.translation.iter_mut().zip(r) {
                    *t -= r;
                }
                w
            })
            .collect();
        (vertices, Some(rootless), evaluated.chains)
    }

    /// [`Self::posed_with_chains`] with the bone matrices (root removed) in
    /// place of the vertices, for a body skinned on the GPU.
    #[allow(clippy::type_complexity)]
    pub fn bones_with_chains(
        &self,
        f: usize,
    ) -> (
        Vec<Mat4>,
        Option<Vec<data::motion_eval::World>>,
        Vec<data::motion_eval::ChainTop>,
    ) {
        self.bones_with_chains_on(f, None)
    }

    /// [`Self::bones_with_chains`] with the feet placed on the ground by
    /// `place` (`motion_eval::Ground`), for an evaluated motion.
    #[allow(clippy::type_complexity)]
    pub fn bones_with_chains_on(
        &self,
        f: usize,
        place: Option<PlaceFoot<'_>>,
    ) -> (
        Vec<Mat4>,
        Option<Vec<data::motion_eval::World>>,
        Vec<data::motion_eval::ChainTop>,
    ) {
        if !self.frame_bones.is_empty() {
            return (
                self.frame_bones[f.min(self.frame_bones.len() - 1)].clone(),
                None,
                Vec::new(),
            );
        }
        let (Some(skin), Some(motion)) = (&self.skin, &self.motion) else {
            return (Vec::new(), None, Vec::new());
        };
        let f = f.min(self.root.len().saturating_sub(1));
        let bones = &skin.skinning.bones;
        let key = (self.key_start as usize + f) as f32;
        let r = self.root[f].to_array();
        // The evaluator's targets hold the motion's root; the pose is shown
        // without it.
        let rooted = |foot: &data::motion_eval::Foot, target: [f32; 3], shin: f32| {
            let on = place?(foot, Vec3::from_array(target) - self.root[f], shin)?;
            Some((on + self.root[f]).to_array())
        };
        let ground = place
            .filter(|_| !skin.feet.is_empty())
            .map(|_| data::motion_eval::Ground {
                feet: &skin.feet,
                place: &rooted,
            });
        let Ok(evaluated) = data::motion_eval::evaluate_shared_on(
            bones,
            motion,
            key,
            skin.shared_bones,
            ground.as_ref(),
        ) else {
            return (Vec::new(), None, Vec::new());
        };
        let Some(joints) = evaluated.joints.get(..skin.parents.len()) else {
            return (Vec::new(), None, Vec::new());
        };
        let rootless: Vec<data::motion_eval::World> = joints
            .iter()
            .map(|w| {
                let mut w = *w;
                for (t, r) in w.translation.iter_mut().zip(r) {
                    *t -= r;
                }
                w
            })
            .collect();
        (
            world_matrices(&rootless, bones.len()),
            Some(rootless),
            evaluated.chains,
        )
    }

    /// Frame `f`'s bone matrices (`bones_with_chains`).
    pub fn frame_bones(&self, f: usize) -> Vec<Mat4> {
        self.bones_with_chains(f).0
    }

    /// Frame `f`'s vertex positions (`posed`).
    pub fn frame(&self, f: usize) -> Vec<Vec3> {
        self.posed(f).0
    }

    /// Weapon `slot`'s bone matrices at frame `f`, for a weapon skinned on
    /// the GPU: the matrices `weapon_frame` skins its vertices with.
    pub fn weapon_bones(&self, slot: usize, f: usize) -> Option<Vec<Mat4>> {
        let own = self.weapon_motions[slot].as_ref()?;
        let f = f.min(self.root.len().saturating_sub(1));
        let (matrices, _) = own
            .skinning
            .evaluated_matrices(&own.motion, (self.key_start as usize + f) as f32)
            .ok()?;
        Some(matrices.iter().map(Mat4::from_cols_array_2d).collect())
    }

    /// Weapon `slot`'s vertices in hand-joint space at frame `f` (clamped
    /// to the clip; None when it has no motion here).
    pub fn weapon_frame(&self, slot: usize, f: usize) -> Option<Vec<Vec3>> {
        let own = self.weapon_motions[slot].as_ref()?;
        let f = f.min(self.root.len().saturating_sub(1));
        let (pose, _) = own
            .skinning
            .sample_evaluated(&own.motion, (self.key_start as usize + f) as f32)
            .ok()?;
        Some(
            pose.position_bits
                .iter()
                .map(|p| Vec3::from_array(p.map(f32::from_bits)))
                .collect(),
        )
    }
}

pub fn clip_for(
    selected: &motion::SelectedMotion,
) -> Result<(Clip, u32), Box<dyn std::error::Error>> {
    let (frame_start, frame_end, fps, frame_return) = selected.motion.frame_window()?;
    // Some limit motions start before their first key (-1) or name a return
    // frame past their end: sampled from 0, the return held to the window.
    let frame_start = frame_start.max(0.);
    let frame_return = frame_return.clamp(frame_start, frame_end.max(frame_start));
    // Final Form's motions run at 120 frames a second.
    if !(1. ..=120.).contains(&fps)
        || !(0. ..frame_end).contains(&frame_start)
        || !(frame_start..=frame_end).contains(&frame_return)
    {
        return Err("motion frame window outside test-room profile".into());
    }
    let scale = 60. / fps;
    let start = (frame_start * scale).round() as u32;
    let end = (frame_end * scale).round() as u32 - start;
    let mut clip = Clip {
        end,
        loop_start: (frame_return * scale).round() as u32 - start,
        ..Clip::default()
    };
    for record in selected.triggers.iter().flat_map(|t| &t.records.ranges) {
        let start = record.start_frame.max(0) as u32;
        let stop = if record.end_frame < 0 {
            end
        } else {
            record.end_frame as u32
        };
        match record.trigger {
            11 => clip.combo_windows.push((start, stop)),
            50 => clip.finisher_windows.push((start, stop)),
            2 => {
                clip.blend_to_idle = Some(clip.blend_to_idle.map_or(start, |b: u32| b.min(start)));
                clip.actionable.push((start, stop));
            }
            0 | 1 => clip.actionable.push((start, stop)),
            // Script windows (16..19), reaction offers (20), the partner's
            // command (25), the state (26) and the hold (13, +0x18c bit 15:
            // what is attached to him with flag 1 stays, FUN_1403b4980) and
            // 21 (+0x18c bit 18: a thread hooked to him waits, FUN_1403d7280),
            // and 34 (+0x18c bit 27: no reaction command search,
            // FUN_1403ba4c0); 14 (+0x18c bit 19) and 40 (bit 30), the
            // reaction press's (FUN_1403ba070).
            13 | 14 | 16..=21 | 25 | 26 | 34 | 40 => {
                let p = record.parameters.first().copied().unwrap_or(0);
                clip.windows.push((start, stop, record.trigger, p));
            }
            3 | 24 | 30 => clip.no_gravity.push((start, stop)),
            // obj+0x194 bit 1 (FUN_14040d810 case 0x2e): no first person.
            46 => clip.no_first_person.push((start, stop)),
            27 => clip.invulnerable.push((start, stop)),
            41 => clip.stick_move.push((start, stop)),
            42 => clip.inertia.push((start, stop)),
            44 => clip.heavy.push((start, stop)),
            31 => clip.fixed.push((start, stop)),
            // obj+0x18c bit 23 (FUN_14040d810 case 0x1d): no stepping off
            // an edge (FUN_1403bab20).
            29 => clip.no_edge.push((start, stop)),
            // 28 turns toward the lock-on target, 22 toward the command
            // target; one enemy here, so they are the same.
            28 | 22 => {
                if let Some(&deg) = record.parameters.first() {
                    clip.turn_to_target.push((start, stop, deg as f32));
                }
            }
            _ => {}
        }
    }
    for record in selected.triggers.iter().flat_map(|t| &t.records.frames) {
        let frame = record.frame.max(0) as u32;
        match record.trigger {
            0 => clip.takeoff = Some(clip.takeoff.map_or(frame, |f: u32| f.min(frame))),
            21 => {
                if let Some(&deg) = record.parameters.first() {
                    clip.face_target.push((frame, deg as f32));
                }
            }
            // A vibration wave (FUN_14040dd70 case 0x1f): its id at +4.
            31 => {
                if let Some(&id) = record.parameters.first() {
                    clip.vibrations.push((frame, id as u8));
                }
            }
            // The command lockout (FUN_14040dd70 case 0x10): ticks at +4.
            16 => {
                if let Some(&ticks) = record.parameters.first() {
                    clip.command_lockout.push((frame, ticks as f32));
                }
            }
            1 => {
                if let Some(&n) = record.parameters.first() {
                    clip.effects.push((frame, n));
                }
            }
            // Ground dust (FUN_140424c60): p0 is the foot id.
            19 => {
                if let Some(&p0) = record.parameters.first() {
                    clip.dust.push((frame, p0));
                }
            }
            // A footstep (FUN_1403b4fc0): p0 picks the step within the
            // floor material's group of sixteen.
            2 => {
                if let Some(&p0) = record.parameters.first() {
                    clip.steps.push((frame, p0));
                }
            }
            // Play SE (FUN_14040dd70 case 8): id = p0 * 1000 + p1; with more
            // than three parameters and p3 set, only when p0 is the bank of
            // the object's own sound record (obj+0xbb0, which FUN_1403da940
            // takes from its archive's resource entry, FUN_14039da60). Sora's
            // archive registers none, so for him the gate never passes; none
            // of his body motion sets (base, the five forms, the KH1 outfit)
            // carries a gated trigger 8 (T634), so the WEAPON_BANK compare
            // here never decides one of his. [U] Other users' own banks are
            // not read here. The gate on obj+0x6c8 bit 0 is taken as passing:
            // the same FUN_1403da940 sets it on every standard object [I: no
            // clear of it was searched].
            8 => {
                if let &[p0, p1, ref rest @ ..] = record.parameters.as_slice()
                    && p0 >= 0
                    && p1 >= 0
                    && (rest.len() < 2 || rest[1] == 0 || p0 == WEAPON_BANK)
                {
                    clip.sounds.push((frame, p0 as u32 * 1000 + p1 as u32));
                }
            }
            // A script event (TR17) and a script mark.
            7 => clip.events.push((
                frame,
                record.parameters.first().copied().unwrap_or(0),
                record.parameters.get(1).copied().unwrap_or(0),
            )),
            9..=0xc => clip.marks.push((frame, record.trigger - 9)),
            14 => {
                if let Some(&n) = record.parameters.first() {
                    clip.voices.push((frame, n));
                }
            }
            // Item use (FUN_14040dd70 case 6 → FUN_1403f6790).
            6 => clip.item_use = Some(clip.item_use.map_or(frame, |f: u32| f.min(frame))),
            // Spell release (FUN_14040dd70 case 0x11), filtered by the
            // motion id when it has an argument.
            17 => clip
                .release
                .push((frame, record.parameters.first().map(|&m| m as u16))),
            _ => {}
        }
    }
    Ok((clip, start))
}

/// The Keyblade's pose: its own motion while a limit has thrown it
/// (Strike Raid's motion 235), else its holder's clip's at `frame`.
pub fn keyblade_pose(game: &Game, clip: usize, frame: usize) -> Option<Vec<Vec3>> {
    if let Some((slot, tick)) = game
        .limits
        .party_limit
        .as_ref()
        .and_then(|r| r.thrown_motion())
        && slot == usize::from(character_kit::THROWN_MOTION)
        && let Some(t) = game
            .drive
            .as_ref()
            .and_then(|d| d.thrown.get(&player::forms::LIMIT))
    {
        return t.frame(tick);
    }
    game.clip_poses[clip].weapon_frame(0, frame)
}

/// `keyblade_pose`'s bone matrices, for a Keyblade skinned on the GPU.
pub fn keyblade_bones(game: &Game, clip: usize, frame: usize) -> Option<Vec<Mat4>> {
    if let Some((slot, tick)) = game
        .limits
        .party_limit
        .as_ref()
        .and_then(|r| r.thrown_motion())
        && slot == usize::from(character_kit::THROWN_MOTION)
        && let Some(t) = game
            .drive
            .as_ref()
            .and_then(|d| d.thrown.get(&player::forms::LIMIT))
    {
        return t.bones(tick);
    }
    game.clip_poses[clip].weapon_bones(0, frame)
}

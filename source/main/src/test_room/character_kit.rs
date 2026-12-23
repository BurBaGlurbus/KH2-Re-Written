//! One playable character kit: Sora's (or a Drive form's) model, Keyblade,
//! motion set, PTYA set and movement record, with every clip's poses
//! precomputed. The test room builds base Sora's kit at load and a form's
//! when a Drive command first asks for it (the original loads the form's
//! object entry during the drive-start motion, FUN_1403e0630, and waits
//! for the load, FUN_14039e340).
use super::{
    BoneMatrices, ClipPoses, HURT_COUNT, LOCOMOTION, SORA_GUARD, SORA_HURT, Skin, WEAPON_BANK,
    WeaponMotion, clip_for, ptya_record, sound_triggers,
};
use bevy::prelude::*;
use data::{model_inspection, motion, object_collision, probe_source::ProbeSource, ptya};
use player::{Action, AttackStep, Clip, Clips, Params};
use std::{collections::HashMap, sync::Arc};

/// A motion from another file: its clip id, the body's and the weapon's.
pub type KitMotion = (u16, motion::SelectedMotion, Option<motion::SelectedMotion>);
/// What a kit is built from.
pub struct KitInputs<'a> {
    /// The form (obj+0xde0) this kit plays: 0 for base Sora.
    pub form: u8,
    pub actor: model_inspection::InspectionModel,
    pub weapon: model_inspection::InspectionModel,
    /// Slot 1's Keyblade (the form's own); the same model as slot 0 when
    /// absent.
    pub weapon2: Option<model_inspection::InspectionModel>,
    /// The two Keyblades' ATTACK spheres by collision group (their mdlx
    /// object-collision tables, bone 2): offset, radius.
    pub blades: [Blade; 2],
    /// Each Keyblade's reach ([`blade_reach`]).
    pub blade_reach: [f32; 2],
    /// The slot 0 Keyblade's own effects (`obj/<model>.a.us`), when the kit
    /// was built for a chosen Keyblade.
    pub weapon_pax: Option<data::object_effect::Pax>,
    pub weapon2_pax: Option<data::object_effect::Pax>,
    /// The slot 0 Keyblade's model name (`obj/<name>.mdlx`).
    pub weapon_name: String,
    /// The slot 0 Keyblade object's own sound bank (obj+0xbb0), which its
    /// motion's trigger-8 bank gate compares with (FUN_14040dd70 case 8);
    /// None: the Kingdom Key's [`WEAPON_BANK`].
    pub weapon_bank: Option<u16>,
    /// The same for slot 1's Keyblade (a form's second).
    pub weapon2_bank: Option<u16>,
    /// Actor joints carrying weapon slots 0 and 1 (SKLT primary and
    /// secondary bone); slot 1 only for forms with a second Keyblade.
    pub weapon_joint: usize,
    pub second_joint: Option<usize>,
    pub motion_set: motion::MotionSetSelection,
    /// Base Sora's set: a motion the form's set lacks is read from it
    /// [test-room choice; the original's handling of an absent slot was
    /// not traced].
    pub fallback: Option<motion::MotionSetSelection>,
    /// A body worn from the debug menu's Outfits page: a motion neither set
    /// holds becomes one the set does hold, so a body with few motions stands
    /// instead of failing to load [test-room choice].
    pub lenient: bool,
    /// The bones `motion_set` drives, on a body that shares only its first
    /// bones with the set's skeleton (`motion_eval::evaluate_shared`).
    pub shared_bones: usize,
    /// The Keyblade's own motion set at the same slots (attack volumes,
    /// swing sounds, key chain).
    pub weapon_motion_set: Option<motion::MotionSetSelection>,
    /// Slot 1's Keyblade motions (03system `wmst` row set × 2 + 1).
    pub second_weapon_motion_set: Option<motion::MotionSetSelection>,
    /// 00battle `ptya` and the actor's entry (objentry +0x4e).
    pub ptya: &'a [u8],
    pub ptya_pointer: usize,
    /// Cast motions to load (the magic table's), when the set holds them.
    pub spell_ids: Vec<u16>,
    /// Load the damage motions (an enemy can hit the player).
    pub hurt: bool,
    /// The actor's archive bytes (object collision, entry type 23).
    pub collision_archive: Option<Vec<u8>>,
    pub basic_fk: bool,
    pub params: Params,
    /// The object's own effects (its `.a.us` PAX), if installed.
    pub pax: Option<data::object_effect::Pax>,
    /// Motions its script starts by id (Limit Form's limits), loaded when
    /// the set holds them.
    pub scripted: Vec<u16>,
    /// Scripted motions from other files (the party limits' own sets): id,
    /// the motion and its Keyblade motion.
    pub external: Vec<KitMotion>,
}

/// A Keyblade's attack spheres by collision group: offset, radius.
pub type Blade = HashMap<u8, Vec<(Vec3, f32)>>;

/// The ATTACK spheres of a weapon object's collision table (kind 6, the
/// Keyblade bone 2) from its mdlx archive.
pub fn blade_spheres(archive: &[u8]) -> Blade {
    let table = data::bar::read_bar(archive).ok();
    let collision = table
        .as_ref()
        .and_then(|t| {
            t.entries
                .iter()
                .find(|e| e.entry_type == 23 && e.offset > 0 && e.size > 0)
        })
        .and_then(|e| archive.get(e.offset as usize..e.offset as usize + e.size as usize))
        .and_then(|b| object_collision::read(b).ok())
        .unwrap_or_default();
    let mut blade = Blade::new();
    for e in collision
        .iter()
        .filter(|e| e.kind == object_collision::ATTACK && e.bone == 2)
    {
        blade.entry(e.group).or_default().push((
            Vec3::new(
                e.position[0] as f32,
                e.position[1] as f32,
                e.position[2] as f32,
            ),
            e.radius as f32,
        ));
    }
    blade
}

/// An archive's object collision table (entry type 23), if it has one.
pub fn collision_entry(archive: &[u8]) -> Option<&[u8]> {
    let table = data::bar::read_bar(archive).ok()?;
    let entry = table
        .entries
        .iter()
        .find(|e| e.entry_type == 23 && e.offset > 0 && e.size > 0)?;
    archive.get(entry.offset as usize..entry.offset as usize + entry.size as usize)
}

/// The Kingdom Key's reach, for a kit that reads no Keyblade of its own.
pub const KINGDOM_KEY_REACH: f32 = -78.;

/// The Keyblade's reach along its blade bone: the x of the first shape of
/// kind 15 in its collision table. FUN_1403b5d40 (weapon slot matrix) returns
/// this for FUN_1403b50f0's codes 0x4003..0x4008, so 0x4003 / 0x4004 sit at
/// (reach, 0, 0) on the bone and 0x4007 / 0x4008 at half of it.
pub fn blade_reach(archive: &[u8]) -> f32 {
    let table = data::bar::read_bar(archive).ok();
    table
        .as_ref()
        .and_then(|t| {
            t.entries
                .iter()
                .find(|e| e.entry_type == 23 && e.offset > 0 && e.size > 0)
        })
        .and_then(|e| archive.get(e.offset as usize..e.offset as usize + e.size as usize))
        .and_then(|b| object_collision::read(b).ok())
        .and_then(|c| c.into_iter().find(|e| e.kind == 15))
        .map_or(KINGDOM_KEY_REACH, |e| f32::from(e.position[0]))
}

/// A built kit.
pub struct Kit {
    pub params: Params,
    pub clips: Clips,
    pub actions: Vec<((Action, bool), usize)>,
    pub clip_poses: Vec<ClipPoses>,
    pub actor: model_inspection::InspectionModel,
    pub weapon: model_inspection::InspectionModel,
    pub weapon2: Option<model_inspection::InspectionModel>,
    pub blades: [Blade; 2],
    pub weapon_pax: Option<data::object_effect::Pax>,
    pub weapon2_pax: Option<data::object_effect::Pax>,
    /// The slot 0 Keyblade's model name.
    pub weapon_name: String,
    /// The two Keyblades' own sound banks (None: the room's Kingdom Key),
    /// and the bank files read for them, for the room to register.
    pub weapon_banks: [Option<u16>; 2],
    pub bank_bytes: Vec<Vec<u8>>,
    /// HIT spheres (bone, offset, radius, high) and the TARGET shape's
    /// radius and height.
    pub body: Vec<(usize, Vec3, f32, bool)>,
    /// ATTACK shapes (kind 6) by collision group.
    pub attack: HashMap<u8, Vec<AttackShape>>,
    pub target_radius: f32,
    pub target_shape: Option<object_collision::Entry>,
    /// The HEAD shape (kind 0x11) camera mode 6 anchors on (FUN_1403b58c0).
    pub head_shape: Option<object_collision::Entry>,
    /// Push shapes (object collision kind 4; FUN_1403b4f10(obj, 4)).
    pub push_shapes: Vec<object_collision::Entry>,
    /// Body shapes (kind 1, groups on by default): obj+0xa00, the shapes
    /// battle objects push each other with (FUN_14040ad70).
    pub obj_shapes: Vec<object_collision::Entry>,
    /// The item point (FUN_1403b5650(obj, 8, -1)): the first kind-8 entry
    /// whose group is on by default, where an item's use sparkle starts
    /// (FUN_1403f6b30). Sora's sits on his hand bone.
    pub item_point: Option<object_collision::Entry>,
    pub target_lift: f32,
    pub body_lift: f32,
    pub heal_lift: f32,
    pub summary: serde_json::Value,
    pub set: Vec<ptya::PtyaEntry>,
    pub pax: Option<data::object_effect::Pax>,
    /// Weapon slots with a motion set (0 leaves the Keyblade unattached).
    pub weapon_motions: u8,
    /// The trigger tables of the motions scripts start by id (Limit
    /// Form's limits run on the object-script engine, which reads them).
    pub script_events: HashMap<u16, enemy::motion::MotionEvents>,
    /// The Keyblade's own motion once a script throws it (Limit Form).
    pub thrown: Option<Arc<ThrownMotion>>,
}

/// Strike Raid's Keyblade: once `limitform` lets it go (`obj_detach`) it
/// starts motion 235 of the form's Keyblade set on it (`motion_start(kb,
/// 235, 0)`, FUN_1403c86a0), 15 frames of its own spin and shape.
pub const THROWN_MOTION: u16 = 235;

/// A weapon motion played on the weapon object itself, not with its
/// holder's motion.
pub struct ThrownMotion {
    pub weapon: WeaponMotion,
    pub end: u32,
    pub loop_start: u32,
    pub key_start: u32,
}

impl ThrownMotion {
    /// The motion frame at tick `tick` (looping from the return frame).
    fn frame_at(&self, tick: u32) -> u32 {
        if self.end == 0 || tick < self.end {
            tick
        } else {
            let span = (self.end - self.loop_start).max(1);
            self.loop_start + (tick - self.end) % span
        }
    }

    /// `frame`'s bone matrices, for a Keyblade skinned on the GPU: the
    /// matrices `frame` skins its vertices with.
    pub fn bones(&self, tick: u32) -> Option<Vec<Mat4>> {
        let f = self.frame_at(tick);
        let (matrices, _) = self
            .weapon
            .skinning
            .evaluated_matrices(&self.weapon.motion, (self.key_start + f) as f32)
            .ok()?;
        Some(matrices.iter().map(Mat4::from_cols_array_2d).collect())
    }

    /// The weapon's vertices in its own space at motion tick `tick`
    /// (looping from the motion's return frame).
    pub fn frame(&self, tick: u32) -> Option<Vec<Vec3>> {
        let f = self.frame_at(tick);
        let (pose, _) = self
            .weapon
            .skinning
            .sample_evaluated(&self.weapon.motion, (self.key_start + f) as f32)
            .ok()?;
        Some(
            pose.position_bits
                .iter()
                .map(|p| Vec3::from_array(p.map(f32::from_bits)))
                .collect(),
        )
    }
}

/// How many motion ids a lenient kit tries for its stand-in motion.
const STAND_IN_IDS: u16 = 256;

/// Reads `ids` from the set, falling back to `fallback` for absent ones;
/// an id in neither is an error, or when `lenient` the set's first motion.
fn read_with_fallback(
    source: &ProbeSource,
    set: &motion::MotionSetSelection,
    fallback: Option<&motion::MotionSetSelection>,
    lenient: bool,
    ids: &[u16],
) -> Result<Vec<motion::SelectedMotion>, Box<dyn std::error::Error>> {
    // A mod's set need not hold every motion the kit asks for (a character
    // swap keeps the ones its author made): the set's first motion stands
    // in for a missing one, as for the kits read leniently.
    let lenient = lenient || data::mod_files::provides(&set.name_hash);
    let mut found = motion::read_motion_ids_optional(source, set, ids)?;
    if found.iter().any(Option::is_none)
        && let Some(f) = fallback
    {
        let missing: Vec<u16> = ids
            .iter()
            .zip(&found)
            .filter(|(_, m)| m.is_none())
            .map(|(&id, _)| id)
            .collect();
        let mut more = motion::read_motion_ids_optional(source, f, &missing)?.into_iter();
        for m in found.iter_mut().filter(|m| m.is_none()) {
            *m = more.next().flatten();
        }
    }
    if lenient {
        for m in found.iter_mut().filter(|m| m.is_none()) {
            for id in 0..STAND_IN_IDS {
                *m = motion::read_motion_ids_optional(source, set, &[id])?
                    .pop()
                    .flatten();
                if m.is_some() {
                    break;
                }
            }
        }
    }
    ids.iter()
        .zip(found)
        .map(|(id, m)| m.ok_or_else(|| format!("motion {id:#x} absent from the set").into()))
        .collect()
}

/// `Skinning::sample_evaluated` without skinning the vertices: the clips
/// that keep their joints are skinned when shown, so loading needs only the
/// joints' matrices (the same matrices, in the same layout). Raw-matrix
/// motions keep their vertices and go through `sample_evaluated`.
fn evaluate_matrices(
    skinning: &data::model_pose::Skinning,
    motion: &data::motion::InterpolatedMotion,
    frame: f32,
    shared: usize,
) -> std::io::Result<(data::model_pose::ModelPose, data::motion_eval::Evaluated)> {
    if motion.raw.is_some() {
        return skinning.sample_evaluated(motion, frame);
    }
    let evaluated = data::motion_eval::evaluate_shared(&skinning.bones, motion, frame, shared)?;
    let matrix_bits = evaluated.joints[..skinning.bones.len()]
        .iter()
        .map(|w| {
            let m = w.matrix();
            std::array::from_fn(|i| m[i / 4][i % 4].to_bits())
        })
        .collect();
    Ok((
        data::model_pose::ModelPose {
            profile: data::model_pose::PoseProfile::Legacy,
            arithmetic_profile: "motion_eval_ik_constraints_v1",
            matrix_bits,
            position_bits: Vec::new(),
            runtime_verified: false,
        },
        evaluated,
    ))
}

/// One ATTACK shape of the object (type-23 kind 6): on a bone, or on the
/// object's origin (bone code 0x4000, FUN_1403b50f0), as Explosion's and
/// Finishing Leap's groups 19 and 18 are. A round shape (kind 0) is an
/// ellipsoid of its radius and height; its centre is lifted by the entry's
/// height offset.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AttackShape {
    /// None: the object's origin.
    pub bone: Option<usize>,
    pub offset: Vec3,
    /// Added to the centre's height after the bone (the entry's +0xe).
    pub lift: f32,
    pub radius: f32,
    pub height: f32,
}

impl AttackShape {
    /// The shape of a type-23 entry, or None for an attachment other than a
    /// bone or the plain origin (0x4001.., FUN_1403b5450's bone pairs).
    pub fn of(e: &object_collision::Entry, bones: usize) -> Option<Self> {
        let position = Vec3::from_array(e.position.map(f32::from));
        let (bone, offset) = match e.bone {
            0x4000 => (None, super::enemy_combat::origin_offset(position)),
            b if (0..bones as i16).contains(&b) => (Some(b as usize), position),
            _ => return None,
        };
        let radius = f32::from(e.radius);
        Some(AttackShape {
            bone,
            offset,
            lift: f32::from(e.position_height),
            radius,
            height: if e.shape == object_collision::SPHERE {
                radius
            } else {
                f32::from(e.height)
            },
        })
    }

    /// The centre for a frame's bone matrices (model space, root removed),
    /// the object standing at `at` turned by `turn`.
    pub fn centre(&self, bones: &BoneMatrices, at: Vec3, turn: Quat) -> Option<Vec3> {
        let local = match self.bone {
            None => self.offset,
            Some(b) => bones.get(&b)?.transform_point3(self.offset),
        };
        Some(at + turn * (local + Vec3::Y * self.lift))
    }
}

/// A clip's frames and its evaluation statistics (constraints, IK chains,
/// expressions, unsupported constraints).
type BuiltClip = std::io::Result<(ClipPoses, [usize; 4])>;

/// FUN_1403b58c0's entry: the first HEAD shape (kind 0x11) whose group is
/// on (FUN_1403c9b80, FUN_1403ba550; here the groups on by default).
fn first_head(shapes: &[object_collision::Entry], groups: u32) -> Option<object_collision::Entry> {
    shapes
        .iter()
        .find(|c| c.kind == object_collision::HEAD && groups >> (c.group & 31) & 1 != 0)
        .copied()
}

/// [`first_head`] of a model archive's collision list (entry type 23).
pub fn head_shape(archive: &[u8]) -> Option<object_collision::Entry> {
    let table = super::bar_entry_typed(archive, 23).ok()?;
    let shapes = object_collision::read(table).ok()?;
    first_head(&shapes, object_collision::default_groups(table).ok()?)
}

/// Builds every job on up to 8 threads (each takes every n-th job) and
/// returns the results in the jobs' order. The clips are independent, so
/// the order they finish in does not matter.
fn build_all<J: Sync, R: Send>(jobs: &[J], build: &(impl Fn(&J) -> R + Sync)) -> Vec<R> {
    let threads = std::thread::available_parallelism()
        .map_or(1, |n| n.get())
        .clamp(1, 8);
    let mut built: Vec<Option<R>> = (0..jobs.len()).map(|_| None).collect();
    std::thread::scope(|scope| {
        let workers: Vec<_> = (0..threads)
            .map(|t| {
                scope.spawn(move || {
                    jobs.iter()
                        .enumerate()
                        .skip(t)
                        .step_by(threads)
                        .map(|(i, job)| (i, build(job)))
                        .collect::<Vec<_>>()
                })
            })
            .collect();
        for worker in workers {
            for (i, result) in worker.join().expect("clip worker") {
                built[i] = Some(result);
            }
        }
    });
    built
        .into_iter()
        .map(|r| r.expect("every clip built"))
        .collect()
}

/// What `load_kit`'s clip build reads of the kit being loaded: the models,
/// their skins and bones, the weapon motions and the shapes.
struct ClipBuild<'a> {
    weapon: &'a model_inspection::InspectionModel,
    weapon2: &'a Option<model_inspection::InspectionModel>,
    body: &'a Vec<(usize, Vec3, f32, bool)>,
    effect_bones: &'a Vec<usize>,
    attack_bones: &'a Vec<usize>,
    target_shape: &'a Option<object_collision::Entry>,
    actor: &'a model_inspection::InspectionModel,
    weapon_motions: &'a [HashMap<usize, motion::SelectedMotion>; 2],
    basic_fk: bool,
    shared_bones: usize,
    skin: &'a Arc<Skin>,
    weapon_joint: usize,
    second_joint: Option<usize>,
    weapon_skins: &'a [Arc<data::model_pose::Skinning>; 2],
    weapon_bank: Option<u16>,
    weapon2_bank: Option<u16>,
    /// Each Keyblade's reach (`blade_reach`).
    blade_reach: [f32; 2],
}

/// One clip's frames: what is evaluated when shown, the matrices the
/// simulation reads, and the evaluation statistics.
fn build_clip(
    cx: &ClipBuild<'_>,
    selected: &motion::SelectedMotion,
    end: u32,
    key_start: u32,
) -> BuiltClip {
    let weapon = cx.weapon;
    let weapon2 = cx.weapon2;
    let body = cx.body;
    let effect_bones = cx.effect_bones;
    let attack_bones = cx.attack_bones;
    let target_shape = cx.target_shape;
    let actor = cx.actor;
    let weapon_motions = cx.weapon_motions;
    let basic_fk = cx.basic_fk;
    let shared_bones = cx.shared_bones;
    let skin = cx.skin;
    let weapon_joint = cx.weapon_joint;
    let second_joint = cx.second_joint;
    let weapon_skins = cx.weapon_skins;
    let weapon_bank = cx.weapon_bank;
    let weapon2_bank = cx.weapon2_bank;
    let blade_reach = cx.blade_reach;
    let mut stats = [0usize; 4];
    let mut frames = Vec::with_capacity(end as usize);
    let mut frame_bones = Vec::new();
    let mut has_joints = false;
    let mut hand = Vec::with_capacity(end as usize);
    let mut hand2 = Vec::new();
    let mut root = Vec::with_capacity(end as usize);
    let mut blade = Vec::new();
    let mut blade2 = Vec::new();
    // FUN_1401a7af0's return: the blade bone's length (record +0x1c),
    // which a swing trail's ratios multiply (FUN_1403b54f0).
    let bone_length = |m: &model_inspection::InspectionModel| {
        m.skinning
            .bones
            .get(2)
            .map_or(0., |b| f32::from_bits(b.transform_bits[3]))
    };
    let blade_length = [
        bone_length(weapon),
        bone_length(weapon2.as_ref().unwrap_or(weapon)),
    ];
    let mut body_frames = Vec::new();
    // The bones a created move places its parts on (`move_runner`).
    let move_bones: Vec<usize> = crate::mods::created_moves()
        .unwrap_or_default()
        .iter()
        .flat_map(|m| {
            let hits = m.hits.iter().filter_map(|(h, _)| h.shape.map(|s| s.anchor));
            let effects = m.timeline.effects.iter().map(|e| e.anchor);
            hits.chain(effects).collect::<Vec<_>>()
        })
        .filter_map(|a| match a {
            data::creations::MoveAnchor::Bone(b) => Some(usize::from(b)),
            _ => None,
        })
        .collect();
    let body_bones: Arc<[usize]> = {
        let mut ids: Vec<usize> = body
            .iter()
            .map(|&(b, ..)| b)
            .chain(effect_bones.iter().copied())
            .chain(attack_bones.iter().copied())
            .chain(move_bones.iter().copied())
            .chain(
                target_shape
                    .filter(|s| s.bone >= 0 && s.bone != 0x4000)
                    .map(|s| s.bone as usize),
            )
            .filter(|&b| b < actor.skinning.bones.len())
            .collect();
        ids.sort_unstable();
        ids.dedup();
        ids.into()
    };
    // Attack volumes: the weapon motion's range triggers 10.
    let own_hits = |m: &motion::SelectedMotion| -> Vec<(u32, u32, u16, u8)> {
        m.triggers
            .iter()
            .flat_map(|t| &t.records.ranges)
            .filter(|r| r.trigger == 10 && r.parameters.len() >= 2)
            .map(|r| {
                (
                    r.start_frame.max(0) as u32,
                    if r.end_frame < 0 {
                        end
                    } else {
                        r.end_frame as u32
                    },
                    r.parameters[0] as u16,
                    r.parameters[1] as u8,
                )
            })
            .collect()
    };
    let hits = weapon_motions[0]
        .get(&selected.slot)
        .map(own_hits)
        .unwrap_or_default();
    let hits2 = weapon_motions[1]
        .get(&selected.slot)
        .map(own_hits)
        .unwrap_or_default();
    // The weapon motion's range trigger 12 marks the swing trail
    // (each slot's own motion).
    let trail_windows = |k: usize| -> Vec<(u32, u32)> {
        weapon_motions[k]
            .get(&selected.slot)
            .map(|m| {
                m.triggers
                    .iter()
                    .flat_map(|t| &t.records.ranges)
                    .filter(|r| r.trigger == 12)
                    .map(|r| {
                        (
                            r.start_frame.max(0) as u32,
                            if r.end_frame < 0 {
                                end
                            } else {
                                r.end_frame as u32
                            },
                        )
                    })
                    .collect()
            })
            .unwrap_or_default()
    };
    let trails = trail_windows(0);
    let trails2 = trail_windows(1);
    for offset in 0..=end {
        let frame = key_start + offset;
        for (k, blade_k) in [&mut blade, &mut blade2].into_iter().enumerate() {
            if let Some(own) = weapon_motions[k].get(&selected.slot) {
                let model = if k == 1 {
                    weapon2.as_ref().unwrap_or(weapon)
                } else {
                    weapon
                };
                let (bones, _) = model
                    .skinning
                    .evaluated_matrices(&own.motion, frame as f32)?;
                if let Some(m) = bones.get(2) {
                    blade_k.push(Mat4::from_cols_array_2d(m));
                }
            }
        }
        let pose = if basic_fk {
            root.push(Vec3::ZERO);
            actor.skinning.sample_fk(&selected.motion, frame)?
        } else {
            let (mut pose, evaluated) = evaluate_matrices(
                &actor.skinning,
                &selected.motion,
                frame as f32,
                shared_bones,
            )?;
            // Root motion moves the player; the rendered pose
            // stays at the player origin.
            let r = evaluated.root_translation;
            root.push(Vec3::from_array(r));
            // Raw-matrix motions have no joints to blend; the
            // others are evaluated and skinned when shown
            // (`ClipPoses::posed`).
            has_joints = evaluated.joints.len() >= skin.parents.len();
            for p in &mut pose.position_bits {
                *p = std::array::from_fn(|i| (f32::from_bits(p[i]) - r[i]).to_bits());
            }
            for m in &mut pose.matrix_bits {
                for i in 0..3 {
                    m[12 + i] = (f32::from_bits(m[12 + i]) - r[i]).to_bits();
                }
            }
            let s = evaluated.stats;
            stats[0] += s.constraints_applied;
            stats[1] += s.ik_chains_solved;
            stats[2] += s.expressions_applied;
            stats[3] += s.unsupported_constraints;
            pose
        };
        body_frames.push(BoneMatrices {
            bones: body_bones.clone(),
            matrices: body_bones
                .iter()
                .map(|&b| Mat4::from_cols_array(&pose.matrix_bits[b].map(f32::from_bits)))
                .collect(),
        });
        // Row-vector matrices: the row-major words are Bevy's
        // column-major layout of the same transform.
        hand.push(Mat4::from_cols_array(
            &pose.matrix_bits[weapon_joint].map(f32::from_bits),
        ));
        if let Some(j) = second_joint {
            hand2.push(Mat4::from_cols_array(
                &pose.matrix_bits[j].map(f32::from_bits),
            ));
        }
        if !has_joints {
            frames.push(
                pose.position_bits
                    .iter()
                    .map(|p| Vec3::from_array(p.map(f32::from_bits)))
                    .collect(),
            );
            frame_bones.push(
                pose.matrix_bits
                    .iter()
                    .map(|m| Mat4::from_cols_array(&m.map(f32::from_bits)))
                    .collect(),
            );
        }
    }
    // The faces the motion asks for (range trigger 0x17).
    let faces = selected
        .triggers
        .iter()
        .flat_map(|t| &t.records.ranges)
        .filter(|r| r.trigger == 0x17)
        .filter_map(|r| {
            Some((
                r.start_frame.max(0) as u32,
                if r.end_frame < 0 {
                    end
                } else {
                    r.end_frame as u32
                },
                *r.parameters.first()? as u16,
            ))
        })
        .collect();
    Ok((
        ClipPoses {
            faces,
            frames,
            frame_bones,
            motion: has_joints.then(|| Arc::new(selected.motion.clone())),
            key_start,
            skin: Some(skin.clone()),
            weapon: hand,
            weapon2: hand2,
            weapon_motions: std::array::from_fn(|k| {
                weapon_motions[k]
                    .get(&selected.slot)
                    .map(|own| WeaponMotion {
                        motion: Arc::new(own.motion.clone()),
                        skinning: weapon_skins[k].clone(),
                    })
            }),
            root,
            blade,
            blade2,
            blade_length,
            blade_reach,
            hits,
            hits2,
            trails,
            trails2,
            actor_hits: own_hits(selected),
            body: body_frames,
            sounds: weapon_motions[0]
                .get(&selected.slot)
                .map(|own| sound_triggers(own, weapon_bank.map_or(WEAPON_BANK, |b| b as i16)))
                .unwrap_or_default(),
            // Slot 1's Keyblade plays the same slot (FUN_1403c8cd0); a
            // Keyblade with no bank record passes no gated trigger.
            sounds2: weapon_motions[1]
                .get(&selected.slot)
                .map(|own| sound_triggers(own, weapon2_bank.map_or(-1, |b| b as i16)))
                .unwrap_or_default(),
        },
        stats,
    ))
}

pub fn load_kit(source: &ProbeSource, k: KitInputs) -> Result<Kit, Box<dyn std::error::Error>> {
    let KitInputs {
        form,
        actor,
        weapon,
        weapon2,
        blades,
        blade_reach,
        weapon_pax,
        weapon2_pax,
        weapon_name,
        weapon_bank,
        weapon2_bank,
        weapon_joint,
        second_joint,
        motion_set,
        fallback,
        lenient,
        shared_bones,
        weapon_motion_set,
        second_weapon_motion_set,
        ptya: ptya_bytes,
        ptya_pointer,
        spell_ids,
        hurt,
        collision_archive,
        basic_fk,
        params,
        pax,
        scripted,
        external,
    } = k;
    // Bones the object's bound effects follow (element flag 1, bone below
    // 0x4000), kept per frame with the HIT bones.
    let effect_bones: Vec<usize> = pax
        .iter()
        .flat_map(|p| &p.elements)
        .filter(|e| e.flags & 1 != 0 && (0..0x4000).contains(&e.bone))
        .map(|e| e.bone as usize)
        .chain(
            pax.iter()
                .flat_map(|p| &p.elements)
                .filter(|e| e.flags & 0x10000 != 0)
                .flat_map(|e| [e.bone_pos.bone_a as usize, e.bone_pos.bone_b as usize]),
        )
        .filter(|&b| b < actor.skinning.bones.len())
        .collect();
    if weapon_joint >= actor.skinning.bones.len()
        || second_joint.is_some_and(|j| j >= actor.skinning.bones.len())
    {
        return Err("weapon joint outside the actor skeleton".into());
    }
    let table = ptya::read_table(ptya_bytes)?;
    let set = ptya::read_set(ptya_bytes, &table, ptya_pointer)?;
    // Every record of the player's PTYA set: the attack command chooses
    // among them per press (player::ptya). Each distinct motion loads
    // once.
    let records: Vec<player::ptya::Record> = set.iter().map(ptya_record).collect();
    let mut attack_motions: Vec<u16> = Vec::new();
    for e in &set {
        if e.motion_id != 0 && !attack_motions.contains(&e.motion_id) {
            attack_motions.push(e.motion_id);
        }
    }
    // A form's set may lack the base cast motions (Valor cannot cast).
    let present = motion::read_motion_ids_optional(source, &motion_set, &spell_ids)?;
    let spell_ids: Vec<u16> = spell_ids
        .iter()
        .zip(&present)
        .filter(|(_, m)| m.is_some() || form == 0 && !lenient)
        .map(|(&id, _)| id)
        .collect();
    for &m in &spell_ids {
        if !attack_motions.contains(&m) {
            attack_motions.push(m);
        }
    }
    let present = motion::read_motion_ids_optional(source, &motion_set, &scripted)?;
    let script_events: HashMap<u16, enemy::motion::MotionEvents> = scripted
        .iter()
        .zip(&present)
        .filter_map(|(&id, m)| Some((id, super::party_limit::events_of(m.as_ref()?))))
        .collect();
    let scripted: Vec<u16> = scripted
        .iter()
        .zip(&present)
        .filter(|(_, m)| m.is_some())
        .map(|(&id, _)| id)
        .collect();
    for &m in &scripted {
        if !attack_motions.contains(&m) {
            attack_motions.push(m);
        }
    }
    if attack_motions.is_empty() {
        return Err("PTYA set has no attack motions".into());
    }
    let fb = fallback.as_ref();
    let mut ids: Vec<u16> = LOCOMOTION.iter().map(|&(_, id)| id).collect();
    let mut motions = read_with_fallback(source, &motion_set, fb, lenient, &ids)?;
    motions.extend(read_with_fallback(
        source,
        &motion_set,
        fb,
        lenient,
        &attack_motions,
    )?);
    ids.extend(&attack_motions);
    // Field-mode (weapon put away) idle/walk/run through the same public
    // chooser with battle=false, has_weapon=false.
    let field = |s: &motion::MotionSetSelection| motion::MotionSetSelection {
        battle: false,
        has_weapon: false,
        ..s.clone()
    };
    let field_fb = fb.map(field);
    motions.extend(read_with_fallback(
        source,
        &field(&motion_set),
        field_fb.as_ref(),
        lenient,
        &[0, 1, 2],
    )?);
    ids.extend([0, 1, 2]);
    let battle_count = ids.len() - 3;
    // Damage reactions (motion ids 10..13) when an enemy can hit Sora.
    let hurt_count = if hurt {
        motions.extend(read_with_fallback(
            source,
            &motion_set,
            fb,
            lenient,
            &SORA_HURT,
        )?);
        ids.extend(SORA_HURT);
        SORA_HURT.len()
    } else {
        0
    };
    // Guard (PTYA 0x0b → motion 173), its success recoil (motion 42) and the
    // recoil of a swing that met the map (motion 0x29).
    motions.extend(read_with_fallback(
        source,
        &motion_set,
        fb,
        lenient,
        &SORA_GUARD,
    )?);
    ids.extend(SORA_GUARD);
    // The drive-start (0x34) and drive-in (0x35) motions: base Sora's set
    // holds 0x34, the forms' sets 0x35 (FUN_14040ce60, FUN_140405630).
    let drive_ids = [0x34u16, 0x35];
    let drive_found = motion::read_motion_ids_optional(source, &motion_set, &drive_ids)?;
    let drive_present: Vec<bool> = drive_found.iter().map(Option::is_some).collect();
    motions.extend(drive_found.into_iter().flatten());
    ids.extend(
        drive_ids
            .iter()
            .zip(&drive_present)
            .filter(|(_, p)| **p)
            .map(|(&id, _)| id),
    );
    // The growth abilities' motions (201..209): the set's own, else base
    // Sora's.
    let mut growth_found =
        motion::read_motion_ids_optional(source, &motion_set, &player::growth::MOTIONS)?;
    if let Some(f) = fb {
        let base = motion::read_motion_ids_optional(source, f, &player::growth::MOTIONS)?;
        for (g, b) in growth_found.iter_mut().zip(base) {
            if g.is_none() {
                *g = b;
            }
        }
    }
    let growth_ids: Vec<u16> = player::growth::MOTIONS
        .iter()
        .zip(&growth_found)
        .filter(|(_, m)| m.is_some())
        .map(|(&id, _)| id)
        .collect();
    motions.extend(growth_found.into_iter().flatten());
    ids.extend(&growth_ids);
    // Field walk and run with the Keyblade in hand (FUN_1403d7640 turns
    // FUN_1403c7c50's order to 3, 2, 0, 1: slots 7, 11).
    let lowered = |s: &motion::MotionSetSelection| motion::MotionSetSelection {
        battle: false,
        has_weapon: true,
        ..s.clone()
    };
    let lowered_fb = fb.map(lowered);
    motions.extend(read_with_fallback(
        source,
        &lowered(&motion_set),
        lowered_fb.as_ref(),
        lenient,
        &[1, 2],
    )?);
    ids.extend([1, 2]);
    // Motion 6, which FUN_1403c88c0 plays when idle changes stance: the draw
    // (order 0, 1, 3, 2: slot 24) and the put-away (2, 3, 1, 0: slot 27).
    let draw_found = motion::read_motion_ids_optional(source, &motion_set, &[6])?
        .pop()
        .flatten();
    let put_away_found = motion::read_motion_ids_optional(source, &field(&motion_set), &[6])?
        .pop()
        .flatten();
    let has_draw = draw_found.is_some();
    let has_put_away = put_away_found.is_some();
    for m in [draw_found, put_away_found].into_iter().flatten() {
        ids.push(6);
        motions.push(m);
    }
    // Motions from other files, after everything read from the set.
    let external_at = ids.len();
    let mut external_weapons = Vec::new();
    // A motion made for another skeleton (a capture of another rig, a chest's
    // on a worn body) is left out rather than refusing the kit.
    let bones = actor.skinning.bones.len();
    let fits = |m: &motion::SelectedMotion| {
        m.motion.raw.is_none()
            && (m.motion.bone_count == bones
                || shared_bones < bones && m.motion.bone_count <= bones)
    };
    let external: Vec<KitMotion> = external
        .into_iter()
        .filter(|(id, body, _)| {
            let ok = fits(body);
            if !ok {
                eprintln!("kit motion {id:#x}: made for another skeleton; left out");
            }
            ok
        })
        .collect();
    let external_ids: Vec<u16> = external.iter().map(|e| e.0).collect();
    for (id, body, weapon) in external {
        ids.push(id);
        external_weapons.push((body.slot, weapon));
        motions.push(body);
    }
    // HIT spheres (object collision type 2), for enemy attacks.
    let mut target_radius = 0f32;
    let mut target_shape = None;
    // The foot table (FUN_1403c8070): the collision entries of kind 10,
    // then 11, whose group is on; each names its bone's parent as the leg
    // chain's top and its height as the distance kept above the ground.
    let mut feet = Vec::new();
    let mut push_shapes = Vec::new();
    let mut obj_shapes = Vec::new();
    let mut head_shape = None;
    let mut target_lift = 70f32;
    let mut item_point = None;
    // Bone codes 0x4001 and 0x4009 (FUN_1403b50f0): the first type-1 and
    // type-9 collision entries' centres, here above the object's origin.
    let (mut body_lift, mut heal_lift) = (85f32, 105f32);
    let body: Vec<(usize, Vec3, f32, bool)> = match &collision_archive {
        Some(archive) => {
            let shapes = object_collision::read(super::bar_entry_typed(archive, 23)?)?;
            push_shapes = shapes.iter().filter(|c| c.kind == 4).copied().collect();
            let groups = object_collision::default_groups(super::bar_entry_typed(archive, 23)?)?;
            for (kind, down) in [(10u8, false), (11, true)] {
                feet.extend(
                    shapes
                        .iter()
                        .filter(|c| c.kind == kind && c.group < 32 && groups >> c.group & 1 != 0)
                        .filter_map(|c| {
                            let bone = actor.skinning.bones.get(usize::try_from(c.bone).ok()?)?;
                            Some(data::motion_eval::Foot {
                                top: usize::try_from(bone.header_i32[1]).ok()?,
                                offset: f32::from(c.height),
                                down,
                            })
                        }),
                );
            }
            obj_shapes = shapes
                .iter()
                .filter(|c| c.kind == 1 && groups >> (c.group & 31) & 1 != 0)
                .copied()
                .collect();
            // FUN_1403b58c0: the first HEAD entry (kind 0x11) whose group is
            // on (FUN_1403c9b80, FUN_1403ba550; here the groups on by default).
            head_shape = first_head(&shapes, groups);
            item_point = shapes
                .iter()
                .find(|c| c.kind == 8 && c.group < 32 && groups >> c.group & 1 != 0)
                .copied();
            // FUN_1403d7520 reads the attacker's TARGET shape (kind 3) via
            // FUN_1403b5650(obj, 3, -1) / FUN_1403c9c00.
            if let Some(c) = shapes
                .iter()
                .find(|c| c.kind == object_collision::TARGET && c.group == 0)
                .or_else(|| shapes.iter().find(|c| c.kind == object_collision::TARGET))
            {
                target_shape = Some(*c);
                target_radius = c.radius as f32;
                target_lift = c.position_height as f32;
            }
            if let Some(c) = shapes.iter().find(|c| c.kind == 1 && c.group == 0) {
                body_lift = c.position_height as f32;
            }
            if let Some(c) = shapes.iter().find(|c| c.kind == 9 && c.group == 0) {
                heal_lift = c.position_height as f32;
            }
            shapes
                .iter()
                .filter(|c| c.kind == object_collision::HIT && c.group == 0 && c.bone >= 0)
                .map(|c| {
                    (
                        c.bone as usize,
                        Vec3::new(
                            c.position[0] as f32,
                            c.position[1] as f32,
                            c.position[2] as f32,
                        ),
                        c.radius as f32,
                        matches!(c.argument, 0 | 2 | 3 | 4 | 5),
                    )
                })
                .collect()
        }
        None => Vec::new(),
    };
    // The Keyblades' motion controllers are children of the player's
    // (FUN_1403c8e90): each plays the player's motion slot.
    let mut attack: HashMap<u8, Vec<AttackShape>> = HashMap::new();
    if let Some(archive) = &collision_archive {
        for c in object_collision::read(super::bar_entry_typed(archive, 23)?)?
            .iter()
            .filter(|c| c.kind == object_collision::ATTACK)
        {
            if let Some(shape) = AttackShape::of(c, actor.skinning.bones.len()) {
                attack.entry(c.group).or_default().push(shape);
            }
        }
    }
    let attack_bones: Vec<usize> = attack.values().flatten().filter_map(|a| a.bone).collect();
    let mut weapon_motions: [HashMap<usize, motion::SelectedMotion>; 2] = Default::default();
    for (k, set) in [&weapon_motion_set, &second_weapon_motion_set]
        .into_iter()
        .enumerate()
    {
        let Some(set) = set else { continue };
        let found = motion::read_motion_ids_optional(source, set, &ids[..battle_count])?;
        for (selected, own) in found.into_iter().zip(&motions) {
            if let Some(selected) = selected {
                weapon_motions[k].insert(own.slot, selected);
            }
        }
        // The guard volumes (ATKP 161/162) live in the weapon's motions.
        let guard_at = battle_count + 3 + hurt_count;
        let found = motion::read_motion_ids_optional(source, set, &SORA_GUARD)?;
        for (selected, own) in found
            .into_iter()
            .zip(&motions[guard_at..guard_at + SORA_GUARD.len()])
        {
            if let Some(selected) = selected {
                weapon_motions[k].insert(own.slot, selected);
            }
        }
        // The Keyblade plays the player's slot (FUN_1403c8cd0), in every
        // motion: a slot its set lacks hides it (FUN_1403efa60).
        let slots: Vec<usize> = motions
            .iter()
            .map(|m| m.slot)
            .filter(|s| !weapon_motions[k].contains_key(s))
            .collect();
        let found =
            motion::read_slots_optional(source, &set.index, set.ordinal, set.name_hash, &slots)?;
        for (slot, selected) in slots.into_iter().zip(found) {
            if let Some(selected) = selected {
                weapon_motions[k].insert(slot, selected);
            }
        }
    }

    for (slot, weapon) in external_weapons {
        if let Some(w) = weapon {
            weapon_motions[0].insert(slot, w);
        }
    }
    // Precompute every frame of every clip; undefined basic-FK frames reject
    // the session instead of substituting a pose.
    let skin = Arc::new(Skin {
        feet,
        skinning: actor.skinning.clone(),
        parents: actor
            .skinning
            .bones
            .iter()
            .map(|b| b.header_i32[1])
            .collect(),
        helpers: actor
            .skinning
            .bones
            .iter()
            .map(|b| b.header_i32[3] & 1 != 0)
            .collect(),
        lengths: data::motion_eval::bone_lengths(&actor.skinning.bones),
        weapon_joint,
        shared_bones,
    });
    // Each slot's weapon, whose own motions are skinned when shown.
    let weapon_skins = [
        Arc::new(weapon.skinning.clone()),
        Arc::new(weapon2.as_ref().unwrap_or(&weapon).skinning.clone()),
    ];
    // A kit whose scripts play motions of their own (Limit Form) also
    // keeps the Keyblade's thrown motion.
    let thrown = match (&weapon_motion_set, script_events.is_empty()) {
        (Some(set), false) => motion::read_motion_ids_optional(source, set, &[THROWN_MOTION])?
            .into_iter()
            .next()
            .flatten()
            .and_then(|m| {
                let (clip, key_start) = clip_for(&m).ok()?;
                Some(Arc::new(ThrownMotion {
                    weapon: WeaponMotion {
                        motion: Arc::new(m.motion),
                        skinning: weapon_skins[0].clone(),
                    },
                    end: clip.end,
                    loop_start: clip.loop_start,
                    key_start,
                }))
            }),
        _ => None,
    };
    let cx = ClipBuild {
        weapon: &weapon,
        weapon2: &weapon2,
        body: &body,
        effect_bones: &effect_bones,
        attack_bones: &attack_bones,
        target_shape: &target_shape,
        actor: &actor,
        weapon_motions: &weapon_motions,
        basic_fk,
        shared_bones,
        skin: &skin,
        weapon_joint,
        second_joint,
        weapon_skins: &weapon_skins,
        weapon_bank,
        weapon2_bank,
        blade_reach,
    };
    let build = |selected: &motion::SelectedMotion, end: u32, key_start: u32| -> BuiltClip {
        build_clip(&cx, selected, end, key_start)
    };
    let mut jobs: Vec<(&motion::SelectedMotion, u32, u32)> = Vec::new();
    let mut clip_list: Vec<(Clip, usize)> = Vec::new();
    let mut by_slot: HashMap<usize, usize> = HashMap::new();
    let mut slots = Vec::new();
    for selected in &motions {
        let (mut clip, key_start) = clip_for(selected)?;
        clip.slot = selected.slot;
        // Range 35 opens the combo window only for its own motion id
        // (FUN_14040d810 case 0x23).
        let own_id = ids[clip_list.len()];
        // A worn body's scene motions name no actionable range; its standing
        // and running must still answer the stick [test-room choice].
        if lenient && LOCOMOTION.iter().any(|&(_, id)| id == own_id) && clip.actionable.is_empty() {
            clip.actionable.push((0, clip.end));
        }
        for record in selected.triggers.iter().flat_map(|t| &t.records.ranges) {
            if record.trigger == 35 && record.parameters.first().map(|&m| m as u16) == Some(own_id)
            {
                let start = record.start_frame.max(0) as u32;
                let stop = if record.end_frame < 0 {
                    clip.end
                } else {
                    record.end_frame as u32
                };
                clip.combo_windows.push((start, stop));
            }
        }
        let index = match by_slot.get(&selected.slot) {
            Some(&i) => i,
            None => {
                // Evaluated below, every new clip on its own thread.
                jobs.push((selected, clip.end, key_start));
                by_slot.insert(selected.slot, jobs.len() - 1);
                jobs.len() - 1
            }
        };
        slots.push(serde_json::json!({"motion_id":ids[clip_list.len()],"slot":selected.slot,"sha256":selected.sha256,
            "end_ticks":clip.end,"loop_start":clip.loop_start,"combo_windows":clip.combo_windows,
            "blend_to_idle":clip.blend_to_idle,"no_gravity":clip.no_gravity,"command_lockout":clip.command_lockout,"no_first_person":clip.no_first_person,"actionable":clip.actionable,
            "inertia":clip.inertia,"turn_to_target":clip.turn_to_target,"face_target":clip.face_target,"takeoff":clip.takeoff,"effects":clip.effects}));
        clip_list.push((clip, index));
    }
    let built = build_all(&jobs, &|&(selected, end, key_start)| {
        build(selected, end, key_start)
    });
    let mut clip_poses = Vec::with_capacity(jobs.len());
    let mut eval_totals = [0usize; 4];
    for result in built {
        let (poses, stats) = result?;
        for (total, s) in eval_totals.iter_mut().zip(stats) {
            *total += s;
        }
        clip_poses.push(poses);
    }
    for (slot, (_, index)) in slots.iter_mut().zip(&clip_list) {
        let root = &clip_poses[*index].root;
        slot["root_start"] = serde_json::json!(root.first().map(|r| r.to_array()));
        slot["root_end"] = serde_json::json!(root.last().map(|r| r.to_array()));
    }
    let step = |entry: &ptya::PtyaEntry, (clip, index): &(Clip, usize)| AttackStep {
        clip: clip.clone(),
        hop: f32::from_bits(entry.float_bits[0]),
        hop_speed: f32::from_bits(entry.float_bits[4]),
        hop_max: f32::from_bits(entry.float_bits[1]),
        hop_min: f32::from_bits(entry.float_bits[2]),
        hop_speed_min: f32::from_bits(entry.float_bits[3]),
        hop_reach: f32::from_bits(entry.float_bits[12]),
        hop_jump_reach: entry.flag & player::ptya::flag::JUMP_REACH != 0,
        blend: f32::from_bits(entry.float_bits[11]),
        root: clip_poses[*index]
            .root
            .iter()
            .map(|r| r.to_array())
            .collect(),
    };
    let n = LOCOMOTION.len();
    let field = n + attack_motions.len();
    let attack_clip = |motion: u16| {
        &clip_list[n + attack_motions
            .iter()
            .position(|&m| m == motion)
            .unwrap_or(0)]
    };
    let spells: Vec<player::SpellClip> = spell_ids
        .iter()
        .map(|&m| {
            let (clip, index) = attack_clip(m);
            player::SpellClip {
                motion: m,
                clip: clip.clone(),
                root: clip_poses[*index]
                    .root
                    .iter()
                    .map(|r| r.to_array())
                    .collect(),
            }
        })
        .collect();
    let guard_at = field + 3 + hurt_count;
    let drive_at = guard_at + SORA_GUARD.len();
    let mut drive_clips = [None, None];
    let mut k = drive_at;
    for (i, present) in drive_present.iter().enumerate() {
        if *present {
            drive_clips[i] = Some(k);
            k += 1;
        }
    }
    let growth_at = k;
    let lowered_at = growth_at + growth_ids.len();
    let draw_at = has_draw.then_some(lowered_at + 2);
    let put_away_at = has_put_away.then_some(lowered_at + 2 + usize::from(has_draw));
    let clips = Clips {
        lowered_walk: clip_list[lowered_at].0.clone(),
        lowered_run: clip_list[lowered_at + 1].0.clone(),
        draw: draw_at.map(|i| clip_list[i].0.clone()),
        put_away: put_away_at.map(|i| clip_list[i].0.clone()),
        idle: clip_list[0].0.clone(),
        walk: clip_list[1].0.clone(),
        run: clip_list[2].0.clone(),
        field_idle: clip_list[field].0.clone(),
        field_walk: clip_list[field + 1].0.clone(),
        field_run: clip_list[field + 2].0.clone(),
        jump: clip_list[3].0.clone(),
        fall: clip_list[4].0.clone(),
        land: clip_list[5].0.clone(),
        records: records.clone(),
        spells,
        attacks: set
            .iter()
            .map(|e| step(e, attack_clip(e.motion_id)))
            .collect(),
        hurt: clip_list[field + 3..field + 3 + hurt_count.min(HURT_COUNT)]
            .iter()
            .map(|c| c.0.clone())
            .collect(),
        // Sora's guard volumes (ATKP 161/162) live in the Keyblade's
        // motions: a kit with no weapon motion set (Antiform) has no guard
        // model and plays PTYA 0x0b as an attack (FUN_1403a9c70).
        guard: weapon_motion_set
            .is_some()
            .then(|| clip_list[guard_at].0.clone()),
        guard_recoil: Some(clip_list[guard_at + 1].0.clone()),
        wall_recoil: Some(clip_list[guard_at + 2].0.clone()),
        item: (hurt_count > HURT_COUNT).then(|| clip_list[field + 3 + HURT_COUNT].0.clone()),
        drive: drive_clips[0].map(|i| clip_list[i].0.clone()),
        drive_in: drive_clips[1].map(|i| clip_list[i].0.clone()),
        scripted: scripted
            .iter()
            .map(|&m| {
                let (clip, index) = attack_clip(m);
                let root = clip_poses[*index]
                    .root
                    .iter()
                    .map(|r| r.to_array())
                    .collect();
                (m, clip.clone(), root)
            })
            .chain(external_ids.iter().enumerate().map(|(k, &m)| {
                let (clip, index) = &clip_list[external_at + k];
                let root = clip_poses[*index]
                    .root
                    .iter()
                    .map(|r| r.to_array())
                    .collect();
                (m, clip.clone(), root)
            }))
            .collect(),
        growth: growth_ids
            .iter()
            .enumerate()
            .map(|(k, &m)| {
                let (clip, index) = &clip_list[k + growth_at];
                let root = clip_poses[*index]
                    .root
                    .iter()
                    .map(|r| r.to_array())
                    .collect();
                (m, clip.clone(), root)
            })
            .collect(),
    };
    // Pose clip per (action, weapon drawn).
    let mut actions = vec![
        ((Action::Idle, true), clip_list[0].1),
        ((Action::Walk, true), clip_list[1].1),
        ((Action::Run, true), clip_list[2].1),
        ((Action::Idle, false), clip_list[field].1),
        ((Action::Walk, false), clip_list[field + 1].1),
        ((Action::Run, false), clip_list[field + 2].1),
        ((Action::LoweredWalk, false), clip_list[lowered_at].1),
        ((Action::LoweredRun, false), clip_list[lowered_at + 1].1),
    ];
    if let Some(i) = draw_at {
        actions.push(((Action::StanceSwitch, true), clip_list[i].1));
    }
    if let Some(i) = put_away_at {
        actions.push(((Action::StanceSwitch, false), clip_list[i].1));
    }
    let mut both = vec![
        (Action::Jump, clip_list[3].1),
        (Action::Fall, clip_list[4].1),
        (Action::Land, clip_list[5].1),
    ];
    for (i, e) in set.iter().enumerate() {
        let pose = attack_clip(e.motion_id).1;
        both.push((Action::Attack(i), pose));
        both.push((Action::AirAttack(i), pose));
    }
    for (i, &m) in spell_ids.iter().enumerate() {
        let pose = attack_clip(m).1;
        both.push((Action::Cast(i), pose));
        both.push((Action::AirCast(i), pose));
    }
    for i in 0..hurt_count.min(HURT_COUNT) {
        both.push((Action::Hurt(i), clip_list[field + 3 + i].1));
    }
    if hurt_count > HURT_COUNT {
        both.push((Action::Item, clip_list[field + 3 + HURT_COUNT].1));
    }
    both.push((Action::Guard, clip_list[guard_at].1));
    both.push((Action::GuardRecoil, clip_list[guard_at + 1].1));
    both.push((Action::WallRecoil, clip_list[guard_at + 2].1));
    if let Some(i) = drive_clips[0] {
        both.push((Action::Drive, clip_list[i].1));
    }
    if let Some(i) = drive_clips[1] {
        both.push((Action::DriveIn, clip_list[i].1));
    }
    for &m in &scripted {
        both.push((Action::Scripted(m), attack_clip(m).1));
    }
    for (k, &m) in external_ids.iter().enumerate() {
        both.push((Action::Scripted(m), clip_list[external_at + k].1));
    }
    for (k, &m) in growth_ids.iter().enumerate() {
        let pose = clip_list[growth_at + k].1;
        both.push((Action::Growth(m), pose));
        if m == player::growth::motion::HIGH_JUMP {
            both.push((Action::HighJump, pose));
        }
    }
    for (action, clip) in both {
        actions.push(((action, true), clip));
        actions.push(((action, false), clip));
    }
    let summary = serde_json::json!({"form":form,
        "ptya":{"pointer":ptya_pointer,"records":set.iter().map(|e| serde_json::json!({"id":e.id,"kind":e.kind,"alternate":e.sub,"combo_offset":e.combo_offset,"flag":e.flag,"motion_id":e.motion_id,"ability":e.ability,"floats":e.float_bits.map(f32::from_bits)})).collect::<Vec<_>>()},
        "motions":slots,
        "evaluation_totals":{"constraints":eval_totals[0],"ik_chains":eval_totals[1],"expressions":eval_totals[2],"unsupported_constraints":eval_totals[3]}});
    Ok(Kit {
        params,
        clips,
        actions,
        clip_poses,
        actor,
        weapon,
        weapon2,
        blades,
        weapon_pax,
        weapon2_pax,
        weapon_name,
        weapon_banks: [weapon_bank, None],
        bank_bytes: Vec::new(),
        body,
        attack,
        target_radius,
        target_shape,
        head_shape,
        push_shapes,
        obj_shapes,
        item_point,
        target_lift,
        body_lift,
        heal_lift,
        summary,
        set,
        script_events,
        thrown,
        pax,
        weapon_motions: weapon_motion_set.is_some() as u8
            + second_weapon_motion_set.is_some() as u8,
    })
}

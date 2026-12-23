//! Loading the party: each member's motion data and kind, the motion
//! clips, and replacing members (the reserve, notices, keeping actors).

use super::*;
use crate::test_room::camp_menu::{CampRes, party_source};
use crate::test_room::party_growth;
use crate::test_room::room_load::{bar_entry, bar_entry_typed};
use data::probe_source::ProbeSource;
use data::{model_inspection, motion, object_collision, objentry, party_records, sklt};
use player::{actor_physics, combat};
use std::collections::HashMap;
use visual::pause_menu;

/// One motion, sampled per tick (60 Hz).
pub struct MotionData {
    /// The motion's ticks.
    pub ticks: u32,
    /// Model vertices with the root removed, kept only for motions without
    /// evaluated joints (raw matrices); the others are skinned from `joints`
    /// when shown (`MemberRt` and `vertices`), which keeps hundreds of
    /// megabytes of vertices out of memory.
    pub raw_frames: Vec<Vec<Vec3>>,
    /// The same motions' bone matrices per tick (root removed), for a body
    /// skinned on the GPU.
    pub raw_matrices: Vec<Vec<Mat4>>,
    /// The weapon object's own motion set has this slot: without it
    /// `FUN_1403c8cd0` leaves the weapon no motion and `FUN_1403efa60` hides
    /// it.
    pub weapon_slot: bool,
    /// The weapon bone 2 matrix in model space (attack spheres).
    pub blade: Vec<Mat4>,
    /// Root translation per tick (model space).
    pub root: Vec<Vec3>,
    /// Weapon range 10: (start, end, ATKP id, collision group).
    pub hits: Vec<(u32, u32, u16, u8)>,
    /// The body motion's own range 10 (members without a weapon object:
    /// Beast, Jack Skellington, Simba) and the centres of the body's
    /// ATTACK shapes per tick (model space, root removed), in the order of
    /// `PartyKind::body_attacks`.
    pub body_hits: Vec<(u32, u32, u16, u8)>,
    pub body_attack: Vec<Vec<Vec3>>,
    pub loop_start: u32,
    /// Frame trigger 9 (the spell release, `ctl+0x155` bit 0).
    pub release: Option<u32>,
    /// Range 16 (`range_bit(obj, 1)`): when Goofy's Tornado and Turbo move.
    pub range16: Option<(u32, u32)>,
    /// The staff's top as a bone matrix (weapon slot 0 top,
    /// FUN_1403b5450): bone 2's rotation at the weapon vertex farthest from
    /// its origin [I: the Keyblade rule of `spell_fx`].
    pub staff: Vec<Mat4>,
    /// The member's HIT sphere centres per tick (model space, root
    /// removed), in the order of `PartyKind::hit_shapes`.
    pub hit: Vec<Vec<Vec3>>,
    /// Range 2's start: the tick the member can act again after a
    /// reaction (`obj+0x18c` bits 2-4).
    pub actionable: Option<u32>,
    /// Frame trigger 14: (tick, voice n) (FUN_14040dd70 to FUN_1403d69b0).
    pub voices: Vec<(u32, i16)>,
    /// Frame trigger 6: the item is used (FUN_14040dd70 to FUN_1403f6790).
    pub item_use: Option<u32>,
    /// The clip's trigger tables as the object-script engine reads them.
    pub events: enemy::motion::MotionEvents,
    /// The weapon clip's frame triggers 8 (its own sounds; the weapon
    /// object's controller fires them, FUN_1403c8cd0).
    pub weapon_sounds: Vec<enemy::motion::FrameEvent>,
    /// The hand bone in model space (root removed) per tick.
    pub hand: Vec<Mat4>,
    /// The motion set slot the clip was read from (FUN_1403c7c50's pick for
    /// the stance; the weapon plays the same slot).
    pub slot: usize,
    /// The motion, and the weapon's own, each evaluated when shown as the
    /// original does (a blending switch mixes their joints, FUN_1401c3970),
    /// and the key of tick 0.
    pub motion: Option<Arc<data::motion::InterpolatedMotion>>,
    pub weapon_motion: Option<Arc<data::motion::InterpolatedMotion>>,
    /// Weapon slot 1's own motion at the same slot (Mulan's Mushu): the
    /// member's constructor (FUN_1403c2db0) makes both slots' objects, each
    /// plays its owner's slot, and one without a motion is hidden
    /// (FUN_1403efa60).
    pub weapon2_motion: Option<Arc<data::motion::InterpolatedMotion>>,
    /// That motion's frame triggers: the slot-1 object runs its own
    /// (FUN_14040dd70 on its controller), Mushu's limit voices among them.
    pub weapon2_events: Vec<enemy::motion::FrameEvent>,
    pub key_start: u32,
}

impl MotionData {
    pub fn end(&self) -> u32 {
        self.ticks.saturating_sub(1)
    }

    /// Tick `f`'s vertices and joints with the root removed: the kept
    /// vertices, or one evaluation skinned as the motion's own pose (the same
    /// matrices, then the root taken off each position).
    pub fn posed(
        &self,
        model: &model_inspection::InspectionModel,
        f: usize,
    ) -> Option<(Vec<Vec3>, Vec<Joint>)> {
        self.posed_with_chains(model, f)
            .map(|(vertices, joints, _)| (vertices, joints))
    }

    /// [`Self::posed`] with the evaluation's IK chains, which a blend from
    /// these joints re-solves.
    #[allow(clippy::type_complexity)]
    pub fn posed_with_chains(
        &self,
        model: &model_inspection::InspectionModel,
        f: usize,
    ) -> Option<(Vec<Vec3>, Vec<Joint>, Vec<ChainTop>)> {
        if !self.raw_frames.is_empty() {
            return Some((self.raw_frames.get(f).cloned()?, Vec::new(), Vec::new()));
        }
        let r = *self.root.get(f)?;
        let key = (self.key_start as usize + f) as f32;
        let bones = &model.skinning.bones;
        let evaluated = data::motion_eval::evaluate(bones, self.motion.as_ref()?, key).ok()?;
        let joints = evaluated.joints.get(..bones.len())?;
        let positions = model.skinning.positions_from_worlds(joints).ok()?;
        let vertices = positions.iter().map(|p| Vec3::from_array(*p) - r).collect();
        let rootless = joints
            .iter()
            .map(|w| {
                let mut w = *w;
                for (t, r) in w.translation.iter_mut().zip(r.to_array()) {
                    *t -= r;
                }
                w
            })
            .collect();
        Some((vertices, rootless, evaluated.chains))
    }

    /// [`Self::posed_with_chains`] as a `Body`: with `bones`, the bone
    /// matrices (root removed) in place of the vertices.
    pub fn posed_body(
        &self,
        model: &model_inspection::InspectionModel,
        f: usize,
        bones: bool,
    ) -> Option<(Body, Vec<Joint>, Vec<ChainTop>)> {
        if !bones {
            let (vertices, joints, chains) = self.posed_with_chains(model, f)?;
            return Some((Body::Vertices(vertices), joints, chains));
        }
        if !self.raw_matrices.is_empty() {
            return Some((
                Body::Bones(self.raw_matrices.get(f).cloned()?),
                Vec::new(),
                Vec::new(),
            ));
        }
        let r = *self.root.get(f)?;
        let key = (self.key_start as usize + f) as f32;
        let count = model.skinning.bones.len();
        let evaluated =
            data::motion_eval::evaluate(&model.skinning.bones, self.motion.as_ref()?, key).ok()?;
        let rootless: Vec<Joint> = evaluated
            .joints
            .get(..count)?
            .iter()
            .map(|w| {
                let mut w = *w;
                for (t, r) in w.translation.iter_mut().zip(r.to_array()) {
                    *t -= r;
                }
                w
            })
            .collect();
        Some((
            Body::Bones(bone_matrices(&rootless)),
            rootless,
            evaluated.chains,
        ))
    }

    /// Tick `f`'s weapon vertices in the member's model space.
    pub fn weapon_vertices(
        &self,
        weapon: Option<&model_inspection::InspectionModel>,
        f: usize,
    ) -> Option<Vec<Vec3>> {
        let (local, _) = self.weapon_local(weapon, f)?;
        let hand = *self.hand.get(f)?;
        Some(local.iter().map(|v| hand.transform_point3(*v)).collect())
    }

    /// Tick `f`'s weapon vertices in the weapon's own space (a thrown shield
    /// flies with these) and its joints (empty without a motion of its own).
    pub fn weapon_local(
        &self,
        weapon: Option<&model_inspection::InspectionModel>,
        f: usize,
    ) -> Option<(Vec<Vec3>, Vec<Joint>)> {
        self.weapon_local_with_chains(weapon, f)
            .map(|(vertices, joints, _)| (vertices, joints))
    }

    /// [`Self::weapon_local`] with the evaluation's IK chains.
    #[allow(clippy::type_complexity)]
    pub fn weapon_local_with_chains(
        &self,
        weapon: Option<&model_inspection::InspectionModel>,
        f: usize,
    ) -> Option<(Vec<Vec3>, Vec<Joint>, Vec<ChainTop>)> {
        let (weapon, motion) = (weapon?, self.weapon_motion.as_ref()?);
        let key = (self.key_start as usize + f) as f32;
        let (pose, evaluated) = weapon.skinning.sample_evaluated(motion, key).ok()?;
        let joints = evaluated
            .joints
            .get(..weapon.skinning.bones.len())
            .map(<[_]>::to_vec)
            .unwrap_or_default();
        Some((unbits(&pose.position_bits), joints, evaluated.chains))
    }

    /// Tick `f`'s weapon bone matrices in the weapon's own space (the ones
    /// `weapon_local` skins its vertices with), for a weapon skinned on the
    /// GPU, with the evaluation's joints and IK chains.
    #[allow(clippy::type_complexity)]
    pub fn weapon_bones_with_chains(
        &self,
        weapon: Option<&model_inspection::InspectionModel>,
        f: usize,
    ) -> Option<(Vec<Mat4>, Vec<Joint>, Vec<ChainTop>)> {
        let (weapon, motion) = (weapon?, self.weapon_motion.as_ref()?);
        let key = (self.key_start as usize + f) as f32;
        let (matrices, evaluated) = weapon.skinning.evaluated_matrices(motion, key).ok()?;
        let joints = evaluated
            .joints
            .get(..weapon.skinning.bones.len())
            .map(<[_]>::to_vec)
            .unwrap_or_default();
        Some((
            matrices.iter().map(Mat4::from_cols_array_2d).collect(),
            joints,
            evaluated.chains,
        ))
    }

    /// [`Self::weapon_vertices`]' bone matrices (member space).
    pub fn weapon_bones(
        &self,
        weapon: Option<&model_inspection::InspectionModel>,
        f: usize,
    ) -> Option<Vec<Mat4>> {
        let (bones, _, _) = self.weapon_bones_with_chains(weapon, f)?;
        let hand = *self.hand.get(f)?;
        Some(bones.into_iter().map(|b| hand * b).collect())
    }

    pub fn frame_of(&self, tick: u32) -> usize {
        let end = self.end();
        let t = if tick <= end || self.loop_start >= end {
            tick.min(end)
        } else {
            self.loop_start + (tick - self.loop_start) % (end - self.loop_start)
        };
        t as usize
    }
}

/// A member's installed model, weapon and motions.
pub struct PartyKind {
    pub name: &'static str,
    pub model: model_inspection::InspectionModel,
    /// `Skinning::rigid` of the body: when every vertex follows one bone it
    /// is skinned on the GPU (visual::skin).
    pub rigid: Option<Vec<(u16, [f32; 3])>>,
    /// `Skinning::rigid` of the weapon, for skinning it on the GPU.
    pub weapon_rigid: Option<Vec<(u16, [f32; 3])>>,
    pub weapon: Option<model_inspection::InspectionModel>,
    pub motions: HashMap<u16, MotionData>,
    /// The weapon's attack spheres by group: offset and radius (bone 2).
    pub spheres: HashMap<u8, Vec<(Vec3, f32)>>,
    /// The character's LVUP rows by level (`MemberRt::numbers`).
    pub levels: Vec<data::battle_tables::PlayerLevel>,
    /// Starting HP and MP (00battle `plrp`, the new-game row).
    pub hp: i32,
    pub mp: i32,
    pub records: &'static [party_members::Record],
    /// The member's own effects (`obj/<name>.a.us`) and the heights of its
    /// type-1 and type-9 collision centres (bone codes 0x4001, 0x4009).
    pub pax: Option<Arc<data::object_effect::Pax>>,
    pub body_lift: f32,
    pub heal_lift: f32,
    /// The HIT spheres (type 2, group 0) of the model: radius and whether
    /// a hit on it flinches high (argument 0, 2-5).
    pub hit_shapes: Vec<(f32, bool)>,
    /// The member as a target before its record's Defence: the player-type
    /// clamps and no weaknesses.
    pub target: combat::TargetStats,
    /// The revive timer of a KO (PRTY word 6: Donald 3600, Goofy 2700).
    pub ko_time: f32,
    /// SSTM (the knock-back and blow constants) and the KO rates.
    pub sstm: actor_physics::Sstm,
    pub rates: party_hit::Rates,
    /// The member character id (2 Donald, 3 Goofy) and its battle voices.
    pub character: u8,
    pub voices: Option<drive_room::Voices>,
    /// The member's object script (`p_ex030`, when the Bash is built) and the
    /// motions it plays.
    pub script: Option<Vec<u8>>,
    pub blade_clips: Arc<party_blade::BladeClips>,
    /// The objentry type and weight (+0x4, +0x5d bits), which a vacuum
    /// reads (FUN_1403f9130).
    pub object_type: u8,
    pub weight: f32,
    /// The push shapes (kind-1 collision entries in the groups on by
    /// default, obj+0xa00), for FUN_14040ad70 with `weight`.
    pub obj_shapes: Vec<object_collision::Entry>,
    /// The character record a new game starts the member with.
    pub new_game: party_members::Save,
    /// SSTM +0x164: the Item Boost each equipped Item Boost adds.
    pub item_boost_rate: u16,
    /// The field-stance variants that differ from the battle ones (idle,
    /// walk, run and the weapon switch: slots 4m + 3 or 2 against 4m + 0).
    pub field: HashMap<u16, MotionData>,
    /// The field variants with the weapon hidden, where they differ again
    /// (`FUN_1403c7c50`: order 2, 3, 1, 0 for 3, 2, 0, 1; walk 6, run 10).
    pub bare: HashMap<u16, MotionData>,
    /// Each bone's parent (body, weapon) and the hand joint the weapon
    /// hangs from.
    pub parents: Vec<i32>,
    pub weapon_parents: Vec<i32>,
    pub hand_bone: usize,
    /// Weapon slot 1's object (FUN_1403e0cc0 with slot 1: the WENT set's
    /// second entry, on the body's `wmst` slot-1 set) and the joint it hangs
    /// from (SKLT's secondary bone; Mulan's is 0x4002, her object's own
    /// matrix). Only Mulan has one: Mushu.
    pub weapon2: Option<model_inspection::InspectionModel>,
    pub hand2_bone: usize,
    /// The helper joints (bone record +0xc bit 0) the blend steps over.
    pub helpers: Vec<bool>,
    pub weapon_helpers: Vec<bool>,
    /// Each bone's length (bone record +0x1c), for the IK chains' blend.
    pub lengths: Vec<f32>,
    pub weapon_lengths: Vec<f32>,
    /// The weapon object's own effects (`obj/W_<rest>.a.us`): the sparks of
    /// its hits come from them (FUN_1403d1b40 reads the attack owner's
    /// container, and the owner of a member's swing is its weapon).
    pub weapon_pax: Option<Arc<data::object_effect::Pax>>,
    /// The weapon object's sound bank (its archive's `se/obj/seNNN`, the
    /// obj+0xbb0 record's bank): read with the member, registered with the
    /// room's banks (`weapon_bank`). FUN_1403dadf0 gives a party object's
    /// 500xxx ids this bank's thousand.
    pub weapon_bank_bytes: Option<Vec<u8>>,
    pub weapon_bank: Option<u16>,
    /// The body object's own sound bank (`obj/<name>.a.us`'s `se/obj/seNNN`,
    /// its obj+0xbb0 record): its motions' trigger-8 sounds, and the bank
    /// their p3 gate compares with (FUN_14040dd70 case 8).
    pub body_bank_bytes: Option<Vec<u8>>,
    pub body_bank: Option<u16>,
    /// The member's battle voice bank (`voice/us/battle/<world>0_<name>`),
    /// read with a member that joins or takes a leaver's place in the
    /// field; registered with the room's banks into `voices`
    /// (`weapons::take_sounds`).
    pub voice_bank_bytes: Option<Vec<u8>>,
    /// The body's ATTACK shapes (collision type 6): group, radius.
    pub body_attacks: Vec<(u8, f32)>,
    /// The personality (records, follow distances, voice name) and the
    /// highest jump (PRTY word 2).
    pub member: &'static party_roster::Member,
    pub jump_max: f32,
}

impl PartyKind {
    /// The clip of `motion` in the stance: the field variant when the set
    /// has one, else the battle one.
    pub fn data(&self, motion: u16, field: bool) -> Option<&MotionData> {
        field
            .then(|| self.field.get(&motion))
            .flatten()
            .or_else(|| self.motions.get(&motion))
    }

    /// The attack windows open at tick `t` of a clip (FUN_14040d810 case
    /// 10): the weapon motion's on the weapon's ATTACK shapes (bone 2), the
    /// body motion's on the body's own. Each: a key index, the ATKP id and
    /// the spheres in member space.
    pub fn open_windows(&self, data: &MotionData, t: u32) -> Vec<OpenWindow> {
        let mut out = Vec::new();
        if let Some(blade) = data
            .blade
            .get((t as usize).min(data.blade.len().max(1) - 1))
        {
            for (w, &(start, end, atkp, group)) in data.hits.iter().enumerate() {
                if t < start || t > end {
                    continue;
                }
                let Some(list) = self.spheres.get(&group) else {
                    continue;
                };
                out.push((
                    w as u64,
                    atkp,
                    list.iter()
                        .map(|&(offset, radius)| (blade.transform_point3(offset), radius))
                        .collect(),
                ));
            }
        }
        if let Some(centres) = data
            .body_attack
            .get((t as usize).min(data.body_attack.len().max(1) - 1))
        {
            for (w, &(start, end, atkp, group)) in data.body_hits.iter().enumerate() {
                if t < start || t > end {
                    continue;
                }
                let spheres: Vec<(Vec3, f32)> = self
                    .body_attacks
                    .iter()
                    .zip(centres)
                    .filter(|((g, _), _)| *g == group)
                    .map(|((_, r), c)| (*c, *r))
                    .collect();
                if !spheres.is_empty() {
                    out.push((8 + w as u64, atkp, spheres));
                }
            }
        }
        out
    }

    pub(super) fn by_slot(&self, slot: usize) -> Option<&MotionData> {
        self.motions
            .values()
            .chain(self.field.values())
            .chain(self.bare.values())
            .find(|d| d.slot == slot)
    }
}

/// An open attack window: its key index, ATKP id and spheres (member space).
pub type OpenWindow = (u64, u16, Vec<(Vec3, f32)>);

/// The member's motion set as its controller reads it, and whether its
/// weapon shows (`FUN_1403d7640`, which turns `FUN_1403c7c50`'s order).
pub struct KindClips<'a>(pub &'a PartyKind, pub bool);

impl party_motion::Clips for KindClips<'_> {
    fn clip(&self, motion: u16, field: bool) -> Option<party_motion::Clip> {
        let bare = (field && !self.1)
            .then(|| self.0.bare.get(&motion))
            .flatten();
        let d = bare.or_else(|| self.0.data(motion, field))?;
        Some(party_motion::Clip {
            slot: d.slot,
            length: d.end().max(1),
            loop_top: d.loop_start,
        })
    }

    fn trigger(&self, slot: usize, kind: u8) -> Option<u32> {
        self.0.by_slot(slot).and_then(|d| {
            d.events
                .frames
                .iter()
                .filter(|f| f.kind == kind)
                .map(|f| u32::from(f.frame))
                .min()
        })
    }

    fn range(&self, slot: usize, kind: u8, tick: u32) -> bool {
        self.0.by_slot(slot).is_some_and(|d| {
            d.events.ranges.iter().any(|r| {
                r.kind == kind
                    && u32::from(r.start) <= tick
                    && (r.end == u16::MAX || tick < u32::from(r.end))
            })
        })
    }
}

/// A member in the room.
/// The row's fourth slot: a member with a record but no field object.
#[derive(Clone, Debug)]
pub struct Reserve {
    pub character: u8,
    pub object: u16,
    pub save: party_members::Save,
    pub hp: i32,
    pub max_hp: i32,
    pub mp: i32,
    pub max_mp: i32,
}

/// A clip's frame triggers as the object-script engine reads them.
fn frame_events(m: &motion::SelectedMotion) -> Vec<enemy::motion::FrameEvent> {
    m.triggers
        .iter()
        .flat_map(|t| &t.records.frames)
        .map(|f| enemy::motion::FrameEvent {
            frame: f.frame as u16,
            kind: f.trigger,
            params: f.parameters.iter().map(|&v| v as u16).collect(),
        })
        .collect()
}

/// Samples one motion (and the weapon's) at every tick.
pub(super) fn build_motion(
    model: &model_inspection::InspectionModel,
    weapon: Option<&model_inspection::InspectionModel>,
    hand_bone: usize,
    hit_shapes: &[(usize, Vec3, f32, bool)],
    attack_shapes: &[(Option<usize>, Vec3)],
    selected: &motion::SelectedMotion,
    own: Option<&motion::SelectedMotion>,
) -> Result<MotionData, Box<dyn std::error::Error>> {
    let (frame_start, frame_end, fps, frame_return) = selected.motion.frame_window()?;
    // Goofy's A201 starts at -1 (before the first frame): sampled from 0.
    let frame_start = frame_start.max(0.);
    if !(1. ..=60.).contains(&fps) || !(0. ..frame_end).contains(&frame_start) {
        return Err(format!(
            "party motion frame window outside profile ({frame_start}..{frame_end} at {fps} fps)"
        )
        .into());
    }
    let scale = 60. / fps;
    let start = (frame_start * scale).round() as u32;
    let end = (frame_end * scale).round() as u32 - start;
    let loop_start = ((frame_return * scale).round() as u32).saturating_sub(start);
    let mut data = MotionData {
        ticks: 0,
        raw_frames: Vec::new(),
        raw_matrices: Vec::new(),
        blade: Vec::new(),
        root: Vec::new(),
        hits: Vec::new(),
        body_hits: selected
            .triggers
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
            .collect(),
        body_attack: Vec::new(),
        loop_start,
        release: selected
            .triggers
            .iter()
            .flat_map(|t| &t.records.frames)
            .filter(|f| f.trigger == 9)
            .map(|f| f.frame.max(0) as u32)
            .min(),
        range16: selected
            .triggers
            .iter()
            .flat_map(|t| &t.records.ranges)
            .find(|r| r.trigger == 16)
            .map(|r| {
                (
                    r.start_frame.max(0) as u32,
                    if r.end_frame < 0 {
                        end
                    } else {
                        r.end_frame as u32
                    },
                )
            }),
        staff: Vec::new(),
        hit: Vec::new(),
        voices: selected
            .triggers
            .iter()
            .flat_map(|t| &t.records.frames)
            .filter(|f| f.trigger == 14)
            .filter_map(|f| Some((f.frame.max(0) as u32, *f.parameters.first()?)))
            .collect(),
        actionable: selected
            .triggers
            .iter()
            .flat_map(|t| &t.records.ranges)
            .filter(|r| r.trigger == 2)
            .map(|r| r.start_frame.max(0) as u32)
            .min(),
        item_use: selected
            .triggers
            .iter()
            .flat_map(|t| &t.records.frames)
            .filter(|f| f.trigger == 6)
            .map(|f| f.frame.max(0) as u32)
            .min(),
        events: enemy::motion::MotionEvents {
            ranges: selected
                .triggers
                .iter()
                .flat_map(|t| &t.records.ranges)
                .map(|r| enemy::motion::RangeEvent {
                    start: r.start_frame as u16,
                    end: r.end_frame as u16,
                    kind: r.trigger,
                    params: r.parameters.iter().map(|&v| v as u16).collect(),
                })
                .collect(),
            frames: selected
                .triggers
                .iter()
                .flat_map(|t| &t.records.frames)
                .map(|f| enemy::motion::FrameEvent {
                    frame: f.frame as u16,
                    kind: f.trigger,
                    params: f.parameters.iter().map(|&v| v as u16).collect(),
                })
                .collect(),
        },
        weapon_sounds: own
            .into_iter()
            .flat_map(|o| &o.triggers)
            .flat_map(|t| &t.records.frames)
            .filter(|f| f.trigger == 8)
            .map(|f| enemy::motion::FrameEvent {
                frame: f.frame as u16,
                kind: f.trigger,
                params: f.parameters.iter().map(|&v| v as u16).collect(),
            })
            .collect(),
        hand: Vec::new(),
        slot: selected.slot,
        motion: None,
        weapon_slot: own.is_some(),
        weapon_motion: None,
        weapon2_motion: None,
        weapon2_events: Vec::new(),
        key_start: start,
    };
    let bones = model.skinning.bones.len();
    // A slot the weapon's set lacks shows no weapon (`FUN_1403efa60`); what
    // reads its top keeps the hand at the bind pose's bone 2.
    let bind = match (weapon, own) {
        (Some(w), None) => w
            .skinning
            .bind_pose(data::model_pose::PoseProfile::Legacy)
            .ok()
            .map(|b| {
                b.matrix_bits
                    .get(2)
                    .map(|m| Mat4::from_cols_array(&m.map(f32::from_bits)))
            }),
        _ => None,
    };
    if let Some(own) = own {
        data.hits = own
            .triggers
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
            .collect();
    }
    // The ticks are independent: evaluated on several threads, then kept
    // in order (each list as the loop used to push it).
    struct Tick {
        root: Vec3,
        has_joints: bool,
        frame: Option<Vec<Vec3>>,
        matrices: Option<Vec<Mat4>>,
        hit: Vec<Vec3>,
        body_attack: Vec<Vec3>,
        hand: Mat4,
        blade: Option<Mat4>,
        staff: Option<Mat4>,
    }
    let ticks = visual::par::map_indexed(end as usize + 1, |offset| -> std::io::Result<Tick> {
        // The keys run at 60 a second, twice the declared frame rate (the
        // reader's `frame_window`): one key per tick, as Sora's clips.
        let key = (start + offset as u32) as f32;
        let (bone_matrices, evaluated) =
            model.skinning.evaluated_matrices(&selected.motion, key)?;
        let r = Vec3::from_array(evaluated.root_translation);
        let bone = |b: usize| -> Option<Mat4> {
            let m: &[[f32; 4]; 4] = bone_matrices.get(b)?;
            Some(matrix(
                &std::array::from_fn(|i| m[i / 4][i % 4].to_bits()),
                r,
            ))
        };
        // Raw-matrix motions have no joints to blend, or to skin from later.
        let has_joints = evaluated.joints.len() >= bones;
        // Only their vertices are kept, so only they are skinned here.
        let frame = if has_joints {
            None
        } else {
            let (pose, _) = model.skinning.sample_evaluated(&selected.motion, key)?;
            Some(
                pose.position_bits
                    .iter()
                    .map(|p| Vec3::from_array(p.map(f32::from_bits)) - r)
                    .collect(),
            )
        };
        let matrices = (!has_joints).then(|| (0..bone_matrices.len()).filter_map(bone).collect());
        let hit = hit_shapes
            .iter()
            .map(|&(b, offset, _, _)| bone(b).map_or(Vec3::ZERO, |m| m.transform_point3(offset)))
            .collect();
        let body_attack = attack_shapes
            .iter()
            .map(|&(b, offset)| {
                b.and_then(bone)
                    .map_or(offset, |m| m.transform_point3(offset))
            })
            .collect();
        let hand = bone(hand_bone).unwrap_or(Mat4::IDENTITY);
        let mut tick = Tick {
            root: r,
            has_joints,
            frame,
            matrices,
            hit,
            body_attack,
            hand,
            blade: None,
            staff: None,
        };
        if let Some(bone) = &bind {
            let blade = bone.map_or(hand, |b| hand * b);
            tick.blade = Some(blade);
            tick.staff = Some(blade);
        }
        if let (Some(w), Some(own)) = (weapon, own) {
            let (wp, _) = w.skinning.sample_evaluated(&own.motion, key)?;
            let weapon_now: Vec<Vec3> = wp
                .position_bits
                .iter()
                .map(|p| hand.transform_point3(Vec3::from_array(p.map(f32::from_bits))))
                .collect();
            let blade = wp.matrix_bits.get(2).map_or(hand, |m| {
                hand * Mat4::from_cols_array(&m.map(f32::from_bits))
            });
            tick.blade = Some(blade);
            let top = weapon_now
                .iter()
                .copied()
                .max_by(|a, b| {
                    a.distance_squared(blade.w_axis.truncate())
                        .total_cmp(&b.distance_squared(blade.w_axis.truncate()))
                })
                .unwrap_or(blade.w_axis.truncate());
            tick.staff = Some(Mat4::from_cols(
                blade.x_axis,
                blade.y_axis,
                blade.z_axis,
                top.extend(1.),
            ));
        }
        Ok(tick)
    })?;
    data.ticks = ticks.len() as u32;
    if ticks.iter().all(|t| t.has_joints) {
        data.motion = Some(Arc::new(selected.motion.clone()));
    }
    if weapon.is_some() {
        data.weapon_motion = own.map(|own| Arc::new(own.motion.clone()));
    }
    for t in ticks {
        data.root.push(t.root);
        data.raw_frames.extend(t.frame);
        data.raw_matrices.extend(t.matrices);
        data.hit.push(t.hit);
        data.body_attack.push(t.body_attack);
        data.hand.push(t.hand);
        data.blade.extend(t.blade);
        data.staff.extend(t.staff);
    }
    Ok(data)
}

/// Loads `obj/<name>.mdlx`, `<name>.mset` and the weapon `W_<rest>` by name.
#[allow(clippy::too_many_arguments)]
pub fn load(
    source: &ProbeSource,
    library: &mut Library,
    system: &[u8],
    lvup: &[u8],
    plrp: &[u8],
    objects: &[objentry::ObjectEntry],
    name: &'static str,
    member: &'static party_roster::Member,
    limit_motions: Vec<super::super::party_limit::LimitMotion>,
    weapon_object: Option<&str>,
) -> Result<PartyKind, Box<dyn std::error::Error>> {
    let character = member.character as usize;
    let records = member.records;
    let found = library
        .find(&format!("obj/{name}.mdlx"))
        .ok_or_else(|| format!("obj/{name}.mdlx is not installed"))?;
    let mut models =
        model_inspection::read_model_at(source, found.index, found.ordinal, found.name_hash)?;
    if models.is_empty() {
        return Err("party model has no mesh".into());
    }
    let mut model = models.remove(0);
    model.merge_parts_by_texture();
    let selection = |n: &str| -> Result<motion::MotionSetSelection, Box<dyn std::error::Error>> {
        let set = library
            .find(&format!("obj/{n}.mset"))
            .ok_or_else(|| format!("obj/{n}.mset is not installed"))?;
        Ok(motion::MotionSetSelection {
            index: set.index.to_string(),
            ordinal: set.ordinal,
            name_hash: set.name_hash,
            battle: true,
            has_weapon: true,
        })
    };
    // The base motions, the motion of every record (air attacks, spell
    // acts) and the fall after an air attack.
    let mut wanted: Vec<u16> = MOTIONS.to_vec();
    wanted.push(party_members::FALL);
    for r in records {
        if !wanted.contains(&r.motion) {
            wanted.push(r.motion);
        }
    }
    // The Bash plays 192, 193 and the thrown shield's spin 201; the other
    // acts play their own motions.
    let acts = records
        .iter()
        .any(|r| r.spell.is_some_and(|s| s.act().is_some()));
    if acts {
        for m in BASH_MOTIONS
            .into_iter()
            .chain(ACT_MOTIONS.into_iter().flatten())
        {
            if !wanted.contains(&m) {
                wanted.push(m);
            }
        }
    }
    wanted.extend(REACTIONS);
    // The weapon draw / put-away a stance switch plays (FUN_1403c88c0).
    if !wanted.contains(&party_motion::STANCE_SWITCH) {
        wanted.push(party_motion::STANCE_SWITCH);
    }
    // The battle stance's slots (variant order 0, 1, 3, 2) and the field
    // stance's (3, 2, 1, 0): FUN_1403c7c50 with DAT_1405c5d38, for a
    // player-type object holding its weapon.
    // The object's own set (entry +0x28): the world's bodies share a member's
    // (P_EX020_TR plays P_EX020.mset).
    let motion_set = objects
        .iter()
        .find(|o| o.model_name == name.as_bytes())
        .map(|o| String::from_utf8_lossy(&o.animation_name).into_owned())
        .and_then(|n| n.strip_suffix(".mset").map(str::to_owned))
        .filter(|n| library.find(&format!("obj/{n}.mset")).is_some())
        .unwrap_or_else(|| {
            // A scene body with no set of its own plays its member's.
            if library.find(&format!("obj/{name}.mset")).is_some() {
                name.to_owned()
            } else if name.starts_with("P_EX020") {
                "P_EX020".to_owned()
            } else if name.starts_with("P_EX030") {
                "P_EX030".to_owned()
            } else {
                name.to_owned()
            }
        });
    // A scene body whose set cannot walk (the world map's) plays its member's.
    let motion_set = {
        let complete =
            motion::read_motion_ids_optional(source, &selection(&motion_set)?, &MOTIONS)?
                .iter()
                .all(Option::is_some);
        match name.get(..7) {
            Some(member @ ("P_EX020" | "P_EX030")) if !complete => member.to_owned(),
            _ => motion_set,
        }
    };
    let mut actor_motions =
        motion::read_motion_ids_optional(source, &selection(&motion_set)?, &wanted)?;
    // Atlantica's bodies swim and have no walk: a required motion they lack
    // becomes the set's first [test-room choice; they are worn from the debug
    // menu, and the game runs that world on its own rules].
    if name.starts_with("N_LM") {
        let stand_in = (0..256u16).find_map(|id| {
            let set = selection(&motion_set).ok()?;
            let found = motion::read_motion_ids_optional(source, &set, &[id]).ok()?;
            found.into_iter().next().flatten().map(|_| id)
        });
        if let Some(id) = stand_in {
            for (i, slot) in actor_motions.iter_mut().enumerate() {
                if slot.is_none() && MOTIONS.contains(&wanted[i]) {
                    *slot =
                        motion::read_motion_ids_optional(source, &selection(&motion_set)?, &[id])?
                            .pop()
                            .flatten();
                }
            }
        }
    }
    let field_motions = motion::read_motion_ids_optional(
        source,
        &motion::MotionSetSelection {
            battle: false,
            ..selection(&motion_set)?
        },
        &wanted,
    )?;
    let bare_motions = motion::read_motion_ids_optional(
        source,
        &motion::MotionSetSelection {
            battle: false,
            has_weapon: false,
            ..selection(&motion_set)?
        },
        &wanted,
    )?;
    // The base weapon object: the first of the WENT set the object entry's
    // neo-moveset selects (Donald's and Goofy's sets go on with the staves
    // and shields an item equips).
    let base_weapon = objects
        .iter()
        .find(|o| o.model_name == name.as_bytes())
        .and_then(|o| {
            let went = bar_entry(system, b"went").ok()?;
            let set = data::weapon_entry::set(went, usize::from(o.neo_moveset)).ok()?;
            let id = *set.first()?;
            let e = objects.iter().find(|e| e.object_id == id)?;
            String::from_utf8(e.model_name.clone()).ok()
        })
        .unwrap_or_else(|| format!("W_{}", &name[2..]));
    // An equipped staff or shield names its own object (`weapon_object`),
    // which only picks the model.
    let weapon_name = weapon_object.map_or_else(|| base_weapon.clone(), str::to_owned);
    // FUN_1403ef750, as for Sora: the set is the body's `wmst` row, whichever
    // weapon it holds; an empty row (Beast, Jack, Simba) plays none.
    let moveset = objects
        .iter()
        .find(|o| o.model_name == name.as_bytes())
        .map(|o| usize::from(o.neo_moveset))
        .filter(|&m| m != 0);
    let weapon_selection = match (moveset, bar_entry(system, b"wmst").ok()) {
        (Some(m), Some(wmst)) => {
            data::weapon_entry::motion_set_name(wmst, m, 0).and_then(|n| selection(&n).ok())
        }
        // [I] A body with no row (the debug Outfits page, room only): the
        // weapon's own set, the base weapon's, or the name before its last `_x`.
        _ => {
            let plain = base_weapon
                .rsplit_once('_')
                .map_or(base_weapon.as_str(), |(head, _)| head);
            selection(&weapon_name)
                .or_else(|_| selection(&base_weapon))
                .or_else(|_| selection(plain))
                .ok()
        }
    };
    // Weapon slot 1's object and set (read below).
    let second = moveset.and_then(|m| {
        let own = objects.iter().find(|o| o.model_name == name.as_bytes())?;
        let wmst = bar_entry(system, b"wmst").ok()?;
        let set_name = data::weapon_entry::motion_set_name(wmst, m, 1)?;
        let sel = selection(&set_name).ok()?;
        let went = bar_entry(system, b"went").ok()?;
        let id = *data::weapon_entry::set(went, usize::from(own.neo_moveset))
            .ok()?
            .get(1)?;
        let e = objects.iter().find(|e| e.object_id == id)?;
        Some((String::from_utf8(e.model_name.clone()).ok()?, set_name, sel))
    });
    eprintln!(
        "Party {name}: weapon {weapon_name}, motion set {:?}",
        moveset.and_then(|m| {
            data::weapon_entry::motion_set_name(bar_entry(system, b"wmst").ok()?, m, 0)
        })
    );
    let mut weapon = None;
    let mut spheres: HashMap<u8, Vec<(Vec3, f32)>> = HashMap::new();
    let mut weapon_motions: HashMap<usize, motion::SelectedMotion> = HashMap::new();
    if let Some(w) = library.find(&format!("obj/{weapon_name}.mdlx")) {
        let archive = library.read_found(&w)?;
        // Beast's, Jack's and Simba's weapon objects carry only their attack
        // spheres: no model to show.
        if bar_entry_typed(&archive, 4).is_ok() {
            let mut models =
                model_inspection::read_model_at(source, w.index, w.ordinal, w.name_hash)?;
            if !models.is_empty() {
                let mut model = models.remove(0);
                model.merge_parts_by_texture();
                weapon = Some(model);
            }
        }
        if let Ok(entry) = bar_entry_typed(&archive, 23)
            && let Ok(shapes) = object_collision::read(entry)
        {
            for e in shapes
                .iter()
                .filter(|e| e.kind == object_collision::ATTACK && e.bone == 2)
            {
                spheres.entry(e.group).or_default().push((
                    Vec3::new(
                        e.position[0] as f32,
                        e.position[1] as f32,
                        e.position[2] as f32,
                    ),
                    e.radius as f32,
                ));
            }
        }
        // The weapon plays its owner's slot (FUN_1403c8cd0).
        if let Some(sel) = &weapon_selection {
            let slots: Vec<usize> = actor_motions
                .iter()
                .chain(&field_motions)
                .chain(&bare_motions)
                .flatten()
                .map(|m| m.slot)
                .collect();
            weapon_motions = slots
                .iter()
                .copied()
                .zip(motion::read_slots_optional(
                    source,
                    &sel.index,
                    sel.ordinal,
                    sel.name_hash,
                    &slots,
                )?)
                .filter_map(|(slot, m)| Some((slot, m?)))
                .collect();
        }
    }
    // Weapon slot 1 (FUN_1403c2db0 makes slots 0 and 1 through
    // FUN_1403e0cc0): the WENT set's second object, playing the `wmst` row's
    // slot-1 set at its owner's slot.
    let mut weapon2 = None;
    let mut weapon2_motions: HashMap<usize, motion::SelectedMotion> = HashMap::new();
    if let Some((model_name, set_name, sel)) = &second
        && let Some(w) = library.find(&format!("obj/{model_name}.mdlx"))
    {
        let mut models = model_inspection::read_model_at(source, w.index, w.ordinal, w.name_hash)?;
        if !models.is_empty() {
            let mut model = models.remove(0);
            model.merge_parts_by_texture();
            weapon2 = Some(model);
            let slots: Vec<usize> = actor_motions
                .iter()
                .chain(&field_motions)
                .chain(&bare_motions)
                .flatten()
                .map(|m| m.slot)
                .collect();
            weapon2_motions = slots
                .iter()
                .copied()
                .zip(motion::read_slots_optional(
                    source,
                    &sel.index,
                    sel.ordinal,
                    sel.name_hash,
                    &slots,
                )?)
                .filter_map(|(slot, m)| Some((slot, m?)))
                .collect();
        }
        eprintln!(
            "Party {name}: weapon slot 1 {model_name}, motion set {set_name}, {} motions",
            weapon2_motions.len()
        );
    }
    // The model's HIT spheres (type 2, group 0), where enemy attacks land.
    let mut hit_shapes: Vec<(usize, Vec3, f32, bool)> = Vec::new();
    if let Some(found) = library.find(&format!("obj/{name}.mdlx"))
        && let Ok(archive) = library.read_found(&found)
        && let Ok(entry) = bar_entry_typed(&archive, 23)
        && let Ok(shapes) = object_collision::read(entry)
    {
        hit_shapes = shapes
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
            .collect();
    }
    // The body's ATTACK shapes (type 6): on a bone, or about the object
    // (bone 0x4000) at its height.
    let mut body_shapes: Vec<(u8, Option<usize>, Vec3, f32)> = Vec::new();
    if let Some(found) = library.find(&format!("obj/{name}.mdlx"))
        && let Ok(archive) = library.read_found(&found)
        && let Ok(entry) = bar_entry_typed(&archive, 23)
        && let Ok(shapes) = object_collision::read(entry)
    {
        body_shapes = shapes
            .iter()
            .filter(|c| c.kind == object_collision::ATTACK)
            .map(|c| {
                let p = Vec3::new(
                    c.position[0] as f32,
                    c.position[1] as f32,
                    c.position[2] as f32,
                );
                if c.bone >= 0 && c.bone < 0x4000 {
                    (c.group, Some(c.bone as usize), p, c.radius as f32)
                } else {
                    (
                        c.group,
                        None,
                        p + Vec3::Y * c.position_height as f32,
                        c.radius as f32,
                    )
                }
            })
            .collect();
    }
    let attack_shapes: Vec<(Option<usize>, Vec3)> =
        body_shapes.iter().map(|s| (s.1, s.2)).collect();
    let body_attacks: Vec<(u8, f32)> = body_shapes.iter().map(|s| (s.0, s.3)).collect();
    // The hand joint: the SKLT primary bone, found by the object entry's
    // byte +7 (FUN_1403d7620: FUN_1403b5c10, FUN_1403eaae0), which is not
    // always the character id (SKLT has no row for Riku's 13).
    let skeleton = objects
        .iter()
        .find(|o| o.model_name == name.as_bytes())
        .map_or(character, |o| usize::from(o.weapon_joint));
    let sk = sklt::read(bar_entry(system, b"sklt")?)?;
    // Beast, Jack and Simba hold nothing (bone -1): no hand, the identity. So
    // do Atlantica's bodies, which SKLT has no row for.
    let hand_bone = sk
        .iter()
        .find(|e| e.character_id as usize == skeleton)
        .and_then(|e| usize::try_from(e.primary_bone).ok())
        .unwrap_or(usize::MAX);
    let hand2_bone = sk
        .iter()
        .find(|e| e.character_id as usize == skeleton)
        .and_then(|e| usize::try_from(e.secondary_bone).ok())
        .unwrap_or(usize::MAX);
    let mut motions = HashMap::new();
    for (i, selected) in actor_motions.iter().enumerate() {
        let Some(selected) = selected else {
            if MOTIONS.contains(&wanted[i]) {
                return Err(format!("{name}: motion {} is not in its set", wanted[i]).into());
            }
            continue;
        };
        // A reaction motion the build cannot sample is left out: the
        // member then plays the partner or none.
        let built = build_motion(
            &model,
            weapon.as_ref(),
            hand_bone,
            &hit_shapes,
            &attack_shapes,
            selected,
            weapon_motions.get(&selected.slot),
        );
        match built {
            Ok(data) => {
                motions.insert(wanted[i], data);
            }
            Err(e) if REACTIONS.contains(&wanted[i]) => {
                eprintln!("{name}: motion {} left out: {e}", wanted[i]);
            }
            Err(e) => return Err(e),
        }
    }
    // The party limits' motions (and the weapon's), by their clip ids.
    for (id, body, own, _) in &limit_motions {
        match build_motion(
            &model,
            weapon.as_ref(),
            hand_bone,
            &hit_shapes,
            &attack_shapes,
            body,
            own.as_ref(),
        ) {
            Ok(data) => {
                motions.insert(*id, data);
            }
            Err(e) => eprintln!("{name}: limit motion {id:#x} left out: {e}"),
        }
    }
    // The field variants that differ from the battle ones.
    let mut field = HashMap::new();
    for (i, selected) in field_motions.iter().enumerate() {
        let Some(selected) = selected else { continue };
        if motions
            .get(&wanted[i])
            .is_some_and(|d: &MotionData| d.slot == selected.slot)
        {
            continue;
        }
        match build_motion(
            &model,
            weapon.as_ref(),
            hand_bone,
            &hit_shapes,
            &attack_shapes,
            selected,
            weapon_motions.get(&selected.slot),
        ) {
            Ok(data) => {
                field.insert(wanted[i], data);
            }
            Err(e) => eprintln!("{name}: field motion {} left out: {e}", wanted[i]),
        }
    }
    // The field variants with the weapon hidden, where they differ again.
    let mut bare = HashMap::new();
    for (i, selected) in bare_motions.iter().enumerate() {
        let Some(selected) = selected else { continue };
        let shown = field.get(&wanted[i]).or_else(|| motions.get(&wanted[i]));
        if shown.is_some_and(|d: &MotionData| d.slot == selected.slot) {
            continue;
        }
        match build_motion(
            &model,
            weapon.as_ref(),
            hand_bone,
            &hit_shapes,
            &attack_shapes,
            selected,
            weapon_motions.get(&selected.slot),
        ) {
            Ok(data) => {
                bare.insert(wanted[i], data);
            }
            Err(e) => eprintln!("{name}: bare motion {} left out: {e}", wanted[i]),
        }
    }
    // Weapon slot 1's motions: the set's at each clip's slot, a limit's
    // from its own key.
    if weapon2.is_some() {
        for d in motions
            .values_mut()
            .chain(field.values_mut())
            .chain(bare.values_mut())
        {
            let own2 = weapon2_motions.get(&d.slot);
            d.weapon2_motion = own2.map(|m| Arc::new(m.motion.clone()));
            d.weapon2_events = own2.map(frame_events).unwrap_or_default();
        }
        for (id, _, _, own2) in &limit_motions {
            if let Some(d) = motions.get_mut(id) {
                d.weapon2_motion = own2.as_ref().map(|m| Arc::new(m.motion.clone()));
                d.weapon2_events = own2.as_ref().map(frame_events).unwrap_or_default();
            }
        }
    }
    let parents: Vec<i32> = model
        .skinning
        .bones
        .iter()
        .map(|b| b.header_i32[1])
        .collect();
    let weapon_parents: Vec<i32> = weapon
        .as_ref()
        .map(|w| w.skinning.bones.iter().map(|b| b.header_i32[1]).collect())
        .unwrap_or_default();
    let helpers: Vec<bool> = model
        .skinning
        .bones
        .iter()
        .map(|b| b.header_i32[3] & 1 != 0)
        .collect();
    let weapon_helpers: Vec<bool> = weapon
        .as_ref()
        .map(|w| {
            w.skinning
                .bones
                .iter()
                .map(|b| b.header_i32[3] & 1 != 0)
                .collect()
        })
        .unwrap_or_default();
    let lengths = data::motion_eval::bone_lengths(&model.skinning.bones);
    let weapon_lengths = weapon
        .as_ref()
        .map(|w| data::motion_eval::bone_lengths(&w.skinning.bones))
        .unwrap_or_default();
    // The member's own effects and collision heights.
    let pax =
        data::object_effect::read_file_pax(library, &format!("obj/{name}.a.us")).map(Arc::new);
    let weapon_pax =
        data::object_effect::read_file_pax(library, &format!("obj/{weapon_name}.a.us"))
            .map(Arc::new);
    let weapon_bank_bytes = weapon
        .as_ref()
        .and_then(|_| library.find(&format!("obj/{weapon_name}.a.us")))
        .and_then(|f| visual::sound::object_bank(source, f.index, f.ordinal, f.name_hash));
    let body_bank_bytes = library
        .find(&format!("obj/{name}.a.us"))
        .and_then(|f| visual::sound::object_bank(source, f.index, f.ordinal, f.name_hash));
    let (mut body_lift, mut heal_lift) = (85f32, 105f32);
    let mut obj_shapes = Vec::new();
    if let Some(found) = library.find(&format!("obj/{name}.mdlx"))
        && let Ok(archive) = library.read_found(&found)
        && let Ok(entry) = bar_entry_typed(&archive, 23)
        && let Ok(shapes) = object_collision::read(entry)
    {
        let groups = object_collision::default_groups(entry).unwrap_or(0);
        obj_shapes = shapes
            .iter()
            .filter(|c| c.kind == 1 && groups >> (c.group & 31) & 1 != 0)
            .copied()
            .collect();
        if let Some(c) = shapes.iter().find(|c| c.kind == 1 && c.group == 0) {
            body_lift = c.position_height as f32;
        }
        if let Some(c) = shapes.iter().find(|c| c.kind == 9 && c.group == 0) {
            heal_lift = c.position_height as f32;
        }
    }
    // Ping (0xf) and Roxas (0xe) read Mulan's and Sora's rows
    // (FUN_1403e60c0).
    let stats_character = party_roster::stats_character(character as u8);
    let levels = (1..=99)
        .map(|l| data::battle_tables::character_level(lvup, u32::from(stats_character), l))
        .collect::<Result<Vec<_>, _>>()?;
    let (hp, mp) = visual::hud::starting_stats_of(plrp, stats_character)?;
    // PRTY word 6 (the KO timer) of the object's record, and the SSTM rates.
    let pref = bar_entry(system, b"pref")?;
    let entry = objects
        .iter()
        .find(|o| o.model_name == name.as_bytes())
        .ok_or("party object entry absent")?;
    let prty_index = entry.neo_moveset as i16 as i32;
    let prty = party_records::read_prty(bar_entry(pref, b"prty")?)?;
    let offset =
        actor_physics::prty_offset(&prty.offsets, prty_index).ok_or("PRTY record absent")?;
    let prty_words = prty
        .records
        .iter()
        .find(|r| r.offset == offset && !r.overlaps_table)
        .map(|r| r.words)
        .ok_or("PRTY record absent or overlaps table")?;
    let word = |i: usize| prty_words.get(i).map(|w| f32::from_bits(*w));
    let ko_time = word(6).ok_or("PRTY record too short")?;
    // PRTY word 2 (obj+0x130): the highest an air attack's jump goes.
    let jump_max = word(2).unwrap_or(party_members::AIR_MAX);
    let sstm_bytes = bar_entry(pref, b"sstm")?;
    let sstm_offset = u32::from_le_bytes(sstm_bytes.get(4..8).ok_or("SSTM pointer")?.try_into()?);
    let record = sstm_bytes
        .get(sstm_offset as usize..)
        .ok_or("SSTM record")?;
    let sstm = actor_physics::Sstm::read(record).ok_or("SSTM record truncated")?;
    let rates = party_hit::Rates::read(record).ok_or("SSTM rates truncated")?;
    let item_boost_rate = player::abilities::Rates::read(record)
        .ok_or("SSTM rates truncated")?
        .w164;
    // The member's own object script runs its acts (Goofy's Bash, the
    // guests' specials) on the object-script engine.
    let script = if acts {
        crate::test_room::enemy_script::script_payload(source, name).ok()
    } else {
        None
    };
    let blade_clips = Arc::new(party_blade::BladeClips(
        motions
            .keys()
            .copied()
            .filter_map(|slot| {
                let d = motions.get(&slot)?;
                Some((
                    slot as usize,
                    party_blade::BladeClip {
                        length: d.end(),
                        loop_start: d.loop_start,
                        roots: d.root.iter().map(|r| r.to_array()).collect(),
                        events: d.events.clone(),
                    },
                ))
            })
            .collect(),
    ));
    // The new-game record: the plrp row of key 0, its consumables (03system
    // `item` type 0) in the item slots, the rest in the ability slots.
    let kinds: HashMap<u16, u8> = data::item_table::read(bar_entry(system, b"item")?)?
        .iter()
        .map(|r| (r.id, r.kind))
        .collect();
    let new_game = data::battle_tables::new_game_row(plrp, stats_character)?
        .map(|row| party_members::Save {
            armor_slots: row.armor_slots.min(8),
            accessory_slots: row.accessory_slots.min(8),
            bonus: row.bonus,
            ..party_members::Save::new_game(row.item_slots, &row.ids, |id| {
                kinds.get(&id) == Some(&0)
            })
        })
        .unwrap_or(party_members::Save::EMPTY);
    Ok(PartyKind {
        name,
        rigid: model.skinning.rigid(),
        weapon_rigid: weapon.as_ref().and_then(|w| w.skinning.rigid()),
        model,
        weapon,
        motions,
        spheres,
        levels,
        hp,
        mp,
        records,
        pax,
        body_lift,
        heal_lift,
        hit_shapes: hit_shapes.iter().map(|h| (h.2, h.3)).collect(),
        target: combat::TargetStats {
            max_hp: hp,
            // (The level's and the record's join in `MemberRt::target`.)
            defense: 0,
            cap: 99999,
            min: 1,
            weakness: [100; 7],
        },
        ko_time,
        sstm,
        rates,
        character: character as u8,
        voices: None,
        script,
        blade_clips,
        object_type: entry.object_type,
        weight: entry.weight(),
        obj_shapes,
        new_game,
        item_boost_rate,
        field,
        parents,
        bare,
        weapon_parents,
        hand_bone,
        weapon2,
        hand2_bone,
        helpers,
        weapon_helpers,
        lengths,
        weapon_lengths,
        weapon_pax,
        weapon_bank_bytes,
        weapon_bank: None,
        body_bank_bytes,
        body_bank: None,
        voice_bank_bytes: None,
        member,
        jump_max,
        body_attacks,
    })
}

/// What a member's kind is rebuilt from when its equipped weapon changes.
pub struct ReloadSource {
    pub source: Arc<ProbeSource>,
    pub system: Vec<u8>,
    pub battle: Vec<u8>,
    pub objects: Vec<objentry::ObjectEntry>,
    pub items: Vec<data::item_table::Item>,
}

/// A member's record and numbers without a field object: from the save when
/// it holds them, else the new game's (00battle `plrp`).
pub fn make_reserve(
    src: &ReloadSource,
    base: &save::data::SaveData,
    object: u16,
    earned: &party_growth::Earned,
) -> Option<Reserve> {
    let entry = src
        .objects
        .iter()
        .find(|o| o.object_id == u32::from(object))?;
    let character = entry.character as u8;
    let plrp = bar_entry(&src.battle, b"plrp").unwrap_or(&[]);
    let row = party_roster::stats_character(character);
    let (hp, mp) = visual::hud::starting_stats_of(plrp, row).ok()?;
    let item_kinds = &src.items;
    let is_item = |id: u16| item_kinds.iter().any(|r| r.id == id && r.kind == 0);
    let new_game = data::battle_tables::new_game_row(plrp, row).ok()?.map_or(
        party_members::Save::EMPTY,
        |row| party_members::Save {
            armor_slots: row.armor_slots.min(8),
            accessory_slots: row.accessory_slots.min(8),
            bonus: row.bonus,
            ..party_members::Save::new_game(row.item_slots, &row.ids, is_item)
        },
    );
    let mut reserve = Reserve {
        character,
        object,
        save: new_game,
        hp,
        max_hp: hp,
        mp,
        max_mp: mp,
    };
    let fresh = !game_save::load_reserve(&mut reserve, base);
    party_growth::catch_up(&mut reserve, &party_growth::Tables::of(src), earned, fresh);
    // The sandbox's guests come with everything unlocked too.
    if crate::sandbox::on() {
        crate::test_room::unlock_all::member(&mut reserve.save, character, src);
    }
    Some(reserve)
}

/// FUN_1403e33f0's bookkeeping each tick: the record of whoever the row holds
/// as its reserve (a door's preset, a load, a swap with no field object). A
/// reserve leaving this place writes its record to the save first.
pub fn keep_reserve(game: &mut Game, objects: &[u16], world: u8) {
    let Some(src) = game.party_state.party_reload.clone() else {
        return;
    };
    let row = game_save::world_party(&game.save.party_table, world);
    let mut want = game_save::party_type(row[3]);
    // A reserve a code mod brought into the field (`party_manage`) keeps no
    // record beside it.
    if crate::mods::code::party_managed() && in_field(game, &src, objects, want) {
        want = 0x12;
    }
    let held = game
        .party_state
        .reserve
        .as_ref()
        .map(|r| game_save::character_type(r.character));
    let want = (want != 0x12).then_some(want);
    if held == want {
        return;
    }
    if let Some(old) = game.party_state.reserve.take() {
        game_save::store_reserve(&old, &mut game.save.base);
    }
    let object = want.and_then(|t| objects.get(t as usize).copied());
    let earned = party_growth::Earned::of(game.enemy.as_ref());
    game.party_state.reserve = object
        .filter(|&o| o != 0)
        .and_then(|o| make_reserve(&src, &game.save.base, o, &earned));
    let tick = game.tick;
    let character = game.party_state.reserve.as_ref().map(|r| r.character);
    game.event(
        serde_json::json!({"event":"party_reserve","tick":tick,"row":row,"character":character}),
    );
}

/// Member `i` is replaced by `new`: its body, weapon and record, on a thread
/// (FUN_1403e90e0). The newcomer takes the leaver's list index, so its follow
/// angle and gauge; `swap_weapons` finishes it.
pub fn start_replace(game: &mut Game, i: usize, new: Reserve) {
    if i >= game.party.len() {
        return;
    }
    let Some((item, handle)) = load_member(game, &new) else {
        return;
    };
    let m = &mut game.party[i];
    m.rebody = true;
    m.replacing = Some(new);
    m.reload = Some((item, handle));
}

/// A member's kind loading on a thread: its weapon item and the thread.
pub type MemberLoad = (u16, std::thread::JoinHandle<Result<PartyKind, String>>);

/// The load `start_replace` and `start_join` run for `new` (its body, its
/// equipped weapon, its limit motions), on a thread with its own library.
fn load_member(game: &Game, new: &Reserve) -> Option<MemberLoad> {
    let (Some(src), limits) = (
        game.party_state.party_reload.clone(),
        game.limits.party_limits.clone(),
    ) else {
        return None;
    };
    let entry = src
        .objects
        .iter()
        .find(|o| o.object_id == u32::from(new.object))?;
    let member = party_roster::by_character(new.character)?;
    let name: &'static str = Box::leak(
        String::from_utf8_lossy(&entry.model_name)
            .into_owned()
            .into_boxed_str(),
    );
    let item = new.save.weapon;
    let weapon = (item != 0)
        .then(|| weapon_object(&src, name, item))
        .flatten();
    // Its battle voices: this world's, else its home world's (as the room's
    // load reads them, `finish_party_load`).
    let world = game
        .save
        .world
        // (A made world has the voices of the world its recipe names for
        // them.)
        .and_then(|w| {
            ::area::progress::world_code(data::worlds::asset(w, data::worlds::Asset::Voices))
        })
        .unwrap_or("tt");
    let voice_paths = [
        format!("voice/us/battle/{world}0_{}.win32.scd", member.voice),
        format!(
            "voice/us/battle/{}0_{}.win32.scd",
            member.home, member.voice
        ),
    ];
    let handle = std::thread::spawn(move || {
        let mut library = Library::open(&src.source).map_err(|e| e.to_string())?;
        let mut kind = load(
            &src.source,
            &mut library,
            &src.system,
            bar_entry(&src.battle, b"lvup").unwrap_or(&[]),
            bar_entry(&src.battle, b"plrp").unwrap_or(&[]),
            &src.objects,
            name,
            member,
            limits.motions(member.character),
            weapon.as_deref(),
        )
        .map_err(|e| e.to_string())?;
        kind.voice_bank_bytes = voice_paths.iter().find_map(|p| library.read(p).ok());
        Ok(kind)
    });
    Some((item, handle))
}

/// A member joining the party as one of its own (a code mod's
/// `party_join`): its record and its kind loading. `swap_weapons` adds it
/// once loaded.
pub struct Joining {
    pub new: Reserve,
    pub load: MemberLoad,
}

/// `new` joins the party as a member of its own (a third beside Donald and
/// Goofy), loading on a thread as a replacement does. [rewrite design: a
/// code mod's `party_join`; the original has two members in the field]
fn start_join(game: &mut Game, new: Reserve) {
    let tick = game.tick;
    let character = new.character;
    match load_member(game, &new) {
        Some(load) => {
            game.party_state.joining = Some(Joining { new, load });
            game.event(
                serde_json::json!({"event":"party_join_start","tick":tick,"character":character}),
            );
        }
        None => {
            game.party_state.mod_events.push((
                code_mods::frame::event::PARTY_JOINED,
                i32::from(character),
                -1,
            ));
            game.event(serde_json::json!({"event":"party_join_error","tick":tick,
                "character":character,"error":"no member or object to load"}));
        }
    }
}

/// `--party-notice <row hex>:<mode>`: the row before the event, and its mode.
pub fn parse_notice(v: &str) -> Option<([u8; 4], i16)> {
    let (row, mode) = v.split_once(':')?;
    let n = u32::from_str_radix(row, 16).ok()?;
    Some((n.to_be_bytes(), mode.parse().ok()?))
}

/// FUN_140320680 and FUN_140320fc0: who came, who went, and the third line.
pub fn notice_texts(
    game: &Game,
    c: &CampRes,
    objects: &[u16],
    world: u8,
    old: [u8; 4],
    mode: i16,
) -> pause_menu::party::PartyNotice {
    let row = game_save::world_party(&game.save.party_table, world);
    let character = |t: u8| -> Option<u8> {
        let o = *objects.get(t as usize)?;
        let e = game
            .party_state
            .party_reload
            .as_ref()?
            .objects
            .iter()
            .find(|e| e.object_id == u32::from(o))?;
        Some(e.character as u8)
    };
    let names = |from: &[u8; 4], against: &[u8; 4]| -> Vec<u8> {
        let mut text = Vec::new();
        for b in game_save::party_changes(from, against) {
            let t = game_save::party_type(b);
            let Some(name) = character(t)
                .and_then(|ch| party_source(c, ch))
                .map(|s| &s.name)
            else {
                continue;
            };
            if !text.is_empty() {
                text.extend([1, 1, 1]);
            }
            // A locked member's name has icon 10 before it.
            if b & 0x80 != 0 {
                text.extend([0x09, 0x0a]);
            }
            text.extend_from_slice(name);
        }
        text
    };
    // The last locked slot's message (0x1405bbb40).
    let note = if mode == 2 {
        c.source.party_notice_note.clone()
    } else {
        row[1..]
            .iter()
            .filter(|&&b| b & 0x80 != 0)
            .filter_map(|&b| character(game_save::party_type(b)))
            .filter_map(|ch| {
                c.source
                    .party_lock_notes
                    .iter()
                    .find(|n| n.0 == ch)
                    .map(|n| n.1.clone())
            })
            .next_back()
            .unwrap_or_default()
    };
    let t = &c.source.party_notice;
    pause_menu::party::PartyNotice {
        title: t[0].clone(),
        in_label: t[1].clone(),
        out_label: t[2].clone(),
        ok: c.source.items.texts.ok.clone(),
        came: names(&row, &old),
        went: names(&old, &row),
        note,
    }
}

/// FUN_1403e2eb0 at each area load: the row names who stands in the field.
/// A member the row holds as active, and a field member it doesn't, make a
/// replacement (the row starting empty changes nothing). `KH2RW_PARTY` picks
/// the party by hand.
/// A code mod managing the party (`party_manage`) decides instead.
pub fn keep_actors(game: &mut Game, objects: &[u16], world: u8) {
    if crate::mods::code::party_managed()
        || visual::env::is_set("KH2RW_PARTY")
        || game.party_state.party_reload.is_none()
        || game.party.iter().any(|m| m.reload.is_some() || m.stored)
        || game
            .save
            .party_table
            .get(world as usize)
            .is_none_or(|r| *r == [0; 4])
    {
        return;
    }
    let row = game_save::world_party(&game.save.party_table, world);
    let active = [game_save::party_type(row[1]), game_save::party_type(row[2])];
    let is_field = |t: u8, party: &[MemberRt]| {
        party
            .iter()
            .any(|m| game_save::character_type(m.kind.character) == t)
    };
    let Some(&newcomer) = active
        .iter()
        .find(|&&t| t != 0x12 && !is_field(t, &game.party))
    else {
        return;
    };
    let Some(i) = game
        .party
        .iter()
        .position(|m| !active.contains(&game_save::character_type(m.kind.character)))
    else {
        return;
    };
    let Some(src) = game.party_state.party_reload.clone() else {
        return;
    };
    let earned = party_growth::Earned::of(game.enemy.as_ref());
    let Some(new) = objects
        .get(newcomer as usize)
        .filter(|&&o| o != 0)
        .and_then(|&o| make_reserve(&src, &game.save.base, o, &earned))
    else {
        return;
    };
    let m = &game.party[i];
    let old = Reserve {
        character: m.kind.character,
        object: 0,
        save: m.save,
        hp: m.hp,
        max_hp: m.max_hp,
        mp: m.mp.cur,
        max_mp: m.mp.max,
    };
    game_save::store_reserve(&old, &mut game.save.base);
    start_replace(game, i, new);
}

/// The character of member type `t`'s object in this place, if it has one.
fn object_character(src: &ReloadSource, objects: &[u16], t: u8) -> Option<u8> {
    let o = *objects.get(t as usize)?;
    if o == 0 {
        return None;
    }
    src.objects
        .iter()
        .find(|e| e.object_id == u32::from(o))
        .map(|e| e.character as u8)
}

/// Member `character` is the place's member of type `t`: the same character
/// as its object (a guest is this world's guest), else the same type.
fn fits(src: &ReloadSource, objects: &[u16], character: u8, t: u8) -> bool {
    match object_character(src, objects, t) {
        Some(c) => c == character,
        None => game_save::character_type(character) == t,
    }
}

/// Member type `t` of this place stands in the field, comes back from a
/// replacement, or is joining.
fn in_field(game: &Game, src: &ReloadSource, objects: &[u16], t: u8) -> bool {
    game.party
        .iter()
        .filter(|m| !m.away)
        .map(|m| {
            m.replacing
                .as_ref()
                .map_or(m.kind.character, |r| r.character)
        })
        .chain(game.party_state.joining.as_ref().map(|j| j.new.character))
        .any(|c| fits(src, objects, c, t))
}

/// The party as the code mods read it (`party` group, host API 1.4): the
/// members, the world's row and the place's party objects. [rewrite
/// design: the original has no mods]
pub fn mod_view(
    game: &Game,
    members: &crate::area::Members,
    world: u8,
) -> code_mods::frame::PartyView {
    use code_mods::frame::{PartyMember, PartyView, party_flag};
    let changing = game.party_state.change_in.map(|c| c.member);
    let src = game.party_state.party_reload.as_ref();
    let object_of = |name: &str| {
        src.and_then(|s| s.objects.iter().find(|e| e.model_name == name.as_bytes()))
            .map_or(0, |e| e.object_id as u16)
    };
    let party = game
        .party
        .iter()
        .enumerate()
        .map(|(i, m)| {
            let mut flags = 0;
            if m.away {
                flags |= party_flag::OUT;
            } else if m.stored {
                flags |= party_flag::HELD;
            }
            if m.reload.is_some() || m.replacing.is_some() || changing == Some(i) {
                flags |= party_flag::BUSY;
            }
            if m.hp <= 0 || m.down() {
                flags |= party_flag::DOWN;
            }
            PartyMember {
                character: m.kind.character,
                object: object_of(m.kind.name),
                hp: m.hp,
                max_hp: m.max_hp,
                mp: m.mp.cur,
                max_mp: m.mp.max,
                flags,
                position: m.follower.position,
                yaw: m.follower.yaw,
                strength: m.numbers()[0],
                magic: m.numbers()[1],
                defense: m.numbers()[2],
            }
        })
        .collect();
    let row_set = game
        .save
        .party_table
        .get(world as usize)
        .is_some_and(|r| *r != [0; 4]);
    let characters = game
        .party_state
        .party_reload
        .as_ref()
        .map(|src| {
            let mut seen: Vec<(u16, u8)> = Vec::new();
            for &o in members.objects.iter().chain(&members.friends) {
                if o != 0
                    && !seen.iter().any(|s| s.0 == o)
                    && let Some(e) = src.objects.iter().find(|e| e.object_id == u32::from(o))
                    && party_roster::by_character(e.character as u8).is_some()
                {
                    seen.push((o, e.character as u8));
                }
            }
            seen
        })
        .unwrap_or_default();
    PartyView {
        members: party,
        row: game_save::world_party(&game.save.party_table, world),
        row_set,
        place: members.objects.clone(),
        friends: members.friends.clone(),
        characters,
        voices: game
            .party
            .iter()
            .map(|m| {
                m.kind.voices.as_ref().map(|v| {
                    let (bank, rows) = v.rows_of(m.kind.character);
                    Arc::new(code_mods::frame::SoraVoices { bank, rows })
                })
            })
            .collect(),
    }
}

/// The party changes code mods asked for, in order, as far as they can run
/// now: a join waits for the one loading, a removal and the members' loads, a
/// member sent out waits for the change fading. [rewrite design]
pub fn apply_mod_ops(game: &mut Game) {
    use code_mods::frame::{PartyOp, event};
    let tick = game.tick;
    while let Some(&op) = game.party_state.mod_ops.front() {
        let index = |game: &Game, c: u8| game.party.iter().position(|m| m.kind.character == c);
        match op {
            PartyOp::Join(object) => {
                let busy = game.party_state.joining.is_some()
                    || !game.party_state.removing.is_empty()
                    || game
                        .party
                        .iter()
                        .any(|m| m.reload.is_some() || m.replacing.is_some());
                if busy {
                    return;
                }
                let earned = party_growth::Earned::of(game.enemy.as_ref());
                let new = game
                    .party_state
                    .party_reload
                    .clone()
                    .and_then(|src| make_reserve(&src, &game.save.base, object, &earned))
                    .filter(|_| game.party.len() < code_mods::frame::PARTY_MAX);
                match new {
                    Some(new) => start_join(game, new),
                    None => game
                        .party_state
                        .mod_events
                        .push((event::PARTY_JOINED, -1, -1)),
                }
            }
            PartyOp::Remove(c) => {
                if !game.party_state.removing.contains(&c) {
                    game.party_state.removing.push(c);
                }
            }
            PartyOp::Out(c, true) => {
                let Some(i) = index(game, c) else {
                    game.party_state.mod_ops.pop_front();
                    continue;
                };
                if !game.party[i].away {
                    if game.party_state.change_in.is_some() {
                        return;
                    }
                    super::super::party_change::send_out(game, i, tick);
                }
            }
            PartyOp::Out(c, false) => {
                if let Some(i) = index(game, c)
                    && game.party[i].away
                    && game.party_state.change_in.is_none_or(|ch| ch.member != i)
                {
                    let sora = game.sora.player.position;
                    let (mut seed, mut sector) = (tick as u32 | 1, i as u8);
                    let (at, yaw) =
                        player::forms::return_spot(&game.world, sora, &mut seed, &mut sector);
                    super::super::party_change::come_back(game, i, at, yaw);
                }
            }
            PartyOp::Call(c) => super::super::party_change::call_out(game, c),
            // (A member that is down stays down: its KO runs its own time.)
            PartyOp::Hp(c, hp) => {
                if let Some(i) = index(game, c) {
                    let m = &mut game.party[i];
                    if m.hp > 0 && !m.down() {
                        m.hp = hp.clamp(1, m.max_hp.max(1));
                    }
                }
            }
            PartyOp::Mp(c, mp) => {
                if let Some(i) = index(game, c) {
                    let m = &mut game.party[i];
                    m.mp.cur = mp.clamp(0, m.mp.max);
                }
            }
        }
        game.party_state.mod_ops.pop_front();
        game.event(serde_json::json!({"event":"party_mod_op","tick":tick,
            "op":format!("{op:?}")}));
    }
}

/// FUN_1403c2fc0: the newcomer stands where the leaver stood when the line to
/// Sora is clear (both 100 up), else 200 to 300 from him; and faces him. Its
/// numbers follow its record.
pub(crate) fn finish_replace(game: &mut Game, i: usize) {
    let sora = game.sora.player.position;
    let Some(m) = game.party.get(i) else { return };
    let at = m.follower.position;
    let lift = |p: [f32; 3]| [p[0], p[1] + 100., p[2]];
    let blocked = game.world.line_hit(lift(sora), lift(at)).is_some();
    let (mut seed, mut sector) = (game.tick as u32 | 1, i as u8);
    let (place, yaw) = if blocked {
        player::forms::return_spot(&game.world, sora, &mut seed, &mut sector)
    } else {
        let d = [sora[0] - at[0], sora[2] - at[2]];
        (at, d[0].atan2(d[1]))
    };
    let gear = {
        let m = &game.party[i];
        game_save::member_gear(&game.sora_record.ability_source, &m.save)
    };
    let abilities = member_abilities(&game.sora_record.ability_source, &game.party[i].save);
    let tick = game.tick;
    let m = &mut game.party[i];
    m.follower.position = place;
    m.follower.yaw = yaw;
    m.gear = gear;
    m.abilities = abilities;
    let (character, name) = (m.kind.character, m.kind.name);
    game.event(
        serde_json::json!({"event":"party_replace","tick":tick,"slot":i,
        "character":character,"member":name,"at":place,"blocked":blocked}),
    );
}

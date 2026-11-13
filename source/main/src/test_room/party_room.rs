//! Donald and Goofy in the test room: their models, staff and shield, and
//! motions found by name in the installed archives, the behaviour of
//! `player::party_members`, the hits their weapon windows land on the enemy,
//! and the mesh presentation.
//!
//! Built: standing, walking, running, the two ground attacks and Donald's
//! four spells (`player::party_spell`: Fire, Blizzard, Thunder and Cure
//! with their effect elements, volumes, MP and heal), and the member being
//! hit (`player::party_hit`): the enemy's claws land on its HIT spheres,
//! Goofy's shield guards, the reaction motions play, a hit during a cast
//! interrupts it, and HP 0 lays the member down until the timer or a Cure
//! revives it. Air attacks, items, Limits and Goofy's Bash follow the specs
//! under `party-01`.
use super::*;
use data::motion_eval::{ChainTop, World as Joint};
use data::path_lookup::Library;
use player::party_hit;
use player::party_members::{self, Follower, Target};
use player::party_motion;
use player::party_roster;
use player::party_spell;
use std::sync::Arc;

/// The motion ids loaded for a member: idle, walk, run and the two ground
/// attacks.
const MOTIONS: [u16; 5] = [0, 1, 2, 151, 152];
/// The reaction motions, loaded when the set holds them: the flinches and
/// air flinches, the blows and their land motions, the guard bounce, the
/// DEAD motion and the get-up.
/// Goofy's Bash: the throw, the return and the shield's spin.
const BASH_MOTIONS: [u16; 3] = [192, 193, 201];
/// The motions a member's script acts may play beyond the base ones: the
/// jump, fall, land and the others below 10, and the specials' range.
const ACT_MOTIONS: [std::ops::RangeInclusive<u16>; 2] = [3..=9, 190..=230];
const REACTIONS: [u16; 15] = [10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 41, 54, 55, 43, 5];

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
    pub weapon: Option<model_inspection::InspectionModel>,
    pub motions: HashMap<u16, MotionData>,
    /// The weapon's attack spheres by group: offset and radius (bone 2).
    pub spheres: HashMap<u8, Vec<(Vec3, f32)>>,
    /// Strength and Magic from the character's LVUP row at level 1.
    pub strength: i32,
    pub magic: i32,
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
    /// The member as a target: maximum HP and Defence (`plrp` row plus the
    /// level-1 `lvup` row), the player-type clamps and no weaknesses.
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

    fn by_slot(&self, slot: usize) -> Option<&MotionData> {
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

pub struct MemberRt {
    /// Who takes this member's place when `reload` finishes (FUN_1403e90e0).
    pub replacing: Option<Reserve>,
    pub kind: Arc<PartyKind>,
    pub follower: Follower,
    /// The game tick the current attack started, for hit instance keys.
    pub started: u64,
    /// Absorbed by a Drive form (FUN_140400b20): out of the field until
    /// the revert brings it back (drive_room).
    pub stored: bool,
    /// Not in this world's party row (FUN_1403e3680 places slot k by the
    /// row's member types): out of the field (and `stored`) until a world
    /// whose row holds it.
    pub away: bool,
    /// Current and maximum HP, and MP with its charge (FUN_1403d3cf0).
    pub hp: i32,
    pub max_hp: i32,
    pub mp: player::magic::Mp,
    /// The spell act running (the act manager, obj+0x390) and the number
    /// of casts so far (keys of its effects and volumes).
    pub cast: Option<party_spell::Cast>,
    pub casts: u64,
    /// A spell attack began this tick and has no act yet.
    pub armed: bool,
    /// A cast the tour orders: record and heal slot (taken by the next
    /// tick).
    pub forced: Option<(party_members::Record, u8)>,
    /// The attacks that hit this member (obj+0xc98) and the KO marker
    /// effect (00effect element 14) while it lies down.
    pub record: combat::HitRecord,
    pub ko_fx: bool,
    /// Ticks left of a prize's heal effect (+0xd40, FUN_1403d68b0).
    pub heal_ticks: f32,
    /// The motion the running act started (`sysobj_motion_id == m` in its
    /// waits) and whether its shot was clashed by a guard last tick.
    pub cast_motion: u16,
    pub reflected: bool,
    /// The member voices and the motion and tick its frame triggers were
    /// last scanned at.
    pub voices: Option<drive_room::Voices>,
    pub voice_at: (u16, u32),
    /// Sounds this member raised this tick that play at it (the blows it
    /// takes): the room places them at its origin (`place_sounds`).
    pub sounds_out: Vec<(u32, &'static str)>,
    /// The battle lines this member asked its YS::VOICE for this tick (the
    /// sound id, the vtbl row's priority): FUN_1403d69b0 -> FUN_1403dad90 ->
    /// FUN_1403ce580, decided by `voice_slot`.
    pub voice_lines: Vec<(u32, i32)>,
    /// Frame trigger 8 of the member's own motion and of its weapon's raised
    /// this tick (`member_sound`).
    pub motion_sounds: super::member_sound::Raised,
    /// The item-use trigger of the running item motion has fired.
    pub item_fired: bool,
    /// The member's character record (abilities, item slots, frequencies).
    pub save: party_members::Save,
    /// The record's ability record (stats+0x1d0, FUN_1404014a0 and the
    /// abilities its equipment gives through FUN_1403c1190), rebuilt with
    /// `gear`.
    pub abilities: player::abilities::Abilities,
    /// The weapon object's own state: hidden, shown or fading in.
    pub weapon_draw: party_motion::WeaponDraw,
    /// What the record's weapon, armor and accessories add to its status
    /// totals (FUN_1403c1d90 through FUN_1403c1190), rebuilt when the camp
    /// closes; the level row's numbers stay in `kind`.
    pub gear: player::equipment_stats::Totals,
    /// The weapon item `kind` was built for (0: the base weapon), and the
    /// rebuild for another one while it loads.
    pub weapon_item: u16,
    pub reload: Option<(u16, std::thread::JoinHandle<Result<PartyKind, String>>)>,
    /// The rebuild is another body (`wear`), so the body is spawned again too.
    pub rebody: bool,
    /// The HUD event the gauge has not read yet (0 none, 1-3 hit, 4 heal;
    /// FUN_1403d60c0 and FUN_1403d2eb0 post it).
    pub event: u8,
    /// The Bash the object-script engine runs (Goofy's `blade` act), the
    /// shield while it is out of the hand and the attack volumes of the last
    /// tick by key (a volume that struck feeds its hit callback).
    pub blade: Option<party_blade::Blade>,
    pub shield: Option<party_blade::Shield>,
    pub bash_keys: Vec<(u64, usize)>,
    /// A party limit's scene drives the member this tick (party_limit).
    pub limit: Option<party_members::Scripted>,
    /// The battle style's targeting (FUN_1401b8910) and the enemy that hit
    /// the member last (obj+0xf88), by candidate key.
    pub targeting: player::party_style::Targeting,
    pub attacker: Option<u64>,
    /// What the member stood on after its last move (obj+0x9d8): an object
    /// mesh's owner and index.
    pub riding: Option<(u64, usize)>,
    /// The controller start and frame the motion's frame triggers were last
    /// scanned at (the elements they start).
    pub fx_at: Option<(u32, f32)>,
}

/// `FUN_1403d60c0`'s gauge event of a hit: a dead member or a blow-class
/// reaction (4, 7, 9, 0xb, 0xf, 0x11) is 3, a flinch class (3, 6, 8, 10,
/// 0xd, 0x10, 0x12) 2, any other that reacts or hurts 1.
fn gauge_event(dead: bool, reaction: u8, damage: i32) -> u8 {
    if dead {
        return 3;
    }
    match reaction {
        3 | 6 | 8 | 10 | 0xd | 0x10 | 0x12 => 2,
        4 | 7 | 9 | 0xb | 0xf | 0x11 => 3,
        0 if damage < 1 => 0,
        _ => 1,
    }
}

/// An item the party used, waiting out `DAT_140623bcc` (30 ticks) before it
/// heals (`FUN_1403f6790` queues it, `FUN_1403f6960` runs it).
pub struct PendingItem {
    pub delay: f32,
    pub item: u16,
    /// The party slot it is for (0 Sora, 1 Donald, 2 Goofy).
    pub target: u8,
    /// The user's Item Boost (percent added to 100).
    pub boost: u16,
}

/// The wait between the use trigger and the heal (`DAT_140623bcc`).
const ITEM_DELAY: f32 = 30.;

/// The items that heal the whole party (`FUN_1403c4780`: 5, 6, 7, 0x83).
fn heals_all(item: u16) -> bool {
    matches!(item, 5..=7 | 0x83)
}

fn matrix(m: &[u32; 16], root: Vec3) -> Mat4 {
    let mut m = Mat4::from_cols_array(&m.map(f32::from_bits));
    m.w_axis -= root.extend(0.);
    m
}

/// Samples one motion (and the weapon's) at every tick.
fn build_motion(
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
        let (pose, evaluated) = model.skinning.sample_evaluated(&selected.motion, key)?;
        let r = Vec3::from_array(evaluated.root_translation);
        // Raw-matrix motions have no joints to blend, or to skin from later.
        let has_joints = evaluated.joints.len() >= bones;
        let frame = (!has_joints).then(|| {
            pose.position_bits
                .iter()
                .map(|p| Vec3::from_array(p.map(f32::from_bits)) - r)
                .collect()
        });
        let matrices =
            (!has_joints).then(|| pose.matrix_bits.iter().map(|m| matrix(m, r)).collect());
        let hit = hit_shapes
            .iter()
            .map(|&(bone, offset, _, _)| {
                pose.matrix_bits
                    .get(bone)
                    .map_or(Vec3::ZERO, |m| matrix(m, r).transform_point3(offset))
            })
            .collect();
        let body_attack = attack_shapes
            .iter()
            .map(|&(bone, offset)| match bone {
                Some(bone) => pose
                    .matrix_bits
                    .get(bone)
                    .map_or(offset, |m| matrix(m, r).transform_point3(offset)),
                None => offset,
            })
            .collect();
        let hand = pose
            .matrix_bits
            .get(hand_bone)
            .map_or(Mat4::IDENTITY, |m| matrix(m, r));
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
    limit_motions: Vec<(u16, motion::SelectedMotion, Option<motion::SelectedMotion>)>,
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
    for (id, body, own) in &limit_motions {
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
    let row = data::battle_tables::player_level(lvup, stats_character as usize, 1)?;
    let (hp, mp) = visual::hud::starting_stats_of(plrp, stats_character)?;
    // The new-game plrp row's Defence (+8) joins the level row's.
    let plrp_def = (0..plrp
        .get(4..8)
        .map_or(0, |c| u32::from_le_bytes(c.try_into().unwrap())) as usize)
        .map(|i| 8 + i * 128)
        .find(|&at| {
            plrp.get(at..at + 3)
                .is_some_and(|e| u16::from_le_bytes([e[0], e[1]]) == 0 && e[2] == stats_character)
        })
        .and_then(|at| plrp.get(at + 8).copied())
        .unwrap_or(0) as i32;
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
        super::enemy_script::script_payload(source, name).ok()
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
    let new_game = data::battle_tables::new_game_row(plrp, character as u8)?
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
        model,
        weapon,
        motions,
        spheres,
        strength: row.strength as i32,
        magic: row.magic as i32,
        hp,
        mp,
        records,
        pax,
        body_lift,
        heal_lift,
        hit_shapes: hit_shapes.iter().map(|h| (h.2, h.3)).collect(),
        target: combat::TargetStats {
            max_hp: hp,
            defense: row.defense as i32 + plrp_def,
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
        helpers,
        weapon_helpers,
        lengths,
        weapon_lengths,
        weapon_pax,
        weapon_bank_bytes,
        weapon_bank: None,
        body_bank_bytes,
        body_bank: None,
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
) -> Option<Reserve> {
    let entry = src
        .objects
        .iter()
        .find(|o| o.object_id == u32::from(object))?;
    let character = entry.character as u8;
    let plrp = bar_entry(&src.battle, b"plrp").unwrap_or(&[]);
    let (hp, mp) = visual::hud::starting_stats_of(plrp, character).ok()?;
    let item_kinds = &src.items;
    let is_item = |id: u16| item_kinds.iter().any(|r| r.id == id && r.kind == 0);
    let new_game = data::battle_tables::new_game_row(plrp, character)
        .ok()?
        .map_or(party_members::Save::EMPTY, |row| party_members::Save {
            armor_slots: row.armor_slots.min(8),
            accessory_slots: row.accessory_slots.min(8),
            bonus: row.bonus,
            ..party_members::Save::new_game(row.item_slots, &row.ids, is_item)
        });
    let mut reserve = Reserve {
        character,
        object,
        save: new_game,
        hp,
        max_hp: hp,
        mp,
        max_mp: mp,
    };
    game_save::load_reserve(&mut reserve, base);
    Some(reserve)
}

/// FUN_1403e33f0's bookkeeping each tick: the record of whoever the row holds
/// as its reserve (a door's preset, a load, a swap with no field object). A
/// reserve leaving this place writes its record to the save first.
pub fn keep_reserve(game: &mut Game, objects: &[u16], world: u8) {
    let Some(src) = game.party_reload.clone() else {
        return;
    };
    let row = game_save::world_party(&game.save.party_table, world);
    let want = game_save::party_type(row[3]);
    let held = game
        .reserve
        .as_ref()
        .map(|r| game_save::character_type(r.character));
    let want = (want != 0x12).then_some(want);
    if held == want {
        return;
    }
    if let Some(old) = game.reserve.take() {
        game_save::store_reserve(&old, &mut game.save.base);
    }
    let object = want.and_then(|t| objects.get(t as usize).copied());
    game.reserve = object
        .filter(|&o| o != 0)
        .and_then(|o| make_reserve(&src, &game.save.base, o));
    let tick = game.tick;
    let character = game.reserve.as_ref().map(|r| r.character);
    game.event(
        serde_json::json!({"event":"party_reserve","tick":tick,"row":row,"character":character}),
    );
}

/// Member `i` is replaced by `new`: its body, weapon and record, on a thread
/// (FUN_1403e90e0). The newcomer takes the leaver's list index, so its follow
/// angle and gauge; `swap_weapons` finishes it.
pub fn start_replace(game: &mut Game, i: usize, new: Reserve) {
    let (Some(src), limits) = (game.party_reload.clone(), game.party_limits.clone()) else {
        return;
    };
    let Some(entry) = src
        .objects
        .iter()
        .find(|o| o.object_id == u32::from(new.object))
    else {
        return;
    };
    let Some(member) = party_roster::by_character(new.character) else {
        return;
    };
    let name: &'static str = Box::leak(
        String::from_utf8_lossy(&entry.model_name)
            .into_owned()
            .into_boxed_str(),
    );
    let item = new.save.weapon;
    let weapon = (item != 0)
        .then(|| weapon_object(&src, name, item))
        .flatten();
    let Some(m) = game.party.get_mut(i) else {
        return;
    };
    let handle = std::thread::spawn(move || {
        let mut library = Library::open(&src.source).map_err(|e| e.to_string())?;
        load(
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
        .map_err(|e| e.to_string())
    });
    m.rebody = true;
    m.replacing = Some(new);
    m.reload = Some((item, handle));
}

/// `--party-notice <row hex>:<mode>`: the row before the event, and its mode.
pub fn parse_notice(v: &str) -> Option<([u8; 4], i16)> {
    let (row, mode) = v.split_once(':')?;
    let n = u32::from_str_radix(row, 16).ok()?;
    Some((n.to_be_bytes(), mode.parse().ok()?))
}

pub fn notice_arg(row: [u8; 4], mode: i16) -> String {
    format!("{:08x}:{mode}", u32::from_be_bytes(row))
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
pub fn keep_actors(game: &mut Game, objects: &[u16], world: u8) {
    if std::env::var_os("KH2RW_PARTY").is_some()
        || game.party_reload.is_none()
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
    let Some(src) = game.party_reload.clone() else {
        return;
    };
    let Some(new) = objects
        .get(newcomer as usize)
        .filter(|&&o| o != 0)
        .and_then(|&o| make_reserve(&src, &game.save.base, o))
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

/// FUN_1403ef8b0: the weapon object of `item` in the WENT set of the
/// member object `member` (objentry +0x4e), by the item record's +4.
pub fn weapon_object(src: &ReloadSource, member: &str, item: u16) -> Option<String> {
    let o = src
        .objects
        .iter()
        .find(|o| o.model_name == member.as_bytes())?;
    let went = bar_entry(&src.system, b"went").ok()?;
    let set = data::weapon_entry::set(went, usize::from(o.neo_moveset)).ok()?;
    let amount = src.items.iter().find(|i| i.id == item)?.amount;
    let id = data::weapon_entry::object_id(&set, amount)?;
    let e = src.objects.iter().find(|e| e.object_id == id)?;
    String::from_utf8(e.model_name.clone()).ok()
}

/// The record's weapon changed: rebuild the member's kind with that weapon
/// object on a thread (`swap_weapons` puts it in place).
pub fn start_reweapon(
    src: &Arc<ReloadSource>,
    limits: &Arc<party_limit::LimitSource>,
    m: &mut MemberRt,
) {
    let item = m.save.weapon;
    if item == m.weapon_item || m.reload.as_ref().is_some_and(|(i, _)| *i == item) {
        return;
    }
    let weapon = match item {
        0 => None,
        _ => match weapon_object(src, m.kind.name, item) {
            Some(w) => Some(w),
            None => {
                eprintln!("{}: no weapon object for item {item}", m.kind.name);
                return;
            }
        },
    };
    eprintln!(
        "{}: weapon item {item} -> {}",
        m.kind.name,
        weapon.as_deref().unwrap_or("the base weapon")
    );
    let (src, limits) = (src.clone(), limits.clone());
    let (name, member) = (m.kind.name, m.kind.member);
    let handle = std::thread::spawn(move || {
        let mut library = Library::open(&src.source).map_err(|e| e.to_string())?;
        load(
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
        .map_err(|e| e.to_string())
    });
    m.reload = Some((item, handle));
}

/// Rebuilds a member's kind on the body `model` (the debug menu's Outfits
/// page); `swap_weapons` puts it in place. Its records and level stay the
/// member's.
pub fn wear(game: &mut Game, character: u8, model: &str) {
    let (Some(src), limits) = (game.party_reload.clone(), game.party_limits.clone()) else {
        return;
    };
    let Some(m) = game
        .party
        .iter_mut()
        .find(|m| m.kind.member.character == character)
    else {
        return;
    };
    let name: &'static str = Box::leak(model.to_owned().into_boxed_str());
    let item = m.save.weapon;
    let weapon = (item != 0)
        .then(|| weapon_object(&src, name, item))
        .flatten();
    let member = m.kind.member;
    let handle = std::thread::spawn(move || {
        let mut library = Library::open(&src.source).map_err(|e| e.to_string())?;
        load(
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
        .map_err(|e| e.to_string())
    });
    m.rebody = true;
    m.reload = Some((item, handle));
}

/// A rebuilt kind takes the member's place, and its weapon meshes are
/// spawned again (the body too when it is another model).
#[allow(clippy::too_many_arguments)]
pub fn swap_weapons(
    mut commands: Commands,
    mut game: ResMut<Game>,
    roots: Query<(Entity, &PartyRoot)>,
    parts: Query<(Entity, &PartyPart)>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<FogMaterial>>,
    mut images: ResMut<Assets<Image>>,
) {
    let tick = game.tick;
    let mut events = Vec::new();
    let mut replaced = Vec::new();
    for (i, m) in game.party.iter_mut().enumerate() {
        if !m.reload.as_ref().is_some_and(|(_, h)| h.is_finished()) {
            continue;
        }
        let Some((item, handle)) = m.reload.take() else {
            continue;
        };
        let rebody = std::mem::take(&mut m.rebody);
        let mut kind = match handle.join() {
            Ok(Ok(kind)) => kind,
            Ok(Err(e)) => {
                eprintln!("{}: rebuild failed: {e}", m.kind.name);
                events.push(serde_json::json!({"event":"party_weapon_error","tick":tick,
                    "member":m.kind.name,"item":item,"error":e}));
                continue;
            }
            Err(_) => continue,
        };
        let replacing = m.replacing.take();
        if replacing.is_none() {
            kind.voices = m.kind.voices.clone();
        }
        m.kind = Arc::new(kind);
        if let Some(new) = replacing {
            // FUN_1403e90e0: the leaver's record is already written.
            m.hp = new.hp;
            m.max_hp = new.max_hp;
            m.mp = player::magic::Mp::new(new.max_mp);
            let delta = new.mp - m.mp.cur;
            if delta != 0 {
                m.mp.add(delta);
            }
            m.save = new.save;
            m.follower = m.follower.with_personality(party_members::Personality {
                jump_max: m.kind.jump_max,
                ..m.kind.member.personality
            });
            m.bash_keys.clear();
            m.forced = None;
            m.limit = None;
            m.heal_ticks = 0.;
            replaced.push(i);
        }
        m.weapon_item = item;
        // FUN_1403d7c70: a new weapon object starts hidden (FUN_1403ef750).
        m.weapon_draw = Default::default();
        for (e, part) in &parts {
            if part.member == i && (part.weapon || rebody) {
                commands.entity(e).despawn();
            }
        }
        let root = roots.iter().find(|(_, r)| r.0 == i).map(|(e, _)| e);
        if rebody {
            // The old body's motion may not be in the new kind.
            m.follower.attack = None;
            m.cast = None;
            if let (Some(root), Some(idle)) = (root, m.kind.motions.get(&0)) {
                spawn_body(
                    &mut commands,
                    &m.kind,
                    idle,
                    root,
                    i,
                    &mut meshes,
                    &mut materials,
                    &mut images,
                );
            }
            events.push(serde_json::json!({"event":"party_body","tick":tick,
                "member":m.kind.name,"parts":m.kind.model.parts.len()}));
        }
        let pose = m
            .kind
            .motions
            .get(&0)
            .and_then(|idle| idle.weapon_vertices(m.kind.weapon.as_ref(), 0));
        if let (Some(root), Some(weapon), Some(pose)) = (root, &m.kind.weapon, pose) {
            for (ordinal, entity) in spawn_model(
                &mut commands,
                weapon,
                &pose,
                root,
                &mut meshes,
                &mut materials,
                &mut images,
            ) {
                if let Some(entity) = entity {
                    commands.entity(entity).insert(PartyPart {
                        member: i,
                        ordinal,
                        weapon: true,
                    });
                }
            }
        }
        events.push(serde_json::json!({"event":"party_weapon","tick":tick,
            "member":m.kind.name,"item":item,
            "parts":m.kind.weapon.as_ref().map(|w| w.parts.len())}));
    }
    for e in events {
        game.event(e);
    }
    for i in replaced {
        finish_replace(&mut game, i);
    }
}

/// FUN_1403c2fc0: the newcomer stands where the leaver stood when the line to
/// Sora is clear (both 100 up), else 200 to 300 from him; and faces him. Its
/// numbers follow its record.
fn finish_replace(game: &mut Game, i: usize) {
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
        game_save::member_gear(&game.ability_source, &m.save)
    };
    let abilities = member_abilities(&game.ability_source, &game.party[i].save);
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

/// Marks a member's root and its mesh parts.
#[derive(Component)]
pub struct PartyRoot(pub usize);

/// A member's body is skinned on the GPU (visual::skin).
pub fn skinned(kind: &PartyKind) -> bool {
    kind.rigid.is_some() && visual::skin::enabled()
}

/// Each joint's matrix.
fn bone_matrices(joints: &[Joint]) -> Vec<Mat4> {
    joints
        .iter()
        .map(|w| Mat4::from_cols_array_2d(&w.matrix()))
        .collect()
}

/// Spawns member `member`'s body parts under `root`, at the idle motion's
/// first tick: skinned on the GPU when `skinned`, else posed there.
#[allow(clippy::too_many_arguments)]
pub fn spawn_body(
    commands: &mut Commands,
    kind: &PartyKind,
    idle: &MotionData,
    root: Entity,
    member: usize,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<FogMaterial>,
    images: &mut Assets<Image>,
) {
    let gpu = skinned(kind);
    let Some((body, _, _)) = idle.posed_body(&kind.model, 0, gpu) else {
        return;
    };
    let parts = match (body, &kind.rigid) {
        (Body::Bones(matrices), Some(rigid)) => {
            commands
                .entity(root)
                .insert(visual::skin::SkinPose::new(matrices));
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
        (Body::Vertices(pose), _) => spawn_model(
            commands,
            &kind.model,
            &pose,
            root,
            meshes,
            materials,
            images,
        ),
        (Body::Bones(_), None) => return,
    };
    for (ordinal, entity) in parts {
        if let Some(entity) = entity {
            commands.entity(entity).insert(PartyPart {
                member,
                ordinal,
                weapon: false,
            });
        }
    }
}

/// A member's shown body: its vertices, or its bones' matrices (root
/// removed) when it is skinned on the GPU.
pub enum Body {
    Vertices(Vec<Vec3>),
    Bones(Vec<Mat4>),
}
#[derive(Component)]
pub struct PartyPart {
    pub member: usize,
    pub ordinal: usize,
    pub weapon: bool,
}

/// Instance keys of party attack windows live above Sora's and the spells'.
const KEY_BASE: u64 = 1 << 61;
/// Effect handles of the casts (`player::party_spell` keys).
const FX_BASE: u64 = 1 << 60;
/// Donald's MP Charge length (`prty[7]`, 1200).
const CHARGE: f32 = 1200.;

/// The enemy's HIT spheres at its current motion tick: centre, radius and
/// whether the shape is a high one.
fn enemy_bodies(rt: &EnemyRuntime) -> Vec<(Vec3, f32, bool)> {
    let enemy_at = Vec3::from_array(rt.enemy.position);
    let enemy_turn = Quat::from_rotation_y(rt.enemy.yaw);
    let ec = &rt.clips.0[&rt.enemy.motion];
    let bones = &ec.bones[(rt.enemy.motion_tick as usize).min(ec.bones.len() - 1)];
    rt.body
        .iter()
        .filter_map(|&(b, offset, r, high)| {
            let mat = bones.get(&b)?;
            Some((
                enemy_at + enemy_turn * mat.transform_point3(offset),
                r,
                high,
            ))
        })
        .collect()
}

/// `target_pos(btlobj_target)`: the centre of the enemy's first TARGET
/// shape, else above its origin.
fn enemy_centre(rt: &EnemyRuntime) -> Vec3 {
    let origin = Vec3::from_array(rt.enemy.position);
    let turn = Quat::from_rotation_y(rt.enemy.yaw);
    let shape = rt.targets.first().and_then(|&(bone, offset, _, _)| {
        let ec = rt.clips.0.get(&rt.enemy.motion)?;
        let bones = ec
            .bones
            .get((rt.enemy.motion_tick as usize).min(ec.bones.len().saturating_sub(1)))?;
        Some(origin + turn * bones.get(&bone)?.transform_point3(offset))
    });
    shape.unwrap_or(origin + Vec3::Y * 70.)
}

/// A member's attacker terms: Strength and Magic of its level row, a
/// player-type owner, its element percents (FUN_1403c12f0's stats +0x218..;
/// Fire, Blizzard and Thunder Boost, as Donald's staves give).
fn attacker(
    kind: &PartyKind,
    gear: &player::equipment_stats::Totals,
    abilities: &player::abilities::Abilities,
) -> combat::AttackerStats {
    combat::AttackerStats {
        strength: kind.strength + i32::from(gear.strength),
        magic: kind.magic + i32::from(gear.magic),
        max: 99999,
        min: 1,
        mods: combat::AttackerMods {
            player_type: true,
            element_percent: abilities.element.map(i32::from),
            ..combat::AttackerMods::default()
        },
    }
}

/// FUN_1403c1d90 for a member: its weapon, armor and accessories (their stat
/// rows' abilities, FUN_1403c1190), then its equipped slots (FUN_1404014a0).
pub fn member_abilities(
    source: &AbilitySource,
    save: &party_members::Save,
) -> player::abilities::Abilities {
    let take = |list: &[u16; 8], n: u8| list[..usize::from(n).min(8)].to_vec();
    let equipment = pause_menu::items::Equipment {
        weapon: save.weapon,
        armor: take(&save.armor, save.armor_slots),
        accessories: take(&save.accessories, save.accessory_slots),
        ..Default::default()
    };
    source.build_with_form(&save.abilities, &equipment, None)
}

/// Starts a cast the tour orders: the spell's act against the enemy, on the
/// next tick. Returns false when the member cannot start it.
pub fn order_cast(game: &mut Game, member: usize, spell: party_members::Spell, heal: u8) -> bool {
    let Some(m) = game.party.get_mut(member) else {
        return false;
    };
    let Some(record) = m
        .kind
        .records
        .iter()
        .find(|r| r.spell == Some(spell))
        .copied()
    else {
        return false;
    };
    if m.stored {
        return false;
    }
    // It starts as soon as the member is free; no new decision is made
    // meanwhile.
    m.forced = Some((record, heal));
    true
}

/// Orders the member's `nth` special (its records with a spell or act, in
/// order); returns it when there is one.
pub fn order_special(game: &mut Game, member: usize, nth: usize) -> Option<party_members::Spell> {
    let m = game.party.get_mut(member)?;
    let record = *m
        .kind
        .records
        .iter()
        .filter(|r| r.spell.is_some())
        .nth(nth)?;
    if m.stored {
        return None;
    }
    m.forced = Some((record, 0));
    record.spell
}

/// The hit spark of a member's spell volume: the element of the member's own
/// PAX chosen by the ATKP's hit-effect category (`attack_set_pax`,
/// FUN_1402c6730), started at the contact point facing the hit.
pub fn spell_spark(
    pax: &Arc<data::object_effect::Pax>,
    effect: u8,
    contact: [f32; 3],
    direction: [f32; 3],
    key: u64,
    context: u64,
) -> Option<Vec<spell_fx::Call>> {
    // mask = (0x100000000 << (hitEffect - 1)) | context (FUN_1403d1b40).
    let mask = super::hit_bits(effect.wrapping_sub(1)) | context;
    let element = pax.by_category(mask)?;
    Some(vec![
        spell_fx::Call {
            pax: Some(pax.clone()),
            fx: player::magic::Fx::Start {
                key,
                id: element.id,
                bound: None,
                at: Some(contact),
            },
        },
        spell_fx::Call {
            pax: None,
            fx: player::magic::Fx::Dir(key, direction),
        },
    ])
}

/// One volume of a cast against the enemy's body: the hit record, the
/// ATKP step row and the damage with the caster's stats.
#[allow(clippy::too_many_arguments)]
pub fn land_volume(
    rt: &mut EnemyRuntime,
    index: usize,
    name: &str,
    stats: &combat::AttackerStats,
    v: &player::magic::Volume,
    key: u64,
    facing: Vec3,
    tick: u64,
    (sound_at, weapon): (&mut super::PlacedSounds, Option<super::SoundWeapon>),
    log: &mut Option<File>,
) -> Option<(Vec3, Vec3, u8)> {
    if !rt.enabled || !rt.enemy.targetable() || !ensure_attack_rows(rt, v.atkp, v.sub) {
        return None;
    }
    let bodies = enemy_bodies(rt);
    rt.instance_seen.insert(key, tick);
    let (aid, grp) = *rt.instance_ids.entry(key).or_insert_with(|| {
        let combo = rt
            .steps
            .get(&(v.atkp, v.sub))
            .map_or(0, |r| r[0].combo_group as i32);
        (
            rt.ids.allocate(),
            if combo != 0 {
                combo
            } else {
                combat::allocate_group(&mut rt.next_group)
            },
        )
    });
    if rt.enemy.record.has(aid) {
        return None;
    }
    let mut hit = None;
    for c in combat::swept_volume(v.centre, v.previous, v.radius, v.height) {
        if hit.is_none()
            && let Some(&(_, _, high)) = bodies.iter().find(|(b, r, _)| {
                combat::volume_hits_sphere(c, v.radius, v.height, b.to_array(), *r)
            })
        {
            hit = Some((Vec3::from_array(c), high));
        }
    }
    let (at, high) = hit?;
    let rows = rt.steps[&(v.atkp, v.sub)].clone();
    let cure = matches!(rows[0].kind, 5 | 6);
    let (counted, row) = rt.enemy.record.hit(aid, grp, cure, |count| {
        let r = data::battle_tables::step_index(&rows, count);
        (r, rows[r].interval)
    });
    if !counted {
        return None;
    }
    let attack = params_of(&rows[row]);
    let enemy_at = Vec3::from_array(rt.enemy.position);
    let dir = match v.moving {
        Some(m) => Vec3::from_array(m),
        None => enemy_at - at,
    } * Vec3::new(1., 0., 1.);
    let dir = dir.normalize_or(facing);
    if let Some(damage) =
        rt.enemy
            .hit_by(dir.to_array(), high, &attack, stats, rt.difficulty, false)
    {
        rt.last_attacker = Attacker::Member(index);
        rt.hits_landed += 1;
        // FUN_1403dadf0: at the struck enemy; a 500xxx id at the attacker's
        // weapon (`weapon`: a party-class caster's slot-0 weapon).
        if let Some(&id) = rt.hit_sounds.get(&v.atkp)
            && id >= 0
        {
            let (id, at) = super::object_sound(id as u32, rt.enemy.position, weapon);
            sound_at.push((id, "party_hit", at));
        }
        log_event(
            log,
            serde_json::json!({"event":"party_hit","tick":tick,"member":name,
            "atkp":v.atkp,"step":row,"damage":damage,"enemy_hp":rt.enemy.hp}),
        );
        return Some((at, dir, rows[row].hit_effect));
    }
    None
}

/// The Shadow's last player-side attacker (obj+0xd40, FUN_140411300).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Attacker {
    Sora,
    Member(usize),
}

/// One sphere of an enemy attack this tick: its centre, the points it was
/// swept through since the last tick, and the attack's identity.
#[derive(Clone, Debug)]
pub struct ClawSample {
    pub instance: u64,
    /// The attacker's objentry id (0 for the room's own enemy): its
    /// container holds the attack's own guard spark (FUN_1403d10c0).
    pub object: u32,
    pub atkp: u16,
    pub aid: u8,
    pub group: i32,
    pub radius: f32,
    pub centre: Vec3,
    pub points: Vec<[f32; 3]>,
    /// The attack's ATKP step rows.
    pub rows: Vec<data::battle_tables::Attack>,
    /// The tour's synthetic claws name the one member they are for.
    pub only: Option<usize>,
    /// A script attack's direction rule (`YS::ATTACK_MAGIC`,
    /// FUN_1404373e0); `None` for a motion window, measured from the
    /// attacker's place (`Source::from`).
    pub strike: Option<combat::StrikeFrom>,
}

/// The Shadow's candidate key; a gallery enemy's is its actor id + 1, the
/// tours' fixed target's [`FIXED_KEY`].
pub const SHADOW_KEY: u64 = 0;
pub const FIXED_KEY: u64 = u64::MAX;

/// The enemy whose TARGET point is Sora's selection (within a unit).
fn key_at(enemies: &[GalleryTarget], at: Option<[f32; 3]>) -> Option<u64> {
    let at = Vec3::from_array(at?);
    enemies
        .iter()
        .find(|e| e.centre.distance(at) < 1.)
        .map(|e| e.key)
}

/// One attack volume of a member this tick, for the gallery enemies: the
/// same hit the Shadow takes, offered to the battle bridge.
#[derive(Clone)]
pub struct OutVolume {
    pub member: usize,
    pub key: u64,
    pub atkp: u16,
    pub sub: u8,
    /// Centre, radius, height and the previous centre of each sphere.
    pub spheres: Vec<(Vec3, f32, f32, Option<Vec3>)>,
    pub moving: Option<Vec3>,
    pub stats: combat::AttackerStats,
    pub origin: Vec3,
    /// A spell's volume sweeps as an ellipsoid from its previous centre.
    pub spell: bool,
    /// The member's effect container, for a spell's hit spark.
    pub pax: Option<Arc<data::object_effect::Pax>>,
    /// A running limit's container (FUN_1403d8a40), for its attacks whose
    /// ATKP flags bit 1 is set; `None` for Sora's own.
    pub container: Option<Arc<data::object_effect::Pax>>,
}

/// The keys of a limit scene's attack objects among the party's volumes.
pub const SCENE_VOLUME: u64 = 3 << 58;
/// The `member` of such a volume when the attack is Sora's.
pub const SCENE_MEMBER: usize = usize::MAX;

/// A gallery enemy a member may fight: its key, where it stands and its
/// TARGET point.
#[derive(Clone, Copy, Debug)]
pub struct GalleryTarget {
    pub key: u64,
    pub position: Vec3,
    pub centre: Vec3,
    pub radius: f32,
}

/// What one enemy offers a member this tick: its attack spheres and what
/// turns them into damage.
pub struct Source<'a> {
    pub samples: &'a [ClawSample],
    pub attacker: &'a combat::AttackerStats,
    pub difficulty: combat::Difficulty,
    /// The attacker's origin: a hit travels away from it.
    pub from: Vec3,
    /// The attacker's objentry (0: the room's Shadow), whose effect
    /// container holds the hit spark.
    pub object: u32,
    /// The attacker's candidate key (the member's last attacker).
    pub key: u64,
}

/// The attacker's reaction to a guarded claw (`FUN_140411060`): the ATKP's
/// ReflectMotion and hit-back.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Reflect {
    pub motion: u8,
    pub hit_back: i8,
}

/// The battle flag (`DAT_142a11404`, FUN_1403ab4a0): on while an enemy is
/// within 1200 of Sora or a member's attack is alive. It follows that
/// state after a delay: 45 ticks to switch on, 120 to switch off.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BattleMode {
    pub on: bool,
    pub timer: f32,
}

/// `DAT_1405b67f0` and `DAT_1405b5330`.
const BATTLE_ENTER: f32 = 45.;
const BATTLE_LEAVE: f32 = 120.;
/// `DAT_1405b557c`: how near an enemy must be to Sora.
const BATTLE_RANGE: f32 = 1200.;

impl Default for BattleMode {
    fn default() -> Self {
        BattleMode {
            on: false,
            timer: BATTLE_ENTER,
        }
    }
}

impl BattleMode {
    pub fn update(&mut self, wanted: bool) {
        if wanted != self.on {
            self.timer -= 1.;
            if self.timer <= 0. {
                self.on = wanted;
            }
        }
        if wanted == self.on {
            self.timer = if self.on { BATTLE_LEAVE } else { BATTLE_ENTER };
        }
    }
}

/// A key family for the KO marker effects (00effect element 14).
const KO_FX: u64 = FX_BASE | 1 << 39;

/// The key of a member's prize heal effect (00effect element 6).
pub fn heal_fx(index: usize) -> u64 {
    FX_BASE | 1 << 37 | index as u64
}
/// Effect keys of a party item's two effects.
const ITEM_FX: u64 = FX_BASE | 1 << 38;

impl MemberRt {
    /// The member as a target: the level row's defense plus the equipment's,
    /// and the equipment's resists (status totals, FUN_1403c1d90).
    pub fn target(&self) -> combat::TargetStats {
        combat::TargetStats {
            defense: self.kind.target.defense + i32::from(self.gear.defense),
            weakness: self.gear.resist.map(i32::from),
            ..self.kind.target
        }
    }

    /// FUN_1403d69b0: a battle voice, picked from the vtbl rows of the
    /// character, asked of the member's voice player at the row's priority.
    pub fn say(&mut self, n: i16) {
        let character = self.kind.character;
        if let Some(line) = self.voices.as_mut().and_then(|v| v.pick_line(character, n)) {
            self.voice_lines.push(line);
        }
    }

    /// FUN_1403b5b40 of the member's weapon object (obj+0xd60 slot 0),
    /// which hangs from its hand bone (FUN_1403d9fe0): the shown frame's
    /// hand placed by the member's origin and heading, the member's origin
    /// without a hand pose; with the weapon's own sound bank. None for a
    /// member with no weapon object.
    pub fn sound_weapon(&self) -> Option<super::SoundWeapon> {
        self.kind.weapon.as_ref()?;
        let bank = self.kind.weapon_bank;
        let at = Vec3::from_array(self.follower.position);
        let Some(hand) = self.shown().and_then(|(d, f)| d.hand.get(f).copied()) else {
            return Some(super::SoundWeapon {
                at: self.follower.position,
                bank,
            });
        };
        let turn = Quat::from_rotation_y(self.follower.yaw);
        let at = (at + turn * hand.transform_point3(Vec3::ZERO)).to_array();
        Some(super::SoundWeapon { at, bank })
    }

    /// The clip the controller shows and its frame (the member's state's
    /// before the controller has started one).
    pub fn shown(&self) -> Option<(&MotionData, usize)> {
        let ctl = &self.follower.ctl;
        match ctl.clip {
            Some(clip) => {
                let bare = self.kind.bare.get(&ctl.motion);
                let d = bare
                    .filter(|d| ctl.field && d.slot == clip.slot)
                    .or_else(|| self.kind.data(ctl.motion, ctl.field))?;
                Some((d, d.frame_of(ctl.frame().max(0.) as u32)))
            }
            None => {
                let d = self.kind.motions.get(&self.follower.motion())?;
                Some((d, d.frame_of(self.follower.tick)))
            }
        }
    }

    /// The element ids of the frame triggers 1 the controller's clock passed
    /// since the last scan: all those up to the frame after a new start, the
    /// ones past the last frame otherwise (and from the loop's return frame
    /// after a wrap).
    fn motion_elements(&mut self) -> Vec<u16> {
        let ctl = self.follower.ctl;
        let Some((data, _)) = self.shown() else {
            return Vec::new();
        };
        let now = ctl.frame();
        let passed = |at: f32| match self.fx_at {
            Some((serial, last)) if serial == ctl.serial => {
                if now >= last {
                    at > last && at <= now
                } else {
                    at > last || (at >= data.loop_start as f32 && at <= now)
                }
            }
            _ => at <= now,
        };
        let ids = data
            .events
            .frames
            .iter()
            .filter(|f| f.kind == 1 && passed(f.frame as i16 as f32))
            .filter_map(|f| f.params.first().copied())
            .collect();
        self.fx_at = Some((ctl.serial, now));
        ids
    }

    /// Frame trigger 14 of the motion playing: the voices whose tick the
    /// motion has reached since the last scan.
    fn motion_voices(&mut self) {
        let Some((data, frame)) = self.shown() else {
            return;
        };
        let (slot, tick) = (data.slot as u16, frame as u32);
        let from = match self.voice_at {
            (m, t) if m == slot && t <= tick => Some(t),
            _ => None,
        };
        let due: Vec<i16> = data
            .voices
            .iter()
            .filter(|&&(at, _)| from.is_none_or(|f| at > f) && at <= tick)
            .map(|&(_, n)| n)
            .collect();
        self.voice_at = (slot, tick);
        for n in due {
            self.say(n);
        }
    }

    pub fn down(&self) -> bool {
        self.follower.down.is_some()
    }

    /// FUN_1403c33d0 (FRIEND vt+0xb0) at HP 0: the dead bit and the revive
    /// timer `obj+0xdc0` = PRTY word 6 times the member's Hyper Healing factor
    /// (abilities +0x60: 1, or SSTM +0x154 per Hyper Healing).
    pub fn knock_out(&mut self) {
        self.follower
            .ko(self.kind.ko_time * self.abilities.hyper_healing);
    }

    /// The model's HIT spheres at the member's pose: centre, radius and
    /// whether a hit on it flinches high.
    fn bodies(&self) -> Vec<(Vec3, f32, bool)> {
        let kind = &self.kind;
        let Some((data, frame)) = self
            .shown()
            .or_else(|| kind.motions.get(&0).map(|d| (d, 0)))
        else {
            return Vec::new();
        };
        let Some(centres) = data.hit.get(frame) else {
            return Vec::new();
        };
        let at = Vec3::from_array(self.follower.position);
        let turn = Quat::from_rotation_y(self.follower.yaw);
        centres
            .iter()
            .zip(&kind.hit_shapes)
            .map(|(c, &(r, high))| (at + turn * *c, r, high))
            .collect()
    }

    /// The live guard spheres of the member's weapon (an ATKP Type 2 or 3
    /// window): Goofy's shield (ATKP 139) in the idle, walk and run motions.
    fn guards(
        &self,
        row: &dyn Fn(u16) -> Option<data::battle_tables::Attack>,
    ) -> Vec<(Vec3, f32, u16)> {
        let kind = &self.kind;
        let Some((data, f)) = self.shown() else {
            return Vec::new();
        };
        if data.blade.is_empty() {
            return Vec::new();
        }
        let at = Vec3::from_array(self.follower.position);
        let turn = Quat::from_rotation_y(self.follower.yaw);
        let mut out = Vec::new();
        for &(start, end, atkp, group) in &data.hits {
            if (f as u32) < start || (f as u32) > end {
                continue;
            }
            if !row(atkp).is_some_and(|r| matches!(r.kind, 2 | 3)) {
                continue;
            }
            for &(offset, radius) in kind.spheres.get(&group).into_iter().flatten() {
                out.push((
                    at + turn * data.blade[f].transform_point3(offset),
                    radius,
                    atkp,
                ));
            }
        }
        out
    }
}

impl MemberRt {
    /// The ATKP ids of the weapon windows of the motion playing.
    pub fn window_atkps(&self) -> Vec<u16> {
        self.shown()
            .map(|(d, _)| d.hits.iter().chain(&d.body_hits).map(|h| h.2).collect())
            .unwrap_or_default()
    }
}

/// What a hit did to a member, for the log.
struct Taken {
    damage: i32,
    counted: bool,
    reaction: Option<u16>,
    ko: bool,
    /// Voices the hit calls for: 9 when HP first falls to a quarter
    /// (FUN_1403c34d0), 2 at the KO (FUN_1403d5dc0).
    voices: Vec<i16>,
}

/// The enemy side of a hit on a member, from the attack's own tables.
struct Blow<'a> {
    rows: &'a [data::battle_tables::Attack],
    aid: u8,
    group: i32,
    atkp: u16,
    /// The sphere struck: centre, radius and its flinch height.
    body: (Vec3, f32, bool),
    /// The attack sphere's centre.
    claw: Vec3,
    /// The attacker's origin (the hit travels away from it).
    from: Vec3,
    /// A script attack's own direction rule; `None` for the attacker's
    /// motion window (ClawSample::strike).
    strike: Option<combat::StrikeFrom>,
}

impl Blow<'_> {
    /// FUN_1403ce740 on the member at `at` facing `yaw`: the claw's rule,
    /// or a motion window's (`YS::ATTACK_OBJ` from the attacker's place).
    /// [I] An enemy row of team 1 (Sora's side) would measure from Sora;
    /// such a row cannot reach a member, so it is not looked for.
    fn direction(&self, row: &data::battle_tables::Attack, at: [f32; 3], yaw: f32) -> Vec3 {
        let from = self.strike.unwrap_or(combat::StrikeFrom::Object {
            source: Some(self.from.to_array()),
            owner: self.from.to_array(),
        });
        Vec3::from_array(combat::strike_direction(
            from,
            row.reaction,
            at,
            [yaw.sin(), 0., yaw.cos()],
        ))
    }
}

/// `FUN_1401b0290` → `FUN_1403d60c0` for a member: the record, the HP
/// change (`FUN_1403d3ba0`), the KO (`FUN_1403c33d0`) and the reaction
/// (`FUN_1403d2fe0`).
fn take_hit<W: player::World>(
    src: &Source,
    m: &mut MemberRt,
    blow: &Blow,
    world: &W,
) -> (Taken, usize) {
    let rows = blow.rows;
    let cure = matches!(rows[0].kind, 5 | 6);
    let (counted, row) = m.record.hit(blow.aid, blow.group, cure, |count| {
        let r = data::battle_tables::step_index(rows, count);
        (r, rows[r].interval)
    });
    if counted {
        m.attacker = Some(src.key);
    }
    if !counted {
        return (
            Taken {
                damage: 0,
                counted,
                reaction: None,
                ko: false,
                voices: Vec::new(),
            },
            row,
        );
    }
    let attack = params_of(&rows[row]);
    let state = combat::TargetState {
        hp: m.hp,
        player_type: true,
        // FUN_1403c12f0 reads the target's own status: the member's Defender
        // (+0x204) and Damage Control (+0x248), as Sora's.
        defender: m.abilities.defender as i32,
        damage_control: m.abilities.damage_control,
        damage_control_ratio: 50,
        difficulty: src.difficulty,
        antiform: false,
    };
    let damage = combat::damage_with(src.attacker, &attack, &m.target(), &state);
    let before = m.hp;
    // FUN_1403d5e50, before the HP change: MP Rage. Damage taken outside MP
    // Charge gives MP by its share of the maximum HP times the member's own
    // value (status +0x22c), through FUN_1403d3cf0.
    if damage > 0 && !m.mp.charging() && m.abilities.mp_rage > 0. {
        let gain = (damage as f32 / m.max_hp.max(1) as f32 * m.abilities.mp_rage) as i32;
        if gain > 0 {
            m.mp.add(gain);
        }
    }
    // FUN_1401b0260 → FUN_1403d6670: the member's own Second Chance and Once
    // More, read before this hit's reaction.
    let veto = combat::kill_veto(
        m.abilities.has(127),
        m.abilities.has(128),
        m.hp,
        0,
        party_hit::motion::is_damage(m.follower.motion()),
    );
    m.hp = combat::apply_damage(m.hp, 0, m.max_hp, damage, veto);
    // FUN_1403d2eb0: HP 0 runs vt+0xb0 (FUN_1403c33d0): the dead bit and
    // the revive timer, PRTY word 6.
    let ko = before > 0 && m.hp == 0;
    if ko {
        m.knock_out();
    }
    // FUN_1403c1d30: HP at or under a quarter of the maximum.
    let quarter = |hp: i32| hp <= m.max_hp / 4;
    let mut voices = Vec::new();
    if !quarter(before) && quarter(m.hp) {
        voices.push(9);
    }
    if ko {
        voices.push(2);
    }
    m.event = gauge_event(m.hp == 0, attack.reaction, damage);
    let away = blow.direction(&rows[row], m.follower.position, m.follower.yaw);
    let hit = player::Hit {
        reaction: attack.reaction,
        original: attack.reaction,
        direction: [away.x, away.z],
        high: blow.body.2,
        knockback: attack.knockback,
    };
    let kind = m.kind.clone();
    let reaction = m.follower.react(&hit, &kind.sstm, world, &|mo| {
        kind.motions.contains_key(&mo)
    });
    (
        Taken {
            damage,
            counted,
            reaction,
            ko,
            voices,
        },
        row,
    )
}

/// One enemy's attack spheres against one member: Goofy's shield first
/// (the attack-versus-attack clash runs before the body pass), then the HIT
/// spheres. One hit per member per tick. `guard_row` finds the ATKP row of
/// the member's own guard windows. Returns the attacker's reflect when a
/// claw was guarded.
#[allow(clippy::too_many_arguments)]
pub fn receive<W: player::World>(
    src: &Source,
    guard_row: &dyn Fn(u16) -> Option<data::battle_tables::Attack>,
    m: &mut MemberRt,
    index: usize,
    world: &W,
    tick: u64,
    effect_queue: &mut Vec<EffectRequest>,
    log: &mut Option<File>,
) -> Option<Reflect> {
    if m.stored {
        return None;
    }
    let bodies = m.bodies();
    let guards = m.guards(guard_row);
    let mut retired: Vec<u64> = Vec::new();
    // FUN_1403d1f40: a guard with a ReflectRange R only clashes with an
    // attacker within R degrees of the owner's facing (ReflectAngle turns the
    // facing by twice its value). ATKP 139 has R = 45. The claws' own cone
    // (0 for the Shadow's) needs the attacker's facing and is taken as met.
    let owner = Vec3::from_array(m.follower.position);
    let toward = ((owner - src.from) * Vec3::new(1., 0., 1.)).normalize_or_zero();
    let facing = Vec3::new(m.follower.yaw.sin(), 0., m.follower.yaw.cos());
    let cone = |row: &data::battle_tables::Attack| {
        row.reflect_range == 0
            || toward
                .dot(Quat::from_rotation_y((row.reflect_angle as f32 * 2.).to_radians()) * facing)
                < -(row.reflect_range as f32).to_radians().cos()
    };
    for claw in src.samples {
        if m.record.has(claw.aid) || claw.rows.is_empty() || claw.only.is_some_and(|i| i != index) {
            continue;
        }
        let rows = &claw.rows;
        // FUN_1403d08e0: the clash table pairs 0-0, 0-2, 0-3 and 1-3 against
        // a guard of the other team; ATKP 139 and the claws have no cone.
        let clashed = guards.iter().find(|(g, gr, gatkp)| {
            guard_row(*gatkp).is_some_and(|g_row| {
                let pair = (g_row.kind.min(rows[0].kind), g_row.kind.max(rows[0].kind));
                matches!(pair, (0, 0) | (0, 2) | (0, 3) | (1, 3)) && cone(&g_row)
            }) && claw
                .points
                .iter()
                .any(|c| combat::spheres_overlap(*c, claw.radius, g.to_array(), *gr))
        });
        if let Some(&(g, gr, gatkp)) = clashed {
            // clash(guard, claw): the claw joins the member's record, so it
            // can no longer hurt it; clash(claw, guard): the attacker's
            // FUN_140411060 plays its ReflectMotion and starts mode_revenge.
            m.record.mark(claw.aid);
            retired.push(claw.instance);
            let guarding = guard_row(gatkp)?;
            let contact = g + (claw.centre - g).normalize_or_zero() * gr;
            // FUN_1403d61d0: a refact field of 2 passes with effect 13. On
            // the ground with a refact field the member takes the recoil and
            // effect 12 (11 is the player character's); otherwise effect 13
            // and the bounce.
            let (s, t) = (guarding.refact_self, rows[0].refact_other);
            let kind = m.kind.clone();
            let sstm = kind.sstm;
            let has = |mo: u16| kind.motions.contains_key(&mo);
            let recoil = s != 2 && t != 2 && (s != 0 || t != 0) && !m.follower.airborne(world);
            // FUN_1403d10c0, both ways: the attacker's own spark when its
            // container has one, and the member's guard row in its own
            // container; else (or with RefactSelf 2 on both) the system
            // element.
            effect_queue.push(EffectRequest::ClashSpark {
                object: claw.object,
                effect: rows[0].hit_effect,
                own: rows[0].refact_self == 2,
                guard: Some((guarding.hit_effect, guarding.refact_self == 2)),
                member: kind
                    .pax
                    .clone()
                    .map(|pax| (pax, super::MEMBER_VICTIM_OWNER.wrapping_add(index as u8))),
                element: if recoil { 12 } else { 13 },
                at: contact,
            });
            if recoil {
                m.follower.guard_recoil([-toward.x, -toward.z], &sstm, &has);
            } else if s != 2 && t != 2 {
                m.follower.bounce(&sstm, world, &has);
            }
            log_event(
                log,
                serde_json::json!({"event":"party_guard","tick":tick,"member":m.kind.name,
                "atkp":claw.atkp,"guard_atkp":gatkp,"reaction":m.follower.reaction.map(|r| r.motion)}),
            );
            return (rows[0].refact_self != 2 && rows[0].reflect_motion != 0).then_some(Reflect {
                motion: rows[0].reflect_motion,
                hit_back: rows[0].reflect_hit_back,
            });
        }
    }
    if m.down() {
        // FUN_1403d60c0: a dead member only takes the cure types.
        return None;
    }
    for claw in src.samples.iter().filter(|c| c.only == Some(index)) {
        if !m.record.has(claw.aid) && !retired.contains(&claw.instance) && bodies.is_empty() {
            log_event(
                log,
                serde_json::json!({"event":"party_probe_unplaced","tick":tick,"member":m.kind.name,
                "guards":guards.len(),"bodies":bodies.len(),"motion":m.follower.motion()}),
            );
        }
    }
    for claw in src.samples {
        if retired.contains(&claw.instance)
            || m.record.has(claw.aid)
            || claw.rows.is_empty()
            || claw.only.is_some_and(|i| i != index)
        {
            continue;
        }
        let Some(&body) = bodies.iter().find(|(b, r, _)| {
            claw.points
                .iter()
                .any(|c| combat::spheres_overlap(*c, claw.radius, b.to_array(), *r))
        }) else {
            continue;
        };
        let blow = Blow {
            rows: &claw.rows,
            aid: claw.aid,
            group: claw.group,
            atkp: claw.atkp,
            body,
            claw: claw.centre,
            from: src.from,
            strike: claw.strike,
        };
        let was_casting = m.cast.is_some();
        let (taken, row) = take_hit(src, m, &blow, world);
        if !taken.counted {
            return None;
        }
        for n in &taken.voices {
            m.say(*n);
        }
        let rows = &claw.rows;
        if rows[row].hit_sound >= 0 {
            // The hit sound plays at the struck target (FUN_1403dadf0).
            m.sounds_out
                .push((rows[row].hit_sound as u32, "party_hit_taken"));
        }
        // The attacker's spark on the member's hit shape (FUN_1403d1b40; a
        // sphere, so height = radius).
        if rows[row].hit_effect != 0 {
            let v = blow.claw - body.0;
            let y = v.y.clamp(-body.1, body.1);
            let across = Vec3::new(v.x, 0., v.z).normalize_or_zero()
                * body.1
                * (1. - (y / body.1).powi(2)).max(0.).sqrt();
            effect_queue.push(EffectRequest::EnemyHit {
                object: src.object,
                effect: rows[row].hit_effect,
                random: rows[row].hit_effect_random,
                contact: body.0 + across + Vec3::Y * y,
                // The damage record's direction (FUN_1403ce740).
                direction: blow.direction(&rows[row], m.follower.position, m.follower.yaw),
                victim: HitVictim::Member(index),
                context: 1,
            });
        }
        log_event(
            log,
            serde_json::json!({"event":"party_hit_taken","tick":tick,"member":m.kind.name,
            "index":index,"atkp":blow.atkp,"step":row,"damage":taken.damage,"hp":m.hp,
            "mp":m.mp.cur,"reaction":taken.reaction,"ko":taken.ko,"high":body.2,"interrupted_cast":was_casting}),
        );
        if taken.ko {
            log_event(
                log,
                serde_json::json!({"event":"party_ko","tick":tick,"member":m.kind.name,
                "timer":m.follower.down}),
            );
        }
        return None;
    }
    None
}

/// The prize rates of Sora and the members on the field (FUN_1403aba40,
/// FUN_1403dc170): each member's Jackpot, Lucky Lucky and Drive Converter
/// count with Sora's. [I] A member stored by a Drive form is taken as
/// withdrawn (`+0x120 & 0x10080000`, FUN_1403ba720).
pub fn prize_rates(
    sora: &player::abilities::Abilities,
    party: &[MemberRt],
) -> player::enemy_prizes::PartyRates {
    player::enemy_prizes::PartyRates::of(
        std::iter::once(sora).chain(party.iter().filter(|m| !m.stored).map(|m| &m.abilities)),
    )
}

/// A heal on a member (`FUN_1403d2eb0` with a positive amount): a dead
/// member is revived first (`FUN_1403c3c30`) and keeps SSTM+0x54 of the
/// amount, then HP is clamped to the maximum. Returns whether it revived.
pub fn heal_member(m: &mut MemberRt, amount: i32) -> bool {
    if amount <= 0 {
        return false;
    }
    let mut amount = amount;
    let was_down = m.down();
    if was_down {
        // FUN_1403c3c30: all of it with the member's Hyper Healing bit
        // (status +0x1e0 bit 3), else SSTM+0x54 of it.
        let hyper = m.abilities.has(player::abilities::bit::HYPER_HEALING);
        amount = m.kind.rates.revive_heal(amount, hyper);
        m.follower.revive(&m.kind.sstm);
    }
    m.hp = (m.hp + amount).min(m.max_hp);
    // FUN_1403d2eb0: a heal posts the gauge's refresh event.
    m.event = 4;
    was_down
}

/// The party-hit tour's synthetic enemy attack: one claw sphere of ATKP
/// `atkp` put on the member's first HIT sphere (or, with `shield`, on its
/// first guard sphere), taken by the next tick like the Shadow's own.
pub fn probe_claw(game: &mut Game, member: usize, atkp: u16, shield: bool) -> bool {
    let Game { party, enemy, .. } = game;
    let (Some(m), Some(rt)) = (party.get(member), enemy.as_mut()) else {
        return false;
    };
    if !ensure_attack_rows(rt, atkp, 0) {
        return false;
    }
    for id in m.window_atkps() {
        ensure_attack_rows(rt, id, 0);
    }
    let row = |id: u16| rt.steps.get(&(id, 0)).map(|v| v[0]);
    let spheres: Vec<Vec3> = if shield {
        m.guards(&row).iter().map(|g| g.0).collect()
    } else {
        m.bodies().iter().map(|b| b.0).collect()
    };
    let Some(&centre) = spheres.first() else {
        return false;
    };
    let rows = rt.steps[&(atkp, 0)].clone();
    let aid = rt.ids.allocate();
    let group = combat::allocate_group(&mut rt.next_group);
    let instance = (1u64 << 62) | aid as u64;
    rt.claws_now.push(ClawSample {
        instance,
        object: 0,
        atkp,
        aid,
        group,
        radius: 20.,
        centre,
        points: vec![centre.to_array()],
        rows,
        only: Some(member),
        strike: None,
    });
    true
}

/// A room's objects are made anew: Sora and each member stand in their field
/// stance with their weapons hidden (the constructors FUN_1403d5840,
/// FUN_1403ef750).
pub fn room_loaded(game: &mut Game) {
    for m in &mut game.party {
        m.follower.room_loaded();
        m.weapon_draw = Default::default();
    }
    game.sora.player.room_loaded();
}

/// The members stand in the order of `world`'s table (FUN_1403e3680: party
/// slot k's type). The slots are the follow offsets, the gauges and the
/// meshes' numbers (`renumber`). [I] It takes effect when the camp closes or
/// an area loads; a member a Drive form holds waits for the next area.
pub fn follow_party_table(game: &mut Game, world: u8) {
    let row = game_save::world_party(&game.save.party_table, world);
    // The members the row does not hold stay out of the field (the 100 Acre
    // Wood's row is Sora alone); one the row holds again comes back. Only a
    // row the save holds (or the 100 Acre Wood's, which nothing fills) says
    // so: the room starts its party from the first area's members without
    // writing that world's row, and the room's own row stands in for an
    // unset one.
    let known = world == game_save::WORLD_100_ACRE_WOOD
        || game
            .save
            .party_table
            .get(world as usize)
            .is_some_and(|r| *r != [0; 4]);
    let state: Vec<(u8, bool, bool)> = game
        .party
        .iter()
        .map(|m| (m.kind.character, m.away, m.stored))
        .collect();
    let mut moved = Vec::new();
    for (i, away) in row_moves(known, row, &state) {
        let m = &mut game.party[i];
        m.away = away;
        m.stored = away;
        moved.push((m.kind.character, away));
    }
    if !moved.is_empty() {
        let tick = game.tick;
        game.event(
            serde_json::json!({"event":"party_away","tick":tick,"world":world,
            "row":row,"moved":moved}),
        );
    }
    if game.party.iter().any(|m| m.stored) {
        return;
    }
    let characters: Vec<u8> = game.party.iter().map(|m| m.kind.character).collect();
    let order = game_save::party_order(&row, &characters);
    if order.iter().enumerate().all(|(i, &o)| i == o) {
        return;
    }
    let mut members: Vec<Option<MemberRt>> = std::mem::take(&mut game.party)
        .into_iter()
        .map(Some)
        .collect();
    game.party = order.iter().filter_map(|&i| members[i].take()).collect();
    for (i, m) in game.party.iter_mut().enumerate() {
        m.follower.slot = i as u8;
    }
    game.save.party_order = order;
    game.save.party_moved = true;
    let tick = game.tick;
    let party: Vec<u8> = game.party.iter().map(|m| m.kind.character).collect();
    game.event(serde_json::json!({"event":"party_order","tick":tick,"world":world,"party":party}));
}

/// `follow_party_table`'s moves for members (character, away, stored): with
/// a `known` row, one it does not hold (the reserve slot counts) leaves the
/// field unless already stored, and one away that it holds comes back.
/// Returns (member index, away).
pub fn row_moves(known: bool, row: [u8; 4], members: &[(u8, bool, bool)]) -> Vec<(usize, bool)> {
    if !known {
        return Vec::new();
    }
    members
        .iter()
        .enumerate()
        .filter_map(|(i, &(character, away, stored))| {
            let t = game_save::character_type(character);
            let in_row = row[1..].iter().any(|&b| game_save::party_type(b) == t);
            if !in_row && !away && !stored {
                Some((i, true))
            } else if in_row && away {
                Some((i, false))
            } else {
                None
            }
        })
        .collect()
}

/// The meshes, gauges and camp models follow `follow_party_table`.
pub fn renumber(
    mut game: ResMut<Game>,
    mut roots: Query<&mut PartyRoot>,
    mut parts: Query<&mut PartyPart>,
    mut hud: Option<ResMut<Hud>>,
    mut model: Option<ResMut<MenuModel>>,
) {
    if !std::mem::take(&mut game.save.party_moved) {
        return;
    }
    let order = std::mem::take(&mut game.save.party_order);
    let new_of = |old: usize| order.iter().position(|&o| o == old).unwrap_or(old);
    for mut r in &mut roots {
        r.0 = new_of(r.0);
    }
    for mut p in &mut parts {
        p.member = new_of(p.member);
    }
    if let Some(h) = hud.as_mut()
        && order.len() == 2
    {
        // A gauge's slot is fixed when it is made: they are made again.
        h.friends = [None, None];
        h.friend_faces.swap(0, 1);
    }
    if let Some(m) = model.as_mut()
        && m.friends.len() >= 2
        && order.len() == 2
    {
        m.friends.swap(0, 1);
    }
}

/// Puts a member at a point facing a heading (the tour stages its cases).
pub fn place_member(game: &mut Game, member: usize, at: Vec3, yaw: f32) {
    if let Some(m) = game.party.get_mut(member) {
        m.follower.position = at.to_array();
        m.follower.yaw = yaw;
    }
}

/// Sets a member's HP (the tour puts one at the edge of a KO).
pub fn set_hp(game: &mut Game, member: usize, hp: i32) {
    if let Some(m) = game.party.get_mut(member) {
        m.hp = hp.clamp(0, m.max_hp);
    }
}

/// A member's push body (FUN_14040ad70's side of it): its kind-1 shapes
/// around it and its objentry weight. None for a member off the field or
/// without shapes (FUN_1403ba970's push-shape count).
pub fn push_body(m: &MemberRt) -> Option<player::body_push::Body> {
    if m.stored || m.kind.obj_shapes.is_empty() {
        return None;
    }
    Some(player::body_push::Body {
        shapes: super::actor_push::shapes(&m.kind.obj_shapes, m.follower.position, m.follower.yaw),
        weight: m.kind.weight,
        fixed: false,
    })
}

/// FUN_1403b9090 -> FUN_14040ad70 for each member's move: the member and
/// Sora, and the member and each later member, part by weight. [I] Once a
/// tick after the members moved, the pushed positions skipping the wall
/// sweep, as T260's Sora push does.
pub fn push_party(game: &mut Game, tick: u64) {
    for i in 0..game.party.len() {
        let Some(mut mine) = push_body(&game.party[i]) else {
            continue;
        };
        let mut pushes = Vec::new();
        if !game.sora.player.dead() {
            let mut sora = super::actor_push::sora(
                &game.sora_obj_shapes,
                game.sora_weight,
                &game.sora.player,
                &game.clips,
            );
            let (moved, back) = player::body_push::resolve(&mut mine, &mut sora, [0.; 3]);
            if moved != [0.; 3] || back != [0.; 3] {
                let p = &mut game.sora.player.position;
                p[0] += moved[0];
                p[2] += moved[2];
                pushes.push(("Sora".to_owned(), moved, back));
            }
            let m = &mut game.party[i].follower.position;
            m[0] -= back[0];
            m[2] -= back[2];
        }
        for j in i + 1..game.party.len() {
            let Some(mine) = push_body(&game.party[i]) else {
                break;
            };
            let mut mine = mine;
            let Some(mut theirs) = push_body(&game.party[j]) else {
                continue;
            };
            let (moved, back) = player::body_push::resolve(&mut mine, &mut theirs, [0.; 3]);
            if moved == [0.; 3] && back == [0.; 3] {
                continue;
            }
            let p = &mut game.party[j].follower.position;
            p[0] += moved[0];
            p[2] += moved[2];
            let m = &mut game.party[i].follower.position;
            m[0] -= back[0];
            m[2] -= back[2];
            pushes.push((game.party[j].kind.name.to_owned(), moved, back));
        }
        let name = game.party[i].kind.name;
        for (other, moved, back) in pushes {
            game.event(
                serde_json::json!({"event":"body_push","tick":tick,"member":name,
                "other":other,"moved":moved,"back":back}),
            );
        }
    }
}

fn log_event(log: &mut Option<File>, record: serde_json::Value) {
    if let Some(file) = log.as_mut() {
        let _ = serde_json::to_writer(&mut *file, &record);
        let _ = std::io::Write::write_all(file, b"\n");
    }
}

/// One tick of every member: behaviour, the spell acts, then the hits their
/// weapons and spells land.
pub fn tick(game: &mut Game, tick: u64) {
    let Game {
        sora: Fighter { player, vitals, .. },
        params,
        world,
        party,
        enemy,
        log,
        sound_at,
        effect_queue,
        fx_calls,
        fx_live,
        magic_tour,
        magic_shift,
        party_spells,
        party_battle,
        party_hit_tour,
        party_anim_tour,
        drive,
        enemy_guards,
        party_volumes,
        gallery_targets,
        party_fixed_target,
        party_items,
        party_struck,
        items,
        party_push,
        selected_target,
        target_locked,
        ..
    } = game;
    let struck_last = std::mem::take(party_struck);
    party_volumes.clear();
    let fixed: Vec<GalleryTarget> = party_fixed_target.iter().copied().collect();
    // The battle flag follows an enemy near Sora or a live member attack
    // (FUN_1403ab4a0) after its delay; the KO timer reads it.
    let wanted = enemy.as_ref().is_some_and(|rt| {
        rt.enabled
            && rt.enemy.targetable()
            && Vec3::from_array(rt.enemy.position).distance(Vec3::from_array(player.position))
                < BATTLE_RANGE
    }) || party
        .iter()
        .any(|m| !m.stored && m.follower.attack.is_some())
        // The battle actors (FUN_1403ab6f0 walks every enemy-class object),
        // horizontally within the range.
        || gallery_targets.iter().any(|t| {
            let d = t.position - Vec3::from_array(player.position);
            d.x.hypot(d.z) < BATTLE_RANGE
        });
    party_battle.update(wanted);
    let battle = party_battle.on;
    let system_pax = drive.as_ref().and_then(|d| d.src.system_pax.clone());
    let body = player::Body {
        radius: params.radius,
        height: params.height,
        step: params.step_height,
    };
    let shadow_target = enemy
        .as_ref()
        .filter(|rt| rt.enabled && rt.enemy.targetable())
        .map(|rt| Target {
            position: rt.enemy.position,
            radius: 40.,
        });
    let shadow_centre = enemy
        .as_ref()
        .filter(|rt| rt.enabled && rt.enemy.targetable())
        .map(|rt| enemy_centre(rt).to_array());
    // The enemies the members may fight, and Sora's selection among them:
    // his current target (DAT_140ad6a78) and, while locked, his lock-on
    // (DAT_140ad6ac8).
    let enemies: Vec<GalleryTarget> = shadow_target
        .zip(shadow_centre)
        .map(|(t, c)| GalleryTarget {
            key: SHADOW_KEY,
            position: Vec3::from_array(t.position),
            centre: Vec3::from_array(c),
            radius: t.radius,
        })
        .into_iter()
        .chain(gallery_targets.iter().copied())
        .chain(fixed.iter().copied())
        .collect();
    let candidates: Vec<player::party_style::Candidate> = enemies
        .iter()
        .map(|e| player::party_style::Candidate {
            key: e.key,
            position: e.position.to_array(),
            radius: e.radius,
        })
        .collect();
    let sora_target = key_at(&enemies, *selected_target);
    let lock = sora_target.filter(|_| *target_locked);
    let hp: [Option<(i32, i32)>; 3] = {
        let sora = enemy.as_ref().map(|_| (vitals.hp, vitals.target.max_hp));
        let mut hp = [sora, None, None];
        for (i, m) in party.iter().enumerate().take(2) {
            hp[i + 1] = Some((m.hp, m.max_hp));
        }
        hp
    };
    // The MP of Sora, Donald and Goofy, and Sora's item slots.
    let mp_all: [Option<(i32, i32)>; 3] = {
        let mut mp = [Some((player.mp.cur, player.mp.max)), None, None];
        for (i, m) in party.iter().enumerate().take(2) {
            mp[i + 1] = Some((m.mp.cur, m.mp.max));
        }
        mp
    };
    // The tour orders its casts; the AI casts on its own elsewhere.
    let spells = (*party_spells || std::env::var_os("KH2RW_PARTY_COMBAT").is_some())
        && (!*magic_tour
            || *party_hit_tour
            || *party_anim_tour
            || super::magic_tour::free_party(tick, *magic_shift));
    // Heals the acts land this tick: party slot, ATKP id, healer index.
    let mut heals: Vec<(usize, u16, usize)> = Vec::new();
    // Each party slot's character, the partner a -3 voice sound names.
    let slot_chars = super::voice_partner::slot_characters(party);
    for (index, m) in party.iter_mut().enumerate() {
        if m.stored {
            continue;
        }
        // FUN_1403d68b0: the MP Charge runs only while the member is up, at
        // 1 + its own MP Haste terms (status +0x20c, FUN_1403c0de0), as Sora's.
        if !m.down() {
            m.mp.tick(1., m.abilities.mp_haste);
        }
        // FUN_1403cf4b0: the member's hit record advances once a tick, its
        // group lock held while a damage motion plays.
        m.record
            .tick(1., party_hit::motion::is_damage(m.follower.motion()));
        let kind = m.kind.clone();
        // The battle style's target (FUN_1401b8910).
        let field = player::party_style::Field {
            me: m.follower.position,
            sora: player.position,
            attacker: m.attacker,
            lock,
            sora_target,
            enemies: &candidates,
            acted: m.follower.acted(),
        };
        let was = (m.targeting.target, m.targeting.far);
        let key = m.targeting.update(m.save.style, battle, &field);
        if (m.targeting.target, m.targeting.far) != was {
            log_event(
                log,
                serde_json::json!({"event":"party_target","tick":tick,"member":kind.name,
                "style":m.save.style,"target":m.targeting.target,"far":m.targeting.far}),
            );
        }
        let chosen = key.and_then(|k| enemies.iter().find(|e| e.key == k));
        let target = chosen.map(|e| Target {
            position: e.position.to_array(),
            radius: e.radius,
        });
        let centre = chosen.map(|e| e.centre.to_array());
        // The Bash: the engine runs the `blade` act of Goofy's own script, and
        // the member follows what it says.
        // An act of the member's own script (Goofy's Bash, a guest's
        // special): the engine runs it and the member follows what it says.
        let acting = m
            .follower
            .attack
            .and_then(|a| a.spell)
            .and_then(|s| s.act());
        let bashing = acting.is_some();
        if !bashing {
            m.blade = None;
            m.shield = None;
            m.bash_keys.clear();
        }
        let mut scripted = None;
        let mut bash_attacks = Vec::new();
        let mut finished = false;
        if bashing {
            if m.blade.is_none()
                && let Some(payload) = kind.script.as_ref()
            {
                m.started = tick;
                m.blade = party_blade::Blade::start(
                    payload,
                    kind.blade_clips.clone(),
                    &*world,
                    party_blade::Start {
                        position: m.follower.position,
                        yaw: m.follower.yaw,
                        stats: m.target(),
                        sstm: kind.sstm,
                        target: centre,
                        records: kind.records,
                    },
                    acting.unwrap_or("blade"),
                )
                .map_err(|e| {
                    eprintln!(
                        "{}: the act {} could not start: {e}",
                        kind.name,
                        acting.unwrap_or("blade")
                    )
                })
                .ok();
            }
            // Volumes that struck last tick run their hit callbacks.
            if let Some(b) = m.blade.as_mut() {
                for (member, key) in &struck_last {
                    if *member == index
                        && let Some(&(_, slot)) = m.bash_keys.iter().find(|(k, _)| k == key)
                    {
                        b.struck(&*world, slot, centre);
                    }
                }
            }
            if let (Some(b), Some(a)) = (m.blade.as_mut(), m.follower.attack) {
                let hand = kind
                    .motions
                    .get(&a.motion)
                    .and_then(|d| d.hand.get(a.tick as usize).copied())
                    .unwrap_or(Mat4::IDENTITY);
                let f = b.tick(&*world, player.position, centre, hand);
                if f.spent_mp {
                    m.mp.change(-10, CHARGE);
                }
                for id in &f.effects {
                    fx_calls.push(spell_fx::Call {
                        pax: kind.pax.clone(),
                        fx: player::magic::Fx::Start {
                            key: FX_BASE
                                | (index as u64) << 40
                                | 1 << 36
                                | (tick << 4)
                                | *id as u64 & 15,
                            id: *id,
                            bound: Some(player::magic::Anchor::Party(index + 1)),
                            at: None,
                        },
                    });
                }
                if !f.unsupported.is_empty() {
                    log_event(
                        log,
                        serde_json::json!({"event":"party_act_unsupported","tick":tick,
                        "member":kind.name,"act":acting,"traps":f.unsupported}),
                    );
                }
                if tick.is_multiple_of(30) || f.done || tick == m.started + 1 {
                    log_event(
                        log,
                        serde_json::json!({"event":"party_bash","tick":tick,"member":kind.name,"act":acting,
                        "motion":f.motion,"motion_tick":f.tick,"position":f.position,
                        "shield":f.shield.map(|s| s.position),"attacks":f.attacks.len(),
                        "done":f.done}),
                    );
                }
                m.shield = f.shield;
                scripted = Some(party_members::Scripted {
                    motion: f.motion,
                    tick: f.tick,
                    serial: f.serial,
                    blend: f.blend,
                    queue: [f.queue.first().copied(), f.queue.get(1).copied()],
                    position: f.position,
                    yaw: f.yaw,
                    done: f.done,
                });
                bash_attacks = f.attacks;
                finished = f.done;
            }
            // A finished act's runner is dropped: the next act (often begun
            // the following tick) starts a fresh one.
            if finished {
                m.blade = None;
            }
        }
        let length = |id: u16| kind.motions.get(&id).map(|d| d.end() + 1);
        let root = |id: u16, t: u32| {
            kind.motions
                .get(&id)
                .and_then(|d| d.root.get(t as usize))
                .map_or([0.; 3], |r| r.to_array())
        };
        let range = |id: u16| kind.motions.get(&id).and_then(|d| d.range16);
        let actionable = |id: u16| kind.motions.get(&id).and_then(|d| d.actionable);
        // The members' floor test also finds the objects' meshes.
        let member_world = super::member_floor::MemberWorld(&*world);
        let scene = party_members::Scene {
            leader: player.position,
            leader_yaw: player.yaw,
            target,
            world: &member_world,
            body,
            length: &length,
            root: &root,
            centre,
            leader_y: player.position[1],
            range: &range,
            busy: m.cast.is_some() || m.forced.is_some(),
            mp: Some((m.mp.cur, m.mp.max, m.mp.charging())),
            spells,
            hp,
            mp_all,
            save: &m.save,
            actionable: &actionable,
            sstm: kind.sstm,
            rates: kind.rates,
            battle,
            scripted,
            can_bash: kind.script.is_some(),
            clips: Some(&KindClips(&kind, m.weapon_draw.shown)),
        };
        // FUN_1403b89a0 -> FUN_14040a0a0: what the member stood on after its
        // last move carries it and turns it first; its moves this tick go
        // through the shared solver, which keeps what it stands on after
        // them. [I] The carry is a solve of its own before the controller's
        // moves: the controller has no single move a tick to put it into.
        let map = match &*world {
            RoomWorld::Map(map) => Some(map),
            RoomWorld::Triangles(_) => None,
        };
        if let Some(map) = map {
            map.set_riding(m.riding);
            if m.limit.is_none()
                && let Some((feet, turn)) = map.ride_body(m.follower.position)
            {
                // [Log] Each carry: the feet before and after, the turn, and
                // CB+0x84's snap (DAT_14074b064) the carry solve used.
                log_event(
                    log,
                    serde_json::json!({"event":"member_carried","tick":tick,"member":kind.name,
                    "on":m.riding,"from":m.follower.position,"to":feet,"turn":turn,
                    "snap":enemy::env::RIDE_SNAP}),
                );
                m.follower.position = feet;
                m.follower.yaw += turn;
            } else if m.limit.is_none()
                && super::member_floor::stands_on_mesh(map, m.follower.position)
            {
                // FUN_1403b89a0 solves every object every tick: a member
                // standing on a mesh with no move of its own (just landed,
                // or still) names it ridden, as T641 does for Sora.
                m.follower.position = map.stand_body(m.follower.position);
            }
        }
        let was = m.follower.attack.is_some();
        match m.limit {
            Some(s) => m.follower.follow_script(s),
            None => m.follower.tick(kind.records, &scene),
        }
        if let Some(map) = map {
            let now = map.riding();
            if now != m.riding {
                log_event(
                    log,
                    serde_json::json!({"event":"member_rides","tick":tick,"member":kind.name,
                    "on":now,"position":m.follower.position}),
                );
            }
            m.riding = now;
        }
        // FUN_1403efa60, the weapon's own update. A limit's scene shows its
        // motion past the controller; the owner stays on the battle variant.
        let variant = m.follower.ctl.clip.map_or(0, |c| c.slot & 3);
        let weapon_motion = m.shield.is_some() || m.shown().is_some_and(|(d, _)| d.weapon_slot);
        let was_shown = m.weapon_draw.shown;
        // [User request, not the executable] The owner chose to have party
        // weapons put away after a battle: once the flag and the stance are
        // down and the put-away motion (6) is over, on a field variant, the
        // weapon fades out. The executable keeps it in hand here.
        let put_away = !battle
            && !m.follower.battle_stance
            && m.follower.ctl.motion != party_motion::STANCE_SWITCH
            && variant >= 2
            && m.limit.is_none()
            && m.shield.is_none();
        if m.weapon_draw.tick(weapon_motion, variant, put_away)
            && kind
                .weapon_pax
                .as_ref()
                .is_some_and(|p| p.by_id(0).is_some())
        {
            // FUN_1403b6670: element 0 of the weapon's own container. [I] Bound
            // to the member: effects have no weapon object to bind to yet.
            fx_calls.push(spell_fx::Call {
                pax: kind.weapon_pax.clone(),
                fx: player::magic::Fx::Start {
                    key: FX_BASE | (index as u64) << 40 | 3 << 36 | (tick << 4),
                    id: 0,
                    bound: Some(player::magic::Anchor::Party(index + 1)),
                    at: None,
                },
            });
        }
        if m.weapon_draw.shown != was_shown {
            log_event(
                log,
                serde_json::json!({"event":"party_weapon_draw","tick":tick,"member":kind.name,
                "shown":m.weapon_draw.shown,"motion":m.follower.ctl.motion,
                "slot":m.follower.ctl.clip.map(|c| c.slot)}),
            );
        }
        // FUN_1401b41a0: standing at its spot behind Sora clears the leash.
        if m.targeting.far
            && target.is_none()
            && m.follower.gait == party_members::Gait::Stand
            && m.follower.attack.is_none()
        {
            m.targeting.settled();
        }
        // A boss's vacuum pull (boss::requests) joins the member's movement
        // for this tick. [I] Applied after its own step, as one more slide
        // against the walls.
        if let Some(&pull) = party_push.get(index)
            && (pull[0] != 0. || pull[2] != 0.)
            && m.follower.down.is_none()
        {
            let moved = world.collide(m.follower.position, [pull[0], 0., pull[2]], false, &body);
            m.follower.position = moved.position;
        }
        let partner = m.voices.as_ref().map(|v| v.partner);
        super::voice_partner::aim_member(m, index, &slot_chars);
        if m.voices.as_ref().map(|v| v.partner) != partner {
            log_event(
                log,
                serde_json::json!({"event":"voice_partner","tick":tick,"member":kind.name,
                "partner":m.voices.as_ref().map(|v| v.partner),
                "attack":m.follower.attack.map(|a| (format!("{:?}", a.spell), a.heal, a.item))}),
            );
        }
        m.motion_voices();
        super::member_sound::scan(m);
        // Frame trigger 1 of the motion playing (FUN_14040dd70 case 1): an
        // element of the member's own container, bound to it. The Bash's
        // act runs on the engine, which starts its own.
        if !bashing {
            for id in m.motion_elements() {
                fx_calls.push(spell_fx::Call {
                    pax: kind.pax.clone(),
                    fx: player::magic::Fx::Start {
                        key: FX_BASE
                            | (index as u64) << 40
                            | 2 << 36
                            | (tick << 4)
                            | id as u64 & 15,
                        id,
                        bound: Some(player::magic::Anchor::Party(index + 1)),
                        at: None,
                    },
                });
                log_event(
                    log,
                    serde_json::json!({"event":"party_motion_effect","tick":tick,
                    "member":kind.name,"motion":m.follower.ctl.motion,"id":id}),
                );
            }
        }
        // FUN_1403f6790 at the item-use trigger: the item leaves the member's
        // own slots (FUN_1403c49c0 with its character) and its heal is
        // queued; a hit before the trigger uses nothing.
        match m.follower.attack.and_then(|a| a.item.map(|i| (a, i))) {
            Some((a, (item, target)))
                if !m.item_fired
                    && kind
                        .motions
                        .get(&a.motion)
                        .and_then(|d| d.item_use)
                        .is_some_and(|f| a.tick >= f) =>
            {
                m.item_fired = true;
                if m.save.take(item) {
                    // The user's Item Boost (abilities +0x54).
                    party_items.push(PendingItem {
                        delay: ITEM_DELAY,
                        item,
                        target,
                        boost: m.abilities.item_boost,
                    });
                    // FUN_1403f6b30's first update: system element 0 at the
                    // user.
                    fx_calls.push(spell_fx::Call {
                        pax: system_pax.clone(),
                        fx: player::magic::Fx::Start {
                            key: ITEM_FX | (index as u64) << 20 | tick,
                            id: 0,
                            bound: Some(player::magic::Anchor::Party(index + 1)),
                            at: None,
                        },
                    });
                    log_event(
                        log,
                        serde_json::json!({"event":"party_item_use","tick":tick,
                        "member":kind.name,"item":item,"target":target}),
                    );
                }
            }
            None => m.item_fired = false,
            _ => {}
        }
        // FUN_1403c3660: the KO timer ran out; FUN_1403c3bd0 heals through
        // FUN_1403d2eb0, which revives the member.
        if m.follower.revive_due() {
            let amount = kind.rates.timer_heal(m.max_hp);
            heal_member(m, amount);
            log_event(
                log,
                serde_json::json!({"event":"party_revive","tick":tick,"member":kind.name,
                "hp":m.hp,"by":"timer"}),
            );
        }
        // The DEAD motion's marker (00effect element 14, FUN_1403c3660):
        // started with the motion, killed when another one plays.
        let laid = m.follower.motion() == party_hit::motion::DEAD;
        if laid && !m.ko_fx {
            m.ko_fx = true;
            fx_calls.push(spell_fx::Call {
                pax: system_pax.clone(),
                fx: player::magic::Fx::Start {
                    key: KO_FX | index as u64,
                    id: 14,
                    bound: Some(player::magic::Anchor::Party(index + 1)),
                    at: None,
                },
            });
        } else if !laid && m.ko_fx {
            m.ko_fx = false;
            fx_calls.push(spell_fx::Call {
                pax: None,
                fx: player::magic::Fx::Kill(KO_FX | index as u64),
            });
        }
        // The tour's order starts the act as the AI's pick would.
        if m.follower.attack.is_none()
            && m.follower.reaction.is_none()
            && !m.down()
            && m.cast.is_none()
            && let Some((record, heal)) = m.forced.take()
        {
            // With no enemy to face the act goes straight ahead.
            let ahead = Target {
                position: [
                    m.follower.position[0] + m.follower.yaw.sin() * 300.,
                    m.follower.position[1],
                    m.follower.position[2] + m.follower.yaw.cos() * 300.,
                ],
                radius: 40.,
            };
            m.follower.begin(&record, &target.unwrap_or(ahead), heal);
            m.started = tick;
            // The Bash has no cast of its own: the engine runs the act.
            m.armed = record.spell.is_none_or(|s| s.act().is_none());
        }
        let now = m.follower.attack;
        if !was
            && !m.armed
            && let Some(a) = now
        {
            m.started = tick;
            // The Bash has no cast: the engine runs its own act.
            m.armed = a.spell.is_some_and(|s| s.act().is_none());
        }
        // The act manager starts the spell's act (FUN_1403caa90).
        if m.armed
            && let Some(a) = now
            && let Some(spell) = a.spell
        {
            m.armed = false;
            m.casts += 1;
            // The motion's blend holds its first frame: the act's wait for the
            // release counts those ticks too.
            let release = kind
                .motions
                .get(&a.motion)
                .and_then(|d| d.release)
                .unwrap_or(26)
                + a.hold;
            let key = FX_BASE | (index as u64) << 40 | m.casts << 8;
            m.cast = Some(
                party_spell::Cast::new(spell, index + 1, a.heal as usize, key, release)
                    .with_range(kind.motions.get(&a.motion).and_then(|d| d.range16)),
            );
            m.cast_motion = a.motion;
            m.reflected = false;
            // The act first call, trap (1,262): 6 for Donald attack spells,
            // 21 when Cure heals himself and 3 for another member, whom
            // the act's target struct names (FUN_1401b7e50, `voice_partner`).
            super::voice_partner::aim_member(m, index, &slot_chars);
            match spell {
                party_members::Spell::Cure => {
                    m.say(if a.heal as usize == index + 1 { 21 } else { 3 })
                }
                party_members::Spell::Fire
                | party_members::Spell::Blizzard
                | party_members::Spell::Thunder => m.say(6),
                _ => {}
            }
            log_event(
                log,
                serde_json::json!({"event":"party_cast","tick":tick,"member":kind.name,
                "spell":format!("{spell:?}"),"motion":a.motion,"release":release,
                "motion_end":kind.motions.get(&a.motion).map(|d| d.end()),
                "heal":a.heal,"mp":m.mp.cur,"charging":m.mp.charging(),
                "voice_partner":m.voices.as_ref().map(|v| v.partner)}),
            );
        }
        if let Some(a) = m.follower.attack
            && matches!(
                a.spell,
                Some(party_members::Spell::Tornado | party_members::Spell::Turbo)
            )
            && a.tick % 30 == 0
        {
            log_event(
                log,
                serde_json::json!({"event":"party_special","tick":tick,"member":kind.name,
                "motion_tick":a.tick,"position":m.follower.position,"yaw":m.follower.yaw,
                "enemy":target.map(|t| t.position)}),
            );
        }
        // The shield's attack objects (ATKP 1161): offered to the gallery and
        // landed on the Shadow; a landed hit runs the script's hit callback
        // next tick.
        m.bash_keys.clear();
        for a in &bash_attacks {
            let key = KEY_BASE | 1 << 46 | (index as u64) << 40 | a.serial;
            m.bash_keys.push((key, a.slot));
            let v = player::magic::Volume {
                key,
                atkp: a.id as u16,
                sub: a.extra as u8,
                centre: a.position,
                radius: a.radius,
                height: a.radius,
                previous: a.previous,
                moving: None,
                role: player::magic::Role::Damage,
            };
            party_volumes.push(OutVolume {
                member: index,
                key,
                atkp: v.atkp,
                sub: v.sub,
                spheres: vec![(
                    Vec3::from_array(v.centre),
                    v.radius,
                    v.height,
                    v.previous.map(Vec3::from_array),
                )],
                moving: None,
                stats: attacker(&kind, &m.gear, &m.abilities),
                origin: Vec3::from_array(m.follower.position),
                spell: true,
                pax: kind.pax.clone(),
                container: None,
            });
            if let Some(rt) = enemy.as_mut() {
                let stats = attacker(&kind, &m.gear, &m.abilities);
                if let Some((at, dir, effect)) = land_volume(
                    rt,
                    index,
                    kind.name,
                    &stats,
                    &v,
                    key,
                    Vec3::new(m.follower.yaw.sin(), 0., m.follower.yaw.cos()),
                    tick,
                    (sound_at, m.sound_weapon()),
                    log,
                ) {
                    // The next tick's callback keeps the shield on it.
                    party_struck.push((index, key));
                    if effect != 0
                        && let Some(pax) = &kind.pax
                        && let Some(calls) = spell_spark(
                            pax,
                            effect,
                            at.to_array(),
                            dir.to_array(),
                            1 << 62 | tick << 8 | (index as u64) << 4 | 8,
                            1,
                        )
                    {
                        fx_calls.extend(calls);
                    }
                }
            }
        }
        let over = m.follower.attack.is_none();
        // The waits of the acts end when the member's motion changes, and
        // the act thread pauses while a damage motion plays (FUN_1403ca7c0).
        let same = m.follower.attack.is_some_and(|a| a.motion == m.cast_motion);
        let suspended = m
            .follower
            .reaction
            .is_some_and(|r| party_hit::motion::suspends_acts(r.motion));
        let reflected = std::mem::take(&mut m.reflected);
        if let Some(cast) = m.cast.as_mut() {
            let pos = m.follower.position;
            let facing = [m.follower.yaw.sin(), m.follower.yaw.cos()];
            let ground = |from: [f32; 3], max: f32| -> Option<[f32; 3]> {
                world
                    .floor(from[0], from[2], from[1])
                    .filter(|h| from[1] - h <= max)
                    .map(|h| [from[0], h, from[2]])
            };
            let bg = |p: [f32; 3], _r: f32| -> bool {
                world.floor(p[0], p[2], p[1]).is_none() || {
                    let w = world.resolve_walls([p[0], p[2]], 1., p[1] - 1., p[1] + 1.);
                    (w[0] - p[0]).abs() > 1e-3 || (w[1] - p[2]).abs() > 1e-3
                }
            };
            let effect = |k: u64| fx_live.get(&k).copied();
            let ctx = party_spell::Context {
                caster: pos,
                facing,
                centre: [pos[0], pos[1] + kind.body_lift, pos[2]],
                target: centre,
                effect: &effect,
                ground: &ground,
                bg_hit: &bg,
                over,
                same,
                suspended,
                reflected,
            };
            let out = cast.tick(&ctx);
            let spell = cast.spell;
            if cast.finished() {
                m.cast = None;
            }
            for fx in out.fx {
                let pax = match &fx {
                    player::magic::Fx::Start { .. } => kind.pax.clone(),
                    _ => None,
                };
                fx_calls.push(spell_fx::Call { pax, fx });
            }
            if let Some(cost) = out.spend {
                m.mp.change(-(cost as i32), CHARGE);
                log_event(
                    log,
                    serde_json::json!({"event":"party_release","tick":tick,"member":kind.name,
                    "spell":format!("{spell:?}"),"mp":m.mp.cur,"charging":m.mp.charging()}),
                );
            }
            for strike in out.strikes {
                heals.push((strike.party, strike.atkp, index));
            }
            // The same volumes, offered to the gallery enemies.
            for v in out
                .volumes
                .iter()
                .filter(|v| v.role == player::magic::Role::Damage)
            {
                party_volumes.push(OutVolume {
                    member: index,
                    key: KEY_BASE | 1 << 47 | (v.key & 0x7fff_ffff_ffff),
                    atkp: v.atkp,
                    sub: v.sub,
                    spheres: vec![(
                        Vec3::from_array(v.centre),
                        v.radius,
                        v.height,
                        v.previous.map(Vec3::from_array),
                    )],
                    moving: v.moving.map(Vec3::from_array),
                    stats: attacker(&kind, &m.gear, &m.abilities),
                    origin: Vec3::from_array(pos),
                    spell: true,
                    pax: kind.pax.clone(),
                    container: None,
                });
            }
            // FUN_1403d08e0: the shot (Type 1) clashes with another team's
            // super guard (Type 3); attack_is_reflect ends it next tick.
            for v in out
                .volumes
                .iter()
                .filter(|v| v.atkp == party_spell::BLIZZARD_ATKP)
            {
                let hit = combat::swept_volume(v.centre, v.previous, v.radius, v.height)
                    .into_iter()
                    .any(|c| {
                        enemy_guards
                            .iter()
                            .any(|(g, gr)| combat::spheres_overlap(c, v.radius, g.to_array(), *gr))
                    });
                if hit {
                    m.reflected = true;
                    log_event(
                        log,
                        serde_json::json!({"event":"party_reflect","tick":tick,"member":kind.name,
                        "atkp":v.atkp}),
                    );
                }
            }
            if let Some(rt) = enemy.as_mut() {
                let stats = attacker(&kind, &m.gear, &m.abilities);
                for v in &out.volumes {
                    let key = KEY_BASE | 1 << 47 | (v.key & 0x7fff_ffff_ffff);
                    if let Some((at, dir, effect)) = land_volume(
                        rt,
                        index,
                        kind.name,
                        &stats,
                        v,
                        key,
                        Vec3::new(facing[0], 0., facing[1]),
                        tick,
                        (sound_at, m.sound_weapon()),
                        log,
                    ) && effect != 0
                        && let Some(pax) = &kind.pax
                        && let Some(calls) = spell_spark(
                            pax,
                            effect,
                            at.to_array(),
                            dir.to_array(),
                            1 << 62 | tick << 8 | (index as u64) << 4,
                            1,
                        )
                    {
                        fx_calls.extend(calls);
                    }
                }
            }
        }
        // The enemy's claws against this member (FUN_1401b0290).
        if let Some(rt) = enemy.as_mut() {
            for id in m.window_atkps() {
                ensure_attack_rows(rt, id, 0);
            }
            let reflect = {
                let src = Source {
                    samples: &rt.claws_now,
                    attacker: &rt.shadow_attacker,
                    difficulty: rt.difficulty,
                    from: Vec3::from_array(rt.enemy.position),
                    object: 0,
                    key: SHADOW_KEY,
                };
                let row = |id: u16| rt.steps.get(&(id, 0)).map(|v| v[0]);
                receive(&src, &row, m, index, &*world, tick, effect_queue, log)
            };
            if let Some(r) = reflect {
                rt.enemy.reflect(r.motion as usize, r.hit_back as f32);
            }
        }
        // The weapon's attack windows, offered to the gallery enemies.
        if let Some(a) = m.follower.attack
            && let Some(data) = kind.motions.get(&a.motion)
        {
            let turn = Quat::from_rotation_y(m.follower.yaw);
            let at = Vec3::from_array(m.follower.position);
            for (w, atkp, list) in kind.open_windows(data, a.tick) {
                party_volumes.push(OutVolume {
                    member: index,
                    key: KEY_BASE | (index as u64) << 48 | m.started << 4 | w,
                    atkp,
                    sub: 0,
                    spheres: list
                        .iter()
                        .map(|&(c, radius)| (at + turn * c, radius, radius, None))
                        .collect(),
                    moving: None,
                    stats: attacker(&kind, &m.gear, &m.abilities),
                    origin: at,
                    spell: false,
                    pax: kind.weapon_pax.clone(),
                    container: None,
                });
            }
        }
        // The weapon's attack windows against the enemy's body.
        let (Some(a), Some(rt)) = (m.follower.attack, enemy.as_mut()) else {
            continue;
        };
        let Some(data) = kind.motions.get(&a.motion) else {
            continue;
        };
        if !rt.enabled || !rt.enemy.targetable() {
            continue;
        }
        let turn = Quat::from_rotation_y(m.follower.yaw);
        let at = Vec3::from_array(m.follower.position);
        let enemy_at = Vec3::from_array(rt.enemy.position);
        let bodies = enemy_bodies(rt);
        for (w, atkp, list) in kind.open_windows(data, a.tick) {
            let key = KEY_BASE | (index as u64) << 48 | m.started << 4 | w;
            rt.instance_seen.insert(key, tick);
            let (aid, grp) = *rt.instance_ids.entry(key).or_insert_with(|| {
                (
                    rt.ids.allocate(),
                    combat::allocate_group(&mut rt.next_group),
                )
            });
            if rt.enemy.record.has(aid) || !ensure_attack_rows(rt, atkp, 0) {
                continue;
            }
            let mut hit = None;
            for &(local, radius) in &list {
                let c = at + turn * local;
                if let Some(&(b, r, high)) = bodies.iter().find(|(b, r, _)| {
                    combat::spheres_overlap(c.to_array(), radius, b.to_array(), *r)
                }) {
                    hit = Some((high, c, b, r));
                    break;
                }
            }
            let Some((high, centre, body, body_radius)) = hit else {
                continue;
            };
            let rows = rt.steps[&(atkp, 0)].clone();
            let cure = matches!(rows[0].kind, 5 | 6);
            let (counted, row) = rt.enemy.record.hit(aid, grp, cure, |count| {
                let r = data::battle_tables::step_index(&rows, count);
                (r, rows[r].interval)
            });
            if !counted {
                continue;
            }
            let attack = params_of(&rows[row]);
            let dir = ((enemy_at - at) * Vec3::new(1., 0., 1.)).normalize_or(Vec3::new(
                m.follower.yaw.sin(),
                0.,
                m.follower.yaw.cos(),
            ));
            let stats = attacker(&kind, &m.gear, &m.abilities);
            if let Some(damage) =
                rt.enemy
                    .hit_by(dir.to_array(), high, &attack, &stats, rt.difficulty, false)
            {
                rt.last_attacker = Attacker::Member(index);
                rt.hits_landed += 1;
                // FUN_1403dadf0: at the struck target; a 500xxx id from a
                // party-class attacker plays at its weapon.
                if let Some(&id) = rt.hit_sounds.get(&atkp)
                    && id >= 0
                {
                    let (id, from) =
                        super::object_sound(id as u32, rt.enemy.position, m.sound_weapon());
                    sound_at.push((id, "party_hit", from));
                }
                // The victim's own hit sound (FUN_140410d60).
                effect_queue.push(EffectRequest::VictimSound {
                    object: 0,
                    reaction: rows[row].reaction,
                    key: 0,
                });
                // The spark at the contact point on the Shadow's hit sphere
                // (FUN_1403d1b40), from the weapon's own container.
                let effect = rows[row].hit_effect;
                if effect != 0
                    && let Some(pax) = &kind.weapon_pax
                {
                    let v = centre - body;
                    let y = v.y.clamp(-body_radius, body_radius);
                    let across = Vec3::new(v.x, 0., v.z).normalize_or_zero()
                        * body_radius
                        * (1. - (y / body_radius).powi(2)).max(0.).sqrt();
                    let contact = body + across + Vec3::Y * y;
                    if let Some(calls) = spell_spark(
                        pax,
                        effect,
                        contact.to_array(),
                        dir.to_array(),
                        1 << 62 | tick << 8 | (index as u64) << 4 | 9,
                        1,
                    ) {
                        fx_calls.extend(calls);
                    }
                }
                log_event(
                    log,
                    serde_json::json!({"event":"party_hit","tick":tick,
                    "member":kind.name,"atkp":atkp,"damage":damage,"enemy_hp":rt.enemy.hp,
                    "spark":effect}),
                );
            }
        }
    }
    // The guard spheres are read once, by the tick that follows their
    // making.
    enemy_guards.clear();
    // FUN_1403f6960: the queued items count down and heal when due
    // (FUN_1403c4ab0: the whole party for 5-7, else the one target).
    let mut due = Vec::new();
    party_items.retain_mut(|p| {
        p.delay -= 1.;
        if p.delay <= 0. {
            due.push((p.item, p.target, p.boost));
        }
        p.delay > 0.
    });
    for (item, target, boost) in due {
        let Some(info) = items
            .as_ref()
            .and_then(|rt| rt.src.items.get(&item).copied())
        else {
            continue;
        };
        let slots: Vec<usize> = if heals_all(item) {
            (0..=party.len().min(2)).collect()
        } else {
            vec![target as usize]
        };
        for slot in slots {
            // FUN_1403c4b80: a share of the maxima, the user's Item Boost
            // added to 100%.
            let pct = 100 + i32::from(boost);
            let share = |max: i32| (max * info.amount as i32 * pct + 9999) / 10000;
            let (hp_max, mp_max) = if slot == 0 {
                (enemy.as_ref().map(|_| vitals.target.max_hp), player.mp.max)
            } else if let Some(m) = party.get(slot - 1) {
                (Some(m.max_hp), m.mp.max)
            } else {
                continue;
            };
            let heal_hp = match item {
                1 | 2 | 5 | 4 | 7 => hp_max.map_or(0, share),
                _ => 0,
            };
            let heal_mp = match item {
                3 | 6 | 4 | 7 => share(mp_max),
                _ => 0,
            };
            let record = if slot == 0 {
                if enemy.is_some() {
                    vitals.hp = (vitals.hp + heal_hp).min(vitals.target.max_hp);
                }
                player.mp.add(heal_mp);
                serde_json::json!({"event":"party_item_heal","tick":tick,"item":item,
                    "target":"Sora","hp":heal_hp,"mp":heal_mp,
                    "sora_hp":enemy.as_ref().map(|_| vitals.hp),"mp_now":player.mp.cur})
            } else if let Some(m) = party.get_mut(slot - 1) {
                let was_down = heal_member(m, heal_hp);
                if heal_mp > 0 {
                    m.mp.add(heal_mp);
                }
                serde_json::json!({"event":"party_item_heal","tick":tick,"item":item,
                    "target":m.kind.name,"hp":heal_hp,"mp":heal_mp,"member_hp":m.hp,
                    "mp_now":m.mp.cur,"was_down":was_down})
            } else {
                continue;
            };
            log_event(log, record);
            // The item's own element on the target.
            fx_calls.push(spell_fx::Call {
                pax: system_pax.clone(),
                fx: player::magic::Fx::Start {
                    key: ITEM_FX | 1 << 30 | (slot as u64) << 20 | tick,
                    id: info.effect,
                    bound: Some(player::magic::Anchor::Party(slot)),
                    at: None,
                },
            });
        }
    }
    // attack_strike on the chosen member: Cure's heal is an ATKP Type 6 row,
    // (Power x Magic + 99) / 100 with the healer's Magic, clamped to the
    // maximum HP.
    for (slot, atkp, healer) in heals {
        let Some((stats, healer_name)) = party
            .get(healer)
            .map(|m| (attacker(&m.kind, &m.gear, &m.abilities), m.kind.name))
        else {
            continue;
        };
        let Some(rt) = enemy.as_mut() else { continue };
        if !ensure_attack_rows(rt, atkp, 0) {
            continue;
        }
        let attack = params_of(&rt.steps[&(atkp, 0)][0]);
        let full = combat::TargetState::full(vitals.target.max_hp);
        let amount = combat::damage_with(&stats, &attack, &vitals.target, &full);
        let record = if slot == 0 {
            vitals.hp = (vitals.hp + amount).min(vitals.target.max_hp);
            serde_json::json!({"event":"party_heal","tick":tick,"healer":healer_name,
                "atkp":atkp,"amount":amount,"target":"Sora","hp":vitals.hp})
        } else if let Some(member) = party.get_mut(slot - 1) {
            let was_down = heal_member(member, amount);
            serde_json::json!({"event":"party_heal","tick":tick,"healer":healer_name,
                "atkp":atkp,"amount":amount,"target":member.kind.name,"hp":member.hp,
                "was_down":was_down})
        } else {
            continue;
        };
        log_event(log, record);
    }
}

/// What the room last showed of a member: the controller start it belongs
/// to, and the joints, which the next blending switch turns from.
#[derive(Default)]
pub struct ShownPose {
    serial: Option<u32>,
    body: Vec<Joint>,
    weapon: Vec<Joint>,
    from_body: Vec<Joint>,
    from_weapon: Vec<Joint>,
    /// The IK chains of the joints above (none for a blended pose, whose
    /// snapshot holds no motion).
    body_chains: Vec<ChainTop>,
    weapon_chains: Vec<ChainTop>,
    from_body_chains: Vec<ChainTop>,
    from_weapon_chains: Vec<ChainTop>,
    /// The vertices, the tick and the controller start last shown (the
    /// tour's pose-jump log).
    last: Vec<Vec3>,
    last_tick: u64,
    last_serial: Option<u32>,
}

fn unbits(bits: &[[u32; 3]]) -> Vec<Vec3> {
    bits.iter()
        .map(|p| Vec3::from_array(p.map(f32::from_bits)))
        .collect()
}

/// The member's vertices this frame (body, and weapon in the member's
/// space): the controller's clip at its frame, or, while a switch blends
/// (FUN_1401c3a30 with FUN_1401c3970), the joints the switch left behind
/// turned toward the new clip's start frame, body and weapon alike.
fn pose_member(m: &MemberRt, shown: &mut ShownPose) -> Option<(Body, Vec<Vec3>)> {
    let kind = &m.kind;
    let gpu = skinned(kind);
    let ctl = &m.follower.ctl;
    let (data, f) = m.shown()?;
    if shown.serial != Some(ctl.serial) {
        shown.serial = Some(ctl.serial);
        if ctl.weight().is_some() {
            shown.from_body = std::mem::take(&mut shown.body);
            shown.from_weapon = std::mem::take(&mut shown.weapon);
            shown.from_body_chains = std::mem::take(&mut shown.body_chains);
            shown.from_weapon_chains = std::mem::take(&mut shown.weapon_chains);
        } else {
            shown.from_body.clear();
            shown.from_weapon.clear();
            shown.from_body_chains.clear();
            shown.from_weapon_chains.clear();
        }
    }
    let (body_now, body_target, body_chains) = data.posed_body(&kind.model, f, gpu)?;
    let (weapon_local, weapon_target, weapon_chains) = data
        .weapon_local_with_chains(kind.weapon.as_ref(), f)
        .unwrap_or_default();
    // The hand the weapon's vertices hang on, unblended.
    let weapon_hand = data.hand.get(f).copied().unwrap_or(Mat4::IDENTITY);
    if let Some(w) = ctl.weight()
        && !body_target.is_empty()
        && shown.from_body.len() == body_target.len()
    {
        let body = data::motion_eval::blend_poses_with_chains(
            &kind.parents,
            &kind.helpers,
            &data::motion_eval::ChainBlend {
                lengths: &kind.lengths,
                from: &shown.from_body_chains,
                to: &body_chains,
            },
            &shown.from_body,
            &body_target,
            w,
        );
        let (blended, hand) = if gpu {
            let matrices = bone_matrices(&body);
            let hand = matrices
                .get(kind.hand_bone)
                .copied()
                .unwrap_or(Mat4::IDENTITY);
            (Body::Bones(matrices), hand)
        } else {
            let pose = kind.model.skinning.pose_from_worlds(&body).ok()?;
            let hand = pose
                .matrix_bits
                .get(kind.hand_bone)
                .map_or(Mat4::IDENTITY, |b| {
                    Mat4::from_cols_array(&b.map(f32::from_bits))
                });
            (Body::Vertices(unbits(&pose.position_bits)), hand)
        };
        let weapon_blends =
            !weapon_target.is_empty() && shown.from_weapon.len() == weapon_target.len();
        let weapon = if weapon_blends {
            data::motion_eval::blend_poses_with_chains(
                &kind.weapon_parents,
                &kind.weapon_helpers,
                &data::motion_eval::ChainBlend {
                    lengths: &kind.weapon_lengths,
                    from: &shown.from_weapon_chains,
                    to: &weapon_chains,
                },
                &shown.from_weapon,
                &weapon_target,
                w,
            )
        } else {
            weapon_target
        };
        let weapon_vertices = match (&kind.weapon, weapon.is_empty()) {
            (Some(model), false) => model
                .skinning
                .pose_from_worlds(&weapon)
                .ok()
                .map(|p| {
                    unbits(&p.position_bits)
                        .into_iter()
                        .map(|v| hand.transform_point3(v))
                        .collect()
                })
                .unwrap_or_default(),
            // A weapon without joints (no motion set) rides the hand.
            _ => weapon_local
                .iter()
                .map(|v| hand.transform_point3(*v))
                .collect(),
        };
        shown.body = body;
        shown.weapon = weapon;
        shown.body_chains.clear();
        shown.weapon_chains = if weapon_blends {
            Vec::new()
        } else {
            weapon_chains
        };
        return Some((blended, weapon_vertices));
    }
    shown.body = body_target;
    shown.weapon = weapon_target;
    shown.body_chains = body_chains;
    shown.weapon_chains = weapon_chains;
    Some((
        body_now,
        weapon_local
            .iter()
            .map(|v| weapon_hand.transform_point3(*v))
            .collect(),
    ))
}

/// Places and poses the members.
pub fn present(
    mut game: ResMut<Game>,
    mut shown: Local<Vec<ShownPose>>,
    mut roots: Query<(
        &PartyRoot,
        &mut Transform,
        Option<&mut visual::skin::SkinPose>,
    )>,
    mut parts: Query<(
        &PartyPart,
        &Mesh3d,
        &mut Visibility,
        &MeshMaterial3d<FogMaterial>,
    )>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<FogMaterial>>,
) {
    while shown.len() < game.party.len() {
        shown.push(ShownPose::default());
    }
    let posed: Vec<Option<(Body, Vec<Vec3>)>> = game
        .party
        .iter()
        .zip(shown.iter_mut())
        .map(|(m, s)| pose_member(m, s))
        .collect();
    for (root, mut t, skin) in &mut roots {
        if let Some(m) = game.party.get(root.0) {
            t.translation = Vec3::from_array(m.follower.position);
            t.rotation = Quat::from_rotation_y(m.follower.yaw);
        }
        if let (Some(mut skin), Some(Some((Body::Bones(matrices), _)))) = (skin, posed.get(root.0))
            && skin.matrices.len() == matrices.len()
            && skin.matrices != *matrices
        {
            skin.matrices.copy_from_slice(matrices);
        }
    }
    // The animation tour logs a shown pose that jumps in one tick.
    if game.party_anim_tour {
        let tick = game.tick;
        let mut jumps = Vec::new();
        for (i, (p, s)) in posed.iter().zip(shown.iter_mut()).enumerate() {
            let Some((body, _)) = p else { continue };
            let skinned_body;
            let body = match body {
                Body::Vertices(v) => v,
                // The tour's log reads vertices: skinned here for it.
                Body::Bones(m) => {
                    let Some(kind) = game.party.get(i).map(|m| &m.kind) else {
                        continue;
                    };
                    let m: Vec<_> = m.iter().map(Mat4::to_cols_array_2d).collect();
                    skinned_body = kind
                        .model
                        .skinning
                        .positions_with(&m)
                        .map(|p| p.into_iter().map(Vec3::from_array).collect::<Vec<_>>())
                        .unwrap_or_default();
                    &skinned_body
                }
            };
            let ticks = tick.saturating_sub(s.last_tick);
            if ticks > 0 && s.last.len() == body.len() {
                let jump = body
                    .iter()
                    .zip(&s.last)
                    .map(|(a, b)| a.distance(*b))
                    .fold(0f32, f32::max)
                    / ticks as f32;
                let switched = s.last_serial != s.serial;
                let limit = super::party_anim_tour::POSE_JUMP;
                if (jump > limit && switched || jump > 3. * limit)
                    && let Some(m) = game.party.get(i)
                {
                    let c = &m.follower.ctl;
                    jumps.push(serde_json::json!({"event":"party_pose_jump","tick":tick,
                        "member":m.kind.name,"jump":jump,"ticks":ticks,"motion":c.motion,
                        "slot":c.clip.map(|c| c.slot),"frame":c.frame(),"weight":c.weight(),
                        "switched":switched}));
                }
            }
            if ticks > 0 {
                s.last = body.clone();
                s.last_tick = tick;
                s.last_serial = s.serial;
            }
        }
        for j in jumps {
            game.event(j);
        }
    }
    for (part, handle, mut visibility, material) in &mut parts {
        let Some(m) = game.party.get(part.member) else {
            continue;
        };
        // FUN_1403efa60's state: hidden (`+0x124` bit 8), or the colour
        // alpha while it fades in (`+0xa9c`).
        if part.weapon {
            let shown = m.weapon_draw.shown || m.shield.is_some();
            visibility.set_if_neq(if shown {
                Visibility::Inherited
            } else {
                Visibility::Hidden
            });
            if !shown {
                continue;
            }
            let alpha = if m.shield.is_some() {
                1.
            } else {
                m.weapon_draw.alpha
            };
            if let Some(mut mat) = materials.get_mut(&material.0)
                && (mat.base.base_color.alpha() - alpha).abs() > 1e-4
            {
                mat.base.base_color = mat.base.base_color.with_alpha(alpha);
                mat.base.alpha_mode = if alpha < 1. {
                    AlphaMode::Blend
                } else {
                    AlphaMode::Opaque
                };
            }
        }
        // A thrown shield flies as an object of its own: its vertices in its
        // own space, placed in the world by the script and brought back into
        // the member's space for the mesh.
        if part.weapon
            && let Some(s) = m.shield
            && let Some(weapon) = &m.kind.weapon
            && let Some(motion) = m.kind.motions.get(&s.motion)
            && let Some((local, _)) = motion.weapon_local(Some(weapon), motion.frame_of(s.tick))
        {
            let turn = Quat::from_rotation_y(s.yaw);
            let member = Vec3::from_array(m.follower.position);
            let back = Quat::from_rotation_y(-m.follower.yaw);
            let positions = weapon.parts[part.ordinal].indices.iter().map(|&i| {
                let world = Vec3::from_array(s.position) + turn * local[i as usize];
                (back * (world - member)).to_array()
            });
            visual::room::set_positions(&mut meshes, &handle.0, positions);
            continue;
        }
        let Some(Some((body, weapon))) = posed.get(part.member) else {
            continue;
        };
        let (frame, model) = if part.weapon {
            let Some(model) = &m.kind.weapon else {
                continue;
            };
            (weapon, model)
        } else {
            match body {
                Body::Vertices(body) => (body, &m.kind.model),
                // Skinned on the GPU from the root's matrices.
                Body::Bones(_) => continue,
            }
        };
        if frame.is_empty() {
            continue;
        }
        let positions = model.parts[part.ordinal].indices.iter().map(|&i| {
            frame
                .get(i as usize)
                .copied()
                .unwrap_or(Vec3::ZERO)
                .to_array()
        });
        // Unchanged parts (no new tick, no blend) are not uploaded again.
        visual::room::set_positions(&mut meshes, &handle.0, positions);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_world_row_keeps_out_whom_it_does_not_hold() {
        // Donald (2) and Goofy (3) and a guest (character 6, type 3).
        let party = [(2, false, false), (3, false, false)];
        // An unset row: the room's party stands.
        assert!(row_moves(false, game_save::ROOM_PARTY, &party).is_empty());
        // The 100 Acre Wood's Sora-alone row: both leave.
        let pooh = data::member_table::NEW_RECORD;
        assert_eq!(row_moves(true, pooh, &party), vec![(0, true), (1, true)]);
        // Both away, and a row with them again: both come back.
        let away = [(2, true, true), (3, true, true)];
        assert_eq!(
            row_moves(true, game_save::ROOM_PARTY, &away),
            vec![(0, false), (1, false)]
        );
        // A guest's world (Beast, Goofy, Donald in reserve): nobody leaves.
        let guest = [(6, false, false), (3, false, false)];
        assert!(row_moves(true, [0, 3, 2, 1], &guest).is_empty());
        // A row without Goofy: Goofy leaves, a member already stored stays.
        let stored = [(2, false, false), (3, false, true)];
        assert!(row_moves(true, [0, 1, 0x12, 0x12], &stored).is_empty());
        assert_eq!(row_moves(true, [0, 1, 0x12, 0x12], &party), vec![(1, true)]);
    }

    #[test]
    fn the_battle_flag_switches_on_after_45_ticks_and_off_after_120() {
        let mut b = BattleMode::default();
        assert!(!b.on);
        for t in 1..=44 {
            b.update(true);
            assert!(!b.on, "tick {t}");
        }
        b.update(true);
        assert!(b.on);
        // Leaving takes 120 ticks of no enemy, and a brief return restarts
        // the wait.
        for _ in 0..119 {
            b.update(false);
            assert!(b.on);
        }
        b.update(true);
        for _ in 0..119 {
            b.update(false);
            assert!(b.on);
        }
        b.update(false);
        assert!(!b.on);
    }
}

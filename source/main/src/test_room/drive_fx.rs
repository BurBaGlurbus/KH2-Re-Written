//! Sora's own object effects in the test room: the PAX of his object
//! archive (`obj/P_EX100.a.us`, and each form's) started by his motions'
//! frame trigger 1 (FUN_14040dd70 case 1 → FUN_1402c6b30), the revert's
//! elements 15..27 (FUN_140405630) and the form level-up's system element
//! 16 (FUN_1403ed390). An element's flags say how it binds (FUN_1402c49d0,
//! FUN_1402c58f0): 1 to Sora's bone, 2 only until its start wait has passed,
//! 4 by position only, 0x100 keeps the bone's scale, 0x20000 to the camera;
//! 0x20 makes it end with the motion that started it, by 0x80 (the loop
//! ends) or 0x40 (it fades); 0x800 takes its alpha from what it is bound to.
//! An element's own sound plays at its start.
//!
//! The drawing follows the event player's effect presenter
//! (`cutscene/fx.rs`): the PC's texture for each TEX0
//! ([`visual::effect_draw`]; the element's own textures shadow the
//! resident `effect/texcommon.dpd`), OMD model draws, blend and layer
//! batches.
use super::*;
use ::effect::{Instance, ModelDraw, Quad, Rng, math::Mat};
use data::object_effect::{Dpd, OmdHeader, OmdMesh, Pax};
use visual::effect_draw::{Blend, EffectMaterial, PageCache, TexKey, model_alpha, report_missing};
use visual::effect_mesh::{EffectMesh, EffectMeshes, Vertices, clear_batches};

/// A start request: the PAX, the element id, and whether it binds to Sora.
pub struct FxRequest {
    pub pax: Arc<Pax>,
    pub id: u16,
    /// The kit (form) whose object owns the effect; 0xff for the system
    /// PAX (it stays when the object is swapped).
    pub owner: u8,
}

/// Where an element starts, when it is not Sora's own.
#[derive(Clone, Copy)]
pub enum Anchor {
    /// Sora's own object (his bones, for bound elements).
    Sora,
    /// A fixed place in scene coordinates, turned by the hit direction
    /// (FUN_1403d1b40: translation = contact, rotation = pitch, yaw, 0;
    /// the element's scale stays).
    World { at: Vec3, pitch: f32, yaw: f32 },
    /// The room enemy's object: a bound element follows it.
    Enemy,
    /// One element of the map's own container, by table index, placed by
    /// its own translation, rotation and scale in engine world space
    /// (FUN_1402c7010); it belongs to the element's background group.
    Map { index: usize },
    /// A battle enemy (by gallery actor id): a bound element follows it.
    Actor(u64),
    /// A party member (by its index in `Game::party`): a bound element
    /// follows its root and heading.
    Member(usize),
    /// A weapon slot (0 or 1): a trail element (BonePos pair) follows its
    /// blade bone.
    Weapon(usize),
    /// A Wisdom bullet (by key): the element takes its position and
    /// direction every tick (`effect_set_pos` / `effect_set_dir`).
    Bullet(u64),
    /// Another Sora's own object, by slot (as `Sora` for him).
    Rival(u8),
    /// Another Sora's weapon slot (his slot, the weapon slot): his trail.
    RivalWeapon(u8, usize),
}

/// FUN_1402bd190's visibility inputs for the map's effects this frame: the
/// camera's clip transform and the occluders FUN_140170270 builds from the
/// area's `WA_t` with the live background groups. `None` outside a field
/// area (nothing is held still then).
fn map_visibility(
    rig: &CameraRig,
    view: &::effect::math::Mat,
    area: Option<&AreaRes>,
    projection: Option<&Projection>,
) -> Option<(::effect::occlusion::Clip, Vec<::effect::occlusion::Frustum>)> {
    let area = area?;
    let Projection::Perspective(p) = projection? else {
        return None;
    };
    let tan = (p.fov * 0.5).tan();
    if !(tan > 0. && p.aspect_ratio > 0.) {
        return None;
    }
    let clip = ::effect::occlusion::Clip {
        view: *view,
        scale: [1. / (tan * p.aspect_ratio), 1. / tan],
        near: crate::area::near_plane(area.current.world, area.current.area),
        far: crate::area::FAR_PLANE,
    };
    let frusta = area
        .current
        .occluders
        .as_ref()
        .map(|o| o.frusta(rig.camera.eye, &clip, area.bg_mask))
        .unwrap_or_default();
    Some((clip, frusta))
}

/// A Wisdom bullet's place and direction, on the room Sora or a rival.
fn bullet_at(game: &Game, key: u64) -> Option<([f32; 3], [f32; 3])> {
    game.drive
        .iter()
        .chain(game.rivals.iter().filter_map(|r| r.own.drive.as_ref()))
        .find_map(|d| d.bullets.iter().find(|b| b.key == key))
        .map(|b| (b.pos, b.dir))
        .or_else(|| {
            // Mickey's Pearl orbs (`mickey::pearl`).
            let p = game.mickey.as_ref()?.pearls.iter().find(|p| p.fx == key)?;
            Some((p.pos, p.dir))
        })
}

/// An instance's world matrix at `at` turned to `dir` (scene coordinates),
/// keeping the element's scale.
fn aimed(at: [f32; 3], dir: [f32; 3], scale: [f32; 3]) -> Mat {
    let d = to_world(dir);
    let pitch = (-d[1]).atan2((d[0] * d[0] + d[2] * d[2]).sqrt());
    let yaw = d[0].atan2(d[2]);
    ::effect::instance_matrix(to_world(at), [pitch, yaw, 0.], scale)
}

/// Slot `slot`'s blade tip in scene coordinates this frame (bone code
/// 0x4003 / 0x4004's point).
pub fn blade_tip(game: &Game, slot: usize) -> Option<Vec3> {
    let pose = sora_pose(game);
    let (bone, reach) = pose.slots[slot]?;
    Some(
        pose.root
            .transform_point3(bone.transform_point3(Vec3::X * reach)),
    )
}

/// Sora's bone `bone` (its index in his skeleton) in scene coordinates
/// this frame, as an object attached to it (FUN_1403d9fe0) sits.
pub fn sora_bone(game: &Game, bone: usize) -> Option<Vec3> {
    let pose = sora_pose(game);
    // The clip's whole skeleton this frame; its HIT bones without one.
    let clip = game.poses.get(&game.sora.player.pose_key());
    let frame = game.sora.player.motion_frame(&game.clips) as usize;
    let all = clip
        .and_then(|&c| game.clip_poses.get(c))
        .and_then(|c| c.frame_bones(frame).get(bone).copied());
    let m = all.or_else(|| pose.bones.as_ref()?.get(&bone).copied())?;
    Some(pose.root.transform_point3(m.w_axis.truncate()))
}

/// A point `offset` along Sora's bone `bone` (its own axes, as an object
/// collision entry's offset is: FUN_1403c9c00 puts it through the bone's
/// matrix from FUN_1403b50f0), in scene coordinates this frame. [I] The
/// offset is taken in the bone's axes as the rewrite holds them, as
/// [`blade_tip`] does with the blade's reach.
pub fn sora_bone_point(game: &Game, bone: usize, offset: Vec3) -> Option<Vec3> {
    let pose = sora_pose(game);
    let clip = game.poses.get(&game.sora.player.pose_key());
    let frame = game.sora.player.motion_frame(&game.clips) as usize;
    let all = clip
        .and_then(|&c| game.clip_poses.get(c))
        .and_then(|c| c.frame_bones(frame).get(bone).copied());
    let m = all.or_else(|| pose.bones.as_ref()?.get(&bone).copied())?;
    Some(pose.root.transform_point3(m.transform_point3(offset)))
}

/// [`sora_bone`] only when it is a finite point (a blend can leave a bone
/// undefined for a frame).
pub fn sora_bone_finite(game: &Game, bone: usize) -> Result<Option<Vec3>, Vec3> {
    match sora_bone(game, bone) {
        Some(p) if !p.is_finite() => Err(p),
        p => Ok(p),
    }
}

/// Bone `bone` from Sora's HIT bones only (sora_bone's fallback).
pub fn sora_hit_bone(game: &Game, bone: usize) -> Option<Vec3> {
    let pose = sora_pose(game);
    let m = pose.bones.as_ref()?.get(&bone)?;
    Some(pose.root.transform_point3(m.w_axis.truncate()))
}

/// A start request that names its anchor (Sora's own use [`FxRequest`]).
pub struct Placed {
    pub req: FxRequest,
    pub anchor: Anchor,
}

/// How an extension starts an element: its size, colour, place, bone, start
/// and end. The
/// default leaves the element as its PAX has it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Style {
    /// Times the element's own scale.
    pub scale: f32,
    /// Times every colour it draws (1.0 = as drawn; additive elements
    /// brighten above 1).
    pub tint: [f32; 4],
    /// Added to the element's own translation, in its bone's frame (scene
    /// axes: x right, y up, z forward).
    pub offset: [f32; 3],
    /// The bone code it starts on instead of its own; an element bound in
    /// its PAX follows that bone.
    pub bone: Option<i16>,
    /// Ticks before it starts, after its own start wait.
    pub delay: f32,
    /// Ticks after its start when it fades out (over a few event frames),
    /// if it is still running.
    pub life: Option<f32>,
    /// Whether its own sound plays.
    pub sound: bool,
}

impl Default for Style {
    fn default() -> Self {
        Style {
            scale: 1.,
            tint: [1.; 4],
            offset: [0.; 3],
            bone: None,
            delay: 0.,
            life: None,
            sound: true,
        }
    }
}

/// The fade of an element whose `Style::life` ran out (event frames).
const LIFE_FADE: f32 = 4.;
/// An object's effects fade with it (FUN_1402c4480's caller, event frames).
const OWNER_LEFT_FADE: f32 = 15.;

/// FUN_1401626f0's colour of a map element: the scene tint (0x80 = 1.0)
/// times DAT_1405a9c98 (1/128) in red, green and blue; alpha kept.
fn map_tint_colour(colour: &mut [f32; 4], tint: [u8; 3]) {
    for (c, &t) in colour.iter_mut().zip(&tint) {
        *c = f32::from(t) * (1. / 128.);
    }
}

/// FUN_1403f7040's latch (DAT_142ae7660): the scene tint turning black stops
/// the map's effects once (FUN_1401625f0: every live element of the map's
/// container hidden, FUN_1402bebb0), and turning from black restarts them
/// (FUN_140162460: shown again, FUN_1402bea70). Returns the change: Some(true)
/// to hide, Some(false) to show.
fn map_black_switch(latch: &mut bool, tint: [u8; 3]) -> Option<bool> {
    let black = tint == [0; 3];
    if black == *latch {
        return None;
    }
    *latch = black;
    Some(black)
}

/// A draw's colour times a look's tint.
fn tinted(c: [f32; 4], tint: [f32; 4]) -> [f32; 4] {
    std::array::from_fn(|i| c[i] * tint[i])
}

/// An instance's draws of one kind with its DPD, PDATA texture mask and
/// layer rank.
type Drawn<T> = (Arc<Dpd>, [u8; 16], i8, Vec<T>);

type ParsedModel = (OmdHeader, Vec<OmdMesh>);

/// A batch's vertices, kept between ticks.
type Batch = Vertices;

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct BatchKey {
    texture: Option<TexKey>,
    blend: Blend,
    repeat: bool,
    layer: i8,
}

struct Bind {
    bone: i16,
    /// The element's translation, rotation and scale.
    t: [f32; 3],
    r: [f32; 3],
    s: [f32; 3],
    flags: u32,
    /// Ticks left of its start wait.
    wait: f32,
}

struct Running {
    instance: Instance,
    dpd: Arc<Dpd>,
    bind: Option<Bind>,
    /// The other Sora whose object a bound element follows.
    rival: Option<u8>,
    owner: u8,
    /// Flag 0x20000 (FUN_1402c4da0): the element's own matrix under the
    /// camera's.
    camera: Option<Mat>,
    /// Flag 0x20 (FUN_1403c8000): the motion it ends with, with how it ends.
    motion: Option<(u64, Action)>,
    end: MotionEnd,
    /// The element, when it follows the room enemy's object.
    enemy_element: Option<object_effect::Element>,
    /// The battle actor an element follows, with the element.
    actor_element: Option<(u64, object_effect::Element)>,
    /// The party member an element follows, with the element.
    member_element: Option<(usize, object_effect::Element)>,
    /// The weapon slot and BonePos pair a swing trail follows on that
    /// slot's blade bone.
    trail: Option<(usize, object_effect::BonePos)>,
    /// The background group a map element belongs to.
    group: Option<u8>,
    /// The element's sound, stopped with the element (map beds loop).
    sound_id: Option<u32>,
    /// Its sound whatever the element, for a cleanup to know it is held.
    own_sound: Option<u32>,
    /// The serial it holds in the hit-effect ring (0 = none).
    spark: u64,
    /// The Wisdom bullet it follows, with the element's scale.
    bullet: Option<(u64, [f32; 3])>,
    /// The element's sound (sound > 0) and the ticks until it plays: it
    /// starts with the element, after its start wait.
    sound: Option<u32>,
    sound_wait: f32,
    /// The sound once it plays: its request follows the element's place
    /// every frame (FUN_1402c58f0 -> FUN_1401deee0).
    followed: Option<u32>,
    /// A look's tint ([1; 4] for the element as drawn).
    tint: [f32; 4],
    /// Ticks until a look's element fades.
    life: Option<f32>,
    /// A look's element: the tick it started (its end is logged).
    styled: Option<u64>,
    /// +0xc bit 23 (FUN_1402bebb0): not drawn (FUN_1402bd830 skips it).
    hidden: bool,
}

/// What ending an element with its motion does (FUN_1402c7300): flag 0x80
/// ends its loop, flag 0x40 fades it over its own fade frames (PAX +5).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum MotionEnd {
    Release,
    Fade(f32),
    Stay,
}

impl MotionEnd {
    pub(super) fn of(element: &object_effect::Element) -> Self {
        Self::of_flags(element.flags, f32::from(element.fadeout_frame))
    }

    /// The same from the element's flags and fade frames.
    pub(super) fn of_flags(flags: u32, fade: f32) -> Self {
        if flags & 0x80 != 0 {
            Self::Release
        } else if flags & 0x40 != 0 {
            Self::Fade(fade)
        } else {
            Self::Stay
        }
    }
}

/// Odd layers behind everything, even layers in front, 0 by depth
/// (FUN_1402c2720 / FUN_1402c27a0, as the event presenter ranks them).
fn layer_rank(layer: u8) -> i8 {
    match layer {
        0 => 0,
        v if v % 2 == 1 => -((v as i8 + 1) / 2),
        v => (v / 2) as i8,
    }
}

/// Scene matrix into the test room's game space (scene = (x, −y, −z)).
fn to_game(m: Mat4) -> Mat {
    let flip = Mat4::from_diagonal(Vec4::new(1., -1., -1., 1.));
    (flip * m * flip).to_cols_array_2d()
}

#[derive(Resource, Default)]
pub struct DriveFx {
    common: Option<Arc<Dpd>>,
    /// `obj/PRIZE.mdlx`'s sprites for the prizes on the ground.
    prize: Option<(Arc<Dpd>, ::effect::prize::Prize)>,
    /// `obj/PRIZE_TT.mdlx`'s, for the Struggle's orbs (group = template).
    prize_tt: Option<(Arc<Dpd>, ::effect::prize::Prize)>,
    /// `obj/PRIZE_PO.mdlx`'s, for Balloon Bounce's prizes (group = kind).
    prize_po: Option<(Arc<Dpd>, ::effect::prize::Prize)>,
    running: Vec<Running>,
    rng: Rng,
    models: HashMap<(usize, i16), Option<ParsedModel>>,
    batches: HashMap<BatchKey, Batch>,
    dirty: bool,
    images: PageCache,
    materials: HashMap<BatchKey, Handle<EffectMaterial>>,
    missing: Vec<(usize, u16)>,
    meshes: EffectMeshes<BatchKey>,
    /// DPDs seen, for the texture lookup by key.
    dpds: Vec<Arc<Dpd>>,
    reported: Vec<u32>,
    /// DAT_142ae7660: the map's elements were stopped at a black tint.
    map_black: bool,
}

impl DriveFx {
    /// The pages this presenter made (the census).
    pub fn pages(&self) -> &PageCache {
        &self.images
    }

    /// How many of this presenter's things are alive (the census).
    pub fn count(&self) -> super::cleanup::FxCount {
        super::cleanup::FxCount {
            running: self.running.len(),
            spawned: self.meshes.shown(),
            models: self.models.len(),
            materials: self.materials.len(),
            pages: self.images.len(),
            dpds: self.dpds.len(),
            batches: self.batches.len(),
            parts: self.running.iter().map(|r| r.instance.live_parts()).sum(),
        }
    }

    /// A replaced object's effects fade with it: only that Sora's.
    fn fade_owner(&mut self, sora: Option<u8>, owner: u8) {
        for r in self
            .running
            .iter_mut()
            .filter(|r| r.owner == owner && r.rival == sora)
        {
            r.instance.fade_out(OWNER_LEFT_FADE);
        }
    }

    /// Ends the Soras' own elements (the map's and a save point's stay):
    /// over `frames` event frames, or at once for 0. Returns how many.
    /// `kept_form`: the elements of that kit bound to the room Sora stay too
    /// (a form going through a door).
    pub fn end_fighters(
        &mut self,
        frames: f32,
        sound_stops: &mut Vec<u32>,
        kept_form: Option<u8>,
    ) -> usize {
        let mut ended = 0;
        for r in self.running.iter_mut().filter(|r| {
            r.group.is_none()
                && r.owner != super::reaction_command::SAVE_PULSE
                && !(Some(r.owner) == kept_form && r.rival.is_none() && r.bind.is_some())
        }) {
            r.instance.release();
            r.instance.fade_out(frames);
            r.life = None;
            r.bullet = None;
            r.sound = None;
            if let Some(id) = r.sound_id.take() {
                sound_stops.push(id);
            }
            ended += 1;
        }
        ended
    }

    /// The sounds of the elements still going: the map's and the save
    /// point's loops, and a form's that went through a door.
    pub fn held_sounds(&self) -> Vec<u32> {
        self.running
            .iter()
            .filter(|r| !r.instance.is_released())
            .filter_map(|r| r.sound_id.or(r.own_sound))
            .collect()
    }

    /// Past the ceiling the oldest elements go, the map's last.
    fn cap_running(&mut self) -> usize {
        let over = self
            .running
            .len()
            .saturating_sub(super::cleanup::MAX_RUNNING);
        if over == 0 {
            return 0;
        }
        let mut left = over;
        self.running.retain(|r| {
            let go = left > 0 && r.group.is_none();
            left -= usize::from(go);
            !go
        });
        self.running.drain(..left);
        over
    }

    /// Drops what the caches keep for containers nothing else holds.
    pub fn release_unused(&mut self) -> super::cleanup::Released {
        let stale = super::cleanup::stale_dpds(&mut self.dpds);
        let mut out = super::cleanup::Released {
            dpds: stale.len(),
            ..Default::default()
        };
        if stale.is_empty() {
            return out;
        }
        out.pages = self.images.forget(&stale);
        let before = self.materials.len();
        self.materials
            .retain(|k, _| k.texture.is_none_or(|t| !stale.contains(&t.dpd)));
        out.materials = before - self.materials.len();
        self.meshes
            .retain(|k| k.texture.is_none_or(|t| !stale.contains(&t.dpd)));
        let before = self.models.len();
        self.models.retain(|k, _| !stale.contains(&k.0));
        out.models = before - self.models.len();
        self.missing.retain(|m| !stale.contains(&m.0));
        out
    }

    /// The running elements by owner kit (0xff the system's).
    pub fn owners(&self) -> std::collections::BTreeMap<u8, usize> {
        let mut out = std::collections::BTreeMap::new();
        for r in &self.running {
            *out.entry(r.owner).or_default() += 1;
        }
        out
    }

    pub fn new(
        common: Option<Dpd>,
        prize: Option<Arc<Pax>>,
        prize_tt: Option<Arc<Pax>>,
        prize_po: Option<Arc<Pax>>,
    ) -> Self {
        let sprites = |pax: Arc<Pax>| {
            let dpd = pax.dpds.first()?.clone();
            let sprites = ::effect::prize::Prize::new(&dpd)?;
            Some((dpd, sprites))
        };
        let prize = prize.and_then(sprites);
        let prize_tt = prize_tt.and_then(sprites);
        let prize_po = prize_po.and_then(sprites);
        DriveFx {
            common: common.map(Arc::new),
            dpds: prize
                .iter()
                .chain(&prize_tt)
                .chain(&prize_po)
                .map(|(d, _)| d.clone())
                .collect(),
            prize,
            prize_tt,
            prize_po,
            ..Default::default()
        }
    }
}

/// A weapon slot's blade bone in Sora's model space and the Keyblade's reach
/// along it (FUN_1403d7600 → FUN_1403b5d40: the bone of the weapon's first
/// enabled shape of kind 15, bone 2, returning that shape's x), or `None`
/// without the weapon's own motion.
pub fn slot_pose(cp: &ClipPoses, frame: usize, slot: usize) -> Option<(Mat4, f32)> {
    let (hands, blades) = if slot == 0 {
        (&cp.weapon, &cp.blade)
    } else {
        (&cp.weapon2, &cp.blade2)
    };
    let hand = *hands.get(frame.min(hands.len().checked_sub(1)?))?;
    let blade = *blades.get(frame.min(blades.len().checked_sub(1)?))?;
    Some((hand * blade, cp.blade_reach[slot]))
}

/// Sora this frame: his scene-space object matrix, the bone matrices, each
/// weapon slot's blade bone and reach (model space), the hand holding slot 0
/// and his current motion.
pub struct SoraPose {
    root: Mat4,
    bones: Option<super::BoneMatrices>,
    slots: [Option<(Mat4, f32)>; 2],
    hand: Option<Mat4>,
    motion: (u64, Action),
    /// Bone codes 0x4001 / 0x4009 (FUN_1403b50f0): the centres of Sora's
    /// first type-1 and type-9 collision entries, above his origin.
    body_lift: f32,
    heal_lift: f32,
}

/// Each rival's pose (his state swapped in for a moment).
fn rival_poses(game: &mut Game) -> Vec<(u8, SoraPose)> {
    let mut out = Vec::new();
    let mut rivals = std::mem::take(&mut game.rivals);
    for r in &mut rivals {
        super::rival::swap(game, r);
        out.push((r.slot, sora_pose(game)));
        super::rival::swap(game, r);
    }
    game.rivals = rivals;
    out
}

pub fn sora_pose(game: &Game) -> SoraPose {
    let p = game.sora.player.position;
    let root = Mat4::from_rotation_translation(
        Quat::from_rotation_y(game.sora.player.yaw),
        Vec3::from_array(p),
    );
    let clip = game.poses.get(&game.sora.player.pose_key());
    let frame = game.sora.player.motion_frame(&game.clips) as usize;
    let cp = clip.and_then(|&c| game.clip_poses.get(c));
    let bones = cp
        .and_then(|c| c.body.get(frame.min(c.body.len().saturating_sub(1))))
        .cloned();
    let slots = cp.map_or([None, None], |c| {
        [slot_pose(c, frame, 0), slot_pose(c, frame, 1)]
    });
    let hand = cp.and_then(|c| {
        c.weapon
            .get(frame.min(c.weapon.len().checked_sub(1)?))
            .copied()
    });
    let (body_lift, heal_lift) = game
        .magic
        .as_ref()
        .map_or((85., 105.), |m| (m.src.body_lift, m.src.heal_lift));
    SoraPose {
        root,
        bones,
        slots,
        hand,
        motion: (game.action_started, game.sora.player.action),
        body_lift,
        heal_lift,
    }
}

/// FUN_1402c49d0 for a bound element: the bone's matrix (the bone read
/// through FUN_1401a7af0 negates its y and z columns) or the object's.
/// FUN_1403b50f0's codes: 0x4003 / 0x4004 a weapon slot's blade tip,
/// 0x4005 / 0x4006 its blade bone, 0x4007 / 0x4008 the blade's middle (slot
/// 0 / 1); 0x4001 / 0x4009 the body centre and heal point above the
/// object (the collision entries' heights; [I] their bones are not posed);
/// 0x4000 and 0x4002 stay on the object.
/// A weapon code's matrix: the blade bone's axes at the reach (0x4003 /
/// 0x4004), half of it (0x4007 / 0x4008) or at the bone (0x4005 / 0x4006).
pub fn slot_matrix(bone: Mat4, reach: f32, code: i16) -> Mat4 {
    let along = match code {
        0x4003 | 0x4004 => reach,
        0x4007 | 0x4008 => reach * 0.5,
        _ => 0.,
    };
    let mut m = bone;
    m.w_axis = bone.transform_point3(Vec3::X * along).extend(1.);
    m
}

/// Axes without their scale.
fn unit_axes(m: &Mat) -> Mat {
    let mut out = *m;
    for axis in out.iter_mut().take(3) {
        let v = Vec3::new(axis[0], axis[1], axis[2]).normalize_or_zero();
        *axis = [v.x, v.y, v.z, axis[3]];
    }
    out
}

impl SoraPose {
    /// FUN_1403b50f0's matrix for a bone code, in the scene's space.
    fn matrix(&self, bone: i16) -> Mat4 {
        let flip = Mat4::from_diagonal(Vec4::new(1., -1., -1., 1.));
        let root = self.root;
        match bone {
            0x4003..=0x4008 => match self.slots[(bone - 0x4003) as usize % 2] {
                Some((m, reach)) => root * slot_matrix(m, reach, bone) * flip,
                None => root,
            },
            0x4001 => root * Mat4::from_translation(Vec3::new(0., self.body_lift, 0.)),
            0x4009 => root * Mat4::from_translation(Vec3::new(0., self.heal_lift, 0.)),
            b if !(0..0x4000).contains(&b) => root,
            b => match self.bones.as_ref().and_then(|m| m.get(&(b as usize))) {
                Some(m) => root * *m * flip,
                None => root,
            },
        }
    }

    /// `local` on a bone code (`trap_obj_apply_bone_matrix`, 1:83), both in
    /// the room's frame.
    pub fn point(&self, bone: i16, local: [f32; 3]) -> [f32; 3] {
        self.matrix(bone)
            .transform_point3(Vec3::from_array(local))
            .to_array()
    }

    /// Where the object he carries in his hand stands (FUN_1403b5b40 reads an
    /// attached object's world matrix, +0x70).
    pub fn hand_point(&self) -> Option<[f32; 3]> {
        let hand = self.hand?;
        Some(
            self.root
                .transform_point3(hand.w_axis.truncate())
                .to_array(),
        )
    }
}

fn bound_world(pose: &SoraPose, bind: &Bind) -> Mat {
    let m = pose.matrix(bind.bone);
    // FUN_1402c49d0: the position through the bone; the rotation with it
    // unless only its position binds (flag 4); the element's own scale unless
    // it keeps the bone's (flag 0x100).
    let bone = to_game(m);
    let [x, y, z] = bind.t;
    let o = ::effect::math::apply(&bone, [x, y, z, 1.]);
    if bind.flags & 4 != 0 {
        return ::effect::instance_matrix([o[0], o[1], o[2]], bind.r, bind.s);
    }
    let turn = if bind.flags & 0x100 != 0 {
        bone
    } else {
        unit_axes(&bone)
    };
    let mut world = ::effect::math::mul(&turn, &::effect::instance_matrix([0.; 3], bind.r, bind.s));
    world[3] = [o[0], o[1], o[2], 1.];
    world
}

/// One tick: start the queued elements, follow Sora, step every instance
/// and batch what it drew.
pub fn tick(
    mut game: ResMut<Game>,
    rig: Res<CameraRig>,
    mut fx: ResMut<DriveFx>,
    mut sparks: ResMut<super::SparkRing>,
    mut area: Option<ResMut<AreaRes>>,
    projection: Query<&Projection, CameraOnly>,
) {
    let view = game_view(rig.camera.eye, rig.camera.look_at);
    let hidden = map_visibility(&rig, &view, area.as_deref(), projection.single().ok());
    let mut held = 0usize;
    let view_inverse = Mat4::from_cols_array_2d(&view).inverse();
    let camera_matrix = view_inverse.to_cols_array_2d();
    let mut requests: Vec<(Placed, Style)> = std::mem::take(&mut game.fx_queue)
        .into_iter()
        .map(|p| (p, Style::default()))
        .collect();
    requests.append(&mut game.fx_styled);
    // Objects replaced this tick: the Sora (None the room's) and the kit.
    let mut swapped: Vec<(Option<u8>, u8)> = Vec::new();
    if let Some(d) = game.drive.as_mut() {
        requests.extend(std::mem::take(&mut d.fx_requests).into_iter().map(|req| {
            (
                Placed {
                    req,
                    anchor: Anchor::Sora,
                },
                Style::default(),
            )
        }));
        swapped.extend(d.fx_owner_left.take().map(|old| (None, old)));
    }
    for r in &mut game.rivals {
        let old = r.own.drive.as_mut().and_then(|d| d.fx_owner_left.take());
        swapped.extend(old.map(|old| (Some(r.slot), old)));
    }
    // A Sora who left takes his effects with him.
    {
        let rivals = &game.rivals;
        fx.running
            .retain(|r| r.rival.is_none_or(|s| rivals.iter().any(|o| o.slot == s)));
    }
    let enemy_at = game
        .enemy
        .as_ref()
        .map(|rt| (rt.enemy.position, rt.enemy.yaw));
    // Effects an owner ends (the weapon trail's window closing: FUN_1402be8e0
    // sets the instance's end flag, a looping effect then drains).
    for owner in std::mem::take(&mut game.fx_release) {
        for r in fx.running.iter_mut().filter(|r| r.owner == owner) {
            r.instance.release();
            // The save point's loop (se000 #29) ends with its element.
            if let Some(id) = r.sound_id.take() {
                game.sound_stops.push(id);
            }
        }
    }
    // Effects an owner fades out (a victim element replaced by the next,
    // FUN_1402be6a0); a new one asked for this tick starts after this.
    for (owner, frames) in std::mem::take(&mut game.fx_fade) {
        for r in fx.running.iter_mut().filter(|r| r.owner == owner) {
            r.instance.fade_out(frames);
        }
    }
    // A Wisdom bullet's element: killed with a hit, faded over 8 frames when
    // its life runs out (`effect_fadeout(fx, 8.0, 0)`).
    let mut ends = game
        .drive
        .as_mut()
        .map(|d| std::mem::take(&mut d.bullet_ends))
        .unwrap_or_default();
    for r in &mut game.rivals {
        if let Some(d) = r.own.drive.as_mut() {
            ends.append(&mut d.bullet_ends);
        }
    }
    for (key, faded) in ends {
        if faded {
            for r in fx
                .running
                .iter_mut()
                .filter(|r| r.bullet.is_some_and(|b| b.0 == key))
            {
                r.instance.fade_out(8.);
                r.bullet = None;
            }
        } else {
            fx.running.retain(|r| r.bullet.is_none_or(|b| b.0 != key));
        }
    }
    // Pearl's orbs: faded over 16 frames as their life runs out
    // (`effect_fadeout(fx, 16.0, 0)`), ended with the effect.
    let pearl_ends = game
        .mickey
        .as_mut()
        .map(|m| std::mem::take(&mut m.pearl_ends))
        .unwrap_or_default();
    for (key, fade) in pearl_ends {
        match fade {
            Some(frames) => {
                for r in fx
                    .running
                    .iter_mut()
                    .filter(|r| r.bullet.is_some_and(|b| b.0 == key))
                {
                    r.instance.fade_out(frames);
                }
            }
            None => fx.running.retain(|r| r.bullet.is_none_or(|b| b.0 != key)),
        }
    }
    // Effects displaced from the hit-effect ring fade out over four frames.
    for serial in std::mem::take(&mut sparks.fade_fx) {
        for r in fx.running.iter_mut().filter(|r| r.spark == serial) {
            r.instance.fade_out(super::SPARK_FADE);
            let tick = game.tick;
            game.event(serde_json::json!({"event":"spark_fade","tick":tick,"kind":"enemy_hit","serial":serial}));
        }
    }
    // Map elements leave with their background group (FUN_1402c65a0).
    for group in std::mem::take(&mut game.fx_clear_map) {
        for r in fx
            .running
            .iter()
            .filter(|r| r.group.is_some() && group.is_none_or(|g| r.group == Some(g)))
        {
            if let Some(id) = r.sound_id {
                game.sound_stops.push(id);
            }
        }
        fx.running
            .retain(|r| !(r.group.is_some() && group.is_none_or(|g| r.group == Some(g))));
    }
    let pose = sora_pose(&game);
    let rival_poses = rival_poses(&mut game);
    let mut sounds = Vec::new();
    let mut log = Vec::new();
    let tick = game.tick;
    // Waiting effect sounds count down one tick at a time, as the instance's
    // start wait does, and play when their element starts.
    for r in fx.running.iter_mut() {
        if let Some(id) = r.sound
            && r.sound_wait > 0.
        {
            r.sound_wait -= 1.;
            if r.sound_wait <= 0. {
                sounds.push((id, effect_point(&r.instance.world)));
                r.sound = None;
                r.followed = Some(id);
            }
        }
    }
    // An object's effects fade with it when it is replaced (the swap
    // re-points only elements with flag 0x200, FUN_1402c4480).
    for (sora, old) in swapped {
        fx.fade_owner(sora, old);
    }
    for (Placed { req, anchor }, style) in requests {
        let element = match anchor {
            Anchor::Map { index } => req.pax.elements.get(index),
            _ => req.pax.by_id(req.id),
        };
        let Some(element) = element else {
            continue;
        };
        let Some(dpx) = req.pax.effect(element.effect_number) else {
            continue;
        };
        // A look's offset is in scene axes; the element's frame is the
        // game's (y and z flipped).
        let t = element.translation;
        let o = style.offset;
        let t = [t[0] + o[0], t[1] - o[1], t[2] - o[2]];
        let scale = element.scale.map(|s| s * style.scale);
        let local = ::effect::instance_matrix(t, element.rotation, scale);
        let bone = style.bone.unwrap_or(element.bone);
        // A bound element waits one extra tick (DAT_1406239f8, 0.1).
        let wait = element.start_wait
            + style.delay
            + if element.flags & 1 != 0 && !matches!(anchor, Anchor::Map { .. }) {
                0.1
            } else {
                0.
            };
        let binding = Bind {
            bone,
            t,
            r: element.rotation,
            s: scale,
            flags: element.flags,
            wait,
        };
        let mut enemy_element = None;
        let mut actor_element = None;
        let mut member_element = None;
        let mut bullet = None;
        let mut rival = None;
        let mut camera = None;
        let mut motion = None;
        let (bind, world) = match anchor {
            Anchor::Sora | Anchor::Rival(_) => {
                let pose = match anchor {
                    Anchor::Rival(slot) => {
                        rival = Some(slot);
                        match rival_poses.iter().find(|p| p.0 == slot) {
                            Some((_, p)) => p,
                            None => continue,
                        }
                    }
                    _ => &pose,
                };
                motion = (element.flags & 0x21 == 0x21).then_some(pose.motion);
                if element.flags & 0x20000 != 0 {
                    camera = Some(local);
                    (None, ::effect::math::mul(&camera_matrix, &local))
                } else if element.flags & 1 != 0 {
                    let world = bound_world(pose, &binding);
                    (Some(binding), world)
                } else if style.bone.is_some() {
                    // A look's bone places an unbound element where it
                    // starts.
                    (None, bound_world(pose, &binding))
                } else {
                    (None, ::effect::math::mul(&to_game(pose.root), &local))
                }
            }
            Anchor::Map { .. } => (None, local),
            Anchor::Weapon(_) => (None, ::effect::math::IDENTITY),
            Anchor::RivalWeapon(slot, _) => {
                rival = Some(slot);
                (None, ::effect::math::IDENTITY)
            }
            Anchor::Actor(id) => {
                let Some(&(position, yaw)) = game.actor_poses.get(&id) else {
                    continue;
                };
                let position = position.to_array();
                if element.flags & 1 != 0 {
                    actor_element = Some((id, element.clone()));
                    (None, super::bound_world(position, yaw, element))
                } else {
                    (
                        None,
                        ::effect::math::mul(
                            &::effect::instance_matrix(to_world(position), [0., -yaw, 0.], [1.; 3]),
                            &local,
                        ),
                    )
                }
            }
            Anchor::World { at, pitch, yaw } => (
                None,
                ::effect::instance_matrix(to_world(at.to_array()), [pitch, yaw, 0.], scale),
            ),
            Anchor::Bullet(key) => {
                let Some((pos, dir)) = bullet_at(&game, key) else {
                    continue;
                };
                bullet = Some((key, scale));
                (None, aimed(pos, dir, scale))
            }
            Anchor::Member(i) => {
                let Some(m) = game.party.get(i) else {
                    continue;
                };
                let (position, yaw) = (m.follower.position, m.follower.yaw);
                if element.flags & 1 != 0 {
                    member_element = Some((i, element.clone()));
                    (None, super::bound_world(position, yaw, element))
                } else {
                    (
                        None,
                        ::effect::math::mul(
                            &::effect::instance_matrix(to_world(position), [0., -yaw, 0.], [1.; 3]),
                            &local,
                        ),
                    )
                }
            }
            Anchor::Enemy => {
                let Some((position, yaw)) = enemy_at else {
                    continue;
                };
                if element.flags & 1 != 0 {
                    enemy_element = Some(element.clone());
                    (None, super::bound_world(position, yaw, element))
                } else {
                    (
                        None,
                        ::effect::math::mul(
                            &::effect::instance_matrix(to_world(position), [0., -yaw, 0.], [1.; 3]),
                            &local,
                        ),
                    )
                }
            }
        };
        let dpd = req.pax.dpds[dpx.dpd].clone();
        // A sound plays only for sound > 0 (the element's SE id), at the
        // element's start: now when it has no wait.
        let sound = (element.sound > 0 && style.sound).then_some(element.sound as u32);
        if let Some(id) = sound
            && wait <= 0.
        {
            sounds.push((id, effect_point(&world)));
        }
        log.push(serde_json::json!({"event":"drive_effect","tick":tick,"element":req.id,
            "owner":req.owner,"bone":element.bone,"flags":element.flags,"dpd":dpx.dpd,"pdata":dpx.pdata}));
        if let Some(instance) = Instance::new(dpd.clone(), dpx.pdata, world, wait) {
            if !fx.dpds.iter().any(|x| Arc::ptr_eq(x, &dpd)) {
                fx.dpds.push(dpd.clone());
            }
            // An attacker's hit spark is one of the eight most recent
            // (FUN_1403d9be0).
            let spark = if req.owner == super::ENEMY_HIT_OWNER {
                sparks.register()
            } else {
                0
            };
            fx.running.push(Running {
                instance,
                dpd,
                bind,
                rival,
                spark,
                owner: req.owner,
                camera,
                motion,
                end: MotionEnd::of(element),
                enemy_element,
                actor_element,
                member_element,
                bullet,
                trail: match anchor {
                    Anchor::Weapon(slot) | Anchor::RivalWeapon(_, slot)
                        if element.flags & 0x10000 != 0 =>
                    {
                        Some((slot, element.bone_pos))
                    }
                    _ => None,
                },
                group: matches!(anchor, Anchor::Map { .. }).then_some(element.group),
                sound_id: sound.filter(|_| {
                    matches!(anchor, Anchor::Map { .. })
                        || req.owner == super::reaction_command::SAVE_PULSE
                }),
                own_sound: sound,
                sound: sound.filter(|_| wait > 0.),
                sound_wait: wait,
                followed: sound.filter(|_| wait <= 0.),
                tint: style.tint,
                life: style.life.map(|l| l + wait),
                styled: style.life.map(|_| tick),
                hidden: false,
            });
        }
    }
    let evicted = fx.cap_running();
    if evicted > 0 {
        game.event(
            serde_json::json!({"event":"effect_ceiling","tick":tick,"kind":"drive",
            "evicted":evicted}),
        );
    }
    // FUN_1402c58f0 -> FUN_1401de150: the element's sound is a request
    // at the instance's place (FUN_1402be970).
    for (s, at) in sounds {
        game.sound_at.push((s, "drive_effect_se", at));
    }
    for v in log {
        game.event(v);
    }
    let pose = sora_pose(&game);
    let fx = &mut *fx;
    clear_batches(&mut fx.batches);
    fx.dirty = true;
    let mut quads: Vec<Drawn<Quad>> = Vec::new();
    let mut draws: Vec<Drawn<ModelDraw>> = Vec::new();
    let mut triangles: Vec<(i8, Vec<::effect::Triangle>)> = Vec::new();
    let mut unsupported = Vec::new();
    // The rivals' trails' points (each rival's state swapped in).
    let mut rival_trails = Vec::new();
    let mut rivals = std::mem::take(&mut game.rivals);
    for rv in &mut rivals {
        super::rival::swap(&mut game, rv);
        for (i, r) in fx.running.iter().enumerate() {
            if r.rival == Some(rv.slot)
                && let Some((slot, bone)) = &r.trail
            {
                rival_trails.push((i, super::weapon_trail::points(&game, bone, *slot)));
            }
        }
        super::rival::swap(&mut game, rv);
    }
    game.rivals = rivals;
    let black_switch = map_black_switch(&mut fx.map_black, game.scene_tint);
    if let Some(hidden) = black_switch {
        game.event(serde_json::json!({"event":"map_fx_black","tick":tick,"hidden":hidden}));
    }
    for (i, r) in fx.running.iter_mut().enumerate() {
        let own = match r.rival {
            Some(slot) => rival_poses.iter().find(|p| p.0 == slot).map(|p| &p.1),
            None => Some(&pose),
        };
        if let (Some(b), Some(own)) = (r.bind.as_mut(), own) {
            // FUN_1402c58f0: flag 2 binds only until the start wait has
            // passed; the element then stays where it was.
            if b.flags & 2 == 0 || b.wait > 0. {
                r.instance.world = bound_world(own, b);
            }
            b.wait -= 1.;
        }
        if let Some(local) = &r.camera {
            r.instance.world = ::effect::math::mul(&camera_matrix, local);
        }
        // FUN_1403c7300 marks a motion's elements when the next motion starts
        // (+0xc bit 25); FUN_1402c58f0 → FUN_1402c7300 ends them.
        if let (Some(started), Some(own)) = (r.motion, own)
            && started != own.motion
        {
            r.motion = None;
            match r.end {
                MotionEnd::Release => r.instance.release(),
                MotionEnd::Fade(frames) => r.instance.fade_out(frames),
                MotionEnd::Stay => {}
            }
        }
        // Flag 0x800 (FUN_1402c58f0): the alpha of what it is bound to: a
        // weapon slot's, none when it is not there, or Sora's fade.
        let faded = match r.bind.as_ref().filter(|b| b.flags & 0x800 != 0) {
            Some(b) if (0x4003..=0x4008).contains(&b.bone) => own
                .is_some_and(|o| o.slots[(b.bone - 0x4003) as usize % 2].is_none())
                .then_some(0.),
            Some(_) if r.rival.is_none() => Some(rig.fade.value),
            _ => None,
        };
        if let Some((id, element)) = &r.actor_element
            && let Some(&(position, yaw)) = game.actor_poses.get(id)
        {
            r.instance.world = super::bound_world(position.to_array(), yaw, element);
        }
        if let Some((i, element)) = &r.member_element
            && let Some(m) = game.party.get(*i)
        {
            r.instance.world = super::bound_world(m.follower.position, m.follower.yaw, element);
        }
        if let (Some(element), Some((position, yaw))) = (&r.enemy_element, enemy_at) {
            r.instance.world = super::bound_world(position, yaw, element);
        }
        if let Some((slot, bone)) = &r.trail {
            r.instance.trail = match r.rival {
                None => super::weapon_trail::points(&game, bone, *slot),
                Some(_) => rival_trails.iter().find(|t| t.0 == i).and_then(|t| t.1),
            };
        }
        if let Some((key, scale)) = r.bullet
            && let Some((pos, dir)) = bullet_at(&game, key)
        {
            r.instance.world = aimed(pos, dir, scale);
        }
        if let Some(left) = r.life.as_mut() {
            *left -= 1.;
            if *left <= 0. {
                r.life = None;
                r.instance.fade_out(LIFE_FADE);
            }
        }
        // FUN_1402c58f0: a playing sound moves with its element
        // (FUN_1401deee0), or is muted for the frame while the element is
        // not drawn (+0xc bit 23, FUN_1402be7b0 -> FUN_1401df020): the map's
        // elements at a black tint.
        if let Some(id) = r.followed {
            if r.hidden {
                game.sound_mute.push(id);
            } else {
                game.sound_follow
                    .push((id, effect_point(&r.instance.world)));
            }
        }
        // The crowd of lasers' lists, in the scene's frame (FUN_1402bebf0).
        let laser = r.owner.wrapping_sub(super::LASER_FX);
        let shown = game
            .laser_show
            .as_ref()
            .filter(|_| laser < 4)
            .map(|(actor, _, crowd)| {
                r.instance.user = laser_lists(crowd, laser);
                super::enemy_script::LaserLooks {
                    actor: *actor,
                    beams: crowd.beams.iter().map(|b| b.look()).collect(),
                    marks: [&crowd.struck, &crowd.reflected, &crowd.gone]
                        .map(|l| l.iter().map(|m| m.look).collect()),
                }
            });
        if laser < 4 && shown.is_none() {
            // The crowd is gone: its lists with it.
            r.instance.user = ::effect::UserLists::default();
        }
        // FUN_1403f7040 → FUN_1401626f0, every frame: each live element of
        // the map's container (DAT_140abcc08) takes the scene tint as its
        // instance colour (+0x30; x DAT_1405a9c98 = 1/128), alpha untouched.
        if r.group.is_some() {
            map_tint_colour(&mut r.instance.colour, game.scene_tint);
            if let Some(hide) = black_switch {
                r.hidden = hide;
            }
        }
        // FUN_1402bd190 → FUN_1401702c0: the map's elements are held still
        // while off screen or behind the map's occluders (viewClipStop).
        if r.group.is_some()
            && let Some((clip, frusta)) = &hidden
        {
            r.instance.occluded = ::effect::occlusion::occluded(clip, frusta, &r.instance.bounds());
            if r.instance.occluded && r.instance.view_clip_stop() {
                held += 1;
            }
        }
        let mut q = r.instance.frame(&view, &mut fx.rng);
        if let Some(fresh) = shown {
            let looks = game.laser_looks.get_or_insert(fresh);
            let user = std::mem::take(&mut r.instance.user);
            match laser {
                0 => looks.beams = user.segments.iter().map(|s| s.look).collect(),
                k => looks.marks[k as usize - 1] = user.points.iter().map(|p| p.look).collect(),
            }
        }
        let tint = faded.map_or(r.tint, |a| {
            let t = r.tint;
            [t[0], t[1], t[2], t[3] * a]
        });
        if tint != [1.; 4] {
            for quad in &mut q {
                quad.colour = tinted(quad.colour, tint);
                if let Some(c) = quad.corner_colours.as_mut() {
                    *c = c.map(|c| tinted(c, tint));
                }
            }
            let byte = |c: [u8; 4]| -> [u8; 4] {
                std::array::from_fn(|i| (f32::from(c[i]) * tint[i]).clamp(0., 255.) as u8)
            };
            for m in &mut r.instance.model_draws {
                m.rgba = byte(m.rgba);
            }
            for t in &mut r.instance.triangles {
                t.colours = t.colours.map(byte);
            }
        }
        for &k in &r.instance.unsupported {
            if !fx.reported.contains(&k) {
                fx.reported.push(k);
                unsupported.push(k);
            }
        }
        // A program this translation lacks: stepped, not shown; a hidden
        // element is stepped and not drawn either (FUN_1402bd830).
        let complete = r.instance.unsupported.is_empty() && !r.hidden;
        let d = std::mem::take(&mut r.instance.model_draws);
        let layer = layer_rank(r.instance.layer());
        let mask = r.instance.use_texture();
        if complete && !q.is_empty() {
            quads.push((r.dpd.clone(), mask, layer, q));
        }
        if complete && !d.is_empty() {
            draws.push((r.dpd.clone(), mask, layer, d));
        }
        let t = std::mem::take(&mut r.instance.triangles);
        if complete && !t.is_empty() {
            triangles.push((layer, t));
        }
    }
    if tick.is_multiple_of(60)
        && let Some((_, frusta)) = &hidden
    {
        let map = fx.running.iter().filter(|r| r.group.is_some()).count();
        if map > 0 {
            game.event(serde_json::json!({"event":"map_fx_visibility","tick":tick,
                "map_effects":map,"held":held,"occluders":frusta.len()}));
        }
    }
    let ended: Vec<(u16, u64)> = fx
        .running
        .iter()
        .filter(|r| r.instance.finished())
        .filter_map(|r| r.styled.map(|t| (r.owner.into(), tick - t)))
        .collect();
    for (owner, age) in ended {
        game.event(
            serde_json::json!({"event":"look_layer_end","tick":tick,"owner":owner,"age":age}),
        );
    }
    fx.running.retain(|r| !r.instance.finished());
    for (slot, owner) in super::weapon_trail::OWNERS.into_iter().enumerate() {
        game.trail_live[slot] = fx
            .running
            .iter()
            .any(|r| r.owner == owner && !r.instance.is_released());
    }
    for rv in &mut game.rivals {
        for slot in 0..2 {
            let owner = super::weapon_trail::owner(Some(rv.slot), slot);
            rv.own.trail_live[slot] = fx
                .running
                .iter()
                .any(|r| r.owner == owner && !r.instance.is_released());
        }
    }
    // The prizes on the ground (obj/PRIZE.mdlx, program 203): billboards at
    // each prize's centre.
    if let (Some((dpd, prize)), Some(rt)) = (&fx.prize, game.enemy.as_ref()) {
        let mut list = Vec::new();
        let store = super::enemy_script::fighters_teamwork();
        let team = store.lock();
        let medals = team
            .iter()
            .flat_map(|t| t.medals.prizes.iter().map(|m| &m.orb));
        for orb in rt.orbs.iter().chain(medals) {
            let Some(frame) = prize.frame(orb.kind, orb.age, orb.seed) else {
                continue;
            };
            let centre = to_world([
                orb.position[0],
                orb.position[1] + player::enemy_prizes::centre_height(orb.kind),
                orb.position[2],
            ]);
            let v = ::effect::math::apply(&view, [centre[0], centre[1], centre[2], 1.]);
            list.extend(prize.quads(dpd, orb.kind, frame, [v[0], v[1], v[2]], 0x80));
        }
        if !list.is_empty() {
            quads.push((dpd.clone(), [0xff; 16], 0, list));
        }
    }
    // Balloon Bounce's thrown prizes (obj/PRIZE_PO.mdlx): group = the kind
    // (+0x14, the descriptor's first byte), at the prize's place, already in
    // game space (pooh_room.rs).
    if let Some((dpd, prize)) = &fx.prize_po {
        let mut list = Vec::new();
        for (kind, at, age, alpha) in super::pooh_room::prizes() {
            let Some(frame) = prize.frame(kind, age, 0.) else {
                continue;
            };
            let v = ::effect::math::apply(&view, [at[0], at[1], at[2], 1.]);
            list.extend(prize.quads(dpd, kind, frame, [v[0], v[1], v[2]], alpha));
        }
        if !list.is_empty() {
            let (tick, n) = (game.tick, list.len());
            if tick.is_multiple_of(10) {
                game.event(
                    serde_json::json!({"event":"balloon_bounce_prizes_drawn","tick":tick,
                    "quads":n}),
                );
            }
            quads.push((dpd.clone(), [0xff; 16], 0, list));
        }
    }
    // The Struggle's orbs (obj/PRIZE_TT.mdlx): group = the orb's template,
    // at its pickup centre.
    if let Some((dpd, prize)) = &fx.prize_tt
        && !game.struggle_orbs.is_empty()
    {
        let mut list = Vec::new();
        for s in &game.struggle_orbs {
            let Some(frame) = prize.frame(s.template, s.orb.age, s.orb.seed) else {
                continue;
            };
            let centre = to_world([
                s.orb.position[0],
                s.orb.position[1] + super::struggle_orbs::CENTRE,
                s.orb.position[2],
            ]);
            let v = ::effect::math::apply(&view, [centre[0], centre[1], centre[2], 1.]);
            list.extend(prize.quads(dpd, s.template, frame, [v[0], v[1], v[2]], 0x80));
        }
        if !list.is_empty() {
            let (tick, n) = (game.tick, list.len());
            if tick.is_multiple_of(30) {
                game.event(
                    serde_json::json!({"event":"struggle_orbs_drawn","tick":tick,
                    "quads":n}),
                );
            }
            quads.push((dpd.clone(), [0xff; 16], 0, list));
        }
    }
    // The area's crowds (crate::crowds): each pool's records are points of
    // its object's own program 203 groups (FUN_140412450 → FUN_1404d7ed0),
    // drawn as the shots below are.
    if let Some(area) = area.as_mut() {
        let started = std::time::Instant::now();
        let mut drawn = 0;
        for c in &mut area.current.crowds {
            let (Some(dpd), Some(sprites)) = (c.dpd.clone(), c.sprites.clone()) else {
                continue;
            };
            if !fx.dpds.iter().any(|x| Arc::ptr_eq(x, &dpd)) {
                fx.dpds.push(dpd.clone());
            }
            let mut list = Vec::new();
            for m in &mut c.members {
                if m.alpha == 0 {
                    continue;
                }
                let Some((frame, next)) = sprites.point_frame(m.sprite, m.frame, fx.rng.unit())
                else {
                    continue;
                };
                m.frame = next;
                // Members are in the game's own frame, as the view is.
                let centre = m.position;
                let v = ::effect::math::apply(&view, [centre[0], centre[1], centre[2], 1.]);
                list.extend(sprites.quads(&dpd, m.sprite, frame, [v[0], v[1], v[2]], m.alpha));
            }
            drawn += list.len();
            if !list.is_empty() {
                quads.push((dpd, [0xff; 16], 0, list));
            }
        }
        if drawn > 0 && (tick.is_multiple_of(60) || game.crowd_tour) {
            let micros = started.elapsed().as_micros() as u64;
            game.event(serde_json::json!({"event":"crowd_draw","tick":tick,
                "quads":drawn,"micros":micros}));
        }
    }
    // A limit's shot pool (Trinity Limit: FUN_140541a00 on object 0x5c3,
    // PRIZE): FUN_140411b90 hands the records' points to the same program
    // 203 draw (FUN_1404d7ed0), which skips a point of alpha 0 and steps its
    // flip-book frame.
    if let (Some((dpd, prize)), Some(run)) = (&fx.prize, game.party_limit.as_mut()) {
        let mut list = Vec::new();
        for p in run.shot_points() {
            if p.alpha == 0 {
                continue;
            }
            let Some((frame, next)) = prize.point_frame(p.group, p.frame, fx.rng.unit()) else {
                continue;
            };
            run.set_shot_frame(p.base, next);
            let centre = to_world(p.position);
            let v = ::effect::math::apply(&view, [centre[0], centre[1], centre[2], 1.]);
            list.extend(prize.quads(dpd, p.group, frame, [v[0], v[1], v[2]], p.alpha));
        }
        if !list.is_empty() {
            quads.push((dpd.clone(), [0xff; 16], 0, list));
        }
    }
    visual::refraction::publish(
        visual::refraction::Host::Drive,
        visual::refraction::room_scene(&view),
        fx.running.iter().map(|r| &r.instance),
    );
    for k in unsupported {
        game.event(serde_json::json!({"event":"drive_effect_unsupported","tick":tick,"program":k}));
    }
    let scene = |p: [f32; 3]| {
        from_world(
            view_inverse
                .transform_point3(Vec3::from_array(p))
                .to_array(),
        )
        .to_array()
    };
    for (dpd, mask, layer, list) in quads {
        for q in list {
            let Some(key) = TexKey::pick(&dpd, &mask, fx.common.as_ref(), q.tex0) else {
                report_missing(
                    &mut fx.missing,
                    Arc::as_ptr(&dpd) as usize,
                    q.tex0,
                    "drive sprite",
                );
                continue;
            };
            let size = key.size();
            let blend = Blend::of(q.blend);
            let batch = fx
                .batches
                .entry(BatchKey {
                    texture: Some(key),
                    blend,
                    repeat: true,
                    layer,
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
    // KeTh lightning: untextured gouraud triangles (GS colour bytes, 0x80 =
    // 1.0).
    for (layer, list) in triangles {
        for t in list {
            let blend = Blend::of(t.blend);
            let batch = fx
                .batches
                .entry(BatchKey {
                    texture: None,
                    blend,
                    repeat: false,
                    layer,
                })
                .or_default();
            for i in 0..3 {
                let c = t.colours[i].map(|v| v as f32 / 128.);
                batch.positions.push(scene(t.corners[i]));
                batch.uvs.push([0.; 2]);
                batch.colors.push(c.map(|v| v.clamp(0., 1.99)));
            }
        }
    }
    for (dpd, mask, layer, list) in draws {
        for d in list {
            model(fx, &dpd, &mask, &d, layer, &scene);
        }
    }
}

/// An OMD model draw (pppDrawMdl3), as the event presenter batches it.
fn model(
    fx: &mut DriveFx,
    dpd: &Arc<Dpd>,
    mask: &[u8; 16],
    d: &ModelDraw,
    layer: i8,
    scene: &impl Fn([f32; 3]) -> [f32; 3],
) {
    // A depth-only draw writes no colour.
    if d.depth_only {
        return;
    }
    let DriveFx {
        models,
        batches,
        missing,
        common,
        ..
    } = fx;
    let cached = models
        .entry((Arc::as_ptr(dpd) as usize, d.model))
        .or_insert_with(|| {
            let m = dpd.models.get(&d.model)?;
            let header = object_effect::omd_header(&dpd.bytes, m.hdr).ok()?;
            let meshes = object_effect::omd_meshes(&dpd.bytes, m.hdr).ok()?;
            Some((header, meshes))
        });
    let Some((header, meshes)) = cached.as_ref() else {
        return;
    };
    let vertex = |i: u16| -> Option<[f32; 3]> {
        let v = match &d.vertices {
            Some(o) => o.get(i as usize).copied(),
            None => dpd.vertex(d.model, i),
        }?;
        let p = ::effect::math::apply(&d.a, [v[0] as f32, v[1] as f32, v[2] as f32, 1.]);
        Some(scene([p[0], p[1], p[2]]))
    };
    let blend = Blend::of(model_alpha(header.alpha, d.mode));
    let repeat = header.flags & 4 != 0;
    let part = d.rgba.map(|c| c as f32 / 128.);
    for mesh in meshes {
        let texture = if mesh.textured {
            let Some(t) = TexKey::pick(dpd, mask, common.as_ref(), mesh.tex0) else {
                report_missing(missing, Arc::as_ptr(dpd) as usize, mesh.tex0, "drive model");
                continue;
            };
            Some(t)
        } else {
            None
        };
        let shift = texture.map_or(4, |t| t.tw as u32 + 4).min(31);
        // The mesh's triangles follow the batch's earlier ones, as they did
        // when each mesh made its own batch first.
        let batch = batches
            .entry(BatchKey {
                texture,
                blend,
                repeat,
                layer,
            })
            .or_default();
        for t in &mesh.triangles {
            let [Some(a), Some(b), Some(c)] = t.index.map(vertex) else {
                continue;
            };
            for (k, point) in [a, b, c].iter().enumerate() {
                batch.positions.push(*point);
                let (u, v) = (t.uv[k][0] as i32, t.uv[k][1] as i32);
                let su = d.scroll[0] >> shift;
                let sv = d.scroll[1] >> (texture.map_or(4, |t| t.th as u32 + 4).min(31));
                batch.uvs.push([
                    u.wrapping_add(su) as f32 / 4096.,
                    v.wrapping_add(sv) as f32 / 4096.,
                ]);
                let c = t.colour[k];
                let out: [f32; 4] = std::array::from_fn(|i| {
                    ((c[i] as f32 / 255.) * part[i]).min(1.) * (255. / 128.)
                });
                batch.colors.push(out);
            }
        }
    }
}

fn image(fx: &mut DriveFx, key: TexKey, repeat: bool, images: &mut Assets<Image>) -> Handle<Image> {
    let (dpds, common) = (&fx.dpds, fx.common.as_ref());
    fx.images.image(key, repeat, images, || {
        dpds.iter()
            .chain(common)
            .find(|d| Arc::as_ptr(d) as usize == key.dpd)
            .map(|d| &**d)
    })
}

/// Rebuilds the effect meshes from this tick's batches.
pub fn present(
    mut commands: Commands,
    fx: Option<ResMut<DriveFx>>,
    scene: Option<Res<SceneRoot>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<EffectMaterial>>,
    mut images: ResMut<Assets<Image>>,
    mut seen: Query<&mut Visibility, With<EffectMesh>>,
) {
    let Some(mut fx) = fx else { return };
    if !fx.dirty {
        return;
    }
    fx.dirty = false;
    fx.meshes.begin();
    // (Kept, with their room, for the next tick.)
    let batches = std::mem::take(&mut fx.batches);
    for (&key, batch) in &batches {
        if batch.is_empty() || fx.meshes.shown() >= super::cleanup::MAX_EFFECT_ENTITIES {
            continue;
        }
        if fx.meshes.show(&key, batch, &mut meshes, &mut seen) {
            continue;
        }
        let material = match fx.materials.get(&key) {
            Some(m) => m.clone(),
            None => {
                let texture = key
                    .texture
                    .map(|t| image(&mut fx, t, key.repeat, &mut images));
                let m = materials.add(EffectMaterial::new(
                    key.blend,
                    texture,
                    key.layer as f32 * 500.,
                    true,
                ));
                fx.materials.insert(key, m.clone());
                m
            }
        };
        let parent = scene.as_ref().map(|s| s.0);
        fx.meshes
            .spawn(key, batch, material, parent, &mut commands, &mut meshes);
    }
    fx.batches = batches;
    fx.meshes.finish(&mut commands, &mut seen);
}

/// The list a crowd of lasers' element draws (0 the beams' segments, 1..3
/// the struck, reflected and gone marks), engine points turned to the
/// scene's frame.
fn laser_lists(crowd: &enemy::traps::laser::Crowd, list: u8) -> ::effect::UserLists {
    let scene = |v: [f32; 3]| [v[0], -v[1], -v[2]];
    let marks = match list {
        0 => {
            return ::effect::UserLists {
                points: Vec::new(),
                segments: crowd
                    .beams
                    .iter()
                    .map(|b| ::effect::UserSegment {
                        direction: scene(b.velocity),
                        at: scene(b.position),
                        look: b.look(),
                    })
                    .collect(),
            };
        }
        1 => &crowd.struck,
        2 => &crowd.reflected,
        _ => &crowd.gone,
    };
    ::effect::UserLists {
        points: marks
            .iter()
            .map(|m| ::effect::UserPoint {
                at: scene(m.at),
                look: m.look,
            })
            .collect(),
        segments: Vec::new(),
    }
}

/// An effect instance's place (FUN_1402be970 reads the instance matrix's
/// translation), in the scene space `Game::sound_at` takes.
pub fn effect_point(world: &::effect::math::Mat) -> [f32; 3] {
    [world[3][0], world[3][1], world[3][2]]
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f32::consts::FRAC_PI_2;

    fn running(owner: u8, rival: Option<u8>, group: Option<u8>) -> Running {
        let dpd = super::super::cleanup::tests::effect_dpd();
        Running {
            instance: Instance::new(dpd.clone(), 0, ::effect::math::IDENTITY, 0.).unwrap(),
            dpd,
            bind: None,
            rival,
            owner,
            enemy_element: None,
            actor_element: None,
            member_element: None,
            trail: None,
            group,
            sound_id: None,
            own_sound: None,
            spark: 0,
            bullet: None,
            sound: None,
            sound_wait: 0.,
            followed: None,
            tint: [1.; 4],
            life: None,
            styled: None,
            hidden: false,
            camera: None,
            motion: None,
            end: MotionEnd::Stay,
        }
    }

    /// Steps every element until `frames` game frames have passed, as the
    /// tick does, and drops the finished.
    fn step(fx: &mut DriveFx, frames: usize) {
        let mut rng = Rng::default();
        for _ in 0..frames {
            for r in &mut fx.running {
                r.instance.frame(&::effect::math::IDENTITY, &mut rng);
            }
            fx.running.retain(|r| !r.instance.finished());
        }
    }

    #[test]
    fn a_map_element_takes_the_scene_tint_and_keeps_its_alpha() {
        let mut c = [1., 1., 1., 0.25];
        map_tint_colour(&mut c, [0x80, 0x40, 0]);
        assert_eq!(c, [1., 0.5, 0., 0.25]);
        map_tint_colour(&mut c, [0xff, 0x80, 0x80]);
        assert_eq!(c, [255. / 128., 1., 1., 0.25]);
    }

    #[test]
    fn the_map_effects_stop_once_at_black_and_restart_once_after() {
        let mut latch = false;
        assert_eq!(map_black_switch(&mut latch, [0x80; 3]), None);
        assert_eq!(map_black_switch(&mut latch, [0, 0, 1]), None);
        assert_eq!(map_black_switch(&mut latch, [0; 3]), Some(true));
        assert_eq!(map_black_switch(&mut latch, [0; 3]), None);
        assert_eq!(map_black_switch(&mut latch, [0, 2, 0]), Some(false));
        assert_eq!(map_black_switch(&mut latch, [0x80; 3]), None);
    }

    #[test]
    fn a_form_s_effects_end_with_it_on_the_sora_who_left_it_only() {
        let mut fx = DriveFx::default();
        fx.running.push(running(forms_final(), None, None));
        fx.running.push(running(forms_final(), Some(1), None));
        fx.running.push(running(0xff, Some(1), None));
        fx.fade_owner(Some(1), forms_final());
        step(&mut fx, 40);
        let left: Vec<_> = fx.running.iter().map(|r| (r.owner, r.rival)).collect();
        assert_eq!(left, [(forms_final(), None), (0xff, Some(1))]);
    }

    fn forms_final() -> u8 {
        player::forms::FINAL
    }

    #[test]
    fn a_round_s_end_ends_every_sora_s_effects_and_keeps_the_map_s() {
        let mut fx = DriveFx::default();
        fx.running.push(running(forms_final(), None, None));
        fx.running.push(running(forms_final(), Some(1), None));
        fx.running.push(running(0xff, Some(1), None));
        fx.running.push(running(0xfd, None, Some(3)));
        let mut stops = Vec::new();
        assert_eq!(fx.end_fighters(8., &mut stops, None), 3);
        step(&mut fx, 20);
        let left: Vec<_> = fx.running.iter().map(|r| r.group).collect();
        assert_eq!(left, [Some(3)]);
    }

    #[test]
    fn a_door_keeps_the_form_s_bound_effects_and_ends_the_rest() {
        let bound = |owner, rival| {
            let mut r = running(owner, rival, None);
            r.bind = Some(bind(0, [0.; 3]));
            r
        };
        let mut fx = DriveFx::default();
        fx.running.push(bound(forms_final(), None));
        fx.running[0].own_sound = Some(77);
        // Left in the old room, another kit's, and the other Sora's.
        fx.running.push(running(forms_final(), None, None));
        fx.running.push(bound(0xff, None));
        fx.running.push(bound(forms_final(), Some(1)));
        let mut stops = Vec::new();
        assert_eq!(fx.end_fighters(0., &mut stops, Some(forms_final())), 3);
        step(&mut fx, 1);
        assert_eq!(fx.running.len(), 1);
        assert_eq!(fx.running[0].owner, forms_final());
        assert_eq!(fx.held_sounds(), [77]);
        // A round's end does not keep it.
        assert_eq!(fx.end_fighters(8., &mut stops, None), 1);
        assert!(fx.held_sounds().is_empty());
        step(&mut fx, 20);
        assert!(fx.running.is_empty());
    }

    #[test]
    fn the_ceiling_takes_the_oldest_and_the_map_s_last() {
        let mut fx = DriveFx::default();
        fx.running.push(running(1, None, Some(0)));
        for k in 0..super::super::cleanup::MAX_RUNNING + 2 {
            fx.running.push(running((k % 200) as u8, None, None));
        }
        assert_eq!(fx.cap_running(), 3);
        assert_eq!(fx.running.len(), super::super::cleanup::MAX_RUNNING);
        assert_eq!(fx.running[0].group, Some(0));
        assert_eq!(fx.running[1].owner, 3);
    }

    #[test]
    fn a_container_nothing_holds_leaves_the_caches() {
        let mut fx = DriveFx::default();
        let held = super::super::cleanup::tests::effect_dpd();
        fx.dpds.push(held.clone());
        fx.dpds.push(super::super::cleanup::tests::effect_dpd());
        let gone = Arc::as_ptr(&fx.dpds[1]) as usize;
        let kept = Arc::as_ptr(&held) as usize;
        fx.models.insert((gone, 1), None);
        fx.models.insert((kept, 1), None);
        let out = fx.release_unused();
        assert_eq!((out.dpds, out.models), (1, 1));
        assert_eq!(fx.dpds.len(), 1);
        assert!(fx.models.contains_key(&(kept, 1)));
    }

    #[test]
    fn weapon_codes_sit_on_the_tip_the_grip_and_the_middle() {
        // A bone with its x axis along +y: a reach of -78 runs down the blade.
        let bone = Mat4::from_rotation_translation(
            Quat::from_rotation_z(FRAC_PI_2),
            Vec3::new(1., 2., 3.),
        );
        let at = |code| slot_matrix(bone, -78., code).w_axis.truncate();
        assert!(at(0x4003).distance(Vec3::new(1., -76., 3.)) < 1e-3);
        assert_eq!(at(0x4006), Vec3::new(1., 2., 3.));
        assert!(at(0x4008).distance(Vec3::new(1., -37., 3.)) < 1e-3);
        // The bone's axes are kept.
        assert_eq!(slot_matrix(bone, -78., 0x4003).x_axis, bone.x_axis);
    }

    fn bind(flags: u32, t: [f32; 3]) -> Bind {
        Bind {
            bone: 0x4000,
            t,
            r: [0.; 3],
            s: [2.; 3],
            flags,
            wait: 0.,
        }
    }

    fn pose_at(yaw: f32, at: Vec3) -> SoraPose {
        SoraPose {
            root: Mat4::from_rotation_translation(Quat::from_rotation_y(yaw), at),
            bones: None,
            slots: [None, None],
            hand: None,
            motion: (0, Action::Idle),
            body_lift: 85.,
            heal_lift: 105.,
        }
    }

    #[test]
    fn a_bound_element_takes_the_bones_turn_and_flag_4_only_its_place() {
        let pose = pose_at(FRAC_PI_2, Vec3::new(10., 0., 0.));
        let turned = bound_world(&pose, &bind(1, [0., 0., 5.]));
        let kept = bound_world(&pose, &bind(5, [0., 0., 5.]));
        // Both sit at the same place, the element's offset turned with him.
        assert!(Vec3::from_slice(&turned[3][..3]).distance(Vec3::from_slice(&kept[3][..3])) < 1e-3);
        // Flag 4 keeps the element's own axes; plain binding turns them.
        assert_eq!(kept[0][0], 2.);
        assert!(turned[0][0].abs() < 1e-3);
    }

    #[test]
    fn an_element_ends_with_its_motion_as_its_flags_say() {
        let element = |flags, fadeout_frame| object_effect::Element {
            effect_number: 0,
            id: 0,
            group: 0,
            fadeout_frame,
            bone: 0,
            category: 0,
            flags,
            start_wait: 0.,
            sound: -1,
            translation: [0.; 3],
            rotation: [0.; 3],
            scale: [1.; 3],
            bone_pos: Default::default(),
        };
        assert!(matches!(
            MotionEnd::of(&element(0xa1, 0)),
            MotionEnd::Release
        ));
        assert!(matches!(MotionEnd::of(&element(0x61, 8)), MotionEnd::Fade(f) if f == 8.));
        assert!(matches!(MotionEnd::of(&element(0x21, 0)), MotionEnd::Stay));
    }
}

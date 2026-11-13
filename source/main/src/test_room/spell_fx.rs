//! The spells' own effects in the test room: the PAX of the `magic/*.mag`
//! file of the spell's level (`FUN_1402c6b30` on the spell's container),
//! started and steered by the spell scripts' `pax_start`, `pax_start_bind`
//! and `effect_*` calls (`player::magic::Fx`).
//!
//! An element is placed as the original's instance creator does
//! (`FUN_1402c6b30`, `FUN_1402c5f70`, `FUN_1402c49d0`): unbound elements
//! take the PAX translation, rotation and scale as the instance transform,
//! which `effect_set_pos` / `effect_set_dir` / `effect_set_scale` then
//! replace; bound elements follow the object's bone matrix (flag 1), only
//! its position (flag 4, BindOnlyPos) or only at the start (flag 2,
//! BindOnlyStart). Bone codes from 0x4000 are the object's own frames
//! (`FUN_1403b50f0`): 0x4000 its root, 0x4001 / 0x4009 its body centre and
//! 0x4003..0x4008 the Keyblades (`drive_fx::slot_matrix`). An element's own sound plays at its
//! start, after its start wait.
//!
//! The drawing follows the Drive effects' presenter (`drive_fx.rs`): the
//! PC's texture for each TEX0 ([`visual::effect_draw`]), OMD model draws,
//! blend and layer batches.
use super::*;
use ::effect::{Instance, ModelDraw, Quad, Rng, math::Mat};
use data::object_effect::{Dpd, OmdHeader, OmdMesh, Pax};
use player::magic::{Anchor, Fx, FxLive};
use visual::effect_draw::{Blend, EffectMaterial, PageCache, TexKey, model_alpha, report_missing};
use visual::effect_mesh::{EffectMesh, EffectMeshes, Vertices, clear_batches};

/// A script's effect call with the PAX of the spell it belongs to.
pub struct Call {
    pub pax: Option<Arc<Pax>>,
    pub fx: Fx,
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

/// Odd layers behind everything, even layers in front, 0 by depth
/// (FUN_1402c2720 / FUN_1402c27a0).
fn layer_rank(layer: u8) -> i8 {
    match layer {
        0 => 0,
        v if v % 2 == 1 => -((v as i8 + 1) / 2),
        v => (v / 2) as i8,
    }
}

/// Scene matrix into the effect space (x, −y, −z).
fn to_effect(m: Mat4) -> Mat {
    let flip = Mat4::from_diagonal(Vec4::new(1., -1., -1., 1.));
    (flip * m * flip).to_cols_array_2d()
}

/// A simulation position in the effect space.
fn point_to_effect(p: [f32; 3]) -> [f32; 3] {
    [p[0], -p[1], -p[2]]
}

fn point_from_effect(p: [f32; 3]) -> [f32; 3] {
    [p[0], -p[1], -p[2]]
}

/// A matrix's translation (scene space, as `Game::sound_at` takes it).
fn w3(m: &Mat) -> [f32; 3] {
    [m[3][0], m[3][1], m[3][2]]
}

/// `effect_set_dir` (FUN_14041e100, FUN_1403b7710): the pair of Euler
/// angles that turn the effect's +Z onto `dir` (effect space, y down).
fn dir_euler(dir: [f32; 3]) -> [f32; 3] {
    let d = point_to_effect(dir);
    let h = (d[0] * d[0] + d[2] * d[2]).sqrt();
    [(-d[1]).atan2(h), d[0].atan2(d[2]), 0.]
}

struct Running {
    key: u64,
    instance: Instance,
    dpd: Arc<Dpd>,
    bone: i16,
    flags: u32,
    local: ([f32; 3], [f32; 3], [f32; 3]),
    anchor: Option<Anchor>,
    /// `effect_set_pos` (simulation space), `effect_set_dir` and
    /// `effect_set_scale` (effect space).
    pos: Option<[f32; 3]>,
    rot: Option<[f32; 3]>,
    scl: Option<[f32; 3]>,
    /// BindOnlyStart: the world matrix once taken.
    fixed: Option<Mat>,
    /// The element's sound and the ticks left before it plays.
    sound: Option<u32>,
    sound_wait: f32,
    /// The sound once it plays, following the element (FUN_1401deee0).
    followed: Option<u32>,
    /// The object it was started with (`pax_start_bind`'s) as the element
    /// record keeps it (`bound_object`): its motion list, let go, ended,
    /// hidden and stopped; with the element's fade frames (PAX +5).
    held: Option<super::bound_object::Bound>,
    fade_frames: f32,
}

/// FUN_1402c58f0 for an element started with an object: the bind step's
/// reading of it, then the end its flags ask for. Returns what the tick did.
fn step_bound(r: &mut Running, frames: &Frames) -> Option<super::bound_object::Tick> {
    let anchor = r.anchor?;
    let b = r.held.as_mut()?;
    let t = b.step(
        r.flags,
        r.fade_frames,
        r.fixed.is_none(),
        frames.held(anchor),
    );
    match t.end.map(|e| e.0) {
        Some(super::drive_fx::MotionEnd::Release) => r.instance.release(),
        Some(super::drive_fx::MotionEnd::Fade(f)) => r.instance.fade_out(f),
        _ => {}
    }
    Some(t)
}

/// Sora's frames of this tick.
struct Frames {
    root: Mat4,
    /// His motion (the tick his action started, and the action).
    own: super::bound_object::MotionKey,
    /// Each weapon slot's blade bone and reach (`drive_fx::slot_pose`).
    slots: [Option<(Mat4, f32)>; 2],
    bones: Option<super::BoneMatrices>,
    body_lift: f32,
    heal_lift: f32,
    members: Vec<MemberFrame>,
    /// The summon that is out (its drawn root and heading).
    summon: Option<MemberFrame>,
    /// Battle actors by gallery id (their root and heading) and their bones.
    actors: HashMap<u64, MemberFrame>,
    actor_bones: HashMap<u64, super::enemy_combat::ActorBones>,
    /// Other Soras' own frames, by slot.
    rivals: Vec<(u8, Frames)>,
}

/// A party member's frame of this tick: origin, facing, the staff's top as
/// a bone matrix (model space) and the heights of its type-1 and type-9
/// collision centres.
struct MemberFrame {
    pos: Vec3,
    yaw: f32,
    staff: Option<Mat4>,
    /// Bone codes 0x4001 / 0x4009: the body centre and heal point as offsets
    /// from the root in its own (turned) frame.
    body: Vec3,
    heal: Vec3,
    /// What an element started with it reads (None: gone or withdrawn,
    /// FUN_1403ba720).
    held: Option<super::bound_object::Held>,
}

impl Frames {
    fn of(game: &Game) -> Frames {
        let p = game.sora.player.position;
        let root = Mat4::from_rotation_translation(
            Quat::from_rotation_y(game.sora.player.yaw),
            Vec3::from_array(p),
        );
        let clip = game
            .poses
            .get(&game.sora.player.pose_key())
            .and_then(|&c| game.clip_poses.get(c));
        let frame = game.sora.player.motion_frame(&game.clips) as usize;
        let slots = clip.map_or([None, None], |c| {
            [
                super::drive_fx::slot_pose(c, frame, 0),
                super::drive_fx::slot_pose(c, frame, 1),
            ]
        });
        let bones = clip
            .and_then(|c| c.body.get(frame.min(c.body.len().saturating_sub(1))))
            .cloned();
        let members = game
            .party
            .iter()
            .map(|m| {
                let data = m.kind.motions.get(&m.follower.motion());
                // A motion without its own weapon pose keeps the idle one.
                let staff = data
                    .filter(|d| !d.staff.is_empty())
                    .map(|d| (d, d.frame_of(m.follower.tick)))
                    .or_else(|| m.kind.motions.get(&0).map(|d| (d, 0)))
                    .and_then(|(d, f)| d.staff.get(f).copied());
                MemberFrame {
                    pos: Vec3::from_array(m.follower.position),
                    yaw: m.follower.yaw,
                    staff,
                    body: Vec3::Y * m.kind.body_lift,
                    heal: Vec3::Y * m.kind.heal_lift,
                    // A member a Drive form or the summon took is withdrawn;
                    // its motion is its controller's start count.
                    held: (!m.stored).then(|| {
                        super::bound_object::Held::plain(super::bound_object::MotionKey::Serial(
                            u64::from(m.follower.ctl.serial),
                        ))
                    }),
                }
            })
            .collect();
        // [I] A summon's bones are not sampled: its effects take its root,
        // lifted by Sora's heights for the body-centre codes.
        let summon = super::summon::frame(game).map(|(pos, yaw)| MemberFrame {
            pos,
            yaw,
            staff: None,
            body: Vec3::Y * 85.,
            heal: Vec3::Y * 105.,
            held: super::summon::held(game),
        });
        // A battle actor: its root and heading, its bones of this tick
        // (`actor_bones`) and its own OBJ and kind-9 centres for the
        // body-centre codes (`actor_centres`).
        let actors = game
            .actor_poses
            .iter()
            .map(|(&id, &(pos, yaw))| {
                let [body, heal] = game.actor_centres.get(&id).copied().unwrap_or_default();
                (
                    id,
                    MemberFrame {
                        pos,
                        yaw,
                        staff: None,
                        body,
                        heal,
                        held: game.actor_held.get(&id).copied(),
                    },
                )
            })
            .collect();
        Frames {
            root,
            own: super::bound_object::MotionKey::Sora(game.action_started, game.sora.player.action),
            slots,
            bones,
            body_lift: game.magic.as_ref().map_or(85., |m| m.src.body_lift),
            heal_lift: game.magic.as_ref().map_or(105., |m| m.src.heal_lift),
            members,
            summon,
            actors,
            actor_bones: game.actor_bones.clone(),
            rivals: Vec::new(),
        }
    }

    /// The room Sora's frames, and each rival's (his state swapped in for
    /// a moment, so his own kit and pose give them).
    fn with_rivals(game: &mut Game) -> Frames {
        let mut frames = Frames::of(game);
        let mut rivals = std::mem::take(&mut game.rivals);
        for r in &mut rivals {
            super::rival::swap(game, r);
            frames.rivals.push((r.slot, Frames::of(game)));
            super::rival::swap(game, r);
        }
        game.rivals = rivals;
        frames
    }

    /// What an element started with `anchor` reads of it (FUN_1403ba720:
    /// None when it is gone or withdrawn). [I] Sora and the other Soras are
    /// never hidden, stopped or in range 0x27 here.
    fn held(&self, anchor: Anchor) -> Option<super::bound_object::Held> {
        use super::bound_object::Held;
        match anchor {
            Anchor::Caster | Anchor::Party(0) => Some(Held::plain(self.own)),
            Anchor::Party(i) => self.members.get(i - 1).and_then(|m| m.held),
            Anchor::Summon => self.summon.as_ref().and_then(|m| m.held),
            Anchor::Actor(id) => self.actors.get(&id).and_then(|m| m.held),
            Anchor::Rival(slot) => self
                .rivals
                .iter()
                .find(|r| r.0 == slot)
                .map(|(_, f)| Held::plain(f.own)),
        }
    }

    /// The bound object's bone matrix (FUN_1403b50f0), in the scene space.
    fn bone(&self, anchor: Anchor, bone: i16) -> Mat4 {
        if let Anchor::Rival(slot) = anchor {
            return match self.rivals.iter().find(|r| r.0 == slot) {
                Some((_, f)) => f.bone(Anchor::Caster, bone),
                None => self.root,
            };
        }
        let member = match anchor {
            Anchor::Party(i) if i > 0 => self.members.get(i - 1),
            Anchor::Summon => self.summon.as_ref(),
            Anchor::Actor(id) => self.actors.get(&id),
            _ => None,
        };
        let root = match member {
            Some(m) => Mat4::from_rotation_translation(Quat::from_rotation_y(m.yaw), m.pos),
            None => self.root,
        };
        let (body, heal) = member
            .map_or((Vec3::Y * self.body_lift, Vec3::Y * self.heal_lift), |m| {
                (m.body, m.heal)
            });
        let own = matches!(anchor, Anchor::Caster | Anchor::Party(0));
        // A battle actor's own bone (FUN_1403b50f0): its model-space matrix
        // with the root its position already carries taken out, read with
        // the y and z columns negated as Sora's are.
        if let Anchor::Actor(id) = anchor
            && let Ok(b) = usize::try_from(bone)
            && let Some(m) = self.actor_bones.get(&id).and_then(|a| {
                let m = a.matrices.get(b)?;
                Some(Mat4::from_translation(-a.removed_root) * *m)
            })
        {
            return root * m * Mat4::from_diagonal(Vec4::new(1., -1., -1., 1.));
        }
        match bone {
            0x4000 => root,
            0x4001 => root * Mat4::from_translation(body),
            0x4009 => root * Mat4::from_translation(heal),
            // FUN_1403b50f0's weapon codes, as Sora's own effects read them.
            0x4003..=0x4008 if own => match self.slots[(bone - 0x4003) as usize % 2] {
                Some((m, reach)) => {
                    root * super::drive_fx::slot_matrix(m, reach, bone)
                        * Mat4::from_diagonal(Vec4::new(1., -1., -1., 1.))
                }
                None => root * Mat4::from_translation(body),
            },
            // A party member's weapon slot 0 top (FUN_1403b5450): the
            // staff's bone 2 with its top vertex.
            0x4003 | 0x4004 => match member.and_then(|m| m.staff) {
                Some(staff) => root * staff,
                None => root * Mat4::from_translation(body),
            },
            0x4003..=0x4009 => root * Mat4::from_translation(body),
            b if b >= 0 && own => match self.bones.as_ref().and_then(|m| m.get(&(b as usize))) {
                // The bone read through FUN_1401a7af0 negates its y and z
                // columns.
                Some(m) => root * *m * Mat4::from_diagonal(Vec4::new(1., -1., -1., 1.)),
                None => root,
            },
            _ => root,
        }
    }
}

/// The instance world matrix of an element (FUN_1402c49d0 for a bound
/// element, the instance's own transform otherwise):  is the PAX
/// translation, rotation and scale; ,  and  what the script's
///  calls replaced.
#[allow(clippy::too_many_arguments)]
fn element_world(
    flags: u32,
    anchor: Option<Anchor>,
    bone: i16,
    local: ([f32; 3], [f32; 3], [f32; 3]),
    pos: Option<[f32; 3]>,
    rot: Option<[f32; 3]>,
    scl: Option<[f32; 3]>,
    frames: &Frames,
) -> Mat {
    let (t, r, s) = local;
    let rot = rot.unwrap_or(r);
    let scl = scl.unwrap_or(s);
    match anchor.filter(|_| flags & 1 != 0) {
        Some(anchor) => {
            let bone = to_effect(frames.bone(anchor, bone));
            if flags & 4 != 0 {
                // BindOnlyPos: the position through the bone matrix, the
                // element's own rotation and scale.
                let o = ::effect::math::apply(&bone, [t[0], t[1], t[2], 1.]);
                ::effect::instance_matrix([o[0], o[1], o[2]], rot, scl)
            } else {
                ::effect::math::mul(&bone, &::effect::instance_matrix(t, rot, scl))
            }
        }
        None => ::effect::instance_matrix(pos.map_or(t, point_to_effect), rot, scl),
    }
}

impl Running {
    /// The instance world matrix this tick.
    fn world(&mut self, frames: &Frames) -> Mat {
        if let Some(f) = self.fixed {
            return f;
        }
        let world = element_world(
            self.flags,
            self.anchor,
            self.bone,
            self.local,
            self.pos,
            self.rot,
            self.scl,
            frames,
        );
        // BindOnlyStart: bound once, at the start.
        if self.anchor.is_some() && self.flags & 1 != 0 && self.flags & 2 != 0 {
            self.fixed = Some(world);
        }
        world
    }

    fn sim_pos(&self) -> [f32; 3] {
        let m = self.instance.world;
        point_from_effect([m[3][0], m[3][1], m[3][2]])
    }
}

#[derive(Resource, Default)]
pub struct SpellFx {
    common: Option<Arc<Dpd>>,
    running: Vec<Running>,
    rng: Rng,
    models: HashMap<(usize, i16), Option<ParsedModel>>,
    batches: HashMap<BatchKey, Batch>,
    dirty: bool,
    images: PageCache,
    materials: HashMap<BatchKey, Handle<EffectMaterial>>,
    missing: Vec<(usize, u16)>,
    meshes: EffectMeshes<BatchKey>,
    dpds: Vec<Arc<Dpd>>,
    reported: Vec<u32>,
}

impl SpellFx {
    /// Ends every running spell effect: over `frames` event frames, or at
    /// once for 0. Returns how many.
    pub fn end_all(&mut self, frames: f32) -> usize {
        for r in &mut self.running {
            r.instance.release();
            r.instance.fade_out(frames);
            r.sound = None;
        }
        self.running.len()
    }

    /// Past the ceiling the oldest elements go.
    fn cap_running(&mut self) -> usize {
        let over = self
            .running
            .len()
            .saturating_sub(super::cleanup::MAX_RUNNING);
        self.running.drain(..over);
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

    pub fn new(common: Option<Arc<Dpd>>) -> Self {
        SpellFx {
            common,
            ..Default::default()
        }
    }
}

/// One tick: the scripts' calls, then every instance steps and batches.
pub fn tick(mut game: ResMut<Game>, rig: Res<CameraRig>, mut fx: ResMut<SpellFx>) {
    let calls = std::mem::take(&mut game.fx_calls);
    let tick = game.tick;
    // The bound objects' poses, read only by effects: none to start and none
    // running (the calls below are what start them) needs no snapshot.
    let frames =
        (!calls.is_empty() || !fx.running.is_empty()).then(|| Frames::with_rivals(&mut game));
    let mut sounds = Vec::new();
    let mut log = Vec::new();
    let mut live: HashMap<u64, FxLive> = HashMap::new();
    // Waiting effect sounds count down one tick at a time and play when
    // their element starts.
    for r in fx.running.iter_mut() {
        if let Some(id) = r.sound
            && r.sound_wait > 0.
        {
            r.sound_wait -= 1.;
            if r.sound_wait <= 0. {
                sounds.push((id, w3(&r.instance.world)));
                r.sound = None;
                r.followed = Some(id);
            }
        }
    }
    for call in calls {
        match call.fx {
            Fx::Start { key, id, bound, at } => {
                let started = call.pax.as_ref().and_then(|pax| {
                    let element = pax.by_id(id)?;
                    let dpx = pax.effect(element.effect_number)?;
                    let dpd = pax.dpds.get(dpx.dpd)?.clone();
                    Some((element.clone(), dpx, dpd))
                });
                let Some((element, dpx, dpd)) = started else {
                    log.push(serde_json::json!({"event":"spell_effect_missing","tick":tick,"key":key,"element":id}));
                    live.insert(
                        key,
                        FxLive {
                            alive: false,
                            pos: at.unwrap_or_default(),
                            tracked: false,
                        },
                    );
                    continue;
                };
                // A bound element waits one extra tick (DAT_1406239f8, 0.1).
                let wait = element.start_wait + if element.flags & 1 != 0 { 0.1 } else { 0. };
                let local = (element.translation, element.rotation, element.scale);
                let mut r = Running {
                    key,
                    instance: match Instance::new(
                        dpd.clone(),
                        dpx.pdata,
                        ::effect::math::IDENTITY,
                        wait,
                    ) {
                        Some(i) => i,
                        None => continue,
                    },
                    dpd: dpd.clone(),
                    bone: element.bone,
                    flags: element.flags,
                    local,
                    anchor: bound,
                    pos: at,
                    rot: None,
                    scl: None,
                    fixed: None,
                    sound: (element.sound > 0).then_some(element.sound as u32),
                    sound_wait: wait,
                    followed: None,
                    held: bound.map(|a| {
                        super::bound_object::Bound::new(
                            element.flags,
                            frames.as_ref().expect("frames while effects start").held(a),
                        )
                    }),
                    fade_frames: f32::from(element.fadeout_frame),
                };
                r.instance.world = r.world(frames.as_ref().expect("frames while effects start"));
                if let Some(id) = r.sound
                    && wait <= 0.
                {
                    sounds.push((id, w3(&r.instance.world)));
                    r.sound = None;
                    r.followed = Some(id);
                }
                let w = r.instance.world;
                let at = point_from_effect([w[3][0], w[3][1], w[3][2]]);
                log.push(
                    serde_json::json!({"event":"spell_effect","tick":tick,"key":key,
                    "element":element.id,"effect":element.effect_number,"bone":element.bone,
                    "flags":element.flags,"bound":bound.is_some(),"dpd":dpx.dpd,"pdata":dpx.pdata,
                    "position":at}),
                );
                if !fx.dpds.iter().any(|x| Arc::ptr_eq(x, &dpd)) {
                    fx.dpds.push(dpd);
                }
                // A handle started again replaces the old effect.
                fx.running.retain(|o| o.key != key);
                fx.running.push(r);
            }
            Fx::Pos(key, p) => {
                for r in fx.running.iter_mut().filter(|r| r.key == key) {
                    r.pos = Some(p);
                }
            }
            Fx::Dir(key, d) => {
                let e = dir_euler(d);
                for r in fx.running.iter_mut().filter(|r| r.key == key) {
                    r.rot = Some(e);
                }
            }
            Fx::Scale(key, s) => {
                for r in fx.running.iter_mut().filter(|r| r.key == key) {
                    r.scl = Some([s, s, s]);
                }
            }
            Fx::Fade(key, frames) => {
                for r in fx.running.iter_mut().filter(|r| r.key == key) {
                    r.instance.fade_out(frames);
                }
            }
            Fx::Kill(key) => {
                for r in fx.running.iter_mut().filter(|r| r.key == key) {
                    r.instance.fade_out(0.);
                }
            }
            Fx::LoopEnd(key) => {
                for r in fx.running.iter_mut().filter(|r| r.key == key) {
                    r.instance.release();
                }
            }
        }
    }
    let evicted = fx.cap_running();
    if evicted > 0 {
        log.push(
            serde_json::json!({"event":"effect_ceiling","tick":tick,"kind":"spell",
            "evicted":evicted}),
        );
    }
    // FUN_1402c58f0 -> FUN_1401de150: placed at the instance (FUN_1402be970).
    for (s, at) in sounds {
        game.sound_at.push((s, "spell_effect_se", at));
    }
    let view = game_view(rig.camera.eye, rig.camera.look_at);
    let view_inverse = Mat4::from_cols_array_2d(&view).inverse();
    let fx = &mut *fx;
    clear_batches(&mut fx.batches);
    fx.dirty = true;
    let mut quads: Vec<Drawn<Quad>> = Vec::new();
    let mut draws: Vec<Drawn<ModelDraw>> = Vec::new();
    let mut triangles: Vec<(i8, Vec<::effect::Triangle>)> = Vec::new();
    let mut unsupported = Vec::new();
    let trace = visual::env::is_set("KH2_FX_TRACE");
    for r in fx.running.iter_mut() {
        let bound = step_bound(r, frames.as_ref().expect("frames while effects run"));
        if let Some(t) = bound {
            let anchor = format!("{:?}", r.anchor);
            if let Some((end, motion)) = t.end {
                let event = if motion {
                    "spell_effect_motion_end"
                } else {
                    "spell_effect_object_end"
                };
                log.push(serde_json::json!({"event":event,"tick":tick,"key":r.key,
                    "anchor":anchor,"end":format!("{end:?}")}));
            }
            if t.let_go {
                log.push(
                    serde_json::json!({"event":"spell_effect_let_go","tick":tick,
                    "key":r.key,"anchor":anchor}),
                );
            }
        }
        // Let go, the element stays where it was (FUN_1402c58f0 no longer
        // binds it).
        let world = if r.held.is_some_and(|b| b.let_go) {
            r.instance.world
        } else {
            r.world(frames.as_ref().expect("frames while effects run"))
        };
        r.instance.world = world;
        // The element's sound follows it, or is muted for the frame while
        // it is not drawn or its object is stopped (FUN_1402be840,
        // FUN_1402be7b0 -> FUN_1401df020).
        let muted = bound.is_some_and(|t| t.muted);
        if let Some(id) = r.followed {
            if muted {
                game.sound_mute.push(id);
            } else {
                game.sound_follow.push((id, w3(&world)));
            }
        }
        let q = r.instance.frame(&view, &mut fx.rng);
        for &k in &r.instance.unsupported {
            if !fx.reported.contains(&k) {
                fx.reported.push(k);
                unsupported.push(k);
            }
        }
        // A program this translation lacks: stepped, not shown; nor is an
        // element whose object is hidden (+0xc bit 23, FUN_1402bd830).
        let complete = r.instance.unsupported.is_empty() && !r.held.is_some_and(|b| b.hidden);
        let d = std::mem::take(&mut r.instance.model_draws);
        if trace {
            let models: Vec<_> = d
                .iter()
                .map(|m| serde_json::json!([m.model, m.rgba, m.mode, m.depth_only]))
                .collect();
            let near = q
                .iter()
                .flat_map(|q| q.corners)
                .map(|c| c[2])
                .fold(f32::MAX, f32::min);
            log.push(
                serde_json::json!({"event":"fx_trace","tick":tick,"key":r.key,
                "quads":q.len(),"quad_near":near,"models":models}),
            );
        }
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
    // What the scripts read next tick: alive and the effect position.
    for r in fx.running.iter() {
        live.insert(
            r.key,
            FxLive {
                alive: !r.instance.finished(),
                pos: r.sim_pos(),
                tracked: true,
            },
        );
    }
    fx.running.retain(|r| !r.instance.finished());
    // A finished effect stays known as dead for one tick so the loops see it.
    game.fx_live = live;
    visual::refraction::publish(
        visual::refraction::Host::Spells,
        visual::refraction::room_scene(&view),
        fx.running.iter().map(|r| &r.instance),
    );
    for k in unsupported {
        game.event(serde_json::json!({"event":"spell_effect_unsupported","tick":tick,"program":k}));
    }
    for v in log {
        game.event(v);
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
                    "spell sprite",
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
            let colour = q.colour.map(|c| c.clamp(0., 1.99));
            for i in [0, 1, 2, 0, 2, 3] {
                batch.positions.push(scene(q.corners[i]));
                batch
                    .uvs
                    .push([q.uv[i][0] / size[0] as f32, q.uv[i][1] / size[1] as f32]);
                batch.colors.push(colour);
            }
        }
    }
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
    fx: &mut SpellFx,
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
    let SpellFx {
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
                report_missing(missing, Arc::as_ptr(dpd) as usize, mesh.tex0, "spell model");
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

fn image(fx: &mut SpellFx, key: TexKey, repeat: bool, images: &mut Assets<Image>) -> Handle<Image> {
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
    fx: Option<ResMut<SpellFx>>,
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

#[cfg(test)]
mod tests {
    use super::*;

    fn frames() -> Frames {
        Frames {
            rivals: Vec::new(),
            own: super::super::bound_object::MotionKey::Sora(0, player::Action::Idle),
            root: Mat4::from_rotation_translation(
                Quat::from_rotation_y(std::f32::consts::FRAC_PI_2),
                Vec3::new(100., 0., 50.),
            ),
            slots: [
                Some((Mat4::from_translation(Vec3::new(0., 40., 0.)), 30.)),
                None,
            ],
            bones: None,
            body_lift: 70.,
            heal_lift: 90.,
            members: vec![MemberFrame {
                pos: Vec3::new(-200., 0., 0.),
                yaw: 0.,
                staff: None,
                body: Vec3::Y * 70.,
                heal: Vec3::Y * 90.,
                held: Some(super::super::bound_object::Held::plain(
                    super::super::bound_object::MotionKey::Serial(1),
                )),
            }],
            summon: None,
            actors: HashMap::new(),
            actor_bones: HashMap::new(),
        }
    }

    fn pos(m: &Mat) -> [f32; 3] {
        point_from_effect([m[3][0], m[3][1], m[3][2]])
    }

    fn close(a: [f32; 3], b: [f32; 3]) {
        assert!(
            a.iter().zip(b).all(|(x, y)| (x - y).abs() < 1e-3),
            "{a:?} vs {b:?}"
        );
    }

    #[test]
    fn an_unbound_element_sits_where_the_script_put_it() {
        let f = frames();
        let local = ([0., -10., 0.], [0.; 3], [1.; 3]);
        // No set_pos: the PAX translation (y down).
        let m = element_world(0, None, 0, local, None, None, None, &f);
        close(pos(&m), [0., 10., 0.]);
        let m = element_world(0, None, 0, local, Some([5., 6., 7.]), None, None, &f);
        close(pos(&m), [5., 6., 7.]);
        // An element with the Bind flag but no object is still unbound.
        let m = element_world(1, None, 0x4000, local, Some([1., 2., 3.]), None, None, &f);
        close(pos(&m), [1., 2., 3.]);
    }

    #[test]
    fn a_bound_element_follows_the_bone_and_bind_only_pos_keeps_its_own_rotation() {
        let f = frames();
        // Fire's ring: bone 0x4000, flags 5, 92.88 up (T.y = -92.88).
        let local = ([0., -92.88, 0.], [0.; 3], [1.; 3]);
        let m = element_world(5, Some(Anchor::Caster), 0x4000, local, None, None, None, &f);
        close(pos(&m), [100., 92.88, 50.]);
        // Rotation stays the element's own (identity) with BindOnlyPos ...
        close([m[0][0], m[0][1], m[0][2]], [1., 0., 0.]);
        // ... and follows Sora's yaw with a full bind (flag 1).
        let full = element_world(1, Some(Anchor::Caster), 0x4000, local, None, None, None, &f);
        close(pos(&full), [100., 92.88, 50.]);
        assert!((full[0][2].abs() - 1.).abs() < 1e-3);
        // Bone 0x4003 is the Keyblade's reach along its blade bone.
        let tip = element_world(
            3,
            Some(Anchor::Caster),
            0x4003,
            ([0.; 3], [0.; 3], [1.; 3]),
            None,
            None,
            None,
            &f,
        );
        // Reach 30 along the bone's x at height 40, then Sora turned a
        // quarter.
        close(pos(&tip), [100., 40., 20.]);
        // A party member's frame.
        let m = element_world(
            1,
            Some(Anchor::Party(1)),
            0x4000,
            ([0.; 3], [0.; 3], [1.; 3]),
            None,
            None,
            None,
            &f,
        );
        close(pos(&m), [-200., 0., 0.]);
        // 0x4001 is the body centre (70 here), 0x4009 the heal point (90).
        let m = element_world(
            1,
            Some(Anchor::Party(1)),
            0x4009,
            ([0.; 3], [0.; 3], [1.; 3]),
            None,
            None,
            None,
            &f,
        );
        close(pos(&m), [-200., 90., 0.]);
    }

    #[test]
    fn an_actor_anchor_follows_that_actors_root() {
        let mut f = frames();
        f.actors.insert(
            7,
            MemberFrame {
                pos: Vec3::new(300., 0., -50.),
                yaw: 0.,
                staff: None,
                body: Vec3::new(0., 150., 20.),
                heal: Vec3::Y * 105.,
                held: None,
            },
        );
        let m = element_world(
            1,
            Some(Anchor::Actor(7)),
            0x4001,
            ([0.; 3], [0.; 3], [1.; 3]),
            None,
            None,
            None,
            &f,
        );
        close(pos(&m), [300., 150., -30.]);
        // Its bone 3, less the root translation its position already has.
        f.actor_bones.insert(
            7,
            super::super::enemy_combat::ActorBones {
                matrices: Arc::new(vec![
                    Mat4::IDENTITY,
                    Mat4::IDENTITY,
                    Mat4::IDENTITY,
                    Mat4::from_translation(Vec3::new(10., 120., 30.)),
                ]),
                removed_root: Vec3::new(0., 20., 0.),
            },
        );
        let m = element_world(
            1,
            Some(Anchor::Actor(7)),
            3,
            ([0.; 3], [0.; 3], [1.; 3]),
            None,
            None,
            None,
            &f,
        );
        close(pos(&m), [310., 100., -20.]);
        // An actor the room does not know takes Sora's root.
        let m = element_world(
            1,
            Some(Anchor::Actor(8)),
            0x4000,
            ([0.; 3], [0.; 3], [1.; 3]),
            None,
            None,
            None,
            &f,
        );
        close(pos(&m), pos(&to_effect(f.root)));
    }

    #[test]
    fn effect_set_dir_turns_the_effect_onto_the_direction() {
        // Along +Z: no turn about Y (the flip of z gives yaw 180°); up
        // tilts the pitch.
        let e = dir_euler([1., 0., 0.]);
        assert!((e[1] - std::f32::consts::FRAC_PI_2).abs() < 1e-5 && e[0].abs() < 1e-5);
        let up = dir_euler([0., 1., 0.]);
        assert!((up[0] - std::f32::consts::FRAC_PI_2).abs() < 1e-5);
        let m = ::effect::instance_matrix([0.; 3], dir_euler([0., 0., 1.]), [1.; 3]);
        // The effect's +Z axis lands on effect-space −Z (sim +Z).
        assert!(m[2][2] < -0.99);
    }

    #[test]
    fn every_object_an_element_is_bound_to_reads_its_own_motion() {
        use super::super::bound_object::{Bound, Held, MotionKey};
        let mut f = frames();
        let summon = MemberFrame {
            pos: Vec3::ZERO,
            yaw: 0.,
            staff: None,
            body: Vec3::ZERO,
            heal: Vec3::ZERO,
            held: Some(Held::plain(MotionKey::Serial(5))),
        };
        f.summon = Some(summon);
        let mut rival = frames();
        rival.own = MotionKey::Sora(40, player::Action::Idle);
        f.rivals.push((2, rival));
        assert_eq!(
            f.held(Anchor::Party(1)).map(|h| h.motion),
            Some(MotionKey::Serial(1))
        );
        assert_eq!(
            f.held(Anchor::Summon).map(|h| h.motion),
            Some(MotionKey::Serial(5))
        );
        assert_eq!(
            f.held(Anchor::Rival(2)).map(|h| h.motion),
            Some(MotionKey::Sora(40, player::Action::Idle))
        );
        assert_eq!(f.held(Anchor::Caster).map(|h| h.motion), Some(f.own));
        // Gone: a rival slot no longer there, a member taken away.
        assert!(f.held(Anchor::Rival(3)).is_none());
        f.members[0].held = None;
        assert!(f.held(Anchor::Party(1)).is_none());
        // A member's listed element ends with its next motion.
        let mut g = frames();
        let mut b = Bound::new(0xa1, g.held(Anchor::Party(1)));
        assert!(
            b.step(0xa1, 0., true, g.held(Anchor::Party(1)))
                .end
                .is_none()
        );
        g.members[0].held = Some(Held::plain(MotionKey::Serial(2)));
        assert!(
            b.step(0xa1, 0., true, g.held(Anchor::Party(1)))
                .end
                .is_some()
        );
    }
}

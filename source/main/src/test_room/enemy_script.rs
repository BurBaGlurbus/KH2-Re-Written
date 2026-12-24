//! Script-driven enemy brain: the enemy's own object script, loaded from the
//! installed game and executed by the translated interpreter in the `enemy`
//! crate, replaces the hand-written decision ports. The motion data, collision
//! world and Sora's position come from the surrounding host.
use super::struggle_orbs::OrbModel;
use super::{RoomWorld, enemy_battle::Clips};
use data::{bar, path_lookup::Library, probe_source::ProbeSource};
use enemy::{
    env::{Clips as EnemyClips, Env},
    sysobj::Sysobj,
    world::{Object, PLAYER_OBJECT, World as EnemyWorld},
};
use player::{World, actor_physics, combat, shadow::ScriptRandom};
use std::sync::Arc;

type Vec3 = [f32; 3];

/// A hit Sora took, as a mission's OBJ_DAMAGE is given it: the amount, the
/// attack's type and the attacker's object in the scripts' list.
pub type SoraDamage = (i32, u8, Option<u32>);

/// Sora's team number (`sysobj+0x4dc`): attacks with her team in their mask
/// can hit her.
pub const SORA_TEAM: u8 = 1;

/// The host view the engine reads each tick.
struct BrainEnv<'a> {
    room: Option<&'a RoomWorld>,
    clips: ClipView<'a>,
    player: Vec3,
    player_yaw: f32,
    facts: HostFacts,
    /// Each command's (+0x22 chain, +0x1f decider, +0xc flags).
    commands: &'a CommandWindows,
    fx: &'a BrainFx,
    /// The object's own collider id (its collision meshes, CB+0x80).
    own_collider: Option<u32>,
    /// The object and its posed bones, place and heading (`OwnPose`).
    own_pose: Option<(u32, &'a OwnPose)>,
    /// The same of the other fighters' objects standing in its list.
    lent_poses: &'a [(u32, OwnPose)],
}

/// A battle actor's bones as the host last posed them (one tick old when
/// the script runs), with the place and heading they were posed at: what
/// FUN_1403b50f0 reads of the object's own skeleton.
#[derive(Clone, Debug)]
pub struct OwnPose {
    pub bones: super::enemy_combat::ActorBones,
    pub position: glam::Vec3,
    pub yaw: f32,
    /// Bone codes 0x4001 / 0x4009: the body centre and heal point as offsets
    /// from the root in its turned frame (the object's own collision
    /// centres, as `spell_fx` takes them for an actor).
    pub centres: [glam::Vec3; 2],
    /// Its body centre in the scene, on its posed bone (FUN_1403c9c00).
    pub body: Option<glam::Vec3>,
}

/// Effect keys of a summon's script effects (above the limits' and the
/// party's).
pub const SUMMON_FX_KEY: u64 = 1 << 56;
/// Effect keys of a battle actor's script effects: this, the actor id in
/// bits 32..56, the handle below.
pub const ACTOR_FX_KEY: u64 = 2 << 56;

/// The script's effect handles as the room plays them. A host that draws
/// them (the summon's, from each object's own PAX) turns `drawn` on; for
/// the others `effect_is_active` answers no, as the engine's default does.
#[derive(Default)]
pub struct BrainFx {
    pub drawn: bool,
    /// What the brain's own object's bound effects follow, and the key range
    /// of its effects in the room's effect state.
    pub anchor: Option<player::magic::Anchor>,
    pub key_base: u64,
    /// Handle -> (effect key, tick asked for).
    handles: std::collections::HashMap<u32, (u64, u64)>,
    /// Handle -> the object whose effect list (obj+0x80, FUN_1402c6b30's
    /// container) holds it, until `obj_effect_kill_all` empties the list.
    lists: std::collections::HashMap<u32, u32>,
    /// Handle -> where the effect started (scene frame): its position
    /// until the room's effect update tracks it (the exe places an effect
    /// as it starts it, so `effect_pos` a frame later is already there).
    starts: std::collections::HashMap<u32, Vec3>,
    /// Handle -> the way a bound element's +Z pointed as it started (scene
    /// frame), for `effect_dir` before the effect update tracks it.
    start_dirs: std::collections::HashMap<u32, Vec3>,
    /// This brain's running effects after the room's last effect update.
    pub live: std::collections::HashMap<u64, player::magic::FxLive>,
    /// The PAX of the brain's own object, for where a motion's frame
    /// trigger starts its elements.
    pub pax: Option<Arc<data::object_effect::Pax>>,
    pub tick: u64,
    /// Handles from here on were asked for during this tick.
    fresh: u32,
    /// The effect calls for the host, each with the object whose script
    /// made it.
    pub calls: Vec<(u32, player::magic::Fx)>,
    /// Effects this script started on another object (no anchor of their
    /// own): the key and this script's own anchor. FUN_1402c6b30 keeps the
    /// caller's object (+0x50) on every element, bound or not, and its end
    /// rule (flag 0x400: the object gone) reads it.
    pub owners: Vec<(u64, player::magic::Anchor)>,
}

impl BrainFx {
    /// As the limit host's (`party_limit::RoomEnv`): the room's effect
    /// while it runs; one asked for this tick, or one the effect update has
    /// not taken yet, counts as running.
    fn active(&self, handle: u32) -> bool {
        if !self.drawn {
            return false;
        }
        let Some(&(key, started)) = self.handles.get(&handle) else {
            return handle >= self.fresh;
        };
        match self.live.get(&key) {
            Some(l) if l.tracked => l.alive,
            Some(_) => false,
            None => self.tick <= started + 1,
        }
    }
    fn position(&self, handle: u32) -> Option<Vec3> {
        let &(key, _) = self.handles.get(&handle)?;
        match self.live.get(&key) {
            Some(l) if l.tracked => Some(l.pos),
            _ => self.starts.get(&handle).copied(),
        }
    }
    fn direction(&self, handle: u32) -> Option<Vec3> {
        let &(key, _) = self.handles.get(&handle)?;
        match self.live.get(&key) {
            Some(l) if l.tracked => Some(l.dir),
            _ => self.start_dirs.get(&handle).copied(),
        }
    }
}

/// Where the room starts element `id` of the object's own PAX bound to it
/// (scene frame), as `spell_fx`'s element placement does on the pose the
/// object was last drawn in: the bone's matrix (the origin for 0x4000) on
/// the element's translation. [I] The body-centre codes take the origin.
fn bound_start(pax: &data::object_effect::Pax, pose: &OwnPose, id: u16) -> Option<Vec3> {
    let element = pax.by_id(id).filter(|e| e.flags & 1 != 0)?;
    let bone = bound_matrix(pose, element.bone);
    let t = element.translation;
    let p = bone.transform_point3(glam::Vec3::new(t[0], -t[1], -t[2]));
    p.is_finite().then(|| p.to_array())
}

/// Which way the bound element's own +Z points as it starts (scene frame):
/// what `effect_dir` (0:54, FUN_14041e380) reads, the effect's matrix on
/// (0, 0, 1, 0). The element's rotation and scale (`effect::instance_matrix`)
/// under the bone's matrix; BindOnlyPos (flag 4) keeps its own rotation.
fn bound_direction(pax: &data::object_effect::Pax, pose: &OwnPose, id: u16) -> Option<Vec3> {
    let element = pax.by_id(id).filter(|e| e.flags & 1 != 0)?;
    let own = ::effect::instance_matrix([0.; 3], element.rotation, element.scale);
    let z = glam::Vec3::new(own[2][0], -own[2][1], -own[2][2]);
    let d = if element.flags & 4 != 0 {
        z
    } else {
        bound_matrix(pose, element.bone).transform_vector3(z)
    };
    d.is_finite().then(|| d.to_array())
}

/// The bone matrix a bound element of `bone` starts on (scene frame, taking
/// the element's own vectors with Y and Z turned).
fn bound_matrix(pose: &OwnPose, bone: i16) -> glam::Mat4 {
    use glam::{Mat4, Quat, Vec4};
    let root = Mat4::from_rotation_translation(Quat::from_rotation_y(pose.yaw), pose.position);
    let flip = Mat4::from_diagonal(Vec4::new(1., -1., -1., 1.));
    let [body, heal] = pose.centres;
    match bone {
        // FUN_1403b50f0's codes, as `spell_fx` reads them for an actor.
        0x4001 | 0x4003..=0x4008 => root * Mat4::from_translation(body),
        0x4009 => root * Mat4::from_translation(heal),
        b => usize::try_from(b)
            .ok()
            .and_then(|b| pose.bones.matrices.get(b))
            .map_or(root, |m| {
                root * Mat4::from_translation(-pose.bones.removed_root) * *m * flip
            }),
    }
}

/// The command records the motion-window test reads (FUN_1403b6950).
pub type CommandWindows = std::collections::HashMap<u16, (u16, u8, u32)>;

/// The object's clips, and the lengths of the motions of its set its
/// script captures for Sora (`obj_motion_capture`), which only his kit
/// holds.
struct ClipView<'a> {
    base: &'a Clips,
    captured: &'a std::collections::HashMap<usize, u32>,
}

impl EnemyClips for ClipView<'_> {
    fn length(&self, slot: usize) -> u32 {
        match EnemyClips::length(self.base, slot) {
            0 => self.captured.get(&slot).copied().unwrap_or(0),
            n => n,
        }
    }
    fn loop_start(&self, slot: usize) -> u32 {
        EnemyClips::loop_start(self.base, slot)
    }
    fn root_delta(&self, slot: usize, tick: u32) -> Vec3 {
        EnemyClips::root_delta(self.base, slot, tick)
    }
    fn root_place(&self, slot: usize, tick: u32) -> Vec3 {
        EnemyClips::root_place(self.base, slot, tick)
    }
    fn root_yaw(&self, slot: usize, tick: u32) -> f32 {
        EnemyClips::root_yaw(self.base, slot, tick)
    }
    fn root_turn(&self, slot: usize, tick: u32) -> f32 {
        EnemyClips::root_turn(self.base, slot, tick)
    }
    fn advance(&self, slot: usize, tick: u32) -> u32 {
        EnemyClips::advance(self.base, slot, tick)
    }
    fn events(&self, slot: usize) -> Option<&enemy::motion::MotionEvents> {
        EnemyClips::events(self.base, slot)
    }
}

/// The clips of an object with no motion set.
struct NoClips;
impl EnemyClips for NoClips {
    fn length(&self, _: usize) -> u32 {
        0
    }
    fn loop_start(&self, _: usize) -> u32 {
        0
    }
    fn root_delta(&self, _: usize, _: u32) -> Vec3 {
        [0.; 3]
    }
    fn events(&self, _: usize) -> Option<&enemy::motion::MotionEvents> {
        None
    }
}

/// What the host tells a script about the game around it each tick.
#[derive(Clone, Copy, Debug, Default)]
pub struct HostFacts {
    /// The battle flag (DAT_142a11404).
    pub battle: bool,
    /// The current world and area (`area_world` 1:23, `area_area` 1:24),
    /// when the room is a place of the game.
    pub place: Option<(i32, i32)>,
    /// The scripts' message balloons and their states (handle 0: none),
    /// for `method_message_is_end` (1:48).
    pub balloons: [(u32, u8); 4],
    /// The area's object budget left (`area_cost_rest`, 1:197).
    pub area_cost_rest: f32,
    /// Sora is off the ground (`obj_is_air` on him).
    pub player_air: bool,
    /// The object mesh he stands on (`obj_is_ride` on him).
    pub player_riding: Option<enemy::env::Riding>,
    /// Sora's form or summon time (sheet +0x1b4).
    pub drive_time: f32,
    /// Peter Pan is out with Tinker Bell (FUN_1403de320).
    pub tink: bool,
    /// Sora's HP and maximum HP, and his velocity (+0xa38).
    pub player_hp: Option<(i32, i32)>,
    /// Sora's MP and maximum MP.
    pub player_mp: Option<(i32, i32)>,
    /// Sora's level (his sheet's status record, `sheet_level`).
    pub player_level: u8,
    /// The player object's character id (its entry's +0x4c); Sora's (1)
    /// when the host has none.
    pub player_part: Option<u16>,
    /// `player_can_capture_form` (1:355, FUN_14040ccd0); see
    /// `super::capture_form::can_capture`.
    pub can_capture_form: bool,
    /// `player_get_form` (6:2 FUN_14053dc10): the player object's kind
    /// (+0xde0), 0xc while a capture form holds him (`capture_form`).
    pub player_form: i32,
    pub player_velocity: Vec3,
    /// The stick's movement request (`player_get_movement`).
    pub stick: Vec3,
    /// The camera's eye and look-at (this frame's coordinates) and the
    /// projection's scale.
    pub camera: Option<(Vec3, Vec3, f32)>,
    /// PRTY record 0x3e, the movement block of Peter Pan's limit flight
    /// (`obj_limit_peterpan_idle`).
    pub flight_spec: Option<player::actor_physics::ObjParams>,
    /// The TARGET radius of the room's enemy (its stand-in, [`ENEMY`]).
    pub enemy_radius: f32,
    /// Sora cannot be damaged now (`obj_is_star`).
    pub player_star: bool,
    /// SSTM +0x4c, the lock-on range (target search kind 4).
    pub lock_range: Option<f32>,
    /// How far above his feet the centre of Sora's OBJ shape is (his
    /// bone 0x4001).
    pub player_centre: f32,
    /// Sora's zone tag (+0xcf4) from the area's zone task, when one runs.
    pub player_zone: Option<u32>,
    /// Sora's script window bits and range-26 state on this tick's frame.
    pub player_ranges: Option<(u8, Option<u16>)>,
    /// Sora's motion holds range 13 on this tick's frame.
    pub player_holds: Option<bool>,
    /// Sora's motion id (a capture's is the captor's slot) and whether it
    /// has played out.
    pub player_motion: Option<(u32, bool)>,
    /// The frame triggers Sora's motion passed this tick (kind 9 as bit 0;
    /// the clips keep no kinds 10..0xc).
    pub player_pulses: Option<u8>,
    /// Sora's first enabled OBJ shape (kind 1, FUN_1403b5650(obj, 1, -1)),
    /// its centre relative to his origin in the engine's +Y-down frame.
    pub player_obj: Option<enemy::traps::flare::Shape>,
    /// The first party member's (FUN_1403c3270(0)) OBJ shape, its centre
    /// absolute in the engine frame.
    pub partner_obj: Option<enemy::traps::flare::Shape>,
    /// The first party member: where it stands, its heading and its
    /// character id ([`Env::partner`]).
    pub partner: Option<(Vec3, f32, u16)>,
    /// The party members after the first, in the list's order (entries 1
    /// and 2, [`Env::party_member`]).
    pub party_rest: [Option<(Vec3, f32, u16)>; 2],
    /// A system tutorial window is open (DAT_142a16328, native 1:301).
    pub tutorial_open: bool,
    /// An event is current (DAT_142a11478, FUN_1403ac220): `event_is_exec`
    /// (1:34) answers yes. The room's: King Mickey's
    /// ([`super::mickey::event_current`]).
    pub event_running: bool,
}

/// Frame trigger 7 of the motions a script captures for Sora, by slot.
type CaptureEvents = std::collections::HashMap<usize, super::boss::ScriptEvents>;
/// The lengths of the motions a script captures for Sora, by slot.
type Lengths = std::collections::HashMap<usize, u32>;

/// The first party member as a target of the final Xemnas's lasers.
pub const LASER_PARTNER: u32 = 0xffff_fff0;

/// The id of the room's enemy as a stand-in in a script's world.
pub const ENEMY: u32 = 1;

impl Env for BrainEnv<'_> {
    /// PRTY 54's run speed (DAT_142af7bc8 + 4) and kept share, read with the
    /// rider's record (light_cycle_race.rs).
    fn lightcycle_speed(&self) -> f32 {
        super::light_cycle_race::tuning().0
    }
    fn lightcycle_keep(&self) -> f32 {
        super::light_cycle_race::tuning().1
    }
    /// The final ride's sections (minigame_room.rs): the points the
    /// `eh22_path_*` traps move between.
    fn event_path(&self) -> Vec<(i32, i32)> {
        super::minigame_room::course_points()
    }
    fn battle(&self) -> bool {
        self.facts.battle
    }
    fn tutorial_open(&self) -> bool {
        self.facts.tutorial_open
    }
    fn service_value(&self, name: &'static str, _argument: i32) -> i32 {
        match name {
            // 1:197 FUN_14042e4d0: `(int)` the budget left.
            "area_cost_rest" => self.facts.area_cost_rest as i32,
            // 1:361 on Sora's sheet: his level.
            "player_level" => i32::from(self.facts.player_level),
            "player_can_capture_form" => i32::from(self.facts.can_capture_form),
            _ => 0,
        }
    }
    fn message_state(&self, handle: u32) -> Option<u8> {
        self.facts
            .balloons
            .iter()
            .find(|(h, _)| *h == handle && handle != 0)
            .map(|&(_, s)| s)
    }
    fn event_running(&self) -> bool {
        self.facts.event_running
    }
    fn effect_active(&self, handle: u32) -> bool {
        self.fx.active(handle)
    }
    /// The room keeps effects in its scene frame; scripts read the
    /// engine's, (x, -y, -z), as `effect_set_pos` writes it the other way.
    fn effect_position(&self, handle: u32) -> Option<Vec3> {
        self.fx.position(handle).map(|p| [p[0], -p[1], -p[2]])
    }
    /// The scene's direction; `effect_dir` turns it to the engine's.
    fn effect_direction(&self, handle: u32) -> Option<Vec3> {
        self.fx.direction(handle)
    }
    fn motion_effect_direction(&self, object: u32, id: u16) -> Option<Vec3> {
        let (_, pose) = self.own_pose.filter(|&(own, _)| own == object)?;
        bound_direction(self.fx.pax.as_deref()?, pose, id)
    }
    fn motion_effect_start(&self, object: u32, id: u16) -> Option<Vec3> {
        let (_, pose) = self.own_pose.filter(|&(own, _)| own == object)?;
        let p = bound_start(self.fx.pax.as_deref()?, pose, id)?;
        Some([p[0], -p[1], -p[2]])
    }
    fn drive_time(&self) -> f32 {
        self.facts.drive_time
    }
    fn summon_with_tink(&self) -> bool {
        self.facts.tink
    }
    fn player_hp(&self) -> Option<(i32, i32)> {
        self.facts.player_hp
    }
    fn player_part(&self) -> u16 {
        self.facts.player_part.unwrap_or(1)
    }
    fn player_zone_tag(&self) -> Option<u32> {
        self.facts.player_zone
    }
    fn player_motion_ranges(&self) -> Option<(u8, Option<u16>)> {
        self.facts.player_ranges
    }
    fn player_motion_holds(&self) -> Option<bool> {
        self.facts.player_holds
    }
    fn player_motion(&self) -> Option<(u32, bool)> {
        self.facts.player_motion
    }
    fn player_mp(&self) -> Option<(i32, i32)> {
        self.facts.player_mp
    }
    fn player_move_input(&self) -> Vec3 {
        self.facts.stick
    }
    fn camera_view(&self, p: Vec3) -> Option<[f32; 4]> {
        let (eye, look, scale) = self.facts.camera?;
        let cam = bevy::prelude::Transform::from_translation(eye.into())
            .looking_at(look.into(), bevy::prelude::Vec3::Y);
        let v = cam.compute_affine().inverse().transform_point3(p.into());
        (v.z < 0.).then_some([v.x, -v.y, -v.z, scale])
    }
    /// 1:252 FUN_140430bf0: a point in the camera's frame (x right, y
    /// down, z ahead) through the camera's inverse view, into the scripts'
    /// frame. While a course holds the view (the final ride, the escape)
    /// its camera is the one the exe has; otherwise the room's camera fact
    /// (the inverse of `camera_view`).
    fn camera_apply_pos(&self, v: [f32; 4]) -> Option<[f32; 4]> {
        if let Some(m) = super::minigame_room::course_camera() {
            let g = minigame::course::math::transform_point(&m, [v[0], v[1], v[2]]);
            let p = super::from_world(g);
            return Some([p.x, p.y, p.z, 1.]);
        }
        let (eye, look, _) = self.facts.camera?;
        let cam = bevy::prelude::Transform::from_translation(eye.into())
            .looking_at(look.into(), bevy::prelude::Vec3::Y);
        let p = cam
            .compute_affine()
            .transform_point3(bevy::prelude::Vec3::new(v[0], -v[1], -v[2]));
        Some([p.x, p.y, p.z, 1.])
    }
    fn movement_spec(&self, index: i32) -> Option<player::actor_physics::ObjParams> {
        (index == 0x3e).then_some(self.facts.flight_spec).flatten()
    }
    // [I] Sora's own lockout and windows are the room's; through a
    // script he can always take a command (the menu shows it).
    fn can_decide_command(&self, object: u32, _command: u16) -> bool {
        object == PLAYER_OBJECT
    }
    fn command_chain(&self, command: u16) -> u16 {
        self.commands.get(&command).map_or(0, |c| c.0)
    }
    fn command_decider(&self, command: u16) -> u8 {
        self.commands.get(&command).map_or(0, |c| c.1)
    }
    fn command_flags(&self, command: u16) -> u32 {
        self.commands.get(&command).map_or(0, |c| c.2)
    }
    fn player_velocity(&self) -> Vec3 {
        self.facts.player_velocity
    }
    fn floor(&self, x: f32, z: f32, top: f32) -> Option<f32> {
        self.room?.floor(x, z, top)
    }
    /// A game map's COCT through the translated solver; the generated
    /// arena has none.
    fn collide(
        &self,
        body: &enemy::env::MapBody,
        from: Vec3,
        displacement: Vec3,
        airborne: bool,
        normal: Vec3,
        carry: enemy::env::Carry,
    ) -> Option<enemy::env::MapMove> {
        let super::RoomWorld::Map(map) = self.room? else {
            return None;
        };
        let body = ::collision::Body {
            radius: body.radius,
            height: body.height,
            offset: body.offset,
            mode: body.mode,
            class: body.class,
        };
        let m = map.body_move_riding(
            &body,
            from,
            displacement,
            airborne,
            normal,
            self.own_collider,
            (carry.displacement, carry.snap),
        );
        Some(enemy::env::MapMove {
            position: m.position,
            no_floor: m.no_floor,
            normal: m.normal,
            floor_mesh: m
                .floor_mesh
                .map(|(owner, mesh)| enemy::env::Riding { owner, mesh }),
        })
    }
    /// FUN_14040a0a0 on another object's mesh (the room's object meshes).
    fn ride(&self, riding: enemy::env::Riding, at: Vec3) -> Option<enemy::env::Ride> {
        let super::RoomWorld::Map(map) = self.room? else {
            return None;
        };
        let (carry, turn, lets_off) = map.ride_on((riding.owner, riding.mesh), at)?;
        Some(enemy::env::Ride {
            carry,
            turn,
            lets_off,
        })
    }
    // Objects the script made (`sysobj_appear`) carry their entry as the
    // model; only made enemies have motions of their own here. The word's
    // top bits name a hook table (`Sysobj::set_motion_hook`).
    fn clips(&self, model: u32) -> &dyn EnemyClips {
        let entry = enemy::sysobj::model_entry(model);
        let hook = (model >> enemy::sysobj::MODEL_ENTRY_BITS) as i32 - 1;
        if entry == 0 {
            return match self.clips.base.hook(hook) {
                Some(table) => table,
                None => &self.clips,
            };
        }
        match super::enemy_battle::made_kind(entry)
            .or_else(|| super::enemy_battle::made_part(entry))
        {
            Some(made) => match made.clips.hook(hook) {
                Some(table) => table,
                None => &*made.clips,
            },
            None => &NoClips,
        }
    }
    /// FUN_1403c7c10: the set's slot `hook` becomes the hook table (+0x160),
    /// looked for in the named object's own set: the host's, or a made
    /// object's or a stand-in's by its entry (B_EX170_LAST hooks table 251
    /// of P_EH000_LAST's set on Riku, L1484).
    fn motion_hook(&self, model: u32, hook: i32) -> bool {
        let entry = enemy::sysobj::model_entry(model);
        if entry == 0 {
            return self.clips.base.hook(hook).is_some();
        }
        super::enemy_battle::made_kind(entry)
            .or_else(|| super::enemy_battle::made_part(entry))
            .is_some_and(|made| made.clips.hook(hook).is_some())
    }
    fn player_position(&self) -> Vec3 {
        self.player
    }
    fn partner(&self) -> Option<(Vec3, f32, u16)> {
        self.facts.partner
    }
    fn party_member(&self, n: u32) -> Option<(Vec3, f32, u16)> {
        match n {
            0 => self.facts.partner,
            n => *self.facts.party_rest.get(n as usize - 1)?,
        }
    }
    fn player_motion_pulses(&self) -> Option<u8> {
        self.facts.player_pulses
    }
    fn object_camera_ticks(&self, entry: u32, name: [u8; 4]) -> Option<f32> {
        let cams = object_cameras().lock().ok()?;
        cams.get(&entry)?
            .iter()
            .find(|(n, _)| *n == name)
            .map(|&(_, t)| t)
    }
    fn player_yaw(&self) -> f32 {
        self.player_yaw
    }
    fn player_air(&self) -> bool {
        self.facts.player_air
    }
    fn player_riding(&self) -> Option<enemy::env::Riding> {
        self.facts.player_riding
    }
    fn player_form(&self) -> i32 {
        self.facts.player_form
    }
    /// Vertical segments only: the floor where it crosses the segment.
    fn line_hit(&self, from: Vec3, to: Vec3) -> Option<Vec3> {
        if from[0] != to[0] || from[2] != to[2] {
            return None;
        }
        let top = from[1].max(to[1]);
        let floor = self.room?.floor(from[0], from[2], top)?;
        (from[1].min(to[1]) <= floor && floor <= top).then_some([from[0], floor, from[2]])
    }
    /// A game map answers any segment for the given class; the generated
    /// arena keeps the vertical floor test.
    fn line_hit_polygon(&self, from: Vec3, to: Vec3, class: u32) -> Option<(Vec3, i32)> {
        self.line_hit_collider(from, to, class)
            .map(|(p, polygon, _)| (p, polygon))
    }
    /// FUN_14040c2b0: mask bit 16 takes the attack ray (FUN_140171090) with
    /// the mask's low 16 bits as its class, through the objects' meshes
    /// first; the record names the mesh it crossed.
    fn line_hit_collider(&self, from: Vec3, to: Vec3, class: u32) -> Option<(Vec3, i32, u32)> {
        match self.room? {
            super::RoomWorld::Map(map) if class >> 16 & 1 != 0 => map
                .attack_line(from, to, class & 0xffff)
                .map(|(h, collider)| (h.point, i32::from(h.polygon), collider)),
            super::RoomWorld::Map(map) => map
                .line(from, to, class)
                .map(|(p, poly)| (p, i32::from(poly), 0)),
            super::RoomWorld::Triangles(_) => self.line_hit(from, to).map(|p| (p, -1, 0)),
        }
    }
    fn collider_normal(&self, collider: u32, polygon: i32) -> Option<Vec3> {
        match self.room? {
            super::RoomWorld::Map(map) => {
                map.collider_normal(collider, u16::try_from(polygon).ok()?)
            }
            super::RoomWorld::Triangles(_) => None,
        }
    }
    fn collider_surface(&self, collider: u32, polygon: i32) -> Option<u32> {
        match self.room? {
            super::RoomWorld::Map(map) => {
                map.collider_surface(collider, u16::try_from(polygon).ok()?)
            }
            super::RoomWorld::Triangles(_) => None,
        }
    }
    fn map_normal(&self, polygon: i32) -> Option<Vec3> {
        match self.room? {
            super::RoomWorld::Map(map) => map.polygon_normal(u16::try_from(polygon).ok()?),
            super::RoomWorld::Triangles(_) => None,
        }
    }
    fn map_surface(&self, polygon: i32) -> Option<u32> {
        match self.room? {
            super::RoomWorld::Map(map) => map.polygon_surface(u16::try_from(polygon).ok()?),
            super::RoomWorld::Triangles(_) => None,
        }
    }
    fn target_position(&self, _id: u32) -> Option<Vec3> {
        None
    }
    fn walk_path(
        &self,
        unit: Option<u32>,
        key: enemy::route::PathKey,
    ) -> Option<enemy::route::WalkPath> {
        super::area_units::current()?.path(unit, key)
    }
    fn walk_unit(&self, id: u32) -> Option<u32> {
        super::area_units::current()?.unit_of_point(id)
    }
    fn unit_zone_hit(&self, unit: u32) -> Option<bool> {
        super::area_units::zone_hit(unit)
    }
    fn target_radius(&self, id: u32) -> Option<f32> {
        (id == ENEMY).then_some(self.facts.enemy_radius)
    }
    // The generated development arena is flat and has no step obstacles.
    fn check_step(&self, _: Vec3, _: Vec3, _: f32, _: f32, _: f32) -> Option<u8> {
        Some(0)
    }
    // The arena keeps enemies in the room.
    fn no_leave(&self) -> bool {
        true
    }
    fn player_invulnerable(&self) -> bool {
        self.facts.player_star
    }
    fn lock_range(&self) -> Option<f32> {
        self.facts.lock_range
    }
    /// FUN_1403b50f0 for Sora: 0x4000 his origin, 0x4001 the centre of his
    /// first enabled OBJ shape, both with his rotation, in the script's
    /// (engine) frame: the scene's (x, -y, -z) and the engine heading
    /// pi - yaw, plus pi (`enemy_combat::origin_offset`). [U] His
    /// skeleton's own bones are not handed over.
    fn bone_matrix(&self, object: u32, bone: u32) -> Option<[f32; 16]> {
        // The object's own skeleton: its origin (0x4000) or a posed bone.
        // Another fighter's object brings its own pose.
        let lent = || self.lent_poses.iter().find(|(id, _)| *id == object);
        let own = self.own_pose.filter(|&(own, _)| own == object);
        if let Some(pose) = own.map(|(_, p)| p).or_else(|| lent().map(|(_, p)| p))
            && object != PLAYER_OBJECT
        {
            let code = i32::try_from(bone).ok()?;
            // 0x4001 / 0x4009: the object's matrix moved to its body centre
            // or heal point (its first kind-1 / kind-9 collision centre).
            let centre = match code {
                0x4001 => Some(pose.centres[0]),
                0x4009 => Some(pose.centres[1]),
                _ => None,
            };
            if let Some(at) = pose.body.filter(|_| code == 0x4001) {
                return super::enemy_combat::mesh_matrix(0x4000, &pose.bones, at, pose.yaw);
            }
            if let Some(c) = centre {
                let at = pose.position + glam::Quat::from_rotation_y(pose.yaw) * c;
                return super::enemy_combat::mesh_matrix(0x4000, &pose.bones, at, pose.yaw);
            }
            return super::enemy_combat::mesh_matrix(code, &pose.bones, pose.position, pose.yaw);
        }
        let lift = match (object, bone) {
            (PLAYER_OBJECT, 0x4000) => 0.,
            (PLAYER_OBJECT, 0x4001) => self.facts.player_centre,
            _ => return None,
        };
        let (s, c) = (-self.player_yaw).sin_cos();
        let p = self.player;
        Some([
            c,
            0.,
            -s,
            0.,
            0.,
            1.,
            0.,
            0.,
            s,
            0.,
            c,
            0.,
            p[0],
            -(p[1] + lift),
            -p[2],
            1.,
        ])
    }
    fn area_world(&self) -> i32 {
        self.facts.place.map_or(2, |p| p.0)
    }
    fn area_number(&self) -> i32 {
        self.facts.place.map_or(0, |p| p.1)
    }
}

/// An attack object a script placed, as the host sees it.
#[derive(Clone, Copy, Debug)]
pub struct ScriptAttack {
    pub slot: usize,
    pub serial: u64,
    pub id: i32,
    pub extra: i32,
    /// The combo group the script gave `attack_new` (its third argument,
    /// often one `attack_new_combo_group` handed out); negative for none.
    pub group: i32,
    pub position: Vec3,
    pub previous: Option<Vec3>,
    pub radius: f32,
    /// Sora's team (1) is in the attack's team mask.
    pub hits_sora: bool,
    /// The attack's team mask (+0x39).
    pub teams: u8,
    /// What its hits measure their direction from: a script's attack is a
    /// `YS::ATTACK_MAGIC` (FUN_1404373e0).
    pub strike: combat::StrikeFrom,
    /// A reaction command the attack carries (`attack_set_rc`,
    /// FUN_140437b70: +0x11c the command, +0x120 / +0x124 the sphere's
    /// radius and height, +0x128 the offset from its position).
    pub rc: Option<ScriptRc>,
}

/// An attack-borne reaction command (FUN_140407b40's view of an attack).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ScriptRc {
    pub command: u16,
    pub radius: f32,
    pub height: f32,
    pub offset: Vec3,
}

/// An effect a script started: element `id` of the enemy's own container.
#[derive(Clone, Copy, Debug)]
pub struct ScriptEffect {
    pub id: u16,
    /// Where it was placed (`obj_effect_start_pos`); `None` follows the enemy.
    pub at: Option<Vec3>,
}

/// A script's request about its own object's meshes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Occ {
    /// `obj_enable_occ` / `obj_disable_occ` (bone None, FUN_14042c440 /
    /// FUN_14042c470) and their `_bone` forms (FUN_14042c4a0 /
    /// FUN_14042c4d0): on or off.
    Switch(Option<i32>, bool),
    /// `obj_clear_occ` (FUN_14042c500): the meshes are gone.
    Clear,
}

/// See [`ScriptBrain::take_reports`].
#[derive(Debug, Default)]
pub struct ScriptReports {
    pub sounds: Vec<(i32, Vec3)>,
    pub voices: Vec<(i32, i32)>,
    pub services: Vec<&'static str>,
    pub unsupported: Vec<&'static str>,
    /// `obj_enable_occ` / `obj_disable_occ` and their `_bone` forms on the
    /// script's own object, and `obj_clear_occ`.
    pub occ: Vec<Occ>,
    /// What the final Xemnas's lasers touched: "struck" or "reflected",
    /// and whom (Sora is [`PLAYER_OBJECT`], the partner [`LASER_PARTNER`]).
    pub laser: Vec<(&'static str, u32)>,
    /// The crowd of lasers as this tick left it, for its effects to draw.
    pub crowd: Option<enemy::traps::laser::Crowd>,
    /// Frame event 31 (FUN_14040dd70 case 0x1f -> FUN_1403eefc0): the
    /// vibration ids the object's motions reached.
    pub vibrations: Vec<u8>,
    /// See [`ScriptBrain::player_body`].
    pub player_body: Vec<(&'static str, [u32; 8])>,
    /// See [`ScriptBrain::sound_loops`].
    pub sound_loops: Vec<(i32, Vec3, u32)>,
    /// See [`ScriptBrain::sound_fades`].
    pub sound_fades: Vec<(u32, i32)>,
    /// See [`ScriptBrain::ambient_heard`].
    pub ambient_heard: Option<bool>,
    /// See [`ScriptBrain::treasures`].
    pub treasures: Vec<u32>,
}

/// What the crowd's effects wrote back into its lists when they drew (the
/// frames they stepped, the alphas of shapes that ended): the beams' looks
/// and the struck, reflected and gone marks' looks, in list order.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LaserLooks {
    pub actor: u64,
    pub beams: Vec<[u8; 4]>,
    pub marks: [Vec<[u8; 4]>; 3],
}

/// FUN_1404373e0's view of a script's attack: a line (+0x8 bit 5), its
/// movement when it moved (bit 2: position − previous position), and its
/// position.
pub fn attack_strike_from(a: &enemy::attack::Attack) -> combat::StrikeFrom {
    use enemy::attack::flag;
    let v = |p: [f32; 4]| [p[0], p[1], p[2]];
    combat::StrikeFrom::Magic {
        line: a.flags & flag::LINE != 0,
        motion: (a.flags & flag::MOVED_FAR != 0).then(|| {
            [
                a.position[0] - a.previous[0],
                a.position[1] - a.previous[1],
                a.position[2] - a.previous[2],
            ]
        }),
        centre: v(a.position),
    }
}

/// An attack a script applied to Sora directly: its slot, its parameter ids
/// and combo group, and where it strikes from. (Taken as it struck: the
/// script may free it at once.)
pub type DirectStrike = (usize, [i32; 3], combat::StrikeFrom);

fn direct_strike(a: &enemy::attack::Attack) -> ([i32; 3], combat::StrikeFrom) {
    ([a.param_id, a.param_extra, a.group], attack_strike_from(a))
}

/// The attack objects a world's scripts have placed.
pub fn script_attacks(world: &EnemyWorld) -> Vec<ScriptAttack> {
    use enemy::attack::flag;
    world
        .attacks
        .iter()
        .enumerate()
        .filter_map(|(slot, a)| {
            let a = a.as_ref()?;
            if a.flags & flag::HAS_POSITION == 0 && a.flags & flag::LINE == 0 {
                return None;
            }
            let v = |p: [f32; 4]| [p[0], p[1], p[2]];
            Some(ScriptAttack {
                slot,
                serial: a.serial,
                id: a.param_id,
                extra: a.param_extra,
                group: a.group,
                position: v(a.position),
                previous: Some(v(a.previous)),
                radius: a.current_radius(),
                hits_sora: a.can_hit_team(SORA_TEAM),
                teams: a.team_mask,
                strike: attack_strike_from(a),
                rc: (a.rc.0 > 0).then(|| ScriptRc {
                    command: a.rc.0 as u16,
                    radius: a.rc.1,
                    height: a.rc.2,
                    offset: v(a.reaction_offset),
                }),
            })
        })
        .collect()
}

/// The spawn record's byte +0x31 as FUN_1403b3080 hands it out by world
/// (`DAT_140717008`): Halloween Town's presents, Port Royal's medals. [U]
/// Port Royal's byte on an object that isn't a battle object scatters medals
/// at it (FUN_14040b6c0), which isn't built.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Carried {
    pub medals: i32,
    pub presents: i32,
    /// The spawn record's reaction command (+0x2c): what a REACTION shape
    /// with argument 0x83 offers (rc::shape_command).
    pub command: u16,
    /// The record's spawn type (+0x1c), which a script asks for as the way
    /// it appears (FUN_1403b50d0): 2 comes into being, the others stand
    /// there. None: no record.
    pub appear: Option<u8>,
}

impl Carried {
    /// World 0x0e (nm) and 0x10 (ca) read the byte; the others ignore it.
    pub fn of(world: u8, byte: u8) -> Self {
        match (world, byte) {
            (_, 0) => Self::default(),
            (0x0e, n) => Self {
                presents: n.into(),
                ..Self::default()
            },
            (0x10, n) => Self {
                medals: n.into(),
                ..Self::default()
            },
            _ => Self::default(),
        }
    }
}

/// How the engine builds the object around its script (FUN_1403df930):
/// the class from the objentry type, the entry id, and the tables its traps
/// read.
#[derive(Clone, Debug, Default)]
pub struct ScriptSetup {
    pub object_type: u8,
    pub entry_id: u32,
    pub sheets: Option<super::enemy_combat::EnmpSheets>,
    pub patn: Vec<[u8; 32]>,
    /// The spawn record's serial (+0x9f0 -> +0x1e) when an area placed the
    /// object; 0 otherwise.
    pub spawn_serial: u16,
    /// The spawn record's arguments 1 and 2 (entity +0x20 and +0x24), which
    /// FUN_1403b3080 copies to unit arguments 1 and 2 (+0x9f8, +0x9fc).
    pub spawn_args: [i32; 2],
    /// What the spawn record's byte +0x31 hands the object (FUN_1403b3080).
    pub carried: Carried,
    /// The objentry character id (+0x4c).
    pub character: u16,
    /// The objentry weight (+0x50).
    pub entry_weight: f32,
    /// The objentry's +0x48 word (bit 3: it flies, `obj_is_entry_fly`).
    pub entry_flags: u16,
    /// The objentry's +0x4a (2: a large target).
    pub target_type: u8,
    /// Its id in the engine's list ([`next_fighter_id`]); 0 for an object
    /// alone in its world.
    pub object_id: u32,
}

/// Fighters' own objects take ids from 1 and what their scripts make from
/// here, so a handle names one object across their worlds.
const MADE_IDS: u32 = 0x200;

/// The id of a new fighter's object.
pub fn next_fighter_id() -> u32 {
    static NEXT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed) % (MADE_IDS - 1) + 1
}

fn next_made_id() -> u32 {
    static NEXT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed) % (enemy::world::OBJECT_IDS - MADE_IDS)
        + MADE_IDS
}

/// The teamwork blocks all fighters share (DAT_142ae75d0).
pub fn fighters_teamwork() -> Arc<std::sync::Mutex<enemy::world::Teamwork>> {
    static STORE: std::sync::OnceLock<Arc<std::sync::Mutex<enemy::world::Teamwork>>> =
        std::sync::OnceLock::new();
    STORE.get_or_init(Default::default).clone()
}

/// An enemy a script made, as the gallery draws it.
#[derive(Clone, Copy, Debug)]
pub struct MadeFighter {
    pub id: u32,
    pub entry: u32,
    pub position: Vec3,
    pub yaw: f32,
    pub slot: usize,
    pub tick: u32,
    pub blending: bool,
    pub alpha: f32,
    pub hidden: bool,
}

/// A made object whose entry's motions were read, as it is drawn.
pub fn made_fighter(o: &Object) -> Option<MadeFighter> {
    let entry = enemy::sysobj::model_entry(o.sys.model);
    (!o.sys.gone && super::enemy_battle::made_kind(entry).is_some()).then(|| MadeFighter {
        id: o.id,
        entry,
        position: o.sys.position,
        yaw: o.sys.yaw,
        slot: o.sys.motion.slot,
        tick: o.sys.motion.tick,
        blending: o.sys.motion.blend_weight().is_some(),
        alpha: o.sys.fade.value,
        hidden: o.sys.hidden || o.sys.hidden_parts == u32::MAX,
    })
}

fn gate_of(sys: &Sysobj) -> super::enemy_battle::HitGate {
    super::enemy_battle::HitGate {
        ignores: sys.active_patterns() & 1 << 13 != 0,
        invulnerable: sys.invulnerable(),
        weakness: sys.stats.weakness,
        no_damage_effect: sys.flags & 0x200 != 0,
    }
}

pub struct ScriptBrain {
    setup: ScriptSetup,
    world: EnemyWorld,
    object: Box<Object>,
    /// What stands in `object` while the object is lent to another fighter's
    /// world, and the made objects lent with it.
    stub: Option<Box<Object>>,
    lent_made: Vec<u32>,
    clips: Arc<Clips>,
    /// Lengths of the captured motions (see [`ClipView`]).
    captured: std::collections::HashMap<usize, u32>,
    /// The ones of them that keep him from harm from their first frame.
    captured_star: std::collections::HashSet<usize>,
    /// Frame trigger 7 of the motions it captures for Sora, by slot.
    capture_events: CaptureEvents,
    payload: Vec<u8>,
    spawn: Vec3,
    player: Vec3,
    /// Sora's heading, set by the host before each tick.
    pub player_yaw: f32,
    /// Where Sora stood last tick, for his velocity (`player_velocity`).
    last_player: Option<Vec3>,
    /// The game state the host passes in before each tick.
    pub facts: HostFacts,
    /// The object's OBJ radius for the wall test (EnemyCombat::wall_radius).
    pub wall_radius: f32,
    /// Faults the interpreter or a missing trap reported, for the host log.
    pub fault: Option<String>,
    /// Effects the script started since the host last took them.
    pub effects: Vec<ScriptEffect>,
    /// Voice lines the script asked for (id, argument), for the host log.
    pub voices: Vec<(i32, i32)>,
    /// Vibration ids its motions' frame events 31 reached.
    pub vibrations: Vec<u8>,
    /// Sound effects the script asked for (`obj_play_se`): id and place.
    pub sounds: Vec<(i32, Vec3)>,
    /// `obj_play_se_loop` (6:70): id, place and the handle the script keeps.
    pub sound_loops: Vec<(i32, Vec3, u32)>,
    /// `obj_fadeout_se` (6:71): a kept handle and the fade's length in the
    /// sound system's units (0 stops it).
    pub sound_fades: Vec<(u32, i32)>,
    /// `sound_set_bgse_volume` (0:104): the room's ambient bed is heard
    /// (`true`) or muted, the last call this tick.
    pub ambient_heard: Option<bool>,
    /// `treasure_get` (1:362): the event-gift rows the script gave.
    pub treasures: Vec<u32>,
    /// Prize rows the script scattered (`obj_scatter_prize`) and where the
    /// scattering object stood.
    pub prizes: Vec<(i32, Vec3)>,
    /// `prize_appear_num` (1:342): prizes of one kind, how many and where.
    pub prize_orbs: Vec<(u8, u32, Vec3)>,
    /// `obj_scatter_prize_tr` (1:278), `prize_appear_tr` (1:279) and
    /// `prize_appear_xaldin` (1:363): whose pool, how many, and where.
    pub pool_prizes: Vec<(OrbModel, u32, Vec3)>,
    /// `obj_scatter_prize_mu` (1:226): what the prizes are worth, and where.
    pub mulan_prizes: Vec<(f32, Vec3)>,
    /// `prize_get_all_tr` (1:327): the prizes lying out fly into this
    /// object (`None`: the caller itself), or to where another one stood.
    pub tr_take_all: Vec<Option<Vec3>>,
    /// `bg_set_belt_conveyor` (1:158) and `bg_set_uvscroll_speed` (1:159):
    /// the belts' vector and the map's UV scroll speed, for the room.
    /// `bg_set_animation_speed` (1:326, FUN_14042ec80) sets the same speed
    /// at once: FUN_1401a8700 with kind 2 (kn::UVScrollWork) on the bg
    /// model, and FUN_14016ef90 on every map object's model (+0x1b8).
    pub bg_belt: Option<[f32; 3]>,
    /// `bg_hide` (1:36, false) and `bg_show` (1:37, true): the map groups
    /// it switched, in order, for the room.
    pub bg_groups: Vec<(u8, bool)>,
    pub bg_uv_speed: Option<f32>,
    /// `command_disable_group` (1:365, true) and `command_enable_group`
    /// (1:366, false) with their group, in call order.
    pub command_groups: Vec<(bool, u32)>,
    /// `event_layer_off` (1:354), `event_layer_on` (1:356),
    /// `command_enable` (1:334) and `command_enable_item` (1:322), in call
    /// order.
    pub menu_switches: Vec<&'static str>,
    /// Names of the engine services the script called that are not translated.
    pub unsupported: std::collections::BTreeSet<&'static str>,
    /// Names of the requests the script made of subsystems this host does not
    /// have (camera, screen, mission HUD, party, prizes).
    pub services: std::collections::BTreeSet<&'static str>,
    /// The motion events (range or frame, kind) the engine passed on and
    /// nothing here carries out, for the unattended logs.
    pub motion_events: std::collections::BTreeSet<(bool, u8)>,
    /// What the host has already reported, so each name is reported once.
    reported: std::collections::BTreeSet<&'static str>,
    /// The attacks the script applied to Sora directly (`attack_strike`),
    /// for the host's hit resolution to take.
    pub strikes: Vec<DirectStrike>,
    /// The lasers' attack objects of the last frame, freed on the next
    /// (FUN_1403d0eb0 frees each at once; the host's hit resolution reads
    /// it after this tick), and what they touched this frame.
    laser_attacks: Vec<usize>,
    laser_log: Vec<(&'static str, u32)>,
    /// Attack slots the script's objects applied to the enemy's stand-in
    /// directly (Chicken Little's fireworks), or a battle actor's script to
    /// the actor itself, with their ATKP ids and serials.
    pub enemy_strikes: Vec<(usize, [i32; 2], u64, Option<Vec3>)>,
    /// Stitch's MP specials not yet carried out (FUN_1403c2040 on Sora).
    pub mp_refills: u32,
    /// Trap 1:277 ran: Tinker Bell stands Sora up (FUN_1403aa8d0).
    pub reraises: u32,
    /// Genie's new form number (FUN_1403ddfb0) for the host to keep.
    pub genie_form: Option<u8>,
    /// The capture form and the Gambler's dice and card requests on Sora
    /// (`super::capture_form`), with their words, in call order.
    pub player_body: Vec<(&'static str, [u32; 8])>,
    /// The summon's limit while it runs (its own script as the program).
    limit: Option<enemy::limit_scene::Scene>,
    /// The command records for the motion-window test.
    commands: CommandWindows,
    /// The commands the script offers this tick (`command_override`'s
    /// records: 0 Attack's row, 1 the reaction, 2 the Limit row) and each
    /// record's target.
    pub offers: [Option<u16>; 8],
    pub offer_targets: [Option<u32>; 8],
    /// The script's effects as the room plays them.
    pub fx: BrainFx,
    /// Event signals the script's objects posted (FUN_1403aabe0: code and
    /// argument), for the host's mission and area scripts.
    pub signals: Vec<(i32, i32)>,
    /// What the script did to Sora: the motions of its set it captured him
    /// into (slot, blend), and the motions it queued behind them.
    pub sora_captures: Vec<(i32, f32)>,
    /// Captures of Sora by an object the script made (its entry, slot,
    /// blend): the slot is of that object's own set, not this one's
    /// (Zexion's orb, B_EX410, holds him in its slot 255).
    made_captures: Vec<(u32, i32, f32)>,
    /// The slot this script last captured Sora into and the ticks it has
    /// played (`capture_script_events`).
    sora_capture_clock: Option<(i32, u32)>,
    pub sora_pushed: Vec<(usize, f32)>,
    /// Falls a hook thread started on Sora (`obj_fly_to_jump`), with the
    /// fall and land motions it named; whether his stand-in was falling.
    pub sora_falls: Vec<(i32, i32)>,
    /// `method_obj_jump` on Sora: heading, apex height and speed.
    pub sora_jumps: Vec<([f32; 3], f32, f32)>,
    /// `obj_set_movement` (1:111) on Sora: the heading and speed his
    /// jump's flight takes this tick.
    pub sora_steer: Option<([f32; 3], f32)>,
    /// `obj_move_request` (1:89, FUN_1403b9a70) on Sora: this tick's move
    /// request (+0xa58 heading, +0xa64 speed), which FUN_1403b89a0 adds to
    /// his movement times the frame time.
    pub sora_request: Option<([f32; 3], f32)>,
    /// Where the script put Sora and the heading it gave him
    /// (`obj_reset_pos` / `obj_set_dir` on him; Marluxia's Lob Scythe
    /// puts him at the arena's centre before its capture).
    pub sora_placed: Option<Vec3>,
    /// What carries him this tick: the frame his motion's root is in.
    pub sora_carried: Option<glam::Mat4>,
    /// Where the holder stood the last tick it carried him: his way out of
    /// its hold starts there (FUN_1403da250).
    pub sora_carried_from: Option<Vec3>,
    /// A command he took had this script take hold of him since its last tick.
    sora_just_taken: bool,
    /// Party members the script placed (`obj_set_pos` and the like on a
    /// member's stand-in): party list entry and place, for the host to
    /// stand the member there.
    pub members_placed: Vec<(u32, Vec3)>,
    /// Their headings, and the motions the script started on them (entry,
    /// slot, blend), told by each stand-in's motion serial against the one
    /// it had before the tick.
    pub members_faced: Vec<(u32, f32)>,
    pub members_motions: Vec<(u32, usize, f32)>,
    member_serials: Vec<(u32, enemy::world::ObjId, u64)>,
    /// The party member's stand-in while this script's thread is hooked on
    /// it (`obj_hook`, +0xd48): the script leads it and the member follows
    /// (boss.rs). Refreshed at the end of each tick.
    pub partner_held: Option<HeldMember>,
    pub sora_faced: Option<f32>,
    /// `obj_sysjump` on Sora: the upward speeds of the falls to start.
    pub sora_sysjumps: Vec<f32>,
    /// `sysobj_motion_start` on Sora: his own motion slot and blend.
    pub sora_motion_starts: Vec<(usize, f32)>,
    /// `obj_idle` on Sora: his held reaction command is cleared.
    pub sora_idle: bool,
    proxy_falling: bool,
    /// HP changes (`obj_add_hp`: delta) and MP charges
    /// (`obj_start_mpdrive`: the factor) the script made on Sora.
    pub sora_hp: Vec<i32>,
    pub sora_mpdrive: Vec<f32>,
    /// The messages `trap_tutorial_open` (1:296) asked to show.
    pub tutorials: Vec<u32>,
    /// Puzzle pieces `jigsaw_get` gave (1:364): (puzzle, piece).
    pub jigsaw: Vec<(u8, u8)>,
    /// Presentation requests for the host: the trap's name, the object it
    /// names and its argument words.
    pub presentations: Vec<(&'static str, Option<u32>, [u32; 8])>,
    /// Object cameras the script started (`obj_camera_start`, 1:157 /
    /// 1:219, and its global form 1:164) since the host last looked.
    pub cameras: Vec<CameraStart>,
    /// `camera_cancel` (1:223) since the host last looked: whether the
    /// field camera keeps the event's last view.
    pub camera_cancels: Vec<bool>,
    /// The scope camera's calls (camera mode 7) since the host last looked,
    /// in order.
    pub scope_calls: Vec<ScopeCall>,
    /// The calls on the pictures this script showed since the host last
    /// looked, in order (`summon_picture`).
    pub picture_calls: Vec<PictureCall>,
    /// `obj_hook_command_image` (true) / `obj_reset_command_image` (false)
    /// on this object since the host last looked.
    pub command_image: Option<bool>,
    /// `obj_set_special_command` (the sheet mode) / `obj_reset_special_command`
    /// (`None`) on this object since the host last looked.
    pub special_command: Option<Option<u8>>,
    /// See [`ScriptReports::occ`].
    pub occ: Vec<Occ>,
    /// Its own collider id once its meshes joined the map (the host sets
    /// it): its body never meets them.
    pub collider: Option<u32>,
    /// Its bones as the host last posed them (`set_own_pose`).
    own_pose: Option<OwnPose>,
    /// Those of the other fighters' objects lent to it (`lend_objects`).
    lent_poses: Vec<(u32, OwnPose)>,
    /// What the host last logged the object riding (obj+0x9d8).
    pub ride_seen: Option<enemy::env::Riding>,
    /// The mixer key of each `obj_play_se_loop` handle the script holds,
    /// until `obj_fadeout_se` ends it.
    pub sound_loop_keys: std::collections::HashMap<u32, u32>,
}

/// The party member's stand-in as a hooked script thread leaves it each tick
/// (B_EX170_LAST's Riku while Sora is held in the dark): where it stands and
/// faces in the engine frame, and the slot of the member's own set it plays
/// (`None` while a capture holds it), with that motion's clock.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HeldMember {
    pub position: Vec3,
    pub yaw: f32,
    pub motion: Option<usize>,
    pub tick: u32,
    pub serial: u64,
    pub blend: f32,
    /// In the air by its physics (`obj_is_air`'s side).
    pub air: bool,
}

/// An object camera a script started (FUN_1403db2f0): the object entry
/// whose archive holds the event, the event's name and the object its base
/// follows (None: the base stays the identity).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CameraStart {
    pub entry: u32,
    pub name: [u8; 4],
    pub base: Option<u32>,
}

/// A script's call on a picture (a scene of an object's 2LD).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PictureCall {
    /// 1:285 `obj_show_picture`: the object's scene, under this handle.
    Show {
        object: Option<u32>,
        scene: usize,
        handle: u32,
    },
    /// 1:290 `picture_change` (FUN_1402ec550): the task restarts on this
    /// scene, with no scene after it.
    Change { handle: u32, scene: usize },
    /// 1:315 `picture_set_pos` (FUN_1401679b0 -> FUN_140195020): the task's
    /// position, the floats cut to integers.
    Pos { handle: u32, at: [i32; 2] },
}

/// A script's call on the scope camera (camera mode 7).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ScopeCall {
    /// 1:281 `camera_begin_scope` (FUN_1401778d0): the mode starts on the
    /// calling object, its eye this far above the object.
    Begin { height: f32 },
    /// 1:283 `camera_end_scope` (FUN_140177960): mode 0 again, if mode 7
    /// still runs.
    End,
    /// 1:312 `camera_set_scope_zoom` (DAT_140abe5dc).
    Zoom(f32),
    /// 1:313 `camera_set_scope_closeup_distance` (DAT_140abe5e0).
    Closeup(f32),
    /// 1:314 `camera_set_scope_target_pos` (FUN_1401779a0), room frame; a
    /// NaN word becomes 0.
    Target([f32; 3]),
}

/// Sora's object entry (P_EX100) for a camera a script starts on him.
pub const PLAYER_ENTRY: u32 = 0x54;

/// Each object entry's named cameras (its `obj/<model>.a.us` archive, BAR
/// type 22: event scripts) and how many ticks each runs to its EndFrame
/// (event frames at 30 a second). Filled as the scripts load.
type CameraTable = std::sync::Mutex<std::collections::HashMap<u32, Vec<([u8; 4], f32)>>>;

fn object_cameras() -> &'static CameraTable {
    static CAMERAS: std::sync::OnceLock<CameraTable> = std::sync::OnceLock::new();
    CAMERAS.get_or_init(Default::default)
}

/// Read an object's cameras for [`object_cameras`]. [I] The language
/// archive is the US one, as the room's other object archives.
fn register_cameras(source: &ProbeSource, model: &str, entry: u32) {
    if let Ok(cams) = object_cameras().lock()
        && cams.contains_key(&entry)
    {
        return;
    }
    let mut found = Vec::new();
    if let Ok(bytes) = super::enemy_prepare::read(source, &format!("obj/{model}.a.us"))
        && let Ok(table) = bar::read_bar(&bytes)
    {
        for e in table.entries.iter().filter(|e| e.entry_type == 22) {
            let Some(b) = usize::try_from(e.offset)
                .ok()
                .and_then(|at| bytes.get(at..at + e.size as usize))
            else {
                continue;
            };
            let end = data::event_script::read(b).ok().and_then(|cmds| {
                cmds.iter().find_map(|c| match c {
                    data::event_script::Command::EndFrame { frame, .. } => Some(*frame),
                    _ => None,
                })
            });
            if let Some(end) = end.filter(|&f| f > 0) {
                let ticks =
                    f32::from(end) * crate::cutscene::TICK_HZ as f32 / crate::cutscene::EVENT_FPS;
                found.push((e.name_bytes, ticks));
            }
        }
    }
    if let Ok(mut cams) = object_cameras().lock() {
        cams.insert(entry, found);
    }
}

/// [Rewrite] The program of an object the game runs without one (the field
/// carpet): its name, no work, the usual stack and temporaries, and an
/// empty trigger table, so OBJ_INIT and MAIN are absent and it runs nothing.
fn no_program(model: &str) -> Vec<u8> {
    let mut p = vec![0u8; 36];
    let name = model.trim_end_matches('\0').to_ascii_lowercase();
    let n = name.len().min(15);
    p[..n].copy_from_slice(&name.as_bytes()[..n]);
    p[20..24].copy_from_slice(&0x200u32.to_le_bytes());
    p[24..28].copy_from_slice(&0x100u32.to_le_bytes());
    p
}

pub fn script_payload(source: &ProbeSource, model: &str) -> Result<Vec<u8>, String> {
    // The archive is read once for the source (`enemy_prepare`).
    let bytes = super::enemy_prepare::read(source, &format!("obj/{model}.mdlx"))?;
    let table = bar::read_bar(&bytes).map_err(|e| e.to_string())?;
    let entry = table
        .entries
        .iter()
        .find(|e| e.entry_type == 3 && e.offset >= 0 && e.size != 0)
        .ok_or("the model has no object script")?;
    let start = entry.offset as usize;
    bytes
        .get(start..start + entry.size as usize)
        .map(<[u8]>::to_vec)
        .ok_or_else(|| "object script outside the archive".into())
}

/// The HIT spheres (kind 2, group 0) of a model's collision table (BAR
/// type 23): model-space offset raised by the entry's height offset, and
/// radius. [I] Bone-bound entries are taken at the model origin: the made
/// objects that use them (B_EX360) have no skeleton loaded here.
pub fn hit_spheres(source: &ProbeSource, model: &str) -> Vec<([f32; 3], f32)> {
    let read = || -> Option<Vec<([f32; 3], f32)>> {
        let mut library = Library::open(source).ok()?;
        let bytes = library.read(&format!("obj/{model}.mdlx")).ok()?;
        let table = bar::read_bar(&bytes).ok()?;
        let entry = table
            .entries
            .iter()
            .find(|e| e.entry_type == 23 && e.offset >= 0 && e.size != 0)?;
        let start = entry.offset as usize;
        let collision =
            data::object_collision::read(bytes.get(start..start + entry.size as usize)?).ok()?;
        Some(
            collision
                .iter()
                .filter(|e| e.kind == data::object_collision::HIT && e.group == 0)
                .map(|e| {
                    let mut at = bevy::math::Vec3::from_array(e.position.map(f32::from));
                    if e.bone == 0x4000 {
                        at = super::enemy_combat::origin_offset(at);
                    }
                    (
                        [at.x, at.y + f32::from(e.position_height), at.z],
                        f32::from(e.radius),
                    )
                })
                .collect(),
        )
    };
    read().unwrap_or_default()
}

/// The trigger an area world script runs once as it starts (FUN_1403f4a20:
/// FUN_1403e1840(script, 2)); the story's item and ability scripts do all
/// their work there.
const WORLD_SCRIPT_START: i32 = 2;

/// An object a script made that Sora's attacks can hit: its id and its HIT
/// spheres in the scene.
#[derive(Clone, Debug)]
pub struct MadeTarget {
    pub id: u32,
    /// Its place and heading, for a hit's direction (FUN_1403ce740).
    pub position: bevy::math::Vec3,
    pub yaw: f32,
    pub spheres: Vec<(bevy::math::Vec3, f32)>,
}

impl ScriptBrain {
    /// The `eh22_path_*` walker of this script's world (minigame_room.rs
    /// keeps the final ride in step with it).
    pub fn eh22_mut(&mut self) -> &mut enemy::world::Eh22 {
        &mut self.world.eh22
    }

    #[allow(clippy::too_many_arguments)]
    pub fn load(
        source: &ProbeSource,
        model: &str,
        position: Vec3,
        yaw: f32,
        stats: combat::TargetStats,
        sstm: actor_physics::Sstm,
        clips: Arc<Clips>,
        setup: ScriptSetup,
        spawner: Option<Box<dyn enemy::world::Spawner>>,
        adopted: Option<Box<Object>>,
    ) -> Result<Self, String> {
        let mut payload = match script_payload(source, model) {
            Err(_) if super::carpet_room::is_field_carpet(setup.entry_id) => no_program(model),
            p => p?,
        };
        // A made enemy's own object (`data::enemy_pattern::Made`): its
        // pattern in its own copy of the script, the model's file left as
        // it is. A pattern the script cannot take is said and left out.
        if let Some(made) = data::enemy_pattern::made(setup.entry_id)
            && let Some(pattern) = &made.pattern
        {
            match data::enemy_pattern::patch_script(&payload, pattern) {
                Ok(patched) => payload = patched,
                Err(why) => eprintln!(
                    "The attack pattern of object {} ({model}) was left out: {why}",
                    setup.entry_id
                ),
            }
        }
        register_cameras(source, model, setup.entry_id);
        if setup.object_id != 0 {
            super::enemy_battle::register_fighter_kind(setup.entry_id, &clips);
        }
        let mut brain = Self::fresh(setup, clips, payload, position);
        // The spawner is there for OBJ_INIT's own `sysobj_appear` (M_EX870's).
        brain.world.spawner = spawner;
        match adopted {
            Some(object) => brain.adopt(object, stats, sstm),
            None => brain.build(position, yaw, stats, sstm, &mut ScriptRandom::default())?,
        }
        Ok(brain)
    }

    /// A mission's script (`msn/<language>/<name>.bar` type 3): it stands in the
    /// engine's list, and the fighters lend it their objects as they do each
    /// other.
    pub fn mission(payload: Vec<u8>) -> Result<Self, String> {
        let setup = ScriptSetup {
            object_type: 0,
            entry_id: 0,
            sheets: None,
            patn: Vec::new(),
            spawn_serial: 0,
            spawn_args: [0; 2],
            carried: Carried::default(),
            character: 0,
            entry_weight: 0.,
            entry_flags: 0,
            target_type: 0,
            object_id: next_fighter_id(),
        };
        let clips = Arc::new(Clips::default());
        let mut brain = Self::fresh(setup, clips, payload, [0.; 3]);
        brain.fresh_world();
        let id = brain.setup.object_id;
        brain.object = Object::spawn_unit(id, &brain.payload, Sysobj::bare())
            .map(Box::new)
            .map_err(|e| format!("mission script rejected: {e:?}"))?;
        Ok(brain)
    }

    /// The save's flag words the gimmick natives read and set (0:57 /
    /// 0:59, DAT_1409abcb0).
    pub fn save_flags_mut(&mut self) -> &mut Vec<u32> {
        &mut self.world.save_flags
    }

    /// Its object's id in the engine's list.
    pub fn object_id(&self) -> u32 {
        self.object.id
    }

    /// FUN_1403aaf30's test, kind 1: pool 0's HP is at or below its floor.
    pub fn hp_at_floor(&self) -> bool {
        self.object.sys.pool(0).is_some_and(|p| p.hp <= p.min)
    }

    /// FUN_1403dd770's side-panel test: a battle object (+0x6c8 bit 1)
    /// holding medals (+0xd1c) or presents (+0xd20).
    pub fn carries(&self) -> bool {
        let s = &self.object.sys;
        s.class_flags & enemy::sysobj::class_flag::BATTLE != 0 && (s.medal >= 1 || s.presents >= 1)
    }

    /// FUN_140419b40 / FUN_140419ec0: a dead object lets all its presents
    /// fall (FUN_1403f8310 with +0xd20); the count left is 0.
    pub fn take_presents(&mut self) -> i32 {
        std::mem::take(&mut self.object.sys.presents).max(0)
    }

    /// FUN_14040b9e0: a medal reached this object (+0xd1c).
    pub fn add_medal(&mut self, n: i32) {
        self.object.sys.medal += n;
    }

    /// Its medal count (+0xd1c).
    pub fn medal(&self) -> i32 {
        self.object.sys.medal
    }

    /// Its sheet's attack level (+0x258, `sheet_set_attack_level`).
    pub fn attack_level(&self) -> u8 {
        self.object.sys.attack_level
    }

    /// A signal reaches the mission's trigger (FUN_1403aabe0 -> FUN_1403f4980).
    /// A hit taken, for a mission's OBJ_DAMAGE (trigger 6): the struck
    /// object's AI object and its damage record. [I] The executable's hand-off
    /// was not traced; the hits reach the mission once per tick, after its
    /// signals.
    pub fn mission_damage(
        &mut self,
        room: &RoomWorld,
        player: Vec3,
        rng: &mut ScriptRandom,
        (struck, record): (u32, u32),
        player_damage: Option<SoraDamage>,
    ) {
        self.world.rng.0 = rng.0;
        if let Some((amount, kind, attacker)) = player_damage {
            self.world.player_damage = (amount, kind);
            self.world.player_damage_attacker = attacker;
        }
        let env = BrainEnv {
            own_collider: self.collider,
            own_pose: self.own_pose.as_ref().map(|p| (self.object.id, p)),
            lent_poses: &self.lent_poses,
            room: Some(room),
            clips: ClipView {
                base: &self.clips,
                captured: &self.captured,
            },
            player,
            player_yaw: self.player_yaw,
            facts: self.facts,
            commands: &self.commands,
            fx: &self.fx,
        };
        let ai = self.world.static_cell(0xfffe, 6, 0);
        self.world.static_write(ai + 4, struck);
        let args = [
            enemy::script::Slot::address(ai),
            enemy::script::Slot::address(record),
        ];
        self.object
            .fire(&mut self.world, &env, enemy::object::DAMAGE, &args);
        rng.0 = self.world.rng.0;
        self.record_faults();
    }

    /// This object's id and how many hits its damage record has taken.
    pub fn damage_count(&self) -> (u32, u32) {
        (self.object.id, self.object.sys.damage_count)
    }

    pub fn mission_signal(
        &mut self,
        room: &RoomWorld,
        player: Vec3,
        rng: &mut ScriptRandom,
        code: i32,
        argument: i32,
    ) {
        let args = [
            enemy::script::Slot::int(code),
            enemy::script::Slot::int(argument),
        ];
        self.fire_unit(room, player, rng, enemy::object::UNIT_SIGNAL, &args);
    }

    /// An area world script's start (FUN_1403f4a20): its trigger 2 runs
    /// once, with no arguments, before its main thread's first step.
    pub fn world_script_start(&mut self, room: &RoomWorld, player: Vec3, rng: &mut ScriptRandom) {
        self.fire_unit(room, player, rng, WORLD_SCRIPT_START, &[]);
    }

    /// FUN_1403e1840 on the script's object: trigger `key` on a throw-away
    /// thread.
    fn fire_unit(
        &mut self,
        room: &RoomWorld,
        player: Vec3,
        rng: &mut ScriptRandom,
        key: i32,
        args: &[enemy::script::Slot],
    ) {
        self.world.rng.0 = rng.0;
        let env = BrainEnv {
            own_collider: self.collider,
            own_pose: self.own_pose.as_ref().map(|p| (self.object.id, p)),
            lent_poses: &self.lent_poses,
            room: Some(room),
            clips: ClipView {
                base: &self.clips,
                captured: &self.captured,
            },
            player,
            player_yaw: self.player_yaw,
            facts: self.facts,
            commands: &self.commands,
            fx: &self.fx,
        };
        self.object.fire(&mut self.world, &env, key, args);
        rng.0 = self.world.rng.0;
        self.record_faults();
    }

    /// The menu flag words its script reads and writes (DAT_1409abc40).
    pub fn menu_flags_mut(&mut self) -> &mut Vec<u32> {
        &mut self.world.menu_flags
    }

    /// The global status bits its script set (DAT_142a11400).
    pub fn status(&self) -> u32 {
        self.world.status
    }

    /// The host took this tick's captures of Sora to play them.
    pub fn take_sora_captures(&mut self) -> Vec<(i32, f32)> {
        self.world.player_capture_unplayed = false;
        std::mem::take(&mut self.sora_captures)
    }

    /// This tick's captures of Sora by the objects the script made, with
    /// each captor's entry (see [`Self::take_sora_captures`]).
    pub fn take_made_captures(&mut self) -> Vec<(u32, i32, f32)> {
        std::mem::take(&mut self.made_captures)
    }

    /// `command_cage_on` holds (DAT_142a11404 = 2).
    pub fn command_cage(&self) -> bool {
        self.world.command_cage
    }

    /// The mission's records and counts the host loads and stores.
    pub fn mission_state(&mut self) -> &mut enemy::world::MissionState {
        &mut self.world.mission
    }

    /// One update of a mission's script, and what it asked of the host.
    pub fn mission_tick(
        &mut self,
        room: &RoomWorld,
        player: Vec3,
        rng: &mut ScriptRandom,
    ) -> Vec<enemy::world::MissionCall> {
        self.player = player;
        self.world.rng.0 = rng.0;
        let env = BrainEnv {
            own_collider: self.collider,
            own_pose: self.own_pose.as_ref().map(|p| (self.object.id, p)),
            lent_poses: &self.lent_poses,
            room: Some(room),
            clips: ClipView {
                base: &self.clips,
                captured: &self.captured,
            },
            player,
            player_yaw: self.player_yaw,
            facts: self.facts,
            commands: &self.commands,
            fx: &self.fx,
        };
        self.object.tick_main(&mut self.world, &env);
        self.object.tick_threads(&mut self.world, &env);
        self.drain_events();
        rng.0 = self.world.rng.0;
        self.record_faults();
        std::mem::take(&mut self.world.mission.calls)
    }

    fn fresh(setup: ScriptSetup, clips: Arc<Clips>, payload: Vec<u8>, position: Vec3) -> Self {
        let id = setup.object_id;
        Self {
            setup,
            world: EnemyWorld::default(),
            object: Box::new(Object::bare(id)),
            stub: Some(Box::new(Object::bare(id))),
            lent_made: Vec::new(),
            clips,
            payload,
            spawn: position,
            player: position,
            player_yaw: 0.,
            last_player: None,
            facts: HostFacts::default(),
            wall_radius: 0.,
            fault: None,
            effects: Vec::new(),
            voices: Vec::new(),
            vibrations: Vec::new(),
            sounds: Vec::new(),
            sound_loops: Vec::new(),
            sound_fades: Vec::new(),
            ambient_heard: None,
            treasures: Vec::new(),
            prizes: Vec::new(),
            prize_orbs: Vec::new(),
            pool_prizes: Vec::new(),
            mulan_prizes: Vec::new(),
            tr_take_all: Vec::new(),
            bg_belt: None,
            bg_groups: Vec::new(),
            bg_uv_speed: None,
            command_groups: Vec::new(),
            menu_switches: Vec::new(),
            unsupported: Default::default(),
            services: Default::default(),
            motion_events: Default::default(),
            reported: Default::default(),
            captured: Default::default(),
            captured_star: Default::default(),
            capture_events: Default::default(),
            strikes: Vec::new(),
            laser_attacks: Vec::new(),
            laser_log: Vec::new(),
            enemy_strikes: Vec::new(),
            mp_refills: 0,
            reraises: 0,
            genie_form: None,
            player_body: Vec::new(),
            limit: None,
            commands: CommandWindows::new(),
            offers: [None; 8],
            offer_targets: [None; 8],
            fx: BrainFx::default(),
            signals: Vec::new(),
            sora_captures: Vec::new(),
            made_captures: Vec::new(),
            sora_capture_clock: None,
            sora_pushed: Vec::new(),
            sora_falls: Vec::new(),
            sora_jumps: Vec::new(),
            sora_steer: None,
            sora_request: None,
            sora_placed: None,
            sora_carried: None,
            sora_carried_from: None,
            sora_just_taken: false,
            members_placed: Vec::new(),
            members_faced: Vec::new(),
            members_motions: Vec::new(),
            partner_held: None,
            member_serials: Vec::new(),
            sora_faced: None,
            sora_sysjumps: Vec::new(),
            sora_motion_starts: Vec::new(),
            sora_idle: false,
            proxy_falling: false,
            sora_hp: Vec::new(),
            sora_mpdrive: Vec::new(),
            tutorials: Vec::new(),
            jigsaw: Vec::new(),
            presentations: Vec::new(),
            cameras: Vec::new(),
            camera_cancels: Vec::new(),
            scope_calls: Vec::new(),
            picture_calls: Vec::new(),
            command_image: None,
            special_command: None,
            occ: Vec::new(),
            collider: None,
            own_pose: None,
            lent_poses: Vec::new(),
            ride_seen: None,
            sound_loop_keys: std::collections::HashMap::new(),
        }
    }

    fn build(
        &mut self,
        position: Vec3,
        yaw: f32,
        stats: combat::TargetStats,
        sstm: actor_physics::Sstm,
        rng: &mut ScriptRandom,
    ) -> Result<(), String> {
        let mut sys = Sysobj::new(0, position, yaw, stats, sstm);
        // [Rewrite] One the room places without a record comes into being.
        sys.appear_way = self.setup.carried.appear.map_or(2, i32::from);
        sys.set_class(self.setup.object_type, self.setup.target_type);
        self.entry_fields(&mut sys);
        self.fresh_world();
        self.world.rng.0 = rng.0;
        let env = BrainEnv {
            own_collider: self.collider,
            own_pose: self.own_pose.as_ref().map(|p| (self.object.id, p)),
            lent_poses: &self.lent_poses,
            room: None,
            clips: ClipView {
                base: &self.clips,
                captured: &self.captured,
            },
            player: self.player,
            player_yaw: self.player_yaw,
            facts: self.facts,
            commands: &self.commands,
            fx: &self.fx,
        };
        // A fighter's OBJ_INIT waits for its first update, when the rest of
        // its spawn set is in the list (B_CA050's searches for F_CA690_BTL).
        let id = self.setup.object_id;
        let object = if id != 0 {
            Object::spawn_later(id, &self.payload, sys)
        } else {
            Object::spawn(&mut self.world, &env, id, &self.payload, sys)
        };
        self.object = object
            .map(Box::new)
            .map_err(|e| format!("object script rejected: {e:?}"))?;
        rng.0 = self.world.rng.0;
        Ok(())
    }

    /// What the engine's constructor takes from the objentry and the spawn.
    fn entry_fields(&self, sys: &mut Sysobj) {
        sys.turn_rate = actor_physics::ObjParams::defaults(sys.sstm.fall_max).turn;
        sys.entry_id = self.setup.entry_id;
        sys.entry_weight = self.setup.entry_weight;
        // Objentry +0x4c, what `obj_search_by_part` looks for.
        sys.entry_part = self.setup.character;
        sys.spawn_serial = self.setup.spawn_serial;
        // +0x9e8 (FUN_1403b3080): the unit the spawn record came from.
        if self.setup.spawn_serial != 0 {
            sys.unit = super::area_units::current()
                .and_then(|u| u.of_serial.get(&self.setup.spawn_serial).copied());
        }
        sys.spawn_args[1] = self.setup.spawn_args[0];
        sys.spawn_args[2] = self.setup.spawn_args[1];
        // FUN_1403b3080: in Halloween Town the presents (+0xd20); in Port
        // Royal a battle object's medals (+0xd1c).
        sys.presents = self.setup.carried.presents;
        if sys.class_flags & enemy::sysobj::class_flag::BATTLE != 0 {
            sys.medal = self.setup.carried.medals;
        }
        sys.entry_fly = self.setup.entry_flags >> 3 & 1 != 0;
        // The team (+0x4dc) of the class the engine makes for the objentry's
        // type (FUN_1403df930): 1 for the allies' (9, BTLNPC,
        // FUN_140406940); 2 for the enemies' (ENEMYBASE, FUN_140411700)
        // unless FUN_1403baa60 (character 0x417 to 0x423); 3 for the
        // field's (FIELDOBJ, FUN_140419640) and the gimmicks' (13,
        // GIMMICKOBJ, FUN_14041a210).
        sys.team = match self.setup.object_type {
            9 => SORA_TEAM.into(),
            3 | 4 | 12 | 21 | 23 if !(0x417..0x424).contains(&self.setup.character) => 2,
            2 | 5 | 6 | 8 | 11 | 13 | 14 => 3,
            _ => sys.team,
        };
    }

    fn fresh_world(&mut self) {
        let spawner = self.world.spawner.take();
        self.world = EnemyWorld::default();
        self.world.spawner = spawner;
        self.world.tolerate_missing = true;
        if self.setup.object_id != 0 {
            self.world.in_list = true;
            self.world.make_id = Some(next_made_id);
            self.world.teamwork = fighters_teamwork();
        }
        self.world.patn = self.setup.patn.clone();
        self.world.sheets = self
            .setup
            .sheets
            .clone()
            .map(|s| Box::new(s) as Box<dyn enemy::world::SheetSource>);
    }

    /// An object another fighter's script made becomes a fighter of its own
    /// (its script already started, in the maker's world). The engine has one
    /// list; the maker's handle to it still reaches it through
    /// [`Self::lend_objects`].
    fn adopt(
        &mut self,
        mut object: Box<Object>,
        stats: combat::TargetStats,
        sstm: actor_physics::Sstm,
    ) {
        self.fresh_world();
        let sys = &mut object.sys;
        sys.model &= !enemy::sysobj::model_entry(sys.model);
        sys.sstm = sstm;
        // Its script's `btlobj_set_sheet` set these if it ran.
        if sys.sheet.is_none() {
            sys.hp = stats.max_hp;
            sys.stats = stats;
        }
        // Arguments 1 and 2 come from a placement's record (FUN_1403b3080),
        // and a made object has none: those its maker's script gave it stay
        // (Demyx's `obj_set_unit_arg` on the forms of his mission).
        let given = object.sys.spawn_args;
        self.entry_fields(&mut object.sys);
        object.sys.spawn_args = given;
        self.object = object;
    }

    /// A made object leaves this script's world.
    pub fn take_made(&mut self, id: u32) -> Option<Box<Object>> {
        self.world.objects.get_mut(id as usize)?.take()
    }

    pub fn tick(&mut self, room: &RoomWorld, player: Vec3, rng: &mut ScriptRandom) {
        self.player = player;
        // Sora's step since the last tick (+0xa38).
        self.facts.player_velocity = self
            .last_player
            .map_or([0.; 3], |p| [0, 1, 2].map(|k| player[k] - p[k]));
        self.last_player = Some(player);
        self.world.rng.0 = rng.0;
        self.offers = [None; 8];
        self.offer_targets = [None; 8];
        self.fx.fresh = self.world.effect_watermark();
        let env = BrainEnv {
            own_collider: self.collider,
            own_pose: self.own_pose.as_ref().map(|p| (self.object.id, p)),
            lent_poses: &self.lent_poses,
            room: Some(room),
            clips: ClipView {
                base: &self.clips,
                captured: &self.captured,
            },
            player,
            player_yaw: self.player_yaw,
            facts: self.facts,
            commands: &self.commands,
            fx: &self.fx,
        };
        if let Some(mut scene) = self.limit.take() {
            // The limit's tick: Sora and the summon take part, the summon's
            // script is the program (its world and object lent to it).
            scene.swap_parts(&mut self.world, &mut self.object);
            let status = scene.tick(&env);
            scene.swap_parts(&mut self.world, &mut self.object);
            if status == enemy::limit_scene::Status::Over {
                enemy::limit_scene::Scene::release(&mut self.world, &mut self.object);
            } else {
                self.limit = Some(scene);
            }
            Self::tick_made(&mut self.world, &mut self.object, &env);
            self.hit_the_map(room);
            self.drain_events();
            // `player_set_exec_rc` (player +0xdd8): the reaction command Sora
            // runs next is the reaction offer.
            if let Some(l) = self.world.limit.as_ref()
                && l.exec_rc != 0
            {
                self.offers[1] = Some(l.exec_rc);
            }
            rng.0 = self.world.rng.0;
            self.record_faults();
            return;
        }
        // The party member's stand-in, once a script found it, stands where
        // the member does; while a script's thread is hooked on it the
        // script leads it instead, and the member follows (`partner_held`).
        if self.world.partner_proxy.is_some()
            && self.partner_hook().is_none()
            && let Some((at, yaw, character)) = self.facts.partner
        {
            self.world.partner_stand_in(at, yaw, character);
        }
        for (n, _) in self.world.member_proxies.clone() {
            if let Some(Some((at, yaw, character))) =
                self.facts.party_rest.get(n as usize - 1).copied()
            {
                self.world.member_stand_in(n, at, yaw, character);
            }
        }
        self.member_serials = self
            .world
            .partner_proxy
            .map(|id| (0, id))
            .into_iter()
            .chain(self.world.member_proxies.iter().copied())
            .filter_map(|(n, id)| {
                let o = self.world.objects.get(id as usize)?.as_ref()?;
                Some((n, id, o.sys.motion.serial))
            })
            .collect();
        // FUN_1403b4980 tests this at the head of Sora's update, and the
        // command he takes is carried out after it [I]: the act a command
        // has the holder start has its motion, with its range 13, by the
        // time of the next test, or M_EX670's Rodeo could never hold him.
        if !std::mem::take(&mut self.sora_just_taken) {
            self.object.hold_or_let_go_of_player(&mut self.world, &env);
        }
        self.object.tick(&mut self.world, &env);
        Self::keep_out_of_walls(&mut self.object, self.wall_radius, room);
        Self::tick_made(&mut self.world, &mut self.object, &env);
        Self::capture_script_events(
            &mut self.world,
            &mut self.object,
            &env,
            (
                &mut self.sora_capture_clock,
                &self.captured,
                &self.capture_events,
            ),
        );
        self.world.tick_attacks(&env);
        Self::tick_laser(
            &mut self.world,
            &mut self.object,
            (&self.facts, self.player),
            (
                &mut self.strikes,
                &mut self.laser_attacks,
                &mut self.laser_log,
            ),
            &env,
        );
        self.hit_the_map(room);
        self.drain_events();
        self.take_player_queue();
        if self.object.sys.gone {
            self.world.attacks.clear();
        }
        rng.0 = self.world.rng.0;
        self.record_faults();
    }

    /// The engine has one object list; each fighter runs in a world of its
    /// own. While `to` runs, this fighter's objects stand in its list, which
    /// its searches and handles reach and which nothing there runs. The
    /// object's model is its entry there, so `to`'s environment finds its
    /// motions.
    pub fn lend_objects(&mut self, to: &mut Self) {
        fn put(list: &mut Vec<Option<Box<Object>>>, mut o: Box<Object>) {
            o.lent = true;
            let at = o.id as usize;
            if list.len() <= at {
                list.resize_with(at + 1, || None);
            }
            list[at] = Some(o);
        }
        let Some(stub) = self.stub.take() else {
            return;
        };
        let mut own = std::mem::replace(&mut self.object, stub);
        own.sys.model |= own.sys.entry_id;
        if let Some(pose) = &self.own_pose {
            to.lent_poses.push((own.id, pose.clone()));
        }
        put(&mut to.world.objects, own);
        for slot in &mut self.world.objects {
            if let Some(o) = slot.take() {
                self.lent_made.push(o.id);
                put(&mut to.world.objects, o);
            }
        }
    }

    /// Back from `from`, after its tick.
    pub fn take_back_objects(&mut self, from: &mut Self) {
        from.lent_poses.retain(|(id, _)| *id != self.object.id);
        let id = self.object.id as usize;
        if let Some(mut own) = from.world.objects.get_mut(id).and_then(Option::take) {
            own.lent = false;
            own.sys.model &= !enemy::sysobj::model_entry(own.sys.model);
            self.stub = Some(std::mem::replace(&mut self.object, own));
        }
        for id in self.lent_made.drain(..) {
            if let Some(mut o) = from
                .world
                .objects
                .get_mut(id as usize)
                .and_then(Option::take)
            {
                o.lent = false;
                self.world.objects[id as usize] = Some(o);
            }
        }
        while from.world.objects.last().is_some_and(Option::is_none) {
            from.world.objects.pop();
        }
    }

    /// Shouts this fighter's objects made, once its own were told.
    pub fn take_sent_shouts(&mut self) -> Vec<enemy::world::Shout> {
        std::mem::take(&mut self.world.sent)
    }

    /// Shouts of the other fighters: its next shout job tells its objects.
    pub fn hear_shouts(&mut self, shouts: &[enemy::world::Shout]) {
        self.world.heard.extend_from_slice(shouts);
    }

    pub fn motion_table(&self) -> Option<i32> {
        self.object.sys.motion.table
    }

    /// The attack objects the script has placed, for the host's hit tests.
    pub fn attacks(&self) -> Vec<ScriptAttack> {
        script_attacks(&self.world)
    }

    /// An attack of the script struck Sora: it records the strike and the
    /// script's hit callback runs (FUN_1403d1730).
    pub fn mark_attack_hit(&mut self, victim: u32, slot: usize) {
        let env = BrainEnv {
            own_collider: self.collider,
            own_pose: self.own_pose.as_ref().map(|p| (self.object.id, p)),
            lent_poses: &self.lent_poses,
            room: None,
            clips: ClipView {
                base: &self.clips,
                captured: &self.captured,
            },
            player: self.player,
            player_yaw: self.player_yaw,
            facts: self.facts,
            commands: &self.commands,
            fx: &self.fx,
        };
        self.object
            .attack_struck(&mut self.world, &env, slot, victim);
        self.record_faults();
    }

    /// FUN_1405383f0, the final Xemnas's crowd of lasers, once a frame
    /// after the scripts. Sora and the partner are its targets in the engine
    /// frame (the scene's (x, -y, -z)); a beam that strikes Sora makes
    /// attack 0x477 of the crowd's owner, which hits him (the host's direct
    /// strike) and then reaches the owner's OBJ_ATTACK (FUN_140538920).
    /// [U] A strike on the partner is not applied to him or told to the
    /// owner; Sora's +0x6c8 bit 7 is taken as set (the reflect sound).
    #[allow(clippy::type_complexity)]
    fn tick_laser(
        world: &mut EnemyWorld,
        object: &mut Object,
        (facts, p): (&HostFacts, Vec3),
        (strikes, attacks, log): (
            &mut Vec<DirectStrike>,
            &mut Vec<usize>,
            &mut Vec<(&'static str, u32)>,
        ),
        env: &BrainEnv<'_>,
    ) {
        use enemy::traps::laser::{self, Contact, Target};
        for slot in attacks.drain(..) {
            if let Some(a) = world.attacks.get_mut(slot) {
                *a = None;
            }
        }
        let Some(mut crowd) = world.laser.take() else {
            return;
        };
        let engine = |v: Vec3| [v[0], -v[1], -v[2]];
        let sora = facts.player_obj.map(|mut body| {
            let c = body.center;
            body.center = [p[0] + c[0], -p[1] + c[1], -p[2] + c[2], 1.];
            Target {
                id: PLAYER_OBJECT,
                body,
                aim: [body.center[0], body.center[1], body.center[2]],
                motion: facts.player_motion,
                player: true,
            }
        });
        // The partner's motion (+0x180) is its stand-in's: what the script
        // captured it into (Riku's Reflect, 651), and whether that ended.
        let partner_motion = world
            .partner_proxy
            .and_then(|id| world.objects.get(id as usize)?.as_ref())
            .map(|o| {
                let s = &o.sys;
                let motion = s
                    .capture
                    .as_ref()
                    .map_or(s.motion.slot as u32, |c| c.motion as u32);
                (
                    motion,
                    s.motion.flags.word & enemy::motion::flag::ENDED != 0,
                )
            });
        let partner = facts.partner_obj.map(|body| Target {
            id: LASER_PARTNER,
            body,
            aim: [body.center[0], body.center[1], body.center[2]],
            motion: partner_motion,
            player: false,
        });
        let valid = crowd.owner == object.id && !object.sys.gone;
        let dt = world.frame_time;
        for contact in crowd.step(dt, valid, &[sora, partner]) {
            let (at, sound) = match contact {
                Contact::Reflected { target, at, sound } => {
                    log.push(("reflected", target));
                    (at, sound)
                }
                Contact::Struck { target, at } => {
                    log.push(("struck", target));
                    if target == PLAYER_OBJECT {
                        let mut a = enemy::attack::Attack::new(
                            Some(crowd.owner),
                            laser::ATTACK,
                            -1,
                            0,
                            object.sys.team,
                        );
                        world.attack_serial += 1;
                        a.serial = world.attack_serial;
                        let strike = direct_strike(&a);
                        let slot = world.add_attack(a);
                        strikes.push((slot, strike.0, strike.1));
                        attacks.push(slot);
                        object.attack_reached(world, env, PLAYER_OBJECT, Some(slot), laser::ATTACK);
                    }
                    (at, laser::HIT_SOUND)
                }
            };
            world.events.push(enemy::world::Event::Sound {
                object: crowd.owner,
                id: sound,
                position: engine(at),
                handle: None,
            });
        }
        if crowd.state != 7 {
            world.laser = Some(crowd);
        }
    }

    /// The crowd's effects' draws write their looks into the crowd's own
    /// lists (FUN_1404db590 / FUN_1404e2fe0), seen by its next update.
    pub fn apply_laser_looks(&mut self, looks: &LaserLooks) {
        let Some(crowd) = self.world.laser.as_mut() else {
            return;
        };
        for (b, &l) in crowd.beams.iter_mut().zip(&looks.beams) {
            b.set_look(l);
        }
        let lists = [&mut crowd.struck, &mut crowd.reflected, &mut crowd.gone];
        for (list, looks) in lists.into_iter().zip(&looks.marks) {
            for (m, &l) in list.iter_mut().zip(looks) {
                m.look = l;
            }
        }
    }

    /// The attacks the script's objects applied to the enemy directly.
    pub fn take_enemy_strikes(&mut self) -> Vec<(usize, [i32; 2], u64, Option<Vec3>)> {
        std::mem::take(&mut self.enemy_strikes)
    }

    /// `attack_new_combo_group`'s counter (DAT_142a24afc): one counter in
    /// the game for every attack's new group (FUN_1403cf490), so the room
    /// hands its own in before the script runs and takes it back after.
    pub fn combo_counter(&self) -> i32 {
        self.world.combo_group as i32
    }
    pub fn set_combo_counter(&mut self, counter: i32) {
        self.world.combo_group = counter as u32;
    }

    /// The attacks the script applied to Sora directly.
    pub fn take_strikes(&mut self) -> Vec<DirectStrike> {
        std::mem::take(&mut self.strikes)
    }

    /// Sora's attack of ATKP `turner` met one of the script's: it is marked
    /// reflected (unless its row passes) and the script's reflect callback
    /// runs (FUN_1403d2140).
    pub fn mark_attack_reflected(&mut self, slot: usize, turner: u16, passes: bool) {
        let env = BrainEnv {
            own_collider: self.collider,
            own_pose: self.own_pose.as_ref().map(|p| (self.object.id, p)),
            lent_poses: &self.lent_poses,
            room: None,
            clips: ClipView {
                base: &self.clips,
                captured: &self.captured,
            },
            player: self.player,
            player_yaw: self.player_yaw,
            facts: self.facts,
            commands: &self.commands,
            fx: &self.fx,
        };
        self.object.attack_reflected(
            &mut self.world,
            &env,
            slot,
            (PLAYER_OBJECT, i32::from(turner)),
            passes,
        );
        self.record_faults();
    }

    /// The attacks that touch the map this frame get the wall or floor flag
    /// and the point they touched, the way a script reads them
    /// (`attack_is_hit_wall`, `attack_is_hit_floor`, `attack_get_hit_bg_pos`).
    /// A sphere is tested against the room's floor under it and the walls
    /// around it. [U] The executable's own map test for attack objects was
    /// not located; this uses the room's collision directly.
    fn hit_the_map(&mut self, room: &RoomWorld) {
        use enemy::attack::flag;
        for a in self.world.attacks.iter_mut().flatten() {
            a.flags &= !(flag::HIT_WALL | flag::HIT_FLOOR);
            if a.flags & flag::HAS_POSITION == 0 || a.flags & flag::LINE != 0 {
                continue;
            }
            let r = a.current_radius();
            let [x, y, z, _] = a.position;
            if let Some(floor) = room.floor(x, z, y + r)
                && y - r <= floor
            {
                a.flags |= flag::HIT_FLOOR;
                a.hit_position = [x, floor, z, 1.];
            }
            let pushed = room.resolve_walls([x, z], r, y - r, y + r);
            let (dx, dz) = (pushed[0] - x, pushed[1] - z);
            let len = dx.hypot(dz);
            if len > 1.0e-3 {
                // The wall is a radius away from where the sphere was pushed
                // to, back along the push.
                a.flags |= flag::HIT_WALL;
                a.hit_position = [pushed[0] - dx / len * r, y, pushed[1] - dz / len * r, 1.];
            }
        }
    }

    /// The object's map collision body, from its model (the solver then
    /// keeps it out of the walls).
    /// The class `obj_set_bg_collision_type` set stays over the model's.
    pub fn set_map_body(&mut self, body: Option<enemy::env::MapBody>, bodyless: bool) {
        self.object.sys.bodyless = bodyless;
        let class = self.object.sys.map_class;
        self.object.sys.map_body = body.map(|mut b| {
            b.class = class.unwrap_or(b.class);
            b
        });
    }

    /// The object's posed TARGET shapes whose groups are on, for the target
    /// searcher.
    pub fn set_target_shapes(&mut self, targets: Vec<enemy::sysobj::TargetShape>) {
        self.object.sys.targets = Some(targets);
    }

    /// The object's body against the map after its move: its OBJ circle is
    /// pushed out of the room's walls over its body's height. [I] For an
    /// object without a map body only: one with a body goes through the
    /// exe's solver (FUN_1403b9090). Without this a blow or a warp could
    /// carry a bodiless object off the map, where no floor catches it.
    /// Objects it made keep their own moves.
    fn keep_out_of_walls(object: &mut Object, r: f32, room: &RoomWorld) {
        if r <= 0. || object.sys.gone || object.sys.map_body.is_some() {
            return;
        }
        let [x, y, z] = object.sys.position;
        let [px, pz] = room.resolve_walls([x, z], r, y, y + 2. * r);
        object.sys.position = [px, y, pz];
    }

    /// The objects the script made (and the enemy's stand-in). The host's
    /// own object stays reachable to them meanwhile (the made objects of a
    /// summon read and drive their maker).
    fn tick_made(world: &mut EnemyWorld, object: &mut Object, env: &BrainEnv<'_>) {
        let id = object.id;
        let me = std::mem::replace(object, enemy::world::Object::bare(id));
        world.held.push(Box::new(me));
        world.tick_objects(env, None);
        if let Some(k) = world.held.iter().rposition(|o| o.id == id) {
            *object = *world.held.remove(k);
        }
        world.deliver_shouts(env, Some(&mut *object));
        world.deliver_reaction_calls(env, Some(&mut *object));
        world.follow_attachments(env, Some(&mut *object));
        world.tick_captures(Some(object));
    }

    /// FUN_1403c6cc0 hands a captured clip the captor as its owner
    /// (FUN_1403c64a0's first argument), so the clip's frame events run on
    /// the captor (FUN_14040dd70): kind 7 is the captor script's trigger 17
    /// with the captor's handle. Twilight Thorn's reaction commands strike it
    /// so (B_EX100's trigger 17, ATKP 1305..1307 from Sora's capture clips).
    /// `clock` is the slot this script captured Sora into and the ticks it
    /// has played; it ends when the host has Sora play anything else.
    /// [I] Only Sora's captures and only kind 7 are carried out.
    fn capture_script_events(
        world: &mut EnemyWorld,
        object: &mut Object,
        env: &BrainEnv<'_>,
        (clock, lengths, events): (&mut Option<(i32, u32)>, &Lengths, &CaptureEvents),
    ) {
        let Some((slot, t)) = clock.as_mut() else {
            return;
        };
        let Ok(index) = usize::try_from(*slot) else {
            *clock = None;
            return;
        };
        if env
            .player_motion()
            .is_some_and(|(m, _)| m as usize != index)
        {
            *clock = None;
            return;
        }
        *t += 1;
        let length = lengths.get(&index).copied().unwrap_or(u32::MAX);
        let fired: Vec<_> = events
            .get(&index)
            .into_iter()
            .flatten()
            .filter(|&&(frame, ..)| enemy::motion::frame_event_fires(frame, *t, length, 0))
            .map(|&(_, p0, p1)| (i32::from(p0), i32::from(p1)))
            .collect();
        for (p0, p1) in fired {
            let handle = enemy::world::object_handle(object.id);
            object.fire(
                world,
                env,
                enemy::object::EVENT_SCRIPT,
                &[
                    enemy::script::Slot::address(handle),
                    enemy::script::Slot::int(p0),
                    enemy::script::Slot::int(p1),
                ],
            );
        }
    }

    /// FUN_1403d8b40 -> FUN_1403d7fa0 for the summon's limit `command`:
    /// the limit object with Sora (as `player` stands now) and the summon,
    /// and its script's trigger 22. `time` is the gauge (command +0x20).
    pub fn begin_limit(
        &mut self,
        command: u16,
        time: f32,
        player: enemy::sysobj::Sysobj,
    ) -> Result<(), String> {
        let id = self.object.id;
        let world = std::mem::take(&mut self.world);
        let object = *std::mem::replace(&mut self.object, Box::new(Object::bare(id)));
        match enemy::limit_scene::Scene::summon(world, object, command, time, player) {
            Ok(mut scene) => {
                scene.swap_parts(&mut self.world, &mut self.object);
                self.limit = Some(scene);
                Ok(())
            }
            Err(failed) => {
                let (e, world, object) = *failed;
                self.world = world;
                *self.object = object;
                Err(e)
            }
        }
    }

    /// The lengths of the motions of the object's set its script captures
    /// for Sora.
    pub fn set_captured(&mut self, lengths: std::collections::HashMap<usize, u32>) {
        self.captured = lengths;
    }

    /// The frame a body carried at `bone` of `holder` stands in, in the scene
    /// (FUN_1403ccb90 on FUN_1403b50f0's matrix): the holder's own for the
    /// codes 0x4000 and up, its posed bone else. [U] Another object's bones
    /// are not posed here: its own frame.
    fn carrying_frame(&self, holder: u32, bone: i32) -> Option<glam::Mat4> {
        let place = |at: Vec3, yaw: f32| {
            glam::Mat4::from_rotation_translation(glam::Quat::from_rotation_y(yaw), at.into())
        };
        if holder != self.object.id {
            let o = self.world.objects.get(holder as usize)?.as_deref()?;
            return Some(place(o.sys.position, o.sys.yaw));
        }
        let own = place(self.object.sys.position, self.object.sys.yaw);
        let posed = usize::try_from(bone).ok().zip(self.own_pose.as_ref());
        let local = posed.and_then(|(b, p)| {
            Some(glam::Mat4::from_translation(-p.bones.removed_root) * *p.bones.matrices.get(b)?)
        });
        Some(own * local.unwrap_or(glam::Mat4::IDENTITY))
    }

    /// The captured motions whose first frame has range 27 (no damage).
    pub fn set_captured_star(&mut self, slots: std::collections::HashSet<usize>) {
        self.captured_star = slots;
    }

    /// Whether it knows none of its captured motions' lengths yet.
    pub fn captured_unknown(&self) -> bool {
        self.captured.is_empty()
    }

    /// The script events of the motions the script captures for Sora
    /// (`boss::capture_script_events`).
    pub fn set_capture_events(&mut self, events: CaptureEvents) {
        self.capture_events = events;
    }

    /// The range-13 windows of the motions the script captures for Sora
    /// ([`enemy::world::World::capture_holds`]).
    pub fn set_capture_holds(&mut self, holds: std::collections::HashMap<i32, Vec<(i16, i16)>>) {
        self.world.capture_holds = holds;
    }

    /// The command records the scripts' window tests read.
    pub fn set_commands(&mut self, commands: CommandWindows) {
        self.commands = commands;
    }

    /// Hits that landed this tick count toward the limit's combo (+0xc0).
    pub fn count_limit_hits(&mut self, n: i32) {
        if self.limit.is_some()
            && let Some(l) = self.world.limit.as_mut()
        {
            l.hits += n;
        }
    }

    /// The limit runs.
    pub fn in_limit(&self) -> bool {
        self.limit.is_some()
    }

    /// The limit's state (its gauge time, hits, ending), while it runs.
    pub fn limit_state(&self) -> Option<&enemy::traps::limit::LimitState> {
        self.limit.as_ref().and(self.world.limit.as_ref())
    }

    /// `obj_set_flag(object, 13)` (+0x120 bit 13) on Sora's stand-in and on
    /// the object itself: its script sets both before it darkens the scene
    /// with a light and clears them after.
    pub fn keeps_colour(&self) -> (bool, bool) {
        let bit = |f: u32| f & 1 << 13 != 0;
        (
            self.world
                .player_proxy
                .as_deref()
                .is_some_and(|p| bit(p.sys.flags)),
            bit(self.object.sys.flags),
        )
    }

    /// The limit scene's threads for the host's log
    /// ([`enemy::limit_scene::Scene::threads`]).
    pub fn limit_threads(&self) -> Option<(bool, usize, usize)> {
        self.limit.as_ref().map(|s| s.threads())
    }

    /// Sora as the limit has him (the scripted stand-in).
    pub fn limit_player(&self) -> Option<&enemy::sysobj::Sysobj> {
        self.limit.as_ref()?;
        self.world.player_proxy.as_deref().map(|p| &p.sys)
    }

    /// The motion the script has Sora capture now (outside a limit too).
    pub fn player_capture(&self) -> Option<enemy::sysobj::Capture> {
        self.world.player_proxy.as_deref()?.sys.capture
    }

    /// FUN_1403b6420 on Sora's stand-in during the limit: his heading.
    pub fn turn_limit_player(&mut self, yaw: f32) {
        if self.limit.is_some()
            && let Some(p) = self.world.player_proxy.as_deref_mut()
        {
            p.sys.yaw = yaw;
        }
    }

    /// A follow-up command Sora took (trigger 23 with the command).
    pub fn limit_follow_up(&mut self, command: u16) {
        let Some(mut scene) = self.limit.take() else {
            return;
        };
        let env = BrainEnv {
            own_collider: self.collider,
            own_pose: self.own_pose.as_ref().map(|p| (self.object.id, p)),
            lent_poses: &self.lent_poses,
            room: None,
            clips: ClipView {
                base: &self.clips,
                captured: &self.captured,
            },
            player: self.player,
            player_yaw: self.player_yaw,
            facts: self.facts,
            commands: &self.commands,
            fx: &self.fx,
        };
        scene.swap_parts(&mut self.world, &mut self.object);
        if let Some(l) = scene.world.limit.as_mut()
            && l.exec_rc == command
        {
            l.exec_rc = 0;
        }
        scene.follow_up(&env, command);
        scene.swap_parts(&mut self.world, &mut self.object);
        self.limit = Some(scene);
        self.drain_events();
        self.record_faults();
    }

    /// Sort the engine's events into what the host plays and what it only
    /// reports; the list never grows past one frame.
    fn drain_events(&mut self) {
        use enemy::world::Event;
        for event in std::mem::take(&mut self.world.events) {
            match event {
                Event::EffectStart {
                    object,
                    effect,
                    position,
                    handle,
                    other,
                    ..
                } => {
                    if let Ok(id) = u16::try_from(effect) {
                        if !self.fx.drawn {
                            self.effects.push(ScriptEffect { id, at: position });
                        } else {
                            let key = self.fx.key_base | u64::from(handle);
                            self.fx.handles.insert(handle, (key, self.fx.tick));
                            self.fx.lists.insert(handle, object);
                            // [I] Bound to the brain's own root when it or its
                            // own object starts it; another object's effect
                            // starts where that object stands.
                            let by = other.unwrap_or(object);
                            let (bound, at) = if by == self.object.id {
                                (self.fx.anchor, position)
                            } else {
                                if let Some(own) = self.fx.anchor {
                                    self.fx.owners.push((key, own));
                                }
                                (None, position.or_else(|| self.object_position(by)))
                            };
                            if let Some(p) = at.or_else(|| self.object_position(by)) {
                                self.fx.starts.insert(handle, p);
                            }
                            self.fx
                                .calls
                                .push((object, player::magic::Fx::Start { key, id, bound, at }));
                        }
                    }
                }
                // Frame trigger 1 (FUN_14040dd70 case 1): FUN_1402c6b30(its own
                // container, id, 1, 1), bound to the object whose motion
                // reached it, under the handle trigger 0x10 gave its script.
                // [I] Another object's starts where that object stands, as
                // its script effects do.
                Event::MotionEffect { object, id, handle } if self.fx.drawn => {
                    let key = self.fx.key_base | u64::from(handle);
                    self.fx.handles.insert(handle, (key, self.fx.tick));
                    self.fx.lists.insert(handle, object);
                    let (bound, at) = if object == self.object.id {
                        (self.fx.anchor, None)
                    } else {
                        (None, self.object_position(object))
                    };
                    // Where it starts, until the room's effect update tracks it.
                    let start = match (&self.fx.pax, &self.own_pose) {
                        (Some(pax), Some(pose)) if object == self.object.id => {
                            bound_start(pax, pose, id)
                        }
                        _ => at,
                    };
                    if let Some(p) = start {
                        self.fx.starts.insert(handle, p);
                    }
                    if let (Some(pax), Some(pose)) = (&self.fx.pax, &self.own_pose)
                        && object == self.object.id
                        && let Some(d) = bound_direction(pax, pose, id)
                    {
                        self.fx.start_dirs.insert(handle, d);
                    }
                    self.fx
                        .calls
                        .push((object, player::magic::Fx::Start { key, id, bound, at }));
                }
                Event::EffectCommand {
                    trap,
                    handle,
                    words,
                    vector,
                } if self.fx.drawn => {
                    let Some(&(key, _)) = self.fx.handles.get(&handle) else {
                        continue;
                    };
                    // The script's (engine) frame to the room's: (x, -y, -z).
                    let v = vector.map(|v| [v[0], -v[1], -v[2]]);
                    let fx = match (trap, v) {
                        (38, Some(v)) => player::magic::Fx::Pos(key, v),
                        // Scale and Euler angles are the element's own fields
                        // (FUN_14041e000 / FUN_14041e080), taken as they are.
                        (39, _) => match vector {
                            Some(s) => player::magic::Fx::Scale(key, s),
                            None => continue,
                        },
                        (40, _) => match vector {
                            Some(e) => player::magic::Fx::Rot(key, e),
                            None => continue,
                        },
                        (41, Some(v)) => player::magic::Fx::Dir(key, v),
                        // 0:85 (FUN_14041e1c0 -> FUN_1402be8f0) ends the loop as 44 does
                        // (+0x91) and sets the element's +0xc bit 0; 51 kills it at once.
                        (44 | 85, _) => player::magic::Fx::LoopEnd(key),
                        (51, _) => player::magic::Fx::Kill(key),
                        (66, _) => player::magic::Fx::Pause(key, words[0] != 0),
                        (67, _) => match vector {
                            Some([r, g, b]) => player::magic::Fx::Colour(
                                key,
                                [r, g, b, f32::from_bits(words[1])]
                                    .map(|c| if c.is_nan() { 0. } else { c }),
                            ),
                            None => continue,
                        },
                        // FUN_14041e270: frames as a float; 0 or less kills.
                        (52, _) => player::magic::Fx::Fade(key, f32::from_bits(words[0])),
                        _ => continue,
                    };
                    self.fx.calls.push((self.object.id, fx));
                }
                // 1:169 FUN_14042d650 -> FUN_1402c7340: the effect (its
                // handle, the second argument) leaves the object's list.
                Event::Service {
                    name: "obj_effect_unbind",
                    words,
                    ..
                } if self.fx.drawn => {
                    if let Some(&(key, _)) = self.fx.handles.get(&words[1]) {
                        self.fx
                            .calls
                            .push((self.object.id, player::magic::Fx::Unbind(key)));
                    }
                }
                // 1:349 FUN_14042d690 -> FUN_1402c6490: every element of the
                // object's effect list is killed (FUN_1402be8a0, as 0:51
                // kills one) and the list emptied; an unbound element
                // (obj_effect_unbind clears only its bit 0) is still in it.
                // [U] The fade of an element's sound (+0x60, FUN_1401de500
                // over 0x78 frames) is not carried out.
                Event::Service {
                    name: "obj_effect_kill_all",
                    object: Some(object),
                    ..
                } if self.fx.drawn => {
                    let mut listed: Vec<u32> = self
                        .fx
                        .lists
                        .iter()
                        .filter(|&(_, &by)| by == object)
                        .map(|(&h, _)| h)
                        .collect();
                    listed.sort_unstable();
                    for handle in listed {
                        self.fx.lists.remove(&handle);
                        if let Some(&(key, _)) = self.fx.handles.get(&handle) {
                            self.fx
                                .calls
                                .push((self.object.id, player::magic::Fx::Kill(key)));
                        }
                    }
                }
                Event::Voice { id, arg, .. } => self.voices.push((id, arg)),
                // `PRIZE_TR`'s prizes at the object, or at a place.
                Event::Service {
                    name: "obj_scatter_prize_tr",
                    object: Some(object),
                    words,
                    ..
                } => {
                    if let Some(at) = self.object_position(object) {
                        self.pool_prizes.push((OrbModel::Tron, words[1], at));
                    }
                }
                // `PRIZE_MU`'s prizes worth `args[2]` at the object.
                Event::Service {
                    name: "obj_scatter_prize_mu",
                    object: Some(object),
                    words,
                    ..
                } => {
                    if let Some(at) = self.object_position(object) {
                        self.mulan_prizes.push((f32::from_bits(words[1]), at));
                    }
                }
                Event::Service {
                    name: name @ ("prize_appear_tr" | "prize_appear_xaldin"),
                    words,
                    vector: Some(v),
                    ..
                } => {
                    let model = if name == "prize_appear_tr" {
                        OrbModel::Tron
                    } else {
                        OrbModel::Mushroom
                    };
                    let c = |x: f32| if x.is_nan() { 0. } else { x };
                    self.pool_prizes
                        .push((model, words[1], [c(v[0]), c(v[1]), c(v[2])]));
                }
                Event::Service {
                    name: name @ ("bg_hide" | "bg_show"),
                    words,
                    ..
                } => self
                    .bg_groups
                    .push(((words[0] & 63) as u8, name == "bg_show")),
                // FUN_14042e990: a NaN word is read as 0.
                Event::Service {
                    name: "bg_set_belt_conveyor",
                    vector: Some(v),
                    ..
                } => {
                    let c = |x: f32| if x.is_nan() { 0. } else { x };
                    self.bg_belt = Some([c(v[0]), c(v[1]), c(v[2])]);
                }
                Event::Service {
                    name: "bg_set_uvscroll_speed" | "bg_set_animation_speed",
                    words,
                    ..
                } => self.bg_uv_speed = Some(f32::from_bits(words[0])),
                Event::Service {
                    name: "prize_get_all_tr",
                    object: Some(object),
                    ..
                } => {
                    let to = (object != self.object.id)
                        .then(|| self.object_position(object))
                        .flatten();
                    self.tr_take_all.push(to);
                }
                // FUN_1403b6170: the prize table row the script scatters
                // (Soldier's death act passes the row its init stored).
                Event::ScatterPrize { object, count } => {
                    if let Some(at) = self.object_position(object) {
                        self.prizes.push((count, at));
                    }
                }
                // Frame event 31: its first parameter (after the motion slot)
                // is the vibration id.
                Event::MotionEvent {
                    range: false,
                    kind: 0x1f,
                    params,
                    ..
                } => {
                    if let Some(&id) = params.get(1) {
                        self.vibrations.push(id as u8);
                    }
                }
                // Range 10 / 0x21 (attack windows) and frame event 8 (sound)
                // are read from the clip by the host itself.
                Event::MotionEvent { range, kind, .. }
                    if !matches!((range, kind), (true, 10 | 0x21) | (false, 8)) =>
                {
                    self.motion_events.insert((range, kind));
                }
                Event::MotionEvent { .. } => {}
                Event::Unsupported(name) => {
                    self.unsupported.insert(name);
                }
                Event::Presentation { name, .. } => {
                    self.unsupported.insert(name);
                }
                Event::Service {
                    name: "stitch_mp_refill",
                    ..
                } => self.mp_refills += 1,
                Event::Service {
                    name: "obj_reraise",
                    ..
                } => self.reraises += 1,
                Event::Service {
                    name: "genie_form",
                    words,
                    ..
                } => self.genie_form = Some(words[0] as u8),
                // 6:1 FUN_14053dba0 -> FUN_1403dc170: the prize row's drops at a
                // place the script names (M_EX590 scatters as it is struck).
                Event::Service {
                    name: "prize_appear",
                    words,
                    vector: Some(v),
                    ..
                } => self.prizes.push((words[1] as i32, [v[0], v[1], v[2]])),
                // 1:342 FUN_140431590 -> FUN_1403dc3d0: `count` prizes of
                // one kind (the prize table's index, DAT_1405c7390) at a
                // place, a NaN word read as 0; no Jackpot. B_CA050 drops
                // MP this way.
                Event::Service {
                    name: "prize_appear_num",
                    words,
                    vector: Some(v),
                    ..
                } => {
                    let c = |x: f32| if x.is_nan() { 0. } else { x };
                    if let Ok(kind) = u8::try_from(words[1])
                        && kind <= player::enemy_prizes::kind::BIG_DRIVE
                    {
                        self.prize_orbs
                            .push((kind, words[2].min(64), [c(v[0]), c(v[1]), c(v[2])]));
                    }
                }
                // FUN_1403b2850: the script offers a command on a record.
                Event::Service {
                    name: "command_override",
                    words,
                    other,
                    ..
                } => {
                    let r = words[0] as usize;
                    if r < self.offers.len() {
                        self.offers[r] = Some(words[1] as u16);
                        self.offer_targets[r] = other;
                    }
                }
                // 1:237 FUN_1404300a0 → FUN_1403b2910: the four commands on
                // records 3..6 with the object as their target (priority
                // 100, over an empty record or one below 101 [I: the room
                // keeps no record priorities]); the decks show them.
                // 1:359 FUN_14042c3c0 → FUN_1403daf00: the command menu wears
                // the object's own `comd` image and sequence (BAR types
                // 0x18 / 0x19 of its archive, FUN_14015dde0); 1:360
                // FUN_14042c3e0 → FUN_14015db30 puts the menu's own back.
                Event::Service {
                    name: name @ ("obj_hook_command_image" | "obj_reset_command_image"),
                    ..
                } => self.command_image = Some(name == "obj_hook_command_image"),
                // 10:6 FUN_1403db140 (the sheet mode in the second word) and
                // 10:7 FUN_1403db100: the command menu's object deck
                // (object_deck.rs).
                Event::Service {
                    name: "obj_set_special_command",
                    words,
                    ..
                } => self.special_command = Some(u8::try_from(words[1]).ok()),
                Event::Service {
                    name: "obj_reset_special_command",
                    ..
                } => self.special_command = Some(None),
                Event::Service {
                    name: "command_override_top",
                    words,
                    object,
                    ..
                } => {
                    for (k, &cmd) in words[..4].iter().enumerate() {
                        self.offers[3 + k] = u16::try_from(cmd).ok();
                        self.offer_targets[3 + k] = object;
                    }
                }
                Event::Service {
                    name: "obj_add_hp",
                    object: Some(PLAYER_OBJECT),
                    words,
                    ..
                } => self.sora_hp.push(words[0] as i32),
                Event::Service {
                    name: "trap_tutorial_open",
                    words,
                    ..
                } => self.tutorials.push(words[0]),
                Event::Service {
                    name: "jigsaw_get",
                    words,
                    ..
                } => self.jigsaw.push((words[0] as u8, words[1] as u8)),
                Event::Service {
                    name: "obj_start_mpdrive",
                    object: Some(PLAYER_OBJECT),
                    words,
                    ..
                } => self.sora_mpdrive.push(f32::from_bits(words[0])),
                Event::Service {
                    name: "camera_cancel",
                    words,
                    ..
                } => self.camera_cancels.push(words[0] != 0),
                // 1:365 FUN_140430230 / 1:366 FUN_140430250: the command
                // manager's locked groups (reaction_command::State).
                Event::Service {
                    name: name @ ("command_disable_group" | "command_enable_group"),
                    words,
                    ..
                } => self
                    .command_groups
                    .push((name == "command_disable_group", words[0])),
                // 1:354 FUN_140430690, 1:356 FUN_1404306b0, 1:334
                // FUN_140430150: the HUD's layers and the command manager's
                // input; 1:322 FUN_140430130: the Items command
                // (reaction_command::State::switch_menu).
                Event::Service {
                    name:
                        name @ ("event_layer_off"
                        | "event_layer_on"
                        | "command_enable"
                        | "command_enable_item"
                        | "command_set_side_b"),
                    ..
                } => self.menu_switches.push(name),
                Event::Service {
                    name: "obj_show_picture",
                    object,
                    words,
                    ..
                } => {
                    self.picture_calls.push(PictureCall::Show {
                        object,
                        scene: words[1] as usize,
                        handle: words[2],
                    });
                    self.presentations.push(("obj_show_picture", object, words));
                }
                Event::Service {
                    name: "picture_change",
                    words,
                    ..
                } => self.picture_calls.push(PictureCall::Change {
                    handle: words[0],
                    scene: words[1] as usize,
                }),
                Event::Service {
                    name: "picture_set_pos",
                    words,
                    ..
                } => self.picture_calls.push(PictureCall::Pos {
                    handle: words[0],
                    at: [
                        f32::from_bits(words[1]) as i32,
                        f32::from_bits(words[2]) as i32,
                    ],
                }),
                Event::Service {
                    name: "camera_begin_scope",
                    words,
                    ..
                } => self.scope_calls.push(ScopeCall::Begin {
                    height: f32::from_bits(words[1]),
                }),
                Event::Service {
                    name: "camera_end_scope",
                    ..
                } => self.scope_calls.push(ScopeCall::End),
                Event::Service {
                    name: "camera_set_scope_zoom",
                    words,
                    ..
                } => self
                    .scope_calls
                    .push(ScopeCall::Zoom(f32::from_bits(words[0]))),
                Event::Service {
                    name: "camera_set_scope_closeup_distance",
                    words,
                    ..
                } => self
                    .scope_calls
                    .push(ScopeCall::Closeup(f32::from_bits(words[0]))),
                Event::Service {
                    name: "camera_set_scope_target_pos",
                    vector: Some(v),
                    ..
                } => {
                    let c = |x: f32| if x.is_nan() { 0. } else { x };
                    self.scope_calls
                        .push(ScopeCall::Target([c(v[0]), c(v[1]), c(v[2])]));
                }
                // FUN_1403db2f0: the event `name` of the object's archive
                // becomes the current one, based on the object the third
                // argument names (FUN_1403ad270), when it names one.
                Event::Service {
                    name: "obj_camera_start" | "obj_camera_start_global",
                    object: Some(object),
                    other,
                    words,
                    ..
                } => {
                    if let Some(entry) = self
                        .object_entry(object)
                        .or_else(|| (object == PLAYER_OBJECT).then_some(PLAYER_ENTRY))
                    {
                        self.cameras.push(CameraStart {
                            entry,
                            name: words[1].to_le_bytes(),
                            base: other,
                        });
                    }
                }
                Event::Service {
                    name:
                        name @ ("camera_watch"
                        | "func_screen_whiteout"
                        | "func_screen_whitein"
                        | "screen_fadeout"
                        | "screen_fadein"
                        | "camera_reset"
                        | "message_open"
                        | "message_close"
                        | "obj_star"
                        | "camera_warp"
                        | "friend_set_target"
                        | "friend_add_warp_point"
                        | "friend_invalidate_warp_point"
                        | "friend_force_warp"),
                    object,
                    words,
                    ..
                } => self.presentations.push((name, object, words)),
                // 1:255 / 1:256 (FUN_14042c440 / FUN_14042c470) switch all of
                // the object's meshes, 1:335 / 1:336 (FUN_14042c4a0 /
                // FUN_14042c4d0) those on one bone (the second argument).
                Event::Service {
                    name:
                        name @ ("obj_disable_occ"
                        | "obj_enable_occ"
                        | "obj_disable_occ_bone"
                        | "obj_enable_occ_bone"),
                    object,
                    words,
                    ..
                } if object == Some(self.object.id) => {
                    let bone = name.ends_with("_bone").then_some(words[1] as i32);
                    self.occ
                        .push(Occ::Switch(bone, name.starts_with("obj_enable")));
                }
                // 1:344 FUN_14042c500: the object's meshes are dropped.
                Event::Service {
                    name: "obj_clear_occ",
                    object,
                    ..
                } if object == Some(self.object.id) => self.occ.push(Occ::Clear),
                // 6:0 camera_shake (FUN_1402c7b70 / FUN_1402c78b0) writes
                // only two sine offsets, DAT_140abc620 / 624 (FUN_14015efb0).
                // No code in the PC build reads them (T852: whole-code
                // instruction and reference searches find only the writes),
                // so the shake shows nothing on PC.
                Event::Service {
                    name: "camera_shake",
                    ..
                } => {}
                Event::Service {
                    name: "obj_fadeout_se",
                    words,
                    ..
                } => self.sound_fades.push((words[0], words[1] as i32)),
                Event::Service {
                    name: "sound_set_bgse_volume",
                    words,
                    ..
                } => self.ambient_heard = Some(words[0] as i32 > 0),
                Event::Service {
                    name: "treasure_get",
                    words,
                    ..
                } => self.treasures.push(words[0]),
                Event::Service { name, words, .. }
                    if super::capture_form::NAMES.contains(&name) =>
                {
                    self.services.insert(name);
                    self.player_body.push((name, words));
                }
                Event::Service { name, .. } => {
                    self.services.insert(name);
                }
                Event::Sound {
                    id,
                    position,
                    handle: Some(handle),
                    ..
                } => self.sound_loops.push((id, position, handle)),
                Event::Sound { id, position, .. } => self.sounds.push((id, position)),
                // Sora plays what a running limit captures for him (the
                // summon host reads his stand-in's capture); another
                // victim's is not drawn.
                Event::MotionCapture { victim, .. }
                    if victim == PLAYER_OBJECT && self.limit.is_some() => {}
                // A boss captures Sora into a motion of its own set.
                Event::MotionCapture {
                    captor,
                    victim,
                    motion,
                    blend,
                } if victim == PLAYER_OBJECT
                    && captor != self.object.id
                    && let Some(entry) = self
                        .world
                        .objects
                        .get(captor as usize)
                        .and_then(|o| o.as_deref())
                        .map(|o| o.sys.entry_id)
                        .filter(|&e| e != self.object.sys.entry_id) =>
                {
                    self.made_captures.push((entry, motion, blend));
                }
                Event::MotionCapture {
                    victim,
                    motion,
                    blend,
                    ..
                } if victim == PLAYER_OBJECT => {
                    self.sora_captures.push((motion, blend));
                    // He plays it from this call on (FUN_1403c6cc0), so its
                    // first frame's range 27 already holds when this frame's
                    // hits are told to the script.
                    self.facts.player_star |=
                        usize::try_from(motion).is_ok_and(|m| self.captured_star.contains(&m));
                    self.sora_capture_clock = Some((motion, 0));
                }
                Event::MotionCapture { .. } => {
                    self.unsupported.insert("obj_motion_capture");
                }
                Event::AttackStrike {
                    slot,
                    target: Some(PLAYER_OBJECT),
                    given: Some(a),
                    ..
                } => {
                    let (key, from) = direct_strike(&a);
                    self.strikes.push((slot, key, from));
                }
                Event::AttackStrike {
                    slot,
                    target: Some(ENEMY),
                    param,
                    serial,
                    from,
                    ..
                } => self.enemy_strikes.push((slot, param, serial, from)),
                // A battle actor's own script strikes the actor itself
                // (B_EX100's reaction commands, trigger 17): the host lands
                // it on the actor (`enemy_battle_hits::enemy_strike_volumes`).
                Event::AttackStrike {
                    slot,
                    target: Some(target),
                    param,
                    serial,
                    from,
                    ..
                } if target == self.object.id && target != ENEMY => {
                    self.enemy_strikes.push((slot, param, serial, from))
                }
                // Only a limit scene runs the action threads `obj_hook`
                // binds to objects.
                Event::MagicStart { .. } => {
                    self.unsupported.insert("obj_hook");
                }
                Event::Signal { code, argument } => self.signals.push((code, argument)),
                _ => {}
            }
        }
    }

    /// What the script asked of the host since the last call: the sound
    /// effects to play, the voice lines, and the names of the requests that
    /// nothing here plays (each reported once).
    pub fn take_reports(&mut self) -> ScriptReports {
        let new = |set: &std::collections::BTreeSet<&'static str>,
                   reported: &mut std::collections::BTreeSet<&'static str>| {
            set.iter()
                .copied()
                .filter(|name| reported.insert(name))
                .collect::<Vec<_>>()
        };
        ScriptReports {
            sounds: std::mem::take(&mut self.sounds),
            voices: std::mem::take(&mut self.voices),
            services: new(&self.services, &mut self.reported),
            unsupported: new(&self.unsupported, &mut self.reported),
            occ: std::mem::take(&mut self.occ),
            laser: std::mem::take(&mut self.laser_log),
            crowd: self.world.laser.clone(),
            vibrations: std::mem::take(&mut self.vibrations),
            player_body: std::mem::take(&mut self.player_body),
            sound_loops: std::mem::take(&mut self.sound_loops),
            sound_fades: std::mem::take(&mut self.sound_fades),
            ambient_heard: self.ambient_heard.take(),
            treasures: std::mem::take(&mut self.treasures),
        }
    }

    fn record_faults(&mut self) {
        if self.fault.is_none() {
            if let Some((word, fault)) = self.object.script.faults.first() {
                self.fault = Some(format!("script fault at word {word}: {fault:?}"));
            } else if let Some((entry, (word, fault))) = self
                .world
                .objects
                .iter()
                .flatten()
                .find_map(|o| o.script.faults.first().map(|f| (o.sys.entry_id, f)))
            {
                self.fault = Some(format!(
                    "made object {entry:#x}: script fault at word {word}: {fault:?}"
                ));
            } else if let Some((table, index)) = self.world.missing.first() {
                self.fault = Some(format!("trap {table}:{index} has no translation"));
            }
        }
    }

    pub fn position(&self) -> Vec3 {
        self.object.sys.position
    }

    /// [Tour aid] `KH2RW_TOUR_UNSTICK`: how far the object is along the walk
    /// path it walks forward, and the scene place of the path's next node;
    /// none unless it has a node to reach (`set_path_target_point`) more
    /// than a node on.
    pub fn route_progress(&self) -> Option<(f32, Vec3)> {
        let s = &self.object.sys;
        let route = s.route.as_ref().filter(|r| !r.active && r.forward)?;
        if route.stop_index < 0 || route.stop_index as f32 - route.t <= 1. {
            return None;
        }
        let p = route.point(route.t.floor() as i32 + 1);
        Some((route.t, [p[0], -p[1], -p[2]]))
    }

    /// [Tour aid] Stand the object at `at` (scene), as if it had got there.
    pub fn tour_place(&mut self, at: Vec3) {
        self.object.sys.position = at;
    }
    /// An object camera of this script's world is the current event
    /// (`World::camera_event`, FUN_1403db2f0 -> FUN_1403ad2d0).
    pub fn camera_event_running(&self) -> bool {
        self.world.camera_event.is_some()
    }
    /// The object's stop requests stop it (+0x64c bit 0 from the stop
    /// table, FUN_1403baad0).
    pub fn stopped(&self) -> bool {
        self.object.sys.stop.stopped()
    }
    /// FUN_1403bab20's test of a ridden object: its motion's range 0x26
    /// (`+0x18c` bit 28) or its type-13 class bit (`+0x6c8` bit 15) lets an
    /// object riding its meshes step off their edges.
    pub fn lets_riders_off(&self) -> bool {
        let s = &self.object.sys;
        s.motion.flags.word & 0x1000_0000 != 0
            || s.class_flags & enemy::sysobj::class_flag::TYPE_13 != 0
    }
    /// What the object stands on (obj+0x9d8), the host's key and mesh.
    pub fn riding(&self) -> Option<enemy::env::Riding> {
        self.object.sys.riding
    }
    /// The area's zone task (FUN_1403a4f90) tagged the object: +0xcf4, the
    /// word `touch_zone` reads.
    pub fn set_zone_tag(&mut self, tag: u32) {
        self.object.sys.rtn_time[7] = tag;
    }
    /// The spawn record's serial (FUN_1403b5bf0; 0 without one).
    pub fn spawn_serial(&self) -> u16 {
        self.object.sys.spawn_serial
    }
    /// Where an object of the script's world stands (its own, or one its
    /// script made).
    fn object_position(&self, id: u32) -> Option<Vec3> {
        if id == self.object.id {
            return Some(self.object.sys.position);
        }
        // Sora's stand-in follows the host's player.
        if id == PLAYER_OBJECT {
            return Some(self.player);
        }
        let o = self.world.objects.get(id as usize)?.as_deref()?;
        Some(o.sys.position)
    }
    /// Where an object of the script's world stands and its heading (its
    /// own, or one its script made).
    pub fn object_frame(&self, id: u32) -> Option<(Vec3, f32)> {
        if id == self.object.id {
            return Some((self.object.sys.position, self.object.sys.yaw));
        }
        let o = self.world.objects.get(id as usize)?.as_deref()?;
        Some((o.sys.position, o.sys.yaw))
    }
    /// The model of an object the script made (its object entry's).
    pub fn object_entry(&self, id: u32) -> Option<u32> {
        if id == self.object.id {
            return Some(self.object.sys.entry_id);
        }
        Some(
            self.world
                .objects
                .get(id as usize)?
                .as_deref()?
                .sys
                .entry_id,
        )
    }
    /// Where the host put an object it places itself (Stitch's camera
    /// space).
    pub fn set_position(&mut self, p: Vec3) {
        self.object.sys.position = p;
    }
    /// A grab carries the object (`obj_attach`, +0x6a0).
    pub fn attached(&self) -> bool {
        self.object.sys.attached.is_some()
    }
    /// A summon's limit deck while it is up: Chicken Little's (mode 5) or
    /// Stitch's (mode 4), (command, selector) rows.
    pub fn special_deck(&self) -> Option<Vec<(u16, u16)>> {
        let f = self.object.friend.as_deref()?;
        if f.limit {
            return Some(enemy::friend::CHICKEN_LITTLE_DECK.to_vec());
        }
        let s = f.stitch.as_deref()?;
        s.limit.then(|| enemy::friend::STITCH_DECK.to_vec())
    }
    /// The deck's sheet mode (FUN_1403db140's argument).
    pub fn special_mode(&self) -> Option<u8> {
        let f = self.object.friend.as_deref()?;
        if f.limit {
            return Some(5);
        }
        f.stitch.as_deref()?.limit.then_some(4)
    }
    /// Chicken Little's limit mode (+0x28 bit 0): his first-person view.
    pub fn chicken_limit(&self) -> bool {
        self.object.friend.as_deref().is_some_and(|f| f.limit)
    }
    /// Stitch's limit: Sora rides in camera space at this screen point.
    pub fn stitch_sora_point(&self) -> Option<[f32; 4]> {
        let s = self.object.friend.as_deref()?.stitch.as_deref()?;
        s.limit.then_some(enemy::friend::stitch::SORA_POINT)
    }

    /// Chicken Little's aim point (personality +0x40).
    pub fn aim(&self) -> Option<Vec3> {
        Some(self.object.friend.as_deref()?.aim)
    }

    /// Chicken Little's aim point (personality +0x40), as FUN_1401cb830
    /// sets it in his limit mode.
    pub fn set_aim(&mut self, aim: Vec3) {
        if let Some(f) = self.object.friend.as_deref_mut() {
            f.aim = aim;
        }
    }

    /// Stitch's screen position (x right, y down, depth, heading), once
    /// it is set.
    pub fn stitch_screen(&self) -> Option<[f32; 4]> {
        let s = self.object.friend.as_deref()?.stitch.as_deref()?;
        s.valid.then_some(s.screen)
    }
    /// The enemies the script made that the gallery draws for it.
    pub fn made_fighters(&self) -> Vec<MadeFighter> {
        self.world
            .objects
            .iter()
            .flatten()
            .filter_map(|o| made_fighter(o))
            .collect()
    }
    /// The `unit_enable` / `unit_disable` calls since the last take, in
    /// order: (spawn point id, enabled).
    pub fn take_unit_requests(&mut self) -> Vec<(u32, bool)> {
        std::mem::take(&mut self.world.unit_requests)
    }
    /// `obj_levelup_unit`: the units to level up, in order.
    pub fn take_unit_level_ups(&mut self) -> Vec<u32> {
        std::mem::take(&mut self.world.unit_level_ups)
    }
    /// `func_history_clear_enemy` calls since the last look.
    pub fn take_history_clears(&mut self) -> u32 {
        std::mem::take(&mut self.world.history_clears)
    }
    /// Objects the script made of an entry `enemy_summon_entry` drew: each
    /// leaves this script's world (their entry, place and heading) to fight
    /// as an actor of its own.
    pub fn take_summoned(&mut self) -> Vec<(u32, Vec3, f32)> {
        let summoned = std::mem::take(&mut self.world.summoned);
        let mut out = Vec::new();
        for o in self.world.objects.iter_mut().flatten() {
            if !o.sys.gone && summoned.contains(&o.sys.model) {
                o.sys.gone = true;
                out.push((o.sys.model, o.sys.position, o.sys.yaw));
            }
        }
        out
    }
    pub fn part_tint(&self, group: u8) -> [f32; 4] {
        self.object.sys.part_tint(group)
    }
    /// See [`enemy::sysobj::Sysobj::stealth_tint`].
    pub fn stealth_tint(&self, group: u8) -> Option<[f32; 3]> {
        self.object.sys.stealth_tint(group)
    }
    /// See [`super::enemy_battle::Brain::shown`].
    pub fn shown(&self) -> (f32, bool) {
        let s = &self.object.sys;
        (s.fade.value, s.hidden || s.hidden_parts == u32::MAX)
    }
    /// See [`super::enemy_battle::Brain::part_hidden`].
    pub fn part_hidden(&self, group: u8) -> bool {
        self.object.sys.part_hidden(group)
    }
    /// FUN_1403cd810 / FUN_1403cc9b0 from the object's player class
    /// (`nm_gun`): show or hide part `part` (-1: all).
    pub fn show_part(&mut self, part: u32, shown: bool) {
        self.object.sys.show_part(part, shown);
    }
    /// FUN_1403b6670(obj, id, 1, 0) from the object's player class
    /// (`nm_gun`): element `id` of the object's own effect list, bound to
    /// it. The handle names it to [`Self::end_effect`]; the start is played
    /// with the brain's next events.
    pub fn start_effect(&mut self, id: u16) -> u32 {
        let handle = self.world.next_effect_handle();
        self.world.events.push(enemy::world::Event::EffectStart {
            object: self.object.id,
            effect: i32::from(id),
            arguments: [1, 0],
            handle,
            position: None,
            bound: true,
            other: None,
        });
        handle
    }
    /// FUN_1402be8f0 on an effect [`Self::start_effect`] made: its loop
    /// ends and it is marked done (+0xc bit 0), as script trap 0:85.
    pub fn end_effect(&mut self, handle: u32) {
        self.world.events.push(enemy::world::Event::EffectCommand {
            trap: 85,
            handle,
            words: [0; 2],
            vector: None,
        });
    }
    /// The object's fade (+0xa08): its alpha and whether it is falling.
    pub fn fade(&self) -> (f32, bool) {
        let f = &self.object.sys.fade;
        (f.value, f.rate < 0.)
    }

    /// Record every trap the script calls (a development aid).
    pub fn trace(&mut self) {
        self.world.trace.get_or_insert_with(Vec::new);
    }

    /// The traps called since the last call, in order.
    pub fn take_trace(&mut self) -> Vec<(u16, u16)> {
        self.world
            .trace
            .as_mut()
            .map(std::mem::take)
            .unwrap_or_default()
    }

    /// The summon's friend state for the host log: band, speed, walk, run,
    /// target, flags.
    pub fn friend_state(&self) -> Option<(usize, f32, f32, f32, u32, u32)> {
        let f = self.object.friend.as_deref()?;
        Some((
            f.band,
            self.object.sys.move_speed,
            f.walk,
            f.run,
            self.object.sys.target.id,
            f.flags,
        ))
    }

    /// The traps the script called that have no translation, once each.
    pub fn missing_traps(&self) -> Vec<(u16, u16)> {
        let mut m = self.world.missing.clone();
        m.sort_unstable();
        m.dedup();
        m
    }
    pub fn yaw(&self) -> f32 {
        self.object.sys.yaw
    }
    /// The host's pose of the object this tick, for the script's bone
    /// queries next tick (`trap_obj_apply_bone_matrix`).
    pub fn set_own_pose(&mut self, pose: OwnPose) {
        self.own_pose = Some(pose);
    }
    /// Reaction class 5 (FUN_14040fbf0): the object is held by the pulling
    /// volume `key` (see [`enemy::sysobj::Sysobj::magnet_hold`]).
    pub fn magnet_hold(&mut self, key: u64, centre: Vec3, hold_spin: (f32, f32), body: Vec3) {
        let clips = ClipView {
            base: &self.clips,
            captured: &self.captured,
        };
        self.object
            .sys
            .magnet_hold(key, centre, hold_spin, body, &clips);
    }

    /// The holding volume's centre this frame, or its end (FUN_1403d22d0):
    /// the release in mode 0xe draws its rise from the engine's generator
    /// (DAT_140783ca0 x 0x10dcd, `rand / 2^32 x 20`, FUN_14040fb60).
    pub fn magnet_follow(&mut self, volumes: &[player::magic::Volume]) {
        let Some(key) = self.object.sys.magnet.and_then(|m| m.key) else {
            return;
        };
        match volumes.iter().find(|v| v.key == key) {
            Some(v) => self.object.sys.magnet_follow(Some(v.centre), 0.),
            None => {
                let rise = self.world.engine_rng.step() as f32 * 2.328_306_4e-10 * 20.;
                self.object.sys.magnet_follow(None, rise);
            }
        }
    }

    /// FUN_1403d1730's last step for a hit on Sora: the attack's owner's
    /// OBJ_ATTACK (FUN_140410ce0) with Sora and the attack: a script attack
    /// object (`slot`) or a motion window's attack `param_id`.
    pub fn attack_reached_player(&mut self, slot: Option<usize>, param_id: i32) {
        self.attack_reached(PLAYER_OBJECT, slot, param_id);
    }

    /// FUN_1403da250 on Sora: what carries him by this script's `obj_attach`
    /// (a grab) lets him go, and the routine the attach was given runs.
    pub fn let_go_of_player(&mut self) {
        let sora = self.world.player_proxy.as_deref();
        if sora.is_none_or(|p| p.sys.attached.is_none()) {
            return;
        }
        let env = BrainEnv {
            own_collider: self.collider,
            own_pose: self.own_pose.as_ref().map(|p| (self.object.id, p)),
            lent_poses: &self.lent_poses,
            room: None,
            clips: ClipView {
                base: &self.clips,
                captured: &self.captured,
            },
            player: self.player,
            player_yaw: self.player_yaw,
            facts: self.facts,
            commands: &self.commands,
            fx: &self.fx,
        };
        self.object.let_go_of_player(&mut self.world, &env);
        self.drain_events();
        self.record_faults();
    }

    /// The same for a motion window's attack `param_id` that reached another
    /// fighter's object `victim` (lent into this world for the call).
    pub fn attack_reached_object(&mut self, victim: u32, slot: Option<usize>, param_id: i32) {
        if let Some(slot) = slot {
            self.mark_attack_hit(victim, slot);
        }
        self.attack_reached(victim, slot, param_id);
    }

    fn attack_reached(&mut self, victim: u32, slot: Option<usize>, param_id: i32) {
        let env = BrainEnv {
            own_collider: self.collider,
            own_pose: self.own_pose.as_ref().map(|p| (self.object.id, p)),
            lent_poses: &self.lent_poses,
            room: None,
            clips: ClipView {
                base: &self.clips,
                captured: &self.captured,
            },
            player: self.player,
            player_yaw: self.player_yaw,
            facts: self.facts,
            commands: &self.commands,
            fx: &self.fx,
        };
        self.object
            .attack_reached(&mut self.world, &env, victim, slot, param_id);
        self.drain_events();
        self.take_player_queue();
        self.record_faults();
    }

    /// The partner's stand-in and its hook, while a thread holds one.
    fn partner_hook(&self) -> Option<&enemy::world::Object> {
        let id = self.world.partner_proxy?;
        self.world
            .objects
            .get(id as usize)?
            .as_deref()
            .filter(|o| o.sys.hook.is_some() && !o.sys.gone)
    }

    /// The model word of the partner's stand-in: the member's own entry,
    /// whose clips the host registered (`enemy_battle::load_made_part`), so
    /// the script's motion starts, root motion and ends on it are the
    /// member's. `None` when no stand-in was made.
    pub fn set_partner_model(&mut self, entry: u32) -> Option<()> {
        let id = self.world.partner_proxy?;
        let o = self.world.objects.get_mut(id as usize)?.as_mut()?;
        o.sys.model = enemy::sysobj::model_entry(entry);
        Some(())
    }

    /// [Tour aid] `KH2RW_TOUR_DECK_PICK`: the stick a player would hold to
    /// walk the hooked stand-in toward this script's own object (the final
    /// Xemnas's Riku carrying Sora to Rescue, group 7 radius 200), in the
    /// script's coordinates; none once within 150 or with no hook.
    pub fn tour_partner_toward(&self) -> Option<Vec3> {
        let from = self.partner_hook()?.sys.position;
        let to = self.object.sys.position;
        let d = [to[0] - from[0], 0., to[2] - from[2]];
        let n = (d[0] * d[0] + d[2] * d[2]).sqrt();
        (n > 150.).then(|| [d[0] / n, 0., d[2] / n])
    }

    /// The partner's stand-in's model word, when there is a stand-in.
    pub fn partner_model(&self) -> Option<u32> {
        let id = self.world.partner_proxy?;
        Some(self.world.objects.get(id as usize)?.as_ref()?.sys.model)
    }

    /// The motions the script queued behind Sora's (his stand-in's queue);
    /// a running limit keeps its own.
    fn take_player_queue(&mut self) {
        self.partner_held = self.partner_hook().map(|o| {
            let s = &o.sys;
            HeldMember {
                position: s.position,
                yaw: s.yaw,
                // A capture plays the captor's set: nothing of the member's.
                motion: (s.capture.is_none()).then_some(s.motion.slot),
                tick: s.motion.tick,
                serial: s.motion.serial,
                blend: s.motion.blend,
                air: s.airborne,
            }
        });
        if self.limit.is_some() || self.world.limit.is_some() {
            return;
        }
        self.members_placed.append(&mut self.world.members_placed);
        self.members_faced.append(&mut self.world.members_faced);
        for (n, id, serial) in std::mem::take(&mut self.member_serials) {
            if let Some(Some(o)) = self.world.objects.get(id as usize)
                && o.sys.motion.serial != serial
            {
                self.members_motions
                    .push((n, o.sys.motion.slot, o.sys.motion.blend));
            }
        }
        let carried = self.world.player_carried.take();
        if let Some(p) = self.world.player_placed.take() {
            self.sora_placed = Some(p);
            self.sora_carried = carried.and_then(|(to, bone)| self.carrying_frame(to, bone));
        }
        if let Some(y) = self.world.player_faced.take() {
            self.sora_faced = Some(y);
        }
        if let Some(up) = self.world.player_sysjump.take() {
            self.sora_sysjumps.push(up);
        }
        if let Some(start) = self.world.player_motion_start.take() {
            self.sora_motion_starts.push(start);
        }
        self.sora_idle |= std::mem::take(&mut self.world.player_idle);
        if let Some(p) = self.world.player_proxy.as_mut() {
            self.sora_pushed.append(&mut p.sys.motion_queue);
            // `method_obj_jump` on Sora (FUN_1403cbb00).
            if let Some(jump) = p.sys.take_pending_jump() {
                self.sora_jumps.push(jump);
            }
            // FUN_1403b9da0 on Sora: the move request (+0xa28) his jump's
            // physics reads; a script that steers him sets it each tick
            // (F_TT110's hook thread, toward the animal he jumped at).
            if p.sys.move_speed > 0. {
                self.sora_steer = Some((p.sys.move_direction, p.sys.move_speed));
                p.sys.move_speed = 0.;
            }
            // `obj_move_request` on Sora: F_CA050's Launch walks him round
            // the barrel with it, each tick, until he stands on its axis.
            if p.sys.request_speed != 0. {
                self.sora_request = Some((p.sys.request_direction, p.sys.request_speed));
            }
            p.sys.request_direction = [0.; 3];
            p.sys.request_speed = 0.;
            let falling = p.sys.falling();
            if falling && !self.proxy_falling {
                let m = p.sys.jump_motions;
                self.sora_falls.push((m.fall, m.land));
            }
            self.proxy_falling = falling;
        }
    }

    /// The lights the script made (FUN_1403f6f80's pool).
    pub fn lights(&self) -> &[Option<enemy::world::Light>] {
        &self.world.lights
    }

    /// The vacuums the script made (FUN_1403f8f20's list).
    pub fn vacuums(&self) -> &[Option<enemy::world::Vacuum>] {
        &self.world.vacuums
    }

    /// FUN_1403ba600 for the object's REACTION shape of `group`.
    pub fn reaction_offered(&self, command: i32, group: i32, default_groups: u32) -> bool {
        let s = &self.object.sys;
        s.reaction_groups
            .offered(s.script_group_bits(), default_groups, command, group)
    }
    /// FUN_1403ba550: whether the object's collision group is on.
    pub fn group_on(&self, group: i32, default_groups: u32) -> bool {
        let s = &self.object.sys;
        s.reaction_groups
            .group_on(s.script_group_bits(), default_groups, group)
    }
    /// The engine state a boss run logs: the revenge gauge and its limit,
    /// the active state pattern, the bound sheet and the class bits.
    pub fn boss_state(&self) -> serde_json::Value {
        let s = &self.object.sys;
        serde_json::json!({"yaw":s.yaw,"move":[s.move_direction[0], s.move_direction[2], s.move_speed],
            "velocity":s.velocity,"target":s.target.id,"mode":format!("{:#x}", s.mode_flags()),
            "revenge":s.revenge,"karma_limit":s.karma_limit,
            "patterns":format!("{:#x}", s.active_patterns()),"sheet":s.sheet,
            "max_hp":s.stats.max_hp,"class":format!("{:#x}", s.class_flags),
            "dead":s.state_flags & enemy::sysobj::state_flag::DEAD_MARKED != 0,
            "airborne":s.airborne,"air_blocked":s.air_blocked(),"jumping":s.is_jump(),
            "motion_flags":format!("{:#x}", s.motion.flags.word),"flags":format!("{:#x}", s.flags),
            "y":s.position[1],"wall_radius":self.wall_radius,
            "map_body":s.map_body.map(|b| [b.radius, b.height, b.offset, b.mode as f32, b.class as f32]),
            "no_floor":s.no_floor,"motion_tick":s.motion.tick,"blend":s.motion.blend,
            "pending_mode":s.pending_mode,"acts_flags":self.object.acts.flags,"turn_rate":s.turn_rate,
            "unit":s.unit,"route":s.route.as_ref().map(|r| [r.t, r.progress]),
            "targets":s.targets.as_ref().map(Vec::len),
            "pc":[self.object.script.main.as_ref().map(|t| t.pc),
                  self.object.script.act_thread.as_ref().map(|t| t.pc)],
            "made":self.world.objects.iter().flatten().filter(|o| !o.sys.gone)
                .map(|o| (o.id, o.sys.model, o.sys.hit_shapes.len())).collect::<Vec<_>>()})
    }
    pub fn hp(&self) -> i32 {
        self.object.sys.hp
    }
    /// HP pool `index` (the object's sheet, `index * 12`: HP and maximum).
    pub fn pool(&self, index: usize) -> Option<(i32, i32)> {
        self.object.sys.pool(index).map(|p| (p.hp, p.max))
    }
    /// +0x6c8, the object's class bits (ENEMY, ZAKO, BOSS, ...).
    pub fn class_flags(&self) -> u32 {
        self.object.sys.class_flags
    }
    /// A boss-class object (+0x6c8 bit 10).
    pub fn boss(&self) -> bool {
        self.object.sys.class_flags & enemy::sysobj::class_flag::BOSS != 0
    }
    /// +0x4dc: the team.
    pub fn team(&self) -> i32 {
        self.object.sys.team
    }
    /// The ENMP row `btlobj_set_sheet` bound (none before any).
    pub fn sheet(&self) -> Option<i32> {
        self.object.sys.sheet
    }
    /// The sheet's pools above pool 0 as (hp, max): the parts a boss's
    /// `sheet_hp(n)` reads (the final ride's dragon breaks a part at 0).
    pub fn part_pools(&self) -> Vec<(i32, i32)> {
        self.object
            .sys
            .extra_pools
            .iter()
            .map(|p| (p.hp, p.max))
            .collect()
    }
    /// Part `n` of [`Self::part_pools`] has this much HP left (a fight another
    /// player's game began goes on here).
    pub fn set_part(&mut self, n: usize, hp: i32) {
        self.object.sys.set_pool_hp(n + 1, hp);
    }
    /// [Tour setup] Leave the first part pool that still has HP at 1, for
    /// one hit to break.
    pub fn wear_next_part(&mut self) -> Option<usize> {
        let pools = &mut self.object.sys.extra_pools;
        let p = pools.iter().position(|p| p.hp > 0)?;
        pools[p].hp = 1;
        Some(p)
    }
    pub fn alive(&self) -> bool {
        !self.object.sys.gone && !self.object.acts.locked()
    }
    /// It has died (+0x9b8 bit 2), rather than left.
    pub fn died(&self) -> bool {
        self.object.sys.state_flags & enemy::sysobj::state_flag::DEAD_MARKED != 0
    }
    /// Whether its body and Sora's push each other apart: not while it is
    /// carried by him (`obj_attach`, Marluxia's opening), see
    /// [`enemy::sysobj::Sysobj::pushes_against`].
    pub fn pushes_player(&self) -> bool {
        self.object.sys.pushes_against(PLAYER_OBJECT)
    }
    pub fn reacts(&self) -> bool {
        self.object.reacts()
    }
    pub fn push_fixed(&self) -> bool {
        self.object.push_fixed()
    }
    pub fn targetable(&self) -> bool {
        self.object.targetable()
    }
    pub fn strikable(&self) -> bool {
        self.object.strikable()
    }
    pub fn lockable(&self) -> bool {
        self.object.lockable()
    }
    /// The spawn record's reaction command ([`Carried::command`]).
    pub fn spawn_command(&self) -> u16 {
        self.setup.carried.command
    }
    pub fn record_mut(&mut self) -> &mut combat::HitRecord {
        &mut self.object.sys.record
    }
    /// The object's [`super::enemy_battle::HitGate`].
    pub fn hit_gate(&self) -> super::enemy_battle::HitGate {
        gate_of(&self.object.sys)
    }
    /// How it takes a blow now, for the other players' games of a party
    /// (`shared_taking`; the patterns' rules are `enemy::damage`'s).
    pub fn taking(&self) -> super::shared_taking::Taking {
        use super::shared_taking::{Taking, pack, rule};
        let sys = &self.object.sys;
        let mask = sys.active_patterns();
        let bit = |n: u32| mask >> n & 1 != 0;
        let flying = sys.mode_flags() & 2 != 0 || sys.motion.flags.word & 0x40 != 0;
        let mut rules = 0;
        for (on, r) in [
            (bit(9), rule::SPARED),
            (bit(10), rule::SPARED_BODY),
            (bit(11), rule::SPARED_BY_MEMBERS),
            (sys.sheet.is_none(), rule::NO_SHEET),
            (
                sys.mode_flags() & 0x10 != 0 || sys.damage_in_air(),
                rule::AIR,
            ),
            (bit(15), rule::ONE_BY_MEMBERS),
            (sys.stop.no_reaction() || sys.cycle.is_some(), rule::STILL),
        ] {
            rules |= if on { r } else { 0 };
        }
        let small = |v: i32| v.clamp(0, u16::MAX.into()) as u16;
        Taking {
            defense: sys.stats.defense.clamp(i16::MIN.into(), i16::MAX.into()) as i16,
            cap: small(sys.stats.cap),
            min: small(sys.stats.min),
            floor: small(sys.pool(0).map_or(0, |p| p.min)),
            weakness: sys.stats.weakness.map(small),
            rules,
            classes: pack(|r| {
                let to = enemy::damage::patn_override(
                    &self.world.patn,
                    mask,
                    r,
                    false,
                    sys.airborne,
                    flying,
                );
                combat::reaction_class(to.unwrap_or(r))
            }),
        }
    }
    /// The gate of a made object (`None` when it is gone).
    pub fn made_hit_gate(&self, id: u32) -> Option<super::enemy_battle::HitGate> {
        self.world
            .objects
            .get(id as usize)?
            .as_ref()
            .map(|o| gate_of(&o.sys))
    }
    /// The motion's control word (+0x18c).
    pub fn motion_flags(&self) -> u32 {
        self.object.sys.motion.flags.word
    }
    /// The physics mode word (`SysObj::mode_flags`).
    pub fn mode_flags(&self) -> u32 {
        self.object.sys.mode_flags()
    }
    pub fn motion(&self) -> usize {
        self.object.sys.motion.slot
    }
    /// The playing motion ended on its last step (+0x18c bit 1).
    pub fn motion_ended(&self) -> bool {
        self.object.sys.motion_ended()
    }
    /// The host plays motion `slot` on the object, as its player class's
    /// FUN_1403c86a0(+0x158, slot, 0, 0) does (`nm_gun`).
    pub fn play_motion(&mut self, slot: usize) -> bool {
        let clips = ClipView {
            base: &self.clips,
            captured: &self.captured,
        };
        self.object.sys.motion_start(slot, 0., &clips)
    }
    /// The wrapping gun's numbers its script set (`obj_set_cannon_*`).
    pub fn cannon(&self) -> enemy::sysobj::Cannon {
        self.object.sys.cannon
    }
    /// Turn the object to `yaw` (scene frame), as the player class's
    /// action turns its +0x680 (FUN_1403b65f0).
    pub fn set_yaw(&mut self, yaw: f32) {
        self.object.sys.yaw = yaw;
    }
    pub fn elapsed(&self) -> u32 {
        self.object.sys.motion.tick
    }
    /// The playing motion has a clip (a script can name a slot the motion
    /// set leaves empty).
    pub fn has_clip(&self) -> bool {
        let clips = self
            .motion_table()
            .and_then(|h| self.clips.hook(h))
            .unwrap_or(&self.clips);
        enemy::env::Clips::length(clips, self.motion()) > 0
    }
    pub fn serial(&self) -> u64 {
        self.object.sys.motion.serial
    }
    pub fn scale_y(&self) -> f32 {
        self.object.sys.scale[1]
    }
    pub fn blend_weight(&self) -> Option<f32> {
        self.object.sys.motion.blend_weight()
    }
    pub fn blend(&self) -> f32 {
        self.object.sys.motion.blend
    }
    pub fn gone(&self) -> bool {
        self.object.sys.gone
    }
    /// A hook on Sora this object started still runs: the exe keeps it on
    /// Sora (+0xd48, FUN_1403d76d0) and his update runs it after the object
    /// is gone (F_TR160's let-go capture after its `obj_leave`).
    pub fn holds_player_hook(&self) -> bool {
        self.object
            .threads
            .iter()
            .any(|t| t.hooked == Some(PLAYER_OBJECT))
    }

    /// The hook on Sora this script holds (its stand-in's +0xd48), while a
    /// thread of its own still runs it.
    pub fn player_hook(&self) -> Option<u32> {
        let h = self.world.player_proxy.as_deref()?.sys.hook?;
        self.object
            .threads
            .iter()
            .any(|t| t.hooked == Some(PLAYER_OBJECT) && t.handle == h)
            .then_some(h)
    }

    /// This script has set Sora's "cannot be damaged" (flag bit 8).
    pub fn shields_player(&self) -> bool {
        (self.world.player_proxy.as_deref()).is_some_and(|p| p.sys.flags & 1 << 8 != 0)
    }

    /// It is after another player's Sora from now on: whom it kept from harm
    /// is not that one.
    pub fn unshield_player(&mut self) {
        if let Some(p) = self.world.player_proxy.as_deref_mut() {
            p.sys.flags &= !(1 << 8);
        }
    }

    /// Another object hooked Sora: this script's hook on him stops (its
    /// thread is dropped at its next step), and with it what it would have
    /// undone at its end.
    pub fn drop_player_hook(&mut self) {
        if let Some(p) = self.world.player_proxy.as_deref_mut() {
            p.sys.hook = None;
            p.sys.flags &= !(1 << 8);
        }
    }

    /// A gone object's hooks on Sora, alone (its other threads went with it).
    pub fn tick_player_hooks(&mut self, room: &RoomWorld, player: Vec3, rng: &mut ScriptRandom) {
        self.player = player;
        self.world.rng.0 = rng.0;
        self.object
            .threads
            .retain(|t| t.hooked == Some(PLAYER_OBJECT));
        let env = BrainEnv {
            own_collider: self.collider,
            own_pose: self.own_pose.as_ref().map(|p| (self.object.id, p)),
            lent_poses: &self.lent_poses,
            room: Some(room),
            clips: ClipView {
                base: &self.clips,
                captured: &self.captured,
            },
            player,
            player_yaw: self.player_yaw,
            facts: self.facts,
            commands: &self.commands,
            fx: &self.fx,
        };
        self.object.tick_threads(&mut self.world, &env);
        self.drain_events();
        self.take_player_queue();
        rng.0 = self.world.rng.0;
        self.record_faults();
    }

    /// The script's class hide (1:133 / 1:134).
    pub fn hidden(&self) -> bool {
        self.object.sys.hidden
    }
    /// The running act's place in the act table.
    pub fn act_index(&self) -> Option<usize> {
        self.object.acts.current
    }

    pub fn description(&self) -> String {
        self.object
            .acts
            .current
            .map(|i| String::from_utf8_lossy(&self.object.acts.table[i].name).to_string())
            .unwrap_or_default()
    }

    pub fn hit(
        &mut self,
        direction: Vec3,
        high: bool,
        attack: &combat::AttackParams,
        attacker: &combat::AttackerStats,
        difficulty: combat::Difficulty,
        record: super::enemy_battle::HitRecordInfo,
    ) -> Option<i32> {
        let env = BrainEnv {
            own_collider: self.collider,
            own_pose: self.own_pose.as_ref().map(|p| (self.object.id, p)),
            lent_poses: &self.lent_poses,
            room: None,
            clips: ClipView {
                base: &self.clips,
                captured: &self.captured,
            },
            player: self.player,
            player_yaw: self.player_yaw,
            facts: self.facts,
            commands: &self.commands,
            fx: &self.fx,
        };
        let damage = self.object.take_hit(
            &mut self.world,
            &env,
            &enemy::damage::Hit {
                direction,
                high,
                attack,
                attacker,
                difficulty,
                param_id: u32::from(record.param_id),
                revenge: record.revenge,
                tr_reaction: record.tr_reaction,
                pool: record.pool,
                by_leader: record.by_leader,
                by_party: record.by_party,
            },
        );
        self.drain_events();
        self.take_player_queue();
        self.record_faults();
        damage
    }

    /// The room's effect key of the boss's death effect (DAT_142ae7d38,
    /// FUN_1403f8c60) once its start reached the tracked path.
    pub fn dead_boss_effect_key(&self) -> Option<u64> {
        let handle = self.world.dead_boss_effect?;
        self.fx.handles.get(&handle).map(|&(key, _)| key)
    }

    /// [Test aid] What the script made and still has, for the log: list id,
    /// entry, place, motion, act, HP, HIT spheres, whether it is hidden,
    /// left or gone, and what its act waits on.
    pub fn made_seen(&self) -> Vec<serde_json::Value> {
        (self.world.objects.iter().flatten())
            .filter(|o| !o.lent)
            .map(|o| {
                let act = o.acts.current.map(|i| &o.acts.table[i].name);
                serde_json::json!([
                    o.id,
                    enemy::sysobj::model_entry(o.sys.model),
                    o.sys.position,
                    o.sys.motion.slot,
                    act.map(|n| String::from_utf8_lossy(n).to_string()),
                    o.sys.hp,
                    o.sys.hit_shapes.len(),
                    [o.sys.hidden, o.sys.left, o.sys.gone],
                    Self::waits_of(o),
                ])
            })
            .collect()
    }

    /// [Test aid] What an act waits on, for the log: the act, its queue, the
    /// air, flinch and no-control gates, the words behind them, and a fault.
    pub fn act_waits(&self) -> serde_json::Value {
        let mut waits = Self::waits_of(&self.object);
        waits["fault"] = serde_json::json!(self.fault);
        waits
    }

    fn waits_of(o: &enemy::world::Object) -> serde_json::Value {
        let s = &o.sys;
        let act = o.acts.current.map(|i| &o.acts.table[i].name);
        serde_json::json!({
            "act": act.map(|n| String::from_utf8_lossy(n).to_string()),
            "queued": o.acts.queued(), "priority": o.acts.priority,
            "act_flags": o.acts.flags, "main_ended": o.script.main_ended,
            "air": s.air_blocked(), "stunned": s.hit_stunned(),
            "no_control": s.no_control(), "mode": s.mode_flags(),
            "ranges": s.motion.flags.word, "flags": s.flags,
            "slot": s.motion.slot, "tick": s.motion.tick,
            "pc": o.script.act_thread.as_ref().map(|t| t.pc),
        })
    }

    /// The objects the script made that have HIT spheres, placed in the
    /// scene by their position and heading.
    pub fn made_targets(&self) -> Vec<MadeTarget> {
        self.world
            .objects
            .iter()
            .flatten()
            .filter(|o| !o.sys.gone && !o.sys.left && !o.sys.hit_shapes.is_empty())
            .filter(|o| o.sys.flags & 1 << 3 == 0)
            .map(|o| {
                let at = bevy::math::Vec3::from_array(o.sys.position);
                let turn = bevy::math::Quat::from_rotation_y(o.sys.yaw);
                MadeTarget {
                    id: o.id,
                    position: at,
                    yaw: o.sys.yaw,
                    spheres: o
                        .sys
                        .hit_shapes
                        .iter()
                        .map(|&(offset, r)| (at + turn * bevy::math::Vec3::from_array(offset), r))
                        .collect(),
                }
            })
            .collect()
    }

    /// A retired attack id leaves the made objects' records too.
    pub fn clear_made_seen(&mut self, id: u8) {
        for o in self.world.objects.iter_mut().flatten() {
            o.sys.record.clear_seen(id);
        }
    }

    /// A made object's hit record (its attack mask).
    pub fn made_record_mut(&mut self, id: u32) -> Option<&mut combat::HitRecord> {
        self.world
            .objects
            .get_mut(id as usize)?
            .as_mut()
            .map(|o| &mut o.sys.record)
    }

    /// A hit on an object the script made (FUN_140410d60 on it): its
    /// OBJ_DAMAGE runs (B_EX360 marks its unit argument 1, which Shadow
    /// Flare's thread reads as the orb struck back).
    pub fn hit_made(&mut self, id: u32, hit: &enemy::damage::Hit<'_>) -> Option<i32> {
        let env = BrainEnv {
            own_collider: self.collider,
            own_pose: self.own_pose.as_ref().map(|p| (self.object.id, p)),
            lent_poses: &self.lent_poses,
            room: None,
            clips: ClipView {
                base: &self.clips,
                captured: &self.captured,
            },
            player: self.player,
            player_yaw: self.player_yaw,
            facts: self.facts,
            commands: &self.commands,
            fx: &self.fx,
        };
        let slot = self.world.objects.get_mut(id as usize)?;
        let mut object = slot.take()?;
        let damage = object.take_hit(&mut self.world, &env, hit);
        if let Some(slot) = self.world.objects.get_mut(id as usize) {
            *slot = Some(object);
        }
        self.drain_events();
        self.record_faults();
        damage
    }

    /// A guard turned its motion's attack `row` back ([`Object::reflect`]).
    /// [I] A party member's guard has no owner in this world.
    pub fn reflect(&mut self, row: &data::battle_tables::Attack, guard: u16, by_sora: bool) {
        let env = BrainEnv {
            own_collider: self.collider,
            own_pose: self.own_pose.as_ref().map(|p| (self.object.id, p)),
            lent_poses: &self.lent_poses,
            room: None,
            clips: ClipView {
                base: &self.clips,
                captured: &self.captured,
            },
            player: self.player,
            player_yaw: self.player_yaw,
            facts: self.facts,
            commands: &self.commands,
            fx: &self.fx,
        };
        let turned = enemy::damage::Turned {
            param_id: i32::from(row.id),
            passes: row.refact_self == 2,
            motion: usize::from(row.reflect_motion),
            hit_back: f32::from(row.reflect_hit_back),
            act: row.reflect_act.get(),
            guard_param_id: i32::from(guard),
            guard_owner: by_sora.then_some(PLAYER_OBJECT),
        };
        self.object.reflect(&mut self.world, &env, &turned);
        self.drain_events();
        self.take_player_queue();
        self.record_faults();
    }

    /// FUN_1403de610's summon: +0x6c8 |= 0x400000 (`sysobj_is_summon`),
    /// not of the enemy class, on Sora's team [I: the team follows the
    /// object type in the constructor FUN_1401b06e0, not traced].
    pub fn make_summon(&mut self, entry: u32, friend: Option<enemy::friend::Friend>) {
        use enemy::sysobj::class_flag;
        let s = &mut self.object.sys;
        // The objentry id `obj_search_by_entry` matches (+0x6c4's entry);
        // Chicken Little's fireworks find him by it.
        s.entry_id = entry;
        s.class_flags = s.class_flags & !class_flag::ENEMY | class_flag::SUMMON;
        s.team = SORA_TEAM as i32;
        self.object.friend = friend.map(Box::new);
    }

    /// FUN_1401b56e0 mode 1: Sora began attack `attack` at `target` (the
    /// enemy's stand-in, or nothing).
    pub fn note_player_attack(&mut self, attack: u32, target: Option<u32>) {
        enemy::friend::note_player_attack(
            &mut self.world,
            Some(&mut self.object),
            attack,
            target.unwrap_or(0),
        );
    }

    /// FUN_1401b5d60: Sora's attack now (his +0x180), once a frame.
    pub fn age_player_notify(&mut self, current: Option<u32>) {
        enemy::friend::age_player_notify(&mut self.world, current);
    }

    /// FUN_1401b56e0 mode 0: Sora was hit by `attacker`; it joins his
    /// attacker list (once, at most 8, the oldest dropped).
    pub fn note_player_attacker(&mut self, attacker: u32) {
        let list = &mut self.world.player_attackers;
        list.retain(|&o| o != attacker);
        if list.len() == 8 {
            list.remove(0);
        }
        list.push(attacker);
    }

    /// The host builds the objects `sysobj_appear` asks for.
    pub fn set_spawner(&mut self, spawner: Box<dyn enemy::world::Spawner>) {
        self.world.spawner = Some(spawner);
    }

    /// An attack of the script struck `target` (the enemy's stand-in): its
    /// hit callback runs (FUN_1403d1730).
    pub fn mark_attack_hit_on(&mut self, slot: usize, target: u32) {
        let env = BrainEnv {
            own_collider: self.collider,
            own_pose: self.own_pose.as_ref().map(|p| (self.object.id, p)),
            lent_poses: &self.lent_poses,
            room: None,
            clips: ClipView {
                base: &self.clips,
                captured: &self.captured,
            },
            player: self.player,
            player_yaw: self.player_yaw,
            facts: self.facts,
            commands: &self.commands,
            fx: &self.fx,
        };
        self.object
            .attack_struck(&mut self.world, &env, slot, target);
        self.record_faults();
    }

    /// FUN_1403b5fa0 (from FUN_1403a8b10, Sora's decided command): trigger
    /// 11 of the object's script with Sora, the command and the target
    /// record (Sora's reaction slot +0x10, FUN_1403a8b10): a four-word record
    /// whose first word is the object it names and whose third is the
    /// attack (`attack`: its serial) for an attack-borne offer.
    pub fn command(&mut self, command: u16, group: u8, attack: Option<u32>) {
        let record = self.world.static_cell(0xffff, 11, 0);
        let handle = enemy::world::object_handle(self.object.id);
        let slot = attack.and_then(|serial| {
            let live = |a: &Option<enemy::attack::Attack>| {
                a.as_ref().is_some_and(|a| a.serial as u32 == serial)
            };
            self.world.attacks.iter().position(live)
        });
        let third = slot.map_or(handle, |k| enemy::world::ATTACK_HANDLES + 0x100 * k as u32);
        for (k, word) in [handle, u32::from(group), third, u32::MAX]
            .into_iter()
            .enumerate()
        {
            self.world.static_write(record + k as u32 * 4, word);
        }
        let env = BrainEnv {
            own_collider: self.collider,
            own_pose: self.own_pose.as_ref().map(|p| (self.object.id, p)),
            lent_poses: &self.lent_poses,
            room: None,
            clips: ClipView {
                base: &self.clips,
                captured: &self.captured,
            },
            player: self.player,
            player_yaw: self.player_yaw,
            facts: self.facts,
            commands: &self.commands,
            fx: &self.fx,
        };
        let was_held = self.holds_sora();
        self.object.fire(
            &mut self.world,
            &env,
            11,
            &[
                enemy::script::Slot::address(enemy::world::PLAYER_HANDLE),
                enemy::script::Slot::int(i32::from(command)),
                enemy::script::Slot::address(record),
            ],
        );
        self.sora_just_taken = !was_held && self.holds_sora();
        self.drain_events();
        self.take_player_queue();
        self.record_faults();
    }

    /// Sora is attached to an object by this script (`obj_attach` on him).
    fn holds_sora(&self) -> bool {
        let sora = self.world.player_proxy.as_deref();
        sora.is_some_and(|p| p.sys.attached.is_some())
    }

    /// FUN_1401cf370 (Genie's first update): his form command from the
    /// form number (FUN_1403de220).
    pub fn set_genie_form(&mut self, command: u16) {
        if let Some(f) = self.object.friend.as_deref_mut() {
            f.genie_form = command;
        }
    }

    /// The owner object of an attack the script placed.
    pub fn attack_owner(&self, slot: usize) -> Option<u32> {
        self.world.attacks.get(slot)?.as_ref()?.owner
    }

    /// The room's enemy as a stand-in in this script's world (an enemy-class
    /// object at [`ENEMY`], team 2), kept at its place; `None` leaves it at
    /// 0 HP (the slot stays the stand-in's).
    pub fn set_enemy(&mut self, at: Option<Vec3>) {
        use enemy::sysobj::class_flag;
        let slots = &mut self.world.objects;
        if slots.len() <= ENEMY as usize {
            slots.resize_with(ENEMY as usize + 1, || None);
        }
        let o = slots[ENEMY as usize].get_or_insert_with(|| {
            let mut o = Object::bare(ENEMY);
            o.sys.class_flags |= class_flag::ENEMY;
            o.sys.team = 2;
            o.sys.model = u32::MAX;
            Box::new(o)
        });
        o.sys.hp = at.is_some() as i32;
        if let Some(p) = at {
            o.sys.position = p;
        }
    }

    /// Start the named act (FUN_1403cac50 / FUN_1403cae60): the running act
    /// and the queue end first.
    pub fn start_act(&mut self, name: &[u8]) {
        let env = BrainEnv {
            own_collider: self.collider,
            own_pose: self.own_pose.as_ref().map(|p| (self.object.id, p)),
            lent_poses: &self.lent_poses,
            room: None,
            clips: ClipView {
                base: &self.clips,
                captured: &self.captured,
            },
            player: self.player,
            player_yaw: self.player_yaw,
            facts: self.facts,
            commands: &self.commands,
            fx: &self.fx,
        };
        let actions = self.object.acts.start(name);
        self.object
            .apply_actions(Some((&mut self.world, &env)), actions);
        self.record_faults();
    }

    /// The names in the object's act table, in table order (the tours'
    /// act sweep).
    pub fn act_names(&self) -> Vec<Vec<u8>> {
        self.object
            .acts
            .table
            .iter()
            .map(|e| e.name.clone())
            .collect()
    }

    /// [Rewrite debug] Infinite health (`Brain::hold_hp`): pool 0's floor at
    /// least 1 (a hit's HP change stops there, FUN_140431140, so it never
    /// dies of one) and its HP back at the maximum. A dead object is left.
    pub fn hold_hp(&mut self) {
        if !self.object.targetable() {
            return;
        }
        let sys = &mut self.object.sys;
        sys.min_hp = sys.min_hp.max(1);
        sys.set_pool_hp(0, sys.stats.max_hp);
    }

    /// Development aid: set pool 0's HP (the tours use it to reach the end
    /// of a long fight).
    pub fn set_hp(&mut self, hp: i32) {
        self.object.sys.set_pool_hp(0, hp);
    }

    /// Development command: force the death path. Pool 0 drops to 0 and the
    /// object dies as a killing hit would make it (BTLOBJ vt+0xb0,
    /// `Object::die`): the `dead` act, the dead mark, and the death's event
    /// signal (4 with the entry id for a boss, which its mission turns into
    /// the clear; 0x4b with the serial for an ordinary enemy).
    pub fn defeat(&mut self) {
        if !self.object.targetable() {
            return;
        }
        self.object.sys.set_pool_hp(0, 0);
        self.object.sys.hp = 0;
        let env = BrainEnv {
            own_collider: self.collider,
            own_pose: self.own_pose.as_ref().map(|p| (self.object.id, p)),
            lent_poses: &self.lent_poses,
            room: None,
            clips: ClipView {
                base: &self.clips,
                captured: &self.captured,
            },
            player: self.player,
            player_yaw: self.player_yaw,
            facts: self.facts,
            commands: &self.commands,
            fx: &self.fx,
        };
        self.object.die(&mut self.world, Some(&env));
        self.drain_events();
        self.take_player_queue();
        self.record_faults();
    }

    /// Development command: a fresh object at the spawn point.
    pub fn respawn(&mut self) {
        let (stats, sstm, yaw) = (
            self.object.sys.stats,
            self.object.sys.sstm,
            self.object.sys.yaw,
        );
        let spawn = self.spawn;
        let mut rng = ScriptRandom(self.world.rng.0);
        if let Err(e) = self.build(spawn, yaw, stats, sstm, &mut rng) {
            self.fault = Some(e);
        }
    }
}

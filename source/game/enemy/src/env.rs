//! What the host game supplies to the enemy engine: motion clip data, the
//! collision world and the other actors. All of it is read from the installed
//! game by the host; this crate holds no game data.

use crate::sysobj::Vec3;

/// Motion data of one model, in ticks. The host selects an explicit
/// evaluation profile; absence of a range or flag is `None`, never a guess.
pub trait Clips {
    /// Clip length in ticks (0 = the motion slot does not exist).
    fn length(&self, slot: usize) -> u32;
    fn loop_start(&self, slot: usize) -> u32;
    /// Root displacement over the step after `tick`, in model space.
    fn root_delta(&self, slot: usize, tick: u32) -> Vec3;
    /// The root's place at `tick`, in model space (a carried object's own
    /// motion moves it off its holder by this).
    fn root_place(&self, _slot: usize, _tick: u32) -> Vec3 {
        [0.; 3]
    }
    /// The root's heading at `tick`, in model space.
    fn root_yaw(&self, _slot: usize, _tick: u32) -> f32 {
        0.
    }
    /// The root's turn over the step after `tick`.
    fn root_turn(&self, _slot: usize, _tick: u32) -> f32 {
        0.
    }
    /// Motion clock producer: the native 0 -> 2 first step, then +1.
    fn advance(&self, _slot: usize, tick: u32) -> u32 {
        tick.saturating_add(1)
    }
    /// The clip's trigger tables (`None` = the slot has none).
    fn events(&self, slot: usize) -> Option<&crate::motion::MotionEvents>;
    /// The clip finished on the step that produced `tick` (the end pulse).
    fn ended(&self, slot: usize, tick: u32) -> bool {
        tick >= self.length(slot)
    }
    fn in_loop(&self, slot: usize, tick: u32) -> bool {
        tick >= self.loop_start(slot)
    }
}

/// A body's map collision record (`CB`, obj+0x6d0) as the object's model
/// gives it: the first BAR-type-23 entry of kind 0 or 4 (FUN_1403c9bc0(.., 0x11)
/// in FUN_1403b3200): radius (+0x10), height (+0x12), the sphere's centre
/// above the feet (+0x0e), mode 1 for a kind-4 entry, and the class the
/// object's constructor set (CB+0x70 bits 3-6).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MapBody {
    pub radius: f32,
    pub height: f32,
    pub offset: f32,
    pub mode: u32,
    pub class: u32,
}

/// One body-versus-map move (FUN_14016fec0, then FUN_140170c10).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MapMove {
    /// Feet position after the move.
    pub position: Vec3,
    /// CB+0x74 bit 0 (obj+0x744): no floor under the body.
    pub no_floor: bool,
    /// The floor plane's normal (obj+0x758) in the engine's frame, for the
    /// next tick's ground projection; (0, -1, 0) without a floor.
    pub normal: Vec3,
    /// The object mesh the floor came from (CB+0x78 / obj+0x748 names its
    /// collision world), None for the map's own floor or none.
    pub floor_mesh: Option<Riding>,
}

/// What a body stands on after a grounded move (obj+0x9d8, FUN_140409e70):
/// another object's collision mesh, by the host's key for that object and
/// the mesh's index in its list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Riding {
    pub owner: u64,
    pub mesh: usize,
}

/// FUN_14040a0a0's answer for a rider standing at a point: the mesh's last
/// placement moves the point by `carry` and turns headings by `turn`
/// (radians, the object's own yaw sense). `lets_off` is the ridden object's
/// side of FUN_1403bab20: its range 0x26 (`+0x18c` bit 28) or its type-13
/// class bit (`+0x6c8` bit 15, FUN_14041a210) lets a rider step off the
/// mesh's edges.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Ride {
    pub carry: Vec3,
    pub turn: f32,
    pub lets_off: bool,
}

/// What FUN_1403b9090 adds to a body's solve while it rides: the carry
/// joins the move after a grounded move is turned into the floor plane,
/// and CB+0x84 (obj+0x754) widens the floor contact test by `snap`
/// ([`RIDE_SNAP`] while obj+0x9d8 is set, else 0).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Carry {
    pub displacement: Vec3,
    pub snap: f32,
}

/// CB+0x84 while riding (DAT_14074b064).
pub const RIDE_SNAP: f32 = 30.;

/// The world around the actor.
pub trait Env {
    /// Highest walkable floor at (x, z) below `top`.
    fn floor(&self, x: f32, z: f32, top: f32) -> Option<f32>;
    /// The final position after a requested displacement (walls and floor).
    fn movement(&self, from: Vec3, wished: Vec3) -> Vec3 {
        let mut to = [0, 1, 2].map(|k| from[k] + wished[k]);
        if let Some(y) = self.floor(to[0], to[2], from[1].max(to[1]) + 200.) {
            to[1] = to[1].max(y);
        }
        to
    }
    /// FUN_1403b9090's solve for a body (FUN_14016fec0): a grounded move is
    /// first turned into the floor plane whose normal (engine frame) the
    /// last move left; `carry` is added after that, unturned. `None` when
    /// the host has no map solver; the object then moves by
    /// [`Env::movement`].
    fn collide(
        &self,
        _body: &MapBody,
        _from: Vec3,
        _displacement: Vec3,
        _airborne: bool,
        _normal: Vec3,
        _carry: Carry,
    ) -> Option<MapMove> {
        None
    }
    /// FUN_14040a0a0 for a body that stands on `riding` at `at`: None when
    /// the host has no such mesh (or no last placement for it).
    fn ride(&self, _riding: Riding, _at: Vec3) -> Option<Ride> {
        None
    }
    /// The engine's ground probe (0 level, 1 higher, 2 lower, 3 no ground).
    fn check_step(
        &self,
        _position: Vec3,
        _direction: Vec3,
        _probe: f32,
        _up: f32,
        _down: f32,
    ) -> Option<u8> {
        None
    }
    /// The motion clips of an object's model.
    fn clips(&self, model: u32) -> &dyn Clips;
    /// Sora.
    fn player_position(&self) -> Vec3;
    /// Sora's drive form (`player_get_form`), 0 for none.
    fn player_form(&self) -> i32 {
        0
    }
    /// The current area number (`area_area`).
    fn area_number(&self) -> i32 {
        0
    }
    /// The first point where the map crosses the segment (`bghit_check_line`).
    fn line_hit(&self, _from: Vec3, _to: Vec3) -> Option<Vec3> {
        None
    }
    /// FUN_14040c2b0 -> FUN_140171350: the map's segment ray with the
    /// polygon filter cleared, against the polygons of collision `class`
    /// (the caller's mask: 1 for the ground search, 2 for the air search).
    fn line_hit_class(&self, from: Vec3, to: Vec3, class: u32) -> Option<Vec3> {
        self.line_hit_polygon(from, to, class).map(|(p, _)| p)
    }
    /// [`Env::line_hit_class`] with the polygon hit (FUN_14040c2b0's record
    /// +0x14); -1 when the host cannot name it.
    fn line_hit_polygon(&self, from: Vec3, to: Vec3, _class: u32) -> Option<(Vec3, i32)> {
        self.line_hit(from, to).map(|p| (p, -1))
    }
    /// FUN_14040c2b0's whole record: [`Env::line_hit_polygon`] and the
    /// collider (+0x18): with mask bit 16 the attack ray (FUN_140171090)
    /// also tries the objects' meshes and names the one it hit; 0 is the
    /// map (and every hit of the plain segment ray, FUN_140171350).
    fn line_hit_collider(&self, from: Vec3, to: Vec3, mask: u32) -> Option<(Vec3, i32, u32)> {
        self.line_hit_polygon(from, to, mask)
            .map(|(p, polygon)| (p, polygon, 0))
    }
    /// FUN_14040c3c0 for a record naming a collider: the normal of its
    /// polygon through the mesh's matrix (FUN_140173500). `None`: straight
    /// up.
    fn collider_normal(&self, _collider: u32, _polygon: i32) -> Option<Vec3> {
        None
    }
    /// FUN_14040c380 for a record naming a collider: its polygon's surface
    /// nibble (FUN_140173300).
    fn collider_surface(&self, _collider: u32, _polygon: i32) -> Option<u32> {
        None
    }
    /// Whether the map blocks the line between two points.
    fn line_blocked(&self, from: Vec3, to: Vec3) -> bool {
        self.line_hit(from, to).is_some()
    }
    /// The object mesh Sora stands on (obj+0x9d8, `obj_is_ride` on him).
    fn player_riding(&self) -> Option<Riding> {
        None
    }
    /// Whether Sora is off the ground (`obj_is_air` on him).
    fn player_air(&self) -> bool {
        false
    }
    /// Sora's heading about Y (the direction scripts read from the player object).
    fn player_yaw(&self) -> f32 {
        0.
    }
    /// Position of a target actor (centre of its TARGET shape).
    fn target_position(&self, id: u32) -> Option<Vec3>;
    /// Record `id` of the PTYA set of a player-class object (FUN_1403d74e0).
    fn party_attack(&self, _object: u32, _id: u8) -> Option<player::ptya::Record> {
        None
    }
    /// FUN_1403d7520's return: Sora's TARGET radius plus the target's.
    fn target_reach(&self, id: u32) -> Option<f32> {
        self.target_radius(id)
    }
    /// Sora's target record (+0xdc8 + 4) as FUN_1403d78d0 takes it: +0xdc8
    /// is the target holder DAT_142a11208 (built by FUN_1403dcb30, set by
    /// FUN_1403a7a40), whose automatic and manual states FUN_1403dcd70 /
    /// FUN_1403dd650 keep the lock-on's actor or the one targeted without
    /// one.
    fn attack_target(&self) -> Option<u32> {
        self.lockon_target()
    }
    /// The actor Sora has locked on to (`trap_obj_lockon_target`'s record).
    fn lockon_target(&self) -> Option<u32> {
        None
    }
    /// Where bone `bone` of an object is (`None`: the object's own origin),
    /// for the objects carried by it (`obj_attach`).
    fn attach_point(&self, _holder: u32, _bone: i32) -> Option<Vec3> {
        None
    }
    /// The normal of a map polygon (`bg_get_normal`; -1: the polygon of the
    /// last hit). `None`: straight up.
    fn map_normal(&self, _polygon: i32) -> Option<Vec3> {
        None
    }
    /// A map polygon's surface nibble (`attr & 0xf`, FUN_140170910); `None`
    /// when the host has no such polygon.
    fn map_surface(&self, _polygon: i32) -> Option<u32> {
        None
    }
    /// Whether an object may take a command now (FUN_1403ba070: its command
    /// lockout and motion windows).
    fn can_decide_command(&self, _object: u32, _command: u16) -> bool {
        false
    }
    /// The command's flags (+0xc), as FUN_1403ba070 tests them.
    fn command_flags(&self, _command: u16) -> u32 {
        0
    }
    /// The command's +0x1f: whose windows decide it (FUN_1403b6950).
    fn command_decider(&self, _command: u16) -> u8 {
        0
    }
    /// The command's +0x22: the motion window value that also takes it.
    fn command_chain(&self, _command: u16) -> u16 {
        0
    }
    /// Sora's push shapes (his model's object-collision kind 4, FUN_1403b4f10
    /// with FUN_1403c9c00), each centre relative to his origin in the
    /// script's +Y-down frame.
    fn player_push_shapes(&self) -> Vec<crate::traps::flare::Shape> {
        Vec::new()
    }
    /// The movement Sora's controller asks for this frame (`player_get_movement`).
    fn player_move_input(&self) -> Vec3 {
        [0.; 3]
    }
    /// A PRTY movement record (FUN_1403e9590 index), as FUN_14040a480
    /// would copy it to +0x128.
    fn movement_spec(&self, _index: i32) -> Option<player::actor_physics::ObjParams> {
        None
    }
    /// The pad buttons held and pressed this frame, one bit per button
    /// (`pad_is_button`, `pad_is_trigger`).
    fn pad_held(&self) -> u64 {
        0
    }
    fn pad_pressed(&self) -> u64 {
        0
    }
    /// The map's fog (near, far, min, max) a kind 1 light starts with.
    fn default_fog(&self) -> [f32; 4] {
        [0.; 4]
    }
    /// A number the host owns that scripts read: mission timer and score,
    /// enemies left in the area's units, the area cost, prizes. 0 when the
    /// host has none.
    fn service_value(&self, _name: &'static str, _argument: i32) -> i32 {
        0
    }
    /// The camera's answer to a point (its projection or inverse transform).
    fn camera_vector(&self, _v: [f32; 4]) -> Option<[f32; 4]> {
        None
    }
    /// A point in the view (FUN_14019ce40's matrix: x right, y down, z
    /// forward) and the projection's scale (FUN_14019d010, +0x40) in w.
    fn camera_view(&self, _p: Vec3) -> Option<[f32; 4]> {
        None
    }
    /// The direction an effect handle faces.
    fn effect_direction(&self, _handle: u32) -> Option<Vec3> {
        None
    }
    /// The radius of the object's TARGET shape (`obj_target_radius`).
    fn target_radius(&self, _object: u32) -> Option<f32> {
        None
    }
    /// The object's HIT shapes (object collision kind 2): part id and
    /// centre, for `obj_near_parts`.
    fn hit_parts(&self, _object: u32) -> Option<Vec<(u8, Vec3)>> {
        None
    }
    /// The TARGET shapes of an object for the target searcher: (shape id,
    /// centre). `None`: one shape, id 0, at the object's own position.
    fn target_shapes(&self, _object: u32) -> Option<Vec<(u32, Vec3)>> {
        None
    }
    /// The walk path of a spawn point (`unit`), or of any unit of the area
    /// for `None`, by id or group (FUN_1403ff460 / FUN_1403ff4a0 and the
    /// area-wide FUN_1403a5160 / FUN_1403a51c0). An id below zero is the
    /// first path of the unit.
    fn walk_path(
        &self,
        _unit: Option<u32>,
        _key: crate::route::PathKey,
    ) -> Option<crate::route::WalkPath> {
        None
    }
    /// The spawn point with this id (FUN_1403fe2d0).
    fn walk_unit(&self, _id: u32) -> Option<u32> {
        None
    }
    /// Bit 3 of a unit's word this frame (FUN_1403ff000): Sora stands in
    /// one of its point's zones, the point on. `None`: the host keeps no
    /// units.
    fn unit_zone_hit(&self, _unit: u32) -> Option<bool> {
        None
    }
    /// How far across a zone (along its first axis, 0 to 1) a position is
    /// (FUN_140421100).
    fn zone_progress(&self, _zone: u32, _position: Vec3) -> f32 {
        0.0
    }
    /// Sora is inside the object's reaction sphere (FUN_140417910).
    fn player_in_reaction(&self, _object: u32) -> bool {
        false
    }
    /// The object's head (its HEAD shape's place, else its target place;
    /// FUN_1403b58c0). `None`: its own position.
    fn head_position(&self, _object: u32) -> Option<Vec3> {
        None
    }
    /// The object's LOOK shape: where it looks from and how far round it may
    /// look, in radians (FUN_1403e4bc0). `None`: no shape.
    fn look_cone(&self, _object: u32) -> Option<(Vec3, f32)> {
        None
    }
    /// The event path points (DAT_142b59840's list): the two ints each point
    /// holds.
    fn event_path(&self) -> Vec<(i32, i32)> {
        Vec::new()
    }
    /// The object's model word `model` has hook motions `hook`
    /// (FUN_1403c7c10 finds the table in the object's own set).
    fn motion_hook(&self, _model: u32, _hook: i32) -> bool {
        false
    }
    /// The camera's eye and what it looks at (`camera_eye`, `camera_at`).
    fn camera_eye(&self) -> Option<Vec3> {
        None
    }
    fn camera_at(&self) -> Option<Vec3> {
        None
    }
    /// A point through the inverse of the camera's matrix
    /// (`camera_apply_pos`).
    fn camera_apply_pos(&self, _v: [f32; 4]) -> Option<[f32; 4]> {
        None
    }
    /// The matrix of an object's bone, sixteen floats in the order
    /// `out[k] = m[k]*x + m[4+k]*y + m[8+k]*z + m[12+k]*w`
    /// (FUN_1403b50f0). `None`: no skeleton, the identity.
    fn bone_matrix(&self, _object: u32, _bone: u32) -> Option<[f32; 16]> {
        None
    }
    /// The friend's action record whose id is `id` (FUN_1401cc770: the
    /// personality's 0x80-byte records at header +0xa4, matched on their
    /// first word), as 32 words; `None` when it has none.
    fn action_param(&self, _object: u32, _id: i32) -> Option<[u32; 32]> {
        None
    }
    /// The light cycles' speed parameter (DAT_142af7bc8 + 4).
    fn lightcycle_speed(&self) -> f32 {
        0.0
    }
    /// PRTY record 54's +0x28: the share of last tick's forward speed an
    /// enemy rider keeps (FUN_1404215d0, obj+0x6c8 bit 7).
    fn lightcycle_keep(&self) -> f32 {
        0.0
    }
    /// The battle target table's choice for an actor (`None`: no entry).
    fn pick_target(&self, _kind: i32, _from: Vec3) -> Option<u32> {
        None
    }
    /// SSTM +0x4c (DAT_142ae5760): the lock-on range target search kind 4
    /// measures in (FUN_1403bea30). `None`: the host has no SSTM.
    fn lock_range(&self) -> Option<f32> {
        None
    }
    /// The object's automatic-target parameters (its obj+0x150 record,
    /// +0x5c..+0x70) for target search kind 6 (FUN_1403be4b0). `None`: the
    /// host gives none for the object.
    fn target_params(&self, _object: u32) -> Option<player::targeting::Params> {
        None
    }
    fn is_culled(&self, _position: Vec3) -> bool {
        false
    }
    /// `DAT_142a11400` bit 2: enemies may not leave.
    fn no_leave(&self) -> bool {
        false
    }
    /// Sora cannot be damaged now (his vt+0xb8, FUN_1403d65a0): an
    /// invulnerable motion range or timer.
    fn player_invulnerable(&self) -> bool {
        false
    }
    /// `DAT_142a11400` bit 7: every enemy leaves.
    fn force_leave(&self) -> bool {
        false
    }
    fn event_running(&self) -> bool {
        false
    }
    fn tutorial_open(&self) -> bool {
        false
    }
    /// A message window's state (its +0xa0: 3 when its last page has been
    /// read), by the handle `message_open` gave; `None` when the host keeps
    /// no such window.
    fn message_state(&self, _handle: u32) -> Option<u8> {
        None
    }
    fn area_world(&self) -> i32 {
        0
    }
    /// The battle flag (`DAT_142a11404` != 0, FUN_1403abb20).
    fn battle(&self) -> bool {
        false
    }
    /// Peter Pan is out with Tinker Bell (FUN_1403de320: summon state set,
    /// summon 0x132, `DAT_1409acdd7`).
    fn summon_with_tink(&self) -> bool {
        false
    }
    /// The running event's time left (FUN_1403ac190, an event in mode 8).
    fn event_rest_time(&self) -> f32 {
        0.
    }
    /// The command of the running limit (FUN_1403d89f0), 0 for none.
    fn limit_command(&self) -> u16 {
        0
    }
    /// Sora's velocity (+0xa38).
    fn player_velocity(&self) -> Vec3 {
        [0.; 3]
    }
    /// The player object's character id (`obj_part` on him: his entry's
    /// +0x4c, FUN_1403b5b20): 1 for Sora in every form and outfit, 14 for
    /// Roxas.
    fn player_part(&self) -> u16 {
        1
    }
    /// Sora's sheet HP and maximum HP.
    fn player_hp(&self) -> Option<(i32, i32)> {
        None
    }
    /// Sora's zone tag (+0xcf4, `touch_zone`) from the area's zone task, when
    /// the host runs one.
    fn player_zone_tag(&self) -> Option<u32> {
        None
    }
    /// Sora's motion as his own clip has it this tick, when the host plays
    /// him: the range 0x10..=0x13 bits (ctl+0x154), range 0x15 as bit 4
    /// (+0x18c bit 18), and the value of a range
    /// 0x1a (+0x18c bit 21 with +0x638).
    fn player_motion_ranges(&self) -> Option<(u8, Option<u16>)> {
        None
    }
    /// Whether Sora's motion holds range 13 on this tick's frame (+0x18c
    /// bit 15), when the host plays him.
    fn player_motion_holds(&self) -> Option<bool> {
        None
    }
    /// Sora's motion id (+0x180; a captured motion's is the captor's slot)
    /// and whether it has played out, when the host plays him.
    fn player_motion(&self) -> Option<(u32, bool)> {
        None
    }
    /// The frame triggers (kinds 9..0xc as bits 0..3) Sora's motion passed
    /// this tick, when the host plays him.
    fn player_motion_pulses(&self) -> Option<u8> {
        None
    }
    /// The first party member (FUN_1403c3270(0)) when the host plays one
    /// outside the script's world: where it stands, its heading and its
    /// character id (objentry +0x4c; Riku is 13).
    fn partner(&self) -> Option<(crate::sysobj::Vec3, f32, u16)> {
        None
    }
    /// Party list entry `n` (FUN_1403c3270(n)), as [`Self::partner`] is
    /// entry 0.
    fn party_member(&self, n: u32) -> Option<(crate::sysobj::Vec3, f32, u16)> {
        if n == 0 { self.partner() } else { None }
    }
    /// How many ticks the camera `name` of object entry `entry` runs (its
    /// archive's BAR type 22 entry, to its EndFrame), when the host has it.
    fn object_camera_ticks(&self, _entry: u32, _name: [u8; 4]) -> Option<f32> {
        None
    }
    /// Sora's sheet MP and maximum MP (+0x180 / +0x184).
    fn player_mp(&self) -> Option<(i32, i32)> {
        None
    }
    /// Sora's sheet +0x1b4: the form or summon time left.
    fn drive_time(&self) -> f32 {
        0.
    }
    /// A game progress flag (FUN_14039a980).
    fn progress_flag(&self, _flag: u32) -> bool {
        false
    }
    /// Where `local` (a point in bone `bone` of the model of `object`, which
    /// stands at `position` facing `yaw`) is in the world
    /// (`trap_obj_apply_bone_matrix`); `None` when the host has no bone data
    /// for the object.
    fn bone_point(
        &self,
        _object: u32,
        _bone: i32,
        _local: Vec3,
        _position: Vec3,
        _yaw: f32,
    ) -> Option<Vec3> {
        None
    }
    /// The object's TARGET centre above its origin (FUN_1403d7520 measures a
    /// hop from it).
    fn own_target_lift(&self, _object: u32) -> f32 {
        0.
    }
    /// An effect handle `trap_obj_effect_start_bind` returned is still alive.
    fn effect_active(&self, _handle: u32) -> bool {
        false
    }
    fn effect_position(&self, _handle: u32) -> Option<Vec3> {
        None
    }
    /// Where element `id` of the object's own effects starts when its
    /// motion's frame trigger starts it bound to the object (FUN_1402c6b30
    /// places an element as it starts it), in the executable's frame;
    /// `None` when the host does not know the element.
    fn motion_effect_start(&self, _object: u32, _id: u16) -> Option<Vec3> {
        None
    }
    /// Which way that element's own +Z points as it starts, in the host's
    /// frame (as [`Env::effect_direction`]).
    fn motion_effect_direction(&self, _object: u32, _id: u16) -> Option<Vec3> {
        None
    }
}

/// A host with nothing in it: a flat floor at zero, no motion data, Sora at
/// the origin. For tools and tests.
pub struct NullEnv;

struct NoClips;
impl Clips for NoClips {
    fn length(&self, _: usize) -> u32 {
        0
    }
    fn loop_start(&self, _: usize) -> u32 {
        0
    }
    fn root_delta(&self, _: usize, _: u32) -> Vec3 {
        [0.; 3]
    }
    fn events(&self, _: usize) -> Option<&crate::motion::MotionEvents> {
        None
    }
}

impl Env for NullEnv {
    fn floor(&self, _: f32, _: f32, _: f32) -> Option<f32> {
        Some(0.)
    }
    fn clips(&self, _: u32) -> &dyn Clips {
        &NoClips
    }
    fn player_position(&self) -> Vec3 {
        [0.; 3]
    }
    fn target_position(&self, _: u32) -> Option<Vec3> {
        None
    }
}

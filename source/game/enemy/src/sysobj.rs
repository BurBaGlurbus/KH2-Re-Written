//! The engine object ("sysobj") an enemy script drives, and the per-tick engine
//! work around the script: motion clock, root motion, jump/blow/knock physics
//! and movement through the collision world. The motion and physics rules are
//! those the earlier Shadow/Dusk/Soldier translations established from the
//! executable (FUN_1403c6740 motion advance, FUN_1403b89a0 physics sampling,
//! FUN_1403cbb00 jumps, FUN_1403cb360/cb500 arcs, FUN_1403d4570 knock-slide);
//! offsets in comments are the executable's.

use crate::env::{Clips, Env};
use crate::motion::{self, Effect, Flags};
use player::{actor_physics, combat};

mod air;
mod frame;
mod motions;
mod script_state;

pub type Vec3 = [f32; 3];

pub fn sub(a: Vec3, b: Vec3) -> Vec3 {
    [0, 1, 2].map(|k| a[k] - b[k])
}
pub fn hlen(v: Vec3) -> f32 {
    v[0].hypot(v[2])
}

pub fn wrap(a: f32) -> f32 {
    crate::traps::math::wrap_angle(a)
}

/// One HP pool of the battle sheet.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Pool {
    pub hp: i32,
    pub max: i32,
    pub min: i32,
}

/// +0x158: the motion player.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Motion {
    /// +0x28/+0x180: the playing motion slot.
    pub slot: usize,
    /// The hook table it was started from. FUN_1403c8a40 keeps the clip's and
    /// its trigger table's pointers (+0x18, +0x20), so a later hook or unhook
    /// changes only the next motion.
    pub table: Option<i32>,
    /// Clock in ticks.
    pub tick: u32,
    /// Increments on every motion start (attack-instance identity).
    pub serial: u64,
    /// Remaining blend, in motion-clock ticks (0 = none).
    pub blend: f32,
    /// While a blend runs: +0x44, the clock (2 at the start), and +0x48,
    /// the blend's length.
    blend_elapsed: u32,
    blend_duration: f32,
    /// +0x34.. : the event flags (see [`crate::motion`]).
    pub flags: Flags,
    /// Root displacement of this tick's clock step, in model space.
    pub root_step: Vec3,
    /// +0xf8: the root's heading now (0 while a blend runs), which the shown
    /// pose goes without.
    pub root_yaw: f32,
    /// +0x108: the root's turn the object has not taken yet.
    root_turn: f32,
}

impl Motion {
    /// While a blend runs, the new motion's share of the shown pose: the
    /// clock over the blend (FUN_1403c73c0 mixes the pose the switch left
    /// with the new motion held at its start frame).
    pub fn blend_weight(&self) -> Option<f32> {
        (self.blend > 0. && self.blend_duration > 0.)
            .then(|| (self.blend_elapsed as f32 / self.blend_duration).clamp(0., 1.))
    }
}

/// FUN_1403b9090: the speed an object leaving the ground keeps, at most
/// (DAT_140623bac, per tick).
pub const LEAVE_SPEED_CAP: f32 = 8.;

/// FUN_1403b9090: an edge probe reaches this share of the body radius past
/// the move (DAT_14074b060).
pub const EDGE_PROBE: f32 = 0.2;

/// FUN_1403b9090's two ground transitions.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ground {
    /// Leaving the ground: act event 1, script event 0xd, `+0x120` bit 26.
    Leave,
    /// Landing: act event 2, script event 0xe, `+0x120` bit 27.
    Land,
    /// The same events for an object not in a jump mode, standing on a floor
    /// under `+0x18c & 0x1000020` (see [`Sysobj::range_land`]).
    RangeLand,
}

/// Reaction states the engine holds between a hit and returning to the script.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reaction {
    None,
    Flinch,
    /// Physics mode 4: `land` plays on touching down (the blow's motion + 1,
    /// FUN_140422700).
    Blow {
        land: usize,
    },
    BlowLand,
    /// `Ts::ACTION_TT_BALL_BLOW` (action 0x24, FUN_14053adf0): the blow's
    /// flight with a horizontal floor of 1 (DAT_140623a80), landing as a
    /// jump does (script event 0xe, then the land motion).
    BallBlow,
    /// Physics mode 8 (a flying object's blow, see [`FlyBlow`]).
    FlyBlow,
    /// A flinch or a landing whose motion the script replaced: what is left
    /// of the knock slide, with nothing to play after it.
    Slide,
}

/// Physics mode 8, entered instead of the blow by an object that was flying
/// or in a range with `+0x18c` bit 6 (FUN_140409d30).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FlyBlow {
    /// Y-up.
    pub velocity: Vec3,
    /// +0x10c (FUN_140410460): it ends below this speed.
    pub stop: f32,
    /// The flight it goes back to (mode 5's parameters stay in the object).
    pub steer: Option<Steer>,
}

/// Held by a pulling attack, reaction class 5 (FUN_14040fbf0): physics mode
/// 0xe (flags 0x311), or 0xf (0x112) for an object that flew or held its
/// arc. `+0xcf8` the attack, `+0xd00` the hold radius, `+0xd04` the spin,
/// `+0xd08` the motion (20 with the attack before the object, 21 behind).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Magnet {
    /// The holding attack (`+0xcf8`), the host's key for it; `None` once
    /// FUN_1403d22d0 let it go, which the mode's next tick acts on.
    pub key: Option<u64>,
    /// The attack's centre this tick (its vt+8), Y-up.
    pub centre: Vec3,
    pub hold: f32,
    pub spin: f32,
    pub motion: usize,
    /// Mode 0xf instead of 0xe.
    pub fly: bool,
    /// The OBJ shape's centre above the origin, unturned (FUN_1403b55a0).
    pub body: Vec3,
    /// The release's rise (`rand x 20`, the engine's generator).
    pub rise: f32,
}

/// A request to leave the ground once a motion's take-off event fires
/// (`trap_obj_flyjump`, physics mode 11).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PendingFly {
    pub direction: Vec3,
    pub height: f32,
    pub speed: f32,
}

/// Physics mode 5 (`trap_obj_fly`): a free velocity that follows the object's
/// move request. The routine is FUN_140421c80 with FUN_1403b7ad0 as its
/// steering step. Mode 6 (`trap_obj_hover`) runs the very same routine
/// (FUN_140422900 hands over to mode 5's update) but its mode flags are 0x100,
/// so it counts neither as a jump nor as a fly.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Steer {
    /// +0x108: the share of the velocity kept each step.
    pub inertia: f32,
    /// Mode 6 instead of mode 5.
    pub hover: bool,
}

/// +0x118 / +0x11c: the motions a jump plays near its apex and on landing
/// (-1: none). Arming any jump sets (-1, 5): no fall motion, motion 5 on
/// landing (FUN_1403cbb00, FUN_1403cbd00).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct JumpMotions {
    pub fall: i32,
    pub land: i32,
}

impl Default for JumpMotions {
    fn default() -> Self {
        Self { fall: -1, land: 5 }
    }
}

/// Physics mode 0x34 (FUN_14053d850): flight at the run speed along the
/// heading, which turns toward the request (`+0x10`, with +0x134 a frame);
/// the vertical speed blends the request's toward the last by the inertia
/// (+0x108 = +0x140).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LimitFlight {
    pub run: f32,
    pub inertia: f32,
    /// The turn rate before the mode.
    pub turn: f32,
}

/// Physics mode 0x2a (FUN_14053d720): the velocity steers toward the move
/// request (FUN_1403b7ad0) with the spec's inertias, the heading follows
/// it, and the height above the floor is held at the spec's.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LimitHover {
    /// DAT_142b59470..+0x24 as entered.
    pub spec: [f32; 9],
    /// The turn rate before the mode.
    pub turn: f32,
}

impl LimitHover {
    /// One step's displacement.
    fn step(&self, s: &mut Sysobj, env: &dyn Env) -> Vec3 {
        let dt = actor_physics::PHYSICS_STEP;
        let [_, _, _, steer, fast, slow, between, height, climb] = self.spec;
        let v = s.velocity;
        let speed = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
        // FUN_1403b9da0: a slower request is raised to the speed.
        if 0. < s.move_speed && s.move_speed <= speed {
            let d = s.move_direction;
            let l = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
            if l != 0. {
                s.move_direction = d.map(|c| c / l);
            }
            s.move_speed = speed;
        }
        let keep = 1. - if between < s.move_speed { fast } else { slow };
        // FUN_1403b7ad0 (FUN_140141ae0 blends toward the request).
        let nv = if s.move_speed > 0. {
            let t = s.move_direction.map(|c| c * s.move_speed);
            [0, 1, 2].map(|k| t[k] * (1. - steer) + v[k] * steer)
        } else {
            [v[0], v[1], v[2]].map(|c| c * keep)
        };
        s.velocity = [nv[0], nv[1], nv[2], v[3]];
        let mut d = nv.map(|c| c * dt);
        if d[0] * d[0] + d[1] * d[1] + d[2] * d[2] > 0. {
            s.turn_dir(d, 0.);
        }
        // FUN_140540470: the floor along a line from 200 above to 10200
        // below (10000 without one); the height moves `climb` a frame
        // toward the spec's when it is more than that plus 10 off.
        let p = s.position;
        let above = env
            .floor(p[0], p[2], p[1] + 200.)
            .filter(|f| *f >= p[1] - 10200.)
            .map_or(10000., |f| p[1] - f);
        let step = dt * climb;
        let off = above - height;
        if step + 10. < off.abs() {
            d[1] += if off >= 0. { -step } else { step };
        }
        d
    }
}

impl LimitFlight {
    /// The velocity (+0x20) of one step. [I] The forward vector
    /// (FUN_1403b56e0, +0x680) is read as the heading's.
    fn velocity(&self, s: &mut Sysobj) -> Vec3 {
        let d = s.move_direction;
        // FUN_1403b65c0: the wished heading (+0x7a8).
        if s.move_speed > 0. && d[0] != 0. && d[2] != 0. {
            s.wish_yaw = Some(d[0].atan2(d[2]));
        }
        let (sin, cos) = s.yaw.sin_cos();
        let vy = d[1] * s.move_speed * (1. - self.inertia) + self.inertia * s.velocity[1];
        [sin * self.run, vy, cos * self.run]
    }
}

/// Physics mode 9 (`trap_obj_hop`): a ballistic hop whose vertical speed is
/// integrated every step (FUN_1403cbdd0) and whose horizontal velocity follows
/// the object's move request with one inertia (+0x108) for both the pull and
/// the decay.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hop {
    /// Horizontal velocity (x, z), Y-up frame.
    pub velocity: [f32; 2],
    /// +0x24: vertical speed, Y-down (negative rises).
    pub vy_down: f32,
    /// +0x10c: acceleration downwards per tick squared.
    pub gravity: f32,
    /// +0x108.
    pub inertia: f32,
}

/// What `obj_hop` armed (FUN_1403cbec0): the hop begins when the playing
/// motion's take-off event (frame event 0) fires, like a jump.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PendingHop {
    pub hop: Hop,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fly {
    /// Mode 5's parameters, for going back to it (+0x108 keeps the mode).
    pub steer: Option<Steer>,
    pub arc: actor_physics::Arc,
    pub velocity: [f32; 2],
    pub initial_height: f32,
    pub original_airborne: bool,
    pub fall_started: bool,
}

/// The low bits of an object's model word: its entry, or 0 for the object's
/// own motions. The bits above name a hook table, plus one.
pub const MODEL_ENTRY_BITS: u32 = 20;

/// The entry a model word names.
pub fn model_entry(model: u32) -> u32 {
    model & ((1 << MODEL_ENTRY_BITS) - 1)
}

fn table_model(model: u32, hook: Option<i32>) -> u32 {
    model_entry(model) | hook.map_or(0, |h| (h as u32 + 1) << MODEL_ENTRY_BITS)
}
/// A part colour record (sysobj+0xac4, eight of them): the mesh groups it
/// tints (a bit each), its colour and how far it has faded in.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PartColor {
    pub mask: u32,
    /// Red, green, blue and alpha, with 0x80 as 1.0.
    pub color: [u8; 4],
    pub fade: Fade,
}

/// An alpha fade (sysobj+0xa08: value, rate per tick; FUN_1403b7810/77c0).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Fade {
    pub value: f32,
    pub rate: f32,
}

impl Fade {
    /// FUN_1403b7810: from `from` to `to` over `ticks` (<= 2 means one tick).
    pub fn start(&mut self, from: f32, to: f32, mut ticks: f32) {
        if ticks <= 2.0 {
            ticks = 1.0;
        }
        if ticks > 0.0 {
            self.value = from;
            self.rate = (to - from) / ticks;
        } else {
            self.value = to;
            self.rate = 0.0;
        }
    }

    /// FUN_1403b77c0: true while the fade runs.
    pub fn step(&mut self, frame_time: f32) -> bool {
        if self.rate == 0.0 {
            return false;
        }
        self.value += self.rate * frame_time;
        if self.value > 0.0 {
            if 1.0 <= self.value {
                self.value = 1.0;
                self.rate = 0.0;
            }
            return true;
        }
        self.value = 0.0;
        self.rate = 0.0;
        true
    }
}

/// The record at sysobj+0xbf8: the actor this one is aiming at.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Target {
    /// 0 = nobody.
    pub id: u32,
    /// Search kind it was made with (+0xc), -1 when unset.
    pub kind: i32,
    /// The record's group word (+4; `target_set_group` / `target_get_group`,
    /// FUN_1403bee60 writes it).
    pub group: i32,
}

#[derive(Clone, Debug)]
pub struct Sysobj {
    /// The model the host selects clips with.
    pub model: u32,
    /// +0x670: position.
    pub position: Vec3,
    pub spawn: Vec3,
    /// +0x68c: heading about Y.
    pub yaw: f32,
    /// +0x7a8: the heading `wish_dir` asks the engine to turn toward.
    pub wish_yaw: Option<f32>,
    /// +0x30: scale (y animated by scripts).
    pub scale: Vec3,
    /// +0xac4.
    pub part_colors: [PartColor; 8],
    /// Alpha as faded by +0xa08.
    pub alpha: f32,
    pub fade: Fade,
    pub hidden: bool,
    /// +0x9b8 bit 4: leaving; the object is removed once its alpha is 0
    /// (see [`Sysobj::end_tick`]).
    pub left: bool,
    pub gone: bool,
    /// +0x120: script-settable flags (`obj_set_flag`).
    pub flags: u32,
    pub hp: i32,
    pub stats: combat::TargetStats,
    pub sstm: actor_physics::Sstm,
    pub motion: Motion,
    pub airborne: bool,
    pub reaction: Reaction,
    /// +0x10/+0x1c: the movement the script requested (direction, speed).
    pub move_direction: Vec3,
    pub move_speed: f32,
    /// In `YS::ACTION_LIGHTCYCLE` (`obj_action_lightcycle`): the forward
    /// speed (obj+0x28).
    pub cycle: Option<f32>,
    /// The weapon objects of this object (`obj+0xd60 + 8 * slot`) and whether
    /// a weapon's motion follows its owner's (`trap_obj_motion_sync`). The
    /// object a weapon is attached to is [`Sysobj::attached`].
    pub weapons: Vec<crate::world::ObjId>,
    pub synced: bool,
    /// +0xa28 / +0xa38: wished and actual displacement of the last tick.
    pub wished: Vec3,
    pub moved: Vec3,
    /// The map collision body (obj+0x6d0; obj+0x9b8 bit 0 "has body"). The
    /// host sets it from the model; without it the object moves by
    /// [`Env::movement`].
    pub map_body: Option<crate::env::MapBody>,
    /// obj+0x9b8 bit 0 clear on an object whose host knows its model: it
    /// has no body, so the map neither holds it up nor lets it fall.
    pub bodyless: bool,
    /// The collision class `obj_set_bg_collision_type` (1:200) set (obj+0x740
    /// bits 3-6); it stands over the class the model's body gives.
    pub map_class: Option<u32>,
    /// obj+0x744 bit 0: the last solve found no floor under the body.
    pub no_floor: bool,
    /// obj+0x758: the floor normal the last solve left (engine frame).
    pub floor_normal: Vec3,
    /// obj+0x9d8: the object mesh the last grounded move ended on
    /// (FUN_140409e70); the next tick rides it (FUN_14040a0a0).
    pub riding: Option<crate::env::Riding>,
    /// The motion controller's (obj+0x158) frame-trigger effects a script
    /// switched off (+0x1b8, `traps::motion_effect`).
    pub motion_effect_off: [i32; crate::traps::motion_effect::SLOTS],
    /// This tick's ride, taken at the start of the movement: the carry not
    /// yet put into a move, and whether the ridden object lets riders off
    /// its edges (FUN_1403bab20).
    ride_carry: Option<Vec3>,
    ride_lets_off: bool,
    /// The object's own move this tick as FUN_1403b9090 gets it (param_2:
    /// before the edge refusal, the push and the ride): the leave branch's
    /// velocity.
    own_move: Vec3,
    pub target: Target,
    /// +0x9f4: spawn arguments, and the spawn type byte at +0x1c.
    pub spawn_args: [i32; 8],
    pub appear_way: i32,
    /// Spawned flying (`obj_is_entry_fly`).
    pub entry_fly: bool,
    /// The attacker of the last hit (the damage record's source).
    pub last_attacker: Option<u32>,
    /// The damage record's attacker (+0x10, the attack's owner +0xc;
    /// FUN_1403cf830, FUN_1403ce740), [crate::traps::target::PLAYER_TARGET]
    /// for Sora.
    pub damage_attacker: Option<u32>,
    /// The damage record's amount (+0x28, `trap_damage_damage`), and how
    /// many hits have been recorded (for the mission's OBJ_DAMAGE).
    pub damage_amount: i32,
    pub damage_count: u32,
    /// The reaction value of the damage record being handled (+0x26).
    pub damage_reaction: u32,
    /// The damage record's direction (+0, attack toward object) and whether
    /// the struck shape is a high one (+0x24).
    pub damage_direction: Vec3,
    pub damage_high: bool,
    /// The hit's ATKP +0x2b, the Light Cycle rider's reaction
    /// (FUN_1404036f0 reads it through the record's attack, +0x20).
    pub damage_tr_reaction: u8,
    /// The record's attack knockback values (ATKP +0xc / +0xe), which the
    /// reaction reads (FUN_1403d2fe0).
    pub damage_knockback: [i16; 2],
    /// What a flinch leaves behind when its motion ends (FUN_1403c8310 after
    /// the motion: 0, or 4 for an aerial flinch).
    pub flinch_next: usize,
    pub fly_blow: Option<FlyBlow>,
    /// Physics modes 0xe / 0xf: held by a pulling attack (Magnet).
    pub magnet: Option<Magnet>,
    /// +0xa58/+0xa64: the second movement request (`trap_obj_move_request`).
    pub request_direction: Vec3,
    pub request_speed: f32,
    /// `trap_sysobj_motion_push`: motions queued behind the playing one.
    pub motion_queue: Vec<(usize, f32)>,
    /// A made object's HIT spheres (model-space offset, radius), which the
    /// host's spawner reads from its model's collision table.
    pub hit_shapes: Vec<(Vec3, f32)>,
    /// +0xd10: enabled attack/behaviour patterns.
    pub pattern_mask: u32,
    /// Pool 0's HP floor (sheet +8) and the pools above it (host-provided).
    pub min_hp: i32,
    pub extra_pools: Vec<Pool>,
    /// +0x1c4 / +0x1c8: prize range and hit-back addition set by scripts.
    pub prize_range: i32,
    pub hitback_addition: i32,
    /// Sheet +0x258 (0 when the sheet is made, FUN_1403c0010): the ATKP
    /// sub-table its motion windows' attacks are read from (FUN_14040f1c0 ->
    /// FUN_1403cf830 -> FUN_1403eafc0's key `(id << 8 | sub) << 8`).
    pub attack_level: u8,
    /// The battle parameter sheet (ENMP) number the script bound; none
    /// before it binds one. Row 0 is a row like any other: Silver Rock's.
    pub sheet: Option<i32>,
    /// +0x8c8 bit 6: sunk and slithering (Shadow).
    pub shadow_move: bool,
    /// +0x134: turn rate parameter (radians per tick; scripts pass 0 for it).
    pub turn_rate: f32,
    /// `obj_set_movement`'s `+0x118/+0x11c`: the fall and land motions of the
    /// current jump.
    pub jump_motions: JumpMotions,
    /// +0x648: the physics mode the next take-off event (frame event 0) enters
    /// (1 jump, 3 fly).
    pub pending_mode: u8,
    /// The jump a pending mode 1 launches: direction, height, speed.
    pub(crate) pending_jump: Option<(Vec3, f32, f32)>,
    /// Effects the motion events asked for this tick, for the object to carry out.
    pub effects: Vec<Effect>,
    /// Range event 0x18 (+0x108) and 0x19/0x1a (+0x638) values, and the
    /// pattern words range events 0x24/0x25 set (+0xd14 / +0xd18).
    pub event_speed: f32,
    pub event_parameter: u32,
    pub pattern_a: u32,
    pub pattern_b: u32,
    /// +0x4dc: the team (`obj_set_team`).
    pub team: i32,
    /// +0xd48: the revenge ("karma") gauge of an enemy-class object
    /// (FUN_1403db840 starts it at 0): each hit adds its ATKP RevengeDamage
    /// (FUN_1403dbb90), it falls by the frame time while the act manager is
    /// active (FUN_1403dbbf0), and frame event 0x1c starts `revenge` once it
    /// reaches the limit.
    pub revenge: f32,
    /// +0xd4c: the gauge's limit, 100.0 at creation; `enemy_set_karma_limit`
    /// stores the script's float (FUN_140431e30).
    pub karma_limit: f32,
    /// Halloween Town's wrapping gun (YS::NMPLAYER, its constructor
    /// FUN_1404044d0): +0xe08 and +0xe18, the two camera points in the
    /// object's own frame (`obj_set_cannon_camera_offset`, 1:330), and
    /// +0xe28..+0xe34, the turn per frame and its limit about Y, then about
    /// X, in radians (`obj_set_cannon_param`, 1:333). ACTION_NMGUN
    /// (FUN_140424440) turns by them.
    pub cannon: Cannon,
    /// The damage record's original reaction (+0x27): the ATKP reaction
    /// before the `patn` override. [`Sysobj::damage_reaction`] is the one
    /// played (+0x26).
    pub damage_orig_reaction: u32,
    /// The battle sheet's attacker side (+0x188 strength, +0x198/+0x19c the
    /// clamps), when `btlobj_set_sheet` bound one (FUN_1403c2240).
    pub attacker: Option<combat::AttackerStats>,
    /// +0x5a8: the collision shape masks `obj_disable_collision` and
    /// `obj_reset_collision` edit (word `n` of shapes 32n..).
    pub collision: Vec<u32>,
    /// The object entry's id and part id (`obj_get_entry_id`, `obj_part`).
    pub entry_id: u32,
    /// The object entry's weight (+0x50, `obj_get_weight`).
    pub entry_weight: f32,
    pub entry_part: u16,
    /// The spawn record's serial (the ushort at +0x1e of the record +0x9f0
    /// points to; `trap_obj_search_by_serial` matches it). 0 when the object
    /// has no spawn record.
    pub spawn_serial: u16,
    /// +0xccc: routine option flags (`rtn_option_flag`), and +0xcd8..+0xcfc:
    /// the routine time parameters (`set_rtn_time_param`, FUN_140418820). Word
    /// 7 is +0xcf4, the zone tag `touch_zone` reads, which the area's zone
    /// task (FUN_1403a4f90) rewrites every frame.
    pub rtn_flags: Vec<u32>,
    pub rtn_time: [u32; 9],
    /// +0x20: the steering velocity (four lanes; mode 5 moves by it).
    pub velocity: [f32; 4],
    /// The entry's unit group (`obj_unit_group`) and the damage record's
    /// "reaction executed" flag (+0x18 bit 0).
    pub entry_group: u16,
    pub damage_exec: bool,
    /// The element of the attack being handled (`damage_element`).
    pub damage_element: u8,
    /// +0x2a8: the motion playback speed scripts set (`obj_motion_speed`).
    pub motion_speed: f32,
    /// The attack parameter id of the hit being handled (the damage record's
    /// attack, `damage_attack_param_id`).
    pub damage_param_id: u32,
    /// +0x3c: the fourth lane of the scale vector.
    pub scale_w: f32,
    pub(crate) pending_fly: Option<PendingFly>,
    pub(crate) fly: Option<Fly>,
    /// Physics mode 5 state, and +0x124 bit 27 (the last step moved).
    pub(crate) steer: Option<Steer>,
    pub steer_moving: bool,
    /// A plain jump (FUN_1403cbb00): the arc and its horizontal velocity.
    pub(crate) jump: Option<(actor_physics::Arc, [f32; 2])>,
    /// The jump's last tick was held by a gravity range, and its vertical
    /// step (FUN_1403b4780's re-seed when the range ends).
    jump_float: (bool, f32),
    /// The head bump, +0x120 bit 22 (FUN_1403b89a0): the last move rose less
    /// than SSTM +0x00 of what it wanted.
    head_bump: bool,
    /// Physics mode 9 (hop), and the hop armed for the next take-off.
    pub(crate) hop: Option<Hop>,
    pub(crate) pending_hop: Option<PendingHop>,
    pub(crate) blow: Option<actor_physics::Blow>,
    pub(crate) knock: Option<actor_physics::Knock>,
    pub(crate) sampler: actor_physics::Sampler,
    pub record: combat::HitRecord,
    /// +0x18c bit 18: the act manager is paused (set by engine states).
    pub act_paused: bool,
    /// Words of the engine object a script wrote through its handle at
    /// offsets nothing else models (the spec block +0x128.., for one). They
    /// read back as written; an engine reader maps its own offset to a field
    /// above when it exists.
    pub raw_words: std::collections::BTreeMap<u32, u32>,
    /// +0x124: state bits (see [`state_flag`]) besides the steering bit.
    pub state_flags: u32,
    /// +0x6c8: the object class bits (see [`class_flag`]); the host sets them
    /// for objects it knows are Sora, summons and so on.
    pub class_flags: u32,
    /// +0x8c8 bit 5: the scissoring draw state (`obj_set_scissoring`).
    pub scissoring: bool,
    /// +0x7e9..+0x7eb: the stealth colour (`obj_set_stealth_color`): bytes
    /// 1..3 of the object's draw record at +0x7b8, 0x80 each from
    /// FUN_14019e060 (FUN_1403b3200).
    pub stealth_color: [u8; 3],
    /// The parts (mesh-group part numbers) drawn as stealth: the mesh-group
    /// flag 4 that `obj_set_stealth` sets (FUN_1401c2990), bit `n` for part
    /// `n`.
    pub stealth_parts: u32,
    /// +0xd1c: the medal count (`obj_set_medal`, `obj_get_medal`).
    pub medal: i32,
    /// +0xd20: the presents it carries (Halloween Town; spawn byte +0x31,
    /// FUN_1403b3080).
    pub presents: i32,
    /// +0xd24..+0xd33: the knock-back request (`obj_hitback` writes the
    /// direction and strength, `obj_clear_hitback` zeroes it).
    pub hitback: [f32; 4],
    /// The objentry's type byte (+4), which FUN_1403b5dc0 reads for any
    /// object but the leader.
    pub objentry_type: u8,
    /// +0xac0 == 1 with the entry's pirate bit: a pirate shade
    /// (`obj_is_pirate_shade`, FUN_1403baa90).
    pub pirate_entry: bool,
    pub shade_state: u8,
    /// Stop requests (+0x64c, `enemy_stop_all_start`, `obj_stop`) and the
    /// flags the battle file's stop table gives them ([`crate::stop`]).
    pub stop: crate::stop::Requests,
    /// The attacker kept for friendly fire (+0xd40, `enemy_set_attacker`).
    pub friend_attacker: Option<u32>,
    /// The attack type byte (ATKP +4) and the hit part (record +0x25) of the
    /// hit being handled.
    pub damage_attack_type: u8,
    pub damage_parts: u8,
    /// +0x6a0..: carried by another object (`obj_attach`, physics mode 3).
    pub attached: Option<Attach>,
    /// Physics mode 0x34 (Peter Pan's limit flight, `obj_limit_peterpan_idle`).
    pub limit_flight: Option<LimitFlight>,
    /// Physics mode 0x2a (Genie's limit hover, `obj_limit_hover`).
    pub limit_hover: Option<LimitHover>,
    /// Physics mode 0x3e (object 0x140750d08) or 0x3c (0x140750ce8), both
    /// of word 0x900: FUN_1401cb6c0 puts Sora in 0x3e for Chicken Little's
    /// limit, FUN_1401c9d60 in 0x3c for Stitch's. Their entry, exit and
    /// step slots are empty (FUN_140409ab0 / ac0 / b30 / b40, FUN_140536250
    /// / 240), so the object does not move; 0x3e's motion slot is the ground
    /// idle picker (FUN_140422520), 0x3c's is empty (FUN_1403cb670); their
    /// fall and landing slots change to mode 0x3f / mode 1.
    pub limit_stand: Option<u8>,
    /// Physics modes 0x32 and 0x39 (Mulan's and Riku's limits,
    /// `obj_limit_mulan_idle` / `obj_limit_riku_idle`): mode 5's routine
    /// (FUN_140421c80) on the movement block of PRTY record 0x3c / 0x3f.
    /// The turn rate before the mode.
    pub limit_idle: Option<f32>,
    /// +0x640's count above 0: an attack of the motion playing has landed
    /// (`obj_is_hit_attack`, FUN_1403ba900). The host sets it; a new motion
    /// clears it.
    pub attack_hit: bool,
    /// Physics mode 3 with a camera-space matrix (FUN_1403b4da0(obj, 3),
    /// FUN_1403cbfc0: +0x124 bit 6, +0x8c8 bit 12): the object does not
    /// move by itself; its host places it from the camera (Stitch).
    pub camera_space: bool,
    /// FUN_1401a7cf0 / FUN_1401a8a90 (`obj_hide_part` / `obj_show_part`):
    /// the mesh parts hidden, a bit per part number. The model's slots
    /// +0x78 / +0x70 (kn::ModelSKL FUN_1401c26a0 / FUN_1401c2a30) clear or
    /// set the draw flags of every group whose part (`word >> 6 & 0x1f`) is
    /// the argument, or of every group for -1.
    pub hidden_parts: u32,
    /// FUN_1401a87a0 / FUN_1401a8570: the model's texture animation plays.
    pub texture_animation: bool,
    /// +0xaa4: the texture fade (`obj_tex_fade_start`).
    pub tex_fade: Fade,
    /// +0x630: the route the object follows (`obj_set_path`,
    /// `create_active_path`).
    pub route: Option<Box<crate::route::Route>>,
    /// +0x9e8: the spawn point (unit) the object came from, which owns the
    /// walk paths its routes are made of.
    pub unit: Option<u32>,
    /// The object's TARGET collision shapes (kind 3) whose groups are on, as
    /// FUN_1403c9c00 poses them this tick; the host fills them. `None`: the
    /// host has none, and the searcher takes one shape at the position.
    pub targets: Option<Vec<TargetShape>>,
    /// A ground transition FUN_1403b9090 found this tick, left for the
    /// object to finish after its act and script events (`defer_ground`,
    /// set by an object with a script); otherwise it finishes at once.
    pub ground: Option<Ground>,
    pub defer_ground: bool,
    /// The horizontal velocity FUN_1403b9090 gave an object leaving the
    /// ground, for the fall that follows it this tick.
    pub leave_velocity: Option<[f32; 2]>,
    /// The jump running is physics mode 7 (FUN_1403b4da0(obj, 7): motions
    /// 155-157), not mode 1.
    pub mode7: bool,
    /// +0xc28..: the routine action state.
    pub rtn: crate::rtn::Rtn,
    /// The object's sound bank (`obj_play_se` ids 500000..500999 take its
    /// thousand); the host sets it from the object entry.
    pub sound_bank: Option<i32>,
    /// +0x5d0: the head look.
    pub head_look: HeadLook,
    /// The captured motion playing, if any.
    pub capture: Option<Capture>,
    /// On Sora's stand-in, after a captured motion has played out: its end
    /// holds against the host's motion (`motion_is_end` on him) until he
    /// starts another one after the one he went back to (the first slot the
    /// host reported since, `u32::MAX` before that).
    pub capture_held: Option<u32>,
    /// The slot of the captured motion that played out last: `motion_is_capture`
    /// stays on only while the host still shows him in it.
    pub capture_ended_slot: Option<u32>,
    /// That capture's token.
    pub capture_ended_token: i32,
    /// +0x184 for a motion of a limit file's set: the token
    /// `limit_motion_start` handed out (FUN_1403c64a0), and whether that
    /// motion still counts as playing for the limit (+0x1b0).
    pub limit_token: i32,
    pub limit_motion: bool,
    /// +0xd48: the magic thread `obj_hook` started.
    pub hook: Option<u32>,
    /// The hook table of the motion set in use (+0x160; `obj_motion_hook`).
    /// [`Self::set_motion_hook`] also marks it in `model`, so that the
    /// environment's `clips` hands out that table.
    pub motion_hook: Option<i32>,
    /// +0x4e0, +0x540, +0x5a0: the reaction-command enables (see
    /// [`crate::reaction`]); the script's group bits (+0x5a8) are
    /// [`Sysobj::collision`].
    pub reaction_groups: crate::reaction::Groups,
    /// +0xa78: how far the map pushed the object out of itself
    /// (`obj_get_bg_press`), in the script frame.
    pub bg_press: [f32; 4],
}

/// A motion borrowed from another object's motion set (`obj_motion_capture`,
/// FUN_1403c6cc0): the object plays `motion` of `captor`'s model until it
/// starts a motion of its own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Capture {
    pub captor: crate::world::ObjId,
    pub motion: i32,
    /// What `obj_motion_capture` returned and `obj_motion_capture_id` reads
    /// back (+0x184) for as long as the capture lasts.
    pub token: i32,
    /// Ticks the borrowed motion has left (the length of the captor's clip).
    pub remaining: u32,
    /// The clip's length and loop start: a looping clip starts over at its
    /// loop start instead of ending.
    pub length: u32,
    pub loop_start: Option<u32>,
    /// FUN_1403c7140: the captured motion queued to follow this one.
    pub next: Option<(crate::world::ObjId, i32, u32, Option<u32>)>,
}

/// A posed TARGET shape (FUN_1403c9c00): the entry's group byte (+0, the
/// id a target record keeps), its centre (the bone's matrix times the
/// entry's offset, raised by its height offset) and its radius (+0x10).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TargetShape {
    pub group: u8,
    pub centre: [f32; 3],
    pub radius: f32,
}

/// +0x5d0: the head look (FUN_1403e5650 / FUN_1403e4f70) the head tracking
/// reads: which object the head turns to and how far the turn has blended in.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HeadLook {
    /// +0x10: the bone of the model's LOOK shape; `None` for a model without
    /// one, which never looks. The host sets it.
    pub bone: Option<u16>,
    /// +8: 2 while a look is on.
    pub state: i32,
    /// +0xc.
    pub kind: i32,
    /// +0x14: the blend (value and rate per tick).
    pub blend: Fade,
    /// +0x30 and +0x38: the object looked at and its facing when the look
    /// began.
    pub target: Option<crate::world::ObjId>,
    pub target_facing: [f32; 4],
}

impl Default for HeadLook {
    fn default() -> Self {
        Self {
            bone: None,
            state: 0,
            kind: 0,
            blend: Fade::default(),
            target: None,
            target_facing: [0.0; 4],
        }
    }
}

/// An object carried by another (FUN_1403d9fe0): it follows the holder's
/// bone `bone` instead of moving on its own.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Attach {
    /// The holder.
    pub to: crate::world::ObjId,
    /// +0x6a4 and +0x6a6.
    pub bone: i32,
    pub flags: u16,
    /// The script entry and AI object the attach was given (`obj_attach`
    /// arguments 4 and 5), and the object whose script made the attach: the
    /// routine is that script's (FUN_14042c550 keeps the running thread,
    /// DAT_142a25048, at +0x6b0).
    pub callback: Option<(i32, u32, crate::world::ObjId)>,
}

/// Bits of [`Sysobj::state_flags`] (+0x124).
pub mod state_flag {
    /// The jump mode's landing is armed (`FUN_1403cbd00` clears it).
    pub const GROUND_ARMED: u32 = 1;
    /// `obj_hide_shadow`.
    pub const HIDE_SHADOW: u32 = 1 << 9;
    /// The object `obj_search_by_glance` last picked, and one it passed over
    /// after it had been picked.
    pub const GLANCED: u32 = 1 << 12;
    pub const GLANCE_LOST: u32 = 1 << 13;
    /// `obj_is_limit` reads +0x126 bit 0.
    pub const LIMIT: u32 = 1 << 16;
    /// +0x9b8 bit 2 is the dead mark (`obj_dead_mark`); kept in the state
    /// word here.
    pub const DEAD_MARKED: u32 = 1 << 20;
    /// +0x9b8 bit 12: the position was set by `obj_set_pos_trans`.
    pub const TRANSFERRED: u32 = 1 << 21;
}

/// Bits of [`Sysobj::class_flags`] (+0x6c8).
pub mod class_flag {
    /// The enemy class: the objects `enemy_each` and `enemy_stop_all_start`
    /// walk (+0x6c8 bit 4).
    pub const ENEMY: u32 = 1 << 4;
    /// `sysobj_is_zako` (+0x6c8 bit 11): an ordinary enemy rather than a
    /// boss; the host sets it from the object entry.
    pub const ZAKO: u32 = 1 << 11;
    /// `sysobj_is_summon`.
    pub const SUMMON: u32 = 1 << 22;
    /// `sysobj_is_sora` reads +0x6cb bit 0.
    pub const SORA: u32 = 1 << 24;
    /// +0x6c8 bit 10: preferred by target search kind 5 (its distance counts
    /// 10000 shorter).
    pub const PRIORITY_TARGET: u32 = 1 << 10;
    /// The boss class (YS::BOSS, objentry type 3) sets the same bit
    /// (FUN_1403f8da0: `+0x6c8 |= 0x400`); `sysobj_is_boss` reads it.
    pub const BOSS: u32 = PRIORITY_TARGET;
    /// +0x6c8 bit 1: a battle object (FUN_1403d2da0); the per-tick reset of
    /// the pattern words (FUN_14040e5c0) and the range events 0x24/0x25 act
    /// only on these.
    pub const BATTLE: u32 = 1 << 1;
    /// +0x6c8 bit 7: the controlled leader (Sora).
    pub const LEADER: u32 = 1 << 7;
    /// +0x6c8 bit 14: a party member (FUN_1403c2db0).
    pub const PARTY: u32 = 1 << 14;
    /// +0x6c8 bit 2: the YS::PARTY class (FUN_1403d5840 sets it): Sora, the
    /// members, friends, Mickey. FUN_1403dadf0 plays their 500xxx ids at
    /// their slot-0 weapon.
    pub const PARTY_OBJECT: u32 = 1 << 2;
    /// +0x6c8 bit 15: the class objentry type 0xd builds (FUN_14041a210).
    /// FUN_1403bab20 lets an object riding its meshes step off their edges.
    pub const TYPE_13: u32 = 1 << 15;
    /// +0x6c8 bit 6: a weapon object (FUN_1403ef750 sets it).
    pub const WEAPON: u32 = 1 << 6;
    /// +0x6c8 bit 3: the object follows routes (a townsperson); read by
    /// FUN_14054e130 when it builds a route.
    pub const ROUTINE: u32 = 1 << 3;
    /// +0x6c8 bit 7: a missing path is looked for among all the area's
    /// units (FUN_1403b9de0).
    pub const AREA_PATHS: u32 = 1 << 7;
}

impl Sysobj {
    /// A zeroed object for tools and tests.
    pub fn bare() -> Self {
        let stats = combat::TargetStats {
            max_hp: 100,
            defense: 0,
            cap: 100,
            min: 0,
            weakness: [100; 7],
        };
        let sstm = actor_physics::Sstm {
            ceiling_stop: 0.,
            hang_above: 0.,
            hang_below: 0.,
            hang_side: 0.,
            fall_max: 20.,
            blow_brake_xz: 0.,
            blow_min_xz: 0.,
            blow_brake_up: 0.,
            blow_up: 0.,
            blow_speed: 0.,
            blow_to_hit_back: 0.,
            hit_back: 0.,
            hit_back_small: 0.,
            hit_back_to_jump: 0.,
            fly_blow_brake: 1.,
            fly_blow_stop: 0.,
            fly_blow_up: 1.,
        };
        Self::new(0, [0.; 3], 0., stats, sstm)
    }

    pub fn new(
        model: u32,
        position: Vec3,
        yaw: f32,
        stats: combat::TargetStats,
        sstm: actor_physics::Sstm,
    ) -> Self {
        Self {
            model,
            position,
            spawn: position,
            yaw,
            wish_yaw: None,
            scale: [1.; 3],
            part_colors: Default::default(),
            alpha: 1.,
            fade: Fade {
                value: 1.,
                rate: 0.,
            },
            hidden: false,
            left: false,
            gone: false,
            flags: 0,
            hp: stats.max_hp,
            stats,
            sstm,
            motion: Motion::default(),
            airborne: false,
            reaction: Reaction::None,
            weapons: Vec::new(),
            synced: false,
            move_direction: [0.; 3],
            move_speed: 0.,
            wished: [0.; 3],
            moved: [0.; 3],
            map_body: None,
            bodyless: false,
            map_class: None,
            no_floor: false,
            floor_normal: [0., -1., 0.],
            riding: None,
            motion_effect_off: crate::traps::motion_effect::EMPTY,
            ride_carry: None,
            ride_lets_off: true,
            own_move: [0.; 3],
            target: Target::default(),
            spawn_args: [0; 8],
            appear_way: -1,
            entry_fly: false,
            last_attacker: None,
            damage_attacker: None,
            damage_amount: 0,
            damage_count: 0,
            damage_direction: [0.; 3],
            damage_knockback: [0; 2],
            damage_high: true,
            damage_tr_reaction: 0,
            flinch_next: 0,
            fly_blow: None,
            magnet: None,
            damage_reaction: 0,
            request_direction: [0.; 3],
            request_speed: 0.,
            motion_queue: Vec::new(),
            hit_shapes: Vec::new(),
            pattern_mask: 0,
            min_hp: 0,
            extra_pools: Vec::new(),
            prize_range: 0,
            hitback_addition: 0,
            attack_level: 0,
            sheet: None,
            shadow_move: false,
            turn_rate: 0.,
            jump_motions: JumpMotions::default(),
            pending_mode: 0,
            pending_jump: None,
            effects: Vec::new(),
            event_speed: 0.,
            event_parameter: 0,
            pattern_a: 0,
            pattern_b: 0,
            team: 0,
            revenge: 0.,
            karma_limit: 100.,
            cannon: Cannon::default(),
            damage_orig_reaction: 0,
            attacker: None,
            collision: Vec::new(),
            entry_id: 0,
            entry_weight: 0.,
            entry_part: 0,
            spawn_serial: 0,
            rtn_flags: Vec::new(),
            // FUN_1403d2da0: +0xcf4 (word 7, the zone tag) starts 0xffffffff.
            rtn_time: [0, 0, 0, 0, 0, 0, 0, u32::MAX, 0],
            scale_w: 1.,
            velocity: [0.; 4],
            entry_group: 0,
            damage_exec: false,
            damage_element: 0,
            motion_speed: 1.,
            damage_param_id: 0,
            pending_fly: None,
            fly: None,
            steer: None,
            steer_moving: false,
            cycle: None,
            jump: None,
            jump_float: (false, 0.),
            head_bump: false,
            hop: None,
            pending_hop: None,
            blow: None,
            knock: None,
            sampler: actor_physics::Sampler::default(),
            record: combat::HitRecord::new(false),
            act_paused: false,
            raw_words: std::collections::BTreeMap::new(),
            state_flags: 0,
            class_flags: class_flag::ENEMY | class_flag::BATTLE,
            scissoring: false,
            stealth_color: [0x80; 3],
            stealth_parts: 0,
            medal: 0,
            presents: 0,
            hitback: [0.; 4],
            objentry_type: 0,
            pirate_entry: false,
            shade_state: 0,
            stop: crate::stop::Requests::default(),
            friend_attacker: None,
            damage_attack_type: 0,
            damage_parts: 0,
            attached: None,
            camera_space: false,
            limit_flight: None,
            limit_hover: None,
            limit_stand: None,
            limit_idle: None,
            attack_hit: false,
            hidden_parts: 0,
            texture_animation: false,
            tex_fade: Fade::default(),
            route: None,
            unit: None,
            targets: None,
            ground: None,
            defer_ground: false,
            leave_velocity: None,
            mode7: false,
            rtn: Default::default(),
            bg_press: [0.; 4],
            reaction_groups: Default::default(),
            head_look: HeadLook::default(),
            capture: None,
            capture_held: None,
            capture_ended_slot: None,
            capture_ended_token: 0,
            limit_token: 0,
            limit_motion: false,
            hook: None,
            motion_hook: None,
            sound_bank: None,
        }
    }

    /// The flag word of the current physics mode (+0xc of the mode object the
    /// executable keeps in the table at DAT_140750d30): bit 0 air, bit 1 fly,
    /// bit 6 blow, bit 7 ground, bit 8 always. The modes this crate runs are
    /// listed; the others are not entered here.
    pub fn mode_flags(&self) -> u32 {
        if self.camera_space {
            // Mode 3's +0xc.
            0x100
        } else if self.limit_stand.is_some() {
            // Mode 0x3e's and 0x3c's +0xc.
            0x900
        } else if self.limit_flight.is_some() || self.limit_idle.is_some() {
            // Mode 0x34's +0xc, and 0x32's and 0x39's.
            0x10a
        } else if self.limit_hover.is_some() {
            // Mode 0x2a's +0xc.
            0x100
        } else if let Some(m) = &self.magnet {
            // Modes 0xf's and 0xe's +0xc.
            if m.fly { 0x112 } else { 0x311 }
        } else if self.blow.is_some() {
            0x1c1
        } else if self.fly_blow.is_some() {
            0x142
        } else if self.jump.is_some() {
            0x181
        } else if self.hop.is_some() {
            0x101
        } else if self.fly.is_some() {
            0x103
        } else if let Some(steer) = &self.steer {
            if steer.hover { 0x100 } else { 0x102 }
        } else {
            0x180
        }
    }

    /// FUN_1403c8a40 -> FUN_14040e5c0 / FUN_14040e740, blended or not: the
    /// range flags are reset and the new motion's ranges that hold at its
    /// start frame are applied at once, so the rest of the frame (the
    /// movement, the reaction offers, the hits) sees the new motion's
    /// ranges, not the last one's. What FUN_14040d810 does to the object
    /// itself (the flag words, the reaction groups, the pattern bits, the
    /// speed and parameter) is done now; its other kinds are carried out
    /// with the next tick's effects [I].
    fn ranges_at_start(&mut self, clips: &dyn Clips) {
        let from = self.effects.len();
        self.dispatch_ranges(clips);
        let pushed: Vec<Effect> = self.effects.drain(from..).collect();
        for effect in pushed {
            match effect {
                Effect::ReactionGroup { kind, p0, p1 } => {
                    self.reaction_groups.range_event(kind, p0, p1)
                }
                Effect::PatternBit { word, bit } => {
                    if word == 0 {
                        self.pattern_a |= 1 << bit;
                    } else {
                        self.pattern_b |= 1 << bit;
                    }
                }
                Effect::SetSpeed { value } => {
                    self.event_speed = f32::from(value) * 0.01;
                    if let Some(steer) = self.steer.as_mut() {
                        steer.inertia = self.event_speed;
                    }
                }
                Effect::SetParameter { value } => self.event_parameter = u32::from(value),
                other => self.effects.push(other),
            }
        }
    }

    /// FUN_1403ba070's motion windows: the command the window names
    /// (+0x638) is taken while flag bit 17 holds, or a command whose +0x22
    /// (`chain`) it names while range 0x1a (bit 21) holds; flag bit 30
    /// (range 0x28) refuses every other. None leaves the answer to the
    /// command lockout and the free windows. [I] The first test (command
    /// flag bit 1 with the object's states) is not applied.
    pub fn command_window(&self, command: u16, chain: u16) -> Option<bool> {
        let word = self.motion.flags.word;
        let param = self.event_parameter;
        if word & 0x2_0000 != 0 && param == u32::from(command)
            || chain != 0 && word & 0x20_0000 != 0 && param == u32::from(chain)
        {
            return Some(true);
        }
        (word & 0x4000_0000 != 0).then_some(false)
    }

    /// FUN_1403ba070's free windows for a command with flags `flags` (+0xc):
    /// flag bit 8 with motion flag bit 19; a range 0 to 2; flag bit 7 clear
    /// with motion flag bit 10 or +0x194 bit 5; or flag bit 2. [I] The
    /// command lockout (+0xb94) is not kept for engine objects, and the
    /// motion-less case (+0x158 null) does not arise.
    pub fn free_window(&self, flags: u32) -> bool {
        let (w, w3) = (self.motion.flags.word, self.motion.flags.word3);
        flags & 0x100 != 0 && w & 0x8_0000 != 0
            || w & 0x1c != 0
            || flags & 0x80 == 0 && (w & 0x400 != 0 || w3 & 0x20 != 0)
            || flags & 4 != 0
    }

    /// Hit-stun suspension (FUN_1403ca7c0): a damage (10..=39) or reflect
    /// (140..=150) motion still plays.
    pub fn hit_stunned(&self) -> bool {
        let s = self.motion.slot;
        (10..=39).contains(&s) || (140..=150).contains(&s)
    }

    /// The object class an objentry's type byte (+4) builds
    /// (FUN_1403df930): type 3 BOSS (FUN_1403f8da0) and 0xc L_BOSS add the
    /// boss bit and the pattern bits {2, 10, 15} (`+0xd10 |= 0x8404`); type 4
    /// ZAKO and 0x15 L_ZAKO the ordinary-enemy bit 11. The large kinds have
    /// a pattern of their own: L_BOSS (FUN_1404199f0) bit 1, whose `patn`
    /// row leaves no reaction to any hit, and L_ZAKO (FUN_14041ab50) bit 7,
    /// which on the ground makes a throw a flinch and a flinch a slide.
    /// All four take bit 15 when the entry's target type (+0x4a) is 2, large
    /// (FUN_1403db840): anyone but the leader does 1 at most with a plain
    /// hit. Types 0xd (FUN_14041a210) and 0x17 (FUN_14041a800) take bit 2. [U]
    /// The f32 2000.0 the boss constructor stores at +0x8e0 has no reader
    /// found.
    pub fn set_class(&mut self, objentry_type: u8, target_type: u8) {
        self.objentry_type = objentry_type;
        match objentry_type {
            3 | 0xc => {
                self.class_flags = self.class_flags & !class_flag::ZAKO | class_flag::BOSS;
                self.pattern_mask |= 0x8404;
            }
            4 | 0x15 => self.class_flags |= class_flag::ZAKO,
            0xd => self.class_flags |= class_flag::TYPE_13,
            _ => {}
        }
        self.pattern_mask |= match objentry_type {
            0xc => 1 << 1,
            0x15 => 1 << 7,
            0xd | 0x17 => 1 << 2,
            _ => 0,
        };
        if matches!(objentry_type, 3 | 4 | 0xc | 0x15) && target_type == 2 {
            self.pattern_mask |= 1 << 15;
        }
    }

    /// The active state pattern (`(+0xd14 | +0xd10) & ~+0xd18`): the
    /// constructor's and script's bits plus the current motion's range 0x24
    /// bits, without its range 0x25 bits.
    pub fn active_patterns(&self) -> u32 {
        (self.pattern_a | self.pattern_mask) & !self.pattern_b
    }

    /// FUN_1403d3570 (BTLOBJ vt+0xb8, "cannot be damaged"): +0x120 bit 8,
    /// motion range 0x1b (+0x18c bit 22), a stop request whose table flags
    /// hold bit 2 (FUN_14040a900), or the
    /// +0x120 bits that hide an object from searches. [U] The pause and
    /// mission-lock terms (FUN_140152940, FUN_1403a57f0) are the host's.
    pub fn invulnerable(&self) -> bool {
        self.flags & 0x100 != 0
            || self.motion.flags.word & 0x40_0000 != 0
            || self.stop.no_damage()
            || self.flags & 0x1008_0000 != 0
    }

    /// FUN_1403ca250 (`act_active`) for the revenge decay: the act table
    /// exists, the manager is not locked, motion range 0x15 (+0x18c bit 18)
    /// is off, and no damage motion holds an act below priority 300.
    pub fn revenge_decays(&self, acts: &crate::act::Manager) -> bool {
        acts.has_table
            && !acts.locked()
            && self.motion.flags.word & 0x4_0000 == 0
            && !self.act_paused
            && !(acts.priority < 300 && self.hit_stunned())
    }

    /// FUN_1403b9f70 (`obj_turn_dir`): turn toward the direction's heading by
    /// at most `2 * rate` radians, onto it once within reach. FUN_1403b6560
    /// makes the new heading the wished one too, so an older wish does not
    /// pull against the turn. Returns true while the heading differs.
    pub fn turn_dir(&mut self, direction: Vec3, rate: f32) -> bool {
        let rate = if rate == 0. { self.turn_rate } else { rate };
        let step = rate * actor_physics::PHYSICS_STEP;
        let heading = direction[0].atan2(direction[2]);
        let delta = wrap(heading - self.yaw);
        let (yaw, turning) = if delta > step {
            (wrap(step + self.yaw), true)
        } else if -step <= delta {
            (wrap(heading), false)
        } else {
            (wrap(self.yaw - step), true)
        };
        self.yaw = yaw;
        self.wish_yaw = Some(yaw);
        turning
    }

    pub fn forward(&self) -> Vec3 {
        [self.yaw.sin(), 0., self.yaw.cos()]
    }

    /// FUN_1403bab20: a grounded object that may not step off an edge: range
    /// 0x1d (`+0x18c` bit 23), a battle object still knocked back
    /// (`+0xd30` > 0), or one whose type FUN_1403b5dc0 reads as 0xf (the
    /// objentry type byte, for anything but the leader). An object riding
    /// a mesh (obj+0x9d8) refuses them too unless the ridden object lets it
    /// off ([`crate::env::Ride::lets_off`]).
    fn refuses_edges(&self) -> bool {
        self.motion.flags.word & 0x80_0000 != 0
            || self.riding.is_some() && !self.ride_lets_off
            || self.class_flags & class_flag::BATTLE != 0
                && self.knock.is_some_and(|k| k.speed > 0.)
            || self.class_flags & class_flag::LEADER == 0 && self.objentry_type == 0xf
    }

    /// +0x18c bit 9: the playing clip holds the actor out of control.
    pub fn no_control(&self) -> bool {
        self.motion.flags.word & motion::flag::NO_CONTROL != 0
    }
}

/// The wrapping gun's numbers (see [`Sysobj::cannon`]), as the script set
/// them, in the script's frame (Y down).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cannon {
    /// +0xe08 and +0xe18.
    pub camera: [[f32; 4]; 2],
    /// +0xe28 turn, +0xe2c limit (Y); +0xe30 turn, +0xe34 limit (X).
    pub turn: [f32; 4],
}

impl Default for Cannon {
    /// FUN_1404044d0's: (0, -200, 200), (0, 0, -100); 3 and 45 degrees, 1
    /// and 15 degrees.
    fn default() -> Self {
        Self {
            camera: [[0., -200., 200., 1.], [0., 0., -100., 1.]],
            turn: [
                f32::from_bits(0x3d56_7750),
                f32::from_bits(0x3f49_0fdb),
                f32::from_bits(0x3c8e_fa35),
                f32::from_bits(0x3e86_0a92),
            ],
        }
    }
}

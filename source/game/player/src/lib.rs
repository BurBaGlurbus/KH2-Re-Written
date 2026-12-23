//! Test-room player controller: a fixed-tick state machine for locomotion,
//! jumping and grounded/aerial attack combos. It owns position, facing and
//! the active action/motion frame; presentation only reads this state.
//!
//! Movement parameters follow the executable's object init
//! (`actor_physics::ObjParams`: PRTY walk/run/jump/turn, SSTM fall max) and its
//! gravity (`actor_physics::G`); PTYA supplies the combo motions and ANB range
//! triggers the windows. Step height, body size and the collision response
//! are explicit test-room choices, not observed KH2 rules.

pub mod abilities;
pub mod actor_physics;
pub mod body_push;
pub mod combat;
pub mod debug_config;
pub mod drive;
pub mod dusk;
pub mod enemy_prizes;
pub mod equipment_stats;
pub mod follow_camera;
pub mod forms;
pub mod gambler;
pub mod growth;
mod hang_command;
pub mod ledge_hang;
pub mod light_cycle;
pub mod limit_form;
pub mod lion;
pub mod magic;
pub mod merman;
pub mod mickey;
pub mod mod_rules;
pub mod party_hit;
pub mod party_members;
pub mod party_motion;
pub mod party_roster;
pub mod party_spell;
pub mod party_style;
pub mod party_warp;
pub mod pearl;
pub mod player_class;
pub mod ptya;
pub mod reaction_command;
pub mod shadow;
pub mod shop;
pub mod skateboard;
pub mod soldier;
pub mod synthesis;
pub mod targeting;
pub mod vibration;
pub mod wisdom_form;

mod controller;

pub type Vec3 = [f32; 3];

/// One update is one 60 Hz global frame, matching the public ANB note that
/// gameplay motion runs against a 60-per-second global frame rate.
pub const TICKS_PER_SECOND: u32 = 60;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Params {
    /// Units per tick.
    pub walk_speed: f32,
    pub run_speed: f32,
    /// Apex height in units.
    pub jump_height: f32,
    /// Radians per tick.
    pub turn_speed: f32,
    /// Maximum downward speed, units per tick.
    pub fall_max: f32,
    /// PRTY words 10/11 (record +0x28/+0x2c): inertia and drag of mode 0's
    /// range-42 movement (FUN_140422350 → FUN_1403b7ad0).
    pub land_inertia: f32,
    pub land_drag: f32,
    /// PRTY word 12 (record +0x30): the head's height above the root, the
    /// first-person camera's eye (FUN_1403b5c50).
    pub head_height: f32,
    /// The ledge hang's reach: PRTY words 4/5 (record +0x10 / +0x14, read
    /// through obj+0x148 by FUN_14040ea20) and SSTM +0x08..+0x10.
    pub hang: ledge_hang::Reach,
    /// Test-room choice: highest ledge climbed without jumping.
    pub step_height: f32,
    /// Stick magnitude from which Sora runs (`DAT_140585c7c`, 0.8).
    pub walk_threshold: f32,
    /// Test-room choice: body radius/height for wall contact.
    pub radius: f32,
    pub height: f32,
}

impl Params {
    pub fn validate(&self) -> Result<(), &'static str> {
        let positive = [
            self.walk_speed,
            self.run_speed,
            self.jump_height,
            self.turn_speed,
            self.fall_max,
            self.radius,
            self.height,
        ];
        if positive.iter().any(|v| !v.is_finite() || *v <= 0.)
            || !self.step_height.is_finite()
            || self.step_height < 0.
            || !(0. ..1.).contains(&self.walk_threshold)
        {
            return Err("player parameters must be finite and positive");
        }
        Ok(())
    }
}

/// Motion timing in ticks relative to the motion's FrameStart, with the ANB
/// range triggers the controller honours. `end` is FrameEnd and
/// `loop_start` FrameReturn; a return at or past the end holds the last frame.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Clip {
    /// The motion set slot (`FUN_1403c7c50`'s pick); `slot & 3` is its
    /// variant (`+0x188`).
    pub slot: usize,
    pub end: u32,
    pub loop_start: u32,
    /// Range trigger 11, "Allow combo".
    pub combo_windows: Vec<(u32, u32)>,
    /// Range trigger 50: a finisher may chain (obj+0x194 bit 5).
    pub finisher_windows: Vec<(u32, u32)>,
    /// Frame trigger 17 (spell release): tick and the motion id it is
    /// filtered by (None releases for any motion).
    pub release: Vec<(u32, Option<u16>)>,
    /// Earliest range trigger 2, "Blend to idle".
    pub blend_to_idle: Option<u32>,
    /// Range triggers 3, 24 and 30, the "no gravity" states (FUN_14040d810
    /// sets obj+0x18c bit 5, bit 6 or bit 24; FUN_1403cb500 holds the height
    /// for each).
    pub no_gravity: Vec<(u32, u32)>,
    /// Range triggers 0, 1 and 2: commands are taken while one is active
    /// (obj+0x18c & 0x1c, FUN_14040d810 / FUN_1401b15f0).
    pub actionable: Vec<(u32, u32)>,
    /// Range trigger 42: mode 0 moves inertially (obj+0x190 bit 0,
    /// FUN_140422350 → FUN_1403b7ad0 with PRTY words 10/11).
    pub inertia: Vec<(u32, u32)>,
    /// Range trigger 41 (obj+0x18c bit 31, FUN_14040d810 case 0x29): the
    /// stick's move request survives a motion with no range 0–2
    /// (FUN_1403a89a0 clears it only when bit 31 is clear), so the mode's
    /// velocity follows the stick, while the stick no longer turns the
    /// facing (FUN_1403d65f0 refuses it). Wisdom's shots and spells and
    /// Final Form's swings carry it.
    pub stick_move: Vec<(u32, u32)>,
    /// Range trigger 44 (obj+0x190 bit 1): the object weighs
    /// `DAT_1405b22e4` (10000) when pushing (FUN_1403b5e00).
    pub heavy: Vec<(u32, u32)>,
    /// Range trigger 31 (obj+0x18c bit 25): the object cannot be pushed
    /// (FUN_1403ba7d0).
    pub fixed: Vec<(u32, u32)>,
    /// Range trigger 29 (obj+0x18c bit 23): the object may not step off an
    /// edge (FUN_1403bab20).
    pub no_edge: Vec<(u32, u32)>,
    /// Range trigger 28: turn toward the target by up to `deg` per tick.
    pub turn_to_target: Vec<(u32, u32, f32)>,
    /// Frame trigger 21: turn toward the target by up to `deg` at a tick.
    pub face_target: Vec<(u32, f32)>,
    /// Frame trigger 16: at a tick the command lockout (`obj+0xb94`) is set to
    /// this many ticks (FUN_14040dd70 case 0x10).
    pub command_lockout: Vec<(u32, f32)>,
    /// Range trigger 46 (`obj+0x194` bit 1, FUN_14040d810 case 0x2e): first
    /// person is refused while one holds (FUN_1403ba300).
    pub no_first_person: Vec<(u32, u32)>,
    /// Frame trigger 31: at a tick the vibration wave `id` starts
    /// (FUN_14040dd70 case 0x1f → FUN_1403eefc0).
    pub vibrations: Vec<(u32, u8)>,
    /// Frame trigger 0: the pending physics mode starts (jump take-off,
    /// FUN_14040dd70).
    pub takeoff: Option<u32>,
    /// Range trigger 27: invulnerable (obj+0x18c bit 22, FUN_1403d3570).
    pub invulnerable: Vec<(u32, u32)>,
    /// Frame trigger 6: the item is used (FUN_14040dd70 → FUN_1403f6790).
    pub item_use: Option<u32>,
    /// Frame trigger 1: an object effect starts (tick, effect number);
    /// Wisdom's shots ride on it (FUN_14040dd70 case 1).
    pub effects: Vec<(u32, i16)>,
    /// Range triggers 16..19 (script window bits, ctl+0x154), 20 (offer
    /// a reaction command every tick), 25 and 26: (start, end, id, first
    /// parameter) (FUN_14040d810).
    pub windows: Vec<(u32, u32, u8, i16)>,
    /// Frame triggers 9..=0xc: one-frame script marks (ctl+0x155 bits
    /// 0..3, `obj_motion_check_trigger` pulses 1..4): frame and bit.
    pub marks: Vec<(u32, u8)>,
    /// Frame trigger 14: a battle voice (`vtbl` row n of the character).
    pub voices: Vec<(u32, i16)>,
    /// Frame trigger 2: a footstep (first parameter p0, which selects the
    /// step sound within the floor material's group of 16).
    pub steps: Vec<(u32, i16)>,
    /// Frame trigger 19 (FUN_140424c60): ground dust at the foot, by the
    /// trigger parameter (the foot id).
    pub dust: Vec<(u32, i16)>,
    /// Frame trigger 8: a sound request (`p0 * 1000 + p1`) on the actor's
    /// own motion (cloth, jump and item-use sounds, bank 0 and 999).
    pub sounds: Vec<(u32, u32)>,
    /// Frame trigger 7: a script event (0x11 → TR17) with its two
    /// parameters.
    pub events: Vec<(u32, i16, i16)>,
}

impl Clip {
    pub fn looping(end: u32, loop_start: u32) -> Self {
        Self {
            end,
            loop_start,
            ..Self::default()
        }
    }
    pub fn within(ranges: &[(u32, u32)], frame: u32) -> bool {
        ranges.iter().any(|&(a, b)| (a..=b).contains(&frame))
    }
    /// Frame shown for a running counter: FUN_1403c6740 wraps the time to
    /// FrameReturn the tick it reaches FrameEnd (`end <= t`, then
    /// `t - end + return`), so a loop repeats FrameReturn..FrameEnd − 1 and
    /// FrameEnd itself only shows when there is no loop span (held).
    pub fn looped_frame(&self, frame: u32) -> u32 {
        if frame < self.end || self.loop_start >= self.end {
            frame.min(self.end)
        } else {
            let span = self.end - self.loop_start;
            self.loop_start + (frame - self.end) % span
        }
    }
    pub fn held_frame(&self, frame: u32) -> u32 {
        frame.min(self.end)
    }
    /// How far a looping motion's root has come by `frame`: a wrap goes on
    /// from where the last pass ended (FUN_1403c6740 adds the two parts).
    pub fn looped_root(&self, root: &[[f32; 3]], frame: u32) -> Option<[f32; 3]> {
        let at = |f: u32| root.get(f as usize).copied();
        let now = at(self.looped_frame(frame))?;
        if frame < self.end || self.loop_start >= self.end {
            return Some(now);
        }
        let passes = (frame - self.end) / (self.end - self.loop_start) + 1;
        let (first, last) = (at(self.loop_start)?, at(self.end)?);
        Some(std::array::from_fn(|k| {
            now[k] + (last[k] - first[k]) * passes as f32
        }))
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct AttackStep {
    pub clip: Clip,
    /// PTYA +0xc "Jump": hop height when the step starts with no target
    /// (FUN_1403d78d0).
    pub hop: f32,
    /// PTYA +0x1c (speed maximum): horizontal speed of a hop without a
    /// target, and the cap toward one (FUN_1403d78d0).
    pub hop_speed: f32,
    /// PTYA +0x10 / +0x14: hop height limits toward a target.
    pub hop_max: f32,
    pub hop_min: f32,
    /// PTYA +0x18: minimum hop speed toward a target.
    pub hop_speed_min: f32,
    /// PTYA +0x3c: distance adjustment toward a target.
    pub hop_reach: f32,
    /// PTYA flags bit 1: the hop's height cap rises by Sora's jump height
    /// (FUN_1403d78d0 adds FUN_1403b5a40's value to +0x10).
    pub hop_jump_reach: bool,
    /// PTYA +0x38: blend into the next motion when this one ends
    /// (FUN_1403d78d0 → FUN_1403c8310).
    pub blend: f32,
    /// Root-position translation per tick in model space (+Z is facing).
    /// Its per-tick change moves the player; empty means no root motion.
    pub root: Vec<Vec3>,
}

/// A cast motion (magic.rs): its id, clip and root motion.
#[derive(Clone, Debug, PartialEq)]
pub struct SpellClip {
    pub motion: u16,
    pub clip: Clip,
    pub root: Vec<Vec3>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Clips {
    /// Battle-mode (weapon drawn) locomotion.
    pub idle: Clip,
    pub walk: Clip,
    pub run: Clip,
    /// Field locomotion with the weapon hidden (slots 2, 6, 10).
    pub field_idle: Clip,
    pub field_walk: Clip,
    pub field_run: Clip,
    /// Field walk and run with the weapon in hand, lowered (slots 7, 11;
    /// idle is slot 2 either way): `FUN_1403d7640` turns `FUN_1403c7c50`'s
    /// order while a weapon shows.
    pub lowered_walk: Clip,
    pub lowered_run: Clip,
    /// Motion 6 (A010): the draw (slot 24) and the put-away (slot 27), which
    /// `FUN_1403c88c0` plays when idle crosses to the other stance.
    pub draw: Option<Clip>,
    pub put_away: Option<Clip>,
    pub jump: Clip,
    pub fall: Clip,
    pub land: Clip,
    /// The battler's PTYA records (obj+0xd50) and, at the same index,
    /// each record's motion as an attack step.
    pub records: Vec<ptya::Record>,
    pub attacks: Vec<AttackStep>,
    /// Cast motions by `Action::Cast(i)` / `AirCast(i)`.
    pub spells: Vec<SpellClip>,
    /// Sora's damage motions in [`HURT_MOTIONS`] order. Empty when not
    /// loaded.
    pub hurt: Vec<Clip>,
    /// Guard (motion 173) and its success recoil (motion 42), when loaded.
    pub guard: Option<Clip>,
    pub guard_recoil: Option<Clip>,
    /// The recoil of a swing that met the map (motion 0x29), when loaded.
    pub wall_recoil: Option<Clip>,
    /// The item-use motion (9), when loaded.
    pub item: Option<Clip>,
    /// The drive-start (0x34) and drive-in (0x35) motions, when the set
    /// holds them.
    pub drive: Option<Clip>,
    pub drive_in: Option<Clip>,
    /// The growth abilities' motions (`growth::MOTIONS`) with their root
    /// motion, when the set holds them.
    pub growth: Vec<(u16, Clip, Vec<Vec3>)>,
    /// Motions scripts start by id (the Limit Form limits), with root
    /// motion.
    pub scripted: Vec<(u16, Clip, Vec<Vec3>)>,
}

impl Clips {
    pub fn growth_clip(&self, motion: u16) -> Option<&(u16, Clip, Vec<Vec3>)> {
        self.growth.iter().find(|g| g.0 == motion)
    }

    pub fn scripted_clip(&self, motion: u16) -> Option<&(u16, Clip, Vec<Vec3>)> {
        self.scripted.iter().find(|g| g.0 == motion)
    }
}

/// Sora's damage-reaction motions in `Clips::hurt` order (P_EX100 slots
/// 4m+2): S_FRONT_HIGH, S_FRONT_LOW, S_BACK_HIGH, S_BACK_LOW (10..13),
/// AIR_FRONT, AIR_BACK (14, 15), BLOW_FRONT, BLOW_FRONT_LAND, BLOW_BACK,
/// BLOW_BACK_LAND (16..19), Aerial Recovery (40) and DEAD (54).
pub const HURT_MOTIONS: [u16; 12] = [10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 40, 54];

/// Indices into [`HURT_MOTIONS`].
pub mod hurt {
    /// AIR_FRONT / AIR_BACK.
    pub const AIR: [usize; 2] = [4, 5];
    /// BLOW_FRONT / BLOW_BACK, and the land motions that follow them.
    pub const BLOW: [usize; 2] = [6, 8];
    pub const BLOW_LAND: [usize; 2] = [7, 9];
    pub const RECOVERY: usize = 10;
    pub const DEAD: usize = 11;
}

/// The hop an aerial hit gives (`DAT_1405b532c`, FUN_1403d4800).
pub const AIR_HIT_HOP: f32 = 50.;
/// Quick Run's effect element is this plus the ability's level (+0x6c in
/// FUN_1403a96c0).
pub const QUICK_RUN_EFFECT_BASE: u16 = 0x6c;
/// The knock-slide strength of a swing's recoil off the map: FUN_1403d4650
/// takes `DAT_1405b532c` (50) when the caller passes a negative strength.
pub const WALL_RECOIL_STRENGTH: f32 = 50.;
/// The recoil motions of FUN_1403d4650: on the ground (the next motion is
/// the idle) and in the air (the next motion is the fall).
pub const WALL_RECOIL_GROUND: u16 = 0x29;
pub const WALL_RECOIL_AIR: u16 = 0x2b;
/// Sora's `plyr` record (pref, id 1): Aerial Recovery's jump height (+0x50),
/// horizontal speed (+0x54) and the ticks a blow must have run (+0x58).
pub const RECOVERY_HEIGHT: f32 = 100.;
pub const RECOVERY_SPEED: f32 = 10.;
pub const RECOVERY_AFTER: f32 = 16.;
/// Retaliating Slash's PTYA record id (FUN_1403d6d50).
pub const RETALIATING_SLASH: u8 = 0x28;
/// The Square combo abilities in FUN_1403a81f0's order: Finishing Leap
/// (0x25, motion 167), Upper Slash (0x0c, motion 161), Horizontal Slash
/// (0x26, motion 193).
pub const SQUARE_ABILITIES: [u8; 3] = [0x25, 0x0c, 0x26];
/// The guard command's PTYA record id (FUN_1403a9c70 → FUN_1403d74e0(obj,
/// 0xb)): Guard (motion 173, ability 1) for Sora, Anti Glide (Antiform's
/// own 173, no ability) for Antiform.
pub const GUARD_RECORD: u8 = 0x0b;

/// What the guard command starts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum GuardCommand {
    /// Sora's Guard action (the room's guard model).
    Guard,
    /// PTYA record `i` played as an attack.
    Record(usize),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Action {
    Idle,
    Walk,
    Run,
    Jump,
    Fall,
    Land,
    /// A grounded attack (index into `Clips::records` / `attacks`).
    Attack(usize),
    /// An attack in the air, including ground records that hop.
    AirAttack(usize),
    /// A spell cast on the ground / in the air (index into
    /// `Clips::spells`).
    Cast(usize),
    AirCast(usize),
    /// A damage reaction (index into `Clips::hurt`).
    Hurt(usize),
    /// Motion 6: the weapon drawn (armed) or put away, with idle behind it
    /// (`FUN_1403c88c0`).
    StanceSwitch,
    /// Pose table keys only ([`Player::pose_key`]): walk and run in the field
    /// with the weapon in hand. Sora's action stays `Walk` or `Run`.
    LoweredWalk,
    LoweredRun,
    /// Guard (PTYA 0x0b, motion 173): one press, actionable from its
    /// range-2 tick.
    Guard,
    /// Guard success recoil (motion 42).
    GuardRecoil,
    /// The recoil of a Keyblade swing that met the map on the ground
    /// (motion 0x29, FUN_1403d4650); in the air it is the scripted motion
    /// 0x2b.
    WallRecoil,
    /// Using an item (motion 9): actionable again from its range-2 tick.
    Item,
    /// The Drive command's start (motion 0x34, FUN_14040ce60): physics
    /// mode 0 with no velocity, held until the form change swaps the
    /// player object.
    Drive,
    /// A Drive form's arrival (motion 0x35, FUN_140405630): locked until
    /// its range-2 tick, like an item.
    DriveIn,
    /// The High Jump's jump (motion 201, FUN_1403b59b0): JUMP with the
    /// growth row's height.
    HighJump,
    /// A growth ability's motion (`growth::motion`): Aerial Dodge (202),
    /// Quick Run (203, 204), Glide (205..208) or Dodge Roll (209).
    Growth(u16),
    /// A motion a script started by id (the Limit Form limits, BDX trap
    /// 1,11 motion_start): no commands unless its ranges allow them; it
    /// plays its queued motions when it ends (trap 1,13 motion_queue).
    Scripted(u16),
}

impl Action {
    pub fn airborne(self) -> bool {
        matches!(
            self,
            Self::Jump | Self::HighJump | Self::Fall | Self::AirAttack(_) | Self::AirCast(_)
        ) || matches!(self, Self::Growth(m) if m == growth::motion::AERIAL_DODGE
            || (growth::motion::GLIDE..=growth::motion::GLIDE_STAND).contains(&m))
            || matches!(self, Self::Hurt(i) if hurt::AIR.contains(&i)
            || hurt::BLOW.contains(&i)
            || i == hurt::RECOVERY)
    }
}

/// Camera-relative stick already converted to a world XZ direction, with
/// magnitude 0..=1, plus button edges for this tick.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Input {
    pub direction: [f32; 2],
    pub jump: bool,
    /// The Jump button is up this tick (request byte +4 bit 0 clear): a
    /// jump still rising is cut (`JumpCut`).
    pub jump_up: bool,
    pub attack: bool,
    /// The Square button (request byte +4 bit 3): Retaliating Slash, the
    /// Square combo abilities, then Guard (FUN_1403d6d50, FUN_1403a81f0).
    pub guard: bool,
    /// Square is held (request byte +4 bit 2 [I]): Quick Run and Glide
    /// last while it is.
    pub guard_held: bool,
    /// XZ direction toward the current target, if any (Guard turns to it
    /// at its first tick: frame trigger 21, up to 360°).
    pub target: Option<[f32; 2]>,
    /// The vector from Sora's own TARGET point to the target's (x, y up, z):
    /// the hop's direction, distance and rise (FUN_1403d7520 subtracts the two
    /// shapes' points, not the target from Sora's feet).
    pub hop_vector: Option<[f32; 3]>,
    /// The two bodies' summed radii (FUN_1403d7520's return value).
    pub target_reach: f32,
    /// The current target's TARGET shape (the attack chooser's "target").
    pub target_shape: Option<ptya::Target>,
    /// Every attackable object's TARGET shapes near the player.
    pub nearby: [Option<ptya::Target>; 4],
    /// Grounded probe ahead hit the background (FUN_1403ba750) [U].
    pub probe_blocked: bool,
    /// The stick has a magnitude and points up (pad +0xb5c > 0 and +0xb54
    /// < 0): FUN_1403a8fa0's request for the ledge hang (action 2) is then
    /// +0x14 = -1, the climb.
    pub stick_up: bool,
}

/// The player's collision body as the controller hands it to the world.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Body {
    pub radius: f32,
    pub height: f32,
    /// Highest ledge followed without leaving the ground (snap-down limit).
    pub step: f32,
}

/// The result of one tick's body-versus-map move.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Collided {
    /// Feet position after the move.
    pub position: Vec3,
    /// Grounded move: a floor is still underfoot (false = walked off).
    /// Airborne move: the body reached a floor while not rising (landed).
    pub on_floor: bool,
}

/// Room collision as used by the controller.
pub trait World {
    /// Highest walkable surface at (x, z) whose height is at most `top`.
    fn floor(&self, x: f32, z: f32, top: f32) -> Option<f32>;
    /// Pushes a body circle out of walls overlapping the vertical span.
    fn resolve_walls(&self, position: [f32; 2], radius: f32, low: f32, high: f32) -> [f32; 2];

    /// The walk collision as the ledge hang sees it; a world without the
    /// exe's collision never hangs.
    fn ledges(&self) -> Option<&dyn ledge_hang::Ledges> {
        None
    }

    /// One body-versus-map move per tick, as FUN_1403b89a0 hands the tick's
    /// whole displacement (mode velocity, root motion, knock-slide) to the
    /// collision solver: from the feet at `start` by `displacement` (Y-up).
    /// The default is the test room's solver built from `floor` and
    /// `resolve_walls`; a map collision port overrides it.
    fn collide(&self, start: Vec3, displacement: Vec3, airborne: bool, body: &Body) -> Collided {
        let [x, y, z] = start;
        let [dx, dy, dz] = displacement;
        let low = y + body.step;
        let mut position = start;
        if dx != 0. || dz != 0. {
            let moved = self.resolve_walls([x + dx, z + dz], body.radius, low, y + body.height);
            // A floor reachable from this height must exist under the new point.
            match self.floor(moved[0], moved[1], low) {
                Some(floor) => {
                    position[0] = moved[0];
                    position[2] = moved[1];
                    if !airborne {
                        if y - floor > body.step {
                            return Collided {
                                position,
                                on_floor: false,
                            };
                        }
                        position[1] = floor;
                    }
                }
                None if !airborne => {
                    return Collided {
                        position: start,
                        on_floor: true,
                    };
                }
                None => {}
            }
        }
        if !airborne {
            return Collided {
                position,
                on_floor: true,
            };
        }
        let next = y + dy;
        if dy <= 0.
            && let Some(floor) = self.floor(position[0], position[2], low)
            && next <= floor
        {
            position[1] = floor;
            return Collided {
                position,
                on_floor: true,
            };
        }
        position[1] = next;
        Collided {
            position,
            on_floor: false,
        }
    }

    /// [`World::collide`] for a body standing on an object's mesh:
    /// FUN_1403b9090 takes the ride's displacement (FUN_14040a0a0, `carry`)
    /// apart from the move and the push, and adds it only after a grounded
    /// move is turned into the floor plane. A world without object meshes
    /// adds it to the move. `refuse_edges`: FUN_1403bab20 answers yes for
    /// the body itself (a motion range 0x1d, a battle object's knock-slide);
    /// a world without the executable's solver ignores it.
    #[allow(clippy::too_many_arguments)]
    fn collide_riding(
        &self,
        start: Vec3,
        displacement: Vec3,
        carry: Vec3,
        airborne: bool,
        refuse_edges: bool,
        body: &Body,
    ) -> Collided {
        let _ = refuse_edges;
        let d = [0, 1, 2].map(|i| displacement[i] + carry[i]);
        self.collide(start, d, airborne, body)
    }

    /// The last solve's floor came from an object's mesh (CB+0x78), the
    /// landing's included. FUN_1403b9090 runs every tick, so a body standing
    /// still there is still solved: that solve names the mesh ridden
    /// (FUN_140409e70) and carries the body on the next one. A world without
    /// object meshes never has one.
    fn last_floor_on_object(&self) -> bool {
        false
    }

    /// The last solve's edge probe (FUN_1403bab20 -> FUN_1403ba750) found no
    /// floor, so the move was dropped and only the ride kept; a battle
    /// object's knock-slide then ends (+0xd24..+0xd30 cleared).
    fn last_edge_refused(&self) -> bool {
        false
    }
}

/// The ledge hang in progress (`YS::ACTION_HANG`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hang {
    /// The ledge's polygon (obj+0xdb0).
    pub polygon: u16,
    /// Motion 8 plays: camera mode 6 has ended (FUN_14040ee70 calls the
    /// action's leave), the action is still 2.
    pub climbing: bool,
    /// The last tick's actual displacement (obj+0xa38), Y up.
    pub last: Vec3,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Player {
    pub position: Vec3,
    /// Facing angle; facing direction is (sin yaw, cos yaw) in XZ.
    pub yaw: f32,
    /// Last tick's vertical displacement (Y-up units per tick).
    pub vertical_speed: f32,
    /// Jump/fall curve while airborne (obj+0xf0..+0xfc).
    pub arc: actor_physics::Arc,
    /// Horizontal velocity while airborne (obj+0x20 x/z), units per tick.
    pub air_velocity: [f32; 2],
    /// Physics-mode velocity sampling (FUN_1403b89a0, obj+0xba8/+0xb98).
    pub sampler: actor_physics::Sampler,
    /// The dice or card mode a Gambler's script put him in.
    pub gambler: Option<gambler::Mode>,
    /// The card hovered last tick (`gambler::Mode::hover_step`).
    pub card_hovered: bool,
    /// A jump waiting for its take-off trigger (obj+0x648 = 1): height and
    /// take-off velocity (+0xe0).
    pub pending_jump: Option<(f32, [f32; 2])>,
    /// The variable-height jump flags obj+0x120 bits 16–18.
    pub jump_cut: JumpCut,
    /// The head bump, obj+0x120 bit 22 (FUN_1403b89a0): the last move rose
    /// less than `ceiling_stop` of what it wanted.
    pub head_bump: bool,
    /// SSTM +0x00 (`actor_physics::Sstm::ceiling_stop`); 0 until the room
    /// sets it, which only a move pushed downward would pass.
    pub ceiling_stop: f32,
    pub action: Action,
    /// Ticks since the current action started.
    pub frame: u32,
    /// The stance (`obj+0x120` bit 20): battle locomotion clips.
    pub armed: bool,
    /// The room's battle flag this tick (`FUN_1403abb20`), or a Drive form,
    /// which holds the stance (`FUN_1403ba460`).
    pub battle_flag: bool,
    /// The Keyblade object's state (`FUN_1403efa60`), which the room updates.
    pub weapon: party_motion::WeaponDraw,
    /// The variant of the motion playing at the last tick's end (`+0x188`),
    /// and the stance then.
    played_variant: usize,
    played_armed: bool,
    /// Blend, in ticks, from the previous motion into the current one.
    pub blend: f32,
    /// Combo counters obj+0xd74 / +0xd75.
    pub combo: ptya::Combo,
    /// Attack records the rewrite holds back (`ptya::State::blocked`).
    pub blocked_records: Vec<u8>,
    /// Created attacks' places in a combo (`ptya::State::sequences`), and
    /// the records the combo under way has played, oldest first.
    /// [rewrite design]
    pub sequences: Vec<ptya::Sequence>,
    pub combo_records: Vec<u8>,
    /// obj+0x120 bit 25: the last attack connected (set by a hit or a
    /// clash, cleared when an attack starts).
    pub connected: bool,
    /// Battle stats +0x1d0.
    pub abilities: abilities::Abilities,
    /// Stats +0x1c0 > 0 (MP charge).
    pub mp_charging: bool,
    /// MP and MP Charge (stats +0x180 / +0x1bc / +0x1c0).
    pub mp: magic::Mp,
    /// The Drive gauge (stats +0x1b0..+0x1b2).
    pub drive: drive::Gauge,
    /// The cast in progress and the spell it released this tick.
    pub cast: Option<CastState>,
    released: Option<Released>,
    /// Knock-slide (FUN_1403d4960 / FUN_1403d4570), for hits and the guard
    /// recoil alike.
    pub knock: Option<actor_physics::Knock>,
    /// A blow in flight (physics mode 4) and the ticks it has run.
    pub flight: Option<Flight>,
    /// Dead and still falling (physics mode 0x29).
    dead_air: bool,
    /// The item-use trigger fired this tick (frame trigger 6).
    item_fired: bool,
    /// 03system `pref/fmab`: the growth abilities' rows.
    pub fmab: growth::Fmab,
    /// obj+0x124 bit 1: an Aerial Dodge is available (set on leaving the
    /// ground, cleared by the dodge, a command or a hit).
    pub dodge_ready: bool,
    /// obj+0x124 bit 2: Square still held since Quick Run or Glide began.
    square_held: bool,
    /// obj+0xd70: invulnerability frames left (FUN_1403d7e40).
    pub invulnerable: f32,
    /// [rewrite design] A code mod's scale of the jump's height
    /// (`player_tune`, host API 1.16), High Jump's rows included; 1 is the
    /// game's own.
    pub jump_scale: f32,
    /// A no-gravity ANB range was active last tick (obj+0x120 bits 23 / 24).
    was_floating: bool,
    /// A ground attack whose root climbed off the floor: in the jump mode
    /// with its motion still playing (`Action::Attack` stays the action).
    lifted: bool,
    /// Sora's jump height as FUN_1403b5a40 reads it (High Jump's row height
    /// or the PRTY one), kept from the last tick for the hop cap.
    jump_reach_height: f32,
    /// The command lockout `obj+0xb94`: while above zero commands are refused
    /// even inside an ANB range 0 to 2 (FUN_1403ba070); it counts down only
    /// inside such a range and is cleared outside one (FUN_1403b4980).
    command_lock: f32,
    /// Quick Run's mode 0x10 state.
    pub quick_run: Option<growth::QuickRun>,
    /// The speed effect Quick Run started this tick: element 0x6c + the
    /// ability's level of Sora's own effects, for levels above 1
    /// (FUN_1403a96c0 / FUN_1403a9830 → FUN_1403b6670).
    pub quick_run_effect: Option<u16>,
    /// Gliding (modes 0x11 / 0x12): the row in use (obj+0x108).
    pub glide: Option<growth::Row>,
    /// obj+0xe0 with +0xec set: the take-off velocity of the last arc
    /// started by FUN_1403cbb00 (a glide restarts from it).
    launch_velocity: Option<[f32; 2]>,
    /// Wisdom Form's Attack is "Shoot" (0x16d): FUN_1403d6fc0 always
    /// allows its combo count.
    pub shoot: bool,
    /// The frame before this tick's step (they're equal while a blend holds).
    pub prior_frame: u32,
    /// FUN_1403c8a40's clock while a blend holds the frame; 0 when none does.
    pub blend_clock: f32,
    /// Motions queued after the current one (FUN_1403c8310): id and blend.
    pub queued: Vec<(u16, f32)>,
    /// A scripted motion started in the air keeps the airborne physics.
    scripted_air: bool,
    /// A script started JUMP (motion 3) on him, with this blend: the jump it
    /// asks for with it goes off at JUMP's take-off ([`Self::script_jump`]).
    script_leap: Option<f32>,
    /// A script put him back on the ground mode this tick (`obj_idle`): the
    /// captured motion that follows plays there, wherever he was caught.
    pub on_ground_mode: bool,
    /// The ledge hang (action 2), while it lasts.
    pub hang: Option<Hang>,
    /// An outside pull on the next tick's movement (a vacuum, FUN_1403f9130
    /// summed into the movement by FUN_1403b89a0 before collision); taken
    /// once.
    pub push: [f32; 3],
    /// The rewrite's move runner holds Sora's height: a created attack with
    /// an up or down push plays, from its first such push to its motion's
    /// end. A rising push then lifts a ground attack off the floor as a
    /// climbing root does, and gravity holds as under a no-gravity range.
    /// The game's own moves never set it. [rewrite design]
    pub move_hover: bool,
    /// A ride's own physics mode places him this tick (the carpet's mode
    /// 10, FUN_140422fd0's rider): the motion plays, but his move, gravity
    /// and the ground mode's walk-off (FUN_1403b9090) are the ride's. A
    /// capture on the rider (FUN_1403c6cc0) changes only his motion, so it
    /// plays on the carpet's place. [rewrite seam: the ride runs outside the
    /// controller]
    pub ride_held: bool,
    /// An object carries him (`obj_attach`, physics mode 3): the same, for
    /// one tick; the host says it again on each tick it places him.
    pub carried: bool,
    /// The ridden mesh's carry for the next tick (FUN_14040a0a0, the fourth
    /// argument of FUN_1403b9090): kept apart from the move and the push so
    /// that it joins the move after the floor projection and stays out of
    /// a walk-off's velocity; taken once.
    pub ride_carry: [f32; 3],
    /// The last solve stood the body on an object's mesh
    /// ([`World::last_floor_on_object`]): a still body there is solved
    /// every tick.
    pub(crate) on_object: bool,
    /// Lion Sora's dash numbers: set while the body is kind 7 (P_LK100),
    /// None otherwise.
    pub lion_tuning: Option<lion::Tuning>,
    /// `ACTION_LKDASH` / `ACTION_LKDASH_JUMP` in progress.
    pub lion: Option<lion::Dash>,
    /// Merman Sora's swim numbers: set while the body is `YS::LMPLAYER`;
    /// the player then swims ([`merman`]) instead of walking.
    pub merman_tuning: Option<merman::Tuning>,
    pub swim: merman::Swim,
    /// The Light Cycle's speeds: set while the body is `YS::TRPLAYER`; the
    /// player then rides ([`light_cycle`]).
    pub cycle_tuning: Option<light_cycle::Tuning>,
    pub cycle: light_cycle::Cycle,
}

/// A blow in flight: mode 4's velocity with the SSTM brakes it runs on, and
/// the time in the mode (obj+0x110).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Flight {
    blow: actor_physics::Blow,
    sstm: actor_physics::Sstm,
    time: f32,
}

/// A damaging hit as the reaction routine sees it (FUN_1403d2fe0).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hit {
    /// ATKP reaction after the patn override (dmg+0x26) and as authored
    /// (dmg+0x27).
    pub reaction: u8,
    pub original: u8,
    /// XZ unit vector from the attacker toward Sora.
    pub direction: [f32; 2],
    /// The sphere struck is a HIGH one (arg 0, 2..5).
    pub high: bool,
    /// ATKP KB1 / KB2.
    pub knockback: [i16; 2],
}

/// A cast waiting for its release tick (obj+0xda0).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CastState {
    start: magic::Start,
    magic_type: u8,
    level: u8,
    cost: u8,
    form: u8,
    /// Releases so far (a form's finisher can release several times, each
    /// running trigger 21 again) and the frame of the last one.
    volleys: u32,
    last_frame: Option<u32>,
}

/// A spell released this tick (FUN_1403c6150): MP is already spent.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Released {
    pub magic_type: u8,
    pub level: u8,
    /// The `magi` row and ATKP sub-table.
    pub row: usize,
    pub finisher: bool,
    pub airborne: bool,
    pub form: u8,
    /// Index of this release within the cast (0 for the first).
    pub volley: u32,
}

/// The variable-height jump (obj+0x120 bits 16–18). The jump command sets
/// `variable` (FUN_140422630 with its third argument, as FUN_1403d6fc0
/// passes for the Jump button); entering the jump mode moves it to
/// `held` (FUN_1403cbd30); each command pass turns `held` into `released`
/// once the button is up (FUN_1403d6fc0, request byte +4 bit 0 [I: the
/// "button held" bit, paired with bit 1 for the press]); the jump mode cuts
/// a released rise (FUN_1403cb680). Leaving the jump mode clears all three
/// (FUN_1403cb8a0).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct JumpCut {
    pub variable: bool,
    pub held: bool,
    pub released: bool,
}

/// Guard recoil knock strength (DAT_140585efc).
pub const GUARD_KNOCK: f32 = 200.;
/// Horizontal speed cap kept when walking off a ledge (reported by the map
/// collision trace of FUN_1403b4780 / FUN_1403b9090).
pub const WALK_OFF_SPEED: f32 = 8.;

/// What changed during one tick, for logging and presentation.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Step {
    pub started: Option<Action>,
    pub landed: bool,
}

/// Motion blend, in ticks, when an action's motion starts: locomotion and
/// the fall motion blend over 8 (`DAT_140623bac`: FUN_140422520,
/// FUN_1403cb610); jump (FUN_140422630), land (FUN_1403cb940), attacks
/// (FUN_1403d78d0), damage (FUN_1403d43b0), guard (FUN_1403a9c70) and its
/// recoil (FUN_1403d61d0) start with blend 0.
pub fn blend_for(action: Action) -> f32 {
    match action {
        Action::Idle | Action::Walk | Action::Run | Action::Fall => actor_physics::MOTION_BLEND,
        _ => 0.,
    }
}

fn wrap_angle(a: f32) -> f32 {
    let tau = std::f32::consts::TAU;
    (a + std::f32::consts::PI).rem_euclid(tau) - std::f32::consts::PI
}

impl Player {
    /// The actor at a place, idle: the motion, combo and physics start
    /// over; the build, gauges and kit state stay (the duel's arena starts).
    pub fn place(&mut self, position: Vec3, yaw: f32) {
        let fresh = Self::new(position, yaw);
        self.position = fresh.position;
        self.yaw = fresh.yaw;
        self.vertical_speed = fresh.vertical_speed;
        self.arc = fresh.arc;
        self.air_velocity = fresh.air_velocity;
        self.pending_jump = fresh.pending_jump;
        self.jump_cut = fresh.jump_cut;
        self.head_bump = fresh.head_bump;
        self.action = fresh.action;
        self.frame = fresh.frame;
        self.blend = fresh.blend;
        self.combo = fresh.combo;
        self.knock = fresh.knock;
        self.flight = fresh.flight;
        self.dead_air = fresh.dead_air;
        self.hang = None;
    }

    pub fn new(position: Vec3, yaw: f32) -> Self {
        Self {
            position,
            yaw,
            vertical_speed: 0.,
            arc: actor_physics::Arc::default(),
            air_velocity: [0.; 2],
            sampler: actor_physics::Sampler::default(),
            gambler: None,
            card_hovered: false,
            pending_jump: None,
            jump_cut: JumpCut::default(),
            head_bump: false,
            ceiling_stop: 0.,
            action: Action::Idle,
            frame: 0,
            prior_frame: 0,
            blend_clock: 0.,
            armed: false,
            battle_flag: false,
            weapon: party_motion::WeaponDraw::default(),
            played_variant: 2,
            played_armed: false,
            blend: 0.,
            combo: ptya::Combo::default(),
            blocked_records: Vec::new(),
            sequences: Vec::new(),
            combo_records: Vec::new(),
            connected: false,
            abilities: abilities::Abilities::default(),
            mp_charging: false,
            mp: magic::Mp::new(100),
            drive: drive::Gauge::new(3),
            cast: None,
            released: None,
            knock: None,
            flight: None,
            dead_air: false,
            item_fired: false,
            fmab: growth::Fmab::default(),
            dodge_ready: false,
            square_held: false,
            invulnerable: 0.,
            jump_scale: 1.,
            was_floating: false,
            lifted: false,
            jump_reach_height: 0.,
            command_lock: 0.,
            quick_run: None,
            quick_run_effect: None,
            glide: None,
            launch_velocity: None,
            shoot: false,
            queued: Vec::new(),
            scripted_air: false,
            script_leap: None,
            on_ground_mode: false,
            hang: None,
            push: [0.; 3],
            move_hover: false,
            ride_held: false,
            carried: false,
            ride_carry: [0.; 3],
            on_object: false,
            lion_tuning: None,
            lion: None,
            merman_tuning: None,
            swim: merman::Swim::default(),
            cycle_tuning: None,
            cycle: light_cycle::Cycle::default(),
        }
    }

    /// BDX trap 1,11 (FUN_1403c86a0): play `motion` now with `blend`;
    /// clears the queue. Motion 0 is the idle and 4 the fall.
    pub fn play_motion(&mut self, motion: u16, blend: f32, clips: &Clips) -> bool {
        self.queued.clear();
        self.start_motion_id(motion, blend, clips)
    }

    fn start_motion_id(&mut self, motion: u16, blend: f32, clips: &Clips) -> bool {
        let air = self.in_air();
        let action = match motion {
            0 if !air => Action::Idle,
            0 | 4 => Action::Fall,
            m if clips.scripted_clip(m).is_some() => Action::Scripted(m),
            _ => return false,
        };
        if action == Action::Fall && !matches!(self.action, Action::Fall) {
            self.arc = actor_physics::Arc::fall(self.position[1], 0.);
            self.sampler.reset();
        }
        self.scripted_air = air;
        self.pending_jump = None;
        self.cast = None;
        self.action = action;
        self.frame = 0;
        self.lifted = false;
        self.blend = blend;
        self.begin_blend();
        self.arm();
        true
    }

    /// BDX trap 1,13 (FUN_1403c8310): play `motion` after the current one.
    pub fn queue_motion(&mut self, motion: u16, blend: f32) {
        self.queued.push((motion, blend));
    }

    /// FUN_140401680: a growth family's level (0 = none).
    pub fn growth_level(&self, family: usize) -> u8 {
        self.abilities.growth[family]
    }

    fn growth_row(&self, family: usize) -> Option<growth::Row> {
        match self.growth_level(family) {
            0 => None,
            l => self.fmab.row(l).copied(),
        }
    }

    fn start(&mut self, action: Action, step: &mut Step) {
        self.action = action;
        self.frame = 0;
        self.lifted = false;
        self.blend = blend_for(action);
        self.begin_blend();
        step.started = Some(action);
    }

    pub fn clip<'a>(&self, clips: &'a Clips) -> &'a Clip {
        match (self.action, self.armed) {
            (Action::Idle, true) => &clips.idle,
            (Action::Walk, true) => &clips.walk,
            (Action::Run, true) => &clips.run,
            (Action::Idle, false) => &clips.field_idle,
            (Action::Walk, false) if self.weapon.shown => &clips.lowered_walk,
            (Action::Run, false) if self.weapon.shown => &clips.lowered_run,
            (Action::Walk, false) => &clips.field_walk,
            (Action::Run, false) => &clips.field_run,
            (Action::LoweredWalk, _) => &clips.lowered_walk,
            (Action::LoweredRun, _) => &clips.lowered_run,
            (Action::StanceSwitch, _) => self.stance_switch(clips).unwrap_or(&clips.field_idle),
            (Action::Jump, _) => &clips.jump,
            (Action::Fall, _) => &clips.fall,
            (Action::Land, _) => &clips.land,
            (Action::Attack(i) | Action::AirAttack(i), _) => &clips.attacks[i].clip,
            (Action::Cast(i) | Action::AirCast(i), _) => &clips.spells[i].clip,
            (Action::Hurt(i), _) => &clips.hurt[i],
            (Action::Guard, _) => clips.guard.as_ref().unwrap_or(&clips.idle),
            (Action::GuardRecoil, _) => clips.guard_recoil.as_ref().unwrap_or(&clips.idle),
            (Action::WallRecoil, _) => clips.wall_recoil.as_ref().unwrap_or(&clips.idle),
            (Action::Item, _) => clips.item.as_ref().unwrap_or(&clips.idle),
            (Action::Drive, _) => clips.drive.as_ref().unwrap_or(&clips.idle),
            (Action::DriveIn, _) => clips.drive_in.as_ref().unwrap_or(&clips.idle),
            (Action::HighJump, _) => clips
                .growth_clip(growth::motion::HIGH_JUMP)
                .map_or(&clips.jump, |g| &g.1),
            (Action::Growth(m), _) => clips.growth_clip(m).map_or(&clips.idle, |g| &g.1),
            (Action::Scripted(m), _) => clips.scripted_clip(m).map_or(&clips.idle, |g| &g.1),
        }
    }

    /// Root-motion translation for the current attack frame, model space.
    pub fn root_offset(&self, clips: &Clips) -> Vec3 {
        let root = match self.action {
            Action::Attack(i) | Action::AirAttack(i) => &clips.attacks[i].root,
            Action::Cast(i) | Action::AirCast(i) => &clips.spells[i].root,
            Action::Growth(growth::motion::DODGE_ROLL) => {
                match clips.growth_clip(growth::motion::DODGE_ROLL) {
                    Some(g) => &g.2,
                    None => return [0.; 3],
                }
            }
            Action::Scripted(m) => match clips.scripted_clip(m) {
                Some(g) => &g.2,
                None => return [0.; 3],
            },
            _ => return [0.; 3],
        };
        root.get(self.motion_frame(clips) as usize)
            .copied()
            .unwrap_or([0.; 3])
    }

    fn arm(&mut self) {
        self.armed = true;
    }

    /// A room's objects are made anew: the field stance, the weapon hidden
    /// (FUN_1403ef750), its idle next.
    pub fn room_loaded(&mut self) {
        self.armed = false;
        self.weapon = party_motion::WeaponDraw::default();
        self.played_variant = 2;
        self.played_armed = false;
    }

    /// The pose table's key for what plays now.
    pub fn pose_key(&self) -> (Action, bool) {
        match (self.action, self.armed, self.weapon.shown) {
            (Action::Walk, false, true) => (Action::LoweredWalk, false),
            (Action::Run, false, true) => (Action::LoweredRun, false),
            (action, armed, _) => (action, armed),
        }
    }

    /// The motion 6 of the stance, when the set has it.
    fn stance_switch<'a>(&self, clips: &'a Clips) -> Option<&'a Clip> {
        if self.armed {
            clips.draw.as_ref()
        } else {
            clips.put_away.as_ref()
        }
    }

    /// In the jump/fall mode: airborne actions once any pending jump has
    /// taken off.
    pub fn in_air(&self) -> bool {
        match self.action {
            Action::Hurt(hurt::DEAD) => self.dead_air,
            Action::Scripted(_) => self.scripted_air,
            Action::Attack(_) if self.lifted => true,
            // The lion's dash motions share ids with the growth motions
            // (202 is Sora's Aerial Dodge); the dash is on the ground.
            Action::Growth(_) if self.lion.is_some_and(|l| !l.air) => false,
            a => a.airborne() && self.pending_jump.is_none(),
        }
    }

    /// An ANB range 0, 1 or 2 covers the current motion frame.
    fn actionable(&self, clips: &Clips) -> bool {
        Clip::within(&self.clip(clips).actionable, self.motion_frame(clips))
    }

    /// Motion range 41 holds now (obj+0x18c bit 31): the stick moves the
    /// player but does not turn him.
    fn stick_held(&self, clips: &Clips) -> bool {
        Clip::within(&self.clip(clips).stick_move, self.motion_frame(clips))
    }

    /// FUN_1403b89a0 → FUN_1403b7ca0: this tick's change of the motion's
    /// root (obj+0x254), turned by the facing and added to the mode's
    /// displacement in every mode, airborne ones included. Attacks and
    /// casts only; the other motions with root motion add it in their own
    /// branch.
    fn root_delta(&self, clips: &Clips) -> Vec3 {
        let (clip, root) = match self.action {
            Action::Attack(i) | Action::AirAttack(i) => {
                (&clips.attacks[i].clip, &clips.attacks[i].root)
            }
            Action::Cast(i) | Action::AirCast(i) => (&clips.spells[i].clip, &clips.spells[i].root),
            _ => return [0.; 3],
        };
        let at = |f: u32| root.get(clip.held_frame(f) as usize).copied();
        let (Some(now), Some(before)) = (at(self.frame), at(self.prior_frame)) else {
            return [0.; 3];
        };
        let (s, c) = self.yaw.sin_cos();
        let (dx, dz) = (now[0] - before[0], now[2] - before[2]);
        [dx * c + dz * s, now[1] - before[1], -dx * s + dz * c]
    }

    /// Range triggers 0x10..=0x13 on the current frame as bits 0..=3: the
    /// motion's script window bits (ctl+0x154) that
    /// `trap_obj_motion_check_range` reads (FUN_14042d1e0); bit 4 range
    /// 0x15 (+0x18c bit 18, which holds a thread hooked to him).
    pub fn script_ranges(&self, clips: &Clips) -> u8 {
        let frame = self.motion_frame(clips);
        self.clip(clips)
            .windows
            .iter()
            .filter(|w| (16..=19).contains(&w.2) || w.2 == 21)
            .filter(|w| (w.0..=w.1).contains(&frame))
            .fold(0, |bits, w| bits | 1 << (w.2 - 16).min(4))
    }

    /// Motion range 13 on the current frame (+0x18c bit 15): an object
    /// attached to him with flag bit 0 stays only while it holds
    /// (FUN_1403b4980). M_EX770's robot rides his captures 253-256 on it.
    pub fn holds_attached(&self, clips: &Clips) -> bool {
        let frame = self.motion_frame(clips);
        self.clip(clips)
            .windows
            .iter()
            .any(|w| w.2 == 13 && (w.0..=w.1).contains(&frame))
    }

    /// Motion range 20 (FUN_14040d810 case 0x14): a command offered on the
    /// manager's record 1 each tick the range holds (M_EX770's capture 254
    /// holds Sparkle Ray, command 28).
    pub fn offered_command(&self, clips: &Clips) -> Option<u16> {
        let frame = self.motion_frame(clips);
        self.clip(clips)
            .windows
            .iter()
            .find(|w| w.2 == 20 && (w.0..=w.1).contains(&frame))
            .map(|w| w.3 as u16)
    }

    /// FUN_1403c8a40: a blend longer than 2 ticks sets the clock to 2 and holds
    /// the new motion where it starts until the clock reaches the blend.
    fn begin_blend(&mut self) {
        self.blend_clock = if self.blend > 2. { 2. } else { 0. };
    }

    /// FUN_1403c6740 for the frame: the first step from 0 jumps to 2, and a
    /// finished blend continues from where it held.
    fn advance_frame(&mut self) {
        self.prior_frame = self.frame;
        if self.blend_clock > 0. && self.blend > 2. {
            self.blend_clock += 1.;
            if self.blend_clock >= self.blend {
                self.blend_clock = 0.;
            }
            return;
        }
        self.blend_clock = 0.;
        self.frame = if self.frame == 0 {
            2
        } else {
            self.frame.saturating_add(1)
        };
    }

    /// This tick's step of the frame went past `frame`.
    pub fn passed(&self, frame: u32) -> bool {
        self.prior_frame < frame && frame <= self.frame
    }

    /// Motion frame to sample for the current action.
    pub fn motion_frame(&self, clips: &Clips) -> u32 {
        let clip = self.clip(clips);
        match self.action {
            Action::Idle | Action::Walk | Action::Run | Action::Jump | Action::Fall => {
                clip.looped_frame(self.frame)
            }
            Action::Growth(m)
                if (growth::motion::GLIDE..=growth::motion::GLIDE_STAND).contains(&m) =>
            {
                clip.looped_frame(self.frame)
            }
            // The Aerial Dodge loops from FrameReturn until FALL takes over
            // near the apex (FUN_1403c6740 wraps every motion there); the
            // lion's ground dash shares the id.
            Action::Growth(growth::motion::AERIAL_DODGE) if self.lion.is_none() => {
                clip.looped_frame(self.frame)
            }
            // With nothing queued a script's motion keeps looping from its
            // return frame [I: the ANB loop field].
            Action::Scripted(_) if self.queued.is_empty() => clip.looped_frame(self.frame),
            // The blow and DEAD motions hold their loop span until the
            // flight or the revive ends them.
            Action::Hurt(i) if hurt::BLOW.contains(&i) || i == hurt::DEAD => {
                clip.looped_frame(self.frame)
            }
            _ => clip.held_frame(self.frame),
        }
    }

    /// The motion has played to its last frame (a one-shot motion holds
    /// there; the looping ones never do).
    pub fn motion_played_out(&self, clips: &Clips) -> bool {
        !matches!(
            self.action,
            Action::Idle | Action::Walk | Action::Run | Action::Jump | Action::Fall
        ) && self.frame >= self.clip(clips).end
    }

    /// The current motion id (obj+0x180) as far as the controller knows it.
    pub fn motion_id(&self, clips: &Clips) -> u16 {
        match self.action {
            Action::Attack(i) | Action::AirAttack(i) => clips.records[i].motion,
            Action::Cast(i) | Action::AirCast(i) => clips.spells[i].motion,
            Action::Idle => 0,
            Action::Walk | Action::LoweredWalk => 1,
            Action::Run | Action::LoweredRun => 2,
            Action::StanceSwitch => party_motion::STANCE_SWITCH,
            Action::Jump => 3,
            Action::Fall => 4,
            Action::Land => 5,
            Action::Hurt(i) => HURT_MOTIONS[i.min(HURT_MOTIONS.len() - 1)],
            Action::Guard => 173,
            Action::GuardRecoil => 42,
            Action::WallRecoil => WALL_RECOIL_GROUND,
            Action::Item => 9,
            Action::Drive => 0x34,
            Action::DriveIn => 0x35,
            Action::HighJump => growth::motion::HIGH_JUMP,
            Action::Growth(m) | Action::Scripted(m) => m,
        }
    }
}

/// Room collision triangles split into walkable floors and walls.
pub struct TriangleWorld {
    floors: Vec<[Vec3; 3]>,
    walls: Vec<[Vec3; 3]>,
}

impl TriangleWorld {
    /// Every floor and wall triangle (scene coordinates).
    pub fn triangles(&self) -> impl Iterator<Item = &[Vec3; 3]> {
        self.floors.iter().chain(&self.walls)
    }

    /// The first point where a triangle crosses the segment `from`..`to`
    /// (both faces count).
    pub fn segment_hit(&self, from: Vec3, to: Vec3) -> Option<Vec3> {
        let sub = |a: Vec3, b: Vec3| [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
        let cross = |a: Vec3, b: Vec3| {
            [
                a[1] * b[2] - a[2] * b[1],
                a[2] * b[0] - a[0] * b[2],
                a[0] * b[1] - a[1] * b[0],
            ]
        };
        let dot = |a: Vec3, b: Vec3| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
        let d = sub(to, from);
        let mut best: Option<f32> = None;
        for t in self.triangles() {
            // Möller–Trumbore.
            let (e1, e2) = (sub(t[1], t[0]), sub(t[2], t[0]));
            let p = cross(d, e2);
            let det = dot(e1, p);
            if det.abs() < 1e-9 {
                continue;
            }
            let inv = 1. / det;
            let s = sub(from, t[0]);
            let u = dot(s, p) * inv;
            if !(0. ..=1.).contains(&u) {
                continue;
            }
            let q = cross(s, e1);
            let v = dot(d, q) * inv;
            if v < 0. || u + v > 1. {
                continue;
            }
            let k = dot(e2, q) * inv;
            if (0. ..=1.).contains(&k) && best.is_none_or(|b| k < b) {
                best = Some(k);
            }
        }
        best.map(|k| [from[0] + d[0] * k, from[1] + d[1] * k, from[2] + d[2] * k])
    }

    /// Triangles whose upward normal component is at least `min_floor_y`
    /// (after normalizing) are floors when `stand` is set; steeper ones are
    /// walls when `collide` is set. Winding is ignored because the selected
    /// collision data is not oriented here.
    pub fn new(
        triangles: impl IntoIterator<Item = ([Vec3; 3], bool, bool)>,
        min_floor_y: f32,
    ) -> Self {
        let mut floors = Vec::new();
        let mut walls = Vec::new();
        for (t, stand, collide) in triangles {
            let u = sub(t[1], t[0]);
            let v = sub(t[2], t[0]);
            let n = cross(u, v);
            let length = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
            if length.is_nan() || length <= 1e-6 || t.iter().flatten().any(|c| !c.is_finite()) {
                continue;
            }
            if (n[1] / length).abs() >= min_floor_y {
                if stand {
                    floors.push(t);
                }
            } else if collide {
                walls.push(t);
            }
        }
        Self { floors, walls }
    }
    pub fn counts(&self) -> (usize, usize) {
        (self.floors.len(), self.walls.len())
    }

    /// The wall triangles (the KH3 ruleset looks for poles among them).
    pub fn walls(&self) -> &[[Vec3; 3]] {
        &self.walls
    }
}

fn sub(a: Vec3, b: Vec3) -> Vec3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn cross(a: Vec3, b: Vec3) -> Vec3 {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

/// Height of triangle `t` at (x, z), if the point lies inside its XZ shadow.
fn height_at(t: &[Vec3; 3], x: f32, z: f32) -> Option<f32> {
    let [a, b, c] = t;
    let d = (b[2] - c[2]) * (a[0] - c[0]) + (c[0] - b[0]) * (a[2] - c[2]);
    if d.abs() < 1e-9 {
        return None;
    }
    let w0 = ((b[2] - c[2]) * (x - c[0]) + (c[0] - b[0]) * (z - c[2])) / d;
    let w1 = ((c[2] - a[2]) * (x - c[0]) + (a[0] - c[0]) * (z - c[2])) / d;
    let w2 = 1. - w0 - w1;
    let e = -1e-4;
    (w0 >= e && w1 >= e && w2 >= e).then(|| w0 * a[1] + w1 * b[1] + w2 * c[1])
}

fn closest_on_segment(p: [f32; 2], a: [f32; 2], b: [f32; 2]) -> [f32; 2] {
    let ab = [b[0] - a[0], b[1] - a[1]];
    let len = ab[0] * ab[0] + ab[1] * ab[1];
    let t = if len > 0. {
        (((p[0] - a[0]) * ab[0] + (p[1] - a[1]) * ab[1]) / len).clamp(0., 1.)
    } else {
        0.
    };
    [a[0] + ab[0] * t, a[1] + ab[1] * t]
}

impl World for TriangleWorld {
    fn floor(&self, x: f32, z: f32, top: f32) -> Option<f32> {
        self.floors
            .iter()
            .filter_map(|t| height_at(t, x, z))
            .filter(|&h| h <= top + 1e-3)
            .reduce(f32::max)
    }

    fn resolve_walls(&self, position: [f32; 2], radius: f32, low: f32, high: f32) -> [f32; 2] {
        let mut p = position;
        // A few relaxation passes let the body slide along corners.
        for _ in 0..4 {
            let mut pushed = false;
            for t in &self.walls {
                let (lo, hi) = t
                    .iter()
                    .fold((f32::MAX, f32::MIN), |(l, h), v| (l.min(v[1]), h.max(v[1])));
                if hi <= low || lo >= high {
                    continue;
                }
                for (a, b) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])] {
                    let q = closest_on_segment(p, [a[0], a[2]], [b[0], b[2]]);
                    let d = [p[0] - q[0], p[1] - q[1]];
                    let distance = d[0].hypot(d[1]);
                    if distance < radius && distance > 1e-5 {
                        let push = (radius - distance) / distance;
                        p = [p[0] + d[0] * push, p[1] + d[1] * push];
                        pushed = true;
                    }
                }
            }
            if !pushed {
                break;
            }
        }
        p
    }
}

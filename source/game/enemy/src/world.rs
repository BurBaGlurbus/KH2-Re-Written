//! The engine objects scripts act on, and the machinery that runs them.
//!
//! A [`World`] owns every script-driven object ([`Object`]) and the engine
//! state they share (random generator, frame time, the player). A trap runs
//! with a [`Ctx`]: the object whose script called it plus the world.

use crate::act;
use crate::env::Env;
use crate::script::{self, Callback, Exit, Fault, Host, Instance, Memory, Slot, Thread};
use crate::sysobj::Sysobj;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

pub type ObjId = u32;

/// The scripts' shared random generator (DAT_1407535c0): an LCG with
/// multiplier 0x10dcd, initial value 1.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Lcg(pub u32);

impl Default for Lcg {
    fn default() -> Self {
        Lcg(1)
    }
}

impl Lcg {
    pub fn step(&mut self) -> u32 {
        self.0 = self.0.wrapping_mul(0x10dcd);
        self.0
    }
}

/// A script-driven object: engine body plus script.
pub struct Object {
    pub id: ObjId,
    pub sys: Sysobj,
    pub acts: act::Manager,
    pub script: ScriptSpace,
    /// Callbacks traps queued for the interpreter to run (see [`Host::take_callbacks`]).
    pub pending: Vec<Callback>,
    /// The kn::Friend controller of a summon (FUN_1401b06e0).
    pub friend: Option<Box<crate::friend::Friend>>,
    /// Detached threads of this object's program (see [`SideThread`]).
    pub threads: Vec<SideThread>,
    /// It belongs to another world's host and is in this one's list only for
    /// searches and handle lookups: nothing here runs it.
    pub lent: bool,
    /// FUN_1403b44d0 has not run yet: OBJ_INIT waits for the first update.
    pub init_pending: bool,
}

/// A detached thread of an object's own program that shares its work
/// area: `magic_start_thread` (FUN_1403c5ec0 links it into the list the
/// task FUN_1403c5520/FUN_1403c55f0 steps once per frame) or `obj_hook`
/// (FUN_1403d76d0 stores it in the hooked object's +0xd48, whose update
/// FUN_1403d7280 steps it). A thread whose code returns is unlinked.
pub struct SideThread {
    /// The handle the trap returned.
    pub handle: u32,
    pub thread: Thread,
    /// The object it is hooked to (`obj_hook`), which holds the handle in
    /// its [`crate::sysobj::Sysobj::hook`]; `None` for a magic thread.
    pub hooked: Option<ObjId>,
}

impl Object {
    /// An object with an empty script (tests and tools).
    pub fn bare(id: ObjId) -> Self {
        Self {
            id,
            sys: Sysobj::bare(),
            acts: act::Manager::default(),
            pending: Vec::new(),
            friend: None,
            threads: Vec::new(),
            lent: false,
            init_pending: false,
            script: ScriptSpace {
                instance: Instance::placeholder(),
                stack_bytes: 0,
                temp_bytes: 0,
                main: None,
                main_ended: false,
                act_thread: None,
                act_generation: 0,
                faults: Vec::new(),
            },
        }
    }
}

/// The object's script instance and its threads.
pub struct ScriptSpace {
    pub instance: Instance,
    pub stack_bytes: u32,
    pub temp_bytes: u32,
    /// The persistent main thread (OBJ_MAIN) and whether it has ended.
    pub main: Option<Thread>,
    pub main_ended: bool,
    /// The running act thread.
    pub act_thread: Option<Thread>,
    /// Counts act thread replacements, so a run can tell its thread was
    /// discarded while it executed.
    pub act_generation: u32,
    /// Faults the interpreter reported (`pc` of the thread, fault), newest last.
    pub faults: Vec<(i32, Fault)>,
}

/// Side effects the presentation layer or other systems must carry out.
#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    EffectStart {
        object: ObjId,
        effect: i32,
        arguments: [i32; 2],
        handle: u32,
        /// Where the script placed it (`obj_effect_start_pos`); otherwise it
        /// follows the object.
        position: Option<[f32; 3]>,
        /// Bound to the object (`obj_effect_start_bind`).
        bound: bool,
        /// The object it is bound to when that is not the caller.
        other: Option<ObjId>,
    },
    /// A presentation request this build does not play (lights, screen fades,
    /// camera shots, command overrides): the trap's name and its operand words.
    Presentation {
        name: &'static str,
        words: [u32; 3],
    },
    /// A call into a subsystem this crate does not own (the camera, the
    /// screen, the mission HUD, sound, the party): the trap's name with its
    /// operands decoded as far as the executable does before it hands them
    /// on. Objects are resolved; `words` are the trap's argument words in
    /// order (floats as their bits); `vector` is the vector operand a trap
    /// takes, in the engine's +Y-up frame.
    Service {
        name: &'static str,
        object: Option<ObjId>,
        other: Option<ObjId>,
        words: [u32; 8],
        vector: Option<[f32; 4]>,
    },
    ScatterPrize {
        object: ObjId,
        count: i32,
    },
    /// A command on an effect handle: the first operand slots, and the vector
    /// the first one points at when it is readable.
    EffectCommand {
        /// The table 0 trap index (38 position, 41 direction, 51 kill ...).
        trap: u16,
        handle: u32,
        words: [u32; 2],
        vector: Option<[f32; 3]>,
    },
    /// A motion event whose engine routine another subsystem owns (sound,
    /// effects, camera, physics modes).
    MotionEvent {
        object: ObjId,
        range: bool,
        kind: u8,
        params: Vec<u16>,
    },
    /// Frame event 1: an effect or sound with this id started.
    MotionEffect {
        object: ObjId,
        id: u16,
        handle: u32,
    },
    EffectDeadBlock {
        object: ObjId,
        handle: u32,
    },
    /// `obj_hook` (FUN_14042ca20): an action thread of the program bound to
    /// an object, which the host runs (`magic_start_thread`'s threads are on
    /// [`World::magic`]).
    MagicStart {
        object: ObjId,
        id: i32,
        arguments: [i32; 4],
        handle: u32,
        /// Started by `obj_hook`: bound to the object, which holds the
        /// thread and stops it when it starts another or calls
        /// `obj_hook_stop`. Then `other` is the second object it names.
        hook: bool,
        other: Option<ObjId>,
    },
    /// A magic thread the object held ended (`obj_hook_stop`, or a new hook
    /// replaced it).
    MagicStop {
        handle: u32,
    },
    /// `attack_strike`: a script applied an attack to a target directly.
    AttackStrike {
        /// The attack's handle and its slot in [`World::attacks`].
        attack: u32,
        slot: usize,
        /// The object struck (Sora is [`PLAYER_OBJECT`]); `None` when the
        /// script's AI object named nothing.
        target: Option<ObjId>,
        arguments: [i32; 2],
        /// The attack as it struck (a script may free it in the same tick):
        /// its ATKP id and sub index, serial and owner.
        param: [i32; 2],
        serial: u64,
        owner: Option<ObjId>,
        /// The whole attack as it struck, from `attack_strike`: a script may
        /// free it in its next line (Beast's Castle's living door throws
        /// Sora out so), and the strike is the engine's there and then.
        given: Option<Box<crate::attack::Attack>>,
        /// Where the strike comes from when its maker names a point (a
        /// Stitch shot's view origin, FUN_1401b8250), for its direction.
        from: Option<[f32; 3]>,
    },
    /// `obj_dead`: the object finished dying and is removed.
    ObjectDead {
        object: ObjId,
    },
    /// `obj_play_se`: the object plays a sound effect where it is.
    Sound {
        object: ObjId,
        id: i32,
        position: [f32; 3],
        /// `obj_play_se_loop` (6:70): the request's handle (FUN_1401de150's
        /// +0x14), which the script keeps to fade the sound with 6:71.
        /// `None` for `obj_play_se`, whose handle is dropped.
        handle: Option<u32>,
    },
    /// `obj_motion_capture`: `victim` plays motion `motion` of `captor`'s
    /// model, blending in over `blend` ticks.
    MotionCapture {
        captor: ObjId,
        victim: ObjId,
        motion: i32,
        blend: f32,
    },
    /// `obj_voice`: the object plays a voice line.
    Voice {
        object: ObjId,
        id: i32,
        arg: i32,
    },
    /// FUN_1403aabe0: an event signal posted to the mission and map scripts
    /// (trigger 10 with `code` and `argument`) and the area's signal table.
    /// Code 4 is a boss's death with its entry id (FUN_1403f8c60).
    Signal {
        code: i32,
        argument: i32,
    },
    /// A service the executable provides that this build does not translate yet.
    Unsupported(&'static str),
}

/// A battle sheet (`btlobj_set_sheet`, FUN_140411350 -> FUN_1403c0280 ->
/// FUN_1403c2240): an ENMP row's HP pools and damage terms at the battle's
/// level.
#[derive(Clone, Debug, PartialEq)]
pub struct Sheet {
    pub stats: player::combat::TargetStats,
    /// Pools 1.. (pool 0 is `stats.max_hp`).
    pub pools: Vec<crate::sysobj::Pool>,
    pub attacker: player::combat::AttackerStats,
}

/// The host side of `btlobj_set_sheet`: it holds the ENMP and LVPM tables
/// and the area's battle level this crate does not.
pub trait SheetSource: Send + Sync {
    /// The sheet of ENMP row `id` (the executable falls back to row 69 when
    /// the id is absent, FUN_1403ebf30).
    fn sheet(&self, id: i32) -> Option<Sheet>;
}

/// A shout waiting for the frame's shout job (`act_shout`).
#[derive(Clone, Debug, PartialEq)]
pub struct Shout {
    pub name: Vec<u8>,
    pub shouter: ObjId,
    /// 0 or less: delivered at once; otherwise each receiver waits a random
    /// share of this many ticks.
    pub delay: f32,
}

/// DAT_142a23d50 holds 64 shouts.
pub const SHOUT_QUEUE: usize = 64;

/// The `teamwork_alloc` blocks (DAT_142ae75d0, FUN_1403f6df0): zeroed blocks by
/// key, the same for every object of the engine's list.
#[derive(Debug, Default)]
pub struct Teamwork {
    pub keys: HashMap<i32, u32>,
    pub words: Vec<u32>,
    pub medals: Medals,
    pub presents: Presents,
    /// Signals waiting on an object's HP (the list at DAT_142a112b8).
    pub reserved: Vec<ReservedSignal>,
    /// The floor a script set on the player's HP (1:231 on his sheet, pool
    /// 0), which the host's damage honours: TT14_MS109 holds Roxas there
    /// and ends on reaching it.
    pub player_floor: Option<i32>,
    /// The mission's gauges (mission +0x250 + 0x48 n) and the signals their
    /// ends and its counts' ends raised, for the host to post.
    pub gauges: Vec<Gauge>,
    pub gauge_signals: Vec<(i32, i32)>,
    /// The mission's three counts (`YS::MISSION_COUNT`, mission +0x160 +
    /// 0x50 n) and its combo counter (`YS::COMBOCOUNTER`, +0x370).
    pub counts: [Count; 3],
    pub combo: Combo,
    /// The mission's timer (`YS::MISSION_TIMER`, mission +0x128) and the
    /// game clock it starts (DAT_140abb850..868, FUN_1401571b0).
    pub timer: Timer,
    /// The mission's stopwatch (`YS::MISSION_WATCH`, mission +0x328).
    pub watch: Watch,
    /// The world work (DAT_142ae7cc8, FUN_1403f7d80) scripts reach through
    /// `trap_worldwork_get`: it outlives a mission, so a Coliseum cup carries
    /// its score (+4), best combo (+0xc), kills (+0x10) and double-score
    /// rounds (+0x14) from round to round.
    pub world_work: [u32; WORLD_WORK_WORDS],
    /// The mission's life (DAT_142a0ff68 and its +4 bits), which gates the
    /// table-4 natives.
    pub life: MissionLife,
    /// Warning sounds the widgets asked for (FUN_1401de0c0, bank 0) and the
    /// scripts' system sounds (0:65, FUN_1401df790 category 2), for the
    /// host to play.
    pub sounds: Vec<i32>,
    /// The save's munny (+0x2440) as the host last handed it over, for the
    /// sheet natives 1:261 and 1:280.
    pub munny: u32,
    /// A new munny total a script made (1:280), for the host to keep.
    pub munny_set: Option<u32>,
    /// The running mission's name (the mission object's +0x40), which
    /// `mission_add_gauge` matches (FUN_140433750).
    pub mission_name: String,
}

/// The munny cap FUN_140302470 holds the save to.
pub const MUNNY_CAP: u32 = 999_999;

/// The mission object's existence and its +4 bits as the table-4 natives
/// see them. Most natives act only while a mission exists
/// (FUN_1403a3b50); those that change a count, the combo counter, a gauge
/// or the timer also want it not ended (FUN_1403a39f0: +4 bit 2 clear).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MissionLife {
    /// DAT_142a0ff68 is set: a mission is loaded.
    pub exists: bool,
    /// +4 bit 2: an end sequence ran (FUN_1403a41e0, FUN_1403a3800, the
    /// exit FUN_1404334f0 all set bits 2 and 4).
    pub ended: bool,
    /// +4 bit 4, which `trap_mission_return` clears again (FUN_1403a3ec0).
    pub ending: bool,
    /// +4 bit 0: the widgets are up (FUN_1403fc080 sets it, FUN_1403fc0f0
    /// clears it).
    pub widgets_up: bool,
    /// +4 bit 1: `trap_mission_deactivate2d` came before the widgets went
    /// up, so the mission's first step (FUN_1403a35c0 state 0) leaves them
    /// down.
    pub widgets_held: bool,
}

impl MissionLife {
    pub fn running(&self) -> bool {
        self.exists && !self.ended
    }
}

/// Words of the world work this crate keeps. [U] The executable's block is
/// larger; the Coliseum's scripts use +4 to +0x14 and the cup's start clears
/// up to +0x1b (FUN_1403e68f0).
pub const WORLD_WORK_WORDS: usize = 8;

/// A mission count (`YS::MISSION_COUNT`): a record of kind 5 (FUN_1403fc210
/// -> FUN_1403fc150) gives its first value, maximum and warning level.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Count {
    /// +0x18 bit 0: a record made it (vtable +8, FUN_1403fa0d0). The
    /// natives act only on a defined count.
    pub defined: bool,
    /// +0x1c is the record's number (not -1) and +0x18 bit 2 was set when
    /// the mission's widgets went up (FUN_1403fc080): only then do its ends
    /// raise signals.
    pub shown: bool,
    /// +0x18 bit 4 (`trap_mission_disable_count`, FUN_1403fa070).
    pub disabled: bool,
    /// +0x20, +0x24, +0x28.
    pub first: i32,
    pub max: i32,
    pub warning: i32,
    /// +0x34: the sound the warning plays as it comes on
    /// (`trap_mission_set_warning_se`; 0 from the record, none).
    pub warning_se: i32,
    /// +0x38.
    pub value: i32,
    /// +0x18 bit 3.
    pub warned: bool,
}

/// The combo counter (`YS::COMBOCOUNTER`, FUN_1403fa610): a record of kind 7
/// gives its first value, maximum and warning level (vtable +0x30 is the
/// count's, FUN_1403fa440). Each `trap_mission_add_combo_counter` sets how
/// long it holds; when that runs out it drops back to 0 (FUN_1403fa820).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Combo {
    /// +0x18 bit 0 (a record made it), bit 2 (shown).
    pub defined: bool,
    pub shown: bool,
    /// +0x20, +0x24, +0x28. The warning level is the record to beat: a
    /// new best above it becomes the level (FUN_1403fa790).
    pub first: i32,
    pub max: i32,
    pub warning: i32,
    /// +0x34 (`trap_mission_set_combo_counter_warning_se`).
    pub warning_se: i32,
    /// +0x38, +0x50 (the best of the mission), +0x54 (frames left).
    pub value: i32,
    pub best: i32,
    pub hold: f32,
    /// +0x18 bit 3.
    pub warned: bool,
}

/// The mission timer: a record of kind 4 (FUN_1403fc290) gives its first
/// value, maximum and warning level in seconds. Shown (FUN_1403f9ec0), it
/// starts the game clock: with a first value of 1 or more it counts down
/// from it (FUN_140157140), else it counts up to the maximum (FUN_140157170,
/// none when 0). Either end raises 0x4a once (FUN_1401571b0).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Timer {
    /// +0x18 bit 0: a record made it; bit 2 shown; bit 4 disabled.
    pub defined: bool,
    pub shown: bool,
    pub disabled: bool,
    pub first: i32,
    pub max: i32,
    pub warning: i32,
    /// DAT_140abb868: counting down.
    pub down: bool,
    /// DAT_140abb85c: the limit in frames.
    pub limit: i32,
    /// Frames the clock has run (DAT_140abb850 − DAT_140abb858).
    pub elapsed: i32,
    /// DAT_140abb864 == 2: running.
    pub running: bool,
    /// DAT_140abb854 bit 1 (`trap_mission_pause_timer`).
    pub paused: bool,
    /// DAT_140abb860: what the readout shows (frames).
    pub shown_frames: i32,
    /// +0x18 bit 3: the readout's warning look (`trap_mission_warning_timer`,
    /// FUN_1403fa560). [O] The timer's warning sound (+0x34) is 0 from its
    /// record and no native sets it, so the warning is silent.
    pub warned: bool,
    /// How many times the warning slot has asked the clock's readout for
    /// its warning look (FUN_1403fa560 -> FUN_14017aef0, on every call,
    /// whatever bit 3 holds). The readout takes the look when this moves.
    pub warn_looks: u32,
}

/// The clock's time-up signal (FUN_1401571b0).
pub const TIME_UP: i32 = 0x4a;

/// The count-up clock stops here (0x34bbf frames, an hour less a frame).
const CLOCK_CAP: i32 = 0x34bbf;

impl Timer {
    /// FUN_1403f9ec0's start of the clock, the pause bit cleared.
    pub fn start(&mut self) {
        self.shown = true;
        self.down = self.first >= 1;
        self.limit = if self.down { self.first } else { self.max } * 60;
        self.elapsed = 0;
        self.running = true;
        self.paused = false;
        self.shown_frames = if self.down { self.limit } else { 0 };
    }

    /// `trap_mission_restart_timer` (FUN_1404335a0 -> FUN_1403fa5d0): the
    /// clock starts again, counting down from `first` seconds when that is
    /// above 0, else up to the maximum; below 0 `first` is the maximum. A
    /// timer not shown is shown first (vtable +0x10, FUN_1403f9ec0).
    pub fn restart(&mut self, first: i32) {
        if !self.shown {
            self.start();
        }
        let first = if first < 0 { self.max } else { first };
        self.down = first > 0;
        self.limit = if self.down { first } else { self.max } * 60;
        self.shown_frames = if self.down { self.limit } else { 0 };
        // FUN_140157190 restarts the count, FUN_140157110(2) clears the
        // pause bit.
        self.elapsed = 0;
        self.running = true;
        self.paused = false;
    }

    /// FUN_1401571b0, one frame: true when the clock ran out now.
    pub fn tick(&mut self) -> bool {
        if !self.running || self.paused {
            return false;
        }
        self.elapsed += 1;
        if self.down {
            let left = self.limit - self.elapsed;
            if left < 1 {
                self.shown_frames = 0;
                self.running = false;
                return true;
            }
            self.shown_frames = left;
        } else if self.elapsed > CLOCK_CAP {
            self.shown_frames = CLOCK_CAP;
        } else if self.limit > 0 && self.limit <= self.elapsed {
            self.shown_frames = self.limit;
            self.running = false;
            return true;
        } else {
            self.shown_frames = self.elapsed;
        }
        false
    }
}

/// The mission's stopwatch (`YS::MISSION_WATCH`, mission +0x328): a record
/// of kind 9 (FUN_1403a31a0 case 8 -> FUN_1403fc2b0 -> FUN_1403fc150) makes
/// it. Its show (FUN_1403fb100) hands a second dk::TIMER its value as a
/// fixed time (FUN_14017b660 -> FUN_14018d490: +0x1ea0 = the value, where
/// the mission timer's is -1, the game clock). The Twilight Town jobs and
/// the Mushroom XIII missions set it to the job's best time (score type 4)
/// and take it down when there is none.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Watch {
    /// +0x18 bit 0: a record made it (vtable +8, FUN_1403fb170).
    pub defined: bool,
    /// +0x18 bit 2 (FUN_1403f9d90).
    pub shown: bool,
    /// +0x18 bit 4 (`trap_mission_disable_watch`, FUN_1403fa070).
    pub disabled: bool,
    /// +0x40: the frames it shows (vtable +0x30, FUN_1403fb190: the
    /// record's first value; `trap_mission_set_watch`).
    pub value: i32,
}

/// Signals a count raises (FUN_1403fa230): 0xe when it falls to 0 and 0x7b
/// when it reaches its maximum.
pub const COUNT_EMPTY: i32 = 0xe;
pub const COUNT_FULL: i32 = 0x7b;

/// A mission gauge: a record of kind 6 (FUN_1403fc230) gives its first value,
/// its maximum and its warning level.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Gauge {
    pub index: u8,
    pub value: f32,
    pub max: i32,
    pub warning: i32,
    /// +0x20: the first value, which says which side of `warning` warns.
    pub first: i32,
    /// +0x18 bit 3: the warning is on (FUN_1403fa510 / FUN_1403fa200).
    /// [O] Its sound (+0x34) is 0 from the record and no native sets it.
    pub warned: bool,
    /// +0x18 bit 2: shown (FUN_1403f9e40, which also puts the value back
    /// to the first); only a shown gauge raises its ends' signals.
    pub shown: bool,
}

/// Signals a gauge raises (FUN_1403fa310): 0x88 when it runs out, 0x89
/// when it fills.
impl Teamwork {
    /// `trap_teamwork_alloc`'s store: the block of `bytes` under `key`, made
    /// zeroed when no one asked for it yet; whether it was new.
    pub fn block(&mut self, key: i32, bytes: u32) -> (u32, bool) {
        if let Some(&h) = self.keys.get(&key) {
            return (h, false);
        }
        let at = self.words.len() as u32 * 4;
        self.words
            .extend(std::iter::repeat_n(0, bytes.div_ceil(4).max(1) as usize));
        let handle = TEAMWORK_HANDLES + at;
        self.keys.insert(key, handle);
        (handle, true)
    }

    /// The word at byte `offset` of the block under `key` (made as
    /// [`Teamwork::block`] makes it), for a host that stands in for a script
    /// sharing it (the final ride's vehicle, B_EX270_SIDECAR's `W0`).
    pub fn block_word(&mut self, key: i32, bytes: u32, offset: u32) -> Option<&mut u32> {
        let (handle, _) = self.block(key, bytes);
        let i = (handle.checked_sub(TEAMWORK_HANDLES)? + offset) / 4;
        self.words.get_mut(i as usize)
    }
}

pub const GAUGE_EMPTY: i32 = 0x88;
pub const GAUGE_FULL: i32 = 0x89;

/// Which side of a warning level warns (FUN_1403f9f20, and the ends of
/// FUN_1403fa310 / FUN_1403fa230): with a level above 0, at or below it for
/// a widget that starts above it, else at or above it. `None` without a
/// level: the warning stays as it is.
fn warning_side(warning: i32, first: i32, value: i32) -> Option<bool> {
    let on = if warning < first {
        value <= warning
    } else {
        warning <= value
    };
    (warning > 0).then_some(on)
}

/// A widget's warning coming on (vtable +0x20: FUN_1403fa4c0 for a count
/// or the combo counter, FUN_1403fa510 for a gauge, FUN_1403fa560 for the
/// timer): its readout takes the warning look, and a shown widget not
/// warned yet plays its warning sound when it has one.
fn warning_on(warned: &mut bool, shown: bool, sound: i32, sounds: &mut Vec<i32>) {
    if shown && !*warned && sound != 0 {
        sounds.push(sound);
    }
    *warned = true;
}

impl Teamwork {
    /// FUN_1403fbcb0 -> FUN_1403fa310: gauge `index` takes `value`, held
    /// within 0 and its maximum; running out raises 0x88 and filling 0x89,
    /// with the gauge's number, while it is shown. The warning comes on or
    /// goes off as the value crosses its level.
    pub fn set_gauge(&mut self, index: i32, value: f32) {
        let Some(g) = self.gauges.iter_mut().find(|g| i32::from(g.index) == index) else {
            return;
        };
        let max = g.max as f32;
        let before = g.value;
        let value = if value > 0. {
            if value >= max {
                if before < max && g.shown {
                    self.gauge_signals.push((GAUGE_FULL, index));
                }
                max
            } else {
                value
            }
        } else {
            if before > 0. && g.shown {
                self.gauge_signals.push((GAUGE_EMPTY, index));
            }
            0.
        };
        match warning_side(g.warning, g.first, value as i32) {
            Some(true) if !g.warned => warning_on(&mut g.warned, g.shown, 0, &mut self.sounds),
            Some(false) => g.warned = false,
            _ => {}
        }
        g.value = value;
    }

    /// 4:19 FUN_1404337a0 -> FUN_1403fa410: gauge `index` takes a first
    /// value, a maximum (when not 0; bit 30 is a flag, +0x18 bit 1 [U]) and
    /// a warning level. Its value stays.
    pub fn define_gauge(&mut self, index: i32, first: i32, max: u32, warning: i32) {
        let Some(g) = self.gauges.iter_mut().find(|g| i32::from(g.index) == index) else {
            return;
        };
        g.first = first;
        g.warning = warning;
        if max != 0 {
            g.max = (max & 0xbfff_ffff) as i32;
        }
    }

    /// FUN_1403fb690: how full the gauge is, 0 when there is none.
    pub fn gauge_ratio(&self, index: i32) -> f32 {
        self.gauges
            .iter()
            .find(|g| i32::from(g.index) == index && g.max != 0)
            .map_or(0., |g| g.value / g.max as f32)
    }

    /// FUN_1403fb6f0: the gauge's warning level over its maximum, 0 when
    /// there is none. [I] A maximum of 0 gives 0 here, where the
    /// executable's float division would not.
    pub fn gauge_warning_ratio(&self, index: i32) -> f32 {
        self.gauges
            .iter()
            .find(|g| i32::from(g.index) == index && g.max != 0)
            .map_or(0., |g| g.warning as f32 / g.max as f32)
    }

    /// 4:57 FUN_140433820: gauge `index`'s warning put on (vtable +0x20,
    /// whatever its state) or off (+0x28).
    pub fn warn_gauge(&mut self, index: i32, on: bool) {
        let Some(g) = self.gauges.iter_mut().find(|g| i32::from(g.index) == index) else {
            return;
        };
        if on {
            warning_on(&mut g.warned, g.shown, 0, &mut self.sounds);
        } else {
            g.warned = false;
        }
    }

    pub fn gauge(&self, index: i32) -> Option<Gauge> {
        self.gauges
            .iter()
            .copied()
            .find(|g| i32::from(g.index) == index)
    }

    fn count_mut(&mut self, index: i32) -> Option<&mut Count> {
        usize::try_from(index)
            .ok()
            .and_then(|i| self.counts.get_mut(i))
    }

    /// FUN_1403fa230: count `index` takes `value`, held within 0 and its
    /// maximum. Falling to 0 from above raises 0xe and reaching the maximum
    /// from below 0x7b, for a shown count, with the count's number (+0x1c)
    /// [I: the decompiler shows one argument; the Struggle scripts tell the
    /// player's full count (0) from the opponent's (1) by it]. The warning
    /// comes on (with its sound) or goes off as the value crosses its level.
    pub fn set_count(&mut self, index: i32, value: i32) {
        let Some(c) = usize::try_from(index)
            .ok()
            .and_then(|i| self.counts.get_mut(i))
        else {
            return;
        };
        let v = if value < c.max {
            if value < 1 {
                if c.value > 0 && c.shown {
                    self.gauge_signals.push((COUNT_EMPTY, index));
                }
                0
            } else {
                value
            }
        } else {
            if c.value < c.max && c.shown {
                self.gauge_signals.push((COUNT_FULL, index));
            }
            c.max
        };
        match warning_side(c.warning, c.first, v) {
            Some(true) if !c.warned => {
                warning_on(&mut c.warned, c.shown, c.warning_se, &mut self.sounds)
            }
            Some(false) => c.warned = false,
            _ => {}
        }
        c.value = v;
    }

    pub fn count(&self, index: i32) -> Option<Count> {
        usize::try_from(index)
            .ok()
            .and_then(|i| self.counts.get(i))
            .copied()
    }

    /// A count a record made (FUN_1403fa0d0 then vtable +0x30): the natives
    /// see only these.
    pub fn defined_count(&self, index: i32) -> Option<Count> {
        self.count(index).filter(|c| c.defined)
    }

    /// Vtable +0x30 (FUN_1403fa440): the first value (which the count
    /// takes), the maximum when not 0 (bit 30 is a flag, +0x18 bit 1 [U])
    /// and the warning level.
    pub fn define_count(&mut self, index: i32, first: i32, max: u32, warning: i32) {
        let Some(c) = self.count_mut(index) else {
            return;
        };
        c.first = first;
        c.warning = warning;
        if max != 0 {
            c.max = (max & 0xbfff_ffff) as i32;
        }
        c.value = first;
    }

    /// 4:50 FUN_140433720: a defined count's warning put on when it is off
    /// (vtable +0x20, FUN_1403fa4c0); 4:58 FUN_140433730: put off when on
    /// (+0x28, FUN_1403fa1d0).
    pub fn warn_count(&mut self, index: i32, on: bool) {
        let Some(c) = usize::try_from(index)
            .ok()
            .and_then(|i| self.counts.get_mut(i))
            .filter(|c| c.defined)
        else {
            return;
        };
        if on && !c.warned {
            warning_on(&mut c.warned, c.shown, c.warning_se, &mut self.sounds);
        } else if !on && c.warned {
            c.warned = false;
        }
    }

    /// 4:46 FUN_140433700: a defined count's warning sound.
    pub fn set_count_warning_se(&mut self, index: i32, sound: i32) {
        if let Some(c) = self.count_mut(index).filter(|c| c.defined) {
            c.warning_se = sound;
        }
    }

    /// 4:48 FUN_140433710: one decimal digit of a defined count (`place` 0
    /// is the ones) becomes `digit`, through FUN_1403fa230 like any other
    /// change.
    pub fn set_count_digit(&mut self, index: i32, place: i32, digit: i32) {
        let Some(c) = self.count(index).filter(|c| c.defined) else {
            return;
        };
        let scale = (0..place.max(0)).fold(1i32, |s, _| s.wrapping_mul(10));
        if scale == 0 {
            return;
        }
        let now = (c.value / scale) % 10;
        let value = c.value.wrapping_add((digit - now).wrapping_mul(scale));
        self.set_count(index, value);
    }

    /// The combo counter's warning check on its best (FUN_1403f9f20): on
    /// when the best reaches the level; its +0x28 slot (FUN_1403fa880) does
    /// nothing, so a warning that is on stays on.
    fn combo_best(&mut self, best: i32) {
        let c = &mut self.combo;
        if best <= c.best {
            return;
        }
        c.best = best;
        if warning_side(c.warning, c.first, best) == Some(true) && !c.warned {
            warning_on(&mut c.warned, c.shown, c.warning_se, &mut self.sounds);
        }
        if c.warning != 0 && c.warning < c.best {
            c.warning = c.best;
        }
    }

    /// FUN_1403fa790: the combo grows by `n` within 0 and its maximum,
    /// keeps its best and holds for `hold` frames. A new best checks the
    /// warning and raises the warning level to it (the record to beat).
    /// [I] The warning check reads the new best: the decompiler shows no
    /// second argument for FUN_1403f9f20 here, where FUN_1403fa8b0 passes
    /// the new best.
    pub fn add_combo(&mut self, n: i32, hold: f32) {
        let c = &mut self.combo;
        let v = c.value + n;
        c.value = if v < c.max { v.max(0) } else { c.max };
        let value = c.value;
        self.combo_best(value);
        self.combo.hold = hold;
    }

    /// 4:43 FUN_1403fa8b0: the combo counter's best is at least `best`.
    pub fn set_max_combo(&mut self, best: i32) {
        self.combo_best(best);
    }

    /// Vtable +0x30 (FUN_1403fa440, as a count's): 4:51 and the kind-7
    /// record.
    pub fn define_combo(&mut self, first: i32, max: u32, warning: i32) {
        let c = &mut self.combo;
        c.first = first;
        c.warning = warning;
        if max != 0 {
            c.max = (max & 0xbfff_ffff) as i32;
        }
        c.value = first;
    }

    /// FUN_1403fa860 (4:27) and the end of FUN_1403fa820: the combo is back
    /// to 0 (its maximum when that is below), its hold and warning off.
    pub fn reset_combo(&mut self) {
        let c = &mut self.combo;
        c.hold = 0.;
        c.value = c.max.min(0);
        c.warned = false;
    }

    /// 4:52 FUN_1404338d0: the combo counter's warning put on when off.
    pub fn warn_combo(&mut self) {
        let c = &mut self.combo;
        if c.defined && !c.warned {
            warning_on(&mut c.warned, c.shown, c.warning_se, &mut self.sounds);
        }
    }

    /// FUN_1403fa820, every frame: the hold runs down by the frame time and
    /// at its end the combo is back to 0 (its maximum when that is below).
    pub fn combo_tick(&mut self, frame_time: f32) {
        let c = &mut self.combo;
        if c.hold > 0. {
            c.hold -= frame_time;
            if c.hold <= 0. {
                self.reset_combo();
            }
        }
    }

    /// 4:47 FUN_140433630: the timer's warning (vtable +0x20, FUN_1403fa560,
    /// whatever its state; silent, see [`Timer::warned`]).
    pub fn warn_timer(&mut self, index: i32) {
        let t = &mut self.timer;
        if index == 0 && t.defined {
            t.warn_looks = t.warn_looks.wrapping_add(1);
            warning_on(&mut t.warned, t.shown, 0, &mut self.sounds);
        }
    }

    /// FUN_1403fc080: every widget a record made and not disabled is shown
    /// (vtable +0x10): the timer starts its clock (FUN_1403f9ec0), a gauge
    /// goes back to its first value (FUN_1403f9e40), the counts, the watch
    /// and the combo counter only show. The widgets are then up.
    pub fn show_widgets(&mut self) {
        let t = &mut self.timer;
        if t.defined && !t.disabled {
            t.start();
        }
        for c in self.counts.iter_mut().filter(|c| c.defined && !c.disabled) {
            c.shown = true;
        }
        for g in &mut self.gauges {
            g.shown = true;
            g.value = g.first as f32;
        }
        let w = &mut self.watch;
        if w.defined && !w.disabled {
            w.shown = true;
        }
        if self.combo.defined {
            self.combo.shown = true;
        }
        self.life.widgets_up = true;
    }

    /// FUN_1403fc0f0: every widget is taken down (vtable +0x18); the timer's
    /// also pauses the clock (FUN_1403f9fe0 -> FUN_140157130(2)).
    pub fn hide_widgets(&mut self) {
        let t = &mut self.timer;
        if t.defined {
            t.shown = false;
            t.paused = true;
        }
        for c in &mut self.counts {
            c.shown = false;
        }
        for g in &mut self.gauges {
            g.shown = false;
        }
        self.watch.shown = false;
        self.combo.shown = false;
        self.life.widgets_up = false;
    }

    /// 4:14 FUN_1403fb1c0: with a mission, widgets already up come down
    /// first, then all go up again.
    pub fn activate_widgets(&mut self) {
        if !self.life.exists {
            return;
        }
        if self.life.widgets_up {
            self.hide_widgets();
        }
        self.show_widgets();
    }

    /// 4:15 FUN_1403fb4d0: with a mission, widgets that are up come down;
    /// otherwise they are held down from the mission's first step.
    pub fn deactivate_widgets(&mut self) {
        if !self.life.exists {
            return;
        }
        if self.life.widgets_up {
            self.hide_widgets();
        } else {
            self.life.widgets_held = true;
        }
    }

    /// The end sequences (FUN_1403a41e0, FUN_1403a3800, FUN_1404334f0): +4
    /// bits 2 and 4 and the clock stopped (FUN_140157060). The widgets'
    /// natives that want a running mission do nothing from here on.
    pub fn end_mission(&mut self) {
        if !self.life.exists {
            return;
        }
        self.life.ended = true;
        self.life.ending = true;
        self.timer.running = false;
    }
}

/// A signal `signal_reserve_min_hp` holds back (FUN_1403ab150) until its object's
/// HP is down to its floor (FUN_1403aaf30, kind 1).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ReservedSignal {
    pub object: ObjId,
    pub code: i32,
    pub argument: i32,
}

/// Halloween Town's presents on Sora: the leader's +0xd20 (FUN_1403f8770
/// adds one when he takes a present box) and the blows he took this tick,
/// each of which drops one (FUN_1403d2fe0 case 4 -> FUN_1403f8310) when the
/// host next lands the boxes.
#[derive(Debug, Default)]
pub struct Presents {
    pub player: i32,
    pub blows: u32,
}

/// The medals out in the room (FUN_14040b5a0's prize list) and Sora's count.
#[derive(Debug, Default)]
pub struct Medals {
    pub prizes: Vec<Medal>,
    pub player: i32,
}

/// A medal falling or flying (FUN_14040c1f0) to an object.
#[derive(Clone, Copy, Debug)]
pub struct Medal {
    pub orb: player::enemy_prizes::Orb,
    pub target: Option<ObjId>,
    /// A given-back medal's landing (x, z): it is only shown, its count
    /// having already moved (FUN_14040bb00 / FUN_14040b930).
    pub back: Option<[f32; 2]>,
}

/// A light a script made (`light_create`, FUN_1403f6f80): a 0x28-byte block
/// of the executable's light pool. The host draws what these say.
#[derive(Clone, Debug, PartialEq)]
pub struct Light {
    /// +0: the light's kind (the argument of `light_create`).
    pub kind: i32,
    /// +8: the fade, starting at full (1.0).
    pub fade: crate::sysobj::Fade,
    /// +0x10: flag bits (`light_set_flag`).
    pub flags: Vec<u32>,
    /// +0x14..+0x17: r, g, b and a (0x80 after `light_set_color`).
    pub color: [u8; 4],
    /// +0x18..+0x24: fog near, far, min and max.
    pub fog: [f32; 4],
}

/// FUN_1403f7040's tint: each kind-0 light with flag bit 1 scales the
/// scene colour (0x80 = 1.0) toward its own by its fade, channel by
/// channel (`c * (byte((own - 0x80) * fade) + 0x80) >> 7`); the result goes
/// to FUN_1401626f0, which multiplies the map's light and fog colours and
/// the map effects by it. [U] A faded-out light is freed there
/// (FUN_1403f7580); here it only stops tinting.
pub fn scene_tint(lights: &[Option<Light>]) -> [u8; 3] {
    let mut c = [0x80u32; 3];
    for l in lights.iter().flatten() {
        let on = l.flags.first().is_some_and(|w| w & 2 != 0);
        if l.kind != 0 || !on || l.fade.value == 0. {
            continue;
        }
        for (ch, &own) in c.iter_mut().zip(&l.color) {
            let own = ((f32::from(own) - 128.) * l.fade.value) as i32 as u8;
            *ch = ((*ch & 0xff) * u32::from(own.wrapping_add(0x80))) >> 7;
        }
    }
    c.map(|v| (v & 0xff) as u8)
}

/// Light handles are 16 bytes apart from here.
pub const LIGHT_HANDLES: u32 = script::EXTERN_SEGMENT + 0x0800_0000;

/// A vacuum a script made (`vacuum_create`, FUN_1403f8f20): a pull toward a
/// point. The host applies the pull; scripts shape it.
#[derive(Clone, Debug, PartialEq)]
pub struct Vacuum {
    /// +0: the point it pulls toward.
    pub position: [f32; 4],
    /// +0x10: flag bits (`vacuum_set_flag`).
    pub flags: u32,
    /// +0x14: the effective range (`vacuum_set_effective_range`).
    pub effective_range: f32,
    /// +0x18..+0x20: three values the constructor fills with its argument
    /// and `vacuum_set` 2:81 replaces.
    pub at_18: [f32; 3],
    /// +0x24, +0x28 (100.0 at creation) and +0x2c (0.01 at creation), set by
    /// 2:82 to 2:84.
    pub at_24: f32,
    pub at_28: f32,
    pub at_2c: f32,
}

/// Vacuum handles are 16 bytes apart from here.
pub const VACUUM_HANDLES: u32 = script::EXTERN_SEGMENT + 0x0900_0000;
/// The message windows `message_open` (1:32) makes: one handle each, in
/// order (the window is the host's).
pub const MESSAGE_HANDLES: u32 = script::EXTERN_SEGMENT + 0x0c00_0000;
/// The pictures `obj_show_picture` (1:285) starts: one handle each, in order
/// (the layout task is the host's).
pub const PICTURE_HANDLES: u32 = script::EXTERN_SEGMENT + 0x0d00_0000;

/// FUN_1403f9130 (summed into an object's movement by FUN_1403b89a0): the
/// pull of every vacuum on an object at `position` of objentry type
/// `object_type` (0 for the leader) and weight `weight`, for one tick of
/// `frame_time`. A vacuum whose flags name the type, or that is out of its
/// effective range (0: everywhere), skips it; the strength is the weight
/// over 100 times +0x18 clamped to [+0x1c, +0x20], scaled by the distance
/// past +0x28 times +0x2c clamped to [-1, 1]; +0x24 adds a sideways swirl.
/// [I] The swirl turns the direction a quarter turn about Y (FUN_1403b7680
/// with DAT_140623ab0); no installed fight checked uses it.
pub fn vacuum_pull(
    vacuums: &[Option<Vacuum>],
    position: [f32; 3],
    object_type: u32,
    weight: f32,
    frame_time: f32,
) -> [f32; 3] {
    let mut acc = [0f32; 3];
    for v in vacuums.iter().flatten() {
        if object_type < 32 && v.flags & 1 << object_type != 0 {
            continue;
        }
        let d = [v.position[0] - position[0], 0., v.position[2] - position[2]];
        let len = d[0].hypot(d[2]);
        if v.effective_range != 0. && len >= v.effective_range {
            continue;
        }
        let e = if len > 0. {
            [d[0] / len, 0., d[2] / len]
        } else {
            [0.; 3]
        };
        let [s, lo, hi] = v.at_18;
        let raw = weight / 100. * s;
        let k1 = if lo <= raw {
            if raw <= hi { raw } else { hi }
        } else {
            lo
        };
        let k2 = ((len - v.at_28) * v.at_2c).clamp(-1., 1.);
        for k in 0..3 {
            acc[k] += e[k] * k1 * k2;
        }
        if v.at_24 != 0. {
            let side = [e[2], 0., -e[0]];
            for k in 0..3 {
                acc[k] += side[k] * v.at_24;
            }
        }
    }
    acc.map(|c| c * frame_time)
}

/// Bits of the executable's global status word (DAT_142a11400) that scripts
/// set and read.
pub mod status {
    /// `status_secure_mode_start` / `_end`.
    pub const SECURE_MODE: u32 = 1 << 1;
    /// `status_close_pete_curtain` / `_open_pete_curtain`.
    pub const PETE_CURTAIN: u32 = 1 << 20;
    /// `status_no_leave`: enemies may not leave.
    pub const NO_LEAVE: u32 = 1 << 2;
    /// `status_prize_drain_start` / `_end`.
    pub const PRIZE_DRAIN: u32 = 1 << 3;
    /// `status_force_leave_start` / `_end`: every enemy leaves.
    pub const FORCE_LEAVE: u32 = 1 << 7;
    /// `status_peterpan_prize_drain_start` / `_end`.
    pub const PETERPAN_PRIZE_DRAIN: u32 = 1 << 11;
    /// `status_hide_shadow` / `status_show_shadow`.
    pub const HIDE_SHADOW: u32 = 1 << 12;
    /// `status_no_gameover` (FUN_140430920): bit 17, which the player
    /// code reads as the special battle mode.
    pub const NO_GAMEOVER: u32 = 1 << 17;
}

/// A place record (world, room, door, then the map, battle and event
/// programs), as the executable keeps the current one at 0x140717008.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Place {
    pub world: u8,
    pub area: u8,
    pub entrance: u8,
    pub programs: [i16; 3],
}

/// The game's progress flags (DAT_1409ab5c0..) as the host last handed them
/// over, and the flags scripts set since (0:14 FUN_14041db40 ->
/// FUN_14039afc0), for the host to set with their scripts.
static PROGRESS: std::sync::Mutex<(Vec<u32>, Vec<u32>)> =
    std::sync::Mutex::new((Vec::new(), Vec::new()));

/// FUN_14039a980's word and bit: 8 words a world (`flag >> 10`).
fn progress_word(flag: u32) -> (usize, u32) {
    let world = (flag as i32 >> 10).max(0) as usize;
    (
        world * 8 + ((flag & 0x3ff) >> 5) as usize,
        1 << (flag & 0x1f),
    )
}

/// The control-off bits (DAT_142a171e8, one per object type; 8 words): set
/// and cleared by FUN_1403bf2c0 / FUN_1403bf2e0, which `func_obj_control_off`
/// / `_on` reach from every script world, and emptied at an area's start
/// (FUN_1403bf810 from FUN_14039ca10). One store for the whole game, like the
/// executable's array.
static CONTROL_OFF: std::sync::Mutex<[u32; 8]> = std::sync::Mutex::new([0; 8]);

/// Whether control bit `index` is off (FUN_1403bfa40's first term: Sora's
/// own index is 0, FUN_1403b5dc0 answering 0 for the player class).
pub fn control_off_test(index: u32) -> bool {
    CONTROL_OFF.lock().is_ok_and(|c| {
        c.get((index >> 5) as usize)
            .is_some_and(|w| w >> (index & 31) & 1 != 0)
    })
}

/// Sora's +0x124 as the scripts left it (`obj_set_flag` / `obj_reset_flag`
/// 32..63 on him), for the host: bit 21 shuts his follow gate
/// (FUN_1403bfa40).
static PLAYER_STATE_WORD: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

pub fn set_player_state_word(word: u32) {
    PLAYER_STATE_WORD.store(word, std::sync::atomic::Ordering::Relaxed);
}

/// Whether Sora's +0x124 bit `bit` is set by a script.
pub fn player_state_bit(bit: u32) -> bool {
    PLAYER_STATE_WORD.load(std::sync::atomic::Ordering::Relaxed) >> bit & 1 != 0
}

/// Sora's +0x120 bit 8, "cannot be damaged" (FUN_1403d3570): one object in
/// the original, so what one enemy's script sets on him every other sees.
/// The host sets it each tick from the scripts that hold him.
static PLAYER_SHIELDED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub fn set_player_shielded(on: bool) {
    PLAYER_SHIELDED.store(on, std::sync::atomic::Ordering::Relaxed);
}

/// Whether a script keeps Sora from harm now.
pub fn player_shielded() -> bool {
    PLAYER_SHIELDED.load(std::sync::atomic::Ordering::Relaxed)
}

/// FUN_1403bf2c0 / FUN_1403bf2e0 called by the engine itself (an event's
/// start and end, a talk's): control bit `index` off or back on.
pub fn set_control_off(index: u32, off: bool) {
    if let Ok(mut c) = CONTROL_OFF.lock()
        && let Some(word) = c.get_mut((index >> 5) as usize)
    {
        let bit = 1u32 << (index & 31);
        if off {
            *word |= bit;
        } else {
            *word &= !bit;
        }
    }
}

/// Bit 0x20 of the current event's record (`event_continue_control_off`,
/// 4:56): the event's end (FUN_1403acde0) skips turning control bits 0 and 1
/// back on. A new event's record starts without it.
static CONTINUE_CONTROL_OFF: std::sync::atomic::AtomicBool =
    std::sync::atomic::AtomicBool::new(false);

/// 4:56 from a script.
pub fn continue_control_off() {
    CONTINUE_CONTROL_OFF.store(true, std::sync::atomic::Ordering::Relaxed);
}

/// The current event's bit 0x20, taken: the host asks at an event's start
/// (a new record) and end.
pub fn take_continue_control_off() -> bool {
    CONTINUE_CONTROL_OFF.swap(false, std::sync::atomic::Ordering::Relaxed)
}

/// FUN_1403bf810: every control bit back on (an area starts).
pub fn clear_control_off() {
    if let Ok(mut c) = CONTROL_OFF.lock() {
        *c = [0; 8];
    }
    // A new area makes Sora anew: the scripts' state bits on him go.
    set_player_state_word(0);
    set_player_shielded(false);
}

/// The host hands the scripts the progress flags (every tick it keeps them).
pub fn set_progress_words(words: &[u32]) {
    if let Ok(mut p) = PROGRESS.lock() {
        p.0.clear();
        p.0.extend_from_slice(words);
    }
}

/// FUN_14039a980 on the handed-over flags (0xffff is never set).
pub fn progress_test(flag: u32) -> bool {
    if flag == 0xffff {
        return false;
    }
    let (w, bit) = progress_word(flag);
    PROGRESS
        .lock()
        .is_ok_and(|p| p.0.get(w).is_some_and(|v| v & bit != 0))
}

/// 0:14: the flag is set for the scripts at once and queued for the host.
pub fn progress_request(flag: u32) {
    if flag == 0xffff {
        return;
    }
    let (w, bit) = progress_word(flag);
    if let Ok(mut p) = PROGRESS.lock() {
        if p.0.len() <= w {
            p.0.resize(w + 1, 0);
        }
        p.0[w] |= bit;
        p.1.push(flag);
    }
}

/// Word `index` of the handed-over progress flags (0 past their end).
pub fn progress_word_value(index: usize) -> u32 {
    PROGRESS
        .lock()
        .map_or(0, |p| p.0.get(index).copied().unwrap_or(0))
}

/// The flags scripts set since the last call.
pub fn take_progress_requests() -> Vec<u32> {
    PROGRESS
        .lock()
        .map(|mut p| std::mem::take(&mut p.1))
        .unwrap_or_default()
}

/// The current place (0x140717008), which `area_battle_set` (FUN_14042e390)
/// and `area_entrance` (FUN_14042e3d0) answer. The host sets it when a place
/// becomes current.
static PLACE: std::sync::Mutex<Place> = std::sync::Mutex::new(Place {
    world: 0,
    area: 0,
    entrance: 0,
    programs: [0; 3],
});

/// `DAT_140717028`: the place a jump of kind 3 goes to (FUN_1403a46e0).
/// A door taken writes its target there (FUN_1403ffb40, [`set_next_place`]),
/// and so does `trap_area_set_next_entrance` (FUN_14042e500).
static NEXT_PLACE: std::sync::Mutex<Option<Place>> = std::sync::Mutex::new(None);

pub fn set_place(place: Place) {
    if let Ok(mut p) = PLACE.lock() {
        *p = place;
    }
}

/// DAT_142a11400 bit 17 as the mission's script left it: the exe keeps one
/// status word for every object, the rewrite one per script, so the host
/// copies the mission's here for the others' damage ([`battle_scale`]).
static NO_GAMEOVER_ON: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// `DAT_142a11418`, the prize ratio's base (f32 bits): 1.0 after
/// FUN_1403abab0, set by `status_set_prize_ratio` (1:249).
static PRIZE_RATIO: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0x3f80_0000);
/// The reaction command Sora's slot shows (controller +0xb40's command,
/// +0xb42), which `player_get_rc` (1:297) reads.
static SHOWN_RC: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

/// FUN_1403aba40's base: the prize ratio a script set.
pub fn prize_ratio() -> f32 {
    f32::from_bits(PRIZE_RATIO.load(std::sync::atomic::Ordering::Relaxed))
}

/// 1:249 FUN_1404308c0 stores the word as it is.
pub fn set_prize_ratio(bits: u32) {
    PRIZE_RATIO.store(bits, std::sync::atomic::Ordering::Relaxed);
}

/// FUN_1403abab0's part for the prize ratio: back to 1.0.
pub fn reset_prize_ratio() {
    set_prize_ratio(0x3f80_0000);
}

/// `trap_player_lockon` (1:321) asked for the player's lock-on: its mode
/// and the target's spawn serial (0 with none). The host takes it.
static PLAYER_LOCK: std::sync::Mutex<Option<(i32, u16)>> = std::sync::Mutex::new(None);

pub fn request_player_lock(mode: i32, serial: u16) {
    if let Ok(mut slot) = PLAYER_LOCK.lock() {
        *slot = Some((mode, serial));
    }
}

pub fn take_player_lock() -> Option<(i32, u16)> {
    PLAYER_LOCK.lock().ok().and_then(|mut slot| slot.take())
}

/// `func_area_activate_unit` (1:45) named these spawn sets (their first
/// four characters packed); the host activates them on its area.
static UNIT_ACTIVATIONS: std::sync::Mutex<Vec<u32>> = std::sync::Mutex::new(Vec::new());

pub fn request_unit_activation(name: u32) {
    if let Ok(mut list) = UNIT_ACTIVATIONS.lock() {
        list.push(name);
    }
}

pub fn take_unit_activations() -> Vec<u32> {
    UNIT_ACTIVATIONS
        .lock()
        .map(|mut list| std::mem::take(&mut *list))
        .unwrap_or_default()
}

/// Objects the host carries natively that scripts still find by their
/// entry part id (1:210): the field skateboards (`skateboard_room`). The host
/// lists them each tick: part id, position (engine space) and yaw.
static HOST_OBJECTS: std::sync::Mutex<Vec<(u16, crate::sysobj::Vec3, f32)>> =
    std::sync::Mutex::new(Vec::new());

pub fn set_host_objects(list: Vec<(u16, crate::sysobj::Vec3, f32)>) {
    if let Ok(mut slot) = HOST_OBJECTS.lock() {
        *slot = list;
    }
}

pub fn host_object(part: u16) -> Option<(crate::sysobj::Vec3, f32)> {
    HOST_OBJECTS
        .lock()
        .ok()?
        .iter()
        .find(|o| o.0 == part)
        .map(|&(_, at, yaw)| (at, yaw))
}

/// `obj_reaction_callback` (1:325) on a host object's stand-in: its part id
/// and the value (the command its trigger 11 carries out). The host takes
/// them.
static HOST_REACTIONS: std::sync::Mutex<Vec<(u16, i32)>> = std::sync::Mutex::new(Vec::new());

pub fn request_host_reaction(part: u16, value: i32) {
    if let Ok(mut list) = HOST_REACTIONS.lock() {
        list.push((part, value));
    }
}

pub fn take_host_reactions() -> Vec<(u16, i32)> {
    HOST_REACTIONS
        .lock()
        .map(|mut list| std::mem::take(&mut *list))
        .unwrap_or_default()
}

/// The host's shown reaction command, each tick.
pub fn set_shown_rc(command: u16) {
    SHOWN_RC.store(u32::from(command), std::sync::atomic::Ordering::Relaxed);
}

pub fn shown_rc() -> u16 {
    SHOWN_RC.load(std::sync::atomic::Ordering::Relaxed) as u16
}

pub fn set_no_gameover(on: bool) {
    NO_GAMEOVER_ON.store(on, std::sync::atomic::Ordering::Relaxed);
}

/// The special battle's damage scale (FUN_1403c12f0,
/// `player::combat::battle_scale`): the world work's +8 (FUN_1403f7d80)
/// plus 1 while `status_no_gameover` is on (`on`, or the mission's), else 1.
pub fn battle_scale(teamwork: &Mutex<Teamwork>, on: bool) -> i32 {
    if !on && !NO_GAMEOVER_ON.load(std::sync::atomic::Ordering::Relaxed) {
        return 1;
    }
    teamwork
        .lock()
        .map_or(1, |t| (t.world_work[2] as i32).wrapping_add(1))
}

pub fn place() -> Place {
    PLACE.lock().map(|p| *p).unwrap_or_default()
}

/// The current place's battle program (`DAT_14071700e`).
pub fn place_battle() -> i32 {
    i32::from(place().programs[1])
}

/// FUN_14042e500: the next place is the current one, one door on (the
/// door byte wraps as a byte does).
pub fn set_next_entrance() {
    let mut next = place();
    next.entrance = next.entrance.wrapping_add(1);
    if let Ok(mut p) = NEXT_PLACE.lock() {
        *p = Some(next);
    }
}

/// FUN_1403ffb40: a door taken stores its target, programs -1, before it
/// raises signal 1; a later jump of kind 3 goes back there.
pub fn set_next_place(place: Place) {
    if let Ok(mut p) = NEXT_PLACE.lock() {
        *p = Some(place);
    }
}

/// FUN_14042e560's return place for `entered`; None leaves the next place
/// as it was.
pub fn return_tr(entered: Place) -> Option<Place> {
    if entered.programs[0] as u16 >= 0x33 {
        return None;
    }
    let mut next = entered;
    if entered.world == 0x11 {
        let back = matches!((entered.area, entered.programs[2]), (5, 0x15) | (8, 0x16));
        next.entrance = if back { 0x37 } else { 0x32 };
    }
    Some(next)
}

pub fn next_place() -> Option<Place> {
    NEXT_PLACE.lock().ok().and_then(|p| *p)
}

/// An object search a script made (kept while `World::trace` is on).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SearchRecord {
    /// `entry`, `serial`, `part` or `unit_arg`.
    pub kind: &'static str,
    pub value: i32,
    /// The unit argument index (`unit_arg` only).
    pub index: i32,
    pub found: bool,
}

/// A request to make an object of an entry appear (`sysobj_appear`,
/// FUN_1403df930).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AppearRequest {
    /// The object entry id (the script's word, flag bits included).
    pub entry: u32,
    /// The object whose script asked.
    pub by: ObjId,
}

/// An object the host built for an [`AppearRequest`].
pub struct Appeared {
    /// The object script (BAR type 3 payload); `None` builds a bare object.
    pub payload: Option<Vec<u8>>,
    pub sys: Sysobj,
}

/// The host side of `sysobj_appear`: it owns the object table (entry ids,
/// models, scripts) this crate does not hold.
pub trait Spawner: Send + Sync {
    fn appear(&mut self, request: &AppearRequest) -> Option<Appeared>;
}

/// Everything shared between objects.
pub struct World {
    /// `DAT_140717480`: 1.0 at 60 fps and normal speed.
    pub frame_time: f32,
    pub rng: Lcg,
    pub objects: Vec<Option<Box<Object>>>,
    /// Static result cells traps hand scripts addresses of (the executable's
    /// per-trap `static` buffers); allocated on first use.
    statics: HashMap<(u16, u16, u16), u32>,
    static_words: Vec<u32>,
    /// Traps a script called that nothing implements yet.
    pub missing: Vec<(u16, u16)>,
    /// Entries `enemy_summon_entry` drew: objects of these the script makes
    /// are fighters of their own, which the host takes over.
    pub summoned: Vec<u32>,
    /// `DAT_142ae7d38`: the effect handle of the last dead boss's death
    /// effect (FUN_1403f8c60), which the clear overlay's base follows while
    /// it lives (FUN_140406a90 state 8).
    pub dead_boss_effect: Option<u32>,
    /// Sora's attackers (DAT_140ad6a30, at most 8, newest last), pushed by
    /// FUN_1401b56e0 mode 0 when he is hit and taken by the friend traps.
    pub player_attackers: Vec<ObjId>,
    /// Sora's attack notification (FUN_1401b56e0 mode 1).
    pub player_notify: crate::friend::PlayerNotify,
    /// Every trap called, newest last, when `trace` is on (development aid).
    pub trace: Option<Vec<(u16, u16)>>,
    /// Sora's last damage record as the host gives it: amount and the
    /// attack's type (`PLAYER_DAMAGE_RECORD`).
    pub player_damage: (i32, u8),
    /// Its attacker (the record's +0x10), when it is an object of the list.
    pub player_damage_attacker: Option<ObjId>,
    /// The object searches scripts made, when `trace` is on.
    pub searches: Vec<SearchRecord>,
    /// The act names scripts started or queued, when tracing.
    pub act_log: Option<Vec<String>>,
    pub events: Vec<Event>,
    /// Keep running when a script calls a trap with no translation (the call
    /// returns zero and is listed in `missing`). Development aid.
    pub tolerate_missing: bool,
    next_effect: u32,
    /// Copies of target records (`trap_target_dup`), by slot.
    pub target_dups: Vec<Option<crate::sysobj::Target>>,
    /// `teamwork_alloc` blocks by key; a host running several worlds as one
    /// list gives them all the same store.
    pub teamwork: Arc<Mutex<Teamwork>>,
    next_magic: u32,
    /// The global control-off bits (DAT_142a171e8).
    pub control_off: Vec<u32>,
    /// The stand-in traps reach when a script names Sora (see [`PLAYER_OBJECT`]).
    pub player_proxy: Option<Box<Object>>,
    /// The stand-in for the host's first party member, made the first time
    /// a script searches for its character ([`Env::partner`]); the host
    /// places it every tick.
    pub partner_proxy: Option<ObjId>,
    /// Stand-ins for the party members after the first (list entry, object),
    /// made when a script asks for one (`friend_get`); the host places them.
    pub member_proxies: Vec<(u32, ObjId)>,
    /// Stand-ins for the weapons (+0xd60 slots) of Sora and the partner
    /// stand-in, made when a script asks for one (`party_get_weapon`):
    /// owner, slot, object.
    pub weapon_proxies: Vec<(ObjId, i32, ObjId)>,
    /// The frames of each motion a script captures for Sora in which its
    /// range 13 holds (start, end; a negative end is the motion's own):
    /// his kit holds those motions, so the host hands their windows over.
    pub capture_holds: std::collections::HashMap<i32, Vec<(i16, i16)>>,
    /// The ticks left of the event an object camera made the current one
    /// (FUN_1403db2f0 -> FUN_1403ad2d0 sets DAT_142a11478), which
    /// `event_is_exec` reports.
    pub camera_event: Option<f32>,
    /// Objects that are in the engine's list but held outside `objects`
    /// for now: the one the host runs itself while the others tick, and the
    /// object whose `sysobj_appear` is running. Searches and handle lookups
    /// see them.
    pub held: Vec<Box<Object>>,
    /// The attack objects scripts created (`attack_new`), by slot.
    pub attacks: Vec<Option<crate::attack::Attack>>,
    /// `attack_new_combo_group`'s counter (DAT_142a24afc).
    pub combo_group: u32,
    /// Attack objects created so far (`Attack::serial`).
    pub attack_serial: u64,
    /// `status_set_lockon_ratio`: the lock-on ratio scripts last set.
    pub lockon_ratio: f32,
    /// How `sysobj_appear` makes objects (none: the script gets a null object).
    pub spawner: Option<Box<dyn Spawner>>,
    appear_depth: u32,
    /// The lights scripts made, by handle slot.
    pub lights: Vec<Option<Light>>,
    /// The vacuums scripts made, by handle slot.
    pub vacuums: Vec<Option<Vacuum>>,
    /// The message windows scripts opened (1:32), for their handles.
    pub messages_opened: u32,
    /// The pictures scripts showed (1:285), for their handles.
    pub pictures_shown: u32,
    /// `obj_motion_sync` (1:126, FUN_1403c8e90): (leader, follower) pairs.
    /// A follower's motion player sits on its leader's list (+0xd8 .. +0xe0,
    /// linked by +0xe8), and starts the motion its leader starts
    /// (FUN_1403c8cd0). `obj_motion_unsync` (1:236) takes it off.
    pub motion_syncs: Vec<(ObjId, ObjId)>,
    /// `obj_reaction_callback` (1:325): trigger 11 to run on these objects
    /// with these words ([`World::deliver_reaction_calls`]).
    pub reaction_calls: Vec<(ObjId, [Slot; 4])>,
    /// Stand-ins of host objects ([`host_object`]) by part id.
    pub host_proxies: Vec<(u16, ObjId)>,
    /// Duck Flare's flare pool (`flare_init`, DAT_142b59670).
    pub flares: Option<crate::traps::flare::Pool>,
    /// Trinity Limit's shot pool (`trinity_shot_init`, DAT_142b596d0).
    pub shots: Option<crate::traps::trinity::Pool>,
    /// The final Xemnas's crowd of lasers (`special_last_xemnus_laser_start`,
    /// DAT_142b59250); the host runs it every frame.
    pub laser: Option<crate::traps::laser::Crowd>,
    /// Static blocks of shot records a dropped pool left, to reuse.
    pub shots_freed: Vec<u32>,
    /// The saved flags (DAT_1409abcb0) and menu flags (DAT_1409abc40) scripts
    /// set: the room keeps them for the session.
    pub save_flags: Vec<u32>,
    pub menu_flags: Vec<u32>,
    /// The spawn serials `obj_history_mark` listed (DAT_142ae6690).
    pub history_marks: std::collections::BTreeSet<u16>,
    /// The shouts waiting for the frame's shout job.
    pub shouts: Vec<Shout>,
    /// Shouts of the other worlds of the host's list, for the same job.
    pub heard: Vec<Shout>,
    /// This world's shouts the job handed on, for the host to pass to the
    /// other worlds of its list.
    pub sent: Vec<Shout>,
    /// The host runs several worlds as one engine list: an object not lent to
    /// this one at the moment is elsewhere, not a bad handle.
    pub in_list: bool,
    /// What a handle to an object not here reaches (see [`World::in_list`]).
    pub absent: Option<Box<Object>>,
    /// Makes the id of each object `sysobj_appear` builds, for a host whose
    /// worlds share a list; `None` numbers them in this world.
    pub make_id: Option<fn() -> ObjId>,
    /// The engine's own random generator (DAT_140783ca0), which the shout
    /// delay draws from; the scripts' generator is [`World::rng`].
    pub engine_rng: Lcg,
    /// The hit mark's two vectors (DAT_14074c0d8 / DAT_14074c0e8), engine
    /// frame: where the hit spark goes, and a second point.
    pub hit_mark: [[f32; 4]; 2],
    /// DAT_142a11400 bits scripts set (see [`status`]).
    pub status: u32,
    /// `command_cage_on` / `_off` (FUN_1403ab690 / FUN_1403ab4a0): the
    /// battle state DAT_142a11404 is held at 2, which FUN_1403ab4a0 leaves
    /// alone, until the cage is off (HB16_MS404B/C on their edge zone).
    pub command_cage: bool,
    /// `unit_enable` / `unit_disable` calls in order: (spawn point id,
    /// enabled). The host applies them to its area's point table
    /// (FUN_140431000 / FUN_140430ff0 clear or set bit 0 of the first
    /// spawn object whose point id matches, DAT_142ae8134 + 0x58 * i).
    pub unit_requests: Vec<(u32, bool)>,
    /// `obj_levelup_unit` calls in order: the unit (+0x9e8, the spawn
    /// object's index) of the calling object. The host steps the unit's
    /// wave (`::area::Area::level_up`).
    pub unit_level_ups: Vec<u32>,
    /// `func_history_clear_enemy` calls since the host last looked.
    pub history_clears: u32,
    /// Captures made so far (`obj_motion_capture` hands out the count).
    pub captures: i32,
    /// The C library's `rand()` state (the route start position and direction
    /// draw from it), seeded 1 as the C runtime does.
    pub crt_seed: u32,
    /// The event path walker (DAT_142b59840), see [`Eh22`].
    pub eh22: Eh22,
    /// The lap counter of the random map position search (DAT_142ae5d78).
    pub ring_counter: u32,
    /// The battle target table (DAT_142a16370).
    pub battle_targets:
        [crate::traps::target::BattleTarget; crate::traps::target::BATTLE_TARGET_SLOTS],
    /// The running limit (DAT_142a24cc0), when the host started one.
    pub limit: Option<crate::traps::limit::LimitState>,
    /// A mission's script: its lock and what it asked of the host.
    pub mission: MissionState,
    /// The host drives Sora's stand-in itself (a limit scene moves him):
    /// traps then read its own position and heading instead of the host's
    /// player.
    pub player_scripted: bool,
    /// Where a script put Sora (`obj_set_pos`, `obj_reset_pos`,
    /// `obj_move_to_space` on him) and the heading it gave him
    /// (`obj_set_dir`), for the host to carry out after the tick. Until then
    /// his stand-in keeps them instead of taking the host's again.
    pub player_placed: Option<crate::sysobj::Vec3>,
    /// What carries Sora this tick (`obj_attach` of him): the holder and its
    /// bone code. `player_placed` is then the holder's place; the host adds
    /// where his motion's root is in the holder's frame (FUN_1403ccb90).
    pub player_carried: Option<(ObjId, i32)>,
    /// The same for the party members' stand-ins: list entry and place.
    pub members_placed: Vec<(u32, crate::sysobj::Vec3)>,
    /// And their headings (`obj_set_dir` on a member's stand-in).
    pub members_faced: Vec<(u32, f32)>,
    pub player_faced: Option<f32>,
    /// `obj_sysjump` on Sora (1:128): the upward speed his fall starts at,
    /// for the host to carry out.
    pub player_sysjump: Option<f32>,
    /// `sysobj_motion_start` on Sora (1:11): his own motion slot and blend,
    /// which ends a captured motion (BB08's servant lets go of a push with
    /// motion 0), for the host to carry out.
    pub player_motion_start: Option<(usize, f32)>,
    /// `obj_idle` on Sora (1:74 -> FUN_1403b4da0(obj, 0)): his ground mode's
    /// enter hook, FUN_1403a7330, clears the held reaction command (+0xdd8).
    pub player_idle: bool,
    /// A script captured Sora (`obj_motion_capture`) and the host has not
    /// played it on him yet; a hook on him waits meanwhile (the exe starts
    /// the capture at once with its ranges, FUN_1403c8a40).
    pub player_capture_unplayed: bool,
    /// The limit hover's spec (DAT_142b59470, `obj_limit_hover_set_spec`):
    /// walk, run, turn, steering inertia, fast and slow inertia, the speed
    /// between them, hover height and climb speed.
    pub hover_spec: [f32; 9],
    /// The `patn` table of 00battle.bin (DAT_142ae59d0): reaction overrides
    /// by state pattern bit (see [`crate::damage::patn_override`]).
    pub patn: Vec<[u8; 32]>,
    /// How `btlobj_set_sheet` builds a sheet (none: the number is kept and
    /// the stats stay as the host made them).
    pub sheets: Option<Box<dyn SheetSource>>,
}

/// The event path walker the `eh22_path_*` traps drive (DAT_142b59840):
/// where it is on the event's list of points, where it goes next, and
/// whether a move is running (1 forward, 2 backward). The host ends a move
/// by clearing `moving` once the camera or actor has arrived.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Eh22 {
    /// +0x110 and +0x118: the current point and the next one.
    pub current: i32,
    pub next: i32,
    /// +0x120: 0 idle, 1 moving forward, 2 moving backward.
    pub moving: i32,
    /// +0x114: the value of the point moved to.
    pub value: f32,
    /// +0x124 and +0x128: what `eh22_path_play` last set.
    pub play_value: u32,
    pub play: bool,
}

/// How many `sysobj_appear` calls may be inside each other's OBJ_INIT.
const MAX_APPEAR_DEPTH: u32 = 4;

impl Default for World {
    fn default() -> Self {
        Self {
            frame_time: 1.0,
            rng: Lcg::default(),
            objects: Vec::new(),
            statics: HashMap::new(),
            static_words: Vec::new(),
            missing: Vec::new(),
            summoned: Vec::new(),
            dead_boss_effect: None,
            player_attackers: Vec::new(),
            player_notify: crate::friend::PlayerNotify::default(),
            trace: None,
            player_damage: (0, 0),
            player_damage_attacker: None,
            searches: Vec::new(),
            act_log: None,
            events: Vec::new(),
            tolerate_missing: false,
            next_effect: 0,
            target_dups: Vec::new(),
            teamwork: Default::default(),
            next_magic: 0,
            control_off: Vec::new(),
            player_proxy: Some(Box::new(Object::bare(PLAYER_OBJECT))),
            partner_proxy: None,
            member_proxies: Vec::new(),
            weapon_proxies: Vec::new(),
            capture_holds: Default::default(),
            camera_event: None,
            held: Vec::new(),
            attacks: Vec::new(),
            combo_group: 0,
            attack_serial: 0,
            lockon_ratio: 0.,
            spawner: None,
            appear_depth: 0,
            lights: Vec::new(),
            vacuums: Vec::new(),
            messages_opened: 0,
            pictures_shown: 0,
            motion_syncs: Vec::new(),
            reaction_calls: Vec::new(),
            host_proxies: Vec::new(),
            flares: None,
            shots: None,
            laser: None,
            shots_freed: Vec::new(),
            save_flags: Vec::new(),
            menu_flags: Vec::new(),
            history_marks: Default::default(),
            shouts: Vec::new(),
            heard: Vec::new(),
            sent: Vec::new(),
            in_list: false,
            absent: None,
            make_id: None,
            engine_rng: Lcg::default(),
            hit_mark: [[0.; 4]; 2],
            status: 0,
            command_cage: false,
            unit_requests: Vec::new(),
            unit_level_ups: Vec::new(),
            history_clears: 0,
            ring_counter: 0,
            crt_seed: 1,
            captures: 0,
            eh22: Eh22::default(),
            battle_targets: Default::default(),
            limit: None,
            mission: MissionState::default(),
            player_scripted: false,
            player_placed: None,
            player_carried: None,
            members_placed: Vec::new(),
            members_faced: Vec::new(),
            player_faced: None,
            player_sysjump: None,
            player_motion_start: None,
            player_idle: false,
            player_capture_unplayed: false,
            hover_spec: [0.; 9],
            patn: Vec::new(),
            sheets: None,
        }
    }
}

impl World {
    /// The special battle's damage scale (FUN_1403c12f0): the world work's
    /// +8 (FUN_1403f7d80) plus 1 while `status_no_gameover` is on, else 1.
    pub fn battle_scale(&self) -> i32 {
        let on = self.status & status::NO_GAMEOVER != 0;
        battle_scale(&self.teamwork, on)
    }

    /// A trap moved object `id`; when it is Sora outside a limit scene, the
    /// host is to put him there ([`World::player_placed`]).
    pub fn place_player(&mut self, id: ObjId, p: crate::sysobj::Vec3) {
        if id == PLAYER_OBJECT && !self.player_scripted {
            self.player_placed = Some(p);
        }
        if let Some(n) = self.member_of(id) {
            self.members_placed.retain(|&(m, _)| m != n);
            self.members_placed.push((n, p));
        }
    }

    /// A trap turned object `id`; the same for Sora's heading.
    pub fn face_player(&mut self, id: ObjId, yaw: f32) {
        if id == PLAYER_OBJECT && !self.player_scripted {
            self.player_faced = Some(yaw);
        }
        if let Some(n) = self.member_of(id) {
            self.members_faced.retain(|&(m, _)| m != n);
            self.members_faced.push((n, yaw));
        }
    }

    /// The party list entry object `id` stands in for (`friend_get`'s
    /// stand-ins), if any.
    pub fn member_of(&self, id: ObjId) -> Option<u32> {
        if self.partner_proxy == Some(id) {
            return Some(0);
        }
        self.member_proxies
            .iter()
            .find(|&&(_, o)| o == id)
            .map(|&(n, _)| n)
    }

    /// The C library's `rand()` (Microsoft's generator): 15 bits.
    pub fn crt_rand(&mut self) -> i32 {
        self.crt_seed = self.crt_seed.wrapping_mul(214_013).wrapping_add(2_531_011);
        (self.crt_seed >> 16 & 0x7fff) as i32
    }

    /// FUN_1403df930 as the host sees it: build the object the spawner
    /// describes, run its OBJ_INIT and put it in the object list. Returns its
    /// id; `me` is the object whose script asked (never reused).
    pub fn appear(&mut self, me: ObjId, entry: u32) -> Option<ObjId> {
        // An OBJ_INIT that makes objects of its own entry would recurse
        // without end; the executable's object table is finite.
        if self.appear_depth >= MAX_APPEAR_DEPTH {
            return None;
        }
        let mut spawner = self.spawner.take()?;
        let built = spawner.appear(&AppearRequest { entry, by: me });
        self.spawner = Some(spawner);
        let built = built?;
        self.appear_depth += 1;
        let made = self.appear_built(me, entry, built);
        self.appear_depth -= 1;
        made
    }

    /// The party member's stand-in ([`Self::partner_proxy`]): a bare object
    /// with its character, where the host has it. [U] What scripts do to it
    /// (moves, motions, hooks) does not reach the member.
    pub fn partner_stand_in(&mut self, at: crate::sysobj::Vec3, yaw: f32, character: u16) -> ObjId {
        self.member_stand_in(0, at, yaw, character)
    }

    /// Party list entry `n`'s stand-in: the first is
    /// [`Self::partner_proxy`], the others [`Self::member_proxies`].
    pub fn member_stand_in(
        &mut self,
        n: u32,
        at: crate::sysobj::Vec3,
        yaw: f32,
        character: u16,
    ) -> ObjId {
        let kept = if n == 0 {
            self.partner_proxy
        } else {
            self.member_proxies
                .iter()
                .find(|&&(m, _)| m == n)
                .map(|&(_, id)| id)
        };
        if let Some(id) = kept
            && let Some(Some(o)) = self.objects.get_mut(id as usize)
        {
            o.sys.position = at;
            o.sys.yaw = yaw;
            return id;
        }
        let id = match self.make_id {
            Some(make) => make(),
            None => (self.objects.len() as u32).max(1),
        };
        let mut o = Object::bare(id);
        o.sys.entry_part = character;
        o.sys.position = at;
        o.sys.yaw = yaw;
        if self.objects.len() <= id as usize {
            self.objects.resize_with(id as usize + 1, || None);
        }
        self.objects[id as usize] = Some(Box::new(o));
        if n == 0 {
            self.partner_proxy = Some(id);
        } else {
            self.member_proxies.retain(|&(m, _)| m != n);
            self.member_proxies.push((n, id));
        }
        id
    }

    /// A host object's stand-in ([`Self::host_proxies`]): a bare object
    /// with its part id at its place.
    pub fn host_stand_in(&mut self, part: u16, at: crate::sysobj::Vec3, yaw: f32) -> ObjId {
        if let Some(&(_, id)) = self.host_proxies.iter().find(|&&(p, _)| p == part)
            && let Some(Some(o)) = self.objects.get_mut(id as usize)
        {
            o.sys.position = at;
            o.sys.yaw = yaw;
            return id;
        }
        let id = match self.make_id {
            Some(make) => make(),
            None => (self.objects.len() as u32).max(1),
        };
        let mut o = Object::bare(id);
        o.sys.entry_part = part;
        o.sys.position = at;
        o.sys.yaw = yaw;
        if self.objects.len() <= id as usize {
            self.objects.resize_with(id as usize + 1, || None);
        }
        self.objects[id as usize] = Some(Box::new(o));
        self.host_proxies.retain(|&(p, _)| p != part);
        self.host_proxies.push((part, id));
        id
    }

    /// A weapon stand-in for `owner`'s slot `slot` ([`Self::weapon_proxies`]),
    /// a bare object at the owner's place. [U] What scripts do to it
    /// (scissoring, unhooking) does not reach the drawn weapon.
    pub fn weapon_stand_in(&mut self, owner: ObjId, slot: i32, at: crate::sysobj::Vec3) -> ObjId {
        if let Some(&(.., id)) = self.weapon_proxies.iter().find(|&&(o, s, id)| {
            o == owner && s == slot && self.objects.get(id as usize).is_some_and(Option::is_some)
        }) {
            return id;
        }
        let id = match self.make_id {
            Some(make) => make(),
            None => (self.objects.len() as u32).max(1),
        };
        let mut o = Object::bare(id);
        o.sys.position = at;
        if self.objects.len() <= id as usize {
            self.objects.resize_with(id as usize + 1, || None);
        }
        self.objects[id as usize] = Some(Box::new(o));
        self.weapon_proxies
            .retain(|&(o, s, _)| !(o == owner && s == slot));
        self.weapon_proxies.push((owner, slot, id));
        id
    }

    fn appear_built(&mut self, me: ObjId, entry: u32, built: Appeared) -> Option<ObjId> {
        let id = match self.make_id {
            Some(make) => make(),
            None => (self.objects.len() as u32).max(me + 1).max(1),
        };
        let mut sys = built.sys;
        sys.entry_id = entry;
        // Its OBJ_INIT waits for its first update: the maker's script goes on
        // first, and may set what that OBJ_INIT reads (B_LK120's unit argument).
        let object = match built.payload {
            Some(payload) => Object::spawn_later(id, &payload, sys).ok()?,
            None => {
                let mut o = Object::bare(id);
                o.sys = sys;
                o
            }
        };
        if self.objects.len() <= id as usize {
            self.objects.resize_with(id as usize + 1, || None);
        }
        self.objects[id as usize] = Some(Box::new(object));
        Some(id)
    }

    /// Run the captured motions down: when the borrowed clip has played its
    /// length the object's motion ends (the end pulse) and the capture is
    /// over, so a script waiting on `obj_motion_capture_id` goes on. `me` is
    /// the object the host runs itself, outside the list; Sora's stand-in is
    /// stepped too.
    pub fn tick_captures(&mut self, me: Option<&mut Object>) {
        fn step(object: &mut Object) {
            let sys = &mut object.sys;
            let Some(capture) = sys.capture.as_mut() else {
                return;
            };
            if capture.remaining > 0 {
                capture.remaining -= 1;
            }
            if capture.remaining == 0 {
                // A looping clip plays on from its loop start; a queued
                // capture (FUN_1403c7140) follows the one that ended.
                if let Some(ls) = capture.loop_start.filter(|&l| l < capture.length) {
                    capture.remaining = capture.length - ls;
                    return;
                }
                if let Some((captor, motion, length, loop_start)) = capture.next.take() {
                    capture.captor = captor;
                    capture.motion = motion;
                    capture.remaining = length;
                    capture.length = length;
                    capture.loop_start = loop_start;
                    return;
                }
                sys.capture_ended_slot = u32::try_from(capture.motion).ok();
                sys.capture_ended_token = capture.token;
                sys.capture = None;
                sys.capture_held = Some(u32::MAX);
                sys.motion.flags.word &= !(1 << 14);
                sys.motion.flags.word |= crate::motion::flag::ENDED;
            }
        }
        for object in self.objects.iter_mut().flatten() {
            if !object.lent {
                step(object);
            }
        }
        if let Some(object) = me {
            step(object);
        }
        if let Some(proxy) = self.player_proxy.as_deref_mut() {
            step(proxy);
        }
    }

    /// A captured motion is inside one of its range-13 windows now.
    pub fn capture_holds_now(&self, capture: &crate::sysobj::Capture) -> bool {
        let frame = i64::from(capture.length.saturating_sub(capture.remaining));
        self.capture_holds.get(&capture.motion).is_some_and(|w| {
            w.iter().any(|&(start, end)| {
                i64::from(start) <= frame && (end < 0 || frame < i64::from(end))
            })
        })
    }

    /// Put every carried object on its holder (physics mode 3): at the
    /// holder's bone when the host knows it, else the holder's origin. `me` is
    /// the object the host runs itself, outside the list.
    pub fn follow_attachments(&mut self, env: &dyn Env, me: Option<&mut Object>) {
        // FUN_1403b50f0's matrix of one of the holder's own bones: where it
        // is, and the way what hangs on it faces. FUN_1403ccb90 turns the
        // second and third axis of such a bone round for it, as FUN_1401a7af0
        // turned the skeleton's, so its model stands along the bone's own
        // axes and looks down the third. [I] Its lean is left out.
        let on_bone = |holder: ObjId, bone: i32| {
            let m = env.bone_matrix(holder, u32::try_from(bone).ok().filter(|b| *b < 0x4000)?)?;
            Some(([m[12], -m[13], -m[14]], m[8].atan2(-m[10])))
        };
        let place = |holder: ObjId, bone: i32, world: &World, own: Option<&Object>| {
            if let Some(p) = env.attach_point(holder, bone) {
                return Some(p);
            }
            if let Some((p, _)) = on_bone(holder, bone).filter(|_| holder != PLAYER_OBJECT) {
                return Some(p);
            }
            if holder == PLAYER_OBJECT {
                return Some(env.player_position());
            }
            world
                .objects
                .get(holder as usize)
                .and_then(|o| o.as_deref())
                .or(own.filter(|o| o.id == holder))
                .map(|o| o.sys.position)
        };
        // FUN_1403ccb90 on its holder's own frame: moved by where its own
        // motion's root is now, turned with the holder (FUN_1403c7b20: by
        // nothing while it blends), and without flag bit 1 it faces as the
        // holder does, or as the bone it hangs on. What Sora holds is placed
        // by the host.
        let carry = |object: &mut Object, a: crate::sysobj::Attach, holder_yaw: Option<f32>| {
            let yaw = holder_yaw.and_then(|yaw| match a.bone {
                0x4000 | 0x4002 => Some(yaw),
                bone => on_bone(a.to, bone).map(|(_, yaw)| yaw),
            });
            let Some(yaw) = yaw else {
                return;
            };
            let sys = &mut object.sys;
            let turn = sys.motion.root_yaw;
            if sys.motion.blend <= 0. {
                let clips = env.clips(sys.model);
                let root = clips.root_place(sys.motion.slot, sys.motion.tick);
                let (sin, cos) = yaw.sin_cos();
                sys.position[0] += root[0] * cos + root[2] * sin;
                sys.position[1] += root[1];
                sys.position[2] += root[2] * cos - root[0] * sin;
            }
            if a.flags & 2 == 0 {
                sys.yaw = yaw + turn;
            }
        };
        let facing = |holder: ObjId, world: &World, own: Option<&Object>| {
            let o = world
                .objects
                .get(holder as usize)
                .and_then(|o| o.as_deref());
            (o.or(own.filter(|o| o.id == holder)))
                .filter(|_| holder != PLAYER_OBJECT)
                .map(|o| o.sys.yaw)
        };
        // Carried objects of the list (the holder may be `me`).
        for id in 0..self.objects.len() {
            let Some(a) = self.objects[id]
                .as_ref()
                .filter(|o| !o.lent)
                .and_then(|o| o.sys.attached)
            else {
                continue;
            };
            let yaw = facing(a.to, self, me.as_deref());
            if let Some(p) = place(a.to, a.bone, self, me.as_deref())
                && let Some(o) = self.objects[id].as_mut()
            {
                o.sys.position = p;
                carry(o, a, yaw);
            }
        }
        // Sora carried by an object (a grab, FUN_1403d9fe0 on him): the host
        // puts him there, as it does a script's `obj_reset_pos` on him.
        if let Some(a) = self.player_proxy.as_ref().and_then(|p| p.sys.attached)
            && a.to != PLAYER_OBJECT
            && let Some(p) = place(a.to, a.bone, self, me.as_deref())
        {
            self.place_player(PLAYER_OBJECT, p);
            self.player_carried = (!self.player_scripted).then_some((a.to, a.bone));
        }
        if let Some(object) = me
            && let Some(a) = object.sys.attached
            && let Some(p) = place(a.to, a.bone, self, None)
        {
            object.sys.position = p;
            carry(object, a, facing(a.to, self, None));
            // FUN_1403d9fe0 without flag bit 1 clears the carried object's
            // own offset and turn (+0x680..+0x68f), and FUN_1403ccb90 then
            // builds its matrix on its holder's: code 0x4002 is the
            // holder's model matrix (+0x808, FUN_1403b50f0: the one its own
            // bones hang from, and the one a camera event of a type other
            // than 2 is based on). [I] Carried out for an object on Sora's
            // own frame (codes 0x4000 and 0x4002, where the summons ride
            // him and the Surveillance Robot holds him in Snag): it takes
            // his heading, so its motion plays in the frame his own model is
            // drawn in. A summon's `appear` motion and that event's camera
            // then agree: Stitch's, Peter Pan's and Chicken Little's cameras
            // look at where the model is. A bone's own turn is the host's
            // and is not read.
            if a.to == PLAYER_OBJECT && a.flags & 2 == 0 && matches!(a.bone, 0x4000 | 0x4002) {
                object.sys.yaw = env.player_yaw();
            }
        }
    }

    /// The frame's shout job (FUN_1403c9d40): every queued shout goes to every
    /// object of the list in turn, `me` (the object the host runs itself,
    /// outside the list) included. With a delay each receiver draws a random
    /// share of it from the engine's generator and waits; without one the
    /// receiver's act of that name calls its timeout routine now.
    /// FUN_1403b5fa0's FUN_1403e1840(script, 0xb, words): the queued
    /// `obj_reaction_callback`s run trigger 11 on their objects, `me` (the
    /// host's own object, lent out meanwhile) among them.
    pub fn deliver_reaction_calls(&mut self, env: &dyn Env, mut me: Option<&mut Object>) {
        for (id, words) in std::mem::take(&mut self.reaction_calls) {
            if let Some(object) = me.as_deref_mut().filter(|o| o.id == id) {
                object.fire(self, env, crate::object::REACTION, &words);
            } else if let Some(mut object) =
                self.objects.get_mut(id as usize).and_then(Option::take)
            {
                object.fire(self, env, crate::object::REACTION, &words);
                self.objects[id as usize] = Some(object);
            }
        }
    }

    pub fn deliver_shouts(&mut self, env: &dyn Env, mut me: Option<&mut Object>) {
        let own = std::mem::take(&mut self.shouts);
        if self.in_list {
            self.sent.extend(own.iter().cloned());
        }
        let heard = std::mem::take(&mut self.heard);
        for shout in own.into_iter().chain(heard) {
            let mut ids: Vec<ObjId> = self
                .objects
                .iter()
                .flatten()
                .filter(|o| !o.lent)
                .map(|o| o.id)
                .collect();
            ids.sort_unstable();
            if let Some(object) = me.as_deref_mut() {
                self.shout_to(env, object, &shout);
            }
            // The host's own object stays reachable to the others meanwhile,
            // as while they tick (`held`): the acts a shout starts in made
            // objects read their maker (F_TR050's F_TR150s at its
            // `battle_start`).
            let held = me.as_deref_mut().map(|object| {
                let id = object.id;
                self.held
                    .push(Box::new(std::mem::replace(object, Object::bare(id))));
                id
            });
            for id in ids {
                if let Some(mut object) = self.objects[id as usize].take() {
                    self.shout_to(env, &mut object, &shout);
                    self.objects[id as usize] = Some(object);
                }
            }
            if let (Some(id), Some(object)) = (held, me.as_deref_mut())
                && let Some(k) = self.held.iter().rposition(|o| o.id == id)
            {
                *object = *self.held.remove(k);
            }
        }
    }

    fn shout_to(&mut self, env: &dyn Env, object: &mut Object, shout: &Shout) {
        if object.sys.flags & SEARCH_SKIP_FLAGS != 0 {
            return;
        }
        if shout.delay > 0. {
            // (float)rng * 2^-32 * delay (DAT_1405b4d30).
            let draw = self.engine_rng.step() as f32 * 2.328_306_4e-10 * shout.delay;
            object.acts.pending_shout = Some(crate::act::PendingShout {
                name: shout.name.clone(),
                shouter: object_handle(shout.shouter),
                timer: draw,
            });
        } else {
            object.deliver_shout(self, env, &shout.name, object_handle(shout.shouter));
        }
    }

    /// Run a callback in the script of object `id`, taken out of the list
    /// (or from the objects held meanwhile, as the maker is while its made
    /// objects tick) for the run. Nothing runs for an object that is gone.
    pub fn run_callback_on(&mut self, env: &dyn Env, id: ObjId, entry: i32, args: &[Slot]) {
        if let Some(mut other) = self.objects.get_mut(id as usize).and_then(Option::take) {
            other.run_callback(self, env, entry, args);
            if self.objects.len() <= id as usize {
                self.objects.resize_with(id as usize + 1, || None);
            }
            self.objects[id as usize] = Some(other);
        } else if let Some(k) = self.held.iter().rposition(|o| o.id == id) {
            let mut other = self.held.remove(k);
            other.run_callback(self, env, entry, args);
            self.held.insert(k.min(self.held.len()), other);
        }
    }

    /// One frame for every object in the list except `skip` (the one the host
    /// is running itself).
    pub fn tick_objects(&mut self, env: &dyn Env, skip: Option<ObjId>) {
        for id in 0..self.objects.len() {
            if skip == Some(id as ObjId) || self.objects[id].as_ref().is_some_and(|o| o.lent) {
                continue;
            }
            if let Some(mut object) = self.objects[id].take() {
                object.tick(self, env);
                if self.objects.len() <= id {
                    self.objects.resize_with(id + 1, || None);
                }
                if !object.sys.gone {
                    self.objects[id] = Some(object);
                }
            }
        }
    }

    /// FUN_1403c6cc0: `victim` plays slot `motion` of `captor`'s motion set
    /// for as long as the captor's clip lasts (a looping clip on); returns
    /// the token `obj_motion_capture_id` reads back. The caller holds
    /// neither object outside the world, or passes the one it holds.
    pub fn capture_motion(
        &mut self,
        env: &dyn Env,
        captor: (ObjId, u32),
        victim: &mut Sysobj,
        motion: i32,
    ) -> i32 {
        self.captures += 1;
        let token = self.captures;
        let (length, loop_start) = Self::capture_clip(env, captor.1, motion);
        victim.capture = Some(crate::sysobj::Capture {
            captor: captor.0,
            motion,
            token,
            remaining: length,
            length,
            loop_start,
            next: None,
        });
        victim.motion.flags.word &= !crate::motion::flag::ENDED;
        victim.motion.flags.word |= 1 << 14;
        self.events.push(Event::MotionCapture {
            captor: captor.0,
            victim: PLAYER_OBJECT,
            motion,
            blend: 0.,
        });
        token
    }

    /// FUN_1403c7140: queue slot `motion` of the captor's set to play on
    /// `victim` once its current capture ends (at once when none plays).
    pub fn queue_capture(
        &mut self,
        env: &dyn Env,
        captor: (ObjId, u32),
        victim: &mut Sysobj,
        motion: i32,
    ) {
        let (length, loop_start) = Self::capture_clip(env, captor.1, motion);
        match victim.capture.as_mut() {
            Some(c) => c.next = Some((captor.0, motion, length, loop_start)),
            None => {
                self.capture_motion(env, captor, victim, motion);
            }
        }
    }

    /// A captured slot's length and loop start in the captor's clips.
    fn capture_clip(env: &dyn Env, model: u32, motion: i32) -> (u32, Option<u32>) {
        let Ok(slot) = usize::try_from(motion) else {
            return (0, None);
        };
        let clips = env.clips(model);
        let length = clips.length(slot);
        let loop_start = clips.loop_start(slot);
        (
            length,
            (loop_start > 0 && loop_start < length).then_some(loop_start),
        )
    }

    /// `trap_memory_alloc`: a zeroed block in the shared static area.
    pub fn alloc(&mut self, bytes: u32) -> u32 {
        self.take_words(bytes.div_ceil(4).max(1) as usize)
    }

    /// Zeroed words: in a list of several worlds from the shared store, as a
    /// handle one script hands another must mean the same to both.
    fn take_words(&mut self, words: usize) -> u32 {
        if self.in_list
            && let Ok(mut team) = self.teamwork.lock()
            && team.words.len() * 4 + words * 4 < TEAMWORK_SPAN as usize
        {
            let at = team.words.len() as u32 * 4;
            team.words.extend(std::iter::repeat_n(0, words));
            return TEAMWORK_HANDLES + at;
        }
        let at = self.static_words.len() as u32 * 4;
        self.static_words.extend(std::iter::repeat_n(0, words));
        script::EXTERN_SEGMENT + STATIC_BASE + at
    }

    /// A zeroed block of `bytes` in the teamwork store under `key`, new if the
    /// key has none; whether it was new.
    pub fn teamwork_block(&mut self, key: i32, bytes: u32) -> (u32, bool) {
        let Ok(mut team) = self.teamwork.lock() else {
            return (0, false);
        };
        team.block(key, bytes)
    }

    /// An AI object reference for the engine object `handle` (the word at
    /// +4 names it), for arguments the host hands a script.
    pub fn ai_reference(&mut self, handle: u32) -> u32 {
        let at = self.alloc(8);
        self.static_write(at + 4, handle);
        at
    }

    /// The first effect handle not handed out yet: handles from here on were
    /// asked for after this call.
    pub fn effect_watermark(&self) -> u32 {
        EFFECT_HANDLES + (self.next_effect + 1) * 16
    }

    /// A fresh handle for an effect the host will create.
    pub fn next_effect_handle(&mut self) -> u32 {
        self.next_effect += 1;
        EFFECT_HANDLES + self.next_effect * 16
    }

    /// `func_obj_control_off` / `_on`: set or clear control bit `index`.
    pub fn set_control_bit(&mut self, index: u32, off: bool) {
        let w = (index >> 5) as usize;
        if self.control_off.len() <= w {
            self.control_off.resize(w + 1, 0);
        }
        let bit = 1u32 << (index & 31);
        if off {
            self.control_off[w] |= bit;
        } else {
            self.control_off[w] &= !bit;
        }
        if let Ok(mut c) = CONTROL_OFF.lock()
            && let Some(word) = c.get_mut(w)
        {
            if off {
                *word |= bit;
            } else {
                *word &= !bit;
            }
        }
    }

    /// One frame for every attack object (FUN_1404376b0) and every light
    /// (its fade runs). An attack bound to an effect follows it and goes when
    /// the effect ends; a timed shape grows and goes when its time is up.
    pub fn tick_attacks(&mut self, env: &dyn Env) {
        let frame_time = self.frame_time;
        // DAT_142a11400 bit 5 holds the timers.
        let held = self.status & (1 << 5) != 0;
        for slot in self.attacks.iter_mut() {
            let Some(a) = slot.as_mut() else {
                continue;
            };
            if a.effect != 0 {
                if !env.effect_active(a.effect) {
                    a.flags |= crate::attack::flag::FREED;
                    *slot = None;
                    continue;
                }
                if let Some(p) = env.effect_position(a.effect) {
                    a.follow(p, frame_time);
                }
            }
            if !held && a.advance(frame_time) {
                a.flags |= crate::attack::flag::FREED;
                *slot = None;
            }
        }
        for light in self.lights.iter_mut().flatten() {
            light.fade.step(frame_time);
        }
        if let Some(left) = self.camera_event.as_mut() {
            *left -= frame_time;
            if *left <= 0. {
                self.camera_event = None;
            }
        }
    }

    /// Put an attack object in the first free slot; the slot.
    pub fn add_attack(&mut self, a: crate::attack::Attack) -> usize {
        let i = match self.attacks.iter().position(Option::is_none) {
            Some(i) => i,
            None => {
                self.attacks.push(None);
                self.attacks.len() - 1
            }
        };
        self.attacks[i] = Some(a);
        i
    }

    /// Put a light in the first free slot; its handle.
    pub fn add_light(&mut self, light: Light) -> u32 {
        let slot = self.lights.iter().position(Option::is_none);
        let slot = slot.unwrap_or_else(|| {
            self.lights.push(None);
            self.lights.len() - 1
        });
        self.lights[slot] = Some(light);
        LIGHT_HANDLES + slot as u32 * 16
    }

    /// The vacuum slot a handle names.
    pub fn vacuum_slot(&self, handle: u32) -> Option<usize> {
        let o = handle.checked_sub(VACUUM_HANDLES)?;
        let i = (o / 16) as usize;
        (o % 16 == 0 && self.vacuums.get(i)?.is_some()).then_some(i)
    }

    /// The light slot a handle names.
    pub fn light_slot(&self, handle: u32) -> Option<usize> {
        let o = handle.checked_sub(LIGHT_HANDLES)?;
        let i = (o / 16) as usize;
        (o % 16 == 0 && self.lights.get(i)?.is_some()).then_some(i)
    }

    /// A fresh handle for a magic thread the host will create.
    pub fn next_magic_handle(&mut self) -> u32 {
        self.next_magic += 1;
        MAGIC_HANDLES + self.next_magic * 16
    }

    /// The static cell if some trap already allocated it.
    pub fn static_lookup(&self, table: u16, index: u16, slot: u16) -> Option<u32> {
        self.statics.get(&(table, index, slot)).copied()
    }

    /// The handle of a four-word static cell owned by `(table, index, slot)`;
    /// the first use allocates it zeroed.
    pub fn static_cell(&mut self, table: u16, index: u16, slot: u16) -> u32 {
        if let Some(&handle) = self.statics.get(&(table, index, slot)) {
            return handle;
        }
        let handle = self.take_words(4);
        self.statics.insert((table, index, slot), handle);
        handle
    }

    pub fn static_read(&self, handle: u32) -> Option<u32> {
        if let Some(at) = world_work_word(handle) {
            return self.teamwork.lock().ok()?.world_work.get(at).copied();
        }
        if let Some(at) = handle
            .checked_sub(TEAMWORK_HANDLES)
            .filter(|&a| a < TEAMWORK_SPAN)
        {
            let team = self.teamwork.lock().ok()?;
            return team.words.get((at / 4) as usize).copied();
        }
        let at = handle.checked_sub(script::EXTERN_SEGMENT + STATIC_BASE)?;
        self.static_words.get((at / 4) as usize).copied()
    }

    pub fn static_write(&mut self, handle: u32, value: u32) -> bool {
        if let Some(at) = world_work_word(handle) {
            let Ok(mut team) = self.teamwork.lock() else {
                return false;
            };
            return team.world_work.get_mut(at).map(|w| *w = value).is_some();
        }
        if let Some(at) = handle
            .checked_sub(TEAMWORK_HANDLES)
            .filter(|&a| a < TEAMWORK_SPAN)
        {
            let Ok(mut team) = self.teamwork.lock() else {
                return false;
            };
            return match team.words.get_mut((at / 4) as usize) {
                Some(w) => {
                    *w = value;
                    true
                }
                None => false,
            };
        }
        let Some(at) = handle.checked_sub(script::EXTERN_SEGMENT + STATIC_BASE) else {
            return false;
        };
        match self.static_words.get_mut((at / 4) as usize) {
            Some(w) => {
                *w = value;
                true
            }
            None => false,
        }
    }
}

/// The world work's word at `handle`, when it is one (a word-aligned
/// address inside the block).
fn world_work_word(handle: u32) -> Option<usize> {
    let at = handle.checked_sub(WORLD_WORK)?;
    (at % 4 == 0 && (at / 4) < WORLD_WORK_WORDS as u32).then_some((at / 4) as usize)
}

/// Engine handles: statics at 0x6000_0000, objects at 0x6100_0000 + id.
const STATIC_BASE: u32 = 0;
pub const OBJECT_HANDLES: u32 = script::EXTERN_SEGMENT + 0x0100_0000;

/// Teamwork blocks, which every world of a host's list reads the same.
const TEAMWORK_HANDLES: u32 = script::EXTERN_SEGMENT + 0x00e0_0000;
const TEAMWORK_SPAN: u32 = 0x0010_0000;

/// Sora's handle (the player is not one of the script-driven objects).
pub const PLAYER_HANDLE: u32 = script::EXTERN_SEGMENT + 0x00f0_0000;
/// Sora's damage record, as a mission's OBJ_DAMAGE receives it.
pub const PLAYER_DAMAGE_RECORD: u32 = PLAYER_HANDLE + crate::damage::DAMAGE_RECORD_OFFSET;
/// Effect handles scripts keep, and copies of target records.
pub const EFFECT_HANDLES: u32 = script::EXTERN_SEGMENT + 0x0200_0000;
pub const ATTACK_HANDLES: u32 = script::EXTERN_SEGMENT + 0x0700_0000;
pub const MAGIC_HANDLES: u32 = script::EXTERN_SEGMENT + 0x0500_0000;
pub const TARGET_DUP_HANDLES: u32 = script::EXTERN_SEGMENT + 0x0300_0000;
/// Sora's lock-on target record (`trap_obj_lockon_target`: the record at +4 of
/// the player's lock-on block, FUN_14042b9c0).
pub const LOCKON_RECORD: u32 = TARGET_DUP_HANDLES + 0x00f0_0000;
/// The world work's handle (`trap_worldwork_get`, FUN_1404317c0).
pub const WORLD_WORK: u32 = script::EXTERN_SEGMENT + 0x0b00_0000;
/// The engine object's target record (sys+0xbf8) is this far into its handle range.
pub const TARGET_RECORD_OFFSET: u32 = 0x800;

/// FUN_1403baa80: objects with any of these +0x120 flag bits are invisible to
/// the engine's object searches.
pub const SEARCH_SKIP_FLAGS: u32 = 0x1008_0000;

/// The entry id of Sora's object (`trap_obj_search_by_entry` answers the
/// player for it without walking the list: FUN_1403b4110).
pub const PLAYER_ENTRY: u32 = 0x236;

/// The id the player proxy answers to. Sora is not a script-driven object, but
/// scripts call the same traps on her as on any object; those reach a stand-in
/// whose position and heading follow the host's player.
pub const PLAYER_OBJECT: ObjId = 0x00ff_ffff;

/// An object field's handle range holds this many object ids.
pub const OBJECT_IDS: ObjId = 0x1000;

pub fn object_handle(id: ObjId) -> u32 {
    if id == PLAYER_OBJECT {
        return PLAYER_HANDLE;
    }
    OBJECT_HANDLES.wrapping_add(id.wrapping_mul(0x1000))
}

/// A word inside an object's handle range: the object and its field offset.
pub fn object_field(address: u32) -> Option<(ObjId, u32)> {
    let o = address.checked_sub(OBJECT_HANDLES)?;
    (o < 0x0100_0000).then_some((o / 0x1000, o % 0x1000))
}

pub fn object_from_handle(handle: u32) -> Option<ObjId> {
    let o = handle.checked_sub(OBJECT_HANDLES)?;
    (o % 0x1000 == 0 && o < 0x0100_0000).then_some(o / 0x1000)
}

/// A word of a target record (sys+0xbf8): +0 and +8 hold the target's engine
/// handle (0 = nobody), +4 is zero and +0xc the search kind.
pub(crate) fn target_record_word(t: crate::sysobj::Target, offset: u32) -> u32 {
    match offset {
        0 | 8 => match t.id {
            0 => 0,
            crate::traps::target::PLAYER_TARGET => PLAYER_HANDLE,
            id if id & crate::traps::target::OBJECT_TARGET != 0 => {
                object_handle(id & !crate::traps::target::OBJECT_TARGET)
            }
            id => object_handle(id),
        },
        4 => t.group as u32,
        0xc => t.kind as u32,
        _ => 0,
    }
}

/// What a trap sees: the calling object and the shared world.
pub struct Ctx<'a> {
    pub world: &'a mut World,
    pub me: &'a mut Object,
    pub env: &'a dyn Env,
}

impl Ctx<'_> {
    /// A word of Sora's or an object's engine handle range, as the
    /// script's loads and the traps' reads see it: `Some` for an address in
    /// those ranges (`Some(None)` for a word nothing answers).
    pub fn object_word(&self, address: u32) -> Option<Option<u32>> {
        let in_range = address
            .checked_sub(PLAYER_HANDLE)
            .is_some_and(|o| o < 0x1000)
            || object_field(address).is_some();
        in_range.then(|| self.object_word_in(address))
    }

    fn object_word_in(&self, address: u32) -> Option<u32> {
        if let Some(offset) = address.checked_sub(PLAYER_HANDLE).filter(|o| *o < 0x1000) {
            // An engine handle doubles as the AI object the scripts copy
            // around (`memcpy` of the 16-byte struct): word 1 names the engine
            // object, which here is the handle itself.
            if offset < 16 {
                return Some(if offset == 4 { PLAYER_HANDLE } else { 0 });
            }
            // Sora's damage record as a mission's OBJ_DAMAGE reads it
            // (FUN_1403ce740): +0x14 the struck object, Sora; +0x10 the
            // attacker, the enemy that struck him (the Land of Dragons'
            // missions ask its type, 1:213). [I] 0 for one that is not of
            // the list (another player's hand-over).
            match offset.wrapping_sub(crate::damage::DAMAGE_RECORD_OFFSET) {
                0x10 => {
                    return Some(self.world.player_damage_attacker.map_or(0, object_handle));
                }
                0x14 => return Some(PLAYER_HANDLE),
                _ => {}
            }
            let sys = &self.world.player_proxy.as_ref()?.sys;
            if (TARGET_RECORD_OFFSET..TARGET_RECORD_OFFSET + 16).contains(&offset) {
                return Some(target_record_word(
                    sys.target,
                    offset - TARGET_RECORD_OFFSET,
                ));
            }
            return sys.peek_word(offset);
        }
        if let Some((id, offset)) = object_field(address) {
            if offset < 16 {
                return Some(if offset == 4 { object_handle(id) } else { 0 });
            }
            if id != self.me.id
                && self.world.in_list
                && self
                    .world
                    .objects
                    .get(id as usize)
                    .is_none_or(Option::is_none)
            {
                return Some(0);
            }
            let record = offset.wrapping_sub(crate::damage::DAMAGE_RECORD_OFFSET);
            if record < 0x10 {
                // The record's +0x00: the blow's direction (FUN_1403ce740,
                // the attack's vt+0x10 or, for type 5, toward the struck
                // object), in the script's frame; w 0. F_NM170_CATCH faces
                // along it (1:79) when Capture strikes it.
                let sys = if id == self.me.id {
                    &self.me.sys
                } else {
                    &self.world.objects.get(id as usize)?.as_deref()?.sys
                };
                let d = sys.damage_direction;
                let v = [d[0], -d[1], -d[2], 0.];
                return Some(v[(record / 4) as usize].to_bits());
            }
            if record == 0x10 || record == 0x14 {
                // The damage record OBJ_DAMAGE receives (FUN_1403ce740): +0x10
                // the attacker, +0x14 the struck object, as engine handles.
                if record == 0x14 {
                    return Some(object_handle(id));
                }
                let sys = if id == self.me.id {
                    &self.me.sys
                } else {
                    &self.world.objects.get(id as usize)?.as_deref()?.sys
                };
                return Some(match sys.damage_attacker {
                    None => 0,
                    Some(crate::traps::target::PLAYER_TARGET) => PLAYER_HANDLE,
                    Some(a) => object_handle(a),
                });
            }
            if (TARGET_RECORD_OFFSET..TARGET_RECORD_OFFSET + 16).contains(&offset) {
                let sys = if id == self.me.id {
                    &self.me.sys
                } else {
                    &self.world.objects.get(id as usize)?.as_deref()?.sys
                };
                return Some(target_record_word(
                    sys.target,
                    offset - TARGET_RECORD_OFFSET,
                ));
            }
            if id == self.me.id {
                return self.me.sys.peek_word(offset);
            }
            return self
                .world
                .objects
                .get(id as usize)?
                .as_deref()?
                .sys
                .peek_word(offset);
        }
        None
    }

    /// The object with this id: the calling object or another in the world.
    pub fn object(&mut self, id: ObjId) -> Result<&mut Object, Fault> {
        if id == self.me.id {
            return Ok(self.me);
        }
        if id == PLAYER_OBJECT {
            let proxy = self
                .world
                .player_proxy
                .get_or_insert_with(|| Box::new(Object::bare(PLAYER_OBJECT)));
            if !self.world.player_scripted {
                if self.world.player_placed.is_none() {
                    proxy.sys.position = self.env.player_position();
                }
                // His last step (+0xa38), for `obj_get_moved` (1:62) on him.
                proxy.sys.moved = self.env.player_velocity();
                proxy.sys.riding = self.env.player_riding();
                if self.world.player_faced.is_none() {
                    proxy.sys.yaw = self.env.player_yaw();
                }
            }
            // His entry's character id: Zexion's capture takes only 1..3
            // (B_EX370's target check before it makes the capture object).
            proxy.sys.entry_part = self.env.player_part();
            // Sora's sheet as scripts read it (`sheet_hp`, `sheet_hp_rate`).
            if let Some((hp, max)) = self.env.player_hp() {
                proxy.sys.hp = hp;
                proxy.sys.stats.max_hp = max;
            }
            if let Some(tag) = self.env.player_zone_tag() {
                proxy.sys.rtn_time[7] = tag;
            }
            // His motion's script windows and state, for
            // `obj_motion_check_range` and FUN_1403ba070 on him.
            if !self.world.player_scripted
                && let Some((ranges, state)) = self.env.player_motion_ranges()
            {
                let flags = &mut proxy.sys.motion.flags;
                flags.ranges = ranges & 0xf;
                // Range 0x15 (bit 4): +0x18c bit 18, during which a thread
                // hooked to him waits (FUN_1403d7280).
                if ranges & 0x10 != 0 {
                    flags.word |= 0x4_0000;
                } else {
                    flags.word &= !0x4_0000;
                }
                match state {
                    Some(v) => {
                        flags.word |= 0x20_0000;
                        proxy.sys.event_parameter = u32::from(v);
                    }
                    None => flags.word &= !0x20_0000,
                }
            }
            // The frame triggers his motion passed this tick (kinds 9..0xc,
            // bits 0..3), for `obj_motion_check_trigger` on him.
            if !self.world.player_scripted
                && let Some(pulses) = self.env.player_motion_pulses()
            {
                proxy.sys.motion.flags.pulses = pulses;
            }
            // His motion id and end (`sysobj_motion_id`, `_is_end` on him).
            // A captured motion that played out keeps its end until he
            // starts a motion after the one the host put him back in: the
            // script that captured him polls for that end, and the host may
            // have let him go a tick before the stand-in's clip ran out.
            let host = self.env.player_motion();
            if proxy.sys.capture.is_some() {
                proxy.sys.capture_held = None;
            } else if let (Some(held), Some((slot, _))) = (proxy.sys.capture_held, host) {
                if held == u32::MAX {
                    proxy.sys.capture_held = Some(slot);
                } else if held != slot {
                    proxy.sys.capture_held = None;
                }
            }
            // +0x18c bit 14 (`obj_motion_is_capture`, 1:101) on him: he
            // plays a captured motion. The host loops a captured clip that
            // has played its length (F_TT110's ride, slot 254, whose loop
            // starts at its first frame) until he starts one of his own, so
            // the bit lasts while he is held in it. [I] The motion he goes
            // back to clears it (FUN_1403c8a40 writes +0x18c anew at each
            // motion start: bit 14 only for a captured one), though its end
            // still holds above: Lingering Will's arrow catches him again
            // only once that bit is off.
            if proxy.sys.capture.is_none() {
                if proxy
                    .sys
                    .capture_held
                    .is_some_and(|h| Some(h) == proxy.sys.capture_ended_slot)
                {
                    proxy.sys.motion.flags.word |= 1 << 14;
                } else {
                    proxy.sys.motion.flags.word &= !(1 << 14);
                }
            }
            if !self.world.player_scripted
                && proxy.sys.capture_held.is_none()
                && let Some((slot, ended)) = host
            {
                proxy.sys.motion.slot = slot as usize;
                let flags = &mut proxy.sys.motion.flags;
                if ended {
                    flags.word |= crate::motion::flag::ENDED;
                } else {
                    flags.word &= !crate::motion::flag::ENDED;
                }
            }
            return Ok(proxy);
        }
        if let Some(k) = self.world.held.iter().position(|o| o.id == id) {
            return Ok(&mut self.world.held[k]);
        }
        let listed = self
            .world
            .objects
            .get(id as usize)
            .is_some_and(Option::is_some);
        if !listed && self.world.in_list && id < OBJECT_IDS {
            let absent = self
                .world
                .absent
                .get_or_insert_with(|| Box::new(Object::bare(id)));
            absent.id = id;
            absent.sys.gone = true;
            self.world
                .events
                .push(Event::Unsupported("object_elsewhere"));
            let absent = self.world.absent.as_deref_mut();
            return absent.ok_or(Fault::Memory(object_handle(id)));
        }
        self.world
            .objects
            .get_mut(id as usize)
            .and_then(|o| o.as_deref_mut())
            .ok_or(Fault::Memory(object_handle(id)))
    }

    /// FUN_1403bf4f0's walk of the engine's object list with a test (the
    /// first object it accepts, in creation order). The walk skips objects
    /// whose +0x120 flags (FUN_1403baa80: `flags & 0x10080000`) are set. The
    /// calling object is part of the list; Sora is not (searches by entry id
    /// answer her separately).
    pub fn search(&self, mut test: impl FnMut(&Object) -> bool) -> Option<ObjId> {
        let mut best: Option<ObjId> = None;
        let mut consider = |o: &Object| {
            if o.sys.flags & SEARCH_SKIP_FLAGS == 0 && best.is_none_or(|b| o.id < b) && test(o) {
                best = Some(o.id);
            }
        };
        consider(self.me);
        for o in self.world.objects.iter().flatten() {
            if o.id != self.me.id {
                consider(o);
            }
        }
        for o in &self.world.held {
            if o.id != self.me.id {
                consider(o);
            }
        }
        best
    }

    /// The next object of the list after `after` (the first when `None`)
    /// that passes `test`, in creation order (FUN_1403bf4f0 steps; the walk
    /// skips the objects FUN_1403baa80 hides).
    pub fn next_object(
        &self,
        after: Option<ObjId>,
        mut test: impl FnMut(&Object) -> bool,
    ) -> Option<ObjId> {
        let mut best: Option<ObjId> = None;
        let mut consider = |o: &Object| {
            if o.sys.flags & SEARCH_SKIP_FLAGS == 0
                && after.is_none_or(|a| o.id > a)
                && best.is_none_or(|b| o.id < b)
                && test(o)
            {
                best = Some(o.id);
            }
        };
        consider(self.me);
        for o in self.world.objects.iter().flatten() {
            if o.id != self.me.id {
                consider(o);
            }
        }
        for o in &self.world.held {
            if o.id != self.me.id {
                consider(o);
            }
        }
        best
    }

    /// Bind the AI object `ai` to what a search found (FUN_1404ad240 of the
    /// engine object into +4; a miss stores 0).
    pub fn bind_ai(
        &mut self,
        memory: &mut Memory<'_>,
        ai: u32,
        found: Option<ObjId>,
    ) -> Result<(), Fault> {
        let handle = found.map_or(0, object_handle);
        if self.write_u32(memory, ai + 4, handle) {
            Ok(())
        } else {
            Err(Fault::Memory(ai))
        }
    }

    /// An engine-object argument (the trap received the handle itself).
    pub fn sys_of(&self, handle: u32) -> Result<ObjId, Fault> {
        if handle == PLAYER_HANDLE {
            return Ok(PLAYER_OBJECT);
        }
        object_from_handle(handle).ok_or(Fault::Memory(handle))
    }

    /// An AI-object argument that may name Sora: the word at +4 is either an
    /// engine object or the player.
    pub fn sys_ref_ai(&self, memory: &Memory<'_>, ai: u32) -> Result<SysRef, Fault> {
        let handle = self.read_u32(memory, ai + 4).ok_or(Fault::Memory(ai))?;
        if handle == PLAYER_HANDLE {
            return Ok(SysRef::Player);
        }
        self.sys_of(handle).map(SysRef::Object)
    }

    /// An AI-object argument: the engine object handle is the word at +4.
    /// An attach's routine on letting go (FUN_1403e2000): in the calling
    /// script once its trap returns when it made the attach, else at once
    /// in the script of the object that did.
    pub fn attach_callback(&mut self, (entry, ai, by): (i32, u32, ObjId)) {
        let args = [crate::script::Slot::address(ai)];
        if by == self.me.id {
            self.me.pending.push(crate::script::Callback {
                entry: entry as u16,
                args: args.to_vec(),
            });
        } else {
            self.world.run_callback_on(self.env, by, entry, &args);
        }
    }

    pub fn sys_of_ai(&self, memory: &Memory<'_>, ai: u32) -> Result<ObjId, Fault> {
        let handle = self.read_u32(memory, ai + 4).ok_or(Fault::Memory(ai))?;
        self.sys_of(handle)
    }

    /// Read a 32-bit cell a script handle names: script memory first, then the
    /// static result cells.
    pub fn read_u32(&self, memory: &Memory<'_>, handle: u32) -> Option<u32> {
        memory
            .read_u32(handle)
            .or_else(|| self.world.static_read(handle))
            .or_else(|| self.self_handle_word(handle))
            .or_else(|| self.object_word(handle).flatten())
    }

    /// Word 1 of an engine handle used as an AI object names the engine
    /// object, which is the handle itself.
    fn self_handle_word(&self, address: u32) -> Option<u32> {
        let base = address.checked_sub(4)?;
        (base == PLAYER_HANDLE || object_from_handle(base).is_some()).then_some(base)
    }

    pub fn read_f32(&self, memory: &Memory<'_>, handle: u32) -> Option<f32> {
        self.read_u32(memory, handle).map(f32::from_bits)
    }

    pub fn write_u32(&mut self, memory: &mut Memory<'_>, handle: u32, value: u32) -> bool {
        memory.write_u32(handle, value) || self.world.static_write(handle, value)
    }

    pub fn write_f32(&mut self, memory: &mut Memory<'_>, handle: u32, value: f32) -> bool {
        self.write_u32(memory, handle, value.to_bits())
    }
}

/// What a script-held object reference names.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SysRef {
    Player,
    Object(ObjId),
}

pub type TrapFn = fn(&mut Ctx<'_>, &mut Memory<'_>, &mut [Slot; 16]) -> Result<(), Fault>;

/// The script [`Host`] for one object's thread: resolves traps through the
/// registry in [`crate::traps`].
pub struct Machine<'a> {
    pub ctx: Ctx<'a>,
    /// Keep going when a trap has no implementation (development).
    pub tolerate_missing: bool,
}

impl Host for Machine<'_> {
    fn frame_time(&self) -> f32 {
        self.ctx.world.frame_time
    }

    fn take_callbacks(&mut self) -> Vec<Callback> {
        std::mem::take(&mut self.ctx.me.pending)
    }

    fn patch_gate(&self) -> f32 {
        self.ctx
            .world
            .static_lookup(1, 0, 1)
            .and_then(|cell| self.ctx.world.static_read(cell + 12))
            .map_or(0.0, f32::from_bits)
    }

    fn peek(&self, address: u32) -> Option<u32> {
        if let Some(word) = self.ctx.object_word(address) {
            return word;
        }
        // Trigger 16's third argument is the effect FUN_1402c6b30 made, which
        // B_EX390 copies as an AI object: the word at +4 names an object. [I]
        // Taken as the object running, which started it.
        if let Some(d) = address
            .checked_sub(EFFECT_HANDLES)
            .filter(|d| *d < 0x0100_0000)
        {
            return Some(if d % 16 == 4 {
                object_handle(self.ctx.me.id)
            } else {
                0
            });
        }
        if let Some(offset) = address.checked_sub(LOCKON_RECORD).filter(|o| *o < 16) {
            let t = crate::sysobj::Target {
                id: self.ctx.env.lockon_target().unwrap_or(0),
                kind: -1,
                group: 0,
            };
            return Some(target_record_word(t, offset));
        }
        if let Some(d) = address
            .checked_sub(TARGET_DUP_HANDLES)
            .filter(|d| *d < 0x0100_0000)
        {
            // A copy of a target record (`trap_target_dup`): a slot is 16
            // bytes. A slot nobody holds reads as an empty record.
            let t = self
                .ctx
                .world
                .target_dups
                .get((d / 16) as usize)
                .copied()
                .flatten()
                .unwrap_or_default();
            return Some(target_record_word(t, d % 16));
        }
        self.ctx.world.static_read(address)
    }

    fn poke(&mut self, address: u32, value: u32) -> bool {
        if let Some(d) = address
            .checked_sub(TARGET_DUP_HANDLES)
            .filter(|d| *d < 0x0100_0000)
        {
            // A script writing into its copy of a target record: the group
            // (+4) and the search kind (+0xc).
            let Some(Some(t)) = self.ctx.world.target_dups.get_mut((d / 16) as usize) else {
                return false;
            };
            match d % 16 {
                4 => t.group = value as i32,
                0xc => t.kind = value as i32,
                _ => {}
            }
            return true;
        }
        if let Some(offset) = address.checked_sub(PLAYER_HANDLE).filter(|o| *o < 0x1000) {
            return self
                .ctx
                .world
                .player_proxy
                .as_mut()
                .is_some_and(|p| p.sys.poke_word(offset, value));
        }
        if let Some((id, offset)) = object_field(address) {
            if id == self.ctx.me.id {
                return self.ctx.me.sys.poke_word(offset, value);
            }
            return match self.ctx.world.objects.get_mut(id as usize) {
                Some(Some(o)) => o.sys.poke_word(offset, value),
                _ => self.ctx.world.in_list,
            };
        }
        self.ctx.world.static_write(address, value)
    }

    fn trap_flags(&self, table: u16, index: u16) -> Option<u32> {
        crate::trap_table::lookup(table, index).map(|t| t.flags)
    }

    fn trap(
        &mut self,
        memory: &mut Memory<'_>,
        table: u16,
        index: u16,
        args: &mut [Slot; 16],
    ) -> Result<(), Fault> {
        if let Some(t) = self.ctx.world.trace.as_mut() {
            t.push((table, index));
        }
        match crate::traps::lookup(table, index) {
            Some(f) => f(&mut self.ctx, memory, args),
            None => {
                self.ctx.world.missing.push((table, index));
                if self.tolerate_missing {
                    // Arguments are consumed; a returned value reads as zero.
                    args[0] = Slot::int(0);
                    Ok(())
                } else {
                    Err(Fault::Trap { table, index })
                }
            }
        }
    }
}

/// What a mission's script asked of the host (table 4).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MissionCall {
    /// `trap_mission_complete`, and its argument.
    Complete(i32),
    /// `trap_mission_failed`.
    Failed,
    /// `trap_mission_dead_boss`, and its argument.
    DeadBoss(i32),
    /// `trap_mission_exit`, and its argument.
    Exit(i32),
    /// `trap_mission_information` (FUN_1404334b0 -> FUN_1403a3f60): the
    /// message the information bar shows (FUN_14017b710). 0 is the
    /// mission's own objective, and only when its record has one; below 0
    /// nothing is asked.
    Information(i32),
    /// `trap_mission_return` (FUN_1403a3ec0): the failed state is lifted
    /// (+4 bit 4, the status bit 1, the mission lock) and the battle
    /// state redone (FUN_1403ab4a0).
    Return,
    /// `trap_mission_reset_pause_mode` (FUN_1403a3e90): the pause menu
    /// entry of the mission's kind is cleared (DAT_142a114a0 + 0x40 n).
    ResetPauseMode,
}

/// DAT_142a10500 bit 0 and the calls not yet carried out.
#[derive(Clone, Debug, Default)]
pub struct MissionState {
    pub locked: bool,
    pub calls: Vec<MissionCall>,
    /// The minigame records the score natives read and write (save+0x3db4,
    /// `{u8 state, u32 value}` by index, FUN_1403e6690); the host loads
    /// and stores them around a step.
    pub records: Vec<(u8, u32)>,
    /// The Struggle counts (save+0x3fc4, `u8[3][3]`: opponent, result).
    pub struggle: [u8; 9],
    /// World events `trap_worldflag_set` asked for (FUN_14041dcc0), for the
    /// host to mark (save+0x4038) and queue.
    pub world_events: Vec<u8>,
    /// The save record edits the area's world scripts ask for, for the host
    /// to carry out (natives 0:95..0:99).
    pub save_calls: Vec<SaveCall>,
}

/// A party record a script holds (`trap_saveram_get_partram`, 0:61): the
/// handle is this plus the character id it asked for.
pub const PARTRAM_HANDLES: u32 = script::EXTERN_SEGMENT + 0x0e00_0000;

/// A save edit a script asked for. `character` is the id the script gave
/// 0:61; the host maps it to its record (FUN_1403a14e0 -> FUN_1403e60c0).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SaveCall {
    /// 0:95 FUN_14041e7a0: record +0xe, the level-up ability column
    /// (Day 3's `tt_leveluptype`).
    LevelUpType { character: u8, column: u8 },
    /// 0:96 FUN_14041e7c0, 0:92 FUN_14041e740, 0:93 FUN_14041e760, 0:94
    /// FUN_14041e780: the record's byte at `at` raised by `n` (+8 the AP,
    /// +9 Strength, +0xa Magic, +0xb Defense bonus).
    AddStat { character: u8, at: u8, n: u8 },
    /// 0:75 FUN_14041def0 (`saveram_set_weapon`): record +0 and +2, the
    /// weapon and the second weapon (TT04's Struggle weapon pick).
    SetWeapon {
        character: u8,
        weapon: u16,
        second: u16,
    },
    /// 0:97 FUN_14041e8d0: with `from` 100 one of the item's stock goes
    /// (FUN_1403c4a40); otherwise the item leaves character `from`'s item
    /// slots (the last slot holding it is emptied).
    ItemReduce { item: u16, from: u32 },
    /// 0:98 FUN_14041df40: the ability (equipped) into the first free slot
    /// of form record `form` (FUN_1403a1410 -> FUN_1403a1680).
    FormAbility { form: u8, ability: u16 },
    /// 0:99 FUN_14041e7e0: the ability into the first free slot of the
    /// record, equipped when asked (FUN_1403a1330).
    AddAbility {
        character: u8,
        ability: u16,
        equip: bool,
    },
}

/// FUN_1403e1840: a trigger runs on a throw-away thread, with the object's
/// own thread as the running thread FUN_1403e1c80 sets (DAT_142a25048), so
/// the threads it starts (`trap_thread_start`, FUN_14041da20) and the kills
/// it asks for (FUN_1403e1f00) are that thread's children, ticked with it
/// later; the throw-away thread has none of its own to run.
pub fn run_trigger(
    world: &mut World,
    env: &dyn Env,
    obj: &mut Object,
    thread: &mut Thread,
) -> Exit {
    if let Some(main) = obj.script.main.as_mut() {
        thread.children = std::mem::take(&mut main.children);
    }
    let mut instance = std::mem::replace(&mut obj.script.instance, Instance::placeholder());
    let world_tolerates = world.tolerate_missing;
    let exit = {
        let mut machine = Machine {
            ctx: Ctx {
                world,
                me: obj,
                env,
            },
            tolerate_missing: world_tolerates,
        };
        script::run(&mut instance, thread, &mut machine, 1_000_000)
    };
    obj.script.instance = instance;
    if let Some(main) = obj.script.main.as_mut() {
        main.children.append(&mut thread.children);
    }
    if let Exit::Fault(f) = exit {
        obj.script.faults.push((thread.pc, f));
    }
    exit
}

/// Run one thread of `obj`'s script to its next yield.
pub fn run_thread(world: &mut World, env: &dyn Env, obj: &mut Object, thread: &mut Thread) -> Exit {
    let mut instance = std::mem::replace(&mut obj.script.instance, Instance::placeholder());
    let world_tolerates = world.tolerate_missing;
    let exit = {
        let mut machine = Machine {
            ctx: Ctx {
                world,
                me: obj,
                env,
            },
            tolerate_missing: world_tolerates,
        };
        script::tick_tree(&mut instance, thread, &mut machine, 1_000_000)
    };
    obj.script.instance = instance;
    if let Exit::Fault(f) = exit {
        obj.script.faults.push((thread.pc, f));
    }
    exit
}

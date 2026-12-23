//! Object lifecycle and the per-tick order of an enemy: creation and its
//! script triggers (FUN_1403b44d0), the script tick (FUN_1403b4460: the main
//! thread, then the act manager when the main thread has not ended) and the
//! act manager loop (FUN_1403ca550).

use crate::act::{self, Action};
use crate::env::Env;
use crate::motion::Effect;
use crate::script::{Callback, Instance, Slot, Thread};
use crate::sysobj::Sysobj;
use crate::world::{Event, ObjId, Object, ScriptSpace, World, object_handle, run_thread};

/// Script trigger keys (OBJ_INIT, OBJ_MAIN, OBJ_DAMAGE, OBJ_FALL ...).
pub const INIT: i32 = 0;
pub const MAIN: i32 = 1;
/// A mission script's main thread and the signal trigger
/// (FUN_1403a2c30's scripts, `ms_boss`).
pub const UNIT_MAIN: i32 = 3;
pub const UNIT_SIGNAL: i32 = 10;
pub const DAMAGE: i32 = 6;
pub const FALL: i32 = 13;
pub const LAND: i32 = 14;
pub const ATTACK: i32 = 15;
/// A guard turned one of its attacks back ([`Object::reflect`]).
pub const REFLECTED: i32 = 0x13;
/// A reaction command taken on the object (`obj_reaction_callback`'s too).
pub const REACTION: i32 = 11;
/// Triggers the motion events fire: frame event 1 (effect or sound) and 7.
pub const EVENT_EFFECT: i32 = 16;
pub const EVENT_SCRIPT: i32 = 17;

/// Frame slots of the object's threads (see [`crate::script`]).
const MAIN_SLOT: u32 = 0;
const ACT_SLOT: u32 = 1;
const EVENT_SLOT: u32 = 2;

#[derive(Debug)]
pub enum SpawnError {
    Program,
}

impl Object {
    /// FUN_1403b44d0: build the object around a script. OBJ_INIT runs to its
    /// first yield on a throw-away thread with the object as its argument; then
    /// the persistent OBJ_MAIN thread is created.
    pub fn spawn(
        world: &mut World,
        env: &dyn Env,
        id: ObjId,
        payload: &[u8],
        sys: Sysobj,
    ) -> Result<Object, SpawnError> {
        let instance = Instance::new(id, payload).ok_or(SpawnError::Program)?;
        let init = instance.trigger(INIT);
        let main = instance.trigger(MAIN);
        let (stack_bytes, temp_bytes) = (instance.stack_bytes, instance.temp_bytes);
        let mut obj = Object::bare(id);
        obj.sys = sys;
        obj.script = ScriptSpace {
            instance,
            stack_bytes,
            temp_bytes,
            main: None,
            main_ended: false,
            act_thread: None,
            act_generation: 0,
            faults: Vec::new(),
        };
        if init > 0 {
            let mut t = Thread::with_sizes(
                stack_bytes,
                temp_bytes,
                EVENT_SLOT,
                init,
                &[Slot::address(object_handle(id))],
            );
            run_thread(world, env, &mut obj, &mut t);
        }
        if main > 0 {
            obj.script.main = Some(Thread::with_sizes(
                stack_bytes,
                temp_bytes,
                MAIN_SLOT,
                main,
                &[],
            ));
        } else {
            obj.script.main_ended = true;
        }
        Ok(obj)
    }

    /// An object `sysobj_appear` builds: as [`Self::spawn`], with OBJ_INIT and
    /// the main thread left for its first update.
    pub fn spawn_later(id: ObjId, payload: &[u8], sys: Sysobj) -> Result<Object, SpawnError> {
        let instance = Instance::new(id, payload).ok_or(SpawnError::Program)?;
        let (stack_bytes, temp_bytes) = (instance.stack_bytes, instance.temp_bytes);
        let mut obj = Object::bare(id);
        obj.sys = sys;
        obj.script = ScriptSpace {
            instance,
            stack_bytes,
            temp_bytes,
            main: None,
            main_ended: false,
            act_thread: None,
            act_generation: 0,
            faults: Vec::new(),
        };
        obj.init_pending = true;
        Ok(obj)
    }

    /// A mission's script: no OBJ_INIT, and UNIT_MAIN for its main thread.
    pub fn spawn_unit(id: ObjId, payload: &[u8], sys: Sysobj) -> Result<Object, SpawnError> {
        let mut obj = Self::spawn_later(id, payload, sys)?;
        obj.init_pending = false;
        let main = obj.script.instance.trigger(UNIT_MAIN);
        if main > 0 {
            obj.script.main = Some(Thread::with_sizes(
                obj.script.stack_bytes,
                obj.script.temp_bytes,
                MAIN_SLOT,
                main,
                &[],
            ));
        } else {
            obj.script.main_ended = true;
        }
        Ok(obj)
    }

    /// The first update of an object made by a script (FUN_1403b44d0).
    fn run_pending_init(&mut self, world: &mut World, env: &dyn Env) {
        if !std::mem::take(&mut self.init_pending) {
            return;
        }
        let init = self.script.instance.trigger(INIT);
        let main = self.script.instance.trigger(MAIN);
        let (stack_bytes, temp_bytes) = (self.script.stack_bytes, self.script.temp_bytes);
        if init > 0 {
            let handle = object_handle(self.id);
            let mut t = Thread::with_sizes(
                stack_bytes,
                temp_bytes,
                EVENT_SLOT,
                init,
                &[Slot::address(handle)],
            );
            run_thread(world, env, self, &mut t);
        }
        if main > 0 {
            self.script.main = Some(Thread::with_sizes(
                stack_bytes,
                temp_bytes,
                MAIN_SLOT,
                main,
                &[],
            ));
        } else {
            self.script.main_ended = true;
        }
    }

    /// FUN_1403e1840: fire a trigger on a throw-away thread, run once.
    pub fn fire(&mut self, world: &mut World, env: &dyn Env, key: i32, args: &[Slot]) {
        let entry = self.script.instance.trigger(key);
        if entry <= 0 {
            return;
        }
        let mut t = Thread::with_sizes(
            self.script.stack_bytes,
            self.script.temp_bytes,
            EVENT_SLOT,
            entry,
            args,
        );
        crate::world::run_trigger(world, env, self, &mut t);
    }

    /// An attack's hit callback (`attack_set_hit_callback`): `entry` runs on a
    /// throw-away thread, until its first yield, with the script's own
    /// argument, the object the attack struck and one more word.
    pub fn run_hit_callback(
        &mut self,
        world: &mut World,
        env: &dyn Env,
        callback: (i32, u32),
        struck: u32,
    ) {
        let (entry, ai) = callback;
        if entry <= 0 {
            return;
        }
        let struck = world.ai_reference(struck);
        let mut t = Thread::with_sizes(
            self.script.stack_bytes,
            self.script.temp_bytes,
            EVENT_SLOT,
            entry,
            &[Slot::address(ai), Slot::address(struck), Slot::int(0)],
        );
        run_thread(world, env, self, &mut t);
    }

    /// Turn the act manager's requests into thread changes. Inside the
    /// interpreter callbacks are queued (it runs them after the trap); outside
    /// they run now.
    pub fn apply_actions(&mut self, world: Option<(&mut World, &dyn Env)>, actions: Vec<Action>) {
        let mut later = Vec::new();
        for action in actions {
            match action {
                Action::Kill => {
                    self.script.act_thread = None;
                    self.script.act_generation = self.script.act_generation.wrapping_add(1);
                }
                Action::Spawn { entry } => {
                    self.script.act_thread = Some(Thread::with_sizes(
                        self.script.stack_bytes,
                        self.script.temp_bytes,
                        ACT_SLOT,
                        i32::from(entry),
                        &[Slot::address(self.acts.ai_object)],
                    ));
                    self.script.act_generation = self.script.act_generation.wrapping_add(1);
                }
                Action::Callback { word, .. } => later.push(Callback {
                    entry: word,
                    args: vec![Slot::address(self.acts.ai_object)],
                }),
            }
        }
        match world {
            None => self.pending.extend(later),
            Some((world, env)) => {
                for cb in later {
                    let mut t = Thread::with_sizes(
                        self.script.stack_bytes,
                        self.script.temp_bytes,
                        EVENT_SLOT,
                        i32::from(cb.entry),
                        &cb.args,
                    );
                    run_thread(world, env, self, &mut t);
                }
            }
        }
    }

    /// Run a script entry on a throw-away thread of this object (the
    /// executable's FUN_1403e2000 with three AI object arguments).
    pub(crate) fn run_callback(
        &mut self,
        world: &mut World,
        env: &dyn Env,
        entry: i32,
        args: &[Slot],
    ) {
        let mut t = Thread::with_sizes(
            self.script.stack_bytes,
            self.script.temp_bytes,
            EVENT_SLOT,
            entry,
            args,
        );
        run_thread(world, env, self, &mut t);
    }

    /// An attack this object's script made struck `victim` (FUN_1403d1730):
    /// the attack records the strike, and the script's hit callback runs with
    /// the AI object it was registered with, the victim and the attack. The
    /// callback runs on `self`; an attack registered by another object calls
    /// that object's script instead.
    pub fn attack_struck(&mut self, world: &mut World, env: &dyn Env, slot: usize, victim: ObjId) {
        let Some(Some(a)) = world.attacks.get_mut(slot) else {
            return;
        };
        a.flags |= crate::attack::flag::STRUCK;
        let (callback, by) = (a.hit_callback, a.callback_object);
        let Some((entry, ai)) = callback else {
            return;
        };
        let args = [
            Slot::address(ai),
            Slot::address(object_handle(victim)),
            Slot::address(crate::world::ATTACK_HANDLES + 0x100 * slot as u32),
        ];
        self.run_callback_of(world, env, by, entry, &args);
    }

    /// BTLOBJ vt+0xe0 (FUN_1403f8d30 / FUN_1403dbbd0 -> FUN_140410ce0): an
    /// attack of this object reached `victim` (FUN_1403d1730 calls it after
    /// the hit whether or not the victim could be damaged); the script's
    /// OBJ_ATTACK gets the victim and the attack. An attack the motion made
    /// (a range-10 window, FUN_1403dafe0) has no object here: `slot` None
    /// stands a record of `param_id` in for the call.
    pub fn attack_reached(
        &mut self,
        world: &mut World,
        env: &dyn Env,
        victim: ObjId,
        slot: Option<usize>,
        param_id: i32,
    ) {
        if self.script.instance.trigger(ATTACK) <= 0 {
            return;
        }
        let (slot, transient) = match slot {
            Some(s) => (s, false),
            None => {
                let mut a =
                    crate::attack::Attack::new(Some(self.id), param_id, -1, 0, self.sys.team);
                world.attack_serial += 1;
                a.serial = world.attack_serial;
                (world.add_attack(a), true)
            }
        };
        let args = [
            Slot::address(object_handle(victim)),
            Slot::address(crate::world::ATTACK_HANDLES + 0x100 * slot as u32),
        ];
        self.fire(world, env, ATTACK, &args);
        if transient && let Some(s) = world.attacks.get_mut(slot) {
            *s = None;
        }
    }

    /// `reflecter`'s attack of ATKP `turner` met this one (FUN_1403d2140):
    /// it is marked reflected unless it passes (its row's RefactSelf 2), and
    /// the reflect callback runs with the AI object it was registered with,
    /// the attack and the other attack. That one has no object here: a record
    /// stands in for it while the callback runs, as in [`Self::attack_reached`].
    pub fn attack_reflected(
        &mut self,
        world: &mut World,
        env: &dyn Env,
        slot: usize,
        (reflecter, turner): (ObjId, i32),
        passes: bool,
    ) {
        let Some(Some(a)) = world.attacks.get_mut(slot) else {
            return;
        };
        a.reflect_count = a.reflect_count.wrapping_add(1);
        if !passes {
            a.flags |= crate::attack::flag::REFLECTED;
            a.reflecter = Some(reflecter);
        }
        let (callback, by) = (a.reflect_callback, a.callback_object);
        let Some((entry, ai)) = callback else {
            return;
        };
        let mut other = crate::attack::Attack::new(Some(reflecter), turner, -1, 0, 1);
        world.attack_serial += 1;
        other.serial = world.attack_serial;
        let other = world.add_attack(other);
        let handle = |i: usize| Slot::address(crate::world::ATTACK_HANDLES + 0x100 * i as u32);
        let args = [Slot::address(ai), handle(slot), handle(other)];
        self.run_callback_of(world, env, by, entry, &args);
        if let Some(s) = world.attacks.get_mut(other) {
            *s = None;
        }
    }

    /// Run a callback on the object that registered it: `self`, or one of the
    /// world's.
    fn run_callback_of(
        &mut self,
        world: &mut World,
        env: &dyn Env,
        by: Option<ObjId>,
        entry: i32,
        args: &[Slot],
    ) {
        match by {
            Some(id) if id != self.id => {
                world.run_callback_on(env, id, entry, args);
            }
            _ => self.run_callback(world, env, entry, args),
        }
    }

    /// One frame of this object's script (FUN_1403b4460).
    /// The script's main thread only: a summon taking part in its limit,
    /// whose think and acts the hooked limit blocks (FUN_1401b15f0 with
    /// FUN_1403d7280).
    pub fn tick_main(&mut self, world: &mut World, env: &dyn Env) {
        self.run_pending_init(world, env);
        let Some(mut main) = self.script.main.take() else {
            return;
        };
        run_thread(world, env, self, &mut main);
        if main.finished() {
            self.script.main_ended = true;
        } else {
            self.script.main = Some(main);
        }
    }

    pub fn tick_script(&mut self, world: &mut World, env: &dyn Env) {
        let Some(mut main) = self.script.main.take() else {
            return;
        };
        run_thread(world, env, self, &mut main);
        if main.finished() {
            self.script.main_ended = true;
        } else {
            self.script.main = Some(main);
            self.tick_acts(world, env);
        }
    }

    /// A shout reached this object (FUN_1403ca950): if its act table has an
    /// act of that name, the act's timeout routine runs with this object's AI
    /// object and the shouter's.
    pub fn deliver_shout(&mut self, world: &mut World, env: &dyn Env, name: &[u8], shouter: u32) {
        let Some(index) = self.acts.find(name) else {
            return;
        };
        let timeout = self.acts.table[index].timeout;
        if timeout == 0 {
            return;
        }
        let args = [Slot::address(self.acts.ai_object), Slot::address(shouter)];
        self.run_callback(world, env, i32::from(timeout), &args);
    }

    /// FUN_1403ca550.
    fn tick_acts(&mut self, world: &mut World, env: &dyn Env) {
        if !self.acts.has_table {
            return;
        }
        // A shout that came with a delay arrives when its timer runs out.
        if let Some(pending) = self.acts.pending_shout.as_mut() {
            pending.timer -= world.frame_time;
            if pending.timer <= 0. {
                let done = self.acts.pending_shout.take().expect("pending shout");
                self.deliver_shout(world, env, &done.name, done.shouter);
            }
        }
        self.acts.flags |= act::JUST_STARTED;
        let mut highest = 0u16;
        loop {
            if !self.acts.locked() && self.sys.act_paused {
                return;
            }
            let mut actions = Vec::new();
            let started = self.acts.pop(&mut actions);
            self.apply_actions(Some((world, env)), actions);
            if !started && self.acts.flags & act::JUST_STARTED == 0 {
                return;
            }
            let flags = self.acts.flags;
            self.acts.flags &= !act::JUST_STARTED;
            if self.script.act_thread.is_none() {
                continue;
            }
            if flags & act::GATED != 0 {
                // What is attached to another (+0x6a0, FUN_1403da520) need
                // not stand on the ground.
                let blocked = self.sys.attached.is_none() && self.sys.air_blocked();
                if blocked || self.sys.no_control() {
                    return;
                }
                self.acts.flags &= !act::GATED;
            }
            highest = highest.max(self.acts.priority);
            if highest < 300 && self.sys.hit_stunned() {
                return;
            }
            let generation = self.script.act_generation;
            let mut thread = self.script.act_thread.take().expect("act thread");
            run_thread(world, env, self, &mut thread);
            let replaced = generation != self.script.act_generation;
            let ended = thread.finished();
            if !replaced && !ended {
                self.script.act_thread = Some(thread);
            }
            if ended && self.acts.flags & act::JUST_STARTED == 0 {
                let mut actions = Vec::new();
                self.acts.thread_ended(&mut actions);
                self.apply_actions(Some((world, env)), actions);
            }
        }
    }

    /// FUN_1403da250: the object is let go. It goes back to the physics
    /// mode it was caught in (+0x6a8) [I: the ground mode], and the routine
    /// its attach was given (`obj_attach`'s fifth argument) runs at once
    /// with that call's object (FUN_1403e2000), in the script that made the
    /// attach (B_CA030 lets its bomb B_CA060 go with a routine of its own).
    pub fn detach(&mut self, world: &mut World, env: &dyn Env) {
        let Some(a) = self.sys.attached.take() else {
            return;
        };
        self.sys.to_ground_mode();
        if let Some((entry, ai, by)) = a.callback {
            self.run_callback_of(world, env, Some(by), entry, &[Slot::address(ai)]);
        }
    }

    /// The same for Sora, carried by this world's scripts; this object is the
    /// one the host runs itself, outside the list.
    pub fn let_go_of_player(&mut self, world: &mut World, env: &dyn Env) {
        let Some(sora) = world.player_proxy.as_deref_mut() else {
            return;
        };
        let Some(a) = sora.sys.attached.take() else {
            return;
        };
        sora.sys.to_ground_mode();
        if let Some((entry, ai, by)) = a.callback {
            self.run_callback_of(world, env, Some(by), entry, &[Slot::address(ai)]);
        }
    }

    /// [`Object::hold_or_let_go`] for Sora, carried by this world's scripts
    /// (Dark Thorn's grab: the throw waits until its motion's range 13 ends).
    /// This object is the one the host runs itself, outside the list.
    pub fn hold_or_let_go_of_player(&mut self, world: &mut World, env: &dyn Env) {
        let sora = world.player_proxy.as_deref();
        let Some(a) = sora.and_then(|p| p.sys.attached) else {
            return;
        };
        if a.flags & 1 == 0 || a.to == crate::world::PLAYER_OBJECT {
            return;
        }
        let holder = if a.to == self.id {
            Some(&self.sys)
        } else {
            let o = world.objects.get(a.to as usize);
            o.and_then(|o| o.as_deref()).map(|o| &o.sys)
        };
        if !holder.is_some_and(|s| !s.gone && s.motion.flags.word & 0x8000 != 0) {
            self.let_go_of_player(world, env);
        }
    }

    /// The attach test at the head of every class's pre-update
    /// (FUN_1403b4980): an attachment made with flag bit 0 lasts only while
    /// its holder is there and the holder's motion has range 13 (+0x18c bit
    /// 15); otherwise the object is let go. Every class's object: Peter
    /// Pan rides Sora's captured motions in his limit, and M_EX770's Snag
    /// (`obj_attach(robot, Sora, 0x4002, 1)`) lasts while Sora's captures
    /// 253-256 hold their range-13 windows.
    pub fn hold_or_let_go(&mut self, world: &mut World, env: &dyn Env) {
        let Some(a) = self.sys.attached else {
            return;
        };
        if a.flags & 1 == 0 {
            return;
        }
        let range = |s: &Sysobj| !s.gone && s.motion.flags.word & 0x8000 != 0;
        let held = if a.to == crate::world::PLAYER_OBJECT {
            // Sora's captured motions are his kit's: the host says whether
            // his motion holds the range now, or (a limit's stand-in) their
            // range 13 is its table (`World::capture_holds`).
            env.player_motion_holds().unwrap_or(false)
                || world.player_proxy.as_deref().is_some_and(|p| {
                    range(&p.sys) || p.sys.capture.is_some_and(|c| world.capture_holds_now(&c))
                })
        } else {
            world
                .objects
                .get(a.to as usize)
                .and_then(|o| o.as_deref())
                .is_some_and(|o| range(&o.sys))
        };
        if !held {
            self.detach(world, env);
        }
    }

    /// One frame, in the executable's order: the motion clock and its events,
    /// the script (main thread, then acts), then root motion and physics.
    pub fn tick(&mut self, world: &mut World, env: &dyn Env) {
        self.run_pending_init(world, env);
        // FUN_1403bfd30: the timed stop requests count down (FUN_14040a830)
        // before the stop test.
        self.sys.stop.tick(world.frame_time);
        self.decay_revenge(world.frame_time);
        self.hold_or_let_go(world, env);
        // The tail of BTLOBJ vt+0x10, FUN_1403b4980: the movement request
        // (+0x10 direction, +0x1c speed) lasts one tick; a script that wants
        // to keep moving sets it again. A hooked object's thread is stepped
        // inside its own update (FUN_1403d7280), after this and before its
        // physics; here the hooker's tick steps it earlier, so a hooked
        // object keeps the request for its physics and drops it after
        // (B_EX170_LAST walks Riku by the pad so, L1794).
        let hooked = self.sys.hook.is_some();
        if !hooked {
            self.sys.move_direction = [0.; 3];
            self.sys.move_speed = 0.;
        }
        self.sys.begin_tick(env);
        self.carry_out_motion_effects(world, env);
        // FUN_1401b15f0: a friend's think runs before its acts (FUN_1403b4f80),
        // so a script's movement request has the last word.
        self.tick_friend(world, env);
        self.tick_script(world, env);
        self.tick_threads(world, env);
        self.sys.defer_ground = true;
        self.sys.end_tick(env);
        if hooked {
            self.sys.move_direction = [0.; 3];
            self.sys.move_speed = 0.;
        }
        self.finish_ground(world, env);
    }

    /// FUN_1403ba4c0: it offers its reaction commands. Not while its script
    /// has them off (`obj_set_flag(6)`, +0x120 bit 6) or range 0x22 of its
    /// motion holds (+0x18c bit 27).
    pub fn reacts(&self) -> bool {
        self.targetable()
            && self.sys.flags & 1 << 6 == 0
            && self.sys.motion.flags.word & 0x800_0000 == 0
    }

    /// FUN_1403ba7d0 besides a zero weight: nothing pushes it. Its script
    /// says so (`obj_set_flag(2)`, +0x120 bit 2), range 0x1f of its motion
    /// does (+0x18c bit 25), its mode does (+0xc bit 2), or it is carried.
    pub fn push_fixed(&self) -> bool {
        self.sys.flags & 1 << 2 != 0
            || self.sys.motion.flags.word & 0x200_0000 != 0
            || self.sys.attached.is_some()
            || self.sys.mode_flags() & 4 != 0
    }

    /// FUN_1403b9090's ground transition, after the solve: the act manager's
    /// event (FUN_1403ca1d0: 1 leaving the ground, 2 landing), then the
    /// script's trigger 0xd or 0xe (FUN_1403e1840, no arguments), then the
    /// engine's own leave or land, each only while `+0x120` bit 26 (leave) or
    /// 27 (land) stays clear: `obj_exec_fall` and `obj_exec_land` set them
    /// when the script has done the move itself (Soldier's OBJ_FALL jumps
    /// with height 0 and plays its fall motion).
    fn finish_ground(&mut self, world: &mut World, env: &dyn Env) {
        let Some(ground) = self.sys.ground.take() else {
            return;
        };
        let (landing, bit, trigger) = match ground {
            crate::sysobj::Ground::Leave => (false, 0x400_0000, 0xd),
            crate::sysobj::Ground::Land | crate::sysobj::Ground::RangeLand => {
                (true, 0x800_0000, 0xe)
            }
        };
        let actions = self.acts.ground_event(landing);
        self.apply_actions(Some((world, env)), actions);
        if self.sys.flags & bit == 0 {
            self.fire(world, env, trigger, &[]);
        }
        if self.sys.flags & bit == 0 {
            let clips = env.clips(self.sys.model);
            if ground == crate::sysobj::Ground::RangeLand {
                self.sys.land_on_range(clips);
            } else if landing {
                self.sys.land(clips);
            } else {
                self.sys.finish_leave(clips);
            }
        }
        self.sys.leave_velocity = None;
    }

    /// One step of each side thread of this object's program (the magic
    /// task FUN_1403c55f0, skipped while DAT_142a11400 bit 5 holds; the
    /// hooked object's FUN_1403d7280). A hook its holder dropped (a new
    /// hook or `obj_hook_stop`) is gone; a thread whose code returned is
    /// unlinked, and a finished hook frees its holder's slot
    /// (FUN_1403d6f80). [I] All are stepped here, after the script.
    pub fn tick_threads(&mut self, world: &mut World, env: &dyn Env) {
        if self.threads.is_empty() || world.status & 1 << 5 != 0 {
            return;
        }
        let mut kept = Vec::new();
        for mut t in std::mem::take(&mut self.threads) {
            if let Some(holder) = t.hooked
                && self.hook_of(world, holder) != Some(t.handle)
            {
                continue;
            }
            // FUN_1403d7280: a hook waits while its holder's motion holds
            // range 0x15 (+0x18c bit 18): F_TR030's Freeze lets Sora's
            // capture reach its marks before the hook's own wait starts.
            if let Some(holder) = t.hooked
                && self.holder_word(world, env, holder) & 0x4_0000 != 0
            {
                kept.push(t);
                continue;
            }
            run_thread(world, env, self, &mut t.thread);
            if !t.thread.finished() {
                kept.push(t);
            } else if let Some(holder) = t.hooked {
                self.clear_hook(world, holder, t.handle);
            }
        }
        // Threads the steps started come after the old ones.
        kept.append(&mut self.threads);
        self.threads = kept;
    }

    /// The +0x18c word of a hook's holder; for Sora his own clip's range
    /// 0x15 this tick (his stand-in is refreshed only when a script reads
    /// him, and a held hook does not).
    fn holder_word(&self, world: &World, env: &dyn Env, holder: ObjId) -> u32 {
        if holder == self.id {
            return self.sys.motion.flags.word;
        }
        if holder == crate::world::PLAYER_OBJECT {
            // A capture of his the host has not played yet: the exe starts
            // it at once with its ranges (FUN_1403c8a40), so the hook waits
            // to read them (F_TR160's Freeze hooks with no wait of its own).
            if world.player_capture_unplayed {
                return 0x4_0000;
            }
            return match env.player_motion_ranges() {
                Some((ranges, _)) if !world.player_scripted => {
                    if ranges & 0x10 != 0 {
                        0x4_0000
                    } else {
                        0
                    }
                }
                _ => world
                    .player_proxy
                    .as_ref()
                    .map_or(0, |o| o.sys.motion.flags.word),
            };
        }
        world
            .objects
            .get(holder as usize)
            .and_then(|o| o.as_ref())
            .map_or(0, |o| o.sys.motion.flags.word)
    }

    fn hook_of(&self, world: &World, holder: ObjId) -> Option<u32> {
        if holder == self.id {
            return self.sys.hook;
        }
        if holder == crate::world::PLAYER_OBJECT {
            return world.player_proxy.as_ref()?.sys.hook;
        }
        world.objects.get(holder as usize)?.as_ref()?.sys.hook
    }

    fn clear_hook(&mut self, world: &mut World, holder: ObjId, handle: u32) {
        let sys = if holder == self.id {
            Some(&mut self.sys)
        } else if holder == crate::world::PLAYER_OBJECT {
            world.player_proxy.as_mut().map(|o| &mut o.sys)
        } else {
            world
                .objects
                .get_mut(holder as usize)
                .and_then(|o| o.as_mut())
                .map(|o| &mut o.sys)
        };
        if let Some(s) = sys
            && s.hook == Some(handle)
        {
            s.hook = None;
        }
    }

    /// BTLOBJ vt+0x10 of the enemy classes (FUN_1403db440 / FUN_1403dbbf0),
    /// before the motion step: the revenge gauge falls by the frame time,
    /// not below 0, while the act manager is active and the running act is
    /// not still waiting on its gate.
    pub fn decay_revenge(&mut self, frame_time: f32) {
        let s = &mut self.sys;
        if s.class_flags & crate::sysobj::class_flag::ENEMY != 0
            && s.revenge_decays(&self.acts)
            && self.acts.flags & act::GATED == 0
            && s.revenge > 0.
        {
            s.revenge = (s.revenge - frame_time).max(0.);
        }
    }

    /// A summon's kn::Friend update (FUN_1401b15f0): the think, then what
    /// it asked for: a script label (FUN_1403caa90) or a command for the
    /// host (FUN_1401b7d90).
    pub fn tick_friend(&mut self, world: &mut World, env: &dyn Env) {
        if self.friend.is_none() || self.sys.gone {
            return;
        }
        let id = self.id;
        let requests = crate::friend::tick(world, id, self, env);
        if let Some(label) = requests.label {
            let actions = self.acts.start_if_not_outranked(label);
            self.apply_actions(Some((world, env)), actions);
        }
        if let Some((index, target)) = requests.command {
            world.events.push(Event::Service {
                name: "friend_use_command",
                object: Some(id),
                other: Some(target),
                words: [index, 0, 0, 0, 0, 0, 0, 0],
                vector: None,
            });
        }
    }

    /// What the motion events asked for: take-off, and the script triggers
    /// 0x10 (`id`, effect handle) and 0x11 (`p0`, `p1`).
    pub fn carry_out_motion_effects(&mut self, world: &mut World, env: &dyn Env) {
        let effects = std::mem::take(&mut self.sys.effects);
        for effect in effects {
            match effect {
                Effect::Takeoff => self.sys.take_off(env),
                Effect::JumpMode7 => self.sys.enter_mode7(),
                // FUN_14040dd70 cases 0x17 / 0x18, unless leaving (+0x9b8 bit 4).
                Effect::AlphaFade { to, ticks } => {
                    if !self.sys.left {
                        self.sys.fade.start(1. - to, to, f32::from(ticks));
                    }
                }
                // FUN_14040dd70 cases 0x1a / 0x1b: the group's bit, and for
                // the fade out FUN_1403cd670's colour 0x00808080.
                Effect::PartsHide { group, ticks } => {
                    let mask = 1 << (group & 31);
                    self.sys.set_parts_color(mask, 0x80_8080, f32::from(ticks));
                }
                Effect::PartsShow { group, ticks } => {
                    let mask = 1 << (group & 31);
                    self.sys.reset_parts_color(mask, f32::from(ticks));
                }
                // FUN_14040dd70 cases 0xd / 0xe -> vt+0xa0 (FUN_1403dad90 for
                // the ZAKO / ENEMY classes): a request to the object's voice
                // player (+0xbb4, YS::VOICE_IOP; FUN_1403ce580 keeps the
                // higher priority). [I] The +0x6c8 bit 0 test is not
                // modelled: every class here is a STDOBJ.
                Effect::Voice { id, arg } => world.events.push(Event::Voice {
                    object: self.id,
                    id: i32::from(id),
                    arg: i32::from(arg),
                }),
                // FUN_1403c7db0: an id the script switched off
                // (`obj_motion_disable_anmatr_effect`) starts nothing and
                // tells the script nothing.
                Effect::EffectOrSound { id }
                    if crate::traps::motion_effect::listed(
                        &self.sys.motion_effect_off,
                        i32::from(id),
                    ) => {}
                Effect::EffectOrSound { id } => {
                    let handle = world.next_effect_handle();
                    world.events.push(Event::MotionEffect {
                        object: self.id,
                        id,
                        handle,
                    });
                    self.fire(
                        world,
                        env,
                        EVENT_EFFECT,
                        &[
                            Slot::address(object_handle(self.id)),
                            Slot::int(i32::from(id)),
                            Slot::address(handle),
                        ],
                    );
                }
                Effect::ScriptEvent { p0, p1 } => self.fire(
                    world,
                    env,
                    EVENT_SCRIPT,
                    &[
                        Slot::address(object_handle(self.id)),
                        Slot::int(i32::from(p0)),
                        Slot::int(i32::from(p1)),
                    ],
                ),
                // FUN_14040d810 case 0x18: +0x108, the steering modes' inertia
                // (FUN_1403b7ad0 in FUN_1403cbdd0 and FUN_140421c80).
                Effect::SetSpeed { value } => {
                    self.sys.event_speed = f32::from(value) * 0.01;
                    if let Some(steer) = self.sys.steer.as_mut() {
                        steer.inertia = self.sys.event_speed;
                    }
                }
                Effect::SetParameter { value } => self.sys.event_parameter = u32::from(value),
                Effect::PatternBit { word, bit } => {
                    if word == 0 {
                        self.sys.pattern_a |= 1 << bit;
                    } else {
                        self.sys.pattern_b |= 1 << bit;
                    }
                }
                Effect::Revenge => {
                    // FUN_14040dd70 case 0x1c: an enemy-class object whose
                    // gauge reached its limit starts `revenge` by name
                    // (FUN_1403cac50: no priority compare).
                    let s = &self.sys;
                    if s.class_flags & crate::sysobj::class_flag::ENEMY != 0
                        && s.revenge >= s.karma_limit
                    {
                        let actions = self.acts.start(b"revenge");
                        self.apply_actions(Some((world, env)), actions);
                    }
                }
                Effect::ReactionGroup { kind, p0, p1 } => {
                    self.sys.reaction_groups.range_event(kind, p0, p1)
                }
                // Turning toward a target, for battle objects (+0x6c8 bit 1):
                // range 0x16 (FUN_14040d810 -> FUN_1403d4b90) and frame event
                // 0xf (FUN_14040dd70 -> FUN_1403d4b80) toward the object's own
                // target record (+0xbf8); range 28 (FUN_1403d4b10) and frame
                // event 21 (FUN_1403d4aa0) toward the player's (+0xdc8), which
                // only Sora's object (a limit scene's) turns by here. Each is
                // FUN_1403d3a90: beyond 50 units horizontally (DAT_1405b532c)
                // the heading turns toward the target point by up to the
                // parameter in degrees (FUN_1403b9f70); a frame event's 0
                // faces it at once (FUN_1403d3970 -> FUN_1403b65c0). A valid
                // record sets `+0x194` bit 3. Range parameters come first; a
                // frame event's come after its motion slot.
                Effect::Other {
                    range,
                    kind,
                    ref params,
                } if self.sys.class_flags & crate::sysobj::class_flag::BATTLE != 0
                    && (range && kind == 0x16 || !range && kind == 0xf)
                    || self.id == crate::world::PLAYER_OBJECT
                        && (range && kind == 28 || !range && kind == 21) =>
                {
                    let degrees = params.get(usize::from(!range)).copied().unwrap_or(0);
                    if let Some(at) = env.target_position(self.sys.target.id) {
                        self.sys.motion.flags.word3 |= 8;
                        let d = [at[0] - self.sys.position[0], at[2] - self.sys.position[2]];
                        if d[0].hypot(d[1]) > 50. {
                            let delta = crate::sysobj::wrap(d[0].atan2(d[1]) - self.sys.yaw);
                            // FUN_1403b9f70: up to twice the parameter a
                            // tick (DAT_1405b18ec); FUN_1403b6560 makes the
                            // new heading the wished one too.
                            let turn = if !range && degrees == 0 {
                                delta
                            } else {
                                let limit = f32::from(degrees).to_radians() * 2.;
                                delta.clamp(-limit, limit)
                            };
                            self.sys.yaw = crate::sysobj::wrap(self.sys.yaw + turn);
                            self.sys.wish_yaw = Some(self.sys.yaw);
                        }
                    }
                }
                Effect::Other {
                    range,
                    kind,
                    params,
                } => world.events.push(Event::MotionEvent {
                    object: self.id,
                    range,
                    kind,
                    params,
                }),
            }
        }
    }
}

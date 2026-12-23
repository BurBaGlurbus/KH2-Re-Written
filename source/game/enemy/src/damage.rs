//! Damage handling around a script object, translated from the executable
//! (Steam build 15194255): the enemy classes' hit slot (BTLOBJ vt+0xc0,
//! FUN_1403dbb90 -> FUN_140410d60), damage application with the kill veto
//! (FUN_1403d3ba0, FUN_1403d35f0), the HP change and death (FUN_1403d2eb0,
//! vt+0xb0), the `patn` reaction override (FUN_1403ee9b0) and the reaction
//! (FUN_1403d2fe0). The damage formula and reaction classes are the player
//! crate's translations; here they are applied to an [`Object`].
//!
//! [U] Element status effects, the mission hit counter, the damage voice and
//! the map scripts' damage broadcast (FUN_1403f47b0) belong to the host.

use crate::env::Env;
use crate::object::DAMAGE;
use crate::script::Slot;
use crate::sysobj::{Reaction, Sysobj, Vec3, class_flag, hlen, state_flag};
use crate::traps::target::PLAYER_TARGET;
use crate::world::{Event, Object, World, object_handle};
use player::{actor_physics, combat};

/// Where the damage record sits in its object's handle space.
pub const DAMAGE_RECORD_OFFSET: u32 = 0x400;

/// The motion a Light Cycle rider's death plays (FUN_140419d10).
const CYCLE_CRASH: usize = 16;

/// `+0x124` bit 17: the blow came from a finisher (FUN_1403d2fe0 case 4).
const FINISH_BLOW: u32 = 1 << 17;

/// The damage record's handle (the argument OBJ_DAMAGE receives).
pub fn damage_handle(id: u32) -> u32 {
    object_handle(id) + DAMAGE_RECORD_OFFSET
}

impl Sysobj {
    /// The heading the record's direction gives: away from the attack with
    /// the attack behind the object (`true`), toward it otherwise
    /// (FUN_1403b56e0, FUN_140140200, FUN_1403b6420).
    fn face_damage(&mut self) -> bool {
        let d = self.damage_direction;
        let back = self.yaw.sin() * d[0] + self.yaw.cos() * d[2] >= 0.;
        let (x, z) = if back { (d[0], d[2]) } else { (-d[0], -d[2]) };
        if x != 0. || z != 0. {
            self.yaw = x.atan2(z);
            self.wish_yaw = None;
        }
        back
    }

    /// `first`, or (FUN_1403c7d30) `other` when the motion set has no `first`.
    fn present(clips: &dyn crate::env::Clips, first: usize, other: usize) -> usize {
        if clips.length(first) != 0 {
            first
        } else {
            other
        }
    }

    /// FUN_1403d43b0: motions 10 to 13 by side and height (DAT_14074c390),
    /// with the other height when the set lacks it.
    fn flinch(&mut self, clips: &dyn crate::env::Clips) {
        let d = self.damage_direction;
        let back = self.yaw.sin() * d[0] + self.yaw.cos() * d[2] >= 0.;
        let base = if back { 12 } else { 10 };
        let (first, other) = if self.damage_high {
            (base, base + 1)
        } else {
            (base + 1, base)
        };
        self.reaction = Reaction::Flinch;
        self.flinch_next = 0;
        self.motion_start(Self::present(clips, first, other), 0., clips);
    }

    /// FUN_1403d3840: motion 14 toward the attack or 15 away from it
    /// (DAT_1405c63f8), with `next` behind it.
    fn air_flinch(&mut self, next: usize, clips: &dyn crate::env::Clips) {
        let back = self.face_damage();
        let (first, other) = if back { (15, 14) } else { (14, 15) };
        self.reaction = Reaction::Flinch;
        self.flinch_next = next;
        self.motion_start(Self::present(clips, first, other), 0., clips);
    }

    /// The knock slide along the damage record's direction.
    fn damage_knock(&mut self, strength: f32) {
        self.push(horizontal(self.damage_direction), strength);
    }

    /// FUN_1403ba190: whether a hit can slide or throw the object. It needs
    /// a body against the map (its model has a collision entry of kind 0 or
    /// 4), map collision (+0x120 bit 0 clear) and nothing that carries it,
    /// or +0x6c8 bit 27; and +0x120 bit 7 is off. The Hydra has no such
    /// body: it stays where it stands.
    pub fn can_be_pushed(&self) -> bool {
        let meets_the_map =
            self.map_body.is_some() && self.flags & 1 == 0 && self.attached.is_none();
        (meets_the_map || self.class_flags >> 27 & 1 != 0) && self.flags >> 7 & 1 == 0
    }

    /// FUN_1403d4960: the slide, for an object that can be pushed. A battle
    /// sheet's own addition (+0x1c8) goes onto every strength; a negative
    /// strength turns the direction round.
    pub fn push(&mut self, direction: Vec3, strength: f32) {
        if self.can_be_pushed() {
            let bonus = if self.sheet.is_some() {
                self.hitback_addition as f32
            } else {
                0.
            };
            self.knock = actor_physics::Knock::new(direction, strength, bonus);
        }
    }

    /// FUN_1403d4800: the slide's counterpart in the air, a jump 50 high along
    /// `direction` at the strength times HitBackToJump, behind the same gate.
    pub(crate) fn air_knock(&mut self, direction: Vec3, strength: f32) {
        if self.can_be_pushed() {
            let speed = strength * self.sstm.hit_back_to_jump;
            self.jump_motions = crate::sysobj::JumpMotions::default();
            self.steer = None;
            self.fly = None;
            self.fly_blow = None;
            self.airborne = true;
            self.start_jump(direction, 50., speed);
        }
    }

    /// FUN_1403ba9a0: a jump mode, a range with `+0x18c` bit 5 or 24, or
    /// `+0x120` bit 23.
    pub fn damage_in_air(&self) -> bool {
        self.mode_flags() & 1 != 0
            || self.motion.flags.word & 0x100_0020 != 0
            || self.flags >> 23 & 1 != 0
    }

    /// FUN_1403d4260 (`enemy_exec_damage_small`, and reaction class 3 of
    /// FUN_1403d2fe0). In the air: the aerial flinch with motion 4 behind it
    /// and (FUN_1403d4800 -> the mode's slot 3, FUN_140409ad0 in every mode:
    /// FUN_1403cbb00 and mode 1) a jump 50 high at the strength times
    /// HitBackToJump, which lands as any armed jump does.
    pub(crate) fn exec_damage_small(&mut self, strength: f32, clips: &dyn crate::env::Clips) {
        if self.mode_flags() & 0x10 != 0 {
            // Held (modes 0xe / 0xf): the flinch goes back to the held
            // motion (+0xd08, FUN_14040fbf0's).
            let held = self.magnet.map_or(0, |m| m.motion);
            self.air_flinch(held, clips);
            self.damage_knock(strength);
        } else if self.damage_in_air() {
            self.air_flinch(4, clips);
            self.air_knock(horizontal(self.damage_direction), strength);
        } else {
            self.end_fly_blow();
            self.flinch(clips);
            self.damage_knock(strength);
        }
        self.damage_exec = true;
    }

    /// FUN_1403d3f50 (`enemy_exec_damage_blow`, and reaction class 4 of
    /// FUN_1403d2fe0): `front` with the attack before the object, `back`
    /// with it behind; thrown along the record's direction, then the mode
    /// FUN_140409d30 picks: 4, or 8 for an object flying or in a range with
    /// `+0x18c` bit 6.
    pub(crate) fn exec_damage_blow(
        &mut self,
        front: usize,
        back: usize,
        up: f32,
        speed: f32,
        clips: &dyn crate::env::Clips,
    ) {
        let behind = self.face_damage();
        let motion = if behind { back } else { front };
        let d = horizontal(self.damage_direction);
        let flying = self.mode_flags() & 2 != 0 || self.motion.flags.word >> 6 & 1 != 0;
        let steer = self.steer;
        self.knock = None;
        self.jump = None;
        self.mode7 = false;
        self.hop = None;
        self.steer = None;
        self.fly = None;
        self.pending_fly = None;
        self.fly_blow = None;
        self.blow = None;
        self.sampler.reset();
        if flying {
            let velocity = [d[0] * speed, up * self.sstm.fly_blow_up, d[2] * speed];
            let [x, y, z] = velocity;
            self.fly_blow = Some(crate::sysobj::FlyBlow {
                velocity,
                stop: (x * x + y * y + z * z).sqrt() * self.sstm.fly_blow_stop,
                steer,
            });
            self.reaction = Reaction::FlyBlow;
        } else {
            self.blow = Some(actor_physics::Blow::new(
                [d[0] * speed, up, d[2] * speed],
                &self.sstm,
            ));
            self.airborne = true;
            self.reaction = Reaction::Blow { land: motion + 1 };
        }
        self.motion_start(motion, 0., clips);
        self.damage_exec = true;
    }

    /// FUN_1403d4120 (`enemy_exec_damage_hitback`): the knock slide alone.
    pub(crate) fn exec_damage_hitback(&mut self, strength: f32) {
        self.damage_knock(strength);
        self.damage_exec = true;
    }

    /// FUN_1403d4140 (`enemy_exec_damage_large`, and reaction class 14 of
    /// FUN_1403d2fe0): motion 24 with the attack behind, else 23; idle
    /// behind it; the knock slide.
    pub(crate) fn exec_damage_large(&mut self, strength: f32, clips: &dyn crate::env::Clips) {
        let back = self.face_damage();
        self.reaction = Reaction::Flinch;
        self.flinch_next = 0;
        self.motion_start(if back { 24 } else { 23 }, 0., clips);
        self.damage_knock(strength);
        self.damage_exec = true;
    }
}

/// One hit as the attack hands it to its target (the damage record
/// FUN_1403d23c0 builds).
#[derive(Clone, Copy, Debug)]
pub struct Hit<'a> {
    /// From the attack toward the target (horizontal is enough).
    pub direction: Vec3,
    /// The struck shape is a high one (the LOW flinch plays otherwise).
    pub high: bool,
    pub attack: &'a combat::AttackParams,
    pub attacker: &'a combat::AttackerStats,
    pub difficulty: combat::Difficulty,
    /// The ATKP id (`damage_attack_param_id`).
    pub param_id: u32,
    /// ATKP RevengeDamage (+0x2a).
    pub revenge: u8,
    /// ATKP +0x2b: a Light Cycle rider's reaction.
    pub tr_reaction: u8,
    /// The HP pool the struck shape names (+0x25, the shape's parts byte).
    pub pool: u8,
    /// The attacker is the controlled leader (+0x6c8 bit 7) or a party
    /// member (bit 14).
    pub by_leader: bool,
    pub by_party: bool,
}

/// FUN_1403ee9b0: the `patn` rows (00battle.bin; byte 0 the pattern bit,
/// byte 1 + r the replacement for original reaction r, 0xff none) whose bit
/// is in the active mask rewrite the reaction; later rows win. Bit 2 needs a
/// party-member attacker, bit 7 a grounded object and bit 8 one in the air
/// or flying. `None` keeps the reaction.
pub fn patn_override(
    patn: &[[u8; 32]],
    mask: u32,
    orig: u8,
    by_party: bool,
    airborne: bool,
    flying: bool,
) -> Option<u8> {
    let grounded = !airborne && !flying;
    let mut out = None;
    for row in patn {
        let c = u32::from(row[0]);
        if c >= 32 || mask >> c & 1 == 0 {
            continue;
        }
        if c == 2 && !by_party || c == 7 && !grounded || c == 8 && grounded {
            continue;
        }
        match row.get(1 + usize::from(orig)) {
            Some(&v) if v != 0xff => out = Some(v),
            _ => {}
        }
    }
    out
}

fn horizontal(v: Vec3) -> Vec3 {
    let l = hlen(v);
    if l > 0. {
        [v[0] / l, 0., v[2] / l]
    } else {
        [0.; 3]
    }
}

impl Object {
    /// Can this object be hit now.
    pub fn targetable(&self) -> bool {
        !self.sys.gone
            && self.sys.state_flags & state_flag::DEAD_MARKED == 0
            && self.sys.hp > 0
            && !self.acts.locked()
            && !self.sys.shadow_move
            && !self.sys.left
    }

    /// FUN_1403ba900, asked of every target by FUN_1403d2060 and
    /// FUN_1403cff40: an attack may meet its HIT shapes. Its script shuts
    /// that with `obj_set_flag(3)` (+0x120 bit 3), as Pete's does while he
    /// lies beaten on his boat.
    pub fn strikable(&self) -> bool {
        self.targetable() && self.sys.flags & 1 << 3 == 0
    }

    /// FUN_1403ba260's flag: its TARGET shapes can be locked onto. Its
    /// script shuts that with `obj_set_flag(5)` (+0x120 bit 5).
    pub fn lockable(&self) -> bool {
        self.targetable() && self.sys.flags & 1 << 5 == 0
    }

    /// BTLOBJ vt+0xc0 of the enemy classes (FUN_1403dbb90, then
    /// FUN_140410d60): the revenge gauge takes the hit's RevengeDamage
    /// first; then, unless the object ignores damage (pattern bit 13), is
    /// dead or cannot be damaged (FUN_1403d3570), the damage is applied
    /// (FUN_1403d3ba0, which may kill), the `patn` table overrides the
    /// reaction (FUN_1403ee9b0), the script's OBJ_DAMAGE runs, and the
    /// engine's reaction plays unless the script carried one out itself
    /// (FUN_1403d2fe0). Returns the damage dealt, or `None` when the hit
    /// changed nothing but the gauge.
    pub fn take_hit(&mut self, world: &mut World, env: &dyn Env, hit: &Hit<'_>) -> Option<i32> {
        if self.sys.gone || self.sys.left {
            return None;
        }
        self.sys.revenge += f32::from(hit.revenge);
        let mask = self.sys.active_patterns();
        if mask & 1 << 13 != 0 {
            // The object is told nothing, the missions are (FUN_140410d60
            // calls FUN_1403f47b0 on both ways out): Twilight Town's first
            // Dusk ends its fight at 30 hits that do nothing to it.
            self.sys.damage_attacker = Some(PLAYER_TARGET);
            self.sys.damage_amount = 0;
            self.sys.damage_count = self.sys.damage_count.wrapping_add(1);
            return None;
        }
        if self.sys.state_flags & state_flag::DEAD_MARKED != 0 || self.sys.invulnerable() {
            return None;
        }
        let attack = hit.attack;
        let sys = &mut self.sys;
        // The damage record: reaction +0x26 and the original +0x27, flags
        // cleared, the pool the shape names.
        sys.damage_param_id = hit.param_id;
        sys.damage_reaction = u32::from(attack.reaction);
        sys.damage_orig_reaction = u32::from(attack.reaction);
        sys.damage_element = attack.element;
        sys.damage_attack_type = attack.attack_type;
        sys.damage_parts = hit.pool;
        sys.damage_exec = false;
        sys.damage_direction = hit.direction;
        sys.damage_knockback = attack.knockback;
        sys.damage_high = hit.high;
        sys.damage_tr_reaction = hit.tr_reaction;
        sys.last_attacker = Some(PLAYER_TARGET);
        // [U] Hits reach here from Sora's side only; a party member's hit
        // would name the member.
        sys.damage_attacker = Some(PLAYER_TARGET);
        let damage = self.apply_damage(world, env, hit);
        // FUN_1403ee9b0, skipped for a ZAKO the hit killed.
        let dead = self.sys.state_flags & state_flag::DEAD_MARKED != 0;
        if !(dead && self.sys.class_flags & class_flag::ZAKO != 0) {
            let flying = self.sys.mode_flags() & 2 != 0 || self.sys.motion.flags.word & 0x40 != 0;
            if let Some(r) = patn_override(
                &world.patn,
                mask,
                self.sys.damage_orig_reaction as u8,
                hit.by_party,
                self.sys.airborne,
                flying,
            ) {
                self.sys.damage_reaction = u32::from(r);
            }
        }
        // [U] The running act's damage callback (FUN_1403ca470) is not run:
        // no act of the scripts checked registers one.
        self.fire(world, env, DAMAGE, &[Slot::address(damage_handle(self.id))]);
        if !self.sys.damage_exec {
            if self.lets_go_when_hit() {
                self.detach(world, env);
            }
            self.react(env);
        }
        // FUN_1403f47b0: the missions' OBJ_DAMAGE, for one with no battle
        // sheet as well.
        self.sys.damage_count = self.sys.damage_count.wrapping_add(1);
        Some(damage)
    }

    /// `trap_enemy_exec_damage` (2:0, FUN_140431b10): the object's reaction
    /// (vt+0xc8, FUN_1403d2fe0) to its damage record now, unless the record
    /// already had its reaction (flags bit 0).
    pub(crate) fn exec_damage(&mut self, env: &dyn Env) -> Option<(i32, u32, crate::world::ObjId)> {
        if self.sys.damage_exec {
            return None;
        }
        let mut callback = None;
        if self.lets_go_when_hit() {
            callback = self.sys.attached.take().and_then(|a| a.callback);
            self.sys.to_ground_mode();
        }
        self.react(env);
        callback
    }

    /// FUN_1403d3ba0: a cure heals; otherwise the kill veto (vt+0xa8,
    /// FUN_1403d35f0) leaves the pool one above its floor, a pattern-15
    /// object takes at most 1 from a hit with a normal reaction by anyone
    /// but the leader, and the HP change (FUN_1403d2eb0) runs. An object
    /// whose script bound no battle sheet has no HP record (+0x5c0 is set
    /// only by FUN_140411350 and FUN_1404112b0, `btlobj_set_sheet` and its
    /// copy) and takes nothing: Twilight Town's cargo cart and Struggle
    /// ball are pushed by hits forever.
    fn apply_damage(&mut self, world: &mut World, env: &dyn Env, hit: &Hit<'_>) -> i32 {
        if self.sys.sheet.is_none() {
            return 0;
        }
        let pool = usize::from(hit.pool);
        let Some(p) = self.sys.pool(pool) else {
            return 0;
        };
        let state = combat::TargetState {
            hp: p.hp,
            difficulty: hit.difficulty,
            battle_scale: world.battle_scale(),
            ..combat::TargetState::full(self.sys.stats.max_hp)
        };
        let mut d = combat::damage_with(hit.attacker, hit.attack, &self.sys.stats, &state);
        if matches!(hit.attack.attack_type, 5 | 6) {
            self.sys.damage_amount = d;
            self.change_hp(world, env, d, pool);
            return d;
        }
        // [Rewrite debug] The debug menu's damage rates (100 % by default).
        d = player::debug_config::damage(d, hit.by_leader, hit.by_party);
        // [rewrite design] A code mod's rate (`damage_scale`).
        d = player::mod_rules::scale(d, &player::mod_rules::ENEMIES_TAKE);
        if p.hp - d <= p.min && self.kill_veto(hit) {
            d = (p.hp - p.min - 1).max(0);
        }
        let normal = matches!(hit.attack.reaction, 0 | 1 | 3 | 4 | 6 | 7 | 15 | 16);
        if d > 1 && self.sys.active_patterns() & 1 << 15 != 0 && normal && !hit.by_leader {
            d = 1;
        }
        self.sys.damage_amount = d;
        self.change_hp(world, env, -d, pool);
        d
    }

    /// FUN_1403d35f0 (BTLOBJ vt+0xa8): whether the hit may not bring the
    /// pool to its floor. ATKP Flags bit 5 is the "can kill" bit
    /// (FUN_1403cede0).
    fn kill_veto(&self, hit: &Hit<'_>) -> bool {
        let m = self.sys.active_patterns();
        let can_kill = hit.attack.flags & 0x20 != 0;
        if m & 1 << 9 != 0 {
            return true;
        }
        if m & 1 << 10 != 0 && (m & 1 << 19 != 0 || hit.pool == 0) && !can_kill {
            return true;
        }
        // The last term (+0x6c8 bit 7 with +0x18c bit 14) is the leader's
        // own; an enemy has neither.
        (m & 1 << 11 != 0 || hit.pool != 0) && !can_kill && !hit.by_leader
    }

    /// FUN_1403d2eb0 (BTLOBJ vt+0xe8): the pool moves by `delta` within its
    /// floor and maximum; pool 0 reaching 0 is the object's death (vt+0xb0).
    pub fn change_hp(&mut self, world: &mut World, env: &dyn Env, delta: i32, pool: usize) {
        if self.move_hp(delta, pool) {
            self.die(world, Some(env));
        }
    }

    /// [`Object::change_hp`] from inside this object's own script (a trap):
    /// the death's act callbacks are queued for the interpreter.
    pub fn change_hp_queued(&mut self, world: &mut World, _env: &dyn Env, delta: i32, pool: usize) {
        if self.move_hp(delta, pool) {
            self.die(world, None);
        }
    }

    /// The pool moves within its floor and maximum; true when pool 0 has
    /// just reached 0 (the death).
    fn move_hp(&mut self, delta: i32, pool: usize) -> bool {
        let Some(p) = self.sys.pool(pool) else {
            return false;
        };
        if p.max == 0 || self.sys.state_flags & state_flag::DEAD_MARKED != 0 {
            return false;
        }
        self.sys.set_pool_hp(pool, p.hp.saturating_add(delta));
        pool == 0 && self.sys.hp == 0
    }

    /// BTLOBJ vt+0xb0: the enemy death FUN_1403dbaf0 -> FUN_140410af0 (the
    /// act `dead` starts by name when the table has it, then the dead mark),
    /// and for the boss class FUN_1403f8c60: element 0 of its own effects
    /// starts on it and the event signal 4 is posted with its entry id
    /// (FUN_1403aabe0), which the mission script turns into the clear. An
    /// ordinary enemy (YS::ENEMY, objentry types 4 and 21) posts event signal
    /// 0x4b with its spawn record's serial first (FUN_140419d10, its
    /// vt+0xb0, through FUN_1403b5bf0). FUN_140419d10 then plays motion 16
    /// (FUN_1403c86a0, no blend, the queue emptied) when the object's
    /// current action (the handle at +0xc, whose +8 is the action's index)
    /// is 0x17, `YS::ACTION_LIGHTCYCLE`: a Light Cycle rider's crash. EXP,
    /// the bonus and the prize of the ENMP row are the host's.
    pub fn die(&mut self, world: &mut World, env: Option<&dyn Env>) {
        if self.sys.class_flags & class_flag::ZAKO != 0 {
            world.events.push(Event::Signal {
                code: 0x4b,
                argument: i32::from(self.sys.spawn_serial),
            });
            if self.sys.cycle.is_some()
                && let Some(env) = env
            {
                self.sys.motion_queue.clear();
                self.sys
                    .motion_start(CYCLE_CRASH, 0., env.clips(self.sys.model));
            }
        }
        if self.acts.find(b"dead").is_some() {
            let actions = self.acts.start(b"dead");
            match env {
                Some(env) => self.apply_actions(Some((world, env)), actions),
                None => self.apply_actions(None, actions),
            }
        }
        // FUN_1403d2e80: the dead mark ends the object's stop requests.
        self.sys.state_flags |= state_flag::DEAD_MARKED;
        self.sys.stop.clear();
        if self.sys.class_flags & class_flag::BOSS != 0 {
            let handle = world.next_effect_handle();
            world.dead_boss_effect = Some(handle);
            world.events.push(Event::EffectStart {
                object: self.id,
                effect: 0,
                arguments: [0; 2],
                handle,
                position: None,
                bound: true,
                other: None,
            });
            world.events.push(Event::Signal {
                code: 4,
                argument: self.sys.entry_id as i32,
            });
        }
    }

    /// FUN_1403d2fe0's part before its switch: an object carried by another
    /// (`+0x6a0`, FUN_1403da520) is let go (FUN_1403da250) by any reaction
    /// whose class is not 0 or 2.
    fn lets_go_when_hit(&self) -> bool {
        self.sys.attached.is_some()
            && combat::reaction_class(self.sys.damage_reaction as u8) & !2 != 0
            && !self.sys.damage_exec
            && !self.sys.stop.no_reaction()
    }

    /// FUN_1403d2fe0: the engine's reaction to the record's (overridden)
    /// reaction, by class: 1 a knock slide, 2 the flinch motion, 3 both, 4
    /// the blow. The knock strength reads the original reaction
    /// (FUN_1403ceab0), as do the blow's KB1/KB2. An original reaction of 15
    /// to 18 first turns the record's direction to point from the object
    /// to the player (DAT_142a105d0), flattened, so the push goes toward
    /// him. A Light Cycle rider's action (0x17) takes FUN_1404036f0's
    /// reactions instead ([`Self::cycle_react`]).
    fn react(&mut self, env: &dyn Env) {
        let sys = &mut self.sys;
        if sys.stop.no_reaction() {
            return;
        }
        if sys.cycle.is_some() {
            self.cycle_react(env);
            self.sys.damage_exec = true;
            return;
        }
        let reaction = sys.damage_reaction as u8;
        let orig = sys.damage_orig_reaction as u8;
        if (15..=18).contains(&orig) {
            let p = env.player_position();
            let o = sys.position;
            sys.damage_direction = horizontal([p[0] - o[0], 0., p[2] - o[2]]);
        }
        let direction = sys.damage_direction;
        let knockback = sys.damage_knockback;
        let class = combat::reaction_class(reaction);
        let clips = env.clips(sys.model);
        let kb = sys
            .sstm
            .knock_strength(knockback[0], combat::reaction_class(orig), reaction);
        match class {
            1 => sys.push(horizontal(direction), kb),
            2 => sys.flinch(clips),
            3 => sys.exec_damage_small(kb, clips),
            4 => {
                let [mut up, mut speed] = [0., 0.];
                if combat::reaction_class(orig) == 4 {
                    [up, speed] = knockback.map(f32::from);
                }
                if up == 0. && speed == 0. {
                    up = sys.sstm.blow_up;
                    speed = sys.sstm.blow_speed;
                }
                sys.exec_damage_blow(16, 18, up, speed, clips);
                // `+0x124` bit 17 marks a finisher's blow (FUN_1403cedc0:
                // original reaction 6, 7, 10 or 11), which
                // `trap_obj_is_finish_blow` reads.
                sys.state_flags &= !FINISH_BLOW;
                if matches!(orig, 6 | 7 | 10 | 11) {
                    sys.state_flags |= FINISH_BLOW;
                }
            }
            14 => sys.exec_damage_large(kb, clips),
            // Class 5 only captures (the host calls `capture`); 0 and 6..13
            // do nothing.
            _ => {}
        }
        sys.damage_exec = true;
    }

    /// FUN_1404036f0, a Light Cycle rider's reaction, by the attack's ATKP
    /// +0x2b. The side is the sign of (facing × hit direction).y, the facing
    /// (sin yaw, 0, cos yaw) as FUN_1403b56e0 gives it:
    /// - 0: motion 0x1e;
    /// - 1: motion 0x1f (side ≤ 0) or 0x20, and a knock along the facing
    ///   turned by −π/2 or +π/2 (FUN_1403b7680), the record's strength
    ///   (FUN_1403ceab0) through FUN_1403d4960;
    /// - 2: motion 0x10, the crash;
    /// - 3: motion 0x22 (side ≤ 0) or 0x21;
    ///
    /// each started with no blend and idle queued behind it (FUN_1403c86a0,
    /// FUN_1403c8310(0)). [U] Kind 1 also plays motion 10 or 11 (1 or 2 for
    /// object 0xbd) on the rider's partner (+0xe10, with +0x6cc bit 2); the
    /// rewrite has no partner object.
    fn cycle_react(&mut self, env: &dyn Env) {
        let sys = &mut self.sys;
        let (s, c) = sys.yaw.sin_cos();
        let d = sys.damage_direction;
        let side = d[0] * c - s * d[2];
        let clips = env.clips(sys.model);
        let motion = match sys.damage_tr_reaction {
            0 => 0x1e,
            1 => {
                let (motion, turn) = if side <= 0. {
                    (0x1f, -std::f32::consts::FRAC_PI_2)
                } else {
                    (0x20, std::f32::consts::FRAC_PI_2)
                };
                let orig = sys.damage_orig_reaction as u8;
                let kb = sys.sstm.knock_strength(
                    sys.damage_knockback[0],
                    combat::reaction_class(orig),
                    sys.damage_reaction as u8,
                );
                let yaw = sys.yaw + turn;
                sys.push([yaw.sin(), 0., yaw.cos()], kb);
                motion
            }
            2 => CYCLE_CRASH,
            3 => {
                if side <= 0. {
                    0x22
                } else {
                    0x21
                }
            }
            _ => return,
        };
        sys.motion_queue.clear();
        sys.motion_start(motion, 0., clips);
        sys.motion_queue.push((0, 0.));
    }

    /// A guard turned an attack of this object's motion back (BTLOBJ vt+0xd0,
    /// FUN_140411060): the running act's own routine for it (FUN_1403caba0)
    /// and script trigger 0x13 get the attack and the guard's; then, unless
    /// the attack passes a guard (RefactSelf 2), the row's reflect motion with
    /// its slide (FUN_1403d4650), which clears the acts, and the act the row
    /// names. An attack a script made never gets here (FUN_1403d2140: flag
    /// bit 8 of `YS::ATTACK_MAGIC`).
    pub fn reflect(&mut self, world: &mut World, env: &dyn Env, turned: &Turned<'_>) {
        if self.sys.gone || self.sys.left || self.sys.hp <= 0 {
            return;
        }
        self.tell_reflect(world, env, turned);
        if turned.passes {
            return;
        }
        if turned.motion != 0 {
            self.reflect_motion(turned.motion, turned.hit_back, env);
            let clear = self.acts.clear();
            self.apply_actions(Some((world, env)), clear);
        }
        if let Some(act) = turned.act {
            let start = self.acts.start(act);
            self.apply_actions(Some((world, env)), start);
        }
    }

    /// The script's part of [`Object::reflect`]: records of the two attacks
    /// stand in for the calls, as an attack a motion made has no object here.
    fn tell_reflect(&mut self, world: &mut World, env: &dyn Env, turned: &Turned<'_>) {
        let event = self.acts.reflect_event();
        if event == 0 && self.script.instance.trigger(crate::object::REFLECTED) <= 0 {
            return;
        }
        let mut record = |owner, param_id, team| {
            let mut a = crate::attack::Attack::new(owner, param_id, -1, 0, team);
            world.attack_serial += 1;
            a.serial = world.attack_serial;
            world.add_attack(a)
        };
        let own = record(Some(self.id), turned.param_id, self.sys.team);
        let guard = record(turned.guard_owner, turned.guard_param_id, 1);
        let handle = |i: usize| Slot::address(crate::world::ATTACK_HANDLES + 0x100 * i as u32);
        if event != 0 {
            let args = [
                Slot::address(self.acts.ai_object),
                handle(own),
                handle(guard),
            ];
            self.run_callback(world, env, i32::from(event), &args);
        }
        self.fire(
            world,
            env,
            crate::object::REFLECTED,
            &[handle(own), handle(guard)],
        );
        for i in [own, guard] {
            if let Some(slot) = world.attacks.get_mut(i) {
                *slot = None;
            }
        }
    }

    /// FUN_1403d4650: the motion with idle behind it and a slide back from
    /// the facing; in the air the fall (motion 4) behind it and a small jump
    /// back.
    fn reflect_motion(&mut self, motion: usize, hit_back: f32, env: &dyn Env) {
        let sys = &mut self.sys;
        let air = sys.damage_in_air();
        sys.motion_start(motion, 0., env.clips(sys.model));
        sys.reaction = Reaction::Flinch;
        sys.flinch_next = if air { 4 } else { 0 };
        let strength = if hit_back < 0. { 50. } else { hit_back };
        let back = [-sys.yaw.sin(), 0., -sys.yaw.cos()];
        if air {
            if strength > 0. {
                sys.air_knock(back, strength);
            }
            return;
        }
        // Through the slide's own gate.
        sys.knock = None;
        if strength > 0. {
            sys.push(back, strength);
        }
    }
}

/// An attack a guard turned back, as its owner hears of it.
#[derive(Clone, Copy, Debug)]
pub struct Turned<'a> {
    /// The attack's ATKP row: its id, RefactSelf 2, ReflectMotion,
    /// ReflectHitBack and ReflectAction.
    pub param_id: i32,
    pub passes: bool,
    pub motion: usize,
    pub hit_back: f32,
    pub act: Option<&'a [u8]>,
    /// The guard's ATKP id and its owner (Sora is
    /// [`crate::world::PLAYER_OBJECT`]; `None` for one this world does not
    /// hold).
    pub guard_param_id: i32,
    pub guard_owner: Option<crate::world::ObjId>,
}

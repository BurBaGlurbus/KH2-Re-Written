//! Ordinary source-bound enemies in the generated development arena.
//! Story flags, encounter scripts and unsupported variants stay outside this host.
use super::{
    Game, RoomWorld,
    enemy_battle_hits::ContactState,
    enemy_catalog::{Entry, Kind},
    enemy_combat::{AttackWindow, EnemyBinding, EnemyCombat, RootPose, ShapePose},
    enemy_gallery::EnemyGallery,
    shared_cues::{self, Say},
};
use bevy::prelude::*;
use data::{motion::SelectedMotion, motion_eval, probe_source::ProbeSource};
use player::{
    World, actor_physics, combat, dusk,
    shadow::{self, ScriptRandom, Shadow},
    soldier,
};
use std::{collections::HashMap, sync::Arc};

pub enum Brain {
    /// The enemy's own object script, run by the translated interpreter.
    Script(Box<super::enemy_script::ScriptBrain>),
    Shadow(Box<Shadow>),
    Dusk(Box<dusk::Dusk>),
    Soldier(Box<soldier::Soldier>),
}
impl Brain {
    /// The object has stop requests (obj+0x64c bit 0, `enemy_stop_all`):
    /// part of FUN_1403baad0. The hand-written brains have none.
    pub fn stopped(&self) -> bool {
        match self {
            Self::Script(a) => a.stopped(),
            _ => false,
        }
    }

    /// Its object's id in the scripts' list. The hand-written brains have none.
    pub fn script_object(&self) -> Option<u32> {
        match self {
            Self::Script(a) => Some(a.object_id()),
            _ => None,
        }
    }

    /// Moves the object by a push (FUN_14040ad70 adds it to obj+0xa48).
    pub fn nudge(&mut self, d: [f32; 3]) {
        match self {
            Self::Script(a) => {
                let mut p = a.position();
                (0..3).for_each(|k| p[k] += d[k]);
                a.set_position(p);
            }
            Self::Shadow(a) => (0..3).for_each(|k| a.position[k] += d[k]),
            Self::Dusk(a) => (0..3).for_each(|k| a.position[k] += d[k]),
            Self::Soldier(a) => (0..3).for_each(|k| a.position[k] += d[k]),
        }
    }
    pub fn position(&self) -> [f32; 3] {
        match self {
            Self::Script(a) => a.position(),
            Self::Shadow(a) => a.position,
            Self::Dusk(a) => a.position,
            Self::Soldier(a) => a.position,
        }
    }
    /// FUN_1403b9090's pair test for Sora and this object (the hand ports
    /// always push).
    pub fn pushes_sora(&self) -> bool {
        match self {
            Self::Script(a) => a.pushes_player(),
            _ => true,
        }
    }
    pub fn yaw(&self) -> f32 {
        match self {
            Self::Script(a) => a.yaw(),
            Self::Shadow(a) => a.yaw,
            Self::Dusk(a) => a.yaw,
            Self::Soldier(a) => a.yaw,
        }
    }
    /// HP pool `index` of a script object (pools above 0 are only theirs).
    pub fn pool(&self, index: usize) -> Option<(i32, i32)> {
        match self {
            Self::Script(a) => a.pool(index),
            _ => None,
        }
    }
    /// The reticle's side panel shows (see `ScriptActor::carries`).
    pub fn carries(&self) -> bool {
        matches!(self, Self::Script(a) if a.carries())
    }
    pub fn hp(&self) -> i32 {
        match self {
            Self::Script(a) => a.hp(),
            Self::Shadow(a) => a.hp,
            Self::Dusk(a) => a.hp,
            Self::Soldier(a) => a.hp,
        }
    }
    pub fn alive(&self) -> bool {
        match self {
            Self::Script(a) => a.alive(),
            Self::Shadow(a) => a.alive(),
            Self::Dusk(a) => a.alive(),
            Self::Soldier(a) => a.alive(),
        }
    }
    /// It has died; a scripted object that left the room has not.
    pub fn died(&self) -> bool {
        match self {
            Self::Script(a) => a.died(),
            _ => !self.alive(),
        }
    }
    pub fn targetable(&self) -> bool {
        match self {
            Self::Script(a) => a.targetable(),
            Self::Shadow(a) => a.targetable(),
            Self::Dusk(a) => a.targetable(),
            Self::Soldier(a) => a.targetable(),
        }
    }
    /// An attack may hit it now (`enemy::object::Object::strikable`).
    pub fn strikable(&self) -> bool {
        match self {
            Self::Script(a) => a.strikable(),
            _ => self.targetable(),
        }
    }
    /// It can be locked onto now (`enemy::object::Object::lockable`).
    pub fn lockable(&self) -> bool {
        match self {
            Self::Script(a) => a.lockable(),
            _ => self.targetable(),
        }
    }
    pub fn record_mut(&mut self) -> &mut combat::HitRecord {
        match self {
            Self::Script(a) => a.record_mut(),
            Self::Shadow(a) => &mut a.record,
            Self::Dusk(a) => a.record(),
            Self::Soldier(a) => a.record(),
        }
    }
    pub fn hit(
        &mut self,
        d: [f32; 3],
        high: bool,
        p: &combat::AttackParams,
        s: &combat::AttackerStats,
        difficulty: combat::Difficulty,
        record: HitRecordInfo,
    ) -> Option<i32> {
        match self {
            Self::Script(a) => a.hit(d, high, p, s, difficulty, record),
            Self::Shadow(a) => a.hit(d, high, p, s, difficulty),
            Self::Dusk(a) => a.hit(d, high, p, s, difficulty),
            Self::Soldier(a) => a.hit(d, high, p, s, difficulty),
        }
    }
    /// +0x6c8, the victim's class bits. The hand ports are ordinary
    /// enemies (ENEMY | ZAKO, objentry type 4).
    /// +0x4dc: the team (the hand ports' Heartless are team 2,
    /// FUN_140411700).
    pub fn team(&self) -> i32 {
        match self {
            Self::Script(a) => a.team(),
            _ => 2,
        }
    }
    pub fn class_flags(&self) -> u32 {
        use enemy::sysobj::class_flag;
        match self {
            Self::Script(a) => a.class_flags(),
            _ => class_flag::ENEMY | class_flag::ZAKO,
        }
    }
    /// FUN_1403ba4c0's "active" test for the reaction search
    /// (`enemy::object::Object::reacts`). The hand ports offer nothing.
    pub fn reaction_active(&self) -> bool {
        match self {
            Self::Script(a) => a.reacts(),
            _ => false,
        }
    }
    /// Nothing pushes it (`enemy::object::Object::push_fixed`).
    pub fn push_fixed(&self) -> bool {
        match self {
            Self::Script(a) => a.push_fixed(),
            _ => false,
        }
    }
    /// The spawn record's reaction command (0 when there is none).
    pub fn spawn_command(&self) -> u16 {
        match self {
            Self::Script(a) => a.spawn_command(),
            _ => 0,
        }
    }
    /// FUN_1403ab6f0's test of one enemy-class object for the battle state:
    /// a boss-class object (+0x6c8 bit 10) always counts; one of team 2
    /// (+0x4dc) counts within `range` of Sora horizontally, or anywhere when
    /// its character id is 0x417 to 0x423 (FUN_1403baa60). The hand ports
    /// count as team 2.
    pub fn keeps_battle(&self, character: u16, sora: [f32; 3], range: f32) -> bool {
        if !self.alive() {
            return false;
        }
        let team = match self {
            Self::Script(a) => {
                if a.boss() {
                    return true;
                }
                a.team()
            }
            _ => 2,
        };
        let p = self.position();
        team == 2
            && ((0x417..0x424).contains(&character)
                || ((p[0] - sora[0]).powi(2) + (p[2] - sora[2]).powi(2)).sqrt() < range)
    }
    /// FUN_1403ba550: whether collision group `group` is on (the hand ports
    /// keep the table's default groups).
    pub fn group_on(&self, group: u8, default_groups: u32) -> bool {
        match self {
            Self::Script(a) => a.group_on(i32::from(group), default_groups),
            _ => group < 32 && default_groups >> group & 1 != 0,
        }
    }
    /// FUN_1403ba600: whether a REACTION shape of `group` offers `command`.
    pub fn reaction_offered(&self, command: i32, group: i32, default_groups: u32) -> bool {
        match self {
            Self::Script(a) => a.reaction_offered(command, group, default_groups),
            _ => false,
        }
    }
    /// The hook table the playing motion came from (`obj_motion_hook`).
    pub fn motion_table(&self) -> Option<i32> {
        match self {
            Self::Script(a) => a.motion_table(),
            _ => None,
        }
    }
    /// FUN_1403b5fa0: Sora executed reaction command `command` on this
    /// actor (its script's trigger 11).
    pub fn command(&mut self, command: u16, group: u8, attack: Option<u32>) {
        if let Self::Script(a) = self {
            a.command(command, group, attack);
        }
    }
    /// [Rewrite debug] The debug menu's Infinite health: the HP back at its
    /// maximum, and a script object's pool 0 floor at least 1, so no hit
    /// brings it to 0 (the hit, its reaction and its damage number still
    /// happen). A hand port only refills: one hit of its whole HP or more
    /// (One-hit kills) still defeats it.
    pub fn hold_hp(&mut self) {
        match self {
            Self::Script(a) => a.hold_hp(),
            Self::Shadow(a) if a.alive() => a.hp = a.stats.max_hp,
            Self::Dusk(a) if a.alive() => a.hp = a.stats.max_hp,
            Self::Soldier(a) if a.alive() => a.hp = a.stats.max_hp,
            _ => {}
        }
    }
    /// Development aid: set a script actor's HP.
    pub fn set_hp(&mut self, hp: i32) {
        if let Self::Script(a) = self {
            a.set_hp(hp);
        }
    }
    /// [Rewrite] A code mod sets a living enemy's HP (host API 1.13
    /// `enemy_set_hp`; 0 goes through `defeat`): at most its maximum.
    pub fn mod_set_hp(&mut self, hp: i32) {
        match self {
            Self::Script(a) => {
                let max = a.pool(0).map_or(hp, |p| p.1);
                a.set_hp(hp.min(max.max(1)));
            }
            Self::Shadow(a) => a.hp = hp.min(a.stats.max_hp),
            Self::Dusk(a) => a.hp = hp.min(a.stats.max_hp),
            Self::Soldier(a) => a.hp = hp.min(a.stats.max_hp),
        }
    }
    /// [Rewrite] A code mod stands an enemy at a place (host API 1.13
    /// `enemy_move`), as if it had got there.
    pub fn mod_place(&mut self, at: [f32; 3]) {
        match self {
            Self::Script(a) => a.tour_place(at),
            Self::Shadow(a) => a.position = at,
            Self::Dusk(a) => a.position = at,
            Self::Soldier(a) => a.position = at,
        }
    }
    /// [Rewrite] A code mod starts the act at a place of the script's act
    /// table (host API 1.18 `enemy_act`); a hand-made enemy has none.
    pub fn mod_act(&mut self, index: usize) -> bool {
        let Self::Script(a) = self else {
            return false;
        };
        let Some(name) = a.act_names().into_iter().nth(index) else {
            return false;
        };
        a.start_act(&name);
        true
    }
    /// [Rewrite] A code mod plays a motion slot on a script's enemy (host
    /// API 1.18 `enemy_motion`); false when it has no such motion.
    pub fn mod_motion(&mut self, slot: usize) -> bool {
        match self {
            Self::Script(a) => a.play_motion(slot),
            _ => false,
        }
    }
    /// The names of the script's acts in table order, for the mods (none
    /// for a hand-made enemy).
    pub fn mod_act_names(&self) -> Vec<String> {
        match self {
            Self::Script(a) => a
                .act_names()
                .iter()
                .map(|n| String::from_utf8_lossy(n).into_owned())
                .collect(),
            _ => Vec::new(),
        }
    }
    /// The script engine's boss state for logs (null for the hand ports).
    pub fn boss_state(&self) -> serde_json::Value {
        match self {
            Self::Script(a) => a.boss_state(),
            _ => serde_json::Value::Null,
        }
    }
    /// A guard (ATKP `guard`, held by Sora or by a party member) turned its
    /// motion's attack `row` back. The hand ports only know the motion.
    pub fn reflect(
        &mut self,
        row: &data::battle_tables::Attack,
        guard: u16,
        by_sora: bool,
    ) -> bool {
        let (motion, back) = (
            usize::from(row.reflect_motion),
            f32::from(row.reflect_hit_back),
        );
        if let Self::Script(a) = self {
            a.reflect(row, guard, by_sora);
            return true;
        }
        if row.refact_self == 2 || motion == 0 {
            return true;
        }
        match self {
            Self::Script(_) => true,
            Self::Soldier(a) => {
                a.reflect(motion, back);
                true
            }
            Self::Shadow(a) => {
                a.reflect(motion, back);
                true
            }
            Self::Dusk(a) => {
                a.reflect(motion, back);
                true
            }
        }
    }
    pub fn motion(&self) -> usize {
        match self {
            Self::Script(a) => a.motion(),
            Self::Shadow(a) => a.motion,
            Self::Dusk(a) => a.motion,
            Self::Soldier(a) => a.motion,
        }
    }
    pub fn elapsed(&self) -> u32 {
        match self {
            Self::Script(a) => a.elapsed(),
            Self::Shadow(a) => a.motion_tick,
            Self::Dusk(a) => a.motion_tick,
            Self::Soldier(a) => a.motion_tick,
        }
    }
    pub fn serial(&self) -> u64 {
        match self {
            Self::Script(a) => a.serial(),
            Self::Shadow(a) => a.motion_serial as u64,
            Self::Dusk(a) => a.motion_serial,
            Self::Soldier(a) => a.motion_serial,
        }
    }
    /// The object's alpha (+0xa08) and whether the class hid it (`obj_hide`,
    /// `obj_model_hide`).
    pub fn shown(&self) -> (f32, bool) {
        match self {
            Self::Script(a) => a.shown(),
            _ => (1., false),
        }
    }
    /// Mesh group `group`'s part is hidden (`obj_hide_part`).
    pub fn part_hidden(&self, group: u8) -> bool {
        match self {
            Self::Script(a) => a.part_hidden(group),
            _ => false,
        }
    }
    /// The part colour of mesh group `group` (`obj_set_parts_color`, frame
    /// events 0x1a and 0x1b).
    pub fn part_tint(&self, group: u8) -> [f32; 4] {
        match self {
            Self::Script(a) => a.part_tint(group),
            _ => [1.; 4],
        }
    }
    /// The stealth colour of mesh group `group` while `obj_set_stealth` has
    /// it drawn as stealth.
    pub fn stealth_tint(&self, group: u8) -> Option<[f32; 3]> {
        match self {
            Self::Script(a) => a.stealth_tint(group),
            _ => None,
        }
    }
    pub fn scale_y(&self) -> f32 {
        match self {
            Self::Script(a) => a.scale_y(),
            Self::Shadow(a) => a.scale_y,
            Self::Dusk(a) => a.scale_y,
            Self::Soldier(_) => 1.,
        }
    }
    /// The new motion's share of the shown pose while its blend runs (the
    /// hand ports show the new motion's start frame).
    pub fn blend_weight(&self) -> Option<f32> {
        match self {
            Self::Script(a) => a.blend_weight(),
            _ => None,
        }
    }
    pub fn blend(&self) -> f32 {
        match self {
            Self::Script(a) => a.blend(),
            Self::Shadow(_) => 0.,
            Self::Dusk(a) => a.blend,
            Self::Soldier(a) => a.blend,
        }
    }
    pub fn gone(&self) -> bool {
        match self {
            Self::Script(a) => a.gone(),
            Self::Shadow(a) => a.gone,
            Self::Dusk(a) => a.gone,
            Self::Soldier(a) => a.gone,
        }
    }
    pub fn fault(&self) -> Option<String> {
        match self {
            Self::Script(a) => a.fault.clone(),
            Self::Shadow(_) => None,
            Self::Dusk(a) => a.fault.map(|f| format!("{f:?}")),
            Self::Soldier(a) => a.fault.map(|f| format!("{f:?}")),
        }
    }
    /// The running act's place in its script's act table (a script's
    /// enemy only).
    pub fn act_index(&self) -> Option<usize> {
        match self {
            Self::Script(a) => a.act_index(),
            _ => None,
        }
    }
    pub fn description(&self) -> String {
        match self {
            Self::Script(a) => a.description(),
            Self::Shadow(a) => format!("{:?}", a.current_act()),
            Self::Dusk(a) => format!("{:?}", a.current_act()),
            Self::Soldier(a) => format!("{:?}", a.current_act()),
        }
    }
    /// [Tour aid] See [`super::enemy_script::ScriptBrain::route_progress`].
    pub fn route_progress(&self) -> Option<(f32, [f32; 3])> {
        match self {
            Self::Script(a) => a.route_progress(),
            _ => None,
        }
    }
    pub fn tour_place(&mut self, at: [f32; 3]) {
        if let Self::Script(a) = self {
            a.tour_place(at);
        }
    }
    pub fn defeat(&mut self) {
        match self {
            Self::Script(a) => a.defeat(),
            Self::Shadow(a) => a.defeat(),
            Self::Dusk(a) => a.defeat(),
            Self::Soldier(a) => a.defeat(),
        }
    }
    pub fn respawn(&mut self) {
        match self {
            Self::Script(a) => a.respawn(),
            Self::Shadow(a) => a.respawn(),
            Self::Dusk(a) => a.respawn(),
            Self::Soldier(a) => a.respawn(),
        }
    }
    /// Reaction class 5 (Magnet): held by the volume `key`. `body` is the
    /// OBJ shape's centre above the origin (the script brain's mode needs
    /// it).
    pub fn capture(
        &mut self,
        key: u64,
        centre: [f32; 3],
        (radius, spin): (f32, f32),
        body: [f32; 3],
    ) -> bool {
        match self {
            Self::Script(a) => {
                a.magnet_hold(key, centre, (radius, spin), body);
                true
            }
            Self::Shadow(a) => {
                a.capture(key, centre, radius, spin);
                true
            }
            Self::Dusk(_) | Self::Soldier(_) => false,
        }
    }
    /// The ATKP sub-table of the motion windows' attacks: a script brain's
    /// sheet attack level, 0 for the other brains.
    pub fn attack_level(&self) -> u8 {
        match self {
            Self::Script(a) => a.attack_level(),
            _ => 0,
        }
    }
    /// The attack objects a script brain placed (none for the other brains).
    pub fn script_attacks(&self) -> Vec<super::enemy_script::ScriptAttack> {
        match self {
            Self::Script(a) => a.attacks(),
            _ => Vec::new(),
        }
    }
    /// A script attack struck Sora.
    /// FUN_1403d1730's owner call (vt+0xe0) for a hit on Sora: the
    /// script's OBJ_ATTACK with the attack object (`slot`) or the motion
    /// window's attack `atkp`.
    pub fn attack_reached_player(&mut self, slot: Option<usize>, atkp: u16) {
        if let Self::Script(a) = self {
            a.attack_reached_player(slot, i32::from(atkp));
        }
    }
    /// Sora is taken off whatever this one's script had carry him.
    pub fn let_go_of_player(&mut self) {
        if let Self::Script(a) = self {
            a.let_go_of_player();
        }
    }
    pub fn mark_script_attack(&mut self, slot: usize) {
        if let Self::Script(a) = self {
            a.mark_attack_hit(enemy::world::PLAYER_OBJECT, slot);
        }
    }
    /// Sora's attack of ATKP `turner` met a script attack; `passes`: its own
    /// row lets it through (RefactSelf 2).
    pub fn mark_script_attack_reflected(&mut self, slot: usize, turner: u16, passes: bool) {
        if let Self::Script(a) = self {
            a.mark_attack_reflected(slot, turner, passes);
        }
    }
    /// The attacks a script applied to Sora directly this frame
    /// (`attack_strike`): slot, parameter id, extra and what its direction
    /// is measured from.
    pub fn take_script_strikes(&mut self) -> Vec<super::enemy_script::DirectStrike> {
        match self {
            Self::Script(a) => a.take_strikes(),
            _ => Vec::new(),
        }
    }
    /// The effects a script brain started this frame (none for other brains).
    pub fn take_script_effects(&mut self) -> Vec<super::enemy_script::ScriptEffect> {
        match self {
            Self::Script(a) => std::mem::take(&mut a.effects),
            _ => Vec::new(),
        }
    }
    /// What a script brain asked of the host this frame (none for other
    /// brains).
    pub fn take_script_reports(&mut self) -> super::enemy_script::ScriptReports {
        match self {
            Self::Script(a) => a.take_reports(),
            _ => Default::default(),
        }
    }
    pub fn follow_capture(&mut self, volumes: &[player::magic::Volume]) {
        if let Self::Script(a) = self {
            a.magnet_follow(volumes);
            return;
        }
        if let Self::Shadow(a) = self
            && let Some(h) = a.held
        {
            if let Some(v) = volumes.iter().find(|v| v.key == h.key) {
                if let Some(held) = a.held.as_mut() {
                    held.centre = v.centre;
                }
            } else {
                a.release_held();
            }
        }
    }
}

#[derive(Clone)]
pub struct Clip {
    choice: usize,
    motion: Arc<SelectedMotion>,
    duration: u32,
    loop_top: u32,
    start: f32,
    fps: f32,
    roots: Vec<[f32; 3]>,
    /// The root's heading at each tick; empty where it never turns.
    turns: Vec<f32>,
    windows: Vec<AttackWindow>,
    /// The clip's trigger tables as the enemy engine reads them.
    events: enemy::motion::MotionEvents,
}
fn native_clock(t: u32, duration: u32, loop_top: u32) -> u32 {
    if t < duration {
        t
    } else if loop_top < duration {
        loop_top + (t - duration) % (duration - loop_top)
    } else {
        duration
    }
}
fn native_frame_event(frame: u16, t: u32, duration: u32, loop_top: u32) -> bool {
    let frame = frame as u32;
    if t == 0 {
        return frame == 0;
    }
    let clock = native_clock(t, duration, loop_top);
    let step = if t == 2 || (loop_top == 0 && clock == 2) {
        2
    } else {
        1
    };
    let previous = native_clock(t.saturating_sub(step), duration, loop_top);
    if previous < clock {
        previous < frame && frame <= clock
    } else if previous > clock {
        (previous < frame && frame <= duration) || (loop_top < frame && frame <= clock)
    } else {
        false
    }
}
impl Clip {
    fn clock(&self, t: u32) -> u32 {
        native_clock(t, self.duration, self.loop_top)
    }
    fn key(&self, t: u32) -> f32 {
        self.clock(t) as f32 + self.start * 60. / self.fps
    }
    fn root(&self, t: u32) -> [f32; 3] {
        self.roots[self.clock(t) as usize]
    }
    fn heading(&self, clock: u32) -> f32 {
        self.turns.get(clock as usize).copied().unwrap_or(0.)
    }
    /// The clock before and after the step that follows tick `t`.
    fn step(&self, t: u32) -> (u32, u32) {
        let at = self.clock(t);
        let next = if at == 0 { 2 } else { at + 1 };
        (at, next.min(self.duration))
    }
}
/// A motion set's clips, and for each hook table the set as that table leaves
/// it: FUN_1403c8cd0 looks in the table first, then in the set.
#[derive(Clone, Default)]
pub struct Clips(HashMap<usize, Clip>, HashMap<i32, Clips>);
impl Clips {
    /// The motion slots the set has, in order.
    pub fn slots(&self) -> Vec<usize> {
        let mut s: Vec<usize> = self.0.keys().copied().collect();
        s.sort_unstable();
        s
    }
    /// The set keyed by motion id: each id's first present variant in the
    /// battle stance's order, the hook tables too (see `load_member_part`).
    fn by_motion_id(self) -> Clips {
        fn ids<T: Clone>(slots: &HashMap<usize, T>) -> HashMap<usize, T> {
            let top = slots.keys().max().map_or(0, |&s| s / 4);
            (0..=top)
                .filter_map(|id| {
                    let slot = data::motion::motion_set_index(
                        |s| slots.contains_key(&s),
                        u16::try_from(id).ok()?,
                        true,
                        true,
                    )?;
                    Some((id, slots.get(&slot)?.clone()))
                })
                .collect()
        }
        let Clips(clips, hooks) = self;
        let hooks: HashMap<usize, Clips> = hooks
            .into_iter()
            .filter_map(|(h, t)| Some((usize::try_from(h).ok()?, t.by_motion_id())))
            .collect();
        Clips(
            ids(&clips),
            ids(&hooks)
                .into_iter()
                .map(|(h, t)| (h as i32, t))
                .collect(),
        )
    }
    /// The hook tables the set has (`obj_motion_hook`), in order.
    pub fn hooks(&self) -> Vec<i32> {
        let mut s: Vec<i32> = self.1.keys().copied().collect();
        s.sort_unstable();
        s
    }
    pub fn hook(&self, hook: i32) -> Option<&Clips> {
        self.1.get(&hook)
    }
    /// The clip a brain's motion slot plays: its choice, motion and the
    /// source key at `elapsed` (the first key while blending), as
    /// [`BattleActor::tick`] poses it.
    /// The attack windows of slot `slot`'s clip (none while blending) and
    /// its event clock at `elapsed`.
    pub fn windows_at(
        &self,
        slot: usize,
        elapsed: u32,
        blending: bool,
    ) -> Option<(&[AttackWindow], f32)> {
        let c = self.0.get(&slot)?;
        let windows: &[AttackWindow] = if blending { &[] } else { &c.windows };
        Some((windows, c.clock(elapsed) as f32))
    }

    pub fn pose_key(
        &self,
        slot: usize,
        elapsed: u32,
        blending: bool,
    ) -> Option<(usize, Arc<SelectedMotion>, f32)> {
        let c = self.0.get(&slot)?;
        Some((
            c.choice,
            c.motion.clone(),
            c.key(if blending { 0 } else { elapsed }),
        ))
    }
}
impl shadow::Clips for Clips {
    fn advance(&self, _s: usize, t: u32) -> u32 {
        if t == 0 { 2 } else { t.saturating_add(1) }
    }
    fn root_step(&self, s: usize, from: u32, to: u32) -> [f32; 3] {
        let Some(c) = self.0.get(&s) else {
            return [0.; 3];
        };
        if to < from {
            [0, 1, 2].map(|i| {
                c.roots[c.duration as usize][i] - c.root(from)[i] + c.root(to)[i]
                    - c.roots[c.loop_top as usize][i]
            })
        } else {
            [0, 1, 2].map(|i| c.root(to)[i] - c.root(from)[i])
        }
    }
    fn length(&self, s: usize) -> u32 {
        self.0.get(&s).map_or(0, |c| c.duration)
    }
    fn loop_start(&self, s: usize) -> u32 {
        self.0.get(&s).map_or(0, |c| c.loop_top)
    }
    fn root(&self, s: usize, t: u32) -> [f32; 3] {
        self.0.get(&s).map_or([0.; 3], |c| c.root(t))
    }
}
impl enemy::env::Clips for Clips {
    fn length(&self, slot: usize) -> u32 {
        shadow::Clips::length(self, slot)
    }
    fn loop_start(&self, slot: usize) -> u32 {
        shadow::Clips::loop_start(self, slot)
    }
    fn root_delta(&self, slot: usize, tick: u32) -> [f32; 3] {
        dusk::Clips::root_delta(self, slot, tick)
    }
    fn root_place(&self, slot: usize, tick: u32) -> [f32; 3] {
        shadow::Clips::root(self, slot, tick)
    }
    fn root_yaw(&self, slot: usize, tick: u32) -> f32 {
        self.0.get(&slot).map_or(0., |c| c.heading(c.clock(tick)))
    }
    fn root_turn(&self, slot: usize, tick: u32) -> f32 {
        let Some(c) = self.0.get(&slot) else {
            return 0.;
        };
        let (at, next) = c.step(tick);
        c.heading(next) - c.heading(at)
    }
    fn advance(&self, slot: usize, tick: u32) -> u32 {
        dusk::Clips::advance(self, slot, tick)
    }
    fn events(&self, slot: usize) -> Option<&enemy::motion::MotionEvents> {
        self.0.get(&slot).map(|c| &c.events)
    }
    fn ended(&self, slot: usize, tick: u32) -> bool {
        dusk::Clips::ended(self, slot, tick)
    }
    fn in_loop(&self, slot: usize, tick: u32) -> bool {
        dusk::Clips::in_loop(self, slot, tick)
    }
}

impl dusk::Clips for Clips {
    fn takeoff(&self, s: usize, t: u32) -> Option<bool> {
        let c = self.0.get(&s)?;
        Some(
            c.motion
                .triggers
                .iter()
                .flat_map(|tr| &tr.records.frames)
                .any(|e| {
                    e.trigger == 0 && native_frame_event(e.frame as u16, t, c.duration, c.loop_top)
                }),
        )
    }
    fn gravity_frozen(&self, s: usize, t: u32) -> Option<bool> {
        soldier::Clips::no_gravity(self, s, t)
    }
    fn advance(&self, s: usize, t: u32) -> u32 {
        let at = self.0.get(&s).map_or(t, |c| c.clock(t));
        t.saturating_add(if at == 0 { 2 } else { 1 })
    }
    fn length(&self, s: usize) -> u32 {
        shadow::Clips::length(self, s)
    }
    fn loop_start(&self, s: usize) -> u32 {
        shadow::Clips::loop_start(self, s)
    }
    fn root(&self, s: usize, t: u32) -> [f32; 3] {
        shadow::Clips::root(self, s, t)
    }
    fn root_delta(&self, s: usize, t: u32) -> [f32; 3] {
        let Some(c) = self.0.get(&s) else {
            return [0.; 3];
        };
        let (at, next) = c.step(t);
        [0, 1, 2].map(|i| c.roots[next as usize][i] - c.roots[at as usize][i])
    }
    fn range(&self, s: usize, t: u32, r: u8) -> Option<bool> {
        let c = self.0.get(&s)?;
        let clock = c.clock(t);
        Some(
            c.motion
                .triggers
                .iter()
                .flat_map(|t| &t.records.ranges)
                .any(|e| {
                    e.trigger == 15 + r
                        && e.start_frame as u16 as u32 <= clock
                        && (e.end_frame as u16 == u16::MAX || clock < e.end_frame as u16 as u32)
                }),
        )
    }
    fn ended(&self, s: usize, t: u32) -> bool {
        self.0
            .get(&s)
            .is_some_and(|c| t > 0 && (c.clock(t - 1) + 1 >= c.duration))
    }
    fn in_loop(&self, s: usize, t: u32) -> bool {
        self.0.get(&s).is_some_and(|c| c.clock(t) >= c.loop_top)
    }
}

struct Arena<'a>(&'a RoomWorld);
impl soldier::Clips for Clips {
    fn no_gravity(&self, s: usize, t: u32) -> Option<bool> {
        let c = self.0.get(&s)?;
        let clock = c.clock(t);
        Some(
            c.motion
                .triggers
                .iter()
                .flat_map(|t| &t.records.ranges)
                .any(|r| {
                    matches!(r.trigger, 3 | 24 | 30)
                        && r.start_frame as u16 as u32 <= clock
                        && (r.end_frame as u16 == u16::MAX || clock < r.end_frame as u16 as u32)
                }),
        )
    }
}
impl shadow::Env for Arena<'_> {
    fn floor(&self, x: f32, z: f32, top: f32) -> Option<f32> {
        self.0.floor(x, z, top)
    }
}
impl dusk::Env for Arena<'_> {
    fn floor(&self, x: f32, z: f32, top: f32) -> Option<f32> {
        self.0.floor(x, z, top)
    }
    // The generated room has a flat floor and no step obstacles. Source
    // encounter step probes are not admitted by this development-room host.
    fn check_step(&self, _: [f32; 3], _: [f32; 3]) -> Option<u8> {
        Some(0)
    }
}

/// The parts of a hit's damage record the script-driven enemies read
/// (FUN_1403d23c0): the ATKP id and its RevengeDamage, the HP pool of the
/// struck shape, and who attacked.
#[derive(Clone, Copy, Debug, Default)]
pub struct HitRecordInfo {
    pub param_id: u16,
    pub revenge: u8,
    /// ATKP +0x2b, a Light Cycle rider's reaction.
    pub tr_reaction: u8,
    pub pool: u8,
    pub by_leader: bool,
    pub by_party: bool,
}

/// What the hit routines read from the victim before the hit lands.
#[derive(Clone, Copy, Debug)]
pub struct HitGate {
    /// Pattern bit 13 on (`(+0xd10 | +0xd14) & !+0xd18`): FUN_1403d1730
    /// starts no spark, FUN_1403d12c0 plays no sound, FUN_140410d60 does
    /// nothing.
    pub ignores: bool,
    /// BTLOBJ vt+0xb8 ("cannot be damaged", FUN_1403d3570): the spark's
    /// context is 4.
    pub invulnerable: bool,
    /// The resists at status +0x1a8 (by element) and +0x1ae (general)
    /// that FUN_1403ce740 multiplies.
    pub weakness: [i32; 7],
    /// +0x120 bit 9: FUN_1403d1b40 starts no damage effect on it.
    pub no_damage_effect: bool,
}

impl HitGate {
    pub const OPEN: HitGate = HitGate {
        ignores: false,
        invulnerable: false,
        weakness: [100; 7],
        no_damage_effect: false,
    };

    /// FUN_1403ce740: `+0x1a8[element] * +0x1ae == 0` sets the hit's flag
    /// bit 2 (no damage, sound, victim or damage effect; the zero spark).
    pub fn zero(&self, element: u8) -> bool {
        let w = self
            .weakness
            .get(usize::from(element))
            .copied()
            .unwrap_or(1);
        w * self.weakness[6] == 0
    }

    /// FUN_1403d1730's spark context for a hit the record `counted`.
    pub fn context(&self, counted: bool) -> u64 {
        if !self.invulnerable && counted { 1 } else { 4 }
    }
}

impl Brain {
    /// [`HitGate`] of this victim (the hand ports are always open but for
    /// their resists).
    pub fn hit_gate(&self) -> HitGate {
        match self {
            Self::Script(a) => a.hit_gate(),
            Self::Shadow(a) => HitGate {
                weakness: a.stats.weakness,
                ..HitGate::OPEN
            },
            Self::Dusk(a) => HitGate {
                weakness: a.stats.weakness,
                ..HitGate::OPEN
            },
            Self::Soldier(a) => HitGate {
                weakness: a.stats.weakness,
                ..HitGate::OPEN
            },
        }
    }
}

pub struct BattleActor {
    pub brain: Brain,
    pub assets: EnemyCombat,
    pub pose: ShapePose,
    pub motion: Arc<SelectedMotion>,
    pub frame: f32,
    pub serial: u64,
    pub windows: Vec<AttackWindow>,
    pub contacts: ContactState,
    /// The HP after each hit applied this tick, in order: the damage events
    /// the lock manager hands the Scan gauge (FUN_1403d2eb0 / FUN_1403d2c50).
    pub hp_events: Vec<(u8, i32)>,
    /// The hook on Sora this actor's script held when last looked at
    /// (`player_hook`), for [`drop_older_player_hooks`].
    pub player_hook_seen: Option<u32>,
    clips: Arc<Clips>,
    pub paused: bool,
    pub error: Option<String>,
    /// A script brain's effect containers (see [`ScriptFx`]).
    script_fx: Option<ScriptFx>,
    /// The bones of this tick's pose, for effects bound to them.
    pub bones: super::enemy_combat::ActorBones,
    /// The skeleton this tick's pose came from, with its motion and source
    /// key, until the shown pose takes it (`take_skeleton`).
    skeleton: Option<(Arc<SelectedMotion>, f32, super::enemy_combat::Skeleton)>,
    /// It has had its first update.
    started: bool,
    /// The ENMP row its assets were read with, until its OBJ_INIT has said.
    sheet_row: Option<u16>,
    /// [Rewrite debug] The debug menu's spawn options it was made with.
    pub rules: SpawnRules,
    /// [Rewrite design] When its attack last reached the player it is after.
    pub reached: Option<u64>,
}

/// [Rewrite debug] The debug menu's spawn options, kept by each enemy it
/// spawns (none of the game's own enemies has any): Infinite health and
/// Doesn't attack back.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SpawnRules {
    /// Hits land and react, but its HP is held at its maximum and never
    /// reaches 0 (`Brain::hold_hp`).
    pub endless_hp: bool,
    /// Its AI is given Sora far above it (as Enemies ignore Sora, for this
    /// enemy only), and its attacks reach no one.
    pub harmless: bool,
}

impl SpawnRules {
    /// Where its AI is told Sora stands: `sora`, or far above itself when it
    /// does not attack (or every enemy ignores Sora).
    pub fn sora_for_ai(self, sora: [f32; 3], own: [f32; 3], all_ignore: bool) -> [f32; 3] {
        if self.harmless || all_ignore {
            [own[0], own[1] + super::debug_menu::IGNORED_HEIGHT, own[2]]
        } else {
            sora
        }
    }
}

/// A script brain's effects on the tracked effect path (`spell_fx`), as the
/// summon's: each call on the PAX of the object whose script made it
/// (FUN_1403cc650's object effects), loaded on first use. Every brain of the
/// source shares one store (`enemy_prepare::fx`), which holds the area's
/// fighters' PAX; the brain holds the others it loads.
struct ScriptFx {
    shared: Arc<std::sync::Mutex<FxStore>>,
    own: HashMap<u32, Option<Arc<data::object_effect::Pax>>>,
}

impl ScriptFx {
    fn new(shared: Arc<std::sync::Mutex<FxStore>>) -> Self {
        Self {
            shared,
            own: HashMap::new(),
        }
    }

    fn pax(&mut self, entry: u32) -> Option<Arc<data::object_effect::Pax>> {
        let Self { shared, own } = self;
        own.entry(entry)
            .or_insert_with(|| shared.lock().ok()?.pax(entry))
            .clone()
    }
}

/// The PAX of each object a script brain's effects name.
pub struct FxStore {
    library: data::path_lookup::Library,
    models: HashMap<u32, String>,
    paxes: HashMap<u32, Option<Arc<data::object_effect::Pax>>>,
    /// The objects whose PAX are kept (the area's fighters).
    keep: std::collections::HashSet<u32>,
}

impl FxStore {
    pub fn open(source: &ProbeSource) -> Option<Self> {
        let library = data::path_lookup::Library::open(source).ok()?;
        let objects = super::enemy_prepare::objects(source).ok()?;
        let models = objects
            .iter()
            .map(|o| {
                (
                    o.object_id,
                    String::from_utf8_lossy(&o.model_name).into_owned(),
                )
            })
            .collect();
        Some(Self {
            library,
            models,
            paxes: HashMap::new(),
            keep: Default::default(),
        })
    }

    /// Keeps the PAX of `keep`'s objects only, from now on.
    pub fn keep_only(&mut self, keep: std::collections::HashSet<u32>) {
        self.paxes.retain(|e, _| keep.contains(&(e & 0x0fff_ffff)));
        self.keep = keep;
    }

    /// An object's PAX: kept for the area's fighters, else read each time
    /// (the brain that asked keeps it).
    pub fn pax(&mut self, entry: u32) -> Option<Arc<data::object_effect::Pax>> {
        if let Some(p) = self.paxes.get(&entry) {
            return p.clone();
        }
        let name = self.models.get(&(entry & 0x0fff_ffff))?;
        let p = super::drive_room::object_pax(&mut self.library, name).map(Arc::new);
        if self.keep.contains(&(entry & 0x0fff_ffff)) {
            self.paxes.insert(entry, p.clone());
        }
        p
    }
}

/// The supported enemies' objentry ids and model names.
pub const SUPPORTED: [(u32, &str); 4] = [
    (301, "M_EX010"),
    (302, "M_EX020"),
    (318, "M_EX990"),
    (SEPHIROTH, "N_HB630"),
];
/// Sephiroth's objentry id (model N_HB630): the one boss run by the
/// object script alone.
pub const SEPHIROTH: u32 = 2230;

/// An object's YS::VOICE_EE: the line it was asked for (+0xc, -1 none), the
/// priority of the last accepted request (+0x10) and the line playing
/// (+0x14, its request handle: here the mixer key). [I] The priority's
/// starting value is taken as 0.
#[derive(Clone, Copy, Debug, Default)]
pub struct VoiceSlot {
    pending: Option<u32>,
    priority: i32,
    playing: Option<u32>,
}

impl VoiceSlot {
    /// FUN_1403ce580: a request is taken when nothing waits or plays, or
    /// when its priority is at least the held one.
    pub fn request(&mut self, line: u32, priority: i32) -> bool {
        let taken = (self.pending.is_none() && self.playing.is_none()) || self.priority <= priority;
        if taken {
            self.pending = Some(line);
            self.priority = priority;
        }
        taken
    }

    /// FUN_1403ce260, the object's update: a waiting line stops the one
    /// playing (FUN_1401de500) and plays (FUN_1403ce560 -> FUN_1401de230)
    /// under a new key from `key`; otherwise a line that finished is
    /// dropped. Returns (the key to stop, the line to play and its key).
    pub fn update(
        &mut self,
        still_playing: impl Fn(u32) -> bool,
        key: impl FnOnce() -> u32,
    ) -> (Option<u32>, Option<(u32, u32)>) {
        if let Some(line) = self.pending.take() {
            let k = key();
            let stop = self.playing.replace(k);
            return (stop, Some((line, k)));
        }
        if self.playing.is_some_and(|k| !still_playing(k)) {
            self.playing = None;
        }
        (None, None)
    }

    /// The key of the line playing.
    pub fn playing_key(&self) -> Option<u32> {
        self.playing
    }
}
/// The ENMP row Sephiroth's script binds.
pub const SEPHIROTH_SHEET: u16 = 140;
/// The row `btlobj_set_sheet` falls back to (FUN_1403ebf30): the host's
/// stand-in until the object's own script binds its sheet.
const FALLBACK_SHEET: u16 = 0x45;
/// Objects that can fight in the room: the bosses and the ordinary enemies
/// (objentry types 3, 12 and 4, 21, OpenKH Objentry.cs's names), each run by
/// its own object script. The objects a boss's fight searches for (8, 13 and
/// 23) only in a boss fight, or with `KH2RW_ENEMY_BOSSES` for unattended runs,
/// and the field's gimmicks of those types as [`field_gimmick`] allows.
/// Halloween Town's wrapping gun, a player object (type 0), runs its own
/// script as a room actor too (`nm_gun`).
pub fn supported(e: &Entry) -> bool {
    matches!(e.object_type, 3 | 4 | 12 | 21)
        || super::nm_gun::is_gun(e.object_id)
        || super::carpet_room::is_field_carpet(e.object_id)
        || (matches!(e.object_type, 8 | 9 | 13 | 23)
            && (fight_objects() || field_gimmick(&e.model_name)))
}

/// The field rooms' gimmick objects (types 8, 13, 23: `F_` models) take
/// part as the objects of a boss's fight do: [`CHECKED_GIMMICKS`] always,
/// every one in story mode ([`story_gimmick`]: their scripts raise the
/// signals the story waits on, Day 5's jobs among them), and in the sandbox
/// only those `KH2RW_FIELD_GIMMICKS=<model>[,<model>...]|all` [Test] names
/// (which also stands in for story mode's choice when set).
pub fn field_gimmick(model: &str) -> bool {
    let name = model.trim_end_matches('\0');
    if CHECKED_GIMMICKS.contains(&name) {
        return true;
    }
    let Some(list) = visual::env::var("KH2RW_FIELD_GIMMICKS") else {
        return story_gimmick(name);
    };
    list.split(',')
        .map(str::trim)
        .any(|m| m == "all" || m.eq_ignore_ascii_case(name))
}

/// Story mode's gimmicks: all but those another system of the room makes
/// itself (the skateboards, `skateboard_room`; the light cycles,
/// `light_cycle_race`; the Hundred Acre Wood games' props, `pooh_room`).
fn story_gimmick(name: &str) -> bool {
    super::story_events::enabled() && story_gimmick_name(name)
}

/// The gimmicks story mode makes (`story_gimmick` less the mode): the
/// catalog keeps them all, as story mode can start after it is read (F3's
/// Story chain page).
pub fn story_gimmick_name(name: &str) -> bool {
    let name = name.trim_end_matches('\0');
    !name.starts_with("F_TT010") && name != "F_TR140" && !name.contains("F_PO")
}

/// The gimmick objects that take part without `KH2RW_FIELD_GIMMICKS`: the
/// Light Cycle track's walls, which its streaming points make (T1174).
const CHECKED_GIMMICKS: &[&str] = &["F_TR100"];

static BOSS_FIGHT: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// `--boss-fight`, set while the options are read: the room is an area's
/// boss fight (boss_fight.rs).
pub fn set_boss_fight() {
    BOSS_FIGHT.store(true, std::sync::atomic::Ordering::Relaxed);
}

pub fn boss_fight() -> bool {
    BOSS_FIGHT.load(std::sync::atomic::Ordering::Relaxed)
}

/// The objects a boss's fight searches for take part.
pub fn fight_objects() -> bool {
    boss_fight() || visual::env::is_set("KH2RW_ENEMY_BOSSES")
}
/// The hand-written Soldier, Shadow and Dusk brains, kept for comparison
/// runs only (`KH2RW_ENEMY_AI=port`).
fn hand_port(e: &Entry) -> bool {
    std::env::var("KH2RW_ENEMY_AI").is_ok_and(|v| v == "port")
        && matches!(
            (e.object_id, e.model_name.as_str(), e.character),
            (301, "M_EX010", 1000) | (302, "M_EX020", 1001) | (318, "M_EX990", 3000)
        )
}
pub fn target_params(source: &ProbeSource) -> Result<player::targeting::Params, String> {
    source.verify_session().map_err(|e| e.to_string())?;
    let mut lib = data::path_lookup::Library::open(source).map_err(|e| e.to_string())?;
    let system = lib.read("03system.bin").map_err(|e| e.to_string())?;
    let pref = super::bar_entry(&system, b"pref").map_err(|e| e.to_string())?;
    let plyr = super::bar_entry(pref, b"plyr").map_err(|e| e.to_string())?;
    let offset = u32::from_le_bytes(
        plyr.get(8..12)
            .ok_or("Sora PLYR offset absent")?
            .try_into()
            .map_err(|_| "PLYR offset invalid")?,
    ) as usize;
    let params =
        player::targeting::Params::read(plyr.get(offset..).ok_or("PLYR record outside table")?)
            .ok_or("Sora PLYR record truncated")?;
    if [
        params.range,
        params.dy_min,
        params.dy_max,
        params.hold,
        params.height_weight,
        params.angle_weight,
    ]
    .iter()
    .any(|v| !v.is_finite())
    {
        return Err("PLYR target parameters nonfinite".into());
    }
    source.verify_session().map_err(|e| e.to_string())?;
    Ok(params)
}
pub fn lock_range(source: &ProbeSource) -> Result<f32, String> {
    let mut lib = data::path_lookup::Library::open(source).map_err(|e| e.to_string())?;
    let system = lib.read("03system.bin").map_err(|e| e.to_string())?;
    let pref = super::bar_entry(&system, b"pref").map_err(|e| e.to_string())?;
    let sstm = super::bar_entry(pref, b"sstm").map_err(|e| e.to_string())?;
    let offset = u32::from_le_bytes(
        sstm.get(4..8)
            .ok_or("SSTM record offset absent")?
            .try_into()
            .map_err(|_| "SSTM offset invalid")?,
    ) as usize;
    let at = offset
        .checked_add(0x4c)
        .ok_or("SSTM lock offset overflow")?;
    let range = f32::from_le_bytes(
        sstm.get(at..at + 4)
            .ok_or("SSTM lock range absent")?
            .try_into()
            .map_err(|_| "SSTM lock range invalid")?,
    );
    if !range.is_finite() || range <= 0. {
        return Err("SSTM lock range invalid".into());
    }
    Ok(range)
}
/// An enemy a script made (`sysobj_appear`, M_EX870's M_EX960): its model and
/// motions. It lives in its maker's script world; the gallery draws it. Each
/// entry is read once and kept for the session, so a borrowed environment can
/// hand its clips out. [I] Its motions' attack windows are not read.
pub struct MadeKind {
    pub clips: Arc<Clips>,
}

fn made_kinds() -> &'static std::sync::Mutex<HashMap<u32, &'static MadeKind>> {
    static KINDS: std::sync::OnceLock<std::sync::Mutex<HashMap<u32, &'static MadeKind>>> =
        std::sync::OnceLock::new();
    KINDS.get_or_init(Default::default)
}

/// The motion sets of made boss parts (objentry type 3, Groundshaker's
/// B_LK130): they stay in their maker's world, which plays their motions.
fn made_parts() -> &'static std::sync::Mutex<HashMap<u32, &'static MadeKind>> {
    static PARTS: std::sync::OnceLock<std::sync::Mutex<HashMap<u32, &'static MadeKind>>> =
        std::sync::OnceLock::new();
    PARTS.get_or_init(Default::default)
}

/// The motions of a made boss part already read.
pub fn made_part(entry: u32) -> Option<&'static MadeKind> {
    made_parts().lock().ok()?.get(&entry).copied()
}

/// The kind of a made enemy already read.
pub fn made_kind(entry: u32) -> Option<&'static MadeKind> {
    made_kinds().lock().ok()?.get(&entry).copied()
}

/// A fighter's motions under its entry: other fighters' scripts can reach its
/// object, and a script can make one of its entry.
pub fn register_fighter_kind(entry: u32, clips: &Arc<Clips>) {
    if let Ok(mut kinds) = made_kinds().lock() {
        kinds.entry(entry).or_insert_with(|| {
            Box::leak(Box::new(MadeKind {
                clips: clips.clone(),
            }))
        });
    }
}

/// Reads a made enemy's motions the first time its entry is made.
pub fn load_made_kind(source: &ProbeSource, object: &data::objentry::ObjectEntry) {
    if made_kind(object.object_id).is_some() {
        return;
    }
    load_into(made_kinds(), source, object);
}

/// Reads a made boss part's motions the first time its entry is made.
pub fn load_made_part(source: &ProbeSource, object: &data::objentry::ObjectEntry) {
    if made_part(object.object_id).is_some() {
        return;
    }
    load_into(made_parts(), source, object);
}

/// A party member's set as a script drives the member's stand-in: a player
/// type's set holds four variants of each motion (slot = id * 4 + variant),
/// and FUN_1403c7c50 starts the first present one in the stance's order
/// (`data::motion::motion_set_index`; [I] the battle stance with the weapon
/// out, as B_EX170_LAST's Riku holds his). So `sysobj_motion_start` 197 and
/// `obj_motion_hook` 251 name motion ids; the clips and hook tables are
/// keyed by id here. A set without variants keeps its slots.
pub fn load_member_part(source: &ProbeSource, object: &data::objentry::ObjectEntry) {
    if made_part(object.object_id).is_some() {
        return;
    }
    let Ok(entry) = super::enemy_catalog::plain_entry(source, object) else {
        return;
    };
    let Ok(kind) = super::enemy_catalog::load_entry_kind(source, &entry) else {
        return;
    };
    let Ok(clips) = build_clips(&kind, |_| Ok(Vec::new())) else {
        return;
    };
    let clips = if kind.variants {
        clips.by_motion_id()
    } else {
        clips
    };
    if let Ok(mut kinds) = made_parts().lock() {
        kinds.insert(
            object.object_id,
            Box::leak(Box::new(MadeKind {
                clips: Arc::new(clips),
            })),
        );
    }
}

fn load_into(
    registry: &std::sync::Mutex<HashMap<u32, &'static MadeKind>>,
    source: &ProbeSource,
    object: &data::objentry::ObjectEntry,
) {
    let Ok(entry) = super::enemy_catalog::plain_entry(source, object) else {
        return;
    };
    let Ok(kind) = super::enemy_catalog::load_entry_kind(source, &entry) else {
        return;
    };
    let Ok(clips) = build_clips(&kind, |_| Ok(Vec::new())) else {
        return;
    };
    if let Ok(mut kinds) = registry.lock() {
        kinds.insert(
            object.object_id,
            Box::leak(Box::new(MadeKind {
                clips: Arc::new(clips),
            })),
        );
    }
}

/// The clips of a kind's motion set: native clock, root motion, the attack
/// windows `windows` gives and the trigger tables the engine reads.
pub fn build_clips(
    kind: &Kind,
    mut windows: impl FnMut(&SelectedMotion) -> Result<Vec<AttackWindow>, String>,
) -> Result<Clips, String> {
    let mut clips = HashMap::new();
    for (choice, m) in kind
        .motions
        .iter()
        .enumerate()
        .filter(|(_, m)| m.status.is_none())
    {
        let motion = kind.load_motion(choice).map_err(|e| e.to_string())?;
        clips.insert(
            m.slot,
            build_clip(kind, choice, m.slot, motion, &mut windows)?,
        );
    }
    // An objentry row naming no motion set (B_BB130, F_BB090): its motions are
    // no-ops and the model holds its bind pose.
    if kind.motions.is_empty() {
        let pose = kind
            .model
            .skinning
            .bind_pose(data::model_pose::PoseProfile::Modern)
            .map_err(|e| e.to_string())?;
        let motion = Arc::new(SelectedMotion::held(pose.matrix_bits));
        clips.insert(0, build_clip(kind, 0, 0, motion, &mut windows)?);
    }
    let mut hooks = HashMap::new();
    for (hook, motions) in kind.hook_tables() {
        let mut table = clips.clone();
        for (slot, motion) in motions {
            let choice = clips.get(&slot).map_or(0, |c: &Clip| c.choice);
            // A table's motion outside the admitted profile stays the set's.
            if let Ok(clip) = build_clip(kind, choice, slot, motion, &mut windows) {
                table.insert(slot, clip);
            }
        }
        hooks.insert(hook, Clips(table, HashMap::new()));
    }
    Ok(Clips(clips, hooks))
}

fn build_clip(
    kind: &Kind,
    choice: usize,
    slot: usize,
    motion: Arc<SelectedMotion>,
    windows: &mut impl FnMut(&SelectedMotion) -> Result<Vec<AttackWindow>, String>,
) -> Result<Clip, String> {
    {
        // An absent type-16 entry means no events, including the ordinary
        // Shadow/Soldier idle clips. It is not a malformed event table.
        if motion.triggers.len() > 1
            || motion.triggers.iter().any(|t| {
                t.records.declared_frame_offset < 0
                    || t.records.declared_frame_offset as usize != t.records.sequential_frame_offset
            })
        {
            return Err("native event table offset differs from admitted decoder".into());
        }
        let (start, _, fps, repeat) = motion.motion.frame_window().map_err(|e| e.to_string())?;
        let duration = motion.motion.raw.as_ref().map_or_else(
            || {
                motion
                    .motion
                    .interpolated_header_words
                    .get(1)
                    .copied()
                    .unwrap_or(0)
            },
            |r| r.raw_header_words[4],
        );
        // Clock 0 is the motion's first key, which can be negative (Air
        // Pirate's slot 241 starts at -10): the evaluated sampler takes it.
        let loop_top = (repeat - start) * 60. / fps;
        if duration == 0
            || duration > 4096
            || !loop_top.is_finite()
            || loop_top < 0.
            || !start.is_finite()
            || !fps.is_finite()
            || fps <= 0.
        {
            return Err(format!(
                "slot {slot} native clock outside admitted profile (start {start}, fps {fps}, \
                 return {repeat}, length {duration})"
            ));
        }
        let mut roots = Vec::new();
        let mut turns = Vec::new();
        for t in 0..=duration {
            let key = t as f32 + start * 60. / fps;
            // A raw-matrix motion (No. 4, B_EX210, B_EX380) carries its root
            // in its own table; the pose is sampled the same way when shown.
            let root = match &motion.motion.raw {
                Some(raw) => raw.sample(key).map_err(|e| e.to_string())?.1,
                None if kind.model.skinning.bones.is_empty() => [0.; 3],
                // (Shared: a mod's motion made for another skeleton, as the
                // Mirage Arena Addon's Behemoth has, poses the bones it fits.)
                None => {
                    let bones = &kind.model.skinning.bones;
                    motion_eval::evaluate_shared(bones, &motion.motion, key, bones.len())
                        .map_err(|e| e.to_string())?
                        .root_translation
                }
            };
            if root.iter().any(|v| !v.is_finite()) {
                return Err("nonfinite root motion".into());
            }
            roots.push(root);
            // [U] A raw-matrix motion's root is read without a heading.
            let heading = motion_eval::root_at(&motion.motion, key)
                .map_err(|e| e.to_string())?
                .heading();
            if !heading.is_finite() {
                return Err("nonfinite root motion".into());
            }
            turns.push(heading);
        }
        if turns.iter().all(|t| *t == 0.) {
            turns = Vec::new();
        }
        let windows = windows(&motion)?;
        let events = enemy::motion::MotionEvents {
            ranges: motion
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
            frames: motion
                .triggers
                .iter()
                .flat_map(|t| &t.records.frames)
                .map(|f| enemy::motion::FrameEvent {
                    frame: f.frame as u16,
                    kind: f.trigger,
                    params: f.parameters.iter().map(|&v| v as u16).collect(),
                })
                .collect(),
        };
        // A script-only object keeps its motions' clocks and events; it has no
        // bones to pose.
        let motion = if kind.model.skinning.bones.is_empty() {
            Arc::new(SelectedMotion::held(Vec::new()))
        } else {
            motion
        };
        Ok(Clip {
            choice,
            motion,
            duration,
            // Every installed motion loops on a whole tick inside its
            // length; a mod's (Mirage Arena Addon's Meow Wow: 50 fps, its
            // return counted in its own frames) is held to that, not refused.
            loop_top: (loop_top.round() as u32).min(duration),
            start,
            fps,
            roots,
            turns,
            windows,
            events,
        })
    }
}

/// Sora holds one hook (+0xd48): FUN_14042ca20 stops the thread he held
/// before when another object hooks him. Each script here keeps its own
/// stand-in of him, so a hook a script started since the last look stops the
/// others' (Poster Duty: each poster hooks him for its leap, and the
/// poster left behind went on reading his marks and counted the next one
/// too).
fn drop_older_player_hooks(actors: &mut [super::enemy_gallery::GalleryActor]) {
    let hook = |b: &BattleActor| match &b.brain {
        Brain::Script(s) => s.player_hook(),
        _ => None,
    };
    // (Each player of a party holds one of his own: an actor's is on the
    // Sora it is after.)
    let fresh: Vec<(Option<u8>, bool)> = actors
        .iter()
        .map(|a| {
            let new = |b: &BattleActor| hook(b).is_some() && hook(b) != b.player_hook_seen;
            (a.chase_slot, a.battle.as_ref().is_some_and(new))
        })
        .collect();
    for (i, a) in actors.iter_mut().enumerate() {
        let newest = fresh.iter().rposition(|f| *f == (a.chase_slot, true));
        let Some(b) = a.battle.as_mut() else {
            continue;
        };
        if newest.is_some_and(|n| n != i)
            && hook(b).is_some()
            && let Brain::Script(s) = &mut b.brain
        {
            s.drop_player_hook();
        }
        b.player_hook_seen = hook(b);
    }
}

/// The script of an actor after `after` (another player's slot; None: this
/// game's Sora) keeps the Sora of `seat` from harm.
pub fn shields(seat: Option<u8>, after: Option<u8>, battle: Option<&BattleActor>) -> bool {
    after == seat
        && matches!(battle.map(|b| &b.brain), Some(Brain::Script(s)) if s.shields_player())
}

/// The ENMP row an actor's assets are first read with.
pub fn first_binding(entry: &Entry) -> EnemyBinding {
    let port = hand_port(entry);
    if entry.object_id == SEPHIROTH {
        // His OBJ_INIT binds ENMP row 140 (`btlobj_set_sheet(self, 140,
        // 0)`, FUN_140411350); the host builds the same sheet up front so
        // his attacks on Sora use its strength.
        EnemyBinding {
            enmp_id: SEPHIROTH_SHEET,
            prize_id: None,
        }
    } else if !port {
        // An ordinary enemy's init binds its own row (Soldier 33, Shadow
        // 34, Dusk 41); the assets are read again with that row once the
        // script has run.
        EnemyBinding {
            enmp_id: FALLBACK_SHEET,
            prize_id: None,
        }
    } else if entry.character == 3000 {
        EnemyBinding {
            enmp_id: 41,
            prize_id: Some(6),
        }
    } else if entry.character == 1000 {
        EnemyBinding {
            enmp_id: 33,
            prize_id: Some(1),
        }
    } else {
        EnemyBinding {
            enmp_id: 34,
            prize_id: Some(2),
        }
    }
}

/// What an area's spawn record gives the object it places.
#[derive(Clone, Copy, Debug, Default)]
pub struct Spawned {
    /// The record's serial (0: not placed by an area).
    pub serial: u16,
    /// Its arguments 1 and 2 (unit arguments 1 and 2).
    pub args: [i32; 2],
    /// Its byte +0x31 by world.
    pub carried: super::enemy_script::Carried,
}

impl BattleActor {
    /// A script brain whose effects play on the tracked path (it has object
    /// PAXes to start them from).
    pub fn draws_script_effects(&self) -> bool {
        matches!(self.brain, Brain::Script(_)) && self.script_fx.is_some()
    }

    #[allow(clippy::too_many_arguments)]
    pub fn load(
        source: &Arc<ProbeSource>,
        entry: &Entry,
        kind: &Kind,
        position: Vec3,
        yaw: f32,
        level: u16,
        difficulty: combat::Difficulty,
        spawned: Spawned,
        adopted: Option<Box<enemy::world::Object>>,
    ) -> Result<Self, String> {
        if !supported(entry) {
            return Err("only enemies and bosses (objentry types 3, 4, 12 and 21) fight".into());
        }
        if kind.variants {
            return Err("contextual motion variants are not qualified for battle".into());
        }
        let port = hand_port(entry);
        let binding = first_binding(entry);
        let sheet_row = Some(binding.enmp_id);
        // Both read once for the source (`enemy_prepare`), most often ahead
        // as the area was entered.
        let assets = super::enemy_prepare::combat(source, entry, kind, binding, level, difficulty)?;
        let clips = super::enemy_prepare::clips(source, entry, kind, &assets)?;
        let brain = if !port {
            let brain = super::enemy_script::ScriptBrain::load(
                source,
                &entry.model_name,
                position.to_array(),
                yaw,
                assets.stats,
                assets.sstm,
                clips.clone(),
                super::enemy_script::ScriptSetup {
                    object_type: assets.object_type,
                    entry_id: entry.object_id,
                    sheets: Some(assets.sheets.clone()),
                    patn: assets.patn.clone(),
                    spawn_serial: spawned.serial,
                    spawn_args: spawned.args,
                    carried: spawned.carried,
                    character: entry.character,
                    entry_weight: assets.weight,
                    entry_flags: entry.flags,
                    target_type: entry.target_type,
                    object_id: adopted
                        .as_ref()
                        .map_or_else(super::enemy_script::next_fighter_id, |o| o.id),
                },
                super::boss::spawner(source).map(|s| Box::new(s) as Box<dyn enemy::world::Spawner>),
                adopted,
            )?;
            Brain::Script(Box::new(brain))
        } else if entry.character == 1000 {
            Brain::Soldier(Box::new(soldier::Soldier::new(
                position.to_array(),
                yaw,
                assets.stats,
                assets.sstm,
            )))
        } else if entry.character == 3000 {
            Brain::Dusk(Box::new(dusk::Dusk::new(
                position.to_array(),
                yaw,
                assets.stats,
                assets.sstm,
            )))
        } else {
            Brain::Shadow(Box::new(Shadow::new(
                position.to_array(),
                yaw,
                assets.stats,
                assets.sstm,
            )))
        };
        // FUN_1403dacb0 starts motion 0 only if the set has it (N_CM020_BTL's
        // has not): the pose is then its first motion's until the script
        // starts one.
        let c = clips
            .0
            .get(&brain.motion())
            .or_else(|| clips.0.values().min_by_key(|c| c.choice))
            .ok_or("the motion set has no motions")?;
        let frame = c.key(0);
        let (pose, bones) =
            assets.sample_shapes(kind, &c.motion, frame, position, yaw, RootPose::Moved)?;
        let script_fx = matches!(brain, Brain::Script(_))
            .then(|| super::enemy_prepare::fx(source).map(ScriptFx::new))
            .flatten();
        Ok(Self {
            brain,
            motion: c.motion.clone(),
            windows: c.windows.clone(),
            assets,
            pose,
            frame,
            serial: 0,
            contacts: ContactState::default(),
            hp_events: Vec::new(),
            player_hook_seen: None,
            clips,
            paused: false,
            error: None,
            script_fx,
            bones,
            skeleton: None,
            started: false,
            sheet_row,
            rules: SpawnRules::default(),
            reached: None,
        })
    }
    /// The object turns with its motion's root, so its pose goes without that
    /// turn: a script's object, but while a blend runs (FUN_1403c7b20).
    pub fn turns_with_root(&self) -> bool {
        matches!(self.brain, Brain::Script(_)) && self.brain.blend() <= 0.
    }

    /// The skeleton of `motion` at `key` when this tick evaluated just that.
    pub fn take_skeleton(
        &mut self,
        motion: &Arc<SelectedMotion>,
        key: f32,
    ) -> Option<super::enemy_combat::Skeleton> {
        self.skeleton
            .take()
            .filter(|(m, k, _)| Arc::ptr_eq(m, motion) && k.to_bits() == key.to_bits())
            .map(|(_, _, s)| s)
    }

    pub fn tick(
        &mut self,
        world: &RoomWorld,
        player: [f32; 3],
        kind: &Kind,
        rng: &mut ScriptRandom,
    ) -> Result<(usize, f32), String> {
        if !self.paused && !self.brain.gone() {
            match &mut self.brain {
                Brain::Script(a) => {
                    a.wall_radius = self.assets.wall_radius;
                    a.set_map_body(self.assets.map_body, self.assets.bodyless);
                    // The searcher's TARGET shapes (FUN_1403b4f10 kind 3,
                    // posed by FUN_1403c9c00): last tick's pose, the groups
                    // that are on.
                    let groups = self.assets.default_groups;
                    let targets = self
                        .pose
                        .targets
                        .iter()
                        .filter(|s| a.group_on(i32::from(s.group), groups))
                        .map(|s| enemy::sysobj::TargetShape {
                            group: s.group,
                            centre: s.centre.to_array(),
                            radius: s.radius,
                        })
                        .collect();
                    a.set_target_shapes(targets);
                    a.tick(world, player, rng)
                }
                Brain::Shadow(a) => a.tick(rng, &*self.clips, &Arena(world), player, player),
                Brain::Dusk(a) => a.tick(
                    dusk::Input::arena(
                        player,
                        player,
                        actor_physics::ObjParams::defaults(self.assets.sstm.fall_max).turn,
                    ),
                    &*self.clips,
                    &Arena(world),
                    rng,
                ),
                Brain::Soldier(a) => a.tick(
                    dusk::Input::arena(
                        player,
                        player,
                        actor_physics::ObjParams::defaults(self.assets.sstm.fall_max).turn,
                    ),
                    &*self.clips,
                    &Arena(world),
                    rng,
                ),
            }
        } else if !self.paused
            && let Brain::Script(a) = &mut self.brain
            && a.holds_player_hook()
        {
            a.tick_player_hooks(world, player, rng);
        }
        if let Some(f) = self.brain.fault() {
            return Err(f);
        }
        let clips = self
            .brain
            .motion_table()
            .and_then(|h| self.clips.hook(h))
            .unwrap_or(&self.clips);
        // A script's object may be on a slot its set lacks (FUN_1403c65e0: it
        // stops on an ended motion): the last pose stays.
        let Some(c) = clips.0.get(&self.brain.motion()) else {
            return Ok((0, self.frame));
        };
        self.motion = c.motion.clone();
        self.serial = self.brain.serial();
        self.frame = c.clock(self.brain.elapsed()) as f32;
        self.windows = if self.brain.blend() > 0. {
            Vec::new()
        } else {
            c.windows.clone()
        };
        let key = c.key(if self.brain.blend() > 0. {
            0
        } else {
            self.brain.elapsed()
        });
        self.skeleton = None;
        let skeleton;
        (self.pose, self.bones, skeleton) = self.assets.sample_kept(
            kind,
            &self.motion,
            key,
            Vec3::from_array(self.brain.position()),
            self.brain.yaw(),
            RootPose::of(self.turns_with_root()),
        )?;
        self.skeleton = Some((self.motion.clone(), key, skeleton));
        Ok((c.choice, key))
    }
}

/// A fighter still in the fight, whose objects are in the engine's list.
pub(super) fn fighter_brain(
    actor: &mut super::enemy_gallery::GalleryActor,
) -> Option<&mut super::enemy_script::ScriptBrain> {
    let battle = actor.battle.as_mut().filter(|b| b.error.is_none())?;
    if battle.brain.gone() {
        return None;
    }
    match &mut battle.brain {
        Brain::Script(a) => Some(&mut **a),
        _ => None,
    }
}

/// FUN_1403c9d40 tells every object of the list; each fighter's own objects
/// were told in its tick, the others hear it in their next. It asks nothing
/// of who shouted: one that left in the same frame is heard too (the Hydra's
/// necks shout as they are cut, and are gone).
fn pass_shouts(game: &mut Game, actors: &mut [super::enemy_gallery::GalleryActor], tick: u64) {
    let mut sent: Vec<(usize, Vec<enemy::world::Shout>)> = Vec::new();
    for (k, actor) in actors.iter_mut().enumerate() {
        let battle = actor.battle.as_mut().filter(|b| b.error.is_none());
        if let Some(Brain::Script(a)) = battle.map(|b| &mut b.brain) {
            let shouts = a.take_sent_shouts();
            if !shouts.is_empty() {
                sent.push((k, shouts));
            }
        }
    }
    for (from, shouts) in &sent {
        for shout in shouts {
            game.event(serde_json::json!({"event":"enemy_shout","tick":tick,
                "actor":actors[*from].id,"name":String::from_utf8_lossy(&shout.name),
                "shouter":shout.shouter,"delay":shout.delay}));
        }
        for (k, actor) in actors.iter_mut().enumerate() {
            if k != *from
                && let Some(a) = fighter_brain(actor)
            {
                a.hear_shouts(shouts);
            }
        }
    }
}

/// FUN_14040ad70 between a battle actor and a Sora, by weight: the actor's
/// part is moved here. Returns it and what the Sora's displacement loses.
fn part_from_sora(
    battle: &mut BattleActor,
    mut sora: player::body_push::Body,
) -> Option<([f32; 3], [f32; 3])> {
    let mut other = player::body_push::Body {
        shapes: super::actor_push::shapes(
            &battle.assets.obj_shapes,
            battle.brain.position(),
            battle.brain.yaw(),
        ),
        weight: battle.assets.weight,
        fixed: battle.brain.push_fixed(),
    };
    let (moved, back) = player::body_push::resolve(&mut sora, &mut other, [0.; 3]);
    battle.brain.nudge([moved[0], 0., moved[2]]);
    (moved != [0.; 3] || back != [0.; 3]).then_some((moved, back))
}

pub fn tick(
    mut game: ResMut<Game>,
    mut gallery: ResMut<EnemyGallery>,
    minigames: Res<super::minigame_room::MinigameLink>,
    area: Option<Res<super::room_area::AreaRes>>,
) {
    let place = area
        .as_ref()
        .map(|a| (i32::from(a.current.world), i32::from(a.current.area)));
    // What created hits start where they landed, as they land (a hit stop
    // or not).
    super::move_runner::land(&mut game);
    // The dice and card modes' speeds on the worn body (Luxord, the Gambler).
    super::capture_form::keep(&mut game);
    // A created hit's hit stop holds the enemies with Sora (`simulate`).
    if game.move_runner.holding() {
        return;
    }
    let tick = game.tick.saturating_sub(1);
    // A limit camera's push (FUN_1403dba40 -> FUN_14040b0c0): each enemy's
    // first body shape touching the cylinder on Sora is taken out of it.
    // [I] Every battle actor still fighting stands for the exe's objects
    // with +0x6c8 bit 4, and FUN_1403ba7d0's exception is not read.
    if let Some((at, radius)) = game
        .limits
        .party_limit
        .as_mut()
        .and_then(|r| r.camera_push.take())
    {
        let ring = player::body_push::Shape {
            kind: player::body_push::CYLINDER,
            centre: at,
            radius,
            height: radius,
        };
        for actor in &mut gallery.actors {
            let Some(battle) = actor.battle.as_mut() else {
                continue;
            };
            if !battle.brain.alive() || battle.brain.gone() {
                continue;
            }
            let shapes = super::actor_push::shapes(
                &battle.assets.obj_shapes,
                battle.brain.position(),
                battle.brain.yaw(),
            );
            if let Some(shape) = shapes.iter().find(|s| player::body_push::overlap(s, &ring)) {
                let d = player::body_push::separation(shape, &ring);
                battle.brain.nudge([-d[0], 0., -d[2]]);
                game.event(serde_json::json!({"event":"limit_camera_push","tick":tick,
                    "actor":actor.id,"moved":[-d[0], -d[2]]}));
            }
        }
        // The room's own enemy is one of those objects too: its body
        // shapes, as Sora's push uses them (`room_enemy`).
        let moved = game.enemy.as_mut().and_then(|rt| {
            if !rt.enabled
                || rt.enemy.gone
                || rt.enemy.current_act() == Some(player::shadow::ActKind::Dead)
            {
                return None;
            }
            let shapes = super::actor_push::shapes(&rt.obj_shapes, rt.enemy.position, rt.enemy.yaw);
            let shape = shapes
                .iter()
                .find(|s| player::body_push::overlap(s, &ring))?;
            let d = player::body_push::separation(shape, &ring);
            rt.enemy.position[0] -= d[0];
            rt.enemy.position[2] -= d[2];
            Some([-d[0], -d[2]])
        });
        if let Some(moved) = moved {
            game.event(serde_json::json!({"event":"limit_camera_push","tick":tick,
                "actor":"room","moved":moved}));
        }
    }
    let forward_kinematics_only = gallery.forward_kinematics_only;
    let Some(rt) = game.enemy.as_mut() else {
        return;
    };
    // Scripts consume one shared stream. Summoning a new actor must not
    // restart that stream or give every actor an identical private seed.
    let mut rng = std::mem::take(&mut rt.rng);
    // The scripts' `attack_new_combo_group` and the room's new attack groups
    // count on one counter (DAT_142a24afc, FUN_1403cf490).
    let mut groups = rt.next_group;
    // A spawn set's objects all exist before the first of them updates: a
    // script's first act may search for another (B_CA050 for its F_CA690_BTL).
    let spawning = gallery.spawns_pending();
    let (level, difficulty) = (rt.battle_level, rt.difficulty);
    let gallery = &mut *gallery;
    // FUN_14039c830 -> FUN_1403f6ea0 frees the teamwork blocks when the battle
    // world goes. [I] Here: once no actor is left.
    if gallery.actors.is_empty()
        && let Ok(mut team) = super::enemy_script::fighters_teamwork().lock()
    {
        team.keys.clear();
        team.words.clear();
    }
    // FUN_140409de0 with the object: a removed actor's meshes leave the
    // solve.
    if let RoomWorld::Map(map) = &game.world {
        map.retain_colliders(|owner| {
            // (A code mod's solid boxes are no actor's.)
            super::mod_room::solid_owner(owner)
                || gallery.actors.iter().any(|a| {
                    a.id == owner
                        && (a.battle.as_ref().is_some_and(|b| !b.brain.gone())
                            || super::shared_enemies::is_drawn(a))
                })
        });
    }
    // [KHC-066] An actor sent after another player runs with his Sora
    // swapped in for this game's: his place, his HP and air, his guard. The
    // others are out of the list for the loop.
    // (He whose command one is in keeps it, `shared_commands`; the commands
    // the other players took of them go to their scripts below.)
    let presses = super::shared_fight::take_presses();
    let presses =
        super::shared_commands::take_presses(&mut game, &mut gallery.actors, presses, tick);
    super::shared_commands::keep_pins(&game, &mut gallery.actors, tick);
    super::shared_enemies::choose_chase(&mut game, &mut gallery.actors, tick);
    drop_older_player_hooks(&mut gallery.actors);
    let party_host = !game.versus && !super::shared_enemies::following();
    let mut rivals = std::mem::take(&mut game.rivals);
    // The spells that hold enemies (Magnet): this Sora's, and those the other
    // players' games say theirs are (`shared_fight`), whichever of them an
    // actor is after.
    let mut held = game
        .magic
        .as_ref()
        .map_or_else(Vec::new, |m| m.volumes.clone());
    held.extend(super::shared_fight::holds());
    for k in 0..gallery.actors.len() {
        let (before, rest) = gallery.actors.split_at_mut(k);
        let Some((actor, after)) = rest.split_first_mut() else {
            break;
        };
        let Some(battle) = actor.battle.as_mut() else {
            continue;
        };
        if battle.error.is_some() || (spawning && !battle.started) {
            continue;
        }
        let swapped = actor
            .chase_slot
            .and_then(|slot| rivals.iter().position(|r| r.slot == slot));
        if let Some(i) = swapped {
            super::rival::swap(&mut game, &mut rivals[i]);
        }
        // (The scripts after the same Sora see what one of them set on him.
        // One that went without undoing it no longer counts.)
        let seat = actor.chase_slot;
        let mut same = before.iter().chain(&*after);
        enemy::world::set_player_shielded(
            shields(seat, actor.chase_slot, Some(&*battle))
                || same.any(|a| shields(seat, a.chase_slot, a.battle.as_ref())),
        );
        battle.started = true;
        // `KH2RW_CYCLE_BRAKE=<units>` [Test]: on the Light Cycle, while a
        // live rider rides behind Sora within that distance, Sora's kept
        // forward speed is dropped for the next step, so the rider comes
        // alongside where the autoplay's swings reach it. Not a rule of
        // the original.
        if game.sora.player.cycle_tuning.is_some()
            && battle.brain.hp() > 0
            && let Some(reach) =
                visual::env::var("KH2RW_CYCLE_BRAKE").and_then(|v| v.parse::<f32>().ok())
        {
            let at = battle.brain.position();
            let p = game.sora.player.position;
            let (s, c) = game.sora.player.yaw.sin_cos();
            let (dx, dz) = (at[0] - p[0], at[2] - p[2]);
            let ahead = dx * s + dz * c;
            if ahead < 0. && dx.hypot(dz) < reach {
                game.sora.player.cycle.speed = 0.;
            }
        }
        // `KH2RW_CYCLE_ATTACK=aim` [Test]: on the Light Cycle, a live rider
        // inside the reach of Sora's Cross swing asks the autoplay to swing
        // toward it. Motion 0xb8's attack spheres (as `cycle_swing_volume`
        // logs them) reach from 277 on his right to 14 on his left, 115
        // ahead or behind, radius 60 counted in, plus a rider's 100. Cross
        // swings to the left instead (0xb5) while the stick leans left: the
        // command manager's +0xb50 is the stick's x (FUN_1403b2340 writes
        // it, FUN_1404034b0 moves by it). Not a rule of the original.
        if game.sora.player.cycle_tuning.is_some()
            && battle.brain.hp() > 0
            && visual::env::var("KH2RW_CYCLE_ATTACK") == Some("aim")
        {
            let at = Vec3::from_array(battle.brain.position());
            let p = Vec3::from_array(game.sora.player.position);
            let l = Quat::from_rotation_y(game.sora.player.yaw).inverse() * (at - p);
            if l.z.abs() <= 215. && l.x.abs() <= 377. {
                // Local +x is Sora's left.
                super::tour_input::aim_cycle_swing(if l.x > 0. { -1 } else { 1 });
            }
        }
        // On the Light Cycle the riders' places every second, beside
        // Sora's (the race's runs read them).
        if game.sora.player.cycle_tuning.is_some() && tick.is_multiple_of(60) {
            let (at, hp, sora) = (
                battle.brain.position(),
                battle.brain.hp(),
                game.sora.player.position,
            );
            game.event(serde_json::json!({"event":"cycle_rider","tick":tick,
                "actor":actor.id,"position":at,"hp":hp,"sora":sora}));
        }
        // A summon's call stops the enemies until it is out
        // (FUN_1403b4320 from FUN_1403de460, FUN_1403baad0).
        battle.paused = actor.paused
            || game.unattended.cheats.enemy_frozen
            || super::summon::stops_enemies(&game)
            // (A code mod holds it, `enemy_freeze`.)
            || game.mod_ui.room.frozen(actor.id as u32);
        battle.brain.follow_capture(&held);
        if let Brain::Script(a) = &mut battle.brain {
            // The crowd's lists as its effects' last draws left them.
            if let Some(looks) = game
                .screen_state
                .laser_looks
                .take_if(|l| l.actor == actor.id)
            {
                a.apply_laser_looks(&looks);
            }
            // Its effects on the tracked path: their state after the room's
            // last effect update, as the script's effect tests see it.
            if let Some(sfx) = battle.script_fx.as_mut() {
                let base = super::enemy_script::ACTOR_FX_KEY | (actor.id & 0xff_ffff) << 32;
                a.fx.pax = a.object_entry(a.object_id()).and_then(|e| sfx.pax(e));
                a.fx.drawn = true;
                a.fx.anchor = Some(player::magic::Anchor::Actor(actor.id));
                a.fx.key_base = base;
                a.fx.tick = tick;
                a.fx.live = game
                    .fx_state
                    .fx_live
                    .iter()
                    .filter(|(k, _)| **k >> 32 == base >> 32)
                    .map(|(&k, &l)| (k, l))
                    .collect();
            }
            a.player_yaw = game.sora.player.yaw;
            // A battle actor fights: the battle flag (DAT_142a11404), and
            // whether Sora cannot be damaged (`obj_is_star`).
            a.facts.battle = true;
            a.facts.place = place;
            a.facts.event_running = super::mickey::event_current(&game);
            a.facts.balloons = [(0, 0); 4];
            a.facts.area_cost_rest = game.world_signals.area_cost_rest;
            for (slot, &b) in a
                .facts
                .balloons
                .iter_mut()
                .zip(&game.world_signals.balloon_states)
            {
                *slot = b;
            }
            // `player_get_movement` (1:113): the stick's request, as the
            // summons read it; B_EX170_LAST's hook 1670 walks Riku by it.
            a.facts.stick = game.summon_stick;
            if visual::env::var("KH2RW_TOUR_DECK_PICK").is_some()
                && let Some(toward) = a.tour_partner_toward()
            {
                a.facts.stick = toward;
            }
            a.facts.player_air = game.sora.player.in_air();
            // ([U] What another player rides his game does not say.)
            a.facts.player_riding = match &game.world {
                RoomWorld::Map(map) if swapped.is_none() => map.riding(),
                _ => None,
            }
            .map(|(owner, mesh)| enemy::env::Riding { owner, mesh });
            a.facts.player_centre = super::SORA_OBJ[2];
            a.facts.player_zone = game.world_signals.sora_zone;
            a.facts.player_holds = Some(game.sora.player.holds_attached(&game.clips));
            a.facts.player_ranges = Some((
                game.sora.player.script_ranges(&game.clips),
                game.sora.player.reaction_state(&game.clips),
            ));
            let motion = game.sora.player.motion_id(&game.clips);
            a.facts.player_motion = Some((
                super::boss::capture_slot(motion).map_or(u32::from(motion), |s| s as u32),
                game.sora.player.motion_played_out(&game.clips),
            ));
            // (Another player is in the captured motion he was asked to play
            // from the tick it was asked, though his game has yet to show it.)
            if let Some(seat) = swapped.map(|i| rivals[i].slot)
                && let Some(due) = super::shared_commands::capture_due(
                    tick,
                    seat,
                    super::boss::capture_slot(motion),
                )
            {
                a.facts.player_motion = Some((due as u32, false));
            }
            // Frame triggers 9..=0xc his motion passed this tick, bits 0..3
            // (Xigbar's Warp Snipe capture sends the shot back on 9;
            // F_TR030's Freeze capture unlocks the Pit Cell on 10).
            let clip = game.sora.player.clip(&game.clips);
            a.facts.player_pulses = Some(
                clip.marks
                    .iter()
                    .filter(|&&(f, _)| game.sora.player.passed(f))
                    .fold(0u8, |bits, &(_, bit)| bits | 1 << bit),
            );
            // The final Xemnas's lasers test these (FUN_1403b5650(obj, 1, -1)):
            // Sora's first OBJ shape about his origin, and the first party
            // member's where he stands, in the engine's (x, -y, -z).
            let engine_shape =
                |s: &player::body_push::Shape, at: [f32; 3]| enemy::traps::flare::Shape {
                    kind: u32::from(s.kind),
                    radius: s.radius,
                    height: s.height,
                    center: [
                        s.centre[0] - at[0],
                        -(s.centre[1] - at[1]),
                        -(s.centre[2] - at[2]),
                        1.,
                    ],
                };
            a.facts.player_obj = super::actor_push::shapes(
                &game.target_state.sora_obj_shapes
                    [..game.target_state.sora_obj_shapes.len().min(1)],
                [0.; 3],
                game.sora.player.yaw,
            )
            .first()
            .map(|s| engine_shape(s, [0.; 3]));
            a.facts.partner = game.party.first().filter(|m| !m.stored).map(|m| {
                (
                    m.follower.position,
                    m.follower.yaw,
                    u16::from(m.kind.character),
                )
            });
            // FUN_1403c3270(n): the list's later entries, in its order.
            a.facts.party_rest = [1, 2].map(|n| {
                game.party.get(n).filter(|m| !m.stored).map(|m| {
                    (
                        m.follower.position,
                        m.follower.yaw,
                        u16::from(m.kind.character),
                    )
                })
            });
            a.facts.partner_obj = game
                .party
                .first()
                .filter(|m| !m.stored && !m.kind.obj_shapes.is_empty())
                .and_then(|m| {
                    super::actor_push::shapes(
                        &m.kind.obj_shapes[..1],
                        m.follower.position,
                        m.follower.yaw,
                    )
                    .first()
                    .map(|s| engine_shape(s, [0.; 3]))
                });
            a.set_zone_tag(
                game.world_signals
                    .actor_zones
                    .iter()
                    .find(|(id, _)| *id == actor.id)
                    .map_or(::area::NO_ZONE, |&(_, tag)| tag),
            );
            a.facts.player_hp = game
                .enemy
                .as_ref()
                .map(|_| (game.sora.vitals.hp, game.sora.vitals.target.max_hp));
            a.facts.player_mp = Some((game.sora.player.mp.cur, game.sora.player.mp.max));
            a.facts.player_level = game.sora.vitals.level;
            a.facts.player_part = game.drive.as_ref().map(|d| d.shown_character());
            a.facts.can_capture_form = super::capture_form::can_capture(&game);
            a.facts.player_form = super::capture_form::player_form(&game);
            a.facts.lock_range = gallery.lock_range;
            a.facts.player_star = game.unattended.cheats.invincible
                || game.sora.player.range_invulnerable(&game.clips)
                || game
                    .enemy
                    .as_ref()
                    .is_some_and(|_| game.sora.vitals.invulnerable > 0.);
        }
        let prior = (battle.brain.motion(), battle.brain.serial());
        let prior_act = battle.brain.act_index();
        // The engine's one object list: the others' objects, while it runs.
        if let Brain::Script(me) = &mut battle.brain {
            for other in before.iter_mut().chain(after.iter_mut()) {
                if let Some(other) = fighter_brain(other) {
                    other.lend_objects(me);
                }
            }
        }
        if let Brain::Script(me) = &mut battle.brain {
            me.set_combo_counter(groups);
        }
        // [Rewrite debug] Enemies ignore Sora (and an enemy the debug menu
        // spawned with Doesn't attack back): their AI is given a place far
        // above itself for him, out of every reach and search.
        // (A code mod turns it on a party member, `enemy_target`: the
        // member's place is given where Sora's would be while the member
        // stands in the field.)
        let aimed_at = game
            .mod_ui
            .room
            .target(actor.id as u32)
            .and_then(|n| game.party.get(n))
            .filter(|m| !m.away && !m.stored && m.hp > 0 && m.follower.down.is_none())
            .map_or(game.sora.player.position, |m| m.follower.position);
        let sora_for_ai = battle.rules.sora_for_ai(
            aimed_at,
            battle.brain.position(),
            player::debug_config::on(&player::debug_config::ENEMIES_IGNORE),
        );
        // Trigger 11 for the commands the other players took of it.
        for (_, p) in presses.iter().filter(|(id, _)| *id == actor.id) {
            battle.brain.command(p.command, p.group, p.attack);
        }
        let ticked = battle.tick(&game.world, sora_for_ai, &actor.kind, &mut rng);
        if let Brain::Script(me) = &mut battle.brain {
            groups = me.combo_counter();
            for other in before.iter_mut().chain(after.iter_mut()) {
                if let Some(other) = fighter_brain(other) {
                    other.take_back_objects(me);
                }
            }
        }
        // The row OBJ_INIT bound (it bound none: the stand-in stays). Its
        // EXP, prize and strength are the host's.
        if let Some(read_with) = battle.sheet_row.take()
            && let Brain::Script(me) = &battle.brain
            && let Some(row) = me.sheet()
            && let Ok(row) = u16::try_from(row)
            && row != read_with
            && let Ok(assets) = super::enemy_prepare::combat(
                &gallery.source,
                &gallery.catalog.entries[actor.entry],
                &actor.kind,
                EnemyBinding {
                    enmp_id: row,
                    prize_id: None,
                },
                level,
                difficulty,
            )
        {
            battle.assets = assets;
        }
        // It went on here from another player's game: from where it stood,
        // with the HP it had (its script's first tick has bound its sheet).
        if let Some(r) = actor.resume.take() {
            battle.brain.mod_place(r.from.at);
            if let Brain::Script(a) = &mut battle.brain {
                a.set_yaw(r.from.yaw);
            }
            let max = match &battle.brain {
                Brain::Script(a) => a.pool(0).map_or(0, |p| p.1),
                _ => battle.assets.stats.max_hp,
            };
            if max > 0 {
                battle.brain.mod_set_hp(r.from.share(max));
            }
            let mut worn = 0;
            if let Brain::Script(a) = &mut battle.brain {
                for (n, (_, max)) in a.part_pools().into_iter().enumerate() {
                    if let Some(hp) = r.from.part(n, max) {
                        a.set_part(n, hp);
                        worn += 1;
                    }
                }
            }
            let hp = battle.brain.hp();
            game.event(
                serde_json::json!({"event":"shared_enemy_resumed","tick":tick,
                "actor":actor.id,"serial":r.from.serial,"at":r.from.at,"hp":hp,"max_hp":max,
                "worn_parts":worn}),
            );
        }
        match ticked {
            Ok((choice, key)) => {
                // FUN_1403b9090 → FUN_14040ad70: Sora and the actor push
                // each other apart by weight. [I] Once a tick after the
                // actor moved; the pushed positions skip the wall sweep.
                // (Not while a created move's Last hit pull holds it on
                // Sora, `move_runner`.)
                if battle.brain.alive()
                    && !battle.brain.gone()
                    && battle.brain.pushes_sora()
                    && !game.sora.player.dead()
                    && !game.move_runner.held.contains(&actor.id)
                {
                    let sora = super::actor_push::sora(
                        &game.target_state.sora_obj_shapes,
                        game.sora_record.sora_weight,
                        &game.sora.player,
                        &game.clips,
                    );
                    if let Some((moved, back)) = part_from_sora(battle, sora) {
                        let p = &mut game.sora.player.position;
                        p[0] -= back[0];
                        p[2] -= back[2];
                        if game.logging() {
                            let record = serde_json::json!({"event":"body_push","tick":tick,
                                "actor":actor.id,"moved":moved,"back":back,"weight":battle.assets.weight,
                                "shapes":battle.assets.obj_shapes.len()});
                            game.event(record);
                        }
                    }
                }
                // [Rewrite design] A party's other Soras the same, whichever
                // it is after (that one's place holds this game's Sora now).
                // Each other player's own game moves him (`shared_enemies`);
                // here he only parts the actor from him.
                if party_host
                    && battle.brain.alive()
                    && !battle.brain.gone()
                    && battle.brain.pushes_sora()
                    && !game.move_runner.held.contains(&actor.id)
                {
                    for r in rivals
                        .iter_mut()
                        .filter(|r| r.control == super::rival::Control::Remote)
                        .filter(|r| !r.fighter.player.dead())
                    {
                        let sora = super::actor_push::sora(
                            &game.target_state.sora_obj_shapes,
                            game.sora_record.sora_weight,
                            &r.fighter.player,
                            &r.own.clips,
                        );
                        if let Some((moved, back)) = part_from_sora(battle, sora) {
                            let p = &mut r.fighter.player.position;
                            p[0] -= back[0];
                            p[2] -= back[2];
                            let record = serde_json::json!({"event":"body_push_other",
                                "tick":tick,"actor":actor.id,"slot":r.slot,"moved":moved,
                                "back":back});
                            game.event(record);
                        }
                    }
                }
                // FUN_1403b9090 walks every other active object with push
                // shapes (FUN_1403bf4f0, FUN_1403ba970; FUN_140549690 lets
                // every pair through outside its special mode): the moving
                // actor and each other battle actor part by weight too.
                if battle.brain.alive()
                    && !battle.brain.gone()
                    && !battle.assets.obj_shapes.is_empty()
                {
                    for other in before.iter_mut().chain(after.iter_mut()) {
                        let id = other.id;
                        let Some(o) = other.battle.as_mut() else {
                            continue;
                        };
                        if !o.started
                            || o.error.is_some()
                            || !o.brain.alive()
                            || o.brain.gone()
                            || o.assets.obj_shapes.is_empty()
                        {
                            continue;
                        }
                        // Too far apart for any two shapes to touch.
                        let reach = super::actor_push::reach(&battle.assets.obj_shapes)
                            + super::actor_push::reach(&o.assets.obj_shapes)
                            + 1.;
                        let (a, b) = (battle.brain.position(), o.brain.position());
                        if (a[0] - b[0]).hypot(a[2] - b[2]) > reach {
                            continue;
                        }
                        let mut mine = player::body_push::Body {
                            shapes: super::actor_push::shapes(
                                &battle.assets.obj_shapes,
                                battle.brain.position(),
                                battle.brain.yaw(),
                            ),
                            weight: battle.assets.weight,
                            fixed: battle.brain.push_fixed(),
                        };
                        let mut theirs = player::body_push::Body {
                            shapes: super::actor_push::shapes(
                                &o.assets.obj_shapes,
                                o.brain.position(),
                                o.brain.yaw(),
                            ),
                            weight: o.assets.weight,
                            fixed: o.brain.push_fixed(),
                        };
                        let (moved, back) =
                            player::body_push::resolve(&mut mine, &mut theirs, [0.; 3]);
                        if moved == [0.; 3] && back == [0.; 3] {
                            continue;
                        }
                        o.brain.nudge([moved[0], 0., moved[2]]);
                        other.position = Vec3::from_array(o.brain.position());
                        battle.brain.nudge([-back[0], 0., -back[2]]);
                        if game.logging() {
                            game.event(serde_json::json!({"event":"body_push","tick":tick,
                                "actor":actor.id,"other":id,"moved":moved,"back":back}));
                        }
                    }
                    // And each party member on the field.
                    for m in 0..game.party.len() {
                        let Some(mut theirs) = super::party_room::push_body(&game.party[m]) else {
                            continue;
                        };
                        let mut mine = player::body_push::Body {
                            shapes: super::actor_push::shapes(
                                &battle.assets.obj_shapes,
                                battle.brain.position(),
                                battle.brain.yaw(),
                            ),
                            weight: battle.assets.weight,
                            fixed: battle.brain.push_fixed(),
                        };
                        let (moved, back) =
                            player::body_push::resolve(&mut mine, &mut theirs, [0.; 3]);
                        if moved == [0.; 3] && back == [0.; 3] {
                            continue;
                        }
                        let p = &mut game.party[m].follower.position;
                        p[0] += moved[0];
                        p[2] += moved[2];
                        battle.brain.nudge([-back[0], 0., -back[2]]);
                        let name = game.party[m].kind.name;
                        game.event(serde_json::json!({"event":"body_push","tick":tick,
                            "actor":actor.id,"member":name,"moved":moved,"back":back}));
                    }
                }
                actor.position = Vec3::from_array(battle.brain.position());
                actor.yaw = battle.brain.yaw();
                match actor.battle_pose(
                    choice,
                    key,
                    forward_kinematics_only,
                    game.unattended.autoplay.is_some(),
                ) {
                    Err(e) => actor.error = Some(e),
                    Ok(Some(jump)) if game.unattended.autoplay.is_some() => {
                        let blend = actor.battle.as_ref().and_then(|b| b.brain.blend_weight());
                        game.event(serde_json::json!({"event":"enemy_pose_switch","tick":tick,
                            "actor":actor.id,"motion":actor.battle.as_ref().map(|b| b.brain.motion()),
                            "jump":jump,"blend_weight":blend}));
                    }
                    Ok(_) => {}
                }
                super::enemy_motion_fx::scan(&mut game, actor);
                // The script reads its own bones next tick (the final
                // ride's dragon aims its blown gauge enemies at points on
                // its bones, B_EX330 L1005 / L1227 / L1561).
                if let Some(battle) = actor.battle.as_mut()
                    && let Brain::Script(s) = &mut battle.brain
                {
                    let groups = battle.assets.default_groups;
                    let body = battle.pose.body.iter();
                    let body = body
                        .map(|b| (b.group, b.centre))
                        .find(|b| s.group_on(b.0.into(), groups));
                    s.set_own_pose(super::enemy_script::OwnPose {
                        bones: battle.bones.clone(),
                        position: actor.position,
                        yaw: actor.yaw,
                        centres: battle.assets.centres,
                        body: body.map(|b| b.1),
                    });
                }
                // FUN_14040a2b0 at the object's creation, then FUN_14040a380
                // every update: its own collision meshes follow its bones.
                let mut joined = None;
                if let Some(battle) = actor.battle.as_ref()
                    && let Some(meshes) = battle.assets.meshes.as_ref()
                    && let RoomWorld::Map(map) = &game.world
                {
                    let (position, yaw) = (actor.position, actor.yaw);
                    let place =
                        |bone| super::enemy_combat::mesh_matrix(bone, &battle.bones, position, yaw);
                    let fresh = map.collider_id(actor.id).is_none();
                    if fresh {
                        map.add_colliders(actor.id, meshes.solid, meshes.meshes.clone());
                    }
                    if fresh || tick.is_multiple_of(600) {
                        // Where each mesh's frame stands, scene side.
                        let at: Vec<[f32; 4]> = meshes
                            .meshes
                            .iter()
                            .filter_map(|(bone, world)| {
                                let m = place(*bone)?;
                                // The mesh's highest corner, scene side.
                                let top = world
                                    .polygons()
                                    .iter()
                                    .flat_map(|p| p.corners.clone())
                                    .map(|v| -(v[0] * m[1] + v[1] * m[5] + v[2] * m[9] + m[13]))
                                    .fold(f32::MIN, f32::max);
                                Some([m[12], -m[13], -m[14], top])
                            })
                            .collect();
                        joined = Some((
                            meshes.meshes.len(),
                            meshes.solid,
                            at,
                            Vec::new(),
                            Vec::new(),
                        ));
                    }
                    map.place_colliders(actor.id, place);
                    let lets_off = match &battle.brain {
                        Brain::Script(a) => a.lets_riders_off(),
                        _ => false,
                    };
                    map.set_lets_riders_off(actor.id, lets_off);
                    if let Some(j) = joined.as_mut() {
                        j.3 = map.collider_floors(actor.id);
                        j.4 = map.collider_attack_polygons(actor.id);
                    }
                }
                if let Some((meshes, solid, at, floors, attack)) = joined {
                    let record = serde_json::json!({"event":"object_colliders","tick":tick,
                        "actor":actor.id,"meshes":meshes,"solid":solid,"frames":at,"floors":floors,
                        "attack_polygons":attack,
                        "position":actor.position.to_array()});
                    game.event(record);
                }
                if let Some(battle) = actor.battle.as_mut() {
                    let reports = battle.brain.take_script_reports();
                    for &(name, words) in &reports.player_body {
                        super::capture_form::request(&mut game, area.as_deref(), name, words);
                    }
                    for &occ in &reports.occ {
                        let (bone, on) = match occ {
                            super::enemy_script::Occ::Switch(bone, on) => (bone, Some(on)),
                            super::enemy_script::Occ::Clear => (None, None),
                        };
                        let record = serde_json::json!({"event":"object_colliders_switch",
                            "tick":tick,"actor":actor.id,"bone":bone,"on":on});
                        game.event(record);
                    }
                    if let RoomWorld::Map(map) = &game.world {
                        for &occ in &reports.occ {
                            match occ {
                                super::enemy_script::Occ::Switch(bone, on) => {
                                    map.switch_colliders(actor.id, bone, on)
                                }
                                super::enemy_script::Occ::Clear => map.clear_colliders(actor.id),
                            }
                        }
                        // Its own meshes stay out of its body's solve (CB+0x80).
                        if let Brain::Script(a) = &mut battle.brain {
                            a.collider = map.collider_id(actor.id);
                        }
                    }
                    // obj+0x9d8 changed: the object mesh it stands on now.
                    if let Brain::Script(a) = &mut battle.brain
                        && a.riding() != a.ride_seen
                    {
                        a.ride_seen = a.riding();
                        let on = a.ride_seen.map(|r| (r.owner, r.mesh));
                        game.event(serde_json::json!({"event":"enemy_rides","tick":tick,
                            "actor":actor.id,"on":on,"position":actor.position.to_array()}));
                    }
                    // `obj_play_se` (1:318, FUN_1403dadf0) plays at the
                    // object's origin, given in the engine's frame (y down).
                    for &(id, [x, y, z]) in &reports.sounds {
                        if let Ok(id) = u32::try_from(id) {
                            game.sound_requests
                                .sound_at
                                .push((id, "enemy_script_se", [x, -y, -z]));
                            let at = [x, -y, -z];
                            shared_cues::note(tick, actor.id, Say::Sound { id, at });
                        }
                    }
                    // `obj_play_se_loop` (6:70) plays as `obj_play_se` does,
                    // under a key of its own: `obj_fadeout_se` (6:71,
                    // FUN_1401de500) fades that one request over its units
                    // ([I] 1/240 s, as `motion_sound::SLOT_FADE`), 0 stopping
                    // it at once (FUN_1401df740 with 0).
                    if let Brain::Script(a) = &mut battle.brain {
                        for &(id, [x, y, z], handle) in &reports.sound_loops {
                            let Ok(id) = u32::try_from(id) else {
                                continue;
                            };
                            let key =
                                super::motion_sound::next_key(&mut game.sound_requests.sound_keys);
                            a.sound_loop_keys.insert(handle, key);
                            game.sound_requests
                                .sound_owned
                                .push(super::motion_sound::Request {
                                    key,
                                    id,
                                    cause: "enemy_script_se_loop",
                                    owner: Some(super::motion_sound::Owner::Actor(actor.id)),
                                    link: super::motion_sound::Link::Placed,
                                    at: [x, -y, -z],
                                });
                            let at = [x, -y, -z];
                            shared_cues::note(tick, actor.id, Say::Loop { handle, id, at });
                        }
                        for &(handle, units) in &reports.sound_fades {
                            let Some(key) = a.sound_loop_keys.remove(&handle) else {
                                continue;
                            };
                            shared_cues::note(tick, actor.id, Say::LoopEnd { handle, units });
                            if units <= 0 {
                                game.sound_state.sound_key_stops.push(key);
                            } else {
                                game.sound_state.move_sound_ends.push((
                                    key,
                                    tick,
                                    units as f32 / 240.,
                                ));
                            }
                        }
                    }
                    if reports.ambient_heard.is_some() {
                        game.sound_state.ambient_heard = reports.ambient_heard;
                    }
                    for &row in &reports.treasures {
                        super::story_events::request_treasure(row);
                    }
                    // `obj_voice` (FUN_1403dad90 -> FUN_1403ce580): line `id`
                    // of the object's voice bank at priority `arg`, played by
                    // its YS::VOICE_EE on its update (play_sounds). [I] The
                    // level 0x1800 is not applied.
                    let bank = game
                        .sound_requests
                        .enemy_voice_banks
                        .get(&battle.assets.object_id)
                        .copied();
                    // FUN_1403eefc0: the battle archive's vibration table
                    // finds the wave and FUN_14019ae60 starts it, whichever
                    // object's motion reached the frame event.
                    for id in reports.vibrations {
                        let wave = game
                            .vibrations
                            .vibration
                            .as_ref()
                            .and_then(|l| l.find(id))
                            .cloned();
                        let found = wave.is_some();
                        if let Some(wave) = wave {
                            game.vibrations.rumble.start(&wave);
                        }
                        game.event(serde_json::json!({"event":"vibration_start","tick":tick,
                            "actor":actor.id,"id":id,"found":found}));
                    }
                    for (id, arg) in reports.voices {
                        let taken = match (bank, u32::try_from(id)) {
                            (Some(bank), Ok(line)) => game
                                .sound_requests
                                .enemy_voice_slots
                                .entry(actor.id)
                                .or_default()
                                .request(u32::from(bank) * 1000 + line, arg),
                            _ => false,
                        };
                        if let Ok(line) = u32::try_from(id) {
                            let say = Say::Voice {
                                object: battle.assets.object_id,
                                line,
                                priority: arg,
                            };
                            shared_cues::note(tick, actor.id, say);
                        }
                        game.event(serde_json::json!({"event":"enemy_script_voice","tick":tick,"actor":actor.id,"id":id,"arg":arg,"bank":bank,"taken":taken}));
                    }
                    match reports.crowd {
                        Some(crowd) => {
                            game.screen_state.laser_show =
                                Some((actor.id, battle.assets.object_id, crowd))
                        }
                        None if game
                            .screen_state
                            .laser_show
                            .as_ref()
                            .is_some_and(|s| s.0 == actor.id) =>
                        {
                            game.screen_state.laser_show = None
                        }
                        None => {}
                    }
                    for (what, target) in reports.laser {
                        game.event(serde_json::json!({"event":"enemy_laser","tick":tick,"actor":actor.id,"contact":what,"target":target}));
                    }
                    for name in reports.services {
                        game.event(serde_json::json!({"event":"enemy_script_service","tick":tick,"actor":actor.id,"service":name}));
                    }
                    for name in reports.unsupported {
                        game.event(serde_json::json!({"event":"enemy_script_unsupported","tick":tick,"actor":actor.id,"service":name}));
                    }
                    if let (Brain::Script(a), Some(sfx)) =
                        (&mut battle.brain, battle.script_fx.as_mut())
                    {
                        let owners = std::mem::take(&mut a.fx.owners);
                        for (object, fx) in std::mem::take(&mut a.fx.calls) {
                            let Some(entry) = a.object_entry(object) else {
                                continue;
                            };
                            if shared_cues::heard() {
                                let owned = matches!(fx, player::magic::Fx::Start { key, .. }
                                    if owners.iter().any(|o| o.0 == key));
                                let fx = fx.clone();
                                shared_cues::note(tick, actor.id, Say::Effect { entry, owned, fx });
                            }
                            let pax = sfx.pax(entry);
                            game.fx_state
                                .fx_calls
                                .push(super::spell_fx::Call { pax, fx });
                        }
                        game.fx_state.fx_owners.extend(owners);
                    }
                    let object = battle.assets.object_id;
                    for e in battle.brain.take_script_effects() {
                        game.fx_state.effect_queue.push(match e.at {
                            Some(at) => super::EffectRequest::ActorElementAt {
                                object,
                                id: e.id,
                                at: Vec3::from_array(at),
                            },
                            None => super::EffectRequest::ActorElement {
                                object,
                                actor: actor.id,
                                id: e.id,
                            },
                        });
                    }
                }
            }
            Err(e) => {
                battle.error = Some(e.clone());
                actor.error = Some(e.clone());
                game.event(serde_json::json!({"event":"enemy_battle_fault","tick":tick,"actor":actor.id,"reason":e}));
            }
        }
        if let Some(battle) = &actor.battle
            && prior != (battle.brain.motion(), battle.brain.serial())
        {
            game.event(serde_json::json!({"event":"enemy_battle_action","tick":tick,"actor":actor.id,"motion":battle.brain.motion(),"serial":battle.brain.serial(),"action":battle.brain.description(),"hp":battle.brain.hp(),"position":battle.brain.position(),"attack_level":battle.brain.attack_level()}));
        }
        // [Test] An act that began with the motion kept (a pattern's step
        // whose act plays none of its own): the run log names it too.
        else if let Some(battle) = &actor.battle
            && prior_act != battle.brain.act_index()
        {
            game.event(serde_json::json!({"event":"enemy_battle_act","tick":tick,"actor":actor.id,"action":battle.brain.description()}));
        }
        if let Some(i) = swapped {
            super::rival::swap(&mut game, &mut rivals[i]);
        }
    }
    game.rivals = rivals;
    let mut all = gallery.actors.iter();
    enemy::world::set_player_shielded(
        super::shared_enemies::shielded()
            || all.any(|a| shields(None, a.chase_slot, a.battle.as_ref())),
    );
    let rt = game.enemy.as_mut().expect("combat session retained");
    rt.rng = rng;
    rt.next_group = groups;
    super::ride_tour::drop(&mut game, &mut gallery.actors, tick);
    pass_shouts(&mut game, &mut gallery.actors, tick);
    super::enemy_battle_hits::tick(
        &mut game,
        &mut gallery.actors,
        tick,
        minigames.vehicle_volumes(),
    );
    super::struggle_orbs::step(&mut game, &gallery.actors, tick);
    super::enemy_battle_hits::retire(&mut game, &mut gallery.actors, tick);
    super::boss::requests(&mut game, &mut gallery.actors);
}

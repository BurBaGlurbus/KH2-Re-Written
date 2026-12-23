//! Party mode's one set of enemies (host API 1.7 `players`): the host's game
//! runs the room's enemies and hands them to its mod as bytes
//! (`enemies_state`); a guest's game, handed them back (`enemies_show`),
//! places none of its own and draws the host's where his messages put them, by
//! a clock of its own a little behind him (`shared_clock.rs`), in their motion
//! at its frame, with no AI here (Kingdom Hearts: Connected's
//! `split_arena::replica`, KHC-066). A message goes in parts no longer than a
//! network packet, each of use without the others. Their fights are the
//! host's, but each player's own game says what hits him and what he hits
//! (`shared_fight.rs`): with each enemy go the shapes his blows meet and those
//! that push him, and with them all their attacks. What they leave when they
//! fall is each player's own (`shared_rewards.rs`). Each carries the shapes a
//! Sora may lock onto
//! and its HP too, so a guest locks onto the drawn copy as the host does onto
//! his (`enemy_target`). [rewrite design: the original has one player]

use super::enemy_battle::HitGate;
use super::enemy_combat::WorldShape;
use super::enemy_gallery::{EnemyGallery, GalleryActor};
use super::room_area::AreaRes;
use super::room_effects::{EffectRequest, HitContainer};
use super::room_state::Game;
use super::shared_clock::{self, CARRY, Clock, Ease, RESTARTED};
use super::shared_commands::{self, Asked, Offer, Reactions};
use super::shared_cues::{self, Cue, Cues};
use super::shared_mission::{self, MissionNow};
use super::shared_rewards::{self, Reward};
use super::shared_said::{self, Queue, SAID_FOR, Said, Taken};
use super::shared_taking::Taking;
use super::{duel_hits, shared_fight, shared_left};
use bevy::prelude::*;
use code_mods::players::{self, EnemiesAsk};
use enemy::sysobj::class_flag;
use player::body_push;
use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

/// Bumped when the bytes change shape.
pub(super) const FORMAT: u8 = 11;
/// Enemies a message holds at most (the gallery's actors can be more: the
/// others go in the next one).
pub const MAX: usize = 24;
/// The most bytes of one part, so that it goes in a packet of its own with
/// what the mod puts before it: a longer one is cut up on its way, and all of
/// it is lost with any piece. (One thing longer than that is a part itself.)
const PART: usize = 1152;
/// What the parts take of a message's bytes at most.
const PARTS: usize = 384;
/// The bytes of the enemies' sounds and effects at most.
const CUE_BYTES: usize = 768;
/// An enemy this far from every other player's Sora is told of every other
/// tick, unless something about it changed.
const FAR: f32 = 1500.;
const FAR_EVERY: u64 = 2;
/// Bytes of one enemy, before its lock and body shapes.
const ONE: usize = HEAD + 3 + 5 + 1;
/// The part of it before the lock shapes; its fight bits follow them, the
/// count and weight of its push shapes its body shapes, and which of
/// [`Extras`] it has the push shapes.
const HEAD: usize = 60;
/// Lock shapes one enemy carries at most, and the bytes of one.
pub const MAX_LOCKS: usize = 4;
const ONE_LOCK: usize = 11;
/// Body shapes one enemy carries at most, and the bytes of one.
const MAX_BODY: usize = 32;
const ONE_BODY: usize = 12;
/// Push shapes one enemy carries at most (as long as a body shape).
const MAX_PUSH: usize = 8;
/// Bytes of a message its enemies' attacks on the guests take at most, and
/// what is kept for them in the fullest room.
const ATTACK_BYTES: usize = 2048;
const ATTACK_LEAST: usize = 1024;
/// Hits on the enemies a message holds at most.
pub const MAX_STRUCK: usize = 12;
/// The fallen a message names at most (a part of them each tick), the
/// signals it carries at most, and the bytes what the scripts ask of the
/// players takes at most.
const MAX_FALLEN: usize = 16;
const MAX_SIGNALS: usize = 16;
pub const ASK_BYTES: usize = 512;
/// Vacuums a message names at most.
const MAX_PULLS: usize = 4;
/// Blows a message says no to at most.
const MAX_REFUSED: usize = 24;
/// Objects an enemy's script made that a blow can strike, of one enemy, and
/// their spheres, at most.
const MAX_MADE: usize = 16;
const MAX_MADE_SHAPES: usize = 4;
/// Hits and signals waiting to go at most, and signals waiting here for the
/// room's mission.
const WAITING: usize = 256;
/// Ticks an attack's shapes may come late and still strike this Sora: what he
/// does not see any more does not hurt him.
const ATTACK_LATE: u32 = 12;
/// Ticks a hit on an enemy may come late and still be shown.
const SHOW_LATE: u8 = 30;
/// Spawn serials of the drawn enemies: a range of their own past the
/// area's (KHC's halves took 0xd000, the scripts' summons take 0xf000).
const SERIAL: u16 = 0xe000;
/// The serials below are the area's spawn records'.
const SUMMONED: u16 = 0xd000;
/// Field ticks with no message from the host before this game places its
/// own enemies again (the host left or the mod stopped).
const LET_GO: u32 = 300;
/// Showings kept of one enemy.
const KEPT: usize = 32;
/// Ticks this game's own blend into and out of a blow's motion takes.
const FLINCH_BLEND: u64 = 5;
/// Ticks a drawn enemy's summon is asked again after.
const ASK_AGAIN: u64 = 60;

static FOLLOWING: AtomicBool = AtomicBool::new(false);
/// The hits on the host's enemies lately, by its tick.
static STRUCK: Mutex<Queue<Struck>> = Mutex::new(VecDeque::new());

/// The other players' blows this game's enemies did not take, by its tick: the
/// striker's slot and the blow's serial (`Message::refused`).
static REFUSED: Mutex<Queue<(u8, u32)>> = Mutex::new(VecDeque::new());

/// A tint of the room's, a byte each colour (0x80: none), over this game's own.
static TINT: Mutex<[u8; 3]> = Mutex::new(NO_TINT);
const NO_TINT: [u8; 3] = [0x80; 3];

/// A script of the enemies another player's game runs holds this Sora and
/// keeps him from harm.
static SHIELDED: AtomicBool = AtomicBool::new(false);

pub fn shielded() -> bool {
    SHIELDED.load(Ordering::Relaxed)
}

/// The tint the enemies another player's game runs give the room.
pub fn room_tint() -> [u8; 3] {
    *lock(&TINT)
}

/// The room's signals this game's enemies raised lately, by its tick
/// (`Message::signals`).
static SIGNALS: Mutex<Queue<Signal>> = Mutex::new(VecDeque::new());

/// The serials of what was taken lately of each kind that is said again: the
/// hits, what the enemies left, the signals and the asks. (Every game numbers
/// its own from a place of its own, so they stay good whoever runs the room.)
static TAKEN: Mutex<[Taken; 4]> = Mutex::new([const { Taken::new() }; 4]);
const HITS: usize = 0;
const REWARDS: usize = 1;
const RAISED: usize = 2;
const ASKS: usize = 3;

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// First word of one by its serial: true once.
fn first(kind: usize, serial: u32) -> bool {
    lock(&TAKEN)[kind].first(serial)
}

/// A signal of the room's.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Signal {
    pub serial: u32,
    pub code: i32,
    pub arg: i32,
    /// The mission whose gauge, count or timer went off
    /// (`shared_mission::key`); 0: one of the enemies' own.
    pub mission: u32,
}

/// An enemy of this game's, a group of them that fell or its mission
/// (`mission`, else 0) raised a signal the room's scripts and its mission
/// hear: the other players' games hear it too.
pub fn note_signal(tick: u64, mission: u32, code: i32, arg: i32) {
    if following() {
        return;
    }
    let one = Signal {
        serial: shared_fight::next_serial(),
        code,
        arg,
        mission,
    };
    push(&mut lock(&SIGNALS), Said::new(tick, one));
}

fn push<T>(q: &mut Queue<T>, one: Said<T>) {
    q.push_back(one);
    while q.len() > WAITING {
        q.pop_front();
    }
}

/// Those of `heard` for this room's scripts, whose own mission is `mission`
/// (None: its area names one that is not loaded yet, and all of them wait):
/// the enemies' and its own mission's.
fn take_signals(heard: &mut Vec<Signal>, mission: Option<u32>) -> Vec<Signal> {
    let Some(mission) = mission else {
        let over = heard.len().saturating_sub(WAITING);
        heard.drain(..over);
        return Vec::new();
    };
    let mut all = std::mem::take(heard);
    all.retain(|s| s.mission == 0 || s.mission == mission);
    all
}

/// This game's room is another one, or its ticks began again, at `tick`: what
/// is still being said of the last one's enemies is not for this one. (What
/// they left the players is theirs all the same.)
fn leave_room(tick: u64) {
    shared_said::leave_room(&mut lock(&STRUCK), tick, |_| false);
    shared_said::leave_room(&mut lock(&REFUSED), tick, |_| false);
    shared_said::leave_room(&mut lock(&SIGNALS), tick, |_| false);
    shared_fight::leave_room(tick.saturating_sub(1) as u32);
    shared_rewards::leave_room(tick);
    shared_commands::leave_room(tick);
    shared_cues::leave_room(tick);
}

/// This game shows the host's enemies and places none of its own.
pub fn following() -> bool {
    FOLLOWING.load(Ordering::Relaxed)
}

/// One enemy as the guests draw it.
#[derive(Clone, Debug, PartialEq)]
pub struct Shown {
    /// The host's actor id (low bits).
    pub id: u32,
    /// Its catalog row and objentry id (the same install has the same rows;
    /// the id checks it).
    pub entry: u16,
    pub object: u32,
    /// Its spawn record's serial in the room (0: none), by which a game that
    /// takes the room over knows which have fallen.
    pub serial: u16,
    pub at: [f32; 3],
    pub yaw: f32,
    /// The motion shown (the actor's motion list row) and its source key.
    pub choice: u16,
    pub key: f32,
    /// The motion's serial (low bits), and its share while it blends in (0 to
    /// 254; [`NO_BLEND`]: all of it).
    pub motion: u16,
    pub blend: u8,
    /// Its alpha (0 to 255) and whether it is hidden.
    pub alpha: u8,
    pub hidden: bool,
    /// It is stopped, or in a motion that ends its effects
    /// (`bound_object::Held`).
    pub stopped: bool,
    pub cut: bool,
    /// Its body centre and heal point, for the effects on them.
    pub centres: [[i16; 3]; 2],
    /// Its HP and most HP (the lock's gauge).
    pub hp: i32,
    pub max_hp: i32,
    /// The shapes a Sora may lock onto now (none: it cannot be locked
    /// onto), the first `locks` of them.
    pub lock: [Lock; MAX_LOCKS],
    pub locks: u8,
    /// How it takes a blow now ([`fight`]'s bits), and the elements (and, the
    /// seventh, the general resist) that do nothing to it.
    pub fight: u8,
    pub immune: u8,
    /// The shapes a blow can strike now (none: no blow reaches it).
    pub body: Vec<Body>,
    /// Its weight and the shapes a Sora is pushed out of now (`actor_push`;
    /// none: he walks through it).
    pub weight: f32,
    pub push: Vec<Body>,
    /// Its own collision meshes, when it has them.
    pub solid: Option<Solid>,
    /// How it takes a blow (none: no blow reaches it now, or the message had
    /// no room for it).
    pub taking: Option<Taking>,
    /// The commands it offers the players.
    pub reactions: Option<Reactions>,
    /// What its parts have left, for a game that takes the room over
    /// (`shared_left::Standing::parts`).
    pub parts: [u16; shared_left::PARTS],
    /// The objects its script made that a blow can strike (Shadow Flare's
    /// carriers): no enemies of their own.
    pub made: Vec<Made>,
}

/// One of [`Shown::made`]: its places are from where the enemy stands.
#[derive(Clone, Debug, PartialEq)]
pub struct Made {
    pub id: u32,
    pub at: [i16; 3],
    pub yaw: f32,
    /// As [`Shown::fight`] (`HitGate`'s bits) and [`Shown::immune`].
    pub gate: u8,
    pub immune: u8,
    /// Its HIT spheres' centres and radii.
    pub shapes: Vec<([i16; 3], u16)>,
}

impl Made {
    fn put(&self, w: &mut duel_hits::Writer) {
        w.u32(self.id);
        self.at.iter().for_each(|&v| w.i16(v));
        w.f32(self.yaw);
        w.u8(self.gate);
        w.u8(self.immune);
        let shapes = &self.shapes[..self.shapes.len().min(MAX_MADE_SHAPES)];
        w.u8(shapes.len() as u8);
        for (c, r) in shapes {
            c.iter().for_each(|&v| w.i16(v));
            w.u16(*r);
        }
    }

    fn get(r: &mut duel_hits::Reader) -> Option<Made> {
        let i3 = |r: &mut duel_hits::Reader| Some([r.i16()?, r.i16()?, r.i16()?]);
        Some(Made {
            id: r.u32()?,
            at: i3(r)?,
            yaw: r.f32()?,
            gate: Some(r.u8()?).filter(|g| g & !fight::GATE == 0)?,
            immune: r.u8()?,
            shapes: {
                let n = usize::from(r.u8()?);
                if n > MAX_MADE_SHAPES {
                    return None;
                }
                (0..n)
                    .map(|_| Some((i3(r)?, r.u16()?)))
                    .collect::<Option<_>>()?
            },
        })
    }
}

/// What the enemies' scripts do to the room itself: its belt conveyor and how
/// fast the floor's pictures go by, the vacuums that pull every Sora, and
/// their lights' tint of it. Each game works out what that does to its own
/// Sora where he stands.
#[derive(Clone, Debug, PartialEq)]
pub struct RoomShows {
    pub belt: [f32; 3],
    pub uv_speed: f32,
    pub tint: [u8; 3],
    pub vacuums: Vec<Option<enemy::world::Vacuum>>,
    /// The map's groups the scripts have shown and hidden, a bit each
    /// (`WorldSignals::script_groups`).
    pub groups: [u64; 2],
    /// The players (a bit each, by slot) a script that holds them keeps from
    /// harm (`enemy::world::player_shielded`).
    pub shields: u8,
}

impl Default for RoomShows {
    fn default() -> Self {
        RoomShows {
            belt: [0.; 3],
            uv_speed: 1.,
            tint: NO_TINT,
            vacuums: Vec::new(),
            groups: [0; 2],
            shields: 0,
        }
    }
}

impl RoomShows {
    fn put(&self, w: &mut duel_hits::Writer) {
        let pulls = &self.vacuums[..self.vacuums.len().min(MAX_PULLS)];
        let (belt, speed) = (self.belt != [0.; 3], self.uv_speed != 1.);
        let tint = self.tint != NO_TINT;
        let groups = self.groups != [0; 2];
        w.u8(u8::from(belt)
            | u8::from(speed) << 1
            | u8::from(tint) << 2
            | (pulls.iter().flatten().count() as u8) << 3
            | u8::from(groups) << 6
            | u8::from(self.shields != 0) << 7);
        if belt {
            self.belt.iter().for_each(|&v| w.f32(v));
        }
        if speed {
            w.f32(self.uv_speed);
        }
        if tint {
            self.tint.iter().for_each(|&v| w.u8(v));
        }
        if groups {
            for g in self.groups {
                w.u32(g as u32);
                w.u32((g >> 32) as u32);
            }
        }
        if self.shields != 0 {
            w.u8(self.shields);
        }
        // (`vacuum_pull` reads no height.)
        for v in pulls.iter().flatten() {
            let [s, lo, hi] = v.at_18;
            let [x, _, z, _] = v.position;
            for n in [
                x,
                z,
                v.effective_range,
                s,
                lo,
                hi,
                v.at_24,
                v.at_28,
                v.at_2c,
            ] {
                w.f32(n);
            }
        }
    }

    fn get(r: &mut duel_hits::Reader) -> Option<RoomShows> {
        let bits = r.u8()?;
        let mut m = RoomShows::default();
        if bits & 1 != 0 {
            m.belt = shared_commands::step(r.v3()?);
        }
        if bits & 2 != 0 {
            m.uv_speed = r.f32()?;
        }
        if bits & 4 != 0 {
            m.tint = [r.u8()?, r.u8()?, r.u8()?];
        }
        if bits & 64 != 0 {
            for g in &mut m.groups {
                *g = u64::from(r.u32()?) | u64::from(r.u32()?) << 32;
            }
        }
        if bits & 128 != 0 {
            m.shields = r.u8()?;
        }
        let n = usize::from(bits >> 3 & 7);
        if n > MAX_PULLS {
            return None;
        }
        for _ in 0..n {
            let (x, z) = (r.f32()?, r.f32()?);
            m.vacuums.push(Some(enemy::world::Vacuum {
                position: [x, 0., z, 1.],
                flags: 0,
                effective_range: r.f32()?,
                at_18: r.v3()?,
                at_24: r.f32()?,
                at_28: r.f32()?,
                at_2c: r.f32()?,
            }));
        }
        Some(m)
    }

    /// What is on now, `quiet` ticks after the last word of it.
    fn now(heard: Option<&RoomShows>, quiet: u32) -> RoomShows {
        heard
            .filter(|_| quiet <= ROOM_QUIET)
            .cloned()
            .unwrap_or_default()
    }
}

/// What this game's enemies' scripts do to its room.
fn room_of(
    gallery: &EnemyGallery,
    map: Option<&crate::area::MapWorld>,
    groups: [u64; 2],
) -> RoomShows {
    let mut room = RoomShows {
        groups,
        ..Default::default()
    };
    if let Some(map) = map {
        (room.belt, room.uv_speed) = (map.belt, map.uv_speed);
    }
    let battles = (gallery.actors.iter()).filter_map(|a| Some((a.chase_slot, a.battle.as_ref()?)));
    for (after, b) in battles {
        let held = after.filter(|_| super::enemy_battle::shields(after, after, Some(b)));
        room.shields |= held.and_then(|n| 1u8.checked_shl(n.into())).unwrap_or(0);
        let super::enemy_battle::Brain::Script(s) = &b.brain else {
            continue;
        };
        // (Flag bit 0 spares the leader, whom every player's Sora is.)
        let pulls = s.vacuums().iter().flatten().filter(|v| v.flags & 1 == 0);
        room.vacuums.extend(pulls.cloned().map(Some));
        for (c, t) in room
            .tint
            .iter_mut()
            .zip(enemy::world::scene_tint(s.lights()))
        {
            *c = ((u32::from(*c) * u32::from(t)) >> 7).min(255) as u8;
        }
    }
    room.vacuums.truncate(MAX_PULLS);
    room
}

/// The room of a game that shows another's enemies is as their scripts have
/// it there: `requests` moves his Sora by the belt, and by the pull with the
/// rest of what a script moves him by (`shared_commands::take_move`).
///
/// `groups`: which of the map's groups their scripts have shown and hidden,
/// and which the room itself shows. None: no word of it now, they stay.
fn show_room(game: &mut Game, room: &RoomShows, groups: Option<([u64; 2], u64)>) {
    if let super::room_area::RoomWorld::Map(map) = &mut game.world {
        (map.belt, map.uv_speed) = (room.belt, room.uv_speed);
    }
    *lock(&TINT) = room.tint;
    if let Some((now, room)) = groups {
        let had = std::mem::replace(&mut game.world_signals.script_groups, now);
        let orders = group_orders(had, now, room);
        game.world_signals.map_groups.extend(orders);
    }
    if !room.vacuums.is_empty() && !game.move_runner.holding() {
        let at = game.sora.player.position;
        let weight = game.sora_record.sora_weight;
        let pull = enemy::world::vacuum_pull(&room.vacuums, at, 0, weight, 1.);
        shared_commands::add_move(shared_commands::step(pull));
    }
}

/// What takes the map's groups from what the scripts `had` shown and hidden to
/// what they have `now`: one they have to do with no more is again as the
/// `room` has it (the fight tried again).
fn group_orders(had: [u64; 2], now: [u64; 2], room: u64) -> impl Iterator<Item = (u8, bool)> {
    let on = |bits: u64, n: u8| bits >> n & 1 != 0;
    let of = move |[shown, hidden]: [u64; 2], n| {
        on(shown, n)
            .then_some(true)
            .or(on(hidden, n).then_some(false))
    };
    (0..64)
        .filter(move |&n| of(had, n) != of(now, n))
        .map(move |n| (n, of(now, n).unwrap_or(on(room, n))))
}

/// [`Shown::blend`] of a motion that is all in, and of one that is while its
/// blend runs.
const NO_BLEND: u8 = u8::MAX;
const ALL_IN: u8 = 254;

/// An enemy's own collision meshes as its game has them now: which are on (a
/// bit each), whether they let what rides them off, and whether they are
/// walls and floors (`enemy_combat::ObjectMeshes::solid`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Solid {
    pub on: u32,
    pub lets_off: bool,
    pub solid: bool,
}

/// What an enemy has beside its shapes, a bit each.
mod extra {
    pub const SOLID: u8 = 1;
    pub const TAKING: u8 = 2;
    pub const REACTIONS: u8 = 4;
    pub const PARTS: u8 = 8;
    pub const MADE: u8 = 16;
    pub const ALL: u8 = 31;
}

impl Shown {
    /// The bytes after its push shapes, of the ones in `which`.
    fn extras(&self, which: u8) -> Vec<u8> {
        let mut w = duel_hits::Writer::default();
        let on = |bit: u8, there: bool| if there { which & bit } else { 0 };
        let has = on(extra::SOLID, self.solid.is_some())
            | on(extra::TAKING, self.taking.is_some())
            | on(extra::REACTIONS, self.reactions.is_some())
            | on(
                extra::PARTS,
                self.parts != [shared_left::WHOLE; shared_left::PARTS],
            )
            | on(extra::MADE, !self.made.is_empty());
        w.u8(has);
        if let Some(s) = self.solid.filter(|_| has & extra::SOLID != 0) {
            w.u8(u8::from(s.lets_off) | u8::from(s.solid) << 1);
            w.u32(s.on);
        }
        if let Some(t) = self.taking.filter(|_| has & extra::TAKING != 0) {
            t.put(&mut w);
        }
        if let Some(r) = self
            .reactions
            .as_ref()
            .filter(|_| has & extra::REACTIONS != 0)
        {
            r.put(&mut w);
        }
        if has & extra::PARTS != 0 {
            let worn = |n: &usize| self.parts[*n] != shared_left::WHOLE;
            let worn: Vec<usize> = (0..shared_left::PARTS).filter(worn).collect();
            w.u32(worn.iter().fold(0, |bits, n| bits | 1 << n));
            worn.iter().for_each(|&n| w.u16(self.parts[n]));
        }
        if has & extra::MADE != 0 {
            let made = &self.made[..self.made.len().min(MAX_MADE)];
            w.u8(made.len() as u8);
            made.iter().for_each(|m| m.put(&mut w));
        }
        w.into_bytes()
    }

    fn get_extras(&mut self, r: &mut duel_hits::Reader) -> Option<()> {
        let has = r.u8()?;
        if has & !extra::ALL != 0 {
            return None;
        }
        if has & extra::SOLID != 0 {
            let bits = r.u8()?;
            self.solid = (bits < 4).then_some(Solid {
                on: r.u32()?,
                lets_off: bits & 1 != 0,
                solid: bits & 2 != 0,
            });
            self.solid?;
        }
        if has & extra::TAKING != 0 {
            self.taking = Some(Taking::get(r)?);
        }
        if has & extra::REACTIONS != 0 {
            self.reactions = Some(Reactions::get(r)?);
        }
        if has & extra::PARTS != 0 {
            let worn = r.u32()?;
            if worn >> shared_left::PARTS != 0 {
                return None;
            }
            for (n, p) in self.parts.iter_mut().enumerate() {
                if worn >> n & 1 != 0 {
                    *p = r.u16()?;
                }
            }
        }
        if has & extra::MADE != 0 {
            let n = usize::from(r.u8()?);
            if n > MAX_MADE {
                return None;
            }
            self.made = (0..n).map(|_| Made::get(r)).collect::<Option<_>>()?;
        }
        Some(())
    }
}

/// [`Shown::fight`]'s bits: `HitGate`'s three, its class's ENEMY and ZAKO
/// (the Drive a hit on it gives), and how it holds the battle state.
mod fight {
    pub const IGNORES: u8 = 1;
    pub const INVULNERABLE: u8 = 2;
    pub const NO_EFFECT: u8 = 4;
    pub const GATE: u8 = 7;
    pub const ENEMY: u8 = 8;
    pub const ZAKO: u8 = 16;
    /// It holds the battle state from anywhere, or while a Sora is near.
    pub const BATTLE: u8 = 32;
    pub const BATTLE_NEAR: u8 = 64;
    /// It is on Sora's side (`enemy_battle_hits::sora_spares`).
    pub const ALLY: u8 = 128;
}

/// One HIT shape of an enemy that is on, its centre from where it stands.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Body {
    /// The shape's kind (`player::body_push`), its HP pool, and whether it is
    /// a high one.
    pub kind: u8,
    pub high: bool,
    pub parts: u8,
    pub offset: [i16; 3],
    pub radius: u16,
    pub height: u16,
}

impl Body {
    fn put(&self, w: &mut Vec<u8>) {
        w.extend([self.kind | u8::from(self.high) << 7, self.parts]);
        for v in self.offset {
            w.extend(v.to_le_bytes());
        }
        w.extend(self.radius.to_le_bytes());
        w.extend(self.height.to_le_bytes());
    }

    fn get(c: &[u8; ONE_BODY]) -> Body {
        let i16_at = |i: usize| i16::from_le_bytes([c[i], c[i + 1]]);
        let u16_at = |i: usize| u16::from_le_bytes([c[i], c[i + 1]]);
        Body {
            kind: c[0] & 0x7f,
            high: c[0] & 0x80 != 0,
            parts: c[1],
            offset: [i16_at(2), i16_at(4), i16_at(6)],
            radius: u16_at(8),
            height: u16_at(10),
        }
    }
}

/// One TARGET shape a Sora may lock onto (`enemy_target::lock_shapes`): the
/// lock's key (its group's first shape) and the shape, its centre from where
/// the enemy stands.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Lock {
    pub key: u8,
    pub offset: [i16; 3],
    pub radius: u16,
    pub height: u16,
}

/// A guest's drawn enemy's lock shapes in this game's space, and its HP
/// (`GalleryActor::drawn_lock`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DrawnLock {
    pub hp: i32,
    pub max_hp: i32,
    pub shapes: Vec<(usize, player::ptya::Target)>,
}

impl Shown {
    fn locks(&self) -> &[Lock] {
        &self.lock[..usize::from(self.locks).min(MAX_LOCKS)]
    }
}

/// A blow that landed on one of the host's enemies, whoever struck it: the
/// guests' games play its sound, spark and damage effect on the enemy as
/// they draw it (what `enemy_battle_hits::hit_feedback` plays).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Struck {
    pub serial: u32,
    /// The player whose own game landed it (the host's slot for him): he has
    /// seen and heard it already.
    pub by: Option<u8>,
    /// The serial his game gave it (`shared_fight::Blow`; 0: this game's own).
    pub blow: u32,
    /// The host's actor id (low bits).
    pub id: u32,
    /// The contact, from where the enemy stood, and the blow's direction.
    pub contact: [f32; 3],
    pub direction: [f32; 3],
    /// The ATKP hit effect, its random spread, the striker's container
    /// (0 his Keyblade, 1 the second one, 2 his kit) and the spark's context.
    pub effect: u8,
    pub random: u8,
    pub container: u8,
    pub context: u8,
    /// A zero-damage hit (its own spark, no sounds).
    pub zero: bool,
    pub hit_sound: i32,
    pub reaction: u8,
    /// The victim's damage effect (0 none) and its objentry id.
    pub damage_effect: u8,
    pub object: u32,
    /// The damage dealt; -1 when it did not count.
    pub damage: i32,
    /// Ticks since it landed (at most 255).
    pub age: u8,
}

/// One message: the host's room, its enemies, their attacks on the guests, the
/// hits on them and what they left.
#[derive(Clone, Debug, PartialEq)]
pub struct Message {
    /// Whose enemies these are (`shared_fight::run` of the game that runs
    /// them): ids and serials are its own.
    pub run: u32,
    pub place: (u8, u8),
    /// Which load of the room it is (`AreaRes::loads`, its low bits): loaded
    /// again (a fight tried again), nobody has fallen in it.
    pub load: u8,
    pub list: Vec<Shown>,
    pub attacks: Vec<shared_fight::Aimed>,
    pub struck: Vec<Struck>,
    pub rewards: Vec<Reward>,
    /// The spawn serials of those that have fallen in this room, for a game
    /// that comes later and runs it next.
    pub fallen: Vec<u16>,
    pub signals: Vec<Signal>,
    /// The game's difficulty and battle scale, which a blow's damage goes by.
    pub scale: (u8, i32),
    /// What the enemies' scripts ask of the players.
    pub asks: Vec<Asked>,
    /// Every enemy of the room (their ids' low bits), `list`'s and those it
    /// leaves out this tick: one not among them is gone. (None: the part that
    /// has it was lost.)
    pub roster: Option<Vec<u16>>,
    /// What the enemies' scripts sound and show (`shared_cues`).
    pub cues: Vec<Cue>,
    /// The room's mission there. (None: the part that has it was lost.)
    pub mission: Option<MissionNow>,
    /// What the scripts do to the room. (None: the part that has it was lost.)
    pub room: Option<RoomShows>,
    /// The other players' blows the enemies did not take: the striker's slot
    /// and the blow's serial.
    pub refused: Vec<(u8, u32)>,
}

/// No player's slot (`Struck::by`).
const NOBODY: u8 = u8::MAX;

/// What a part holds, a byte before each.
mod item {
    pub const ENEMY: u8 = 0;
    pub const ATTACK: u8 = 1;
    pub const STRUCK: u8 = 2;
    pub const REWARD: u8 = 3;
    pub const FALLEN: u8 = 4;
    pub const SIGNAL: u8 = 5;
    pub const ASK: u8 = 6;
    pub const ROSTER: u8 = 7;
    pub const CUE: u8 = 8;
    pub const MISSION: u8 = 9;
    pub const ROOM: u8 = 10;
    pub const REFUSED: u8 = 11;
}

/// One thing's bytes for a part.
fn item(tag: u8, put: impl FnOnce(&mut duel_hits::Writer)) -> Vec<u8> {
    let mut w = duel_hits::Writer::default();
    w.u8(tag);
    put(&mut w);
    w.into_bytes()
}

impl Shown {
    /// Its bytes, with its first `locks`, `body` and `push` shapes and the
    /// extras given.
    fn put(&self, (locks, body, push): (usize, usize, usize), extras: &[u8], w: &mut Vec<u8>) {
        w.extend(self.id.to_le_bytes());
        w.extend(self.entry.to_le_bytes());
        w.extend(self.object.to_le_bytes());
        for c in self.at {
            w.extend(c.to_le_bytes());
        }
        w.extend(self.yaw.to_le_bytes());
        w.extend(self.choice.to_le_bytes());
        w.extend(self.key.to_le_bytes());
        let flags = u8::from(self.hidden) | u8::from(self.stopped) << 1 | u8::from(self.cut) << 2;
        w.extend([self.alpha, flags]);
        w.extend(self.hp.to_le_bytes());
        w.extend(self.max_hp.to_le_bytes());
        w.extend(self.serial.to_le_bytes());
        w.extend(self.motion.to_le_bytes());
        w.push(self.blend);
        for v in self.centres.iter().flatten() {
            w.extend(v.to_le_bytes());
        }
        let locks = &self.locks()[..self.locks().len().min(locks)];
        w.push(locks.len() as u8);
        for l in locks {
            w.push(l.key);
            for v in l.offset {
                w.extend(v.to_le_bytes());
            }
            w.extend(l.radius.to_le_bytes());
            w.extend(l.height.to_le_bytes());
        }
        let body = &self.body[..self.body.len().min(body)];
        w.extend([self.fight, self.immune, body.len() as u8]);
        body.iter().for_each(|b| b.put(w));
        let push = &self.push[..self.push.len().min(push)];
        w.push(push.len() as u8);
        w.extend(self.weight.to_le_bytes());
        push.iter().for_each(|b| b.put(w));
        w.extend(extras);
    }

    /// One's bytes read, and what follows them.
    fn get(b: &[u8]) -> Option<(Shown, &[u8])> {
        let u16_at = |c: &[u8], i: usize| u16::from_le_bytes([c[i], c[i + 1]]);
        let u32_at = |c: &[u8], i: usize| u32::from_le_bytes([c[i], c[i + 1], c[i + 2], c[i + 3]]);
        let f32_at = |c: &[u8], i: usize| f32::from_bits(u32_at(c, i));
        let i16_at = |c: &[u8], i: usize| u16_at(c, i) as i16;
        let (c, after) = b.split_first_chunk::<HEAD>()?;
        let mut s = Shown {
            id: u32_at(c, 0),
            entry: u16_at(c, 4),
            object: u32_at(c, 6),
            at: [f32_at(c, 10), f32_at(c, 14), f32_at(c, 18)],
            yaw: f32_at(c, 22),
            choice: u16_at(c, 26),
            key: f32_at(c, 28),
            alpha: c[32],
            hidden: c[33] & 1 != 0,
            stopped: c[33] & 2 != 0,
            cut: c[33] & 4 != 0,
            hp: (u32_at(c, 34) as i32).max(0),
            max_hp: (u32_at(c, 38) as i32).max(0),
            serial: u16_at(c, 42),
            motion: u16_at(c, 44),
            blend: c[46],
            centres: [0, 1].map(|n| [0, 1, 2].map(|k| i16_at(c, 47 + 6 * n + 2 * k))),
            lock: [Lock::default(); MAX_LOCKS],
            locks: c[59],
            fight: 0,
            immune: 0,
            body: Vec::new(),
            weight: 0.,
            push: Vec::new(),
            solid: None,
            taking: None,
            reactions: None,
            parts: [shared_left::WHOLE; shared_left::PARTS],
            made: Vec::new(),
        };
        if !s.at.iter().chain([&s.yaw, &s.key]).all(|v| v.is_finite())
            || usize::from(s.locks) > MAX_LOCKS
            || c[33] > 7
        {
            return None;
        }
        let (shapes, after) = after.split_at_checked(usize::from(s.locks) * ONE_LOCK)?;
        for (l, c) in s.lock.iter_mut().zip(shapes.as_chunks::<ONE_LOCK>().0) {
            *l = Lock {
                key: c[0],
                offset: [i16_at(c, 1), i16_at(c, 3), i16_at(c, 5)],
                radius: u16_at(c, 7),
                height: u16_at(c, 9),
            };
        }
        let shapes_of = |b: &[u8]| b.as_chunks::<ONE_BODY>().0.iter().map(Body::get).collect();
        let (&[fight, immune, body_n], after) = after.split_first_chunk::<3>()?;
        let body_n = usize::from(body_n);
        if body_n > MAX_BODY {
            return None;
        }
        (s.fight, s.immune) = (fight, immune);
        let (shapes, after) = after.split_at_checked(body_n * ONE_BODY)?;
        s.body = shapes_of(shapes);
        let (&push_n, after) = after.split_first()?;
        let push_n = usize::from(push_n);
        let (weight, after) = after.split_first_chunk::<4>()?;
        s.weight = f32::from_le_bytes(*weight);
        if push_n > MAX_PUSH || !s.weight.is_finite() || s.weight < 0. {
            return None;
        }
        let (shapes, after) = after.split_at_checked(push_n * ONE_BODY)?;
        s.push = shapes_of(shapes);
        let mut r = duel_hits::Reader::new(after);
        s.get_extras(&mut r)?;
        Some((s, r.rest()))
    }
}

impl Struck {
    fn put(&self, w: &mut duel_hits::Writer) {
        w.u32(self.serial);
        w.u32(self.id);
        for &v in self.contact.iter().chain(&self.direction) {
            w.f32(v);
        }
        for v in [
            self.effect,
            self.random,
            self.container,
            self.context,
            u8::from(self.zero),
            self.reaction,
            self.damage_effect,
        ] {
            w.u8(v);
        }
        w.i32(self.hit_sound);
        w.u32(self.object);
        w.i32(self.damage);
        w.u8(self.by.unwrap_or(NOBODY));
        w.u32(self.blow);
        w.u8(self.age);
    }

    fn get(r: &mut duel_hits::Reader) -> Option<Struck> {
        Some(Struck {
            serial: r.u32()?,
            id: r.u32()?,
            contact: r.v3()?,
            direction: r.v3()?,
            effect: r.u8()?,
            random: r.u8()?,
            container: r.u8()?,
            context: r.u8()?,
            zero: match r.u8()? {
                0 => false,
                1 => true,
                _ => return None,
            },
            reaction: r.u8()?,
            damage_effect: r.u8()?,
            hit_sound: r.i32()?,
            object: r.u32()?,
            damage: r.i32()?,
            by: Some(r.u8()?).filter(|&s| s != NOBODY),
            blow: r.u32()?,
            age: r.u8()?,
        })
        .filter(|k| k.container <= 2)
    }
}

/// The attacks that fit in `share` bytes, in their order, and which they are.
/// (The first goes even when it alone is longer, or it never would.)
fn attacks_in(share: usize, all: &[shared_fight::Aimed]) -> (Vec<Vec<u8>>, Vec<(u8, u32)>) {
    let (mut items, mut went, mut len) = (Vec::new(), Vec::new(), 0);
    for a in all {
        let one = item(item::ATTACK, |w| a.put(w));
        let first = items.is_empty() && one.len() <= ATTACK_BYTES;
        if first || len + one.len() <= share {
            len += one.len();
            items.push(one);
            went.push((a.seat, a.instance));
        }
    }
    (items, went)
}

/// The message in parts, one after another, each its length (two bytes) first.
#[cfg(test)]
pub fn encode(m: &Message) -> Vec<u8> {
    encode_telling(m).0
}

/// It, and the attacks it had room for (`shared_fight::told`).
fn encode_telling(m: &Message) -> (Vec<u8>, Vec<(u8, u32)>) {
    let most = players::ENEMY_BYTES - PARTS;
    let list = &m.list[..m.list.len().min(MAX)];
    let mut rest = Vec::new();
    // What the room has beside the enemies.
    if let Some(now) = &m.mission {
        rest.push(item(item::MISSION, |w| now.put(w)));
    }
    if let Some(room) = &m.room {
        rest.push(item(item::ROOM, |w| room.put(w)));
    }
    if !m.refused.is_empty() {
        rest.push(item(item::REFUSED, |w| {
            let refused = &m.refused[..m.refused.len().min(MAX_REFUSED)];
            w.u8(refused.len() as u8);
            for &(slot, blow) in refused {
                w.u8(slot);
                w.u32(blow);
            }
        }));
    }
    if let Some(ids) = &m.roster {
        rest.push(item(item::ROSTER, |w| {
            let ids = &ids[..ids.len().min(usize::from(u8::MAX))];
            w.u8(ids.len() as u8);
            ids.iter().for_each(|&id| w.u16(id));
        }));
    }
    let struck = &m.struck[..m.struck.len().min(MAX_STRUCK)];
    rest.extend(struck.iter().map(|k| item(item::STRUCK, |w| k.put(w))));
    let rewards = m.rewards.iter().take(shared_rewards::MAX);
    rest.extend(rewards.map(|r| item(item::REWARD, |w| r.put(w))));
    if !m.fallen.is_empty() {
        rest.push(item(item::FALLEN, |w| {
            let fallen = &m.fallen[..m.fallen.len().min(MAX_FALLEN)];
            w.u8(fallen.len() as u8);
            fallen.iter().for_each(|&s| w.u16(s));
        }));
    }
    let signals = m.signals.iter().take(MAX_SIGNALS);
    rest.extend(signals.map(|s| {
        item(item::SIGNAL, |w| {
            w.u32(s.serial);
            w.i32(s.code);
            w.i32(s.arg);
            w.u32(s.mission);
        })
    }));
    // (`shared_commands::sent` gives no more than their share.)
    let mut asks_len = 0;
    let asks = m.asks.iter().map(|a| item(item::ASK, |w| a.put(w)));
    rest.extend(asks.take_while(|one| {
        asks_len += one.len();
        asks_len <= ASK_BYTES
    }));
    rest.extend(m.cues.iter().map(|c| item(item::CUE, |w| c.put(w))));
    let size = |v: &[Vec<u8>]| -> usize { v.iter().map(Vec::len).sum() };
    let locks_all: usize = list.iter().map(|s| s.locks().len()).sum();
    // The enemies' extras, and the bytes of them beside the one each has. Its
    // worn parts are always told: a message without them says they are whole.
    let extras = |which: u8| -> Vec<Vec<u8>> { list.iter().map(|s| s.extras(which)).collect() };
    let more = |v: &[Vec<u8>]| -> usize { v.iter().map(|b| b.len() - 1).sum() };
    let worn = extras(extra::PARTS);
    // What there must be room for, then the lock shapes and a few body shapes
    // of each enemy.
    let must = list.len() * (ONE + 1) + more(&worn) + size(&rest);
    let shapes = locks_all * ONE_LOCK + list.len() * 2 * ONE_BODY;
    // The attacks as they fit their share.
    let share = most
        .saturating_sub(must + shapes)
        .clamp(ATTACK_LEAST, ATTACK_BYTES);
    let (attacks, went) = attacks_in(share, &m.attacks);
    let attacks_len = size(&attacks);
    // In a room too full for the extras how they take a blow is left out
    // (their game's word is waited for), then what their scripts made, then all
    // but the worn parts.
    let less = extra::ALL & !extra::TAKING;
    let must = must - more(&worn);
    let extra = [extra::ALL, less, less & !extra::MADE]
        .into_iter()
        .map(extras)
        .find(|v| must + attacks_len + shapes + more(v) <= most)
        .unwrap_or(worn);
    // The lock shapes take what room the rest leaves, enemy by enemy, then
    // the body shapes, shared out so that no enemy is left without any while
    // another has many, then the push shapes.
    let left = most.saturating_sub(must + attacks_len + more(&extra));
    let mut room = left / ONE_LOCK;
    let body_room = left.saturating_sub(locks_all * ONE_LOCK) / ONE_BODY;
    let bodies = |each: usize| -> usize { list.iter().map(|s| s.body.len().min(each)).sum() };
    let each = (0..=MAX_BODY)
        .rev()
        .find(|&n| bodies(n) <= body_room)
        .unwrap_or(0);
    let mut push_room = body_room - bodies(each);
    let mut items = Vec::with_capacity(list.len() + attacks.len() + rest.len());
    for (s, extra) in list.iter().zip(extra) {
        let locks = s.locks().len().min(room);
        room -= locks;
        let push = s.push.len().min(MAX_PUSH).min(push_room);
        push_room -= push;
        let mut w = vec![item::ENEMY];
        s.put((locks, each, push), &extra, &mut w);
        items.push(w);
    }
    items.extend(attacks);
    items.extend(rest);
    (in_parts(m, items), went)
}

/// The things in parts, in their order.
fn in_parts(m: &Message, items: Vec<Vec<u8>>) -> Vec<u8> {
    let mut parts: Vec<Vec<u8>> = Vec::new();
    let head = || {
        let mut w = duel_hits::Writer::default();
        w.u16(0);
        w.u8(FORMAT);
        w.u32(m.run);
        w.u8(m.place.0);
        w.u8(m.place.1);
        w.u8(m.load);
        w.u8(m.scale.0);
        w.i32(m.scale.1);
        w.into_bytes()
    };
    for i in items {
        match parts.last_mut().filter(|p| p.len() + i.len() <= PART) {
            Some(p) => p.extend(i),
            None => parts.push([head(), i].concat()),
        }
    }
    if parts.is_empty() {
        parts.push(head());
    }
    for p in &mut parts {
        let len = (p.len() - 2) as u16;
        p[..2].copy_from_slice(&len.to_le_bytes());
    }
    parts.concat()
}

/// One or more parts of one message (all from one game, of one place).
pub fn decode(mut b: &[u8]) -> Option<Message> {
    let mut all: Option<Message> = None;
    while !b.is_empty() {
        let (len, rest) = b.split_first_chunk::<2>()?;
        let (part, rest) = rest.split_at_checked(u16::from_le_bytes(*len).into())?;
        b = rest;
        let mut r = duel_hits::Reader::new(part);
        if r.u8()? != FORMAT {
            return None;
        }
        let (run, place, load) = (r.u32()?, (r.u8()?, r.u8()?), r.u8()?);
        let scale = (r.u8()?, r.i32()?);
        let m = all.get_or_insert_with(|| Message {
            run,
            place,
            load,
            list: Vec::new(),
            attacks: Vec::new(),
            struck: Vec::new(),
            rewards: Vec::new(),
            fallen: Vec::new(),
            signals: Vec::new(),
            scale,
            asks: Vec::new(),
            roster: None,
            cues: Vec::new(),
            mission: None,
            room: None,
            refused: Vec::new(),
        });
        if (m.run, m.place, m.load) != (run, place, load) {
            return None;
        }
        get_items(m, r)?;
    }
    all
}

fn get_items(m: &mut Message, mut r: duel_hits::Reader) -> Option<()> {
    while !r.done() {
        match r.u8()? {
            item::ENEMY => {
                let (s, rest) = Shown::get(r.rest())?;
                m.list.push(s);
                r = duel_hits::Reader::new(rest);
            }
            item::ATTACK => m.attacks.push(shared_fight::Aimed::get(&mut r)?),
            item::STRUCK => m.struck.push(Struck::get(&mut r)?),
            item::REWARD => m.rewards.push(Reward::get(&mut r)?),
            item::FALLEN => {
                let n = r.u8()?;
                for _ in 0..n {
                    m.fallen.push(r.u16()?);
                }
            }
            item::SIGNAL => m.signals.push(Signal {
                serial: r.u32()?,
                code: r.i32()?,
                arg: r.i32()?,
                mission: r.u32()?,
            }),
            item::MISSION => m.mission = Some(MissionNow::get(&mut r)?),
            item::ROOM => m.room = Some(RoomShows::get(&mut r)?),
            item::REFUSED => {
                let n = r.u8()?;
                for _ in 0..n {
                    m.refused.push((r.u8()?, r.u32()?));
                }
            }
            item::ASK => m.asks.push(Asked::get(&mut r)?),
            item::ROSTER => {
                let n = r.u8()?;
                m.roster = Some((0..n).map(|_| r.u16()).collect::<Option<_>>()?);
            }
            item::CUE => m.cues.push(Cue::get(&mut r)?),
            _ => return None,
        }
    }
    Some(())
}

/// The host's side: a blow that landed on one of its enemies
/// (`enemy_battle_hits`), to show in the other players' games.
pub fn note_struck(tick: u64, mut k: Struck) {
    k.serial = shared_fight::next_serial();
    push(&mut lock(&STRUCK), Said::new(tick, k));
}

/// The host's side: an enemy did not take this blow of the player in `slot`
/// (it was out of reach by then, or gone): his game does not wait for more.
pub fn note_refused(tick: u64, slot: u8, blow: u32) {
    push(&mut lock(&REFUSED), Said::new(tick, (slot, blow)));
}

fn due_refused(tick: u64) -> Vec<(u8, u32)> {
    let due = shared_said::due(&mut lock(&REFUSED), tick, MAX_REFUSED, SAID_FOR);
    due.into_iter().map(|(_, b)| b).collect()
}

/// The hits on the enemies the message of `tick` carries, and the signals.
fn due_struck(tick: u64) -> Vec<Struck> {
    let due = shared_said::due(&mut lock(&STRUCK), tick, MAX_STRUCK, SAID_FOR);
    due.into_iter()
        .map(|(age, k)| Struck { age, ..k })
        .collect()
}

fn due_signals(tick: u64) -> Vec<Signal> {
    let due = shared_said::due(&mut lock(&SIGNALS), tick, MAX_SIGNALS, SAID_FOR);
    due.into_iter().map(|(_, s)| s).collect()
}

/// A drawn enemy's spawn serial for the host's actor id.
fn serial_of(id: u32) -> u16 {
    SERIAL | (id & 0x0fff) as u16
}

/// An actor drawn for the host's enemy (it never fights here).
pub fn is_drawn(a: &GalleryActor) -> bool {
    a.spawn_serial & 0xf000 == SERIAL && a.battle.is_none()
}

/// The host's side: one of the room's enemies as the guests draw it (a
/// fighter still standing, or an object one of them made).
/// (`untouchable`: a mod keeps it from harm, so no blow reaches it).
fn shown_of(
    gallery: &EnemyGallery,
    a: &GalleryActor,
    map: Option<&crate::area::MapWorld>,
    tick: u64,
    untouchable: bool,
) -> Option<Shown> {
    let (alpha, hidden) = match (&a.battle, a.made) {
        (Some(b), _) if b.error.is_none() && !b.brain.gone() => b.brain.shown(),
        (None, Some(_)) => a.made_shown,
        _ => return None,
    };
    let (mut hp, mut max_hp) = (0, 0);
    let mut lock = [Lock::default(); MAX_LOCKS];
    let mut locks = 0;
    let (mut bits, mut immune, mut body) = (0, 0, Vec::new());
    let (mut weight, mut push) = (0., Vec::new());
    let (mut taking, mut solid) = (None, None);
    let mut parts = [shared_left::WHOLE; shared_left::PARTS];
    let mut made = Vec::new();
    // (One a script made is all in its new motion at once, but its place goes
    // without that motion's turn while the blend runs.)
    let (mut motion, mut blend) = (0, if a.made_blending { ALL_IN } else { NO_BLEND });
    let (mut stopped, mut cut) = (false, false);
    let mut centres = [[0; 3]; 2];
    let small = |v: f32| v.round().clamp(i16::MIN as f32, i16::MAX as f32) as i16;
    let size = |v: f32| v.round().clamp(0., u16::MAX as f32) as u16;
    if let Some(b) = &a.battle {
        hp = b.brain.hp();
        max_hp = b.assets.stats.max_hp;
        motion = b.brain.serial() as u16;
        if let Some(w) = b.brain.blend_weight() {
            blend = (w * f32::from(ALL_IN)).round() as u8;
        }
        stopped = b.brain.stopped();
        if let super::enemy_battle::Brain::Script(s) = &b.brain {
            for (p, (hp, max)) in parts.iter_mut().zip(s.part_pools()) {
                *p = shared_left::part_share(hp, max);
            }
            // (Whether it can be struck itself or not: they fly on their own.
            // The newest first, for the ended ones may still be there.)
            let there = s.made_targets();
            let there = there.iter().rev().filter(|_| !untouchable);
            made.extend(there.take(MAX_MADE).map(|t| {
                let gate = s.made_hit_gate(t.id).unwrap_or(HitGate::OPEN);
                let from = |at: Vec3| (at - a.position).to_array().map(small);
                Made {
                    id: t.id,
                    at: from(t.position),
                    yaw: t.yaw,
                    gate: gate_bits(&gate),
                    immune: immune_of(&gate),
                    shapes: t
                        .spheres
                        .iter()
                        .take(MAX_MADE_SHAPES)
                        .map(|&(c, r)| (from(c), size(r)))
                        .collect(),
                }
            }));
        }
        cut = matches!(&b.brain, super::enemy_battle::Brain::Script(s)
            if s.motion_flags() & 0x2000_0000 != 0);
        centres = b.assets.centres.map(|c| c.to_array().map(small));
        // The shapes `enemy_target::candidates` gives this game's Sora.
        if b.brain.targetable() {
            let groups = b.assets.default_groups;
            let live = b.brain.lockable().then(|| {
                super::enemy_target::lock_shapes(
                    &b.pose.targets,
                    |g| b.brain.group_on(g, groups),
                    &b.assets.unlockable_targets,
                )
            });
            for (key, shape) in live.into_iter().flatten() {
                let (Ok(key), Some(l)) = (u8::try_from(key), lock.get_mut(locks)) else {
                    continue;
                };
                let offset = shape.centre - a.position;
                *l = Lock {
                    key,
                    offset: offset.to_array().map(small),
                    radius: size(shape.radius),
                    height: size(shape.height),
                };
                locks += 1;
            }
            // What `enemy_battle_hits::outgoing_contact` tests here.
            if !untouchable && b.brain.strikable() {
                if let super::enemy_battle::Brain::Script(s) = &b.brain {
                    taking = Some(s.taking());
                }
                body = b
                    .pose
                    .body
                    .iter()
                    .filter(|s| b.brain.group_on(s.group, groups))
                    .take(MAX_BODY)
                    .map(|s| Body {
                        kind: s.shape,
                        high: s.high,
                        parts: s.parts,
                        offset: (s.centre - a.position).to_array().map(small),
                        radius: size(s.radius),
                        height: size(s.height),
                    })
                    .collect();
            }
        }
        // What `enemy_battle::tick` parts this game's Sora from.
        if b.brain.alive() && b.brain.pushes_sora() {
            // (A weight of 0: nothing pushes it.)
            weight = if b.brain.push_fixed() {
                0.
            } else {
                b.assets.weight
            };
            push = super::actor_push::shapes(&b.assets.obj_shapes, [0.; 3], a.yaw)
                .iter()
                .take(MAX_PUSH)
                .map(|s| Body {
                    kind: s.kind,
                    high: false,
                    parts: 0,
                    offset: s.centre.map(small),
                    radius: size(s.radius),
                    height: size(s.height),
                })
                .collect();
        }
        if let (Some(meshes), Some((on, lets_off))) = (
            b.assets.meshes.as_ref(),
            map.and_then(|m| m.collider_state(a.id)),
        ) {
            solid = Some(Solid {
                on,
                lets_off,
                solid: meshes.solid,
            });
        }
        let (gate, class) = (b.brain.hit_gate(), b.brain.class_flags());
        let character = gallery.catalog.entries.get(a.entry)?.character;
        let battle = |sora: [f32; 3]| b.brain.keeps_battle(character, sora, 1.);
        bits |= gate_bits(&gate);
        for (on, bit) in [
            (class & class_flag::ENEMY != 0, fight::ENEMY),
            (class & class_flag::ZAKO != 0, fight::ZAKO),
            (battle([f32::MAX; 3]), fight::BATTLE),
            (battle(b.brain.position()), fight::BATTLE_NEAR),
            (
                super::enemy_battle_hits::sora_spares(b.brain.team()),
                fight::ALLY,
            ),
        ] {
            if on {
                bits |= bit;
            }
        }
        immune = immune_of(&gate);
    }
    Some(Shown {
        id: a.id as u32,
        entry: u16::try_from(a.entry).ok()?,
        object: gallery.catalog.entries.get(a.entry)?.object_id,
        serial: a.spawn_serial,
        at: a.position.to_array(),
        yaw: a.yaw,
        choice: u16::try_from(a.motion_choice?).ok()?,
        key: a.frame,
        motion,
        blend,
        alpha: (alpha.clamp(0., 1.) * 255.).round() as u8,
        hidden,
        stopped,
        cut,
        centres,
        hp,
        max_hp,
        lock,
        locks: locks as u8,
        fight: bits,
        immune,
        body,
        weight,
        push,
        solid,
        taking,
        reactions: reactions_of(a, tick),
        parts,
        made,
    })
}

/// A gate's bits in [`Shown::fight`], and [`Shown::immune`] of it; and back.
fn gate_bits(g: &HitGate) -> u8 {
    (u8::from(g.ignores) * fight::IGNORES)
        | (u8::from(g.invulnerable) * fight::INVULNERABLE)
        | (u8::from(g.no_damage_effect) * fight::NO_EFFECT)
}

fn immune_of(g: &HitGate) -> u8 {
    let none = |(n, &w): (usize, &i32)| u8::from(w == 0) << n;
    g.weakness.iter().enumerate().map(none).sum()
}

fn gate_of(bits: u8, immune: u8) -> HitGate {
    HitGate {
        ignores: bits & fight::IGNORES != 0,
        invulnerable: bits & fight::INVULNERABLE != 0,
        weakness: std::array::from_fn(|n| if immune >> n & 1 != 0 { 0 } else { 100 }),
        no_damage_effect: bits & fight::NO_EFFECT != 0,
    }
}

/// The commands one of the room's enemies offers the players now
/// (`reaction_command::inputs` reads the same for this game's Sora).
fn reactions_of(a: &GalleryActor, tick: u64) -> Option<Reactions> {
    let b = a.battle.as_ref()?;
    let small = |v: f32| v.round().clamp(i16::MIN as f32, i16::MAX as f32) as i16;
    let size = |v: f32| v.round().clamp(0., u16::MAX as f32) as u16;
    let from = |at: Vec3| (at - a.position).to_array().map(small);
    let mut offers: Vec<Offer> = Vec::new();
    for s in super::reaction_command::actor_shapes(a) {
        let on = b.brain.reaction_offered(
            i32::from(s.command),
            i32::from(s.group),
            b.assets.default_groups,
        );
        if on || s.attack.is_some() {
            offers.push(Offer {
                command: s.command,
                group: s.group,
                offset: from(Vec3::from_array(s.centre)),
                radius: size(s.radius),
                height: size(s.height),
                attack: s.attack,
            });
        }
    }
    offers.truncate(shared_commands::MAX_OFFERS);
    let records = match &b.brain {
        super::enemy_battle::Brain::Script(s) => s.offers,
        _ => [None; 8],
    };
    let seat = |who: Option<u8>| who.unwrap_or(shared_commands::RUNNER);
    let engaged = match shared_commands::engaged(a, tick) {
        Some(who) => seat(who),
        // (The records are on the menu of the player it is after.)
        None if records.iter().any(Option::is_some) => seat(a.chase_slot),
        None => shared_commands::FREE,
    };
    (!offers.is_empty() || records.iter().any(Option::is_some)).then_some(Reactions {
        engaged,
        offers,
        records,
        off: !b.brain.reaction_active(),
    })
}

/// What was said of an enemy last, and when: what the others' games cannot
/// work out between two showings.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Told {
    tick: u64,
    motion: (u16, u16, u8),
    look: (u8, [bool; 3]),
    hp: i32,
    shapes: (usize, usize, usize),
    solid: Option<Solid>,
    parts: [u16; shared_left::PARTS],
}

impl Told {
    fn of(s: &Shown, tick: u64) -> Told {
        Told {
            tick,
            motion: (s.choice, s.motion, s.blend),
            look: (s.alpha, [s.hidden, s.stopped, s.cut]),
            hp: s.hp,
            shapes: (s.body.len(), s.push.len(), s.made.len()),
            solid: s.solid,
            parts: s.parts,
        }
    }
}

/// The enemies this tick's message holds: each that is near another player's
/// Sora or did something new, the others every other tick, and with more than
/// it holds, those not told of for the longest.
fn to_tell(
    mut all: Vec<Shown>,
    told: &mut HashMap<u32, Told>,
    soras: &[Vec3],
    tick: u64,
) -> Vec<Shown> {
    all.retain(|s| {
        let at = Vec3::from_array(s.at);
        let as_told = |was: &Told| Told::of(s, was.tick) == *was && was.tick + FAR_EVERY > tick;
        soras.iter().any(|p| p.distance(at) < FAR) || !told.get(&s.id).is_some_and(as_told)
    });
    if all.len() > MAX {
        all.sort_by_key(|s| told.get(&s.id).map_or(0, |t| t.tick));
        all.truncate(MAX);
    }
    told.retain(|_, t| t.tick + 60 > tick);
    told.extend(all.iter().map(|s| (s.id, Told::of(s, tick))));
    all
}

/// After the enemies' tick: the room's enemies for the mods (none while
/// this game shows another's).
pub fn publish(
    mut told: Local<HashMap<u32, Told>>,
    mut room: Local<Option<((u8, u8), u32)>>,
    game: Res<Game>,
    gallery: Res<EnemyGallery>,
    area: Option<Res<AreaRes>>,
    placed: Option<Res<super::area_enemies::AreaEnemies>>,
) {
    let (Some(area), false) = (area, following()) else {
        players::set_enemies(None);
        shared_cues::set_heard(false);
        *room = None;
        return;
    };
    let place = (area.current.world, area.current.area);
    let loaded = Some((place, area.loads));
    if std::mem::replace(&mut *room, loaded) != loaded {
        leave_room(game.tick);
    }
    if !crate::mods::code::running() {
        // No code mod to tell: only what was noted for one is let go in its
        // time, as when it is told.
        let tick = game.tick;
        players::set_enemies(None);
        shared_cues::set_heard(other_soras(&game).next().is_some());
        shared_fight::attacks(tick.saturating_sub(1) as u32);
        due_struck(tick);
        due_refused(tick);
        shared_rewards::due(tick);
        due_signals(tick);
        shared_commands::sent(tick);
        shared_cues::due(tick.saturating_sub(1), CUE_BYTES);
        return;
    }
    let untouchable = |id: u64| {
        game.enemy
            .as_ref()
            .is_some_and(|rt| rt.mod_untouchable.contains(&id))
    };
    let map = match &game.world {
        super::room_area::RoomWorld::Map(map) => Some(map),
        _ => None,
    };
    let all: Vec<Shown> = gallery
        .actors
        .iter()
        .filter_map(|a| shown_of(&gallery, a, map, game.tick, untouchable(a.id)))
        .collect();
    let soras: Vec<Vec3> = other_soras(&game)
        .map(|r| Vec3::from_array(r.fighter.player.position))
        .collect();
    shared_cues::set_heard(!soras.is_empty());
    let roster = Some(all.iter().map(|s| s.id as u16).collect());
    let list = to_tell(all, &mut told, &soras, game.tick);
    // (Noted on the tick before the one the game now counts.)
    let noted = game.tick.saturating_sub(1);
    let (bytes, went) = encode_telling(&Message {
        run: shared_fight::run(),
        place,
        load: area.loads as u8,
        list,
        attacks: shared_fight::attacks(noted as u32),
        struck: due_struck(game.tick),
        rewards: shared_rewards::due(game.tick),
        fallen: {
            // (A part of them each tick.)
            let down = placed.map_or_else(Vec::new, |p| p.down());
            let parts = down.chunks(MAX_FALLEN);
            let n = game.tick as usize % parts.len().max(1);
            down.chunks(MAX_FALLEN).nth(n).unwrap_or(&[]).to_vec()
        },
        signals: due_signals(game.tick),
        scale: (
            game.enemy.as_ref().map_or(1, |rt| rt.difficulty as u8),
            super::boss::battle_scale(),
        ),
        asks: shared_commands::sent(game.tick),
        roster,
        cues: shared_cues::due(noted, CUE_BYTES),
        mission: Some(
            game.mission
                .as_ref()
                .map_or_else(Default::default, |m| m.share.now()),
        ),
        room: Some(room_of(&gallery, map, game.world_signals.script_groups)),
        refused: due_refused(game.tick),
    });
    shared_fight::told(noted as u32, &went);
    players::set_enemies(Some(bytes));
}

/// One drawn enemy: the host's showings of it by his tick, the one shown and
/// the one before it among them, and how it was shown last.
#[derive(Default)]
struct Drawn {
    kept: BTreeMap<u32, Shown>,
    ease: Ease,
    /// The motion's serial and key.
    motion: Option<(u16, f32)>,
    /// When a blow's motion it took here (`shared_fight::Flinch`) let go.
    let_go: Option<u64>,
}

/// Where a drawn enemy is at one of the host's ticks.
struct Placed<'a> {
    /// The showing the rest is from.
    s: &'a Shown,
    at: [f32; 3],
    yaw: f32,
    key: f32,
    blend: Option<f32>,
}

impl Drawn {
    fn hear(&mut self, sent: u32, s: Shown) {
        self.kept.insert(sent, s);
        while self.kept.len() > KEPT {
            self.kept.pop_first();
        }
    }

    fn newest(&self) -> Option<(u32, &Shown)> {
        self.kept.last_key_value().map(|(t, s)| (*t, s))
    }

    /// At his tick `play`: between two showings, or carried on a few ticks at
    /// its last pace when the next is late. None: not there yet.
    fn place(&mut self, play: f64) -> Option<Placed<'_>> {
        let now = play.max(0.) as u32;
        let from = *self.kept.range(..=now).next_back()?.0;
        if let Some((&before, _)) = self.kept.range(..from).next_back() {
            self.kept = self.kept.split_off(&before);
        }
        let s = self.kept.get(&from)?;
        let past = (play - f64::from(from)) as f32;
        let share =
            |s: &Shown| (s.blend != NO_BLEND).then(|| f32::from(s.blend) / f32::from(ALL_IN));
        let (mut at, mut yaw, mut key, mut blend) = (s.at, s.yaw, s.key, share(s));
        let mut carried = None;
        let same = |b: &Shown| (b.choice, b.motion) == (s.choice, s.motion);
        if let Some((&to, b)) = self.kept.range(from + 1..).next() {
            let span = (to - from) as f32;
            let part = (past / span).clamp(0., 1.);
            // (One put elsewhere does not glide there.)
            let far = shared_clock::length([0, 1, 2].map(|k| b.at[k] - s.at[k]));
            if far <= shared_clock::PUT_THERE * span {
                at = [0, 1, 2].map(|k| s.at[k] + (b.at[k] - s.at[k]) * part);
                // (While its motion blends in, the root's turn is in the pose,
                // then in the yaw: between the two there is nothing halfway.)
                if s.blend == NO_BLEND || b.blend != NO_BLEND {
                    yaw += shared_clock::turn(s.yaw, b.yaw) * part;
                }
            }
            if same(b) {
                key += (b.key - s.key).max(0.) * part;
                blend = blend.map(|w| w + (share(b).unwrap_or(1.) - w) * part);
            }
        } else {
            let on = past.min(CARRY as f32);
            let mut pace = [0.; 3];
            if let Some((&t, b)) = self.kept.range(..from).next_back()
                && !s.stopped
            {
                pace = shared_clock::pace(b.at, s.at, u64::from(from - t));
                if same(b) {
                    key += (s.key - b.key).max(0.) / (from - t) as f32 * on;
                }
            }
            at = [0, 1, 2].map(|k| s.at[k] + pace[k] * on);
            carried = Some(pace);
        }
        // (Carried on a little too far, its motion waits rather than go back:
        // its frames would sound again.)
        if let Some((motion, was)) = self.motion
            && motion == s.motion
            && was > key
            && was - key <= CARRY as f32
        {
            key = was;
        }
        self.motion = Some((s.motion, key));
        let at = self.ease.show(at, carried);
        Some(Placed {
            s,
            at,
            yaw,
            key,
            blend,
        })
    }
}

/// What a message said that waits for its tick to be shown.
#[derive(Default)]
struct Waiting {
    attacks: Vec<shared_fight::Aimed>,
    struck: Vec<Struck>,
    asks: Vec<Asked>,
    room: Option<RoomShows>,
    refused: Vec<(u8, u32)>,
}

/// A guest's side: the host's messages, by its own clock of his ticks, and
/// where each drawn enemy is in them.
#[derive(Resource, Default)]
pub struct SharedEnemies {
    /// The game whose enemies these are (`Message::run`).
    run: Option<u32>,
    clock: Clock,
    place: Option<(u8, u8)>,
    /// `Message::load` of it.
    load: Option<u8>,
    drawn: HashMap<u32, Drawn>,
    /// Who is in the room, by his tick, and as shown.
    rosters: BTreeMap<u32, HashSet<u16>>,
    roster: Option<(u32, HashSet<u16>)>,
    waiting: BTreeMap<u32, Waiting>,
    cues: Cues,
    /// The spawn serials heard of in this place.
    seen: HashSet<u16>,
    /// Field ticks since the host's last message.
    quiet: u32,
    /// Summons asked, by serial, and when.
    asked: HashMap<u16, u64>,
    /// The hits on the enemies heard, to show once their actors stand, and
    /// the host's slot for this player.
    struck: Vec<Struck>,
    /// What their scripts do to the room, as last heard.
    room: Option<RoomShows>,
    /// What the asks of each of their scripts left on for this Sora, by the
    /// running game's actor id, with its objentry id.
    left_on: HashMap<u32, (u32, shared_commands::LeftOn)>,
    /// The room's signals heard, for its scripts once they stand.
    signals: Vec<Signal>,
    me: u8,
    /// What an enemy's script asks of this Sora, to do once its actor stands
    /// or a while passed (and when each was heard), and the newest done.
    asks: VecDeque<(u64, Asked)>,
    order: shared_commands::Order,
    /// The fallen the running game named last, and its difficulty and battle
    /// scale.
    down: HashSet<u16>,
    scale: (player::combat::Difficulty, i32),
    /// Drawn enemies whose model has no collision meshes to read here.
    no_meshes: HashSet<u64>,
}

/// Ticks an ask waits for the actor whose script made it.
const ASK_WAIT: u64 = 30;
/// Ticks without a message after which the room's push and tint, as last
/// heard, end: he is not dragged on by a boss whose game is gone.
const ROOM_QUIET: u32 = 30;

impl SharedEnemies {
    /// The room's own enemies as they are left here, for the game that runs
    /// it next, if that is this one.
    fn left(&self) -> shared_left::Left {
        let up = |s: &Shown| s.hp > 0 || s.max_hp == 0;
        let all = || {
            let own = |s: &&Shown| s.serial != 0 && s.serial < SUMMONED;
            let newest = self.drawn.values().filter_map(Drawn::newest);
            newest.map(|(_, s)| s).filter(own)
        };
        let standing: HashSet<u16> = all().filter(|s| up(s)).map(|s| s.serial).collect();
        let gone = |named: &mut dyn Iterator<Item = u16>| -> Vec<u16> {
            let fallen: HashSet<u16> = named.filter(|s| !standing.contains(s)).collect();
            let mut fallen: Vec<u16> = fallen.into_iter().collect();
            fallen.sort_unstable();
            fallen
        };
        let fallen = gone(&mut self.seen.iter().chain(&self.down).copied());
        // (Named by the game that ran them, or last shown with no HP.)
        let dead = all().filter(|s| !up(s)).map(|s| s.serial);
        let beaten = gone(&mut self.down.iter().copied().chain(dead));
        let those = |hp: &dyn Fn(i32) -> bool| {
            let mut those: Vec<_> = all()
                .filter(|s| hp(s.hp) && s.max_hp > 0)
                .map(|s| shared_left::Standing {
                    serial: s.serial,
                    object: s.object,
                    at: s.at,
                    yaw: s.yaw,
                    hp: s.hp,
                    max_hp: s.max_hp,
                    parts: s.parts,
                })
                .collect();
            those.sort_unstable_by_key(|s| s.serial);
            those
        };
        let over = shared_mission::theirs(self.place).is_some_and(|m| m.over());
        shared_left::Left {
            fallen,
            beaten,
            standing: those(&|hp| hp > 0),
            dying: if over { vec![] } else { those(&|hp| hp <= 0) },
        }
    }

    /// Word of the room's load `load`. One loaded again since the last word:
    /// all of its enemies are there anew, and who fell before does not count.
    fn heard_load(&mut self, load: u8) {
        if self.load.replace(load).is_some_and(|was| was != load) {
            self.forget_room();
            self.room = None;
        }
    }

    fn forget_room(&mut self) {
        self.seen.clear();
        self.down.clear();
        self.drawn.clear();
        self.rosters.clear();
        self.roster = None;
        self.waiting.clear();
        self.signals.clear();
        shared_mission::forget();
    }

    /// This place is another's or nobody's from now on.
    fn leave_place(&mut self) {
        let known = !self.seen.is_empty() || !self.down.is_empty();
        if let Some(place) = self.place.filter(|_| known) {
            shared_left::keep(place, self.left());
        }
        self.load = None;
        self.forget_room();
    }

    /// The enemies of a message sent on his tick `sent`, for their time.
    fn keep(&mut self, sent: u32, list: Vec<Shown>, roster: Option<Vec<u16>>) {
        for s in list {
            // (Late word of one that is gone already.)
            let gone = |(t, r): &(u32, HashSet<u16>)| sent <= *t && !r.contains(&(s.id as u16));
            if self.roster.as_ref().is_some_and(gone) {
                continue;
            }
            self.drawn.entry(s.id).or_default().hear(sent, s);
        }
        if let Some(r) = roster {
            self.rosters.insert(sent, r.into_iter().collect());
        }
    }

    /// Those the room has no more at his tick `play` leave.
    fn leave(&mut self, play: f64) {
        while let Some(e) = self.rosters.first_entry()
            && f64::from(*e.key()) <= play
        {
            let (t, r) = e.remove_entry();
            if self.roster.as_ref().is_none_or(|(was, _)| t > *was) {
                self.roster = Some((t, r));
            }
        }
        if let Some((t, r)) = &self.roster {
            self.drawn.retain(|id, d| {
                r.contains(&(*id as u16)) || d.newest().is_some_and(|(sent, _)| sent > *t)
            });
        }
    }

    /// What waited for his ticks up to `play`, the earliest first, each with
    /// how many it is late.
    fn due(&mut self, play: f64) -> Vec<(u32, Waiting)> {
        let mut out = Vec::new();
        while let Some(e) = self.waiting.first_entry()
            && f64::from(*e.key()) <= play
        {
            let late = (play - f64::from(*e.key())) as u32;
            out.push((late, e.remove()));
        }
        out
    }
}

/// Field ticks between an actor's looks for a nearer player, and how much
/// nearer one has to be to draw it off the one it is after: enough that two
/// players side by side do not have it turn from one to the other.
const LOOK_AGAIN: u64 = 60;
const NEARER: f32 = 300.;
/// A boss stays with the player it chose so long, and with one its attack
/// reached so long after it.
const BOSS_STAYS: u64 = 240;
const BOSS_FOLLOWS_UP: u64 = 120;

/// An actor may turn from the player it is after, `now` away, to one `near`
/// away. `boss`: when a boss chose him, and when its attack last reached him.
fn turns(boss: Option<(u64, Option<u64>)>, tick: u64, now: f32, near: f32) -> bool {
    let stays = boss.is_some_and(|(since, reached)| {
        tick < since + BOSS_STAYS || reached.is_some_and(|t| tick < t + BOSS_FOLLOWS_UP)
    });
    !stays && near + NEARER < now
}

/// The other players' Soras in a party host's room.
pub fn other_soras(game: &Game) -> impl Iterator<Item = &super::rival::Rival> {
    let host = !game.versus && !following();
    game.rivals
        .iter()
        .filter(move |r| host && r.control == super::rival::Control::Remote)
}

/// The actor is after this game's Sora (None) or another player's.
fn turn_to(a: &mut GalleryActor, to: Option<u8>) {
    if std::mem::replace(&mut a.chase_slot, to) != to
        && let Some(super::enemy_battle::Brain::Script(s)) = a.battle.as_mut().map(|b| &mut b.brain)
    {
        s.unshield_player();
    }
}

/// [Rewrite design] The party host's game: which Sora each of its fighting
/// actors goes after (`GalleryActor::chase_slot`), this game's or another
/// player's: the nearest standing one, looked for again now and then. The
/// original has one Sora; KH Connected's Divided Hearts sends each half's
/// enemies after its own.
pub fn choose_chase(game: &mut Game, actors: &mut [GalleryActor], tick: u64) {
    let others: Vec<(u8, Vec3)> = other_soras(game)
        .filter(|r| r.fighter.vitals.hp > 0)
        .map(|r| (r.slot, Vec3::from_array(r.fighter.player.position)))
        .collect();
    if others.is_empty() {
        for a in actors.iter_mut() {
            turn_to(a, None);
        }
        return;
    }
    let standing: Vec<u8> = others.iter().map(|o| o.0).collect();
    let mut soras = others;
    if game.sora.vitals.hp > 0 {
        soras.push((u8::MAX, Vec3::from_array(game.sora.player.position)));
    }
    for a in actors.iter_mut() {
        let Some(battle) = a.battle.as_ref() else {
            a.chase_slot = None;
            continue;
        };
        // He is in a command of its, or its script holds him: it stays his.
        if let Some(who) = shared_commands::engaged(a, tick) {
            turn_to(a, who);
            continue;
        }
        if matches!(&battle.brain,
            super::enemy_battle::Brain::Script(s) if s.player_hook().is_some())
            && a.chase_slot.is_none_or(|slot| standing.contains(&slot))
        {
            continue;
        }
        let at = Vec3::from_array(battle.brain.position());
        let key = |slot: Option<u8>| slot.unwrap_or(u8::MAX);
        let far = |slot: u8| {
            soras
                .iter()
                .find(|(s, _)| *s == slot)
                .map(|(_, p)| p.distance(at))
        };
        let Some(&(near_slot, near_at)) = soras
            .iter()
            .min_by(|x, y| x.1.distance(at).total_cmp(&y.1.distance(at)))
        else {
            continue;
        };
        let now = far(key(a.chase_slot));
        let look = tick.wrapping_add(a.id) % LOOK_AGAIN == 0;
        let change = match now {
            None => true,
            Some(d) => {
                let boss = matches!(battle.assets.object_type, 3 | 12)
                    .then_some((a.chase_since, battle.reached));
                look && turns(boss, tick, d, near_at.distance(at))
            }
        };
        let to = (near_slot != u8::MAX).then_some(near_slot);
        if change && a.chase_slot != to {
            turn_to(a, to);
            a.chase_since = tick;
            if let Some(b) = a.battle.as_mut() {
                b.reached = None;
            }
            game.event(serde_json::json!({"event":"shared_enemy_chase","tick":tick,
                "actor":a.id,"slot":to,"distance":near_at.distance(at).round()}));
        }
    }
}

/// What a blow on an enemy looks and sounds like on the actor that is it here
/// (its id and where it stands): the ATKP sound and the victim's, the spark
/// (from this game's Keyblade or kit for a player's container) and the
/// victim's damage effect.
pub(super) fn strike_shown(
    k: &Struck,
    (id, at): (u64, Vec3),
    sound_at: &mut super::PlacedSounds,
    fx: &mut Vec<EffectRequest>,
) {
    let contact = at + Vec3::from_array(k.contact);
    if !k.zero {
        if k.hit_sound >= 0 {
            let (id, at) = super::object_sound(k.hit_sound as u32, at.to_array(), None);
            sound_at.push((id, "hit", at));
        }
        fx.push(EffectRequest::VictimSound {
            object: k.object,
            reaction: k.reaction,
            key: id,
        });
    }
    if k.effect != 0 {
        fx.push(EffectRequest::Hit {
            effect: k.effect,
            random: k.random,
            contact,
            direction: Vec3::from_array(k.direction),
            container: match k.container {
                1 => HitContainer::Second,
                2 => HitContainer::Own,
                _ => HitContainer::Weapon,
            },
            context: u64::from(k.context),
            zero: k.zero,
        });
    }
    if !k.zero && k.damage_effect != 0 {
        fx.push(EffectRequest::Damage {
            object: k.object,
            effect: k.damage_effect,
            at: contact,
        });
    }
}

/// A blow on one of the host's enemies, on the actor that draws it here: how
/// it looks and sounds, but for one this game landed itself (it showed it as
/// it landed), whose damage the mods hear now, unless this game worked it out
/// (`known`) and showed that too.
fn show_struck(game: &mut Game, k: &Struck, actor: &GalleryActor, me: u8, known: bool) {
    if k.by != Some(me) {
        strike_shown(
            k,
            (actor.id, actor.position),
            &mut game.sound_requests.sound_at,
            &mut game.fx_state.effect_queue,
        );
    }
    if k.damage >= 0 && !known {
        let contact = actor.position + Vec3::from_array(k.contact);
        super::debug_menu::overlay::note_damage(contact, k.damage, false);
        if k.by == Some(me) {
            crate::mods::code::note_hit(crate::mods::code::HitNote {
                damage: k.damage,
                target: actor.id as u32 as i32,
                attacker: code_mods::frame::event::who::SORA,
                at: contact.to_array(),
                guarded: false,
            });
        }
    }
}

/// Ticks an object an enemy's script made is remembered while the messages
/// leave it out.
const MADE_AWAY: u8 = 30;

/// A drawn enemy standing at `here` as this game's Sora's blows meet it.
fn drawn_fight(f: &mut shared_fight::DrawnFight, s: &Shown, here: Vec3) {
    let place = |at: [i16; 3]| here + Vec3::from_array(at.map(f32::from));
    let was = std::mem::take(&mut f.made).into_iter();
    f.made_away.extend(was.map(|w| (w.id, w.record, 0)));
    let was = &mut f.made_away;
    f.made.extend(s.made.iter().map(|m| {
        shared_fight::DrawnMade {
            id: m.id,
            at: place(m.at),
            yaw: m.yaw,
            gate: gate_of(m.gate, m.immune),
            spheres: m
                .shapes
                .iter()
                .map(|&(c, r)| (place(c), f32::from(r)))
                .collect(),
            // (What struck it already does not strike it again.)
            record: was.iter().position(|w| w.0 == m.id).map_or_else(
                || player::combat::HitRecord::new(false),
                |n| was.swap_remove(n).1,
            ),
        }
    }));
    was.retain_mut(|(.., away)| {
        *away += 1;
        *away <= MADE_AWAY
    });
    let on = |bit: u8| s.fight & bit != 0;
    f.host = s.id;
    f.object = s.object;
    f.class = (u32::from(on(fight::ENEMY)) * class_flag::ENEMY)
        | (u32::from(on(fight::ZAKO)) * class_flag::ZAKO);
    f.targetable = !s.body.is_empty();
    f.ally = on(fight::ALLY);
    f.battle = [on(fight::BATTLE), on(fight::BATTLE_NEAR)];
    f.gate = gate_of(s.fight, s.immune);
    f.shapes.clear();
    f.shapes
        .extend(s.body.iter().enumerate().map(|(ordinal, b)| WorldShape {
            ordinal,
            group: 0,
            centre: here + Vec3::from_array(b.offset.map(f32::from)),
            radius: f32::from(b.radius),
            height: f32::from(b.height),
            shape: b.kind,
            parts: b.parts,
            high: b.high,
        }));
}

/// The actor to draw an enemy with: its catalog row when it holds that
/// object here, else the first row that does with a model.
fn entry_for(gallery: &EnemyGallery, s: &Shown) -> Option<usize> {
    let rows = &gallery.catalog.entries;
    let usable = |e: &super::enemy_catalog::Entry| e.object_id == s.object && e.model_available;
    let at = usize::from(s.entry);
    if rows.get(at).is_some_and(usable) {
        return Some(at);
    }
    rows.iter().position(usable)
}

/// Takes every drawn enemy out, and with `own`, this game's own enemies.
fn clear(gallery: &mut EnemyGallery, own: bool) -> usize {
    let gone: Vec<u64> = gallery
        .actors
        .iter()
        .filter(|a| is_drawn(a) || (own && (a.battle.is_some() || a.made.is_some())))
        .map(|a| a.id)
        .collect();
    for &id in &gone {
        gallery.select(id);
        gallery.remove_selected();
    }
    gone.len()
}

/// This game shows another's enemies no more: the room is its own again. (If
/// it showed any: its own room's belts are not another's to stop.)
fn let_go(shared: &mut SharedEnemies, game: &mut Game, gallery: &mut EnemyGallery) {
    if !following() {
        return;
    }
    FOLLOWING.store(false, Ordering::Relaxed);
    let removed = clear(gallery, false);
    let (tick, quiet) = (game.tick, shared.quiet);
    game.event(
        serde_json::json!({"event":"shared_enemies_let_go","tick":tick,
        "removed":removed,"quiet":quiet}),
    );
    end_shown(shared, game, None);
    shared.leave_place();
    *shared = SharedEnemies::default();
    shared_fight::forget();
}

/// What the enemies shown made of this game's room and Sora ends with them:
/// all of them, or the one with that id.
fn end_shown(shared: &mut SharedEnemies, game: &mut Game, one: Option<u32>) {
    let left: Vec<_> = match one {
        Some(id) => shared.left_on.remove(&id).into_iter().collect(),
        None => {
            shared.cues.stop(game);
            shared.room = None;
            show_room(game, &RoomShows::default(), None);
            SHIELDED.store(false, Ordering::Relaxed);
            shared.left_on.drain().map(|(_, l)| l).collect()
        }
    };
    for (object, left) in left {
        super::boss::release(game, NO_ACTOR, object, left);
    }
}

/// A message, or some parts of one, his game sent on its tick `sent`, heard in
/// the room `here`. What the enemies left and the room's signals are taken
/// now, the rest is shown at its tick.
fn hear(
    shared: &mut SharedEnemies,
    game: &mut Game,
    gallery: &mut EnemyGallery,
    here: Option<(u8, u8)>,
    (me, sent): (u8, u32),
    m: Message,
) {
    let tick = game.tick;
    // Another player's game runs them now (or the same one, started again):
    // its ids, serials and ticks are its own.
    if shared.run != Some(m.run) {
        if shared.run.is_some() {
            let removed = clear(gallery, false);
            shared_fight::forget();
            end_shown(shared, game, None);
            game.event(serde_json::json!({"event":"shared_enemies_owner",
                "tick":tick,"removed":removed}));
        }
        shared_fight::follow(m.run);
        shared_mission::forget();
        // (Who fell in this room before still counts.)
        *shared = SharedEnemies {
            run: Some(m.run),
            place: shared.place,
            seen: std::mem::take(&mut shared.seen),
            down: std::mem::take(&mut shared.down),
            ..Default::default()
        };
    }
    if !following() {
        FOLLOWING.store(true, Ordering::Relaxed);
        let removed = clear(gallery, true);
        // What this game's own enemies left, took and asked is over.
        shared_rewards::forget();
        lock(&STRUCK).clear();
        lock(&REFUSED).clear();
        lock(&SIGNALS).clear();
        shared_commands::forget();
        game.event(serde_json::json!({"event":"shared_enemies_follow",
            "tick":tick,"removed":removed}));
    }
    let newest = shared.clock.newest();
    // (The parts of one tick come one after another: the clock counts one.)
    if newest != Some(sent.into()) && shared.clock.heard(sent.into()) {
        shared.leave_place();
    }
    shared.quiet = 0;
    shared.me = me;
    // (The EXP is his wherever he is. The rest is of the room, and is said for
    // a while: one on his way there takes it when he is in.)
    let there = here == Some(m.place);
    let of_him = |r: &&Reward| there || matches!(r.what, shared_rewards::What::Defeat { .. });
    for r in m.rewards.iter().filter(of_him) {
        if game.enemy.is_some() && first(REWARDS, r.serial) {
            super::enemy_battle_hits::take_reward(game, r);
        }
    }
    // (Late word of the room he left, or of it as it was before.)
    let late = newest.is_some_and(|n| u64::from(sent) < n && n - u64::from(sent) < RESTARTED);
    if late && (shared.place, shared.load) != (Some(m.place), Some(m.load)) {
        return;
    }
    if shared.place != Some(m.place) {
        shared.leave_place();
        shared.place = Some(m.place);
    }
    shared.heard_load(m.load);
    if let Some(now) = m.mission {
        shared_mission::hear(m.place, sent, now);
    }
    let of_room = m.signals.iter().filter(|_| there);
    let new = of_room.filter(|s| first(RAISED, s.serial));
    shared.signals.extend(new);
    shared.scale = (difficulty_of(m.scale.0), m.scale.1);
    shared.down.extend(m.fallen);
    let area_s = |s: &u16| *s != 0 && *s < SUMMONED;
    let serials = m.list.iter().map(|s| s.serial).filter(area_s);
    shared.seen.extend(serials);
    let mut w = shared.waiting.remove(&sent).unwrap_or_default();
    w.attacks.extend(m.attacks);
    let struck = m.struck.into_iter().filter(|k| first(HITS, k.serial));
    w.struck.extend(struck);
    w.room = m.room.or(w.room);
    let mine = m.refused.into_iter().filter(|(slot, _)| *slot == me);
    w.refused.extend(mine);
    let asks = m
        .asks
        .into_iter()
        .filter(|a| a.seat == me && first(ASKS, a.serial));
    w.asks.extend(asks);
    // (One part may come before the other. His serials go round.)
    w.asks.sort_by_key(|a| a.serial.wrapping_sub(m.run));
    shared.waiting.insert(sent, w);
    shared.cues.hear(m.run, sent, m.cues);
    shared.keep(sent, m.list, m.roster);
}

/// Before the enemies' tick: what the mods asked about the host's enemies,
/// then each drawn where this game's clock of his ticks has it.
pub fn follow(
    mut shared: ResMut<SharedEnemies>,
    mut game: ResMut<Game>,
    mut gallery: ResMut<EnemyGallery>,
    area: Option<Res<AreaRes>>,
) {
    let tick = game.tick;
    let room = area.as_ref().map(|a| (a.current.world, a.current.area));
    shared_commands::begin_move();
    shared.clock.begin();
    shared.quiet = shared.quiet.saturating_add(1);
    for ask in players::take_enemies() {
        match ask {
            EnemiesAsk::Show {
                me,
                tick: sent,
                bytes,
            } => {
                if let Some(m) = decode(&bytes) {
                    hear(&mut shared, &mut game, &mut gallery, room, (me, sent), m);
                }
            }
            EnemiesAsk::Hide => let_go(&mut shared, &mut game, &mut gallery),
        }
    }
    if !following() {
        return;
    }
    if shared.quiet > LET_GO {
        let_go(&mut shared, &mut game, &mut gallery);
        return;
    }
    // This game's own fighters do not fight here (one made before the host's
    // first message, a mod's or the debug menu's).
    clear_own(&mut gallery);
    let has_mission = area
        .as_ref()
        .is_some_and(|a| !a.current.state.setup.missions.is_empty());
    let play = shared.clock.play();
    // (His mission loads a few ticks after the room.)
    let loading = !game.mission_state.mission_tried && has_mission;
    let Some((here, play)) = room.filter(|_| shared.place == room).zip(play) else {
        shared_fight::forget();
        shared.waiting.clear();
        shared.signals.clear();
        end_shown(&mut shared, &mut game, None);
        if gallery.actors.iter().any(is_drawn) {
            clear(&mut gallery, false);
        }
        return;
    };
    let own = game.mission.as_ref().map_or(0, |m| m.share.key);
    let signals = take_signals(&mut shared.signals, (!loading).then_some(own));
    if !signals.is_empty() {
        hear_signals(&mut game, &signals);
    }
    // The gallery empties once it sees the new room: what is asked of it
    // before then is lost, and would be asked again only a second later.
    if !gallery.observed(here) {
        shared.asked.clear();
        shared.struck.clear();
        return;
    }
    shared.leave(play);
    let mut refused = Vec::new();
    for (late, mut w) in shared.due(play) {
        refused.extend(w.refused.into_iter().map(|(_, blow)| blow));
        shared.room = w.room.or(shared.room.take());
        if late > ATTACK_LATE {
            w.attacks.clear();
        }
        shared_fight::hear_attacks(shared.me, w.attacks, tick);
        let age = |age: u8| (u32::from(age) + late).min(255) as u8;
        let struck = w.struck.into_iter().map(|k| Struck {
            age: age(k.age),
            ..k
        });
        shared.struck.extend(struck);
        let asks = w.asks.into_iter().map(|a| Asked {
            age: age(a.age),
            ..a
        });
        shared.asks.extend(asks.map(|a| (tick, a)));
    }
    let room = RoomShows::now(shared.room.as_ref(), shared.quiet);
    let word = shared.room.is_some() && shared.quiet <= ROOM_QUIET;
    let own = area.as_ref().filter(|_| word);
    let own = own.map(|a| (room.groups, a.current.state.setup.bg_mask));
    show_room(&mut game, &room, own);
    let me = 1u8.checked_shl(shared.me.into()).unwrap_or(0);
    SHIELDED.store(room.shields & me != 0, Ordering::Relaxed);
    // Drawn enemies the host no longer has leave, and with them what their
    // scripts left on for this Sora. (His own can still be asked of him by one
    // whose actor is not made yet.)
    let left: Vec<u32> = shared
        .left_on
        .keys()
        .copied()
        .filter(|id| !shared.drawn.contains_key(id))
        .filter(|id| shared.asks.iter().all(|(_, a)| a.actor != *id))
        .collect();
    for id in left {
        end_shown(&mut shared, &mut game, Some(id));
    }
    let gone: Vec<u64> = gallery
        .actors
        .iter()
        .filter(|a| is_drawn(a))
        .filter(|a| {
            !shared
                .drawn
                .keys()
                .any(|&id| serial_of(id) == a.spawn_serial)
        })
        .map(|a| a.id)
        .collect();
    for id in gone {
        gallery.select(id);
        gallery.remove_selected();
    }
    let mut let_goes = Vec::new();
    let mut asked = std::mem::take(&mut shared.asked);
    asked.retain(|_, &mut at| tick < at + ASK_AGAIN);
    let mut solid = Vec::new();
    // This game's blows the running game has answered, and those of them whose
    // damage was worked out and shown here.
    let answered: Vec<u32> = shared
        .struck
        .iter()
        .filter(|k| k.by == Some(shared.me) && k.blow != 0)
        .map(|k| k.blow)
        .chain(refused)
        .collect();
    let mut known = Vec::new();
    let (me, scale) = (shared.me, shared.scale);
    let mut no_meshes = std::mem::take(&mut shared.no_meshes);
    for (&host_id, d) in &mut shared.drawn {
        let serial = serial_of(host_id);
        let Some(actor) = gallery.actors.iter().find(|a| a.spawn_serial == serial) else {
            // (Made as soon as it is heard of, for its time to be shown.)
            if !asked.contains_key(&serial)
                && let Some((_, s)) = d.newest()
                && let Some(entry) = entry_for(&gallery, s)
            {
                asked.insert(serial, tick);
                gallery.queue_spawn(entry, Vec3::from_array(s.at), s.yaw, serial);
            }
            continue;
        };
        let id = actor.id;
        let left = d.let_go;
        let Some(Placed {
            s,
            at,
            mut yaw,
            mut key,
            mut blend,
        }) = d.place(play)
        else {
            continue;
        };
        let shown = (f32::from(s.alpha) / 255., s.hidden);
        let mut choice = s.choice;
        // The motion's own serial; the ones this game's blows give are past
        // them.
        let mut motion = u64::from(s.motion);
        let eased = |n: u64| (n < FLINCH_BLEND).then(|| (n + 1) as f32 / (FLINCH_BLEND + 1) as f32);
        // (Out of a blow's motion it blends, as into it.)
        if let Some(t) = left.filter(|_| blend.is_none()) {
            blend = eased(tick.saturating_sub(t));
        }
        if !s.push.is_empty() {
            solid.push((id, push_body(s, at)));
        }
        // What this game's Sora may lock onto and strike, where it is drawn.
        if let Some(actor) = gallery.actors.iter_mut().find(|a| a.id == id) {
            let here = Vec3::from_array(at);
            let playing = (actor.motion_choice, actor.timeline());
            let kind = std::sync::Arc::clone(&actor.kind);
            let fight = actor.drawn_fight.get_or_insert_default();
            drawn_fight(fight, s, here);
            known.extend(fight.answer(&answered, tick));
            fight.taking = s.taking;
            fight.hp = (s.hp, s.max_hp);
            fight.scale = scale;
            if fight.motions.len() != kind.motions.len() {
                fight.motions = kind
                    .motions
                    .iter()
                    .map(|m| m.status.is_none().then_some(m.slot))
                    .collect();
            }
            fight.reactions = s
                .reactions
                .as_ref()
                .map(|r| shared_commands::Drawn::of(r, me, here))
                .unwrap_or_default();
            // This game's blows took what it had: it is down here, though its
            // game has yet to say so.
            let hp = fight.hp_left();
            let down = s.hp > 0 && s.max_hp > 0 && hp <= 0;
            if down {
                fight.targetable = false;
                fight.reactions = Default::default();
            }
            // It takes this game's blow in its motion from the tick it landed.
            if let Some(f) = fight.flinch.as_mut() {
                let row = usize::from(f.choice);
                let clip = playing.1.filter(|_| playing.0 == Some(row));
                let clip = clip.map_or((0., 60.), |t| (t.start, t.fps));
                match f.step(tick, (s.choice, key), clip) {
                    Some(at) => {
                        (choice, key, yaw) = (f.choice, at, f.yaw);
                        motion = FLINCH | f.tick;
                        blend = eased(tick.saturating_sub(f.tick));
                    }
                    None => {
                        let_goes.push(host_id);
                        blend = blend.or(eased(0));
                        fight.flinch = None;
                    }
                }
            }
            actor.drawn_lock = Some(DrawnLock {
                hp,
                max_hp: s.max_hp,
                shapes: s
                    .locks()
                    .iter()
                    .filter(|_| !down)
                    .map(|l| {
                        let offset = Vec3::from_array(l.offset.map(f32::from));
                        let shape = player::ptya::Target {
                            centre: (here + offset).to_array(),
                            radius: f32::from(l.radius),
                            height: f32::from(l.height),
                        };
                        (usize::from(l.key), shape)
                    })
                    .collect(),
            });
        }
        // It has turned with its motion's root there, as `turns_with_root` has
        // it. (In a blow's motion of this game's own it has not.)
        let turned = s.blend == NO_BLEND && motion & FLINCH == 0;
        if let Err(e) = gallery.pose_shown(
            id,
            (usize::from(choice), key),
            (motion, blend, turned),
            (Vec3::from_array(at), yaw),
            shown,
        ) && tick.is_multiple_of(120)
        {
            game.event(
                serde_json::json!({"event":"shared_enemy_unshown","tick":tick,
                "object":s.object,"choice":choice,"error":e}),
            );
        }
        if let Some(actor) = gallery.actors.iter().find(|a| a.id == id) {
            let start = actor.timeline().map_or(0., |t| t.start * 60. / t.fps);
            let held = super::bound_object::Held {
                motion: super::bound_object::MotionKey::Serial(motion),
                hidden: s.hidden,
                stopped: s.stopped,
                cut: s.cut,
            };
            let centres = s.centres.map(|c| Vec3::from_array(c.map(f32::from)));
            super::enemy_motion_fx::drawn(&mut game, actor, held, centres, key - start);
        }
        // Its own collision meshes stand and move with it.
        if let super::room_area::RoomWorld::Map(map) = &game.world {
            let Some(state) = s.solid else {
                if map.collider_id(id).is_some() {
                    map.clear_colliders(id);
                }
                continue;
            };
            let Some(actor) = gallery.actors.iter().find(|a| a.id == id) else {
                continue;
            };
            if map.collider_id(id).is_none() {
                if no_meshes.contains(&id) {
                    continue;
                }
                let Some(meshes) = super::enemy_prepare::meshes(
                    &gallery.source,
                    &gallery.catalog.entries[actor.entry].model_name,
                    if state.solid { SOLID_FLAG } else { 0 },
                ) else {
                    no_meshes.insert(id);
                    continue;
                };
                map.add_colliders(id, state.solid, meshes.meshes.clone());
                let (object, meshes) = (s.object, meshes.meshes.len());
                game.event(serde_json::json!({"event":"shared_enemy_solid","tick":tick,
                    "actor":id,"object":object,"meshes":meshes,"solid":state.solid}));
            }
            let super::room_area::RoomWorld::Map(map) = &game.world else {
                continue;
            };
            let bones = actor.drawn_bones();
            map.place_colliders(id, |bone| {
                super::enemy_combat::mesh_matrix(bone, &bones, actor.position, actor.yaw)
            });
            map.set_collider_state(id, (state.on, state.lets_off));
        }
    }
    for id in let_goes {
        if let Some(d) = shared.drawn.get_mut(&id) {
            d.let_go = Some(tick);
        }
    }
    shared.no_meshes = no_meshes;
    shared.asked = asked;
    let on = |id: u32| {
        let serial = serial_of(id);
        let actor = gallery.actors.iter().find(|a| a.spawn_serial == serial);
        actor.map(|a| a.id)
    };
    let load = |entry: u32| {
        let store = super::enemy_prepare::fx(&gallery.source)?;
        store.lock().ok()?.pax(entry)
    };
    shared.cues.play(&mut game, play, on, load);
    part_from(&mut game, solid);
    for k in std::mem::take(&mut shared.struck) {
        let serial = serial_of(k.id);
        if let Some(actor) = gallery.actors.iter().find(|a| a.spawn_serial == serial) {
            let known = k.blow != 0 && known.contains(&k.blow);
            if k.age > SHOW_LATE {
                continue;
            }
            show_struck(&mut game, &k, actor, shared.me, known);
        }
    }
    // What the enemies' scripts ask of this Sora, in their order.
    while let Some((heard, a)) = shared.asks.front() {
        let serial = serial_of(a.actor);
        let actor = gallery.actors.iter().find(|g| g.spawn_serial == serial);
        let id = match actor {
            Some(actor) => actor.id,
            None if tick < heard + ASK_WAIT => break,
            None => NO_ACTOR,
        };
        let Some((heard, a)) = shared.asks.pop_front() else {
            break;
        };
        // (Said again after a drop, some of it is no more for now.)
        let late = u64::from(a.age) + tick - heard;
        let motion = game.sora.player.motion_id(&game.clips);
        let caught = super::boss::capture_object(motion) == Some(a.object);
        let n = a.serial.wrapping_sub(shared.run.unwrap_or(0));
        let asks = if shared_commands::in_time(&a.ask, late, caught) {
            shared.order.newest(a.actor, n, a.ask.clone())
        } else {
            Vec::new()
        };
        game.event(
            serde_json::json!({"event":"shared_ask","tick":tick,"actor":id,
            "object":a.object,"late":late,"done":!asks.is_empty(),
            "ask":format!("{:?}", a.ask)}),
        );
        let left = shared.left_on.entry(a.actor).or_default();
        left.0 = a.object;
        asks.iter().for_each(|ask| left.1.note(ask));
        for ask in asks {
            let mut requested = [0.; 3];
            super::boss::answer(&mut game, id, a.object, ask, &mut requested);
            shared_commands::add_move(requested);
        }
    }
    // `KH2RW_TOUR_SHARED_TRACE=1`: where each other player's Sora and enemy is
    // shown, every tick, to measure how evenly they move.
    static TRACE: std::sync::LazyLock<bool> =
        std::sync::LazyLock::new(|| visual::env::is_set("KH2RW_TOUR_SHARED_TRACE"));
    if *TRACE {
        let actors = gallery.actors.iter().filter(|a| is_drawn(a));
        let actors: Vec<_> = actors
            .map(|a| (a.id, a.position.to_array(), a.frame))
            .collect();
        let soras: Vec<_> = other_soras(&game)
            .map(|r| (r.slot, r.fighter.player.position))
            .collect();
        game.event(
            serde_json::json!({"event":"shared_shown","tick":tick,"play":play,
            "newest":shared.clock.newest(),"delay":shared.clock.delay(),
            "enemies":actors,"soras":soras}),
        );
    }
    if tick.is_multiple_of(120) {
        let sora = Vec3::from_array(game.sora.player.position);
        let drawn: Vec<_> = gallery
            .actors
            .iter()
            .filter(|a| is_drawn(a))
            .map(|a| (a.id, a.position.distance(sora).round(), a.motion_choice))
            .collect();
        game.event(serde_json::json!({"event":"shared_enemies","tick":tick,
            "host":shared.drawn.len(),"drawn":drawn,"delay":shared.clock.delay(),
            "behind":shared.clock.newest().map(|n| n as f64 - play)}));
    }
}

/// The running game's signals reach this room's scripts and mission.
fn hear_signals(game: &mut Game, signals: &[Signal]) {
    for s in signals {
        if s.mission != 0
            && let Some(m) = game.mission.as_mut()
        {
            m.share.hear((s.code, s.arg));
        }
        game.world_signals.mission_signals.push((s.code, s.arg));
    }
    // FUN_1403aabe0 drops every reservation of its code: this game's scripts
    // reserved it on the same enemy, which would raise it again if this game
    // ran it next. (A player's own HP is his own.)
    if let Ok(mut team) = super::enemy_script::fighters_teamwork().lock() {
        team.reserved.retain(|r| {
            r.object == enemy::world::PLAYER_OBJECT || !signals.iter().any(|s| s.code == r.code)
        });
    }
}

/// `enemy_combat::object_meshes`' flag of an object whose meshes are walls and
/// floors.
const SOLID_FLAG: u16 = 0x40;
/// The serials of the motions this game's own blows give them.
const FLINCH: u64 = 1 << 32;
/// The id of an ask's actor that is not drawn here.
const NO_ACTOR: u64 = 0xfffe_ffff;

fn difficulty_of(n: u8) -> player::combat::Difficulty {
    use player::combat::Difficulty;
    match n {
        0 => Difficulty::Beginner,
        2 => Difficulty::Proud,
        3 => Difficulty::Critical,
        _ => Difficulty::Standard,
    }
}

/// A drawn enemy's side of the push, where it stands here.
fn push_body(s: &Shown, at: [f32; 3]) -> body_push::Body {
    let at = Vec3::from_array(at);
    body_push::Body {
        shapes: s
            .push
            .iter()
            .map(|b| body_push::Shape {
                kind: b.kind,
                centre: (at + Vec3::from_array(b.offset.map(f32::from))).to_array(),
                radius: b.radius.into(),
                height: b.height.into(),
            })
            .collect(),
        weight: s.weight,
        fixed: false,
    }
}

/// The drawn enemies push this game's Sora out of them by weight, as his own
/// room's do (`enemy_battle::tick`, FUN_14040ad70); the host's game moves the
/// enemies' part.
fn part_from(game: &mut Game, solid: Vec<(u64, body_push::Body)>) {
    if game.sora.player.dead() {
        return;
    }
    let tick = game.tick;
    for (id, mut enemy) in solid {
        if game.move_runner.held.contains(&id) {
            continue;
        }
        let mut sora = super::actor_push::sora(
            &game.target_state.sora_obj_shapes,
            game.sora_record.sora_weight,
            &game.sora.player,
            &game.clips,
        );
        let (_, back) = body_push::resolve(&mut sora, &mut enemy, [0.; 3]);
        if back != [0.; 3] {
            let p = &mut game.sora.player.position;
            p[0] -= back[0];
            p[2] -= back[2];
            game.event(
                serde_json::json!({"event":"body_push","tick":tick,"actor":id,
                "drawn":true,"back":back}),
            );
        }
    }
}

/// This game's own fighters leave while it shows the host's.
fn clear_own(gallery: &mut EnemyGallery) {
    let own: Vec<u64> = gallery
        .actors
        .iter()
        .filter(|a| !is_drawn(a) && (a.battle.is_some() || a.made.is_some()))
        .map(|a| a.id)
        .collect();
    for id in own {
        gallery.select(id);
        gallery.remove_selected();
    }
}

/// The systems, with the other players' (`other_players::add`).
pub fn add(app: &mut crate::host::PartApp) {
    app.init_resource::<SharedEnemies>().add_systems(
        FixedUpdate,
        (
            follow
                .after(super::other_players::take)
                .before(super::enemy_battle::tick),
            publish.after(super::enemy_gallery::tick),
        ),
    );
}

#[cfg(test)]
mod tests {
    use super::super::shared_fight::{Aimed, tests::aimed};
    use super::super::shared_rewards::tests::{prize, reward};
    use super::super::shared_taking::tests::taking;
    use super::*;

    fn one(id: u32) -> Shown {
        Shown {
            id,
            entry: 12,
            object: 0x2a,
            serial: 0x41,
            at: [1., -2., 3.5],
            yaw: 0.25,
            choice: 7,
            key: 12.5,
            motion: 3,
            blend: NO_BLEND,
            alpha: 255,
            hidden: false,
            stopped: false,
            cut: false,
            centres: [[0, 80, 0], [4, 150, -2]],
            hp: 120,
            max_hp: 300,
            lock: [
                Lock {
                    key: 0,
                    offset: [0, 90, -4],
                    radius: 60,
                    height: 120,
                },
                Lock {
                    key: 3,
                    offset: [-12, 150, 0],
                    radius: 25,
                    height: 0,
                },
                Lock::default(),
                Lock::default(),
            ],
            locks: 2,
            fight: fight::ENEMY | fight::NO_EFFECT,
            immune: 0b100,
            body: vec![
                Body {
                    kind: 1,
                    high: false,
                    parts: 0,
                    offset: [0, 40, 0],
                    radius: 50,
                    height: 90,
                },
                Body {
                    kind: 3,
                    high: true,
                    parts: 2,
                    offset: [-7, 160, 12],
                    radius: 30,
                    height: 30,
                },
            ],
            weight: 60.,
            push: vec![Body {
                kind: 0,
                high: false,
                parts: 0,
                offset: [0, 60, 0],
                radius: 40,
                height: 60,
            }],
            solid: None,
            taking: None,
            reactions: None,
            parts: [shared_left::WHOLE; shared_left::PARTS],
            made: vec![],
        }
    }

    fn carrier(id: u32) -> Made {
        Made {
            id,
            at: [40, 100, -30],
            yaw: 0.5,
            gate: fight::NO_EFFECT,
            immune: 0b100,
            shapes: vec![([40, 110, -30], 35), ([0, 90, 0], 20)],
        }
    }

    fn pull(x: f32) -> Option<enemy::world::Vacuum> {
        Some(enemy::world::Vacuum {
            position: [x, 0., -40., 1.],
            flags: 0,
            effective_range: 900.,
            at_18: [6., 1., 8.],
            at_24: 0.5,
            at_28: 100.,
            at_2c: 0.01,
        })
    }

    /// Its first part is broken and its last at half.
    fn worn() -> [u16; shared_left::PARTS] {
        let mut parts = [shared_left::WHOLE; shared_left::PARTS];
        (parts[0], parts[shared_left::PARTS - 1]) = (0, 0x7fff);
        parts
    }

    fn struck(serial: u32) -> Struck {
        Struck {
            serial,
            by: None,
            blow: 0,
            id: 9,
            contact: [3., 90., -4.],
            direction: [0., 0., 1.],
            effect: 12,
            random: 2,
            container: 1,
            context: 1,
            zero: false,
            hit_sound: 500_012,
            reaction: 1,
            damage_effect: 3,
            object: 0x2a,
            damage: 17,
            age: 4,
        }
    }

    fn message(list: Vec<Shown>, attacks: Vec<Aimed>, struck: Vec<Struck>) -> Message {
        Message {
            run: 0x1234_5678,
            place: (2, 4),
            load: 3,
            list,
            attacks,
            struck,
            rewards: vec![],
            fallen: vec![],
            signals: vec![],
            scale: (1, 0),
            asks: vec![],
            roster: None,
            cues: vec![],
            mission: None,
            room: None,
            refused: vec![],
        }
    }

    #[test]
    fn a_message_survives_its_bytes_and_refuses_bad_ones() {
        let reactions = Reactions {
            engaged: 2,
            offers: vec![Offer {
                command: 40,
                group: 1,
                offset: [0, 90, 10],
                radius: 200,
                height: 150,
                attack: Some(77),
            }],
            records: [None, Some(5), None, None, None, None, None, None],
            off: true,
        };
        let hidden = Shown {
            hidden: true,
            solid: Some(Solid {
                on: 0b101,
                lets_off: true,
                solid: false,
            }),
            taking: Some(taking()),
            reactions: Some(reactions.clone()),
            parts: worn(),
            made: vec![carrier(900), carrier(901)],
            ..one(6)
        };
        let unhurt = Struck {
            damage: -1,
            zero: true,
            by: Some(3),
            blow: 812,
            ..struck(11)
        };
        let mut m = message(
            vec![one(5), hidden],
            vec![aimed(7), aimed(8)],
            vec![struck(10), unhurt],
        );
        m.rewards = vec![reward(12, prize())];
        m.fallen = vec![3, 9];
        m.signals = vec![signal(20), signal(21)];
        m.mission = Some(MissionNow {
            key: 7,
            end: Some((9, enemy::world::MissionCall::DeadBoss(-1))),
        });
        m.room = Some(RoomShows {
            belt: [0., 0., 3.],
            uv_speed: 1.5,
            tint: [10, 0x80, 0xff],
            vacuums: vec![pull(200.)],
            groups: [1 << 40 | 2, 1],
            shields: 6,
        });
        m.refused = vec![(1, 812), (3, 9)];
        m.scale = (2, 7);
        m.asks = vec![ask(21), ask(22)];
        m.roster = Some(vec![5, 6, 30]);
        m.cues = vec![Cue {
            serial: 4,
            actor: 5,
            age: 1,
            say: shared_cues::Say::LoopEnd {
                handle: 9,
                units: 10,
            },
        }];
        let b = encode(&m);
        assert_eq!(decode(&b), Some(m.clone()));
        assert_eq!(decode(&b[..b.len() - 1]), None);
        let nan = Shown {
            key: f32::NAN,
            ..one(1)
        };
        assert_eq!(decode(&encode(&message(vec![nan], vec![], vec![]))), None);
        let endless = Aimed {
            yaw: f32::INFINITY,
            ..aimed(1)
        };
        assert_eq!(
            decode(&encode(&message(vec![], vec![endless], vec![]))),
            None
        );
        let nowhere = Struck {
            container: 7,
            ..struck(1)
        };
        assert_eq!(
            decode(&encode(&message(vec![], vec![], vec![nowhere]))),
            None
        );
        let wrong = |m: Message| assert_eq!(decode(&encode(&m)), None);
        wrong(Message {
            room: Some(RoomShows {
                belt: [f32::NAN, 0., 0.],
                ..Default::default()
            }),
            ..message(vec![], vec![], vec![])
        });
        let solid = Made {
            gate: fight::ENEMY,
            ..carrier(1)
        };
        let of = Shown {
            made: vec![solid],
            ..one(1)
        };
        wrong(message(vec![of], vec![], vec![]));
        let unlockable = Shown {
            locks: 0,
            lock: [Lock::default(); MAX_LOCKS],
            ..one(2)
        };
        let m = message(vec![unlockable], vec![], vec![]);
        assert_eq!(decode(&encode(&m)), Some(m));
        let mut b = encode(&message(vec![one(3)], vec![], vec![]));
        // (After the part's own bytes and the enemy's tag.)
        b[15 + HEAD] = MAX_LOCKS as u8 + 1;
        assert_eq!(decode(&b), None);
        let empty = message(vec![], vec![], vec![]);
        assert_eq!(decode(&encode(&empty)), Some(empty));
        // A full message fits: the attacks past their share are dropped, and
        // the body shapes past the room left, as many from each enemy; the
        // push shapes go before any of those.
        let mut full = message(
            (0..MAX as u32)
                .map(|id| Shown {
                    locks: MAX_LOCKS as u8,
                    body: vec![one(id).body[0]; MAX_BODY],
                    taking: Some(taking()),
                    parts: if id == 0 { worn() } else { one(id).parts },
                    made: if id == 0 {
                        vec![carrier(9); 20]
                    } else {
                        vec![]
                    },
                    ..one(id)
                })
                .collect(),
            (0..60).map(aimed).collect(),
            (0..MAX_STRUCK as u32).map(struck).collect(),
        );
        full.rewards = (0..shared_rewards::MAX as u32)
            .map(|n| reward(n, prize()))
            .collect();
        full.fallen = (0..MAX_FALLEN as u16).collect();
        full.signals = (0..MAX_SIGNALS as u32).map(signal).collect();
        full.asks = (0..64).map(ask).collect();
        full.roster = Some((0..64).collect());
        full.room = Some(RoomShows {
            belt: [1.; 3],
            uv_speed: 2.,
            tint: [1; 3],
            vacuums: vec![pull(1.); MAX_PULLS],
            groups: [u64::MAX; 2],
            shields: u8::MAX,
        });
        full.refused = vec![(1, 2); MAX_REFUSED];
        let b = encode(&full);
        assert!(b.len() <= players::ENEMY_BYTES);
        let back = decode(&b).unwrap();
        let each = back.list[0].body.len();
        assert!((1..MAX_BODY).contains(&each));
        for (sent, s) in full.list.iter().zip(&back.list) {
            let kept = Shown {
                body: sent.body[..each].to_vec(),
                push: s.push.clone(),
                taking: s.taking,
                made: s.made.clone(),
                ..sent.clone()
            };
            assert_eq!(*s, kept);
        }
        assert!(back.asks.len() >= 10);
        assert_eq!(back.asks, full.asks[..back.asks.len()]);
        assert_eq!((back.fallen, back.signals), (full.fallen, full.signals));
        assert!(back.attacks.len() >= 8);
        assert_eq!(back.attacks, full.attacks[..back.attacks.len()]);
        assert_eq!(back.struck, full.struck);
        assert_eq!(back.rewards, full.rewards);
        assert_eq!(back.roster, full.roster);
        assert_eq!((back.room, back.refused), (full.room, full.refused));
    }

    /// The room's push and tint: as he hears of them, pulled from where he
    /// stands, over when they are said to be or nothing is heard any more.
    #[test]
    fn a_room_s_push_is_the_guest_s_own_and_ends() {
        let idle = item(item::ROOM, |w| RoomShows::default().put(w));
        assert_eq!(idle.len(), 2, "next to nothing in a room without one");
        let sent = RoomShows {
            vacuums: vec![None, pull(300.)],
            ..Default::default()
        };
        let mut m = message(vec![], vec![], vec![]);
        m.room = Some(sent.clone());
        let heard = decode(&encode(&m)).and_then(|m| m.room).expect("read");
        let pull = |room: &RoomShows, at| enemy::world::vacuum_pull(&room.vacuums, at, 0, 100., 1.);
        let (left, right) = ([0., 50., -40.], [600., 50., -40.]);
        assert_eq!(pull(&heard, left), pull(&sent, left));
        assert!(pull(&heard, left)[0] > 0. && pull(&heard, right)[0] < 0.);
        assert_eq!(RoomShows::now(Some(&heard), ROOM_QUIET), heard);
        assert_eq!(
            RoomShows::now(Some(&heard), ROOM_QUIET + 1),
            RoomShows::default()
        );
        assert_eq!(RoomShows::now(None, 0), RoomShows::default());
    }

    /// Who fights on Sora's side is no more struck in a guest's game than in
    /// the host's.
    #[test]
    fn an_ally_of_the_battle_is_one_in_a_guest_s_game() {
        use super::super::enemy_battle_hits::sora_spares;
        assert_eq!(
            [0, 1, 2, 3, 4].map(sora_spares),
            [true, true, false, false, false]
        );
        let mut f = shared_fight::DrawnFight::default();
        for (bits, ally) in [(fight::ALLY | fight::BATTLE, true), (fight::ENEMY, false)] {
            let s = Shown {
                fight: bits,
                ..one(1)
            };
            let back = decode(&encode(&message(vec![s], vec![], vec![]))).expect("read");
            drawn_fight(&mut f, &back.list[0], Vec3::ZERO);
            assert_eq!(f.ally, ally);
        }
    }

    /// An object an enemy's script made keeps what struck it as it flies on,
    /// and is gone with its game's word of it.
    #[test]
    fn a_drawn_enemy_s_made_objects_keep_their_records() {
        let with = |made: Vec<Made>| Shown { made, ..one(1) };
        let moved = Made {
            at: [60, 100, -30],
            shapes: vec![([60, 110, -30], 35)],
            ..carrier(900)
        };
        let mut f = shared_fight::DrawnFight::default();
        drawn_fight(&mut f, &with(vec![carrier(900), carrier(901)]), Vec3::X);
        assert_eq!(f.made[0].at, Vec3::new(41., 100., -30.));
        assert_eq!(f.made[0].spheres[1], (Vec3::new(1., 90., 0.), 20.));
        assert!(f.made[0].gate.no_damage_effect && !f.made[0].gate.ignores);
        assert!(f.made[0].gate.zero(2) && !f.made[0].gate.zero(1));
        f.made[0].record.hit(5, 0, false, |_| (0, 10));
        assert!(f.made[0].record.has(5));
        drawn_fight(&mut f, &with(vec![carrier(902), moved]), Vec3::X);
        assert!(f.made[1].record.has(5) && !f.made[0].record.has(5));
        assert_eq!(f.made[1].spheres[0].0, Vec3::new(61., 110., -30.));
        drawn_fight(&mut f, &with(vec![]), Vec3::X);
        assert!(f.made.is_empty());
        // (Left out of a full room's message, and in it again; or long gone.)
        drawn_fight(&mut f, &with(vec![carrier(900)]), Vec3::X);
        assert!(f.made[0].record.has(5));
        for _ in 0..=MADE_AWAY {
            drawn_fight(&mut f, &with(vec![]), Vec3::X);
        }
        assert!(f.made_away.is_empty());
        drawn_fight(&mut f, &with(vec![carrier(900)]), Vec3::X);
        assert!(!f.made[0].record.has(5));
    }

    fn ask(serial: u32) -> Asked {
        Asked {
            serial,
            age: 2,
            seat: 1,
            actor: 6,
            object: 0x2a,
            ask: shared_commands::Ask::Capture {
                object: 0x2a,
                slots: vec![(253, 0.)],
                then: vec![],
            },
        }
    }

    fn signal(serial: u32) -> Signal {
        Signal {
            serial,
            code: 5,
            arg: -1,
            mission: serial % 2 * 7,
        }
    }

    /// Everything the boss's fall raises reaches the others through a second
    /// in which nothing does, and each takes it once.
    #[test]
    fn signals_outlast_a_drop_and_are_taken_once() {
        let mut q: Queue<Signal> = VecDeque::new();
        (0..40).for_each(|n| push(&mut q, Said::new(100, signal(0x4000_0000 + n))));
        let mut heard = Vec::new();
        for tick in 100..200 {
            let now = shared_said::due(&mut q, tick, MAX_SIGNALS, SAID_FOR);
            if !(101..161).contains(&tick) {
                let new = now.iter().filter(|(_, s)| first(RAISED, s.serial));
                heard.extend(new.map(|(_, s)| *s));
            }
        }
        heard.sort_by_key(|s| s.serial);
        assert_eq!(
            heard,
            (0..40).map(|n| signal(0x4000_0000 + n)).collect::<Vec<_>>()
        );
    }

    #[test]
    fn signals_wait_for_the_room_s_mission_and_another_s_are_passed_over() {
        let mut heard: Vec<Signal> = (0..4).map(signal).collect();
        assert!(take_signals(&mut heard, None).is_empty());
        assert_eq!(heard.len(), 4, "his mission is not loaded yet");
        let of = |heard: &[Signal], mission| -> Vec<u32> {
            let all = take_signals(&mut heard.to_vec(), Some(mission));
            all.iter().map(|s| s.serial).collect()
        };
        assert_eq!(of(&heard, 7), [0, 1, 2, 3]);
        assert_eq!(of(&heard, 8), [0, 2], "the enemies' own");
        assert_eq!(of(&heard, 0), [0, 2], "a room without one");
    }

    /// In the fullest room every attack is told before it is forgotten, and
    /// one longer than the share is when it is its turn.
    #[test]
    fn attacks_take_turns_in_their_share() {
        let all: Vec<Aimed> = (0..40).map(aimed).collect();
        let (items, went) = attacks_in(ATTACK_LEAST, &all);
        let len: usize = items.iter().map(Vec::len).sum();
        assert!(len <= ATTACK_LEAST && went.len() == items.len());
        // (`shared_fight`: told each is `ATTACK_KEPT` 30 ticks apart at most.)
        assert!(all.len().div_ceil(went.len()) <= 10);
        let long = Aimed {
            shapes: (0..16)
                .flat_map(|_| aimed(1).shapes)
                .map(|s| shared_fight::Reach {
                    before: Some([1.; 3]),
                    ..s
                })
                .collect(),
            ..aimed(90)
        };
        let (items, went) = attacks_in(ATTACK_LEAST, &[long.clone(), aimed(1)]);
        assert!(items[0].len() <= ATTACK_BYTES);
        assert_eq!(went[0].1, 90);
        let (_, went) = attacks_in(ATTACK_LEAST, &[aimed(1), long]);
        if items[0].len() > ATTACK_LEAST {
            assert_eq!(went.len(), 1);
        }
    }

    /// In the fullest room, all of them worn, every enemy is told of with what
    /// it has lost: without that it would stand whole again.
    #[test]
    fn worn_parts_are_told_in_the_fullest_room() {
        let parts = [7; shared_left::PARTS];
        let all = (0..MAX as u32).map(|id| Shown {
            locks: MAX_LOCKS as u8,
            body: vec![one(id).body[0]; MAX_BODY],
            taking: Some(taking()),
            made: vec![carrier(9); 20],
            parts,
            ..one(id)
        });
        let mut m = message(
            all.collect(),
            (0..60).map(aimed).collect(),
            (0..MAX_STRUCK as u32).map(struck).collect(),
        );
        m.rewards = (0..shared_rewards::MAX as u32)
            .map(|n| reward(n, prize()))
            .collect();
        m.fallen = (0..MAX_FALLEN as u16).collect();
        m.signals = (0..MAX_SIGNALS as u32).map(signal).collect();
        m.asks = (0..64).map(ask).collect();
        m.roster = Some((0..64).collect());
        m.refused = vec![(1, 2); MAX_REFUSED];
        let b = encode(&m);
        assert!(b.len() <= players::ENEMY_BYTES, "{}", b.len());
        let back = decode(&b).expect("read");
        assert_eq!(back.list.len(), MAX);
        assert!(back.list.iter().all(|s| s.parts == parts));
        assert!(back.attacks.len() >= 8);
    }

    /// Numbers no game has: no HP below none, and no belt or pull that sends
    /// this Sora out of the world.
    #[test]
    fn made_up_numbers_are_held_in() {
        let mut m = message(
            vec![Shown {
                hp: -5,
                max_hp: i32::MIN,
                ..one(1)
            }],
            vec![],
            vec![],
        );
        m.room = Some(RoomShows {
            belt: [0., 1e30, 0.],
            ..Default::default()
        });
        let back = decode(&encode(&m)).expect("read");
        assert_eq!((back.list[0].hp, back.list[0].max_hp), (0, 0));
        let mut f = shared_fight::DrawnFight {
            hp: (i32::MIN, i32::MAX),
            ..Default::default()
        };
        let own = shared_fight::Unanswered {
            blow: 1,
            tick: 1,
            damage: i32::MAX,
            pool: 0,
        };
        f.unanswered = vec![own; 3];
        assert_eq!(f.hp_left(), 0);
        f.hp = (5, i32::MIN);
        assert_eq!(f.hp_left(), 5);
        assert_eq!(back.room.expect("a room").belt, [0.; 3]);
    }

    /// The parts of a message as they go out.
    fn parts(mut b: &[u8]) -> Vec<&[u8]> {
        let mut out = vec![];
        while !b.is_empty() {
            let n = 2 + usize::from(u16::from_le_bytes([b[0], b[1]]));
            out.push(&b[..n]);
            b = &b[n..];
        }
        out
    }

    /// Each part fits a packet and says what it has without the others: an
    /// enemy whose part is lost is not one that is gone.
    #[test]
    fn a_part_is_of_use_without_the_others() {
        let n = MAX as u32;
        let mut m = message((0..n).map(one).collect(), vec![aimed(7)], vec![struck(10)]);
        m.roster = Some((0..n as u16).collect());
        let b = encode(&m);
        let sent = parts(&b);
        assert!(sent.len() >= 3);
        assert!(sent.iter().all(|p| p.len() <= PART), "each in a packet");
        let mut ids: Vec<u32> = vec![];
        let mut shared = SharedEnemies::default();
        for (n, p) in sent.iter().enumerate() {
            let one = decode(p).expect("read alone");
            assert_eq!((one.run, one.place, one.load), (m.run, m.place, m.load));
            ids.extend(one.list.iter().map(|s| s.id));
            shared.keep(10, one.list.clone(), one.roster.clone());
            // (The second part of the next one does not come.)
            if n != 1 {
                shared.keep(11, one.list, one.roster);
            }
        }
        ids.sort_unstable();
        assert_eq!(ids, (0..n).collect::<Vec<_>>());
        shared.leave(11.5);
        assert_eq!(shared.drawn.len(), MAX);
        // Two of them leave the room, by a later message; a late one that
        // still has them does not bring them back.
        shared.keep(13, vec![], Some((2..n as u16).collect()));
        shared.leave(12.9);
        assert_eq!(shared.drawn.len(), MAX, "not before it is shown");
        shared.leave(13.);
        assert_eq!(shared.drawn.len(), MAX - 2);
        shared.keep(12, vec![one(0)], None);
        assert_eq!(shared.drawn.len(), MAX - 2);
    }

    /// Between two showings it is between them, a late one fills in, one that
    /// does not come leaves it going on a little; its motion does not go back.
    #[test]
    fn a_drawn_enemy_goes_from_showing_to_showing() {
        let walk = |t: u32| Shown {
            at: [t as f32 * 4., 0., 0.],
            key: t as f32,
            yaw: 0.,
            ..one(1)
        };
        let mut d = Drawn::default();
        d.hear(10, walk(10));
        d.hear(13, walk(13));
        assert!(d.place(9.).is_none(), "not there yet");
        let mut was = 0.;
        for n in 0..12 {
            if n == 2 {
                d.hear(11, walk(11));
            }
            let play = 10. + f64::from(n) * 0.5;
            let p = d.place(play).expect("there");
            assert!(
                (p.at[0] - play as f32 * 4.).abs() < 0.01,
                "{play}: {:?}",
                p.at
            );
            assert!((p.key - play as f32).abs() < 0.01);
            was = p.key;
        }
        // Another motion is not mixed with this one's key, and nothing glides
        // to another place in the room.
        let jump = Shown {
            motion: 4,
            key: 0.,
            blend: 0,
            at: [4000., 0., 0.],
            ..one(1)
        };
        d.hear(17, jump);
        let p = d.place(16.).expect("there");
        assert!(p.at[0] < 80. && p.key >= was);
        let p = d.place(17.).expect("there");
        assert_eq!((p.key, p.blend), (0., Some(0.)));
        assert!(p.at[0] > 3900.);
    }

    /// Those near a player or doing something new go every tick, the rest
    /// every other, and none is left out for long in a full room.
    #[test]
    fn a_far_enemy_is_told_of_less_often() {
        let far = |id: u32| Shown {
            at: [9000., 0., 0.],
            ..one(id)
        };
        let soras = [Vec3::ZERO];
        let mut told = HashMap::new();
        let mut tell = |all: Vec<Shown>, tick| -> Vec<u32> {
            let list = to_tell(all, &mut told, &soras, tick);
            list.iter().map(|s| s.id).collect()
        };
        assert_eq!(tell(vec![one(1), far(2)], 100), [1, 2]);
        assert_eq!(tell(vec![one(1), far(2)], 101), [1]);
        let struck = Shown { hp: 1, ..far(2) };
        assert_eq!(tell(vec![one(1), far(2)], 102), [1, 2]);
        assert_eq!(tell(vec![one(1), struck.clone()], 103), [1, 2]);
        // (A part of it worn is something new.)
        let worn = Shown {
            parts: worn(),
            ..struck
        };
        assert_eq!(tell(vec![one(1), worn], 104), [1, 2]);
        let mut seen: Vec<u32> = [105, 106, 107]
            .into_iter()
            .flat_map(|t| tell((10..70).map(one).collect(), t))
            .collect();
        seen.sort_unstable();
        seen.dedup();
        assert_eq!(seen, (10..70).collect::<Vec<_>>());
    }

    /// An enemy between two players does not turn from one to the other, and
    /// a boss stays with the one it chose, and with one it struck.
    #[test]
    fn an_enemy_does_not_turn_for_a_step() {
        assert!(!turns(None, 60, 500., 300.));
        assert!(turns(None, 60, 700., 300.));
        assert!(!turns(Some((0, None)), 60, 700., 300.));
        assert!(turns(Some((0, None)), 240, 700., 300.));
        assert!(!turns(Some((0, Some(200))), 300, 700., 300.));
        assert!(turns(Some((0, Some(200))), 360, 700., 300.));
    }

    /// A Sora who walks into a drawn enemy is put back out of it by his share
    /// of the weight, the same as the host's is.
    #[test]
    fn a_drawn_enemy_pushes_by_weight() {
        let sora = |x: f32| body_push::Body {
            shapes: vec![body_push::Shape {
                kind: 0,
                centre: [x, 60., 0.],
                radius: 20.,
                height: 60.,
            }],
            weight: 60.,
            fixed: false,
        };
        let mut enemy = push_body(&one(1), [100., 0., 0.]);
        assert_eq!(enemy.shapes[0].centre, [100., 60., 0.]);
        let (moved, back) = body_push::resolve(&mut sora(70.), &mut enemy, [0.; 3]);
        assert!(back[0] > 0. && moved[0] > 0.);
        assert!((back[0] - moved[0]).abs() < 1e-3, "equal weights share it");
        let mut enemy = push_body(&one(1), [100., 0., 0.]);
        let (_, back) = body_push::resolve(&mut sora(20.), &mut enemy, [0.; 3]);
        assert_eq!(back, [0.; 3]);
    }

    /// The game that takes a room over leaves out those that fell in it.
    #[test]
    fn the_fallen_of_a_room_are_kept_for_the_next_game() {
        let with = |id: u32, serial: u16, hp: i32| {
            let s = Shown {
                serial,
                hp,
                parts: worn(),
                ..one(id)
            };
            let mut d = Drawn::default();
            d.hear(1, s);
            (id, d)
        };
        let mut shared = SharedEnemies {
            place: Some((3, 2)),
            // (13 left on its feet.)
            seen: HashSet::from([10, 11, 12, 13]),
            // (14 fell before this game came; 10 did once, and stands again.)
            down: HashSet::from([10, 12, 14]),
            drawn: HashMap::from([with(1, 10, 50), with(2, 11, 0)]),
            ..Default::default()
        };
        shared.leave_place();
        // (Nothing seen since: what was kept stays.)
        shared.leave_place();
        let left = shared_left::take((3, 2));
        assert_eq!(left.fallen, [11, 12, 13, 14]);
        assert_eq!(left.beaten, [11, 12, 14]);
        let dying: Vec<u16> = left.dying.iter().map(|s| s.serial).collect();
        assert_eq!(dying, [11], "its death is not over");
        let [up] = left.standing[..] else {
            panic!("one stands");
        };
        assert_eq!((up.serial, up.hp, up.max_hp), (10, 50, 300));
        assert_eq!((up.at, up.yaw), ([1., -2., 3.5], 0.25));
        assert_eq!(up.parts, worn());
        assert_eq!(shared_left::take((3, 2)), shared_left::Left::default());
    }

    /// What the scripts show and hide of the map, as the host's game says it.
    #[test]
    fn the_map_s_groups_follow_the_host_s_word_both_ways() {
        let orders = |had, now| group_orders(had, now, 0b0101).collect::<Vec<_>>();
        // One shown, one hidden; the same word again orders nothing.
        assert_eq!(orders([0; 2], [2, 1]), [(0, false), (1, true)]);
        assert_eq!(orders([2, 1], [2, 1]), []);
        // One turned the other way.
        assert_eq!(orders([2, 0], [0, 2]), [(1, false)]);
        // The fight tried again: both are as the room has them.
        assert_eq!(orders([2, 1], [0; 2]), [(0, true), (1, false)]);
        assert_eq!(orders([1 << 63, 0], [0; 2]), [(63, false)]);
    }

    /// The game that runs the room loads it again (a fight tried again): who
    /// fell in it before stands in it anew.
    #[test]
    fn a_room_loaded_again_forgets_who_fell() {
        let mut shared = SharedEnemies {
            place: Some((3, 9)),
            seen: HashSet::from([10, 11]),
            down: HashSet::from([11]),
            ..Default::default()
        };
        shared.heard_load(4);
        shared.heard_load(4);
        assert_eq!((shared.seen.len(), shared.down.len()), (2, 1));
        shared.heard_load(5);
        assert!(shared.seen.is_empty() && shared.down.is_empty());
        shared.leave_place();
        assert_eq!(shared_left::take((3, 9)), shared_left::Left::default());
    }

    #[test]
    fn a_drawn_enemy_s_serial_is_its_own_range() {
        assert_eq!(serial_of(5) & 0xf000, SERIAL);
        assert_eq!(serial_of(0x1005), serial_of(5));
        assert_ne!(serial_of(5), serial_of(6));
    }
}

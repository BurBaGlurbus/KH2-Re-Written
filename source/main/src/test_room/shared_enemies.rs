//! Party mode's one set of enemies (host API 1.7 `players`): the host's game
//! runs the room's enemies and hands them to its mod as bytes
//! (`enemies_state`); a guest's game, handed them back (`enemies_show`),
//! places none of its own and draws the host's where his newest message puts
//! them, in their motion at its frame, with no AI here (Kingdom Hearts:
//! Connected's `split_arena::replica`, KHC-066). Their fights are the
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
use super::shared_rewards::{self, Reward};
use super::{duel_hits, shared_fight};
use bevy::prelude::*;
use code_mods::players::{self, EnemiesAsk};
use enemy::sysobj::class_flag;
use player::body_push;
use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

/// Bumped when the bytes change shape.
pub(super) const FORMAT: u8 = 7;
/// Enemies a message holds at most (the gallery holds 32 actors).
pub const MAX: usize = 32;
/// Bytes of one enemy, before its lock and body shapes.
const ONE: usize = HEAD + 3 + 5;
/// The part of it before the lock shapes; its fight bits follow them, and the
/// count and weight of its push shapes its body shapes.
const HEAD: usize = 45;
/// Lock shapes one enemy carries at most, and the bytes of one.
pub const MAX_LOCKS: usize = 4;
const ONE_LOCK: usize = 11;
/// Body shapes one enemy carries at most, and the bytes of one.
const MAX_BODY: usize = 32;
const ONE_BODY: usize = 12;
/// Push shapes one enemy carries at most (as long as a body shape).
const MAX_PUSH: usize = 8;
/// Bytes of a message its enemies' attacks on the guests take at most.
const ATTACK_BYTES: usize = 2048;
/// Hits on the enemies a message holds at most, and the bytes of one.
pub const MAX_STRUCK: usize = 24;
const ONE_STRUCK: usize = 52;
/// Serials of hits and rewards remembered, more than are sent again at once.
const TAKEN: usize = 1024;
/// Host ticks a hit on an enemy is sent again for (a message may be lost
/// or passed over for a newer one; the guest takes each once).
const HIT_RESENT: u64 = 12;
/// Spawn serials of the drawn enemies: a range of their own past the
/// area's (KHC's halves took 0xd000, the scripts' summons take 0xf000).
const SERIAL: u16 = 0xe000;
/// The serials below are the area's spawn records'.
const SUMMONED: u16 = 0xd000;
/// Field ticks with no message from the host before this game places its
/// own enemies again (the host left or the mod stopped).
const LET_GO: u32 = 300;
/// Ticks one message is carried forward at most while the next is late.
const CARRY: f32 = 6.;
/// Ticks a drawn enemy's summon is asked again after.
const ASK_AGAIN: u64 = 60;

static FOLLOWING: AtomicBool = AtomicBool::new(false);
/// The hits on the host's enemies lately, by its tick.
static STRUCK: Mutex<VecDeque<(u64, Struck)>> = Mutex::new(VecDeque::new());

/// The spawn serials of the enemies another player's game ran that have
/// fallen, and the room: this game places those no more when it takes over.
static FALLEN: Mutex<Option<Fallen>> = Mutex::new(None);
type Fallen = ((u8, u8), Vec<u16>);

/// The enemies of `place` that fell while another player's game ran them.
pub fn take_fallen(place: (u8, u8)) -> Vec<u16> {
    let kept = FALLEN.lock().unwrap_or_else(|e| e.into_inner()).take();
    kept.filter(|(p, _)| *p == place)
        .map_or_else(Vec::new, |(_, v)| v)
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
    /// Its alpha (0 to 255) and whether it is hidden.
    pub alpha: u8,
    pub hidden: bool,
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
}

/// [`Shown::fight`]'s bits: `HitGate`'s three, its class's ENEMY and ZAKO
/// (the Drive a hit on it gives), and how it holds the battle state.
mod fight {
    pub const IGNORES: u8 = 1;
    pub const INVULNERABLE: u8 = 2;
    pub const NO_EFFECT: u8 = 4;
    pub const ENEMY: u8 = 8;
    pub const ZAKO: u8 = 16;
    /// It holds the battle state from anywhere, or while a Sora is near.
    pub const BATTLE: u8 = 32;
    pub const BATTLE_NEAR: u8 = 64;
    pub const ALL: u8 = 127;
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
}

/// One message: the host's room, its enemies, their attacks on the guests, the
/// hits on them and what they left.
#[derive(Clone, Debug, PartialEq)]
pub struct Message {
    /// Whose enemies these are (`shared_fight::run` of the game that runs
    /// them): ids and serials are its own.
    pub run: u32,
    pub place: (u8, u8),
    pub list: Vec<Shown>,
    pub attacks: Vec<shared_fight::Aimed>,
    pub struck: Vec<Struck>,
    pub rewards: Vec<Reward>,
}

/// No player's slot (`Struck::by`).
const NOBODY: u8 = u8::MAX;

pub fn encode(m: &Message) -> Vec<u8> {
    let list = &m.list[..m.list.len().min(MAX)];
    let struck = &m.struck[..m.struck.len().min(MAX_STRUCK)];
    // The attacks as they fit their share, the newest first.
    let mut attacks = duel_hits::Writer::default();
    let mut attacks_n = 0u8;
    for a in &m.attacks {
        let mut one = duel_hits::Writer::default();
        a.put(&mut one);
        if attacks.len() + one.len() <= ATTACK_BYTES && attacks_n < u8::MAX {
            attacks.append(one);
            attacks_n += 1;
        }
    }
    let attacks = attacks.into_bytes();
    let mut rewards = duel_hits::Writer::default();
    let rewards_n = m.rewards.len().min(shared_rewards::MAX);
    for r in &m.rewards[..rewards_n] {
        r.put(&mut rewards);
    }
    let rewards = rewards.into_bytes();
    // The lock shapes take what room the rest leaves, enemy by enemy, then
    // the body shapes, shared out so that no enemy is left without any while
    // another has many, then the push shapes.
    let fixed = 11 + list.len() * ONE + attacks.len() + struck.len() * ONE_STRUCK + rewards.len();
    let left = players::ENEMY_BYTES.saturating_sub(fixed);
    let locks_all: usize = list.iter().map(|s| s.locks().len()).sum();
    let mut room = left / ONE_LOCK;
    let body_room = left.saturating_sub(locks_all * ONE_LOCK) / ONE_BODY;
    let bodies = |each: usize| -> usize { list.iter().map(|s| s.body.len().min(each)).sum() };
    let each = (0..=MAX_BODY)
        .rev()
        .find(|&n| bodies(n) <= body_room)
        .unwrap_or(0);
    let mut push_room = body_room - bodies(each);
    let mut w = Vec::with_capacity(players::ENEMY_BYTES);
    w.push(FORMAT);
    w.extend(m.run.to_le_bytes());
    w.extend([m.place.0, m.place.1, list.len() as u8]);
    for s in list {
        w.extend(s.id.to_le_bytes());
        w.extend(s.entry.to_le_bytes());
        w.extend(s.object.to_le_bytes());
        for c in s.at {
            w.extend(c.to_le_bytes());
        }
        w.extend(s.yaw.to_le_bytes());
        w.extend(s.choice.to_le_bytes());
        w.extend(s.key.to_le_bytes());
        w.extend([s.alpha, u8::from(s.hidden)]);
        w.extend(s.hp.to_le_bytes());
        w.extend(s.max_hp.to_le_bytes());
        w.extend(s.serial.to_le_bytes());
        let locks = &s.locks()[..s.locks().len().min(room)];
        room -= locks.len();
        w.push(locks.len() as u8);
        for l in locks {
            w.push(l.key);
            for v in l.offset {
                w.extend(v.to_le_bytes());
            }
            w.extend(l.radius.to_le_bytes());
            w.extend(l.height.to_le_bytes());
        }
        let body = &s.body[..s.body.len().min(each)];
        w.extend([s.fight, s.immune, body.len() as u8]);
        body.iter().for_each(|b| b.put(&mut w));
        let push = &s.push[..s.push.len().min(MAX_PUSH).min(push_room)];
        push_room -= push.len();
        w.push(push.len() as u8);
        w.extend(s.weight.to_le_bytes());
        push.iter().for_each(|b| b.put(&mut w));
    }
    w.push(attacks_n);
    w.extend(attacks);
    w.push(struck.len() as u8);
    for k in struck {
        w.extend(k.serial.to_le_bytes());
        w.extend(k.id.to_le_bytes());
        for v in k.contact.iter().chain(&k.direction) {
            w.extend(v.to_le_bytes());
        }
        w.extend([
            k.effect,
            k.random,
            k.container,
            k.context,
            u8::from(k.zero),
            k.reaction,
            k.damage_effect,
        ]);
        w.extend(k.hit_sound.to_le_bytes());
        w.extend(k.object.to_le_bytes());
        w.extend(k.damage.to_le_bytes());
        w.push(k.by.unwrap_or(NOBODY));
    }
    w.push(rewards_n as u8);
    w.extend(rewards);
    w
}

pub fn decode(b: &[u8]) -> Option<Message> {
    let (&[format, r0, r1, r2, r3, world, area, n], rest) = b.split_first_chunk::<8>()?;
    let n = usize::from(n);
    if format != FORMAT || n > MAX {
        return None;
    }
    let u16_at = |c: &[u8], i: usize| u16::from_le_bytes([c[i], c[i + 1]]);
    let u32_at = |c: &[u8], i: usize| u32::from_le_bytes([c[i], c[i + 1], c[i + 2], c[i + 3]]);
    let f32_at = |c: &[u8], i: usize| f32::from_bits(u32_at(c, i));
    let i16_at = |c: &[u8], i: usize| i16::from_le_bytes([c[i], c[i + 1]]);
    let i32_at = |c: &[u8], i: usize| u32_at(c, i) as i32;
    let mut list = Vec::with_capacity(n);
    let mut tail = rest;
    for _ in 0..n {
        let (c, after) = tail.split_first_chunk::<HEAD>()?;
        let s = Shown {
            id: u32_at(c, 0),
            entry: u16_at(c, 4),
            object: u32_at(c, 6),
            at: [f32_at(c, 10), f32_at(c, 14), f32_at(c, 18)],
            yaw: f32_at(c, 22),
            choice: u16_at(c, 26),
            key: f32_at(c, 28),
            alpha: c[32],
            hidden: match c[33] {
                0 => false,
                1 => true,
                _ => return None,
            },
            hp: i32_at(c, 34),
            max_hp: i32_at(c, 38),
            serial: u16_at(c, 42),
            lock: [Lock::default(); MAX_LOCKS],
            locks: c[44],
            fight: 0,
            immune: 0,
            body: Vec::new(),
            weight: 0.,
            push: Vec::new(),
        };
        if !s.at.iter().chain([&s.yaw, &s.key]).all(|v| v.is_finite())
            || usize::from(s.locks) > MAX_LOCKS
        {
            return None;
        }
        let (shapes, after) = after.split_at_checked(usize::from(s.locks) * ONE_LOCK)?;
        let mut s = s;
        for (l, c) in s.lock.iter_mut().zip(shapes.as_chunks::<ONE_LOCK>().0) {
            *l = Lock {
                key: c[0],
                offset: [i16_at(c, 1), i16_at(c, 3), i16_at(c, 5)],
                radius: u16_at(c, 7),
                height: u16_at(c, 9),
            };
        }
        let (&[fight, immune, body_n], after) = after.split_first_chunk::<3>()?;
        let body_n = usize::from(body_n);
        if fight & !fight::ALL != 0 || body_n > MAX_BODY {
            return None;
        }
        (s.fight, s.immune) = (fight, immune);
        let (shapes, after) = after.split_at_checked(body_n * ONE_BODY)?;
        s.body = shapes
            .as_chunks::<ONE_BODY>()
            .0
            .iter()
            .map(Body::get)
            .collect();
        let (&push_n, after) = after.split_first()?;
        let push_n = usize::from(push_n);
        let (weight, after) = after.split_first_chunk::<4>()?;
        s.weight = f32::from_le_bytes(*weight);
        if push_n > MAX_PUSH || !s.weight.is_finite() || s.weight < 0. {
            return None;
        }
        let (shapes, after) = after.split_at_checked(push_n * ONE_BODY)?;
        s.push = shapes
            .as_chunks::<ONE_BODY>()
            .0
            .iter()
            .map(Body::get)
            .collect();
        list.push(s);
        tail = after;
    }
    let (&attacks_n, tail) = tail.split_first()?;
    let mut r = duel_hits::Reader::new(tail);
    let attacks = (0..attacks_n)
        .map(|_| shared_fight::Aimed::get(&mut r))
        .collect::<Option<Vec<_>>>()?;
    let (&struck_n, after) = r.rest().split_first()?;
    let struck_n = usize::from(struck_n);
    if struck_n > MAX_STRUCK {
        return None;
    }
    let (after, tail) = after.split_at_checked(struck_n * ONE_STRUCK)?;
    let mut r = duel_hits::Reader::new(tail);
    let rewards_n = usize::from(r.u8()?);
    if rewards_n > shared_rewards::MAX {
        return None;
    }
    let rewards = (0..rewards_n)
        .map(|_| Reward::get(&mut r))
        .collect::<Option<Vec<_>>>()?;
    if !r.done() {
        return None;
    }
    let flag = |b: u8| match b {
        0 => Some(false),
        1 => Some(true),
        _ => None,
    };
    let mut struck = Vec::with_capacity(struck_n);
    for c in after.as_chunks::<ONE_STRUCK>().0 {
        let k = Struck {
            serial: u32_at(c, 0),
            id: u32_at(c, 4),
            contact: [f32_at(c, 8), f32_at(c, 12), f32_at(c, 16)],
            direction: [f32_at(c, 20), f32_at(c, 24), f32_at(c, 28)],
            effect: c[32],
            random: c[33],
            container: c[34],
            context: c[35],
            zero: flag(c[36])?,
            reaction: c[37],
            damage_effect: c[38],
            hit_sound: i32_at(c, 39),
            object: u32_at(c, 43),
            damage: i32_at(c, 47),
            by: Some(c[51]).filter(|&s| s != NOBODY),
        };
        if k.container > 2 || !k.contact.iter().chain(&k.direction).all(|v| v.is_finite()) {
            return None;
        }
        struck.push(k);
    }
    Some(Message {
        run: u32::from_le_bytes([r0, r1, r2, r3]),
        place: (world, area),
        list,
        attacks,
        struck,
        rewards,
    })
}

/// The host's side: a blow that landed on one of its enemies
/// (`enemy_battle_hits`), to show in the other players' games.
pub fn note_struck(tick: u64, mut k: Struck) {
    k.serial = shared_fight::next_serial();
    if let Ok(mut q) = STRUCK.lock() {
        q.push_back((tick, k));
        while q.len() > MAX_STRUCK {
            q.pop_front();
        }
    }
}

/// The hits on the enemies of the last `HIT_RESENT` ticks.
fn recent_struck(tick: u64) -> Vec<Struck> {
    let Ok(mut q) = STRUCK.lock() else {
        return Vec::new();
    };
    q.retain(|(at, _)| at + HIT_RESENT > tick);
    q.iter().map(|(_, k)| *k).collect()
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
fn shown_of(gallery: &EnemyGallery, a: &GalleryActor, untouchable: bool) -> Option<Shown> {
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
    let small = |v: f32| v.round().clamp(i16::MIN as f32, i16::MAX as f32) as i16;
    let size = |v: f32| v.round().clamp(0., u16::MAX as f32) as u16;
    if let Some(b) = &a.battle {
        hp = b.brain.hp();
        max_hp = b.assets.stats.max_hp;
        // The shapes `enemy_target::candidates` gives this game's Sora.
        if b.brain.targetable() {
            let groups = b.assets.default_groups;
            let live = super::enemy_target::lock_shapes(
                &b.pose.targets,
                |g| b.brain.group_on(g, groups),
                &b.assets.unlockable_targets,
            );
            for (key, shape) in live {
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
            if !untouchable {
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
            weight = b.assets.weight;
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
        let (gate, class) = (b.brain.hit_gate(), b.brain.class_flags());
        let character = gallery.catalog.entries.get(a.entry)?.character;
        let battle = |sora: [f32; 3]| b.brain.keeps_battle(character, sora, 1.);
        for (on, bit) in [
            (gate.ignores, fight::IGNORES),
            (gate.invulnerable, fight::INVULNERABLE),
            (gate.no_damage_effect, fight::NO_EFFECT),
            (class & class_flag::ENEMY != 0, fight::ENEMY),
            (class & class_flag::ZAKO != 0, fight::ZAKO),
            (battle([f32::MAX; 3]), fight::BATTLE),
            (battle(b.brain.position()), fight::BATTLE_NEAR),
        ] {
            if on {
                bits |= bit;
            }
        }
        for (n, &w) in gate.weakness.iter().enumerate() {
            immune |= u8::from(w == 0) << n;
        }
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
        alpha: (alpha.clamp(0., 1.) * 255.).round() as u8,
        hidden,
        hp,
        max_hp,
        lock,
        locks: locks as u8,
        fight: bits,
        immune,
        body,
        weight,
        push,
    })
}

/// After the enemies' tick: the room's enemies for the mods (none while
/// this game shows another's).
pub fn publish(game: Res<Game>, gallery: Res<EnemyGallery>, area: Option<Res<AreaRes>>) {
    let (Some(area), false) = (area, following()) else {
        players::set_enemies(None);
        return;
    };
    let untouchable = |id: u64| {
        game.enemy
            .as_ref()
            .is_some_and(|rt| rt.mod_untouchable.contains(&id))
    };
    let list = gallery
        .actors
        .iter()
        .filter_map(|a| shown_of(&gallery, a, untouchable(a.id)))
        .take(MAX)
        .collect();
    players::set_enemies(Some(encode(&Message {
        run: shared_fight::run(),
        place: (area.current.world, area.current.area),
        list,
        // (Noted on the tick before the one the game now counts.)
        attacks: shared_fight::attacks(game.tick.saturating_sub(1) as u32),
        struck: recent_struck(game.tick),
        rewards: shared_rewards::due(),
    })));
}

/// One drawn enemy: the host's two newest showings of it, by his tick.
struct Drawn {
    newest: (u32, Shown),
    before: Option<(u32, Shown)>,
}

/// A guest's side: the host's newest message and where each drawn enemy
/// was in it.
#[derive(Resource, Default)]
pub struct SharedEnemies {
    /// The game whose enemies these are (`Message::run`).
    run: Option<u32>,
    newest: Option<u32>,
    place: Option<(u8, u8)>,
    drawn: HashMap<u32, Drawn>,
    /// The spawn serials heard of in this place.
    seen: HashSet<u16>,
    /// Field ticks since the host's last message, and since it arrived.
    quiet: u32,
    /// Summons asked, by serial, and when.
    asked: HashMap<u16, u64>,
    /// The hits on the host's enemies shown lately and what they left that
    /// this Sora has, by serial.
    taken: VecDeque<u32>,
    /// The hits on the enemies heard, to show once their actors stand, and
    /// the host's slot for this player.
    struck: Vec<Struck>,
    /// What the enemies left, to take this tick.
    rewards: Vec<Reward>,
    me: u8,
}

impl SharedEnemies {
    /// The enemies of this place that no longer stand, for the game that runs
    /// it next, if that is this one.
    fn fallen(&self) -> Vec<u16> {
        let up = |s: &Shown| s.hp > 0 || s.max_hp == 0;
        let standing: HashSet<u16> = self
            .drawn
            .values()
            .map(|d| &d.newest.1)
            .filter(|s| up(s))
            .map(|s| s.serial)
            .collect();
        let mut v: Vec<u16> = self.seen.difference(&standing).copied().collect();
        v.sort_unstable();
        v
    }

    /// This place is another's or nobody's from now on.
    fn leave_place(&mut self) {
        if let Some(place) = self.place.filter(|_| !self.seen.is_empty()) {
            let v = self.fallen();
            *FALLEN.lock().unwrap_or_else(|e| e.into_inner()) = Some((place, v));
        }
        self.seen.clear();
        self.drawn.clear();
    }

    /// First word of a hit by serial: true once.
    fn first(&mut self, serial: u32) -> bool {
        if self.taken.contains(&serial) {
            return false;
        }
        self.taken.push_back(serial);
        while self.taken.len() > TAKEN {
            self.taken.pop_front();
        }
        true
    }
}

/// Field ticks between an actor's looks for a nearer player, and how much
/// nearer one has to be to draw it off the one it is after.
const LOOK_AGAIN: u64 = 60;
const NEARER: f32 = 0.75;

/// The other players' Soras in a party host's room.
pub fn other_soras(game: &Game) -> impl Iterator<Item = &super::rival::Rival> {
    let host = !game.versus && !following();
    game.rivals
        .iter()
        .filter(move |r| host && r.control == super::rival::Control::Remote)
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
            a.chase_slot = None;
        }
        return;
    }
    let mut soras = others;
    if game.sora.vitals.hp > 0 {
        soras.push((u8::MAX, Vec3::from_array(game.sora.player.position)));
    }
    for a in actors.iter_mut() {
        let Some(battle) = a.battle.as_ref() else {
            a.chase_slot = None;
            continue;
        };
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
            Some(d) => look && near_at.distance(at) < d * NEARER,
        };
        let to = (near_slot != u8::MAX).then_some(near_slot);
        if change && a.chase_slot != to {
            a.chase_slot = to;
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
/// it landed), whose damage the mods hear now.
fn show_struck(game: &mut Game, k: &Struck, actor: &GalleryActor, me: u8) {
    if k.by != Some(me) {
        strike_shown(
            k,
            (actor.id, actor.position),
            &mut game.sound_requests.sound_at,
            &mut game.fx_state.effect_queue,
        );
    }
    if k.damage >= 0 {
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

/// A drawn enemy standing at `here` as this game's Sora's blows meet it.
fn drawn_fight(f: &mut shared_fight::DrawnFight, s: &Shown, here: Vec3) {
    let on = |bit: u8| s.fight & bit != 0;
    f.host = s.id;
    f.object = s.object;
    f.class = (u32::from(on(fight::ENEMY)) * class_flag::ENEMY)
        | (u32::from(on(fight::ZAKO)) * class_flag::ZAKO);
    f.targetable = !s.body.is_empty();
    f.battle = [on(fight::BATTLE), on(fight::BATTLE_NEAR)];
    f.gate = HitGate {
        ignores: on(fight::IGNORES),
        invulnerable: on(fight::INVULNERABLE),
        weakness: std::array::from_fn(|n| if s.immune >> n & 1 != 0 { 0 } else { 100 }),
        no_damage_effect: on(fight::NO_EFFECT),
    };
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

/// Before the enemies' tick: the mods' newest ask about the host's
/// enemies, then each drawn where the host's newest message has it (carried
/// on a few ticks at its own pace while the next is late).
pub fn follow(
    mut shared: ResMut<SharedEnemies>,
    mut game: ResMut<Game>,
    mut gallery: ResMut<EnemyGallery>,
    area: Option<Res<AreaRes>>,
) {
    let tick = game.tick;
    match players::take_enemies() {
        Some(EnemiesAsk::Show {
            me,
            tick: sent,
            bytes,
        }) => {
            let heard = decode(&bytes);
            // Another player's game runs them now (or the same one, started
            // again): its ids, serials and ticks are its own.
            if let Some(m) = &heard
                && shared.run != Some(m.run)
            {
                if shared.run.is_some() {
                    let removed = clear(&mut gallery, false);
                    shared_fight::forget();
                    game.event(serde_json::json!({"event":"shared_enemies_owner",
                        "tick":tick,"removed":removed}));
                }
                shared_fight::follow(m.run);
                // (Who fell in this room before still counts.)
                *shared = SharedEnemies {
                    run: Some(m.run),
                    place: shared.place,
                    seen: std::mem::take(&mut shared.seen),
                    ..Default::default()
                };
            }
            if let Some(m) = heard
                && shared
                    .newest
                    .is_none_or(|n| sent > n || sent.saturating_add(600) < n)
            {
                if !following() {
                    FOLLOWING.store(true, Ordering::Relaxed);
                    let removed = clear(&mut gallery, true);
                    // What this game's own enemies left and took is over.
                    shared_rewards::forget();
                    STRUCK.lock().unwrap_or_else(|e| e.into_inner()).clear();
                    game.event(serde_json::json!({"event":"shared_enemies_follow",
                        "tick":tick,"removed":removed}));
                }
                shared.newest = Some(sent);
                shared.quiet = 0;
                shared.me = me;
                shared_fight::hear_attacks(me, m.attacks, tick);
                for k in &m.struck {
                    if shared.first(k.serial) {
                        shared.struck.push(*k);
                    }
                }
                for r in &m.rewards {
                    if shared.first(r.serial) {
                        shared.rewards.push(*r);
                    }
                }
                if shared.place != Some(m.place) {
                    shared.leave_place();
                }
                shared.place = Some(m.place);
                let area_s = |s: &u16| *s != 0 && *s < SUMMONED;
                shared
                    .seen
                    .extend(m.list.iter().map(|s| s.serial).filter(area_s));
                let mut before: HashMap<u32, (u32, Shown)> = std::mem::take(&mut shared.drawn)
                    .into_iter()
                    .map(|(id, d)| (id, d.newest))
                    .collect();
                for s in m.list {
                    let was = before.remove(&s.id);
                    shared.drawn.insert(
                        s.id,
                        Drawn {
                            newest: (sent, s),
                            before: was,
                        },
                    );
                }
            }
        }
        Some(EnemiesAsk::Hide) => {
            if following() {
                FOLLOWING.store(false, Ordering::Relaxed);
                let removed = clear(&mut gallery, false);
                game.event(serde_json::json!({"event":"shared_enemies_let_go",
                    "tick":tick,"removed":removed}));
            }
            shared.leave_place();
            *shared = SharedEnemies::default();
            shared_fight::forget();
        }
        None => shared.quiet = shared.quiet.saturating_add(1),
    }
    if !following() {
        return;
    }
    if shared.quiet > LET_GO {
        FOLLOWING.store(false, Ordering::Relaxed);
        let removed = clear(&mut gallery, false);
        game.event(
            serde_json::json!({"event":"shared_enemies_let_go","tick":tick,
            "removed":removed,"quiet":shared.quiet}),
        );
        shared.leave_place();
        *shared = SharedEnemies::default();
        shared_fight::forget();
        return;
    }
    // This game's own fighters do not fight here (one made before the host's
    // first message, a mod's or the debug menu's).
    clear_own(&mut gallery);
    let here = area.map(|a| (a.current.world, a.current.area));
    let rewards = std::mem::take(&mut shared.rewards);
    let Some(here) = here.filter(|_| shared.place == here) else {
        shared_fight::forget();
        if gallery.actors.iter().any(is_drawn) {
            clear(&mut gallery, false);
        }
        return;
    };
    for r in &rewards {
        super::enemy_battle_hits::take_reward(&mut game, r);
    }
    // The gallery empties once it sees the new room: what is asked of it
    // before then is lost, and would be asked again only a second later.
    if !gallery.observed(here) {
        shared.asked.clear();
        shared.struck.clear();
        return;
    }
    // Drawn enemies the host no longer has leave.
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
    let since = shared.quiet as f32;
    let mut asked = std::mem::take(&mut shared.asked);
    asked.retain(|_, &mut at| tick < at + ASK_AGAIN);
    let mut solid = Vec::new();
    for d in shared.drawn.values() {
        let (sent, s) = (d.newest.0, &d.newest.1);
        let serial = serial_of(s.id);
        let Some(actor) = gallery.actors.iter().find(|a| a.spawn_serial == serial) else {
            if !asked.contains_key(&serial)
                && let Some(entry) = entry_for(&gallery, s)
            {
                asked.insert(serial, tick);
                gallery.queue_spawn(entry, Vec3::from_array(s.at), s.yaw, serial);
            }
            continue;
        };
        let id = actor.id;
        // Carried on at the pace of its last two showings, a few ticks at
        // most.
        let (mut at, mut key) = (s.at, s.key);
        if let Some((t0, b)) = &d.before
            && sent > *t0
            && since > 0.
        {
            let span = (sent - t0) as f32;
            let ahead = since.min(CARRY);
            for ((a, now), was) in at.iter_mut().zip(s.at).zip(b.at) {
                *a += (now - was) / span * ahead;
            }
            if b.choice == s.choice && s.key >= b.key {
                key += (s.key - b.key) / span * ahead;
            }
        }
        let shown = (f32::from(s.alpha) / 255., s.hidden);
        if !s.push.is_empty() {
            solid.push((id, push_body(s, at)));
        }
        // What this game's Sora may lock onto and strike, where it is drawn.
        if let Some(actor) = gallery.actors.iter_mut().find(|a| a.id == id) {
            let here = Vec3::from_array(at);
            drawn_fight(actor.drawn_fight.get_or_insert_default(), s, here);
            actor.drawn_lock = Some(DrawnLock {
                hp: s.hp,
                max_hp: s.max_hp,
                shapes: s
                    .locks()
                    .iter()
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
        if let Err(e) = gallery.pose_shown(
            id,
            usize::from(s.choice),
            key,
            Vec3::from_array(at),
            s.yaw,
            shown,
        ) && tick.is_multiple_of(120)
        {
            game.event(
                serde_json::json!({"event":"shared_enemy_unshown","tick":tick,
                "object":s.object,"choice":s.choice,"error":e}),
            );
        }
    }
    shared.asked = asked;
    part_from(&mut game, solid);
    for k in std::mem::take(&mut shared.struck) {
        let serial = serial_of(k.id);
        if let Some(actor) = gallery.actors.iter().find(|a| a.spawn_serial == serial) {
            show_struck(&mut game, &k, actor, shared.me);
        }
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
            "host":shared.drawn.len(),"drawn":drawn}));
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
            alpha: 255,
            hidden: false,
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
        }
    }

    fn struck(serial: u32) -> Struck {
        Struck {
            serial,
            by: None,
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
        }
    }

    fn message(list: Vec<Shown>, attacks: Vec<Aimed>, struck: Vec<Struck>) -> Message {
        Message {
            run: 0x1234_5678,
            place: (2, 4),
            list,
            attacks,
            struck,
            rewards: vec![],
        }
    }

    #[test]
    fn a_message_survives_its_bytes_and_refuses_bad_ones() {
        let hidden = Shown {
            hidden: true,
            ..one(6)
        };
        let unhurt = Struck {
            damage: -1,
            zero: true,
            by: Some(3),
            ..struck(11)
        };
        let mut m = message(
            vec![one(5), hidden],
            vec![aimed(7), aimed(8)],
            vec![struck(10), unhurt],
        );
        m.rewards = vec![reward(12, prize())];
        let b = encode(&m);
        let one_attack = {
            let mut w = duel_hits::Writer::default();
            aimed(7).put(&mut w);
            w.len()
        };
        assert_eq!(
            b.len(),
            8 + 2 * (ONE + 2 * ONE_LOCK + 3 * ONE_BODY)
                + 1
                + 2 * one_attack
                + 1
                + 2 * ONE_STRUCK
                + 1
                + shared_rewards::ONE
        );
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
        let unlockable = Shown {
            locks: 0,
            lock: [Lock::default(); MAX_LOCKS],
            ..one(2)
        };
        let m = message(vec![unlockable], vec![], vec![]);
        assert_eq!(decode(&encode(&m)), Some(m));
        let mut b = encode(&message(vec![one(3)], vec![], vec![]));
        b[8 + HEAD - 1] = MAX_LOCKS as u8 + 1;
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
                    ..one(id)
                })
                .collect(),
            (0..60).map(aimed).collect(),
            (0..MAX_STRUCK as u32).map(struck).collect(),
        );
        full.rewards = (0..shared_rewards::MAX as u32)
            .map(|n| reward(n, prize()))
            .collect();
        let b = encode(&full);
        assert!(b.len() <= players::ENEMY_BYTES);
        let back = decode(&b).unwrap();
        let each = back.list[0].body.len();
        assert!((1..MAX_BODY).contains(&each));
        for (sent, s) in full.list.iter().zip(&back.list) {
            let kept = Shown {
                body: sent.body[..each].to_vec(),
                push: s.push.clone(),
                ..sent.clone()
            };
            assert_eq!(*s, kept);
        }
        assert!(back.attacks.len() >= 16);
        assert_eq!(back.attacks, full.attacks[..back.attacks.len()]);
        assert_eq!(back.struck, full.struck);
        assert_eq!(back.rewards, full.rewards);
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
                ..one(id)
            };
            let before = None;
            (
                id,
                Drawn {
                    newest: (1, s),
                    before,
                },
            )
        };
        let mut shared = SharedEnemies {
            place: Some((3, 2)),
            seen: HashSet::from([10, 11, 12]),
            drawn: HashMap::from([with(1, 10, 50), with(2, 11, 0)]),
            ..Default::default()
        };
        assert_eq!(shared.fallen(), [11, 12]);
        shared.leave_place();
        // (Nothing seen since: what was kept stays.)
        shared.leave_place();
        assert_eq!(take_fallen((3, 2)), [11, 12]);
        assert_eq!(take_fallen((3, 2)), Vec::<u16>::new());
    }

    #[test]
    fn a_drawn_enemy_s_serial_is_its_own_range() {
        assert_eq!(serial_of(5) & 0xf000, SERIAL);
        assert_eq!(serial_of(0x1005), serial_of(5));
        assert_ne!(serial_of(5), serial_of(6));
    }
}

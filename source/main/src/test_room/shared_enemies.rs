//! Party mode's one set of enemies (host API 1.7 `players`): the host's game
//! runs the room's enemies and hands them to its mod as bytes
//! (`enemies_state`); a guest's game, handed them back (`enemies_show`),
//! places none of its own and draws the host's where his newest message puts
//! them, in their motion at its frame, with no AI here (Kingdom Hearts:
//! Connected's `split_arena::replica`, KHC-066). Their fights are the
//! host's: the guests' blows reach them through their Soras in the host's
//! game (`enemy_battle_hits::friend_volumes`). [rewrite design: the original
//! has one player]

use super::enemy_gallery::{EnemyGallery, GalleryActor};
use super::room_area::AreaRes;
use super::room_state::Game;
use bevy::prelude::*;
use code_mods::players::{self, EnemiesAsk};
use player::combat;
use std::collections::{HashMap, VecDeque};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

/// Bumped when the bytes change shape.
const FORMAT: u8 = 3;
/// Enemies a message holds at most (the gallery holds 32 actors).
pub const MAX: usize = 32;
/// Bytes of one enemy.
const ONE: usize = 34;
/// Hits on the guests a message holds at most, and the bytes of one.
pub const MAX_HITS: usize = 10;
const ONE_HIT: usize = 84;
/// Hits on the enemies a message holds at most, and the bytes of one.
pub const MAX_STRUCK: usize = 24;
const ONE_STRUCK: usize = 51;
/// Host ticks a hit on a guest is sent again for (a message may be lost
/// or passed over for a newer one; the guest takes each once).
const HIT_RESENT: u64 = 12;
/// Spawn serials of the drawn enemies: a range of their own past the
/// area's (KHC's halves took 0xd000, the scripts' summons take 0xf000).
const SERIAL: u16 = 0xe000;
/// Field ticks with no message from the host before this game places its
/// own enemies again (the host left or the mod stopped).
const LET_GO: u32 = 300;
/// Ticks one message is carried forward at most while the next is late.
const CARRY: f32 = 6.;
/// Ticks a drawn enemy's summon is asked again after.
const ASK_AGAIN: u64 = 60;

static FOLLOWING: AtomicBool = AtomicBool::new(false);
/// The host's hits on the guests lately, by its tick, and the next serial.
static HITS: Mutex<VecDeque<(u64, RemoteHit)>> = Mutex::new(VecDeque::new());
static HIT_SERIAL: AtomicU32 = AtomicU32::new(1);
/// The hits on the host's enemies lately, by its tick.
static STRUCK: Mutex<VecDeque<(u64, Struck)>> = Mutex::new(VecDeque::new());

/// This game shows the host's enemies and places none of its own.
pub fn following() -> bool {
    FOLLOWING.load(Ordering::Relaxed)
}

/// One enemy as the guests draw it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shown {
    /// The host's actor id (low bits).
    pub id: u32,
    /// Its catalog row and objentry id (the same install has the same rows;
    /// the id checks it).
    pub entry: u16,
    pub object: u32,
    pub at: [f32; 3],
    pub yaw: f32,
    /// The motion shown (the actor's motion list row) and its source key.
    pub choice: u16,
    pub key: f32,
    /// Its alpha (0 to 255) and whether it is hidden.
    pub alpha: u8,
    pub hidden: bool,
}

/// One of the host's enemies' blows on a guest's Sora, as the host's game
/// found it on him there (his seat is the host's slot for him): the guest's
/// game takes it on its own Sora, with its own numbers.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RemoteHit {
    pub serial: u32,
    pub seat: u8,
    /// The hit counted (else only its spark and sound, as on an
    /// invulnerable Sora).
    pub counted: bool,
    pub hit: player::Hit,
    /// The attacker's objentry id and its ATKP row.
    pub object: u32,
    pub atkp: u16,
    pub params: combat::AttackParams,
    pub attacker: combat::AttackerStats,
    pub hit_sound: i32,
    pub hit_effect: u8,
    pub hit_effect_random: u8,
    /// Where the attack's sphere and the body sphere it met were, from
    /// where he stood in the host's game, and that sphere's radius.
    pub claw: [f32; 3],
    pub body: [f32; 3],
    pub radius: f32,
}

/// A blow that landed on one of the host's enemies, whoever struck it: the
/// guests' games play its sound, spark and damage effect on the enemy as
/// they draw it (what `enemy_battle_hits::hit_feedback` plays).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Struck {
    pub serial: u32,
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

/// One message: the host's room, its enemies, its enemies' hits on the
/// guests and the hits on its enemies.
#[derive(Clone, Debug, PartialEq)]
pub struct Message {
    pub place: (u8, u8),
    pub list: Vec<Shown>,
    pub hits: Vec<RemoteHit>,
    pub struck: Vec<Struck>,
}

pub fn encode(m: &Message) -> Vec<u8> {
    let list = &m.list[..m.list.len().min(MAX)];
    let mut w = Vec::with_capacity(4 + list.len() * ONE);
    w.extend([FORMAT, m.place.0, m.place.1, list.len() as u8]);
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
    }
    let hits = &m.hits[..m.hits.len().min(MAX_HITS)];
    w.push(hits.len() as u8);
    for h in hits {
        let (p, a) = (&h.params, &h.attacker);
        w.extend(h.serial.to_le_bytes());
        w.extend([
            h.seat,
            u8::from(h.counted),
            h.hit.reaction,
            h.hit.original,
            u8::from(h.hit.high),
        ]);
        for v in h.hit.direction {
            w.extend(v.to_le_bytes());
        }
        for v in h.hit.knockback {
            w.extend(v.to_le_bytes());
        }
        w.extend(h.object.to_le_bytes());
        w.extend(h.atkp.to_le_bytes());
        w.extend(p.power.to_le_bytes());
        w.extend([p.stat, p.element, p.attack_type, p.combo_kind, p.flags]);
        for v in [a.strength, a.magic, a.max, a.min, h.hit_sound] {
            w.extend(v.to_le_bytes());
        }
        w.extend([h.hit_effect, h.hit_effect_random]);
        for v in h.claw.iter().chain(&h.body).chain([&h.radius]) {
            w.extend(v.to_le_bytes());
        }
    }
    let struck = &m.struck[..m.struck.len().min(MAX_STRUCK)];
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
    }
    w
}

pub fn decode(b: &[u8]) -> Option<Message> {
    let (&[format, world, area, n], rest) = b.split_first_chunk::<4>()?;
    let n = usize::from(n);
    if format != FORMAT || n > MAX || rest.len() < n * ONE + 1 {
        return None;
    }
    let (rest, tail) = rest.split_at(n * ONE);
    let (&hits_n, tail) = tail.split_first()?;
    let hits_n = usize::from(hits_n);
    if hits_n > MAX_HITS || tail.len() < hits_n * ONE_HIT + 1 {
        return None;
    }
    let (tail, after) = tail.split_at(hits_n * ONE_HIT);
    let (&struck_n, after) = after.split_first()?;
    let struck_n = usize::from(struck_n);
    if struck_n > MAX_STRUCK || after.len() != struck_n * ONE_STRUCK {
        return None;
    }
    let u16_at = |c: &[u8], i: usize| u16::from_le_bytes([c[i], c[i + 1]]);
    let u32_at = |c: &[u8], i: usize| u32::from_le_bytes([c[i], c[i + 1], c[i + 2], c[i + 3]]);
    let f32_at = |c: &[u8], i: usize| f32::from_bits(u32_at(c, i));
    let mut list = Vec::with_capacity(n);
    for c in rest.as_chunks::<ONE>().0 {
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
        };
        if !s.at.iter().chain([&s.yaw, &s.key]).all(|v| v.is_finite()) {
            return None;
        }
        list.push(s);
    }
    let i16_at = |c: &[u8], i: usize| i16::from_le_bytes([c[i], c[i + 1]]);
    let i32_at = |c: &[u8], i: usize| u32_at(c, i) as i32;
    let flag = |b: u8| match b {
        0 => Some(false),
        1 => Some(true),
        _ => None,
    };
    let mut hits = Vec::with_capacity(hits_n);
    for c in tail.as_chunks::<ONE_HIT>().0 {
        let reaction = c[6];
        let h = RemoteHit {
            serial: u32_at(c, 0),
            seat: c[4],
            counted: flag(c[5])?,
            hit: player::Hit {
                reaction,
                original: c[7],
                high: flag(c[8])?,
                direction: [f32_at(c, 9), f32_at(c, 13)],
                knockback: [i16_at(c, 17), i16_at(c, 19)],
            },
            object: u32_at(c, 21),
            atkp: u16_at(c, 25),
            params: combat::AttackParams {
                power: u16_at(c, 27),
                stat: c[29],
                element: c[30],
                reaction,
                knockback: [i16_at(c, 17), i16_at(c, 19)],
                attack_type: c[31],
                combo_kind: c[32],
                flags: c[33],
            },
            attacker: combat::AttackerStats {
                strength: i32_at(c, 34),
                magic: i32_at(c, 38),
                max: i32_at(c, 42),
                min: i32_at(c, 46),
                ..Default::default()
            },
            hit_sound: i32_at(c, 50),
            hit_effect: c[54],
            hit_effect_random: c[55],
            claw: [f32_at(c, 56), f32_at(c, 60), f32_at(c, 64)],
            body: [f32_at(c, 68), f32_at(c, 72), f32_at(c, 76)],
            radius: f32_at(c, 80),
        };
        let numbers = h.hit.direction.iter().chain(&h.claw).chain(&h.body);
        if !numbers.chain([&h.radius]).all(|v| v.is_finite()) {
            return None;
        }
        hits.push(h);
    }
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
        };
        if k.container > 2 || !k.contact.iter().chain(&k.direction).all(|v| v.is_finite()) {
            return None;
        }
        struck.push(k);
    }
    Some(Message {
        place: (world, area),
        list,
        hits,
        struck,
    })
}

/// The host's side: one of its enemies' blows on another player's Sora
/// (`enemy_battle_hits`), to send to his game.
pub fn note_hit(tick: u64, mut h: RemoteHit) {
    h.serial = HIT_SERIAL.fetch_add(1, Ordering::Relaxed);
    if let Ok(mut q) = HITS.lock() {
        q.push_back((tick, h));
        while q.len() > MAX_HITS {
            q.pop_front();
        }
    }
}

/// The host's side: a blow that landed on one of its enemies
/// (`enemy_battle_hits`), to show in the other players' games.
pub fn note_struck(tick: u64, mut k: Struck) {
    k.serial = HIT_SERIAL.fetch_add(1, Ordering::Relaxed);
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

/// The hits of the last `HIT_RESENT` ticks.
fn recent_hits(tick: u64) -> Vec<RemoteHit> {
    let Ok(mut q) = HITS.lock() else {
        return Vec::new();
    };
    q.retain(|(at, _)| at + HIT_RESENT > tick);
    q.iter().map(|(_, h)| *h).collect()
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
fn shown_of(gallery: &EnemyGallery, a: &GalleryActor) -> Option<Shown> {
    let (alpha, hidden) = match (&a.battle, a.made) {
        (Some(b), _) if b.error.is_none() && !b.brain.gone() => b.brain.shown(),
        (None, Some(_)) => a.made_shown,
        _ => return None,
    };
    Some(Shown {
        id: a.id as u32,
        entry: u16::try_from(a.entry).ok()?,
        object: gallery.catalog.entries.get(a.entry)?.object_id,
        at: a.position.to_array(),
        yaw: a.yaw,
        choice: u16::try_from(a.motion_choice?).ok()?,
        key: a.frame,
        alpha: (alpha.clamp(0., 1.) * 255.).round() as u8,
        hidden,
    })
}

/// After the enemies' tick: the room's enemies for the mods (none while
/// this game shows another's).
pub fn publish(game: Res<Game>, gallery: Res<EnemyGallery>, area: Option<Res<AreaRes>>) {
    let (Some(area), false) = (area, following()) else {
        players::set_enemies(None);
        return;
    };
    let list = gallery
        .actors
        .iter()
        .filter_map(|a| shown_of(&gallery, a))
        .take(MAX)
        .collect();
    players::set_enemies(Some(encode(&Message {
        place: (area.current.world, area.current.area),
        list,
        hits: recent_hits(game.tick),
        struck: recent_struck(game.tick),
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
    newest: Option<u32>,
    place: Option<(u8, u8)>,
    drawn: HashMap<u32, Drawn>,
    /// Field ticks since the host's last message, and since it arrived.
    quiet: u32,
    /// Summons asked, by serial, and when.
    asked: HashMap<u16, u64>,
    /// The host's hits on this Sora and on its enemies taken lately, by
    /// serial.
    taken: VecDeque<u32>,
    /// The hits on the enemies heard, to show once their actors stand.
    struck: Vec<Struck>,
}

impl SharedEnemies {
    /// First word of a hit by serial: true once.
    fn first(&mut self, serial: u32) -> bool {
        if self.taken.contains(&serial) {
            return false;
        }
        self.taken.push_back(serial);
        while self.taken.len() > 4 * (MAX_HITS + MAX_STRUCK) {
            self.taken.pop_front();
        }
        true
    }
}

/// Field ticks between an actor's looks for a nearer player, and how much
/// nearer one has to be to draw it off the one it is after.
const LOOK_AGAIN: u64 = 60;
const NEARER: f32 = 0.75;

/// [Rewrite design] The party host's game: which Sora each of its fighting
/// actors goes after (`GalleryActor::chase_slot`), this game's or another
/// player's: the nearest standing one, looked for again now and then. The
/// original has one Sora; KH Connected's Divided Hearts sends each half's
/// enemies after its own.
pub fn choose_chase(game: &mut Game, actors: &mut [GalleryActor], tick: u64) {
    let others: Vec<(u8, Vec3)> = if game.versus || following() {
        Vec::new()
    } else {
        game.rivals
            .iter()
            .filter(|r| r.control == super::rival::Control::Remote && r.fighter.vitals.hp > 0)
            .map(|r| (r.slot, Vec3::from_array(r.fighter.player.position)))
            .collect()
    };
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

/// One of the host's enemies' blows on this game's Sora: what
/// `enemy_battle_hits::sora_takes_hit` does on him, with this game's own
/// numbers (his defence, abilities, HP floor, invulnerability) on the host's
/// contact, record and attack.
fn take_hit(game: &mut Game, h: &RemoteHit, tick: u64) -> String {
    use super::enemy_battle_hits::{Spark, sora_hit_feedback};
    let difficulty = game.enemy.as_ref().map(|rt| rt.difficulty);
    let sstm = game.enemy.as_ref().map(|rt| rt.enemy.sstm);
    let (Some(difficulty), Some(sstm)) = (difficulty, sstm) else {
        return "no enemy runtime".into();
    };
    let Game {
        sora: super::Fighter { player, vitals, .. },
        clips,
        hit_state,
        fx_state,
        sound_requests,
        unattended,
        battle_rules,
        ..
    } = game;
    if vitals.hp <= 0 || player::debug_config::on(&player::debug_config::ENEMIES_IGNORE) {
        return "down or ignored".into();
    }
    let at = Vec3::from_array(player.position);
    let place = (
        at + Vec3::from_array(h.claw),
        at + Vec3::from_array(h.body),
        h.radius,
    );
    let direction = Vec3::new(h.hit.direction[0], 0., h.hit.direction[1]);
    let spark = Spark {
        element: h.params.element,
        hit_sound: h.hit_sound,
        hit_effect: h.hit_effect,
        hit_effect_random: h.hit_effect_random,
    };
    let unhurt = !h.counted
        || vitals.invulnerable > 0.
        || player.range_invulnerable(clips)
        || unattended.cheats.invincible
        || battle_rules.battle_won;
    let context = if unhurt { 4 } else { 1 };
    sora_hit_feedback(
        spark,
        h.object,
        place,
        direction,
        (context, vitals.target.weakness),
        (&mut sound_requests.sound_at, player.position),
        &mut fx_state.effect_queue,
    );
    if unhurt {
        return if !h.counted {
            "not counted".into()
        } else if vitals.invulnerable > 0. {
            format!(
                "invulnerable {:.0} {:?} range {} own {:.0} cheat {} won {}",
                vitals.invulnerable,
                player.action,
                player.range_invulnerable(clips),
                player.invulnerable,
                unattended.cheats.invincible,
                battle_rules.battle_won
            )
        } else if player.range_invulnerable(clips) {
            format!("move invulnerable {:?}", player.action)
        } else if unattended.cheats.invincible {
            "invincible".into()
        } else {
            "battle won".into()
        };
    }
    let ab = &player.abilities;
    let state = combat::TargetState {
        hp: vitals.hp,
        player_type: true,
        defender: ab.defender as i32,
        damage_control: ab.damage_control,
        damage_control_ratio: 50,
        difficulty,
        antiform: player.drive.antiform(),
        leader: true,
        battle_scale: super::boss::battle_scale(),
    };
    let damage = combat::damage_with(&h.attacker, &h.params, &vitals.target, &state);
    let damage = player::debug_config::scale(damage, &player::debug_config::ENEMY_DAMAGE);
    let damage_motion = (10..=39).contains(&player.motion_id(clips));
    let floor = super::boss::player_floor();
    let veto = combat::kill_veto(ab.has(127), ab.has(128), vitals.hp, floor, damage_motion);
    let hp_before = vitals.hp;
    vitals.hp = combat::apply_damage(vitals.hp, floor, vitals.target.max_hp, damage, veto);
    if vitals.hp < hp_before {
        hit_state.enemy_incoming_hits += 1;
    }
    if hit_state.sora_damages.len() < 32 {
        hit_state.sora_damages.push((damage, h.params.attack_type));
    }
    super::carpet_room::blown(&h.hit, &sstm);
    if player.react(&h.hit, &sstm, clips).is_some() {
        hit_state.action_started = tick;
    }
    player.drive.damaged(
        damage,
        vitals.target.max_hp,
        player.abilities.damage_drive,
        player.mp.charging(),
        player.abilities.drive_boost,
    );
    if damage > 0 && !player.mp.charging() && player.abilities.mp_rage > 0. {
        let gain = (damage as f32 / vitals.target.max_hp as f32 * player.abilities.mp_rage) as i32;
        if gain > 0 {
            player.mp.add(gain);
        }
    }
    if vitals.hp == 0 && player.die(clips).is_some() {
        hit_state.action_started = tick;
    }
    super::debug_menu::overlay::note_damage(
        at + Vec3::Y * super::debug_menu::overlay::SORA_LABEL_HEIGHT,
        damage,
        true,
    );
    crate::mods::code::note_hit(crate::mods::code::HitNote {
        damage,
        target: code_mods::frame::event::who::SORA,
        attacker: -1,
        at: place.0.to_array(),
        guarded: false,
    });
    let hp = vitals.hp;
    game.event(serde_json::json!({"event":"shared_enemies_hit","tick":tick,
        "atkp":h.atkp,"damage":damage,"hp":hp,"reaction":h.hit.reaction}));
    "hurt".into()
}

/// A blow on one of the host's enemies, on the actor that draws it here:
/// the ATKP sound and the victim's, the spark (from this game's Keyblade or
/// kit for a player's container) and the victim's damage effect.
fn show_struck(game: &mut Game, k: &Struck, actor: &GalleryActor) {
    use super::room_effects::{EffectRequest, HitContainer};
    let target_at = actor.position.to_array();
    let contact = actor.position + Vec3::from_array(k.contact);
    let fx = &mut game.fx_state.effect_queue;
    if !k.zero {
        if k.hit_sound >= 0 {
            let (id, at) = super::object_sound(k.hit_sound as u32, target_at, None);
            game.sound_requests.sound_at.push((id, "hit", at));
        }
        fx.push(EffectRequest::VictimSound {
            object: k.object,
            reaction: k.reaction,
            key: actor.id,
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
    if k.damage >= 0 {
        super::debug_menu::overlay::note_damage(contact, k.damage, false);
    }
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
            if let Some(m) = decode(&bytes)
                && shared
                    .newest
                    .is_none_or(|n| sent > n || sent.saturating_add(600) < n)
            {
                if !following() {
                    FOLLOWING.store(true, Ordering::Relaxed);
                    let removed = clear(&mut gallery, true);
                    game.event(serde_json::json!({"event":"shared_enemies_follow",
                        "tick":tick,"removed":removed}));
                }
                shared.newest = Some(sent);
                shared.quiet = 0;
                // The hits on this Sora, each once (a message carries the
                // host's lately, and one may be lost).
                for h in m.hits.iter().filter(|h| h.seat == me) {
                    if shared.first(h.serial) {
                        let taken = take_hit(&mut game, h, tick);
                        game.event(
                            serde_json::json!({"event":"shared_enemies_blow","tick":tick,
                            "serial":h.serial,"counted":h.counted,"taken":taken}),
                        );
                    }
                }
                for k in &m.struck {
                    if shared.first(k.serial) {
                        shared.struck.push(*k);
                    }
                }
                if shared.place != Some(m.place) {
                    shared.drawn.clear();
                }
                shared.place = Some(m.place);
                let before: HashMap<u32, (u32, Shown)> = std::mem::take(&mut shared.drawn)
                    .into_iter()
                    .map(|(id, d)| (id, d.newest))
                    .collect();
                for s in m.list {
                    shared.drawn.insert(
                        s.id,
                        Drawn {
                            newest: (sent, s),
                            before: before.get(&s.id).copied(),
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
            *shared = SharedEnemies::default();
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
        *shared = SharedEnemies::default();
        return;
    }
    // This game's own fighters do not fight here (one made before the host's
    // first message, a mod's or the debug menu's).
    clear_own(&mut gallery);
    let here = area.map(|a| (a.current.world, a.current.area));
    if here.is_none() || shared.place != here {
        if gallery.actors.iter().any(is_drawn) {
            clear(&mut gallery, false);
        }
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
    for d in shared.drawn.values() {
        let (sent, s) = d.newest;
        let serial = serial_of(s.id);
        let Some(actor) = gallery.actors.iter().find(|a| a.spawn_serial == serial) else {
            if !asked.contains_key(&serial)
                && let Some(entry) = entry_for(&gallery, &s)
            {
                asked.insert(serial, tick);
                gallery.queue_spawn(entry, Vec3::from_array(s.at), s.yaw, serial);
            }
            continue;
        };
        let id = actor.id;
        // Carried on at the pace of its last two showings, a few ticks at
        // most (the host sends every other tick).
        let (mut at, mut key) = (s.at, s.key);
        if let Some((t0, b)) = d.before
            && sent > t0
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
    for k in std::mem::take(&mut shared.struck) {
        let serial = serial_of(k.id);
        if let Some(actor) = gallery.actors.iter().find(|a| a.spawn_serial == serial) {
            show_struck(&mut game, &k, actor);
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
    use super::*;

    fn one(id: u32) -> Shown {
        Shown {
            id,
            entry: 12,
            object: 0x2a,
            at: [1., -2., 3.5],
            yaw: 0.25,
            choice: 7,
            key: 12.5,
            alpha: 255,
            hidden: false,
        }
    }

    fn blow(serial: u32) -> RemoteHit {
        RemoteHit {
            serial,
            seat: 2,
            counted: true,
            hit: player::Hit {
                reaction: 3,
                original: 3,
                direction: [0.6, -0.8],
                high: true,
                knockback: [-20, 35],
            },
            object: 0x2a,
            atkp: 1234,
            params: combat::AttackParams {
                power: 40,
                stat: 0,
                element: 2,
                reaction: 3,
                knockback: [-20, 35],
                attack_type: 1,
                combo_kind: 0,
                flags: 9,
            },
            attacker: combat::AttackerStats {
                strength: 21,
                magic: 21,
                max: 99999,
                min: 1,
                ..Default::default()
            },
            hit_sound: -1,
            hit_effect: 4,
            hit_effect_random: 1,
            claw: [0.5, 80., -3.],
            body: [0., 75., 0.],
            radius: 30.,
        }
    }

    fn struck(serial: u32) -> Struck {
        Struck {
            serial,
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

    fn message(list: Vec<Shown>, hits: Vec<RemoteHit>, struck: Vec<Struck>) -> Message {
        Message {
            place: (2, 4),
            list,
            hits,
            struck,
        }
    }

    #[test]
    fn a_message_survives_its_bytes_and_refuses_bad_ones() {
        let hidden = Shown {
            hidden: true,
            ..one(6)
        };
        let uncounted = RemoteHit {
            counted: false,
            ..blow(8)
        };
        let unhurt = Struck {
            damage: -1,
            zero: true,
            ..struck(11)
        };
        let m = message(
            vec![one(5), hidden],
            vec![blow(7), uncounted],
            vec![struck(10), unhurt],
        );
        let b = encode(&m);
        assert_eq!(b.len(), 4 + 2 * ONE + 1 + 2 * ONE_HIT + 1 + 2 * ONE_STRUCK);
        assert_eq!(decode(&b), Some(m.clone()));
        assert_eq!(decode(&b[..b.len() - 1]), None);
        let nan = Shown {
            key: f32::NAN,
            ..one(1)
        };
        assert_eq!(decode(&encode(&message(vec![nan], vec![], vec![]))), None);
        let endless = RemoteHit {
            radius: f32::INFINITY,
            ..blow(1)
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
        let empty = message(vec![], vec![], vec![]);
        assert_eq!(decode(&encode(&empty)), Some(empty));
        let full = message(
            (0..MAX as u32).map(one).collect(),
            (0..MAX_HITS as u32).map(blow).collect(),
            (0..MAX_STRUCK as u32).map(struck).collect(),
        );
        assert!(encode(&full).len() <= code_mods::players::ENEMY_BYTES);
        assert_eq!(decode(&encode(&full)), Some(full));
    }

    #[test]
    fn a_drawn_enemy_s_serial_is_its_own_range() {
        assert_eq!(serial_of(5) & 0xf000, SERIAL);
        assert_eq!(serial_of(0x1005), serial_of(5));
        assert_ne!(serial_of(5), serial_of(6));
    }
}

//! Sora against the other players' Soras (host API 1.9 `duel`): Kingdom
//! Hearts: Connected's `duel_hits.rs` on this room. KHC's host ran every
//! Sora and judged every pair; here each game runs only its own Sora
//! (`other_players.rs`), so each judges its own Sora's Keyblade windows and
//! spell volumes against the HIT spheres of the others it is against, as
//! they are shown here, with KHC's rules: the attack's ATKP rows, the struck
//! Sora's hit record (hit once, the 30-tick group lock) kept on his shown
//! body here, one landing on a Sora a tick (an attack whose id his record
//! already holds does not take it, so a Magnet's long-lived volume hides no
//! other blow), guards that clash, a Reflect barrier, his flinches (hurt
//! motions 0-5) with no invulnerable frames, a blow's and a getting-up's
//! frames kept, and a Magnet that pulls him toward it. What landed goes to
//! the struck player's game (the mod carries it, `duel_hits` /
//! `duel_take`), which takes it on its own Sora with his own defence, HP,
//! abilities and reactions, KHC's damage rule on top (attacks x3, magic
//! x1.5, no hit over 40 % of his max HP: `code_mods::duel::Rules`), as the
//! host's enemies' blows on a guest are taken (`shared_enemies.rs`). The
//! duel's difficulty is Standard (x1). [rewrite design: the original has no
//! multiplayer]

use super::party_room;
use super::rival::{Control, Rival};
use super::room_state::Game;
use super::shared_said::{self, Queue, Said, Taken};
use super::{EffectRequest, HitContainer, ensure_attack_rows, magic_room, params_of};
use bevy::prelude::*;
use code_mods::duel::{self as api, Rules};
use player::{Action, abilities, combat, magic};
use std::collections::{BTreeMap, HashMap};

/// The bytes' first byte: their version.
pub(super) const FORMAT: u8 = 2;
/// Ticks a blow is sent again for (a packet may be lost; the struck game
/// takes each once), and may be old when it comes: after half a second its
/// Sora is long doing something else.
const HIT_RESENT: u64 = 30;
/// Blows one message holds at most (one packet of the network's holds them).
const MAX_HITS: usize = 8;
/// The guard's invulnerability after it took a blow (KHC, as against the
/// battle enemies).
const GUARD_INVULNERABLE: f32 = 80.;
/// The cups' bank: the match's start stinger and round sounds the mods
/// play (`sound_game`), read when a duel first starts.
const CUP_BANK: &str = "se/se007.win32.scd";

/// A blow this game's Sora landed on another player's, for that player's
/// game: what the striker's side decided (the row, its reaction and
/// direction, the striker's numbers, where it met him) and what the struck
/// side works out itself (damage, his guard's recoil, his reaction).
#[derive(Clone, Debug, PartialEq)]
pub struct Blow {
    /// The striker's game numbers its blows.
    pub serial: u32,
    /// Ticks since it landed.
    pub age: u8,
    /// His guard took it (a guard window, or his Reflect when `barrier`),
    /// with the two rows' reactions to the clash (ATKP +0x13).
    pub guarded: bool,
    pub barrier: bool,
    pub guard_refact: u8,
    pub refact_other: u8,
    pub atkp: u16,
    pub spell: bool,
    /// The ATKP row his record chose, as the damage routine reads it.
    pub params: combat::AttackParams,
    pub attacker: combat::AttackerStats,
    /// The reaction, its direction (a Magnet's toward the spell) and push.
    pub hit: player::Hit,
    pub contact: [f32; 3],
    pub away: [f32; 3],
    pub attacker_at: [f32; 3],
    /// The hit sound as the striker's game resolved it (-1: none), and the
    /// ATKP spark.
    pub sound: i32,
    pub effect: u8,
    pub random: u8,
}

/// Bytes of one blow.
/// (serial, age, flags and the two refacts, ATKP; the row: power, six bytes,
/// knockback; the striker: fourteen numbers and his bits; the reaction:
/// three bytes, direction, knockback; three places; sound, spark.)
const ONE: usize = 4 + 1 + 3 + 2 + (2 + 6 + 4) + (14 * 4 + 1) + (3 + 8 + 4) + 36 + 4 + 2;

/// (`shared_fight` writes and reads its blows with these two as well.)
#[derive(Default)]
pub(super) struct Writer(Vec<u8>);

impl Writer {
    pub fn into_bytes(self) -> Vec<u8> {
        self.0
    }
    pub fn len(&self) -> usize {
        self.0.len()
    }
    pub fn u32(&mut self, v: u32) {
        self.0.extend(v.to_le_bytes());
    }
    pub fn u8(&mut self, v: u8) {
        self.0.push(v);
    }
    pub fn u16(&mut self, v: u16) {
        self.0.extend(v.to_le_bytes());
    }
    pub fn i16(&mut self, v: i16) {
        self.0.extend(v.to_le_bytes());
    }
    pub fn i32(&mut self, v: i32) {
        self.0.extend(v.to_le_bytes());
    }
    pub fn f32(&mut self, v: f32) {
        self.0.extend(v.to_le_bytes());
    }
}

pub(super) struct Reader<'a> {
    b: &'a [u8],
    at: usize,
}

impl<'a> Reader<'a> {
    pub fn new(b: &'a [u8]) -> Reader<'a> {
        Reader { b, at: 0 }
    }
    /// What was not read yet.
    pub fn rest(&self) -> &'a [u8] {
        &self.b[self.at..]
    }
    /// Everything was read.
    pub fn done(&self) -> bool {
        self.at == self.b.len()
    }
    pub fn u32(&mut self) -> Option<u32> {
        Some(self.i32()? as u32)
    }
    fn take(&mut self, n: usize) -> Option<&[u8]> {
        let s = self.b.get(self.at..self.at + n)?;
        self.at += n;
        Some(s)
    }
    pub fn u8(&mut self) -> Option<u8> {
        Some(self.take(1)?[0])
    }
    pub fn u16(&mut self) -> Option<u16> {
        let s = self.take(2)?;
        Some(u16::from_le_bytes([s[0], s[1]]))
    }
    pub fn i16(&mut self) -> Option<i16> {
        Some(self.u16()? as i16)
    }
    pub fn i32(&mut self) -> Option<i32> {
        let s = self.take(4)?;
        Some(i32::from_le_bytes([s[0], s[1], s[2], s[3]]))
    }
    pub fn f32(&mut self) -> Option<f32> {
        Some(f32::from_bits(self.i32()? as u32)).filter(|v| v.is_finite())
    }
    pub fn v3(&mut self) -> Option<[f32; 3]> {
        Some([self.f32()?, self.f32()?, self.f32()?])
    }
}

/// A striker's numbers: fourteen, and his bits.
pub(super) fn put_stats(w: &mut Writer, a: &combat::AttackerStats) {
    let m = &a.mods;
    for v in [
        a.strength,
        a.magic,
        a.max,
        a.min,
        m.berserk_strength,
        m.element_percent[0],
        m.element_percent[1],
        m.element_percent[2],
        m.combo_step,
        m.ground_limit,
        m.air_limit,
        m.combo_boost,
        m.air_combo_boost,
        m.reaction_boost,
    ] {
        w.i32(v);
    }
    w.u8(u8::from(m.player_type)
        | u8::from(m.mp_charging) << 1
        | u8::from(m.combo_boost_enabled) << 2
        | u8::from(m.air_combo_boost_enabled) << 3
        | u8::from(m.reaction_boost_enabled) << 4);
}

pub(super) fn get_stats(r: &mut Reader) -> Option<combat::AttackerStats> {
    let mut n = [0i32; 14];
    for v in &mut n {
        *v = r.i32()?;
    }
    let bits = r.u8()?;
    Some(combat::AttackerStats {
        strength: n[0],
        magic: n[1],
        max: n[2],
        min: n[3],
        mods: combat::AttackerMods {
            player_type: bits & 1 != 0,
            mp_charging: bits & 2 != 0,
            berserk_strength: n[4],
            element_percent: [n[5], n[6], n[7]],
            combo_step: n[8],
            ground_limit: n[9],
            air_limit: n[10],
            combo_boost: n[11],
            air_combo_boost: n[12],
            reaction_boost: n[13],
            combo_boost_enabled: bits & 4 != 0,
            air_combo_boost_enabled: bits & 8 != 0,
            reaction_boost_enabled: bits & 16 != 0,
        },
    })
}

impl Blow {
    fn put(&self, w: &mut Writer) {
        w.0.extend(self.serial.to_le_bytes());
        w.u8(self.age);
        w.u8(u8::from(self.guarded) | u8::from(self.barrier) << 1 | u8::from(self.spell) << 2);
        w.u8(self.guard_refact);
        w.u8(self.refact_other);
        w.u16(self.atkp);
        let p = &self.params;
        w.u16(p.power);
        for v in [
            p.stat,
            p.element,
            p.reaction,
            p.attack_type,
            p.combo_kind,
            p.flags,
        ] {
            w.u8(v);
        }
        w.i16(p.knockback[0]);
        w.i16(p.knockback[1]);
        put_stats(w, &self.attacker);
        let h = &self.hit;
        w.u8(h.reaction);
        w.u8(h.original);
        w.u8(u8::from(h.high));
        w.f32(h.direction[0]);
        w.f32(h.direction[1]);
        w.i16(h.knockback[0]);
        w.i16(h.knockback[1]);
        for v in self
            .contact
            .iter()
            .chain(&self.away)
            .chain(&self.attacker_at)
        {
            w.f32(*v);
        }
        w.i32(self.sound);
        w.u8(self.effect);
        w.u8(self.random);
    }

    fn get(r: &mut Reader) -> Option<Blow> {
        let serial = r.i32()? as u32;
        let age = r.u8()?;
        let flags = r.u8()?;
        let guard_refact = r.u8()?;
        let refact_other = r.u8()?;
        let atkp = r.u16()?;
        let power = r.u16()?;
        let [stat, element, reaction, attack_type, combo_kind, flags_row] = [(); 6].map(|_| r.u8());
        let params = combat::AttackParams {
            power,
            stat: stat?,
            element: element?,
            reaction: reaction?,
            knockback: [r.i16()?, r.i16()?],
            attack_type: attack_type?,
            combo_kind: combo_kind?,
            flags: flags_row?,
        };
        let attacker = get_stats(r)?;
        let hit = player::Hit {
            reaction: r.u8()?,
            original: r.u8()?,
            high: r.u8()? != 0,
            // (A heading: a longer one would send him off for ever.)
            direction: [r.f32()?.clamp(-1., 1.), r.f32()?.clamp(-1., 1.)],
            knockback: [r.i16()?, r.i16()?],
        };
        Some(Blow {
            serial,
            age,
            guarded: flags & 1 != 0,
            barrier: flags & 2 != 0,
            spell: flags & 4 != 0,
            guard_refact,
            refact_other,
            atkp,
            params,
            attacker,
            hit,
            contact: r.v3()?,
            away: r.v3()?,
            attacker_at: r.v3()?,
            sound: r.i32()?,
            effect: r.u8()?,
            random: r.u8()?,
        })
    }
}

/// The bytes of a list of blows (`duel_hits`).
pub fn encode(blows: &[Blow]) -> Vec<u8> {
    let blows = &blows[..blows.len().min(MAX_HITS)];
    let mut w = Writer(Vec::with_capacity(2 + blows.len() * ONE));
    w.u8(FORMAT);
    w.u8(blows.len() as u8);
    for b in blows {
        b.put(&mut w);
    }
    w.0
}

pub fn decode(bytes: &[u8]) -> Option<Vec<Blow>> {
    let mut r = Reader { b: bytes, at: 0 };
    if r.u8()? != FORMAT {
        return None;
    }
    let n = usize::from(r.u8()?).min(MAX_HITS);
    let blows = (0..n)
        .map(|_| Blow::get(&mut r))
        .collect::<Option<Vec<_>>>()?;
    (r.at == bytes.len()).then_some(blows)
}

/// The duel's state between ticks.
#[derive(Resource, Default)]
pub struct DuelHits {
    /// Each swing sphere's centre last tick, for this tick's sweep.
    previous: HashMap<(u64, usize), Vec3>,
    /// Blows landed lately, by the slot of the one struck.
    sent: BTreeMap<u8, Queue<Blow>>,
    /// Blows taken lately, by the striker's slot.
    taken: HashMap<u8, Taken>,
    /// A duel was on last tick.
    on: bool,
    /// The cups' bank: tried, and its reading.
    bank_tried: bool,
    bank_job: Option<std::thread::JoinHandle<Result<Vec<u8>, String>>>,
    /// The field runs at the mod's speed (host API 1.11).
    slowed: bool,
}

/// An attack window this tick: instance key, ATKP, sphere centres and
/// radii, and the Keyblade it plays on (2: his own kit).
type Window = (u64, u16, Vec<(Vec3, f32)>, usize);
/// A HIT sphere this tick: centre, radius, high.
type Sphere = (Vec3, f32, bool);

/// KHC `duel_hits::windows` for this game's Sora (slot 0), and his body's
/// attack windows on his attack shapes (`enemy_battle_hits::sora_volumes`).
fn own_windows(game: &mut Game) -> Vec<Window> {
    let mut out = Vec::new();
    let p = &game.sora.player;
    let Some(&clip) = game.poses.get(&p.pose_key()) else {
        return out;
    };
    let Some(rt) = game.enemy.as_mut() else {
        return out;
    };
    let cp = &game.clip_poses[clip];
    let frame = p.motion_frame(&game.clips) as usize;
    let at = Vec3::from_array(p.position);
    let turn = Quat::from_rotation_y(p.yaw);
    let started = game.hit_state.action_started;
    let key =
        |hand: u64, w: usize| 1 << 62 | (started & 0xff_ffff_ffff) << 7 | hand << 5 | w as u64;
    for (hand, (blade, weapon, hits)) in [
        (&cp.blade, &cp.weapon, &cp.hits),
        (&cp.blade2, &cp.weapon2, &cp.hits2),
    ]
    .into_iter()
    .enumerate()
    {
        if blade.is_empty() || weapon.is_empty() {
            continue;
        }
        let f = frame.min(blade.len() - 1);
        let to_model = weapon[f.min(weapon.len() - 1)] * blade[f];
        for (w, &(start, end, atkp, group)) in hits.iter().enumerate() {
            if (frame as u32) < start || frame as u32 > end || !ensure_attack_rows(rt, atkp, 0) {
                continue;
            }
            let spheres = rt.blade[hand]
                .get(&group)
                .into_iter()
                .flatten()
                .map(|&(offset, radius)| (at + turn * to_model.transform_point3(offset), radius))
                .collect();
            out.push((key(hand as u64, w), atkp, spheres, hand));
        }
    }
    if let Some(bones) = cp.body.get(frame.min(cp.body.len().saturating_sub(1))) {
        for (w, &(start, end, atkp, group)) in cp.actor_hits.iter().enumerate() {
            if frame < start as usize || frame >= end as usize || !ensure_attack_rows(rt, atkp, 0) {
                continue;
            }
            let spheres = game
                .sora_record
                .sora_attack
                .get(&group)
                .into_iter()
                .flatten()
                .filter_map(|s| Some((s.centre(bones, at, turn)?, s.radius)))
                .collect();
            out.push((key(2, w), atkp, spheres, 2));
        }
    }
    out
}

/// A shown Sora's clip poses, frame and place.
fn shown_pose(r: &Rival) -> Option<(&super::clip_poses::ClipPoses, usize, Vec3, Quat)> {
    let p = &r.fighter.player;
    let o = &r.own;
    let cp = o
        .poses
        .get(&p.pose_key())
        .and_then(|&c| o.clip_poses.get(c))?;
    Some((
        cp,
        p.motion_frame(&o.clips) as usize,
        Vec3::from_array(p.position),
        Quat::from_rotation_y(p.yaw),
    ))
}

/// KHC `duel_hits::body`: a shown Sora's HIT spheres.
fn body(r: &Rival) -> Vec<Sphere> {
    let Some((cp, frame, at, turn)) = shown_pose(r) else {
        return Vec::new();
    };
    let Some(bones) = cp.body.get(frame.min(cp.body.len().saturating_sub(1))) else {
        return Vec::new();
    };
    r.own
        .body
        .iter()
        .filter_map(|&(b, offset, radius, high)| {
            let m = bones.get(&b)?;
            Some((at + turn * m.transform_point3(offset), radius, high))
        })
        .collect()
}

/// A shown Sora's guard windows (ATKP kind 2 or 3): ATKP and spheres.
fn guards(rt: &mut super::room_enemy::EnemyRuntime, r: &Rival) -> Vec<(u16, Vec<(Vec3, f32)>)> {
    let Some((cp, frame, at, turn)) = shown_pose(r) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for (hand, (blade, weapon, hits)) in [
        (&cp.blade, &cp.weapon, &cp.hits),
        (&cp.blade2, &cp.weapon2, &cp.hits2),
    ]
    .into_iter()
    .enumerate()
    {
        if blade.is_empty() || weapon.is_empty() {
            continue;
        }
        let f = frame.min(blade.len() - 1);
        let to_model = weapon[f.min(weapon.len() - 1)] * blade[f];
        for &(start, end, atkp, group) in hits {
            if (frame as u32) < start || frame as u32 > end || !ensure_attack_rows(rt, atkp, 0) {
                continue;
            }
            if !matches!(rt.rows[&atkp].kind, 2 | 3) {
                continue;
            }
            let spheres = r.own.blades[hand]
                .get(&group)
                .into_iter()
                .flatten()
                .map(|&(offset, radius)| (at + turn * to_model.transform_point3(offset), radius))
                .collect();
            out.push((atkp, spheres));
        }
    }
    out
}

/// FUN_1403d1f40's cone (KHC `in_cone`): the other attack's owner within
/// the reflect range of this attack's facing.
fn in_cone(row: &data::battle_tables::Attack, facing: Vec3, v: Vec3) -> bool {
    if row.reflect_range == 0 {
        return true;
    }
    let turn = Quat::from_rotation_y((row.reflect_angle as f32 * 2.).to_radians());
    v.dot(turn * facing) < -(row.reflect_range as f32).to_radians().cos()
}

/// The first of a Sora's guard volumes (Reflect) the points meet: the
/// contact (KHC `guard_volume`).
fn guard_volume(volumes: &[magic::Volume], points: &[[f32; 3]], radius: f32) -> Option<Vec3> {
    volumes
        .iter()
        .filter(|v| matches!(v.role, magic::Role::Guard))
        .find_map(|g| {
            points.iter().find_map(|&c| {
                combat::volume_hits_sphere(g.centre, g.radius, g.height, c, radius)
                    .then(|| Vec3::from_array(c))
            })
        })
}

/// KHC `ruleset::untouchable` (the KH2 rule): a Sora takes the other's
/// combo as an enemy takes his, so his flinches (hurt motions 0-5) have no
/// invulnerable frames; a blow, its landing, the recovery, the knock-out,
/// dodges and attacks with frames of their own keep theirs.
pub fn untouchable(p: &player::Player, clips: &player::Clips) -> bool {
    if p.invulnerable > 0. {
        return true;
    }
    if matches!(p.action, Action::Hurt(i) if i < player::hurt::BLOW[0]) {
        return false;
    }
    p.range_invulnerable(clips)
}

/// A blow found this tick, before the record has its say.
struct Found {
    victim: usize,
    instance: u64,
    atkp: u16,
    sub: u8,
    /// The spell volume's key, its direction and centre.
    spell: Option<u64>,
    moving: Option<Vec3>,
    centre: Option<Vec3>,
    high: bool,
    contact: Vec3,
    hand: usize,
    guarded: bool,
    barrier: bool,
    guard_refact: u8,
    /// A party member's (a summon's, a limit's partner's) own numbers.
    stats: Option<combat::AttackerStats>,
}

/// Another attack volume of this Sora's side: a created move's, a code
/// mod's, his party's (a summon's, a limit's), as the room's enemies are
/// struck by them (`enemy_battle_hits::push_other_volumes`).
struct OtherVolume {
    key: u64,
    atkp: u16,
    sub: u8,
    spheres: Vec<(Vec3, f32, f32, Option<Vec3>)>,
    moving: Option<Vec3>,
    stats: Option<combat::AttackerStats>,
}

/// This Sora's side's other attack volumes this tick (KHC's duel judged
/// only Keyblade, body and spells; here every attack that strikes the
/// room's enemies strikes the duel's Soras too). [Duel rule]
fn other_volumes(game: &Game) -> Vec<OtherVolume> {
    let mut out = Vec::new();
    let mr = &game.move_runner;
    for (key, atkp, spheres) in mr.volumes.iter().cloned() {
        out.push(OtherVolume {
            key,
            atkp,
            sub: 0,
            spheres: spheres
                .into_iter()
                .map(|(c, r, h)| (c, r, h, None))
                .collect(),
            moving: mr.moving(key).map(Vec3::from_array),
            stats: None,
        });
    }
    for (key, atkp, spheres) in game.mod_attacks.iter().cloned() {
        out.push(OtherVolume {
            key,
            atkp,
            sub: 0,
            spheres: spheres
                .into_iter()
                .map(|(c, r, h)| (c, r, h, None))
                .collect(),
            moving: None,
            stats: None,
        });
    }
    for pv in &game.party_state.party_volumes {
        out.push(OtherVolume {
            key: pv.key,
            atkp: pv.atkp,
            sub: pv.sub,
            spheres: pv.spheres.clone(),
            moving: pv.moving,
            stats: (pv.member != party_room::SCENE_MEMBER).then_some(pv.stats),
        });
    }
    out
}

/// The tick the field simulated (`simulate` has advanced the clock; the
/// shared retire keeps the ids of instances seen on it).
fn simulated(tick: u64) -> u64 {
    tick.saturating_sub(1)
}

/// After this Sora moved (and his state went to the mods): the blows the
/// mods handed over land on him, then his own blows on the others are
/// found and handed to the mods.
pub fn tick(mut duel: ResMut<DuelHits>, mut game: ResMut<Game>) {
    let game = &mut *game;
    let duel = &mut *duel;
    let settings = api::settings();
    let tick = game.tick;
    // [Duel rule] A duel keeps the room as KHC's did: it never pauses, no
    // door takes Sora away, a knock-out is not the end (he lies there until
    // the mod's next round, `room_enemy::ko_refill`).
    game.versus = settings.is_some();
    if settings.is_some() != duel.on {
        duel.on = settings.is_some();
        duel.previous.clear();
        duel.sent.clear();
        // [Duel rule] Knocked out as it ends: he stands up for the field,
        // where he would be a fallen player (or the game over) for a match
        // that is done.
        if !duel.on && game.sora.vitals.hp == 0 {
            refill(game);
            game.event(serde_json::json!({"event":"duel_refill","tick":tick,"ended":true}));
        }
        game.event(serde_json::json!({"event":"duel","tick":tick,"on":duel.on,
            "rules":settings.map(|(m, r)| serde_json::json!({"slots":m,"damage":r.damage,
                "magic":r.magic,"cap":r.hit_cap,"defender_wins":r.defender_wins}))}));
    }
    // [Duel rule] Nobody is Invincible in a duel (F3's cheat, which the
    // unattended tours also turn on): KHC's duel has no such thing.
    if duel.on && game.unattended.cheats.invincible {
        game.unattended.cheats.invincible = false;
        game.event(serde_json::json!({"event":"duel_invincible_off","tick":tick}));
    }
    if api::take_refill() {
        refill(game);
        game.event(serde_json::json!({"event":"duel_refill","tick":tick}));
    }
    // KHC `duel_match_room`'s K.O. slow motion (DAT_140717424, the field's
    // speed): the mod asks, the field steps that much slower; given back
    // when it stops asking or the duel ends.
    match api::speed() {
        Some(k) => {
            if !duel.slowed {
                game.event(serde_json::json!({"event":"duel_speed","tick":tick,"speed":k}));
            }
            duel.slowed = true;
            game.battle_rules.game_speed = k;
        }
        None if duel.slowed => {
            duel.slowed = false;
            game.battle_rules.game_speed = 1.;
            game.event(serde_json::json!({"event":"duel_speed","tick":tick,"speed":1.}));
        }
        None => {}
    }
    // The mod's system effects (KHC: the flash on both Soras at GO, the
    // sparkle on the winner).
    for (id, at) in api::effects() {
        game.fx_state.effect_queue.push(EffectRequest::System {
            id,
            at: Vec3::from_array(at),
        });
        game.event(serde_json::json!({"event":"duel_effect","tick":tick,"id":id,"at":at}));
    }
    let Some((mask, rules)) = settings else {
        for slot in 1..code_mods::players::SLOTS as u8 {
            api::set_out(slot, None);
        }
        return;
    };
    for (slot, bytes) in api::incoming() {
        match decode(&bytes) {
            Some(blows) => {
                for b in blows {
                    if duel.taken.entry(slot).or_default().first(b.serial) {
                        take(game, &rules, slot, &b, tick);
                    }
                }
            }
            None => game.event(serde_json::json!({"event":"duel_hits_unread","tick":tick,
                "slot":slot,"bytes":bytes.len()})),
        }
    }
    let against = |r: &Rival| r.control == Control::Remote && mask & 1 << r.slot.min(7) != 0;
    strike(duel, game, &against, tick);
    // Each shown Sora's record advances once a tick (FUN_1403cf4b0), as
    // the room Sora's does in combat_tick: an attack's interval slots
    // re-arm it (KHC).
    for r in game.rivals.iter_mut().filter(|r| against(r)) {
        r.fighter.vitals.record.tick(1., false);
    }
    for slot in 1..code_mods::players::SLOTS as u8 {
        let blows: Vec<Blow> = duel.sent.get_mut(&slot).map_or_else(Vec::new, |q| {
            let due = shared_said::due(q, tick, MAX_HITS, HIT_RESENT);
            due.into_iter().map(|(age, b)| Blow { age, ..b }).collect()
        });
        api::set_out(slot, (!blows.is_empty()).then(|| encode(&blows)));
    }
}

/// KHC `duel_hits::tick`'s search and `land`'s striker side, for this
/// game's Sora against the shown Soras `against` takes.
fn strike(duel: &mut DuelHits, game: &mut Game, against: &dyn Fn(&Rival) -> bool, tick: u64) {
    let alive = game.sora.vitals.hp > 0;
    let windows = if alive { own_windows(game) } else { Vec::new() };
    let spells: Vec<magic::Volume> = if alive {
        game.magic
            .as_ref()
            .map(|m| {
                m.volumes
                    .iter()
                    .filter(|v| matches!(v.role, magic::Role::Damage))
                    .cloned()
                    .collect()
            })
            .unwrap_or_default()
    } else {
        Vec::new()
    };
    let others = if alive {
        other_volumes(game)
    } else {
        Vec::new()
    };
    let Some(rt) = game.enemy.as_mut() else {
        return;
    };
    let mine = Vec3::from_array(game.sora.player.position);
    let my_facing = Vec3::new(game.sora.player.yaw.sin(), 0., game.sora.player.yaw.cos());
    // Each one's spheres, guard windows and barriers as shown here.
    struct Victim {
        at: Vec3,
        facing: Vec3,
        bodies: Vec<Sphere>,
        guards: Vec<(u16, Vec<(Vec3, f32)>)>,
        barriers: Vec<magic::Volume>,
    }
    let victims: Vec<Option<Victim>> = game
        .rivals
        .iter()
        .map(|r| {
            (against(r) && r.fighter.vitals.hp > 0).then(|| Victim {
                at: Vec3::from_array(r.fighter.player.position),
                facing: Vec3::new(r.fighter.player.yaw.sin(), 0., r.fighter.player.yaw.cos()),
                bodies: body(r),
                guards: guards(rt, r),
                barriers: r
                    .own
                    .magic
                    .as_ref()
                    .map(|m| {
                        m.volumes
                            .iter()
                            .filter(|v| matches!(v.role, magic::Role::Guard))
                            .cloned()
                            .collect()
                    })
                    .unwrap_or_default(),
            })
        })
        .collect();
    let records: Vec<combat::HitRecord> = game
        .rivals
        .iter()
        .map(|r| r.fighter.vitals.record.clone())
        .collect();
    let mut found: Vec<Found> = Vec::new();
    let mut seen = HashMap::new();
    for (instance, atkp, spheres, hand) in &windows {
        let Some(row) = rt.rows.get(atkp).copied() else {
            continue;
        };
        // Guard windows only clash.
        if matches!(row.kind, 2 | 3) {
            continue;
        }
        for (v, victim) in victims.iter().enumerate() {
            let Some(victim) = victim else { continue };
            if found.iter().any(|f| f.victim == v) {
                continue;
            }
            if rt
                .instance_ids
                .get(instance)
                .is_some_and(|&(aid, _)| records[v].has(aid))
            {
                continue;
            }
            let to_attacker = ((mine - victim.at) * Vec3::new(1., 0., 1.)).normalize_or_zero();
            for (i, &(centre, radius)) in spheres.iter().enumerate() {
                let from = *seen
                    .entry((*instance, i))
                    .or_insert_with(|| duel.previous.get(&(*instance, i)).copied());
                let points = combat::swept(centre.to_array(), from.map(|p| p.to_array()), radius);
                // His live guard windows meet the swing first.
                let guard_hit = victim.guards.iter().find_map(|(g_atkp, g_spheres)| {
                    let g_row = rt.rows.get(g_atkp)?;
                    let pair = (g_row.kind.min(row.kind), g_row.kind.max(row.kind));
                    let clashes = matches!(pair, (0, 0) | (0, 2) | (0, 3) | (1, 3))
                        && in_cone(g_row, victim.facing, -to_attacker)
                        && in_cone(&row, my_facing, to_attacker);
                    if !clashes {
                        return None;
                    }
                    points.iter().find_map(|&c| {
                        g_spheres
                            .iter()
                            .find(|(g, gr)| combat::spheres_overlap(c, radius, g.to_array(), *gr))
                            .map(|(g, _)| (*g, g_row.refact_self))
                    })
                });
                // His Reflect barrier takes it too.
                let barrier = guard_volume(&victim.barriers, &points, radius);
                if let Some((at, refact)) = guard_hit.or(barrier.map(|b| (b, 0))) {
                    found.push(Found {
                        victim: v,
                        instance: *instance,
                        atkp: *atkp,
                        sub: 0,
                        spell: None,
                        moving: None,
                        centre: None,
                        high: true,
                        contact: at,
                        hand: *hand,
                        guarded: true,
                        barrier: guard_hit.is_none(),
                        guard_refact: refact,
                        stats: None,
                    });
                    break;
                }
                if let Some(&(b, _, high)) = points.iter().find_map(|&c| {
                    victim
                        .bodies
                        .iter()
                        .find(|(b, r, _)| combat::spheres_overlap(c, radius, b.to_array(), *r))
                }) {
                    found.push(Found {
                        victim: v,
                        instance: *instance,
                        atkp: *atkp,
                        sub: 0,
                        spell: None,
                        moving: None,
                        centre: None,
                        high,
                        contact: b,
                        hand: *hand,
                        guarded: false,
                        barrier: false,
                        guard_refact: 0,
                        stats: None,
                    });
                    break;
                }
            }
        }
    }
    // Spell volumes (YS::ATTACK_MAGIC): the damaging ones against the HIT
    // spheres (one landing a Sora a tick), a barrier first.
    for vol in &spells {
        if !ensure_attack_rows(rt, vol.atkp, vol.sub) {
            continue;
        }
        // The same attack as against the room's enemies (one id).
        let instance = magic_room::KEY_BASE | vol.key;
        rt.instance_seen.insert(instance, simulated(tick));
        for (v, victim) in victims.iter().enumerate() {
            let Some(victim) = victim else { continue };
            if found.iter().any(|f| f.victim == v) {
                continue;
            }
            if rt
                .instance_ids
                .get(&instance)
                .is_some_and(|&(aid, _)| records[v].has(aid))
            {
                continue;
            }
            let points = combat::swept_volume(vol.centre, vol.previous, vol.radius, vol.height);
            let barrier = guard_volume(&victim.barriers, &points, vol.radius);
            let body_hit = points.iter().find_map(|&c| {
                victim.bodies.iter().find(|(b, r, _)| {
                    combat::volume_hits_sphere(c, vol.radius, vol.height, b.to_array(), *r)
                })
            });
            let (contact, high, guarded) = match (barrier, body_hit) {
                (Some(at), _) => (at, true, true),
                (None, Some(&(b, _, high))) => (b, high, false),
                (None, None) => continue,
            };
            found.push(Found {
                victim: v,
                instance,
                atkp: vol.atkp,
                sub: vol.sub,
                spell: Some(vol.key),
                moving: vol.moving.map(Vec3::from_array),
                centre: Some(Vec3::from_array(vol.centre)),
                high,
                contact,
                hand: 0,
                guarded,
                barrier: guarded,
                guard_refact: 0,
                stats: None,
            });
        }
    }
    // The side's other volumes, as a spell's: a barrier first, then the
    // HIT spheres, one landing a Sora a tick.
    for o in &others {
        if !ensure_attack_rows(rt, o.atkp, o.sub) || matches!(rt.rows[&o.atkp].kind, 2 | 3) {
            continue;
        }
        rt.instance_seen.insert(o.key, simulated(tick));
        for (v, victim) in victims.iter().enumerate() {
            let Some(victim) = victim else { continue };
            if found.iter().any(|f| f.victim == v)
                || rt
                    .instance_ids
                    .get(&o.key)
                    .is_some_and(|&(aid, _)| records[v].has(aid))
            {
                continue;
            }
            let hit = o.spheres.iter().find_map(|&(c, r, h, previous)| {
                let points =
                    combat::swept_volume(c.to_array(), previous.map(|p| p.to_array()), r, h);
                if let Some(at) = guard_volume(&victim.barriers, &points, r) {
                    return Some((at, true, true));
                }
                points.iter().find_map(|&p| {
                    victim
                        .bodies
                        .iter()
                        .find(|(b, br, _)| combat::volume_hits_sphere(p, r, h, b.to_array(), *br))
                        .map(|&(b, _, high)| (b, high, false))
                })
            });
            let Some((contact, high, guarded)) = hit else {
                continue;
            };
            found.push(Found {
                victim: v,
                instance: o.key,
                atkp: o.atkp,
                sub: o.sub,
                spell: None,
                moving: o.moving,
                centre: None,
                high,
                contact,
                hand: 2,
                guarded,
                barrier: guarded,
                guard_refact: 0,
                stats: o.stats,
            });
        }
    }
    // Every swing sphere's centre this tick, for the next tick's sweep; each
    // live swing keeps its attack id, so it lands once (and again only as its
    // row's interval allows), not once a tick of contact.
    duel.previous.clear();
    for (instance, _, spheres, _) in &windows {
        rt.instance_seen.insert(*instance, simulated(tick));
        for (i, &(centre, _)) in spheres.iter().enumerate() {
            duel.previous.insert((*instance, i), centre);
        }
    }
    for f in found {
        land(duel, game, f, tick);
    }
}

/// KHC `duel_hits::land`, the striker's side: the attack's id and the
/// struck Sora's record as shown here, a guard's clash (the striker's
/// recoil) or the row the record chose; the spark and sound here, and the
/// blow for the struck player's game.
fn land(duel: &mut DuelHits, game: &mut Game, f: Found, tick: u64) {
    let slot = game.rivals[f.victim].slot;
    let victim_at = Vec3::from_array(game.rivals[f.victim].fighter.player.position);
    let attacker_at = Vec3::from_array(game.sora.player.position);
    let weapon = (f.spell.is_none() && f.hand < 2)
        .then(|| super::keyblade_sound_weapon(game, f.hand))
        .flatten();
    let Some(rt) = game.enemy.as_mut() else {
        return;
    };
    let sstm = rt.enemy.sstm;
    let Some(rows) = rt.steps.get(&(f.atkp, f.sub)).cloned() else {
        return;
    };
    let hit_sound = rt.hit_sounds.get(&f.atkp).copied();
    let spark = match f.spell {
        None => rt.hit_effects.get(&f.atkp).copied(),
        // A spell's row names its own spark.
        Some(_) => Some((rows[0].hit_effect, rows[0].hit_effect_random)),
    };
    // The attack's id and combo group, shared with the room's other hits.
    rt.instance_seen.insert(f.instance, simulated(tick));
    let (aid, group) = *rt.instance_ids.entry(f.instance).or_insert_with(|| {
        let combo = rows[0].combo_group as i32;
        let group = if combo != 0 {
            combo
        } else {
            combat::allocate_group(&mut rt.next_group)
        };
        (rt.ids.allocate(), group)
    });
    let away =
        (f.moving.unwrap_or(victim_at - attacker_at) * Vec3::new(1., 0., 1.)).normalize_or(Vec3::Z);
    let attacker = if let Some(stats) = f.stats {
        stats
    } else {
        let p = &game.sora.player;
        let ab = &p.abilities;
        let mut a = game.sora.vitals.attacker;
        a.mods = combat::AttackerMods {
            player_type: true,
            mp_charging: p.mp_charging,
            berserk_strength: ab.berserk_strength as i32,
            element_percent: ab.element.map(i32::from),
            combo_step: p.combo.step as i32,
            ground_limit: ab.ground_combo as i32,
            air_limit: ab.air_combo as i32,
            combo_boost: ab.combo_boost as i32,
            air_combo_boost: ab.air_combo_boost as i32,
            reaction_boost: ab.reaction_boost as i32,
            combo_boost_enabled: ab.has(abilities::bit::COMBO_BOOST),
            air_combo_boost_enabled: ab.has(abilities::bit::AIR_COMBO_BOOST),
            reaction_boost_enabled: ab.has(abilities::bit::REACTION_BOOST),
        };
        a
    };
    let sound = hit_sound.filter(|&id| id >= 0).map(|id| {
        let (id, _) = super::object_sound(id as u32, victim_at.to_array(), weapon);
        id
    });
    let (effect, random) = spark.unwrap_or((0, 0));
    let mut blow = Blow {
        serial: 0,
        age: 0,
        guarded: f.guarded,
        barrier: f.barrier,
        guard_refact: f.guard_refact,
        refact_other: rows[0].refact_other,
        atkp: f.atkp,
        spell: f.spell.is_some(),
        params: params_of(&rows[0]),
        attacker,
        hit: player::Hit {
            reaction: 0,
            original: 0,
            direction: [away.x, away.z],
            high: f.high,
            knockback: [0, 0],
        },
        contact: f.contact.to_array(),
        away: away.to_array(),
        attacker_at: attacker_at.to_array(),
        sound: sound.map_or(-1, |s| s as i32),
        effect,
        random,
    };
    let r = &mut game.rivals[f.victim];
    if r.fighter.vitals.record.has(aid) {
        return;
    }
    if f.guarded {
        r.fighter.vitals.record.mark(aid);
        // As against the battle enemies: the clash flash (system 13) when
        // either row says so or in the air, else the guard flash (11).
        let clash_only = f.guard_refact == 2 || rows[0].refact_other == 2;
        let flash = if f.barrier
            || (!clash_only
                && !r.fighter.player.action.airborne()
                && (f.guard_refact != 0 || rows[0].refact_other != 0))
        {
            11
        } else {
            13
        };
        // [KH2 ruleset] The swing's own row repels it (RefactSelf not 2 and
        // a reflect motion): the Keyblade's recoil, as off the map.
        let me = &mut game.sora.player;
        me.connected = true;
        let repelled = !f.barrier
            && f.spell.is_none()
            && rows[0].refact_self != 2
            && rows[0].reflect_motion != 0
            && me.wall_recoil(&sstm, &game.clips).is_some();
        if repelled {
            game.hit_state.action_started = tick;
        }
        game.fx_state.effect_queue.push(EffectRequest::System {
            id: flash,
            at: f.contact,
        });
        send(duel, game, slot, blow, tick);
        game.event(
            serde_json::json!({"event":"duel_guard","tick":tick,"victim":slot,
            "atkp":f.atkp,"flash":flash,"barrier":f.barrier,"repelled":repelled}),
        );
        return;
    }
    let clips = &r.own.clips;
    if r.fighter.vitals.invulnerable > 0. || untouchable(&r.fighter.player, clips) {
        r.fighter.vitals.record.hit(aid, group, false, |_| (0, 0));
        let p = &r.fighter.player;
        let why = format!("invulnerable in {:?}", p.action);
        let frames = [
            r.fighter.vitals.invulnerable,
            p.invulnerable,
            f32::from(u8::from(p.range_invulnerable(clips))),
        ];
        game.event(serde_json::json!({"event":"duel_hit_refused","tick":tick,
            "victim":slot,"atkp":f.atkp,"why":why,"frames":frames}));
        return;
    }
    let cure = matches!(rows[0].kind, 5 | 6);
    let (counted, row) = r.fighter.vitals.record.hit(aid, group, cure, |count| {
        let i = data::battle_tables::step_index(&rows, count);
        (i, rows[i].interval)
    });
    if !counted {
        game.event(serde_json::json!({"event":"duel_hit_refused","tick":tick,
            "victim":slot,"atkp":f.atkp,"why":"hit record (combo group)"}));
        return;
    }
    let attack = params_of(&rows[row]);
    blow.params = attack;
    blow.hit = match f.centre {
        // [Duel rule, KHC] A Magnet holds an enemy at a radius around the
        // spell (reaction 5); the player's reactions have no case for it,
        // so in a duel he flinches and slides toward the Magnet, stopping
        // at its hold radius (KB1..KB2's middle): the knock speed decays by
        // KNOCK_DECAY a tick, so it covers speed / (1 - decay).
        Some(centre) if combat::reaction_class(attack.reaction) == 5 => {
            let to = (centre - victim_at) * Vec3::new(1., 0., 1.);
            let hold = (f32::from(attack.knockback[0]) + f32::from(attack.knockback[1])) * 0.5;
            let speed = (to.length() - hold).max(0.) * (1. - player::actor_physics::KNOCK_DECAY);
            let toward = to.normalize_or(-away);
            player::Hit {
                reaction: 3,
                original: 3,
                direction: [toward.x, toward.z],
                high: f.high,
                knockback: [speed.round() as i16, 0],
            }
        }
        _ => player::Hit {
            reaction: attack.reaction,
            original: attack.reaction,
            direction: [away.x, away.z],
            high: f.high,
            knockback: attack.knockback,
        },
    };
    game.sora.player.connected = true;
    // The hit's sound and spark here, as the struck game plays them there.
    if let Some(id) = sound {
        game.sound_requests
            .sound_at
            .push((id, "duel_hit", f.contact.to_array()));
    }
    let spell_spark = match (f.spell, spark.filter(|s| s.0 != 0)) {
        // A spell's spark comes from the spell's own PAX.
        (Some(key), Some((effect, _))) => game.magic.as_mut().and_then(|m| {
            m.feedback.hit.push(key);
            magic_room::spark(m, key, effect, f.contact.to_array(), away.to_array(), 1)
        }),
        (Some(key), None) => {
            if let Some(m) = game.magic.as_mut() {
                m.feedback.hit.push(key);
            }
            None
        }
        (None, _) => None,
    };
    if let Some(calls) = spell_spark {
        game.fx_state.fx_calls.extend(calls);
    } else if f.spell.is_none()
        && let Some((effect, random)) = spark.filter(|s| s.0 != 0)
    {
        game.fx_state.effect_queue.push(EffectRequest::Hit {
            effect,
            random,
            contact: f.contact,
            direction: away,
            container: match f.hand {
                1 => HitContainer::Second,
                2 => HitContainer::Own,
                _ => HitContainer::Weapon,
            },
            context: 1,
            zero: false,
        });
    }
    api::count(slot, |t| t.landed += 1);
    game.event(
        serde_json::json!({"event":"duel_hit","tick":tick,"victim":slot,
        "atkp":f.atkp,"step":row,"reaction":blow.hit.reaction,"spell":f.spell.is_some(),
        "aid":aid,"group":group,"interval":rows[row].interval,"power":attack.power,
        "magic":attack.stat == 1}),
    );
    send(duel, game, slot, blow, tick);
}

/// A blow for the struck player's game, numbered.
fn send(duel: &mut DuelHits, _game: &mut Game, slot: u8, mut blow: Blow, tick: u64) {
    // (Numbered from another place each time the game starts, so that one who
    // comes back is not taken for himself before.)
    blow.serial = super::shared_fight::next_serial();
    let queue = duel.sent.entry(slot).or_default();
    queue.push_back(Said::new(tick, blow));
}

/// KHC `duel_hits::land`, the struck side, on this game's Sora: a guard's
/// recoil, or the damage by his own numbers under the duel's rule, his
/// reaction and the knock-out.
fn take(game: &mut Game, rules: &Rules, slot: u8, b: &Blow, tick: u64) {
    let Some(sstm) = game.enemy.as_ref().map(|rt| rt.enemy.sstm) else {
        return;
    };
    let refused = |game: &mut Game, why: String| {
        game.event(serde_json::json!({"event":"duel_taken_refused","tick":tick,
            "from":slot,"atkp":b.atkp,"why":why}));
    };
    if game.sora.vitals.hp <= 0 {
        return refused(game, "down".into());
    }
    if u64::from(b.age) > HIT_RESENT {
        return refused(game, format!("{} ticks old", b.age));
    }
    let contact = Vec3::from_array(b.contact);
    let away = Vec3::from_array(b.away);
    // The striker's Keyblade spark, from his shown kit here.
    let container = game
        .rivals
        .iter()
        .find(|r| r.slot == slot)
        .and_then(|r| r.own.weapon_pax.clone())
        .map_or(HitContainer::Weapon, HitContainer::Pax);
    if b.guarded {
        let mut flash = 11;
        if b.barrier {
            // Reflect took it: the barrier counts the clash, which its
            // counter tiers read.
            if let Some(m) = game.magic.as_mut()
                && let Some(key) = m
                    .volumes
                    .iter()
                    .find(|v| matches!(v.role, magic::Role::Guard))
                    .map(|v| v.key)
            {
                *m.reflected.entry(key).or_insert(0) += 1;
            }
        } else {
            let clash_only = b.guard_refact == 2 || b.refact_other == 2;
            let p = &mut game.sora.player;
            if !clash_only && !p.action.airborne() && (b.guard_refact != 0 || b.refact_other != 0) {
                // Pushed straight back from the striker, facing him.
                if p.guard_recoil([away.x, away.z], &game.clips).is_some() {
                    game.hit_state.action_started = tick;
                }
                game.sora.vitals.invulnerable = GUARD_INVULNERABLE;
            } else {
                flash = 13;
            }
        }
        game.fx_state.effect_queue.push(EffectRequest::System {
            id: flash,
            at: contact,
        });
        crate::mods::code::note_hit(crate::mods::code::HitNote {
            damage: 0,
            target: code_mods::frame::event::who::SORA,
            attacker: code_mods::frame::event::who::FRIEND,
            at: game.sora.player.position,
            guarded: true,
        });
        game.event(
            serde_json::json!({"event":"duel_guarded","tick":tick,"from":slot,
            "atkp":b.atkp,"flash":flash,"barrier":b.barrier}),
        );
        return;
    }
    // KHC `DodgePolicy`: the striker's view decides; under Defender wins a
    // Sora who cannot be hit now is missed too.
    let (player, vitals, clips) = (&mut game.sora.player, &mut game.sora.vitals, &game.clips);
    if rules.defender_wins && (vitals.invulnerable > 0. || untouchable(player, clips)) {
        let why = format!("invulnerable in {:?}", player.action);
        return refused(game, why);
    }
    let ab = &player.abilities;
    let state = combat::TargetState {
        hp: vitals.hp,
        player_type: true,
        defender: ab.defender as i32,
        damage_control: ab.damage_control,
        damage_control_ratio: 50,
        // [Duel rule] Standard: damage taken x1 whatever the room's
        // difficulty.
        difficulty: combat::Difficulty::Standard,
        antiform: player.drive.antiform(),
        leader: true,
        battle_scale: 1,
    };
    // The game's formula, then the duel's damage rule: hits on Magic take
    // the magic multiplier; every hit stops at the cap.
    let formula = combat::damage_with(&b.attacker, &b.params, &vitals.target, &state);
    let magic = b.params.stat == 1;
    let max = vitals.target.max_hp;
    let damage = rules.damage(formula, magic, max);
    let damage_motion = (10..=39).contains(&player.motion_id(clips));
    let veto = combat::kill_veto(ab.has(127), ab.has(128), vitals.hp, 0, damage_motion);
    let before = vitals.hp;
    vitals.hp = combat::apply_damage(vitals.hp, 0, max, damage, veto);
    let taken = (before - vitals.hp).max(0) as u32;
    let mut started = player.react(&b.hit, &sstm, clips).is_some();
    let hp = vitals.hp;
    if hp == 0 && player.die(clips).is_some() {
        started = true;
    }
    if started {
        game.hit_state.action_started = tick;
    }
    // [Duel rule] A Drive change ends with the knock-out: its end would
    // stand him up with full HP.
    if hp == 0 && game.drive.as_ref().is_some_and(|d| d.change.is_some()) {
        super::drive_room::end_form(game);
    }
    if b.sound >= 0 {
        game.sound_requests
            .sound_at
            .push((b.sound as u32, "duel_hit", b.contact));
    }
    // A Keyblade's spark from the striker's kit; a spell's shows on his
    // spell here.
    if b.effect != 0 && !b.spell {
        game.fx_state.effect_queue.push(EffectRequest::Hit {
            effect: b.effect,
            random: b.random,
            contact,
            direction: away,
            container,
            context: 1,
            zero: false,
        });
    }
    super::debug_menu::overlay::note_damage(
        Vec3::from_array(game.sora.player.position)
            + Vec3::Y * super::debug_menu::overlay::SORA_LABEL_HEIGHT,
        damage,
        true,
    );
    crate::mods::code::note_hit(crate::mods::code::HitNote {
        damage: taken as i32,
        target: code_mods::frame::event::who::SORA,
        attacker: code_mods::frame::event::who::FRIEND,
        at: game.sora.player.position,
        guarded: false,
    });
    api::count(slot, |t| {
        t.taken += 1;
        t.damage += taken;
    });
    game.event(
        serde_json::json!({"event":"duel_taken","tick":tick,"from":slot,
        "atkp":b.atkp,"formula":formula,"damage":damage,"taken":taken,"hp":hp,
        "reaction":b.hit.reaction,"magic":magic,"spell":b.spell,
        "capped":damage < Rules { hit_cap: 100, ..*rules }.damage(formula, magic, max)}),
    );
}

/// KHC `duel_match_room::refill`: this Sora back to full for a round: HP,
/// MP, the Drive gauge, out of any form, standing.
pub fn refill(game: &mut Game) {
    let v = &mut game.sora.vitals;
    v.hp = v.target.max_hp;
    v.ko_ticks = 0;
    v.invulnerable = 0.;
    let p = &mut game.sora.player;
    if p.dead() {
        p.revive();
        game.hit_state.action_started = game.tick;
    }
    p.mp = magic::Mp::new(p.mp.max);
    p.mp_charging = false;
    p.drive.refill();
    super::drive_room::end_form(game);
}

/// The cups' bank (KHC `duel_match_room`): read on its own thread when a
/// duel first starts, put with the room's banks when read.
pub fn bank(
    mut duel: ResMut<DuelHits>,
    gallery: Res<super::enemy_gallery::EnemyGallery>,
    audio: Option<ResMut<super::Audio>>,
    mut game: ResMut<Game>,
) {
    if !duel.bank_tried && api::settings().is_some() {
        duel.bank_tried = true;
        let source = std::sync::Arc::clone(&gallery.source);
        duel.bank_job = Some(std::thread::spawn(move || {
            data::path_lookup::Library::open(&source)
                .and_then(|mut l| l.read_limited(CUP_BANK, super::room_sound::SOUND_BANK_LIMIT))
                .map_err(|e| e.to_string())
        }));
    }
    if !duel.bank_job.as_ref().is_some_and(|j| j.is_finished()) {
        return;
    }
    let (Some(job), Some(mut audio)) = (duel.bank_job.take(), audio) else {
        return;
    };
    let bank = match job.join() {
        Ok(Ok(bytes)) => match data::scd::read(&bytes).map(|b| b.number) {
            Ok(n) if audio.banks.numbers().contains(&n) => Ok(n),
            _ => audio.banks.insert(bytes).map_err(|e| e.to_string()),
        },
        Ok(Err(e)) => Err(e),
        Err(_) => Err("the reading thread stopped".into()),
    };
    game.event(serde_json::json!({"event":"duel_bank","file":CUP_BANK,
        "bank":bank.as_ref().ok(),"error":bank.as_ref().err()}));
}

pub fn add(app: &mut crate::host::PartApp) {
    use super::extension::RoomSet;
    app.init_resource::<DuelHits>().add_systems(
        FixedUpdate,
        (
            tick.after(super::other_players::after_move)
                .after(RoomSet::SoraMove)
                .before(RoomSet::SummonTick),
            bank,
        ),
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    fn blow(serial: u32) -> Blow {
        Blow {
            serial,
            age: 3,
            guarded: false,
            barrier: false,
            guard_refact: 1,
            refact_other: 2,
            atkp: 0x1234,
            spell: true,
            params: combat::AttackParams {
                power: 30,
                stat: 1,
                element: 2,
                reaction: 4,
                knockback: [-120, 80],
                attack_type: 1,
                combo_kind: 2,
                flags: 3,
            },
            attacker: combat::AttackerStats {
                strength: 41,
                magic: 37,
                max: 99999,
                min: 1,
                mods: combat::AttackerMods {
                    player_type: true,
                    combo_step: 3,
                    combo_boost_enabled: true,
                    ..Default::default()
                },
            },
            hit: player::Hit {
                reaction: 3,
                original: 3,
                direction: [0.6, -0.8],
                high: true,
                knockback: [55, 0],
            },
            contact: [1., 2., 3.],
            away: [0.6, 0., -0.8],
            attacker_at: [-10., 0., 40.],
            sound: 500_013,
            effect: 7,
            random: 2,
        }
    }

    #[test]
    fn blows_survive_their_bytes() {
        let (a, b) = (
            blow(1),
            Blow {
                guarded: true,
                barrier: true,
                sound: -1,
                ..blow(2)
            },
        );
        let bytes = encode(&[a.clone(), b.clone()]);
        assert_eq!(bytes.len(), 2 + 2 * ONE, "the size the cap is reckoned by");
        assert!(bytes.len() <= api::HIT_BYTES);
        assert_eq!(decode(&bytes), Some(vec![a, b]));
        assert_eq!(decode(&bytes[..bytes.len() - 1]), None, "cut short");
        let mut other = bytes.clone();
        other[0] = FORMAT + 1;
        assert_eq!(decode(&other), None, "another version");
        let many: Vec<Blow> = (0..40).map(blow).collect();
        let held = encode(&many);
        // (With what the mod puts before it, in one packet of the network's.)
        assert!(held.len() <= 1152);
        assert_eq!(decode(&held).map(|v| v.len()), Some(MAX_HITS));
    }
}

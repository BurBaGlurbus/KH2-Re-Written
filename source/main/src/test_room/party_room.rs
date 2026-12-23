//! Donald and Goofy in the test room: their models, staff and shield, and
//! motions found by name in the installed archives, the behaviour of
//! `player::party_members`, the hits their weapon windows land on the enemy,
//! and the mesh presentation.
//!
//! Built: standing, walking, running, the two ground attacks and Donald's
//! four spells (`player::party_spell`: Fire, Blizzard, Thunder and Cure
//! with their effect elements, volumes, MP and heal), and the member being
//! hit (`player::party_hit`): the enemy's claws land on its HIT spheres,
//! Goofy's shield guards, the reaction motions play, a hit during a cast
//! interrupts it, and HP 0 lays the member down until the timer or a Cure
//! revives it. Air attacks, items, Limits and Goofy's Bash follow the specs
//! under `party-01`.
use super::fighter::Fighter;
use super::menu_models::MenuModel;
use super::room_area::RoomWorld;
use super::room_effects::EffectRequest;
use super::room_enemy::EnemyRuntime;
use super::room_load::{AbilitySource, ensure_attack_rows, params_of};
use super::room_state::{Game, Hud};
use super::{drive_room, game_save, party_blade, spell_fx};
use bevy::prelude::*;
use data::motion_eval::{ChainTop, World as Joint};
use data::path_lookup::Library;
use player::party_hit;
use player::party_members::{self, Follower, Target};
use player::party_motion;
use player::party_roster;
use player::party_spell;
use player::{World, combat};
use std::fs::File;
use std::sync::Arc;
use visual::pause_menu;

mod bodies;
pub use bodies::{
    Body, PartyPart, PartyRoot, PartyWeaponRoot, ShownPose, present, skinned, spawn_body,
    spawn_weapon,
};
use bodies::{bone_matrices, unbits};
mod entry;
pub use entry::{friend_places, place_at_entrance};
mod hits;
pub use hits::{heal_member, prize_rates, probe_claw, receive};
mod loading;
pub(crate) use loading::finish_replace;
pub use loading::{
    Joining, KindClips, MotionData, OpenWindow, PartyKind, ReloadSource, Reserve, apply_mod_ops,
    keep_actors, keep_reserve, load, make_reserve, mod_view, notice_texts, parse_notice,
    start_replace,
};
mod weapons;
pub use weapons::{start_reweapon, swap_weapons, weapon_object, wear};

/// The motion ids loaded for a member: idle, walk, run and the two ground
/// attacks.
const MOTIONS: [u16; 5] = [0, 1, 2, 151, 152];
/// The reaction motions, loaded when the set holds them: the flinches and
/// air flinches, the blows and their land motions, the guard bounce, the
/// DEAD motion and the get-up.
/// Goofy's Bash: the throw, the return and the shield's spin.
const BASH_MOTIONS: [u16; 3] = [192, 193, 201];
/// The motions a member's script acts may play beyond the base ones: the
/// jump, fall, land and the others below 10, and the specials' range.
const ACT_MOTIONS: [std::ops::RangeInclusive<u16>; 2] = [3..=9, 190..=230];
const REACTIONS: [u16; 15] = [10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 41, 54, 55, 43, 5];

pub struct MemberRt {
    /// Who takes this member's place when `reload` finishes (FUN_1403e90e0).
    pub replacing: Option<Reserve>,
    pub kind: Arc<PartyKind>,
    pub follower: Follower,
    /// The game tick the current attack started, for hit instance keys.
    pub started: u64,
    /// Absorbed by a Drive form (FUN_140400b20): out of the field until
    /// the revert brings it back (drive_room).
    pub stored: bool,
    /// Not in this world's party row (FUN_1403e3680 places slot k by the
    /// row's member types): out of the field (and `stored`) until a world
    /// whose row holds it.
    pub away: bool,
    /// Current and maximum HP, and MP with its charge (FUN_1403d3cf0).
    pub hp: i32,
    pub max_hp: i32,
    pub mp: player::magic::Mp,
    /// The spell act running (the act manager, obj+0x390) and the number
    /// of casts so far (keys of its effects and volumes).
    pub cast: Option<party_spell::Cast>,
    pub casts: u64,
    /// A spell attack began this tick and has no act yet.
    pub armed: bool,
    /// A cast the tour orders: record and heal slot (taken by the next
    /// tick).
    pub forced: Option<(party_members::Record, u8)>,
    /// The attacks that hit this member (obj+0xc98) and the KO marker
    /// effect (00effect element 14) while it lies down.
    pub record: combat::HitRecord,
    pub ko_fx: bool,
    /// This KO asks for the party change of the member's own Auto Change
    /// (FUN_1403c33d0); `party_change` takes it.
    pub auto_change: bool,
    /// Ticks left of a prize's heal effect (+0xd40, FUN_1403d68b0).
    pub heal_ticks: f32,
    /// The motion the running act started (`sysobj_motion_id == m` in its
    /// waits) and whether its shot was clashed by a guard last tick.
    pub cast_motion: u16,
    pub reflected: bool,
    /// The member voices and the motion and tick its frame triggers were
    /// last scanned at.
    pub voices: Option<drive_room::Voices>,
    pub voice_at: (u16, u32),
    /// Sounds this member raised this tick that play at it (the blows it
    /// takes): the room places them at its origin (`place_sounds`).
    pub sounds_out: Vec<(u32, &'static str)>,
    /// The battle lines this member asked its YS::VOICE for this tick (the
    /// sound id, the vtbl row's priority): FUN_1403d69b0 -> FUN_1403dad90 ->
    /// FUN_1403ce580, decided by `voice_slot`.
    pub voice_lines: Vec<(u32, i32)>,
    /// Frame trigger 8 of the member's own motion and of its weapon's raised
    /// this tick (`member_sound`).
    pub motion_sounds: super::member_sound::Raised,
    /// The item-use trigger of the running item motion has fired.
    pub item_fired: bool,
    /// The member's character record (abilities, item slots, frequencies).
    pub save: party_members::Save,
    /// The record's ability record (stats+0x1d0, FUN_1404014a0 and the
    /// abilities its equipment gives through FUN_1403c1190), rebuilt with
    /// `gear`.
    pub abilities: player::abilities::Abilities,
    /// The weapon object's own state: hidden, shown or fading in.
    pub weapon_draw: party_motion::WeaponDraw,
    /// What the record's weapon, armor and accessories add to its status
    /// totals (FUN_1403c1d90 through FUN_1403c1190), rebuilt when the camp
    /// closes; the level row's numbers stay in `kind`.
    pub gear: player::equipment_stats::Totals,
    /// The weapon item `kind` was built for (0: the base weapon), and the
    /// rebuild for another one while it loads.
    pub weapon_item: u16,
    pub reload: Option<(u16, std::thread::JoinHandle<Result<PartyKind, String>>)>,
    /// The rebuild is another body (`wear`), so the body is spawned again too.
    pub rebody: bool,
    /// The HUD event the gauge has not read yet (0 none, 1-3 hit, 4 heal;
    /// FUN_1403d60c0 and FUN_1403d2eb0 post it).
    pub event: u8,
    /// The Bash the object-script engine runs (Goofy's `blade` act), the
    /// shield while it is out of the hand and the attack volumes of the last
    /// tick by key (a volume that struck feeds its hit callback).
    pub blade: Option<party_blade::Blade>,
    pub shield: Option<party_blade::Shield>,
    pub bash_keys: Vec<(u64, usize)>,
    /// A party limit's scene drives the member this tick (party_limit).
    pub limit: Option<party_members::Scripted>,
    /// obj+0xd70: frames no attack can hit it (FUN_1403d65a0), set by a
    /// warp (FUN_1403d7e40, 30) and run down a frame at a time.
    pub guard_frames: f32,
    /// The battle style's targeting (FUN_1401b8910) and the enemy that hit
    /// the member last (obj+0xf88), by candidate key.
    pub targeting: player::party_style::Targeting,
    pub attacker: Option<u64>,
    /// What the member stood on after its last move (obj+0x9d8): an object
    /// mesh's owner and index.
    pub riding: Option<(u64, usize)>,
    /// The controller start and frame the motion's frame triggers were last
    /// scanned at (the elements they start).
    pub fx_at: Option<(u32, f32)>,
}

/// `FUN_1403d60c0`'s gauge event of a hit: a dead member or a blow-class
/// reaction (4, 7, 9, 0xb, 0xf, 0x11) is 3, a flinch class (3, 6, 8, 10,
/// 0xd, 0x10, 0x12) 2, any other that reacts or hurts 1.
fn gauge_event(dead: bool, reaction: u8, damage: i32) -> u8 {
    if dead {
        return 3;
    }
    match reaction {
        3 | 6 | 8 | 10 | 0xd | 0x10 | 0x12 => 2,
        4 | 7 | 9 | 0xb | 0xf | 0x11 => 3,
        0 if damage < 1 => 0,
        _ => 1,
    }
}

/// An item the party used, waiting out `DAT_140623bcc` (30 ticks) before it
/// heals (`FUN_1403f6790` queues it, `FUN_1403f6960` runs it).
pub struct PendingItem {
    pub delay: f32,
    pub item: u16,
    /// The party slot it is for (0 Sora, 1 Donald, 2 Goofy).
    pub target: u8,
    /// The user's Item Boost (percent added to 100).
    pub boost: u16,
}

/// The wait between the use trigger and the heal (`DAT_140623bcc`).
const ITEM_DELAY: f32 = 30.;

/// The items that heal the whole party (`FUN_1403c4780`: 5, 6, 7, 0x83).
fn heals_all(item: u16) -> bool {
    matches!(item, 5..=7 | 0x83)
}

fn matrix(m: &[u32; 16], root: Vec3) -> Mat4 {
    let mut m = Mat4::from_cols_array(&m.map(f32::from_bits));
    m.w_axis -= root.extend(0.);
    m
}

/// Instance keys of party attack windows live above Sora's and the spells'.
const KEY_BASE: u64 = 1 << 61;
/// Effect handles of the casts (`player::party_spell` keys).
const FX_BASE: u64 = 1 << 60;
/// Donald's MP Charge length (`prty[7]`, 1200).
const CHARGE: f32 = 1200.;

/// The enemy's HIT spheres at its current motion tick: centre, radius and
/// whether the shape is a high one.
fn enemy_bodies(rt: &EnemyRuntime) -> Vec<(Vec3, f32, bool)> {
    let enemy_at = Vec3::from_array(rt.enemy.position);
    let enemy_turn = Quat::from_rotation_y(rt.enemy.yaw);
    let ec = &rt.clips.0[&rt.enemy.motion];
    let bones = &ec.bones[(rt.enemy.motion_tick as usize).min(ec.bones.len() - 1)];
    rt.body
        .iter()
        .filter_map(|&(b, offset, r, high)| {
            let mat = bones.get(&b)?;
            Some((
                enemy_at + enemy_turn * mat.transform_point3(offset),
                r,
                high,
            ))
        })
        .collect()
}

/// `target_pos(btlobj_target)`: the centre of the enemy's first TARGET
/// shape, else above its origin.
fn enemy_centre(rt: &EnemyRuntime) -> Vec3 {
    let origin = Vec3::from_array(rt.enemy.position);
    let turn = Quat::from_rotation_y(rt.enemy.yaw);
    let shape = rt.targets.first().and_then(|&(bone, offset, _, _)| {
        let ec = rt.clips.0.get(&rt.enemy.motion)?;
        let bones = ec
            .bones
            .get((rt.enemy.motion_tick as usize).min(ec.bones.len().saturating_sub(1)))?;
        Some(origin + turn * bones.get(&bone)?.transform_point3(offset))
    });
    shape.unwrap_or(origin + Vec3::Y * 70.)
}

/// A member's Strength, Magic and Defence without its equipment: the LVUP row
/// of its level and its record's bonus (FUN_1403c1d90).
pub fn numbers(kind: &PartyKind, save: &party_members::Save) -> [i32; 3] {
    let level = usize::from(save.level.max(1)) - 1;
    let row = (kind.levels.get(level).or(kind.levels.last()))
        .map_or([0; 3], |r| [r.strength, r.magic, r.defense]);
    std::array::from_fn(|i| i32::from(row[i]) + i32::from(save.bonus[i + 1]))
}

/// A member's record and gauges, as one with no field object is kept.
pub fn record_of(m: &MemberRt) -> Reserve {
    Reserve {
        character: m.kind.character,
        object: 0,
        save: m.save,
        hp: m.hp,
        max_hp: m.max_hp,
        mp: m.mp.cur,
        max_mp: m.mp.max,
    }
}

/// A member's attacker terms: its Strength and Magic ([`numbers`]), a
/// player-type owner, its element percents (FUN_1403c12f0's stats +0x218..;
/// Fire, Blizzard and Thunder Boost, as Donald's staves give).
fn attacker(
    kind: &PartyKind,
    save: &party_members::Save,
    gear: &player::equipment_stats::Totals,
    abilities: &player::abilities::Abilities,
) -> combat::AttackerStats {
    let [strength, magic, _] = numbers(kind, save);
    combat::AttackerStats {
        strength: strength + i32::from(gear.strength),
        magic: magic + i32::from(gear.magic),
        max: 99999,
        min: 1,
        mods: combat::AttackerMods {
            player_type: true,
            element_percent: abilities.element.map(i32::from),
            ..combat::AttackerMods::default()
        },
    }
}

/// FUN_1403c1d90 for a member: its weapon, armor and accessories (their stat
/// rows' abilities, FUN_1403c1190), then its equipped slots (FUN_1404014a0).
pub fn member_abilities(
    source: &AbilitySource,
    save: &party_members::Save,
) -> player::abilities::Abilities {
    let take = |list: &[u16; 8], n: u8| list[..usize::from(n).min(8)].to_vec();
    let equipment = pause_menu::items::Equipment {
        weapon: save.weapon,
        armor: take(&save.armor, save.armor_slots),
        accessories: take(&save.accessories, save.accessory_slots),
        ..Default::default()
    };
    source.build_with_form(&save.abilities, &equipment, None)
}

/// Starts a cast the tour orders: the spell's act against the enemy, on the
/// next tick. Returns false when the member cannot start it.
pub fn order_cast(game: &mut Game, member: usize, spell: party_members::Spell, heal: u8) -> bool {
    let Some(m) = game.party.get_mut(member) else {
        return false;
    };
    let Some(record) = m
        .kind
        .records
        .iter()
        .find(|r| r.spell == Some(spell))
        .copied()
    else {
        return false;
    };
    if m.stored {
        return false;
    }
    // It starts as soon as the member is free; no new decision is made
    // meanwhile.
    m.forced = Some((record, heal));
    true
}

/// Orders the member's `nth` special (its records with a spell or act, in
/// order); returns it when there is one.
pub fn order_special(game: &mut Game, member: usize, nth: usize) -> Option<party_members::Spell> {
    let m = game.party.get_mut(member)?;
    let record = *m
        .kind
        .records
        .iter()
        .filter(|r| r.spell.is_some())
        .nth(nth)?;
    if m.stored {
        return None;
    }
    m.forced = Some((record, 0));
    record.spell
}

/// The hit spark of a member's spell volume: the element of the member's own
/// PAX chosen by the ATKP's hit-effect category (`attack_set_pax`,
/// FUN_1402c6730), started at the contact point facing the hit.
pub fn spell_spark(
    pax: &Arc<data::object_effect::Pax>,
    effect: u8,
    contact: [f32; 3],
    direction: [f32; 3],
    key: u64,
    context: u64,
) -> Option<Vec<spell_fx::Call>> {
    // mask = (0x100000000 << (hitEffect - 1)) | context (FUN_1403d1b40).
    let mask = super::hit_bits(effect.wrapping_sub(1)) | context;
    let element = pax.by_category(mask)?;
    Some(vec![
        spell_fx::Call {
            pax: Some(pax.clone()),
            fx: player::magic::Fx::Start {
                key,
                id: element.id,
                bound: None,
                at: Some(contact),
            },
        },
        spell_fx::Call {
            pax: None,
            fx: player::magic::Fx::Dir(key, direction),
        },
    ])
}

/// One volume of a cast against the enemy's body: the hit record, the
/// ATKP step row and the damage with the caster's stats.
#[allow(clippy::too_many_arguments)]
pub fn land_volume(
    rt: &mut EnemyRuntime,
    index: usize,
    name: &str,
    stats: &combat::AttackerStats,
    v: &player::magic::Volume,
    key: u64,
    facing: Vec3,
    tick: u64,
    (sound_at, weapon): (&mut super::PlacedSounds, Option<super::SoundWeapon>),
    log: &mut Option<File>,
) -> Option<(Vec3, Vec3, u8)> {
    if !rt.enabled || !rt.enemy.targetable() || !ensure_attack_rows(rt, v.atkp, v.sub) {
        return None;
    }
    let bodies = enemy_bodies(rt);
    rt.instance_seen.insert(key, tick);
    let (aid, grp) = *rt.instance_ids.entry(key).or_insert_with(|| {
        let combo = rt
            .steps
            .get(&(v.atkp, v.sub))
            .map_or(0, |r| r[0].combo_group as i32);
        (
            rt.ids.allocate(),
            if combo != 0 {
                combo
            } else {
                combat::allocate_group(&mut rt.next_group)
            },
        )
    });
    if rt.enemy.record.has(aid) {
        return None;
    }
    let mut hit = None;
    for c in combat::swept_volume(v.centre, v.previous, v.radius, v.height) {
        if hit.is_none()
            && let Some(&(_, _, high)) = bodies.iter().find(|(b, r, _)| {
                combat::volume_hits_sphere(c, v.radius, v.height, b.to_array(), *r)
            })
        {
            hit = Some((Vec3::from_array(c), high));
        }
    }
    let (at, high) = hit?;
    let rows = rt.steps[&(v.atkp, v.sub)].clone();
    let cure = matches!(rows[0].kind, 5 | 6);
    let (counted, row) = rt.enemy.record.hit(aid, grp, cure, |count| {
        let r = data::battle_tables::step_index(&rows, count);
        (r, rows[r].interval)
    });
    if !counted {
        return None;
    }
    let attack = params_of(&rows[row]);
    let enemy_at = Vec3::from_array(rt.enemy.position);
    let dir = match v.moving {
        Some(m) => Vec3::from_array(m),
        None => enemy_at - at,
    } * Vec3::new(1., 0., 1.);
    let dir = dir.normalize_or(facing);
    if let Some(damage) =
        rt.enemy
            .hit_by(dir.to_array(), high, &attack, stats, rt.difficulty, false)
    {
        rt.last_attacker = Attacker::Member(index);
        rt.hits_landed += 1;
        // FUN_1403dadf0: at the struck enemy; a 500xxx id at the attacker's
        // weapon (`weapon`: a party-class caster's slot-0 weapon).
        if let Some(&id) = rt.hit_sounds.get(&v.atkp)
            && id >= 0
        {
            let (id, at) = super::object_sound(id as u32, rt.enemy.position, weapon);
            sound_at.push((id, "party_hit", at));
        }
        log_event(
            log,
            serde_json::json!({"event":"party_hit","tick":tick,"member":name,
            "atkp":v.atkp,"step":row,"damage":damage,"enemy_hp":rt.enemy.hp}),
        );
        return Some((at, dir, rows[row].hit_effect));
    }
    None
}

/// The Shadow's last player-side attacker (obj+0xd40, FUN_140411300).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Attacker {
    Sora,
    Member(usize),
}

/// One sphere of an enemy attack this tick: its centre, the points it was
/// swept through since the last tick, and the attack's identity.
#[derive(Clone, Debug)]
pub struct ClawSample {
    pub instance: u64,
    /// The attacker's objentry id (0 for the room's own enemy): its
    /// container holds the attack's own guard spark (FUN_1403d10c0).
    pub object: u32,
    pub atkp: u16,
    pub aid: u8,
    pub group: i32,
    pub radius: f32,
    pub centre: Vec3,
    pub points: Vec<[f32; 3]>,
    /// The attack's ATKP step rows.
    pub rows: Vec<data::battle_tables::Attack>,
    /// The tour's synthetic claws name the one member they are for.
    pub only: Option<usize>,
    /// A script attack's direction rule (`YS::ATTACK_MAGIC`,
    /// FUN_1404373e0); `None` for a motion window, measured from the
    /// attacker's place (`Source::from`).
    pub strike: Option<combat::StrikeFrom>,
}

/// The Shadow's candidate key; a gallery enemy's is its actor id + 1, the
/// tours' fixed target's [`FIXED_KEY`].
pub const SHADOW_KEY: u64 = 0;
pub const FIXED_KEY: u64 = u64::MAX;
/// A code mod's enemy-side volume: no enemy's key (host API 1.15).
pub const MOD_CLAW_KEY: u64 = u64::MAX - 1;

/// The enemy whose TARGET point is Sora's selection (within a unit).
fn key_at(enemies: &[GalleryTarget], at: Option<[f32; 3]>) -> Option<u64> {
    let at = Vec3::from_array(at?);
    enemies
        .iter()
        .find(|e| e.centre.distance(at) < 1.)
        .map(|e| e.key)
}

/// One attack volume of a member this tick, for the gallery enemies: the
/// same hit the Shadow takes, offered to the battle bridge.
#[derive(Clone)]
pub struct OutVolume {
    pub member: usize,
    pub key: u64,
    pub atkp: u16,
    pub sub: u8,
    /// Centre, radius, height and the previous centre of each sphere.
    pub spheres: Vec<(Vec3, f32, f32, Option<Vec3>)>,
    pub moving: Option<Vec3>,
    pub stats: combat::AttackerStats,
    pub origin: Vec3,
    /// A spell's volume sweeps as an ellipsoid from its previous centre.
    pub spell: bool,
    /// The member's effect container, for a spell's hit spark.
    pub pax: Option<Arc<data::object_effect::Pax>>,
    /// A running limit's container (FUN_1403d8a40), for its attacks whose
    /// ATKP flags bit 1 is set; `None` for Sora's own.
    pub container: Option<Arc<data::object_effect::Pax>>,
}

/// The keys of a limit scene's attack objects among the party's volumes.
pub const SCENE_VOLUME: u64 = 3 << 58;
/// The `member` of such a volume when the attack is Sora's.
pub const SCENE_MEMBER: usize = usize::MAX;

/// A gallery enemy a member may fight: its key, where it stands and its
/// TARGET point.
#[derive(Clone, Copy, Debug)]
pub struct GalleryTarget {
    pub key: u64,
    pub position: Vec3,
    pub centre: Vec3,
    pub radius: f32,
}

/// What one enemy offers a member this tick: its attack spheres and what
/// turns them into damage.
pub struct Source<'a> {
    pub samples: &'a [ClawSample],
    pub attacker: &'a combat::AttackerStats,
    pub difficulty: combat::Difficulty,
    /// The attacker's origin: a hit travels away from it.
    pub from: Vec3,
    /// The attacker's objentry (0: the room's Shadow), whose effect
    /// container holds the hit spark.
    pub object: u32,
    /// The attacker's candidate key (the member's last attacker).
    pub key: u64,
}

/// A claw a member's guard turned back (`FUN_140411060`): its ATKP row and
/// the guard's id.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Reflect {
    pub row: data::battle_tables::Attack,
    pub guard: u16,
}

/// The battle flag (`DAT_142a11404`, FUN_1403ab4a0): on while an enemy is
/// within 1200 of Sora or a member's attack is alive. It follows that
/// state after a delay: 45 ticks to switch on, 120 to switch off.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BattleMode {
    pub on: bool,
    pub timer: f32,
}

/// `DAT_1405b67f0` and `DAT_1405b5330`.
const BATTLE_ENTER: f32 = 45.;
const BATTLE_LEAVE: f32 = 120.;
/// `DAT_1405b557c`: how near an enemy must be to Sora.
const BATTLE_RANGE: f32 = 1200.;

impl Default for BattleMode {
    fn default() -> Self {
        BattleMode {
            on: false,
            timer: BATTLE_ENTER,
        }
    }
}

impl BattleMode {
    pub fn update(&mut self, wanted: bool) {
        if wanted != self.on {
            self.timer -= 1.;
            if self.timer <= 0. {
                self.on = wanted;
            }
        }
        if wanted == self.on {
            self.timer = if self.on { BATTLE_LEAVE } else { BATTLE_ENTER };
        }
    }
}

/// A key family for the KO marker effects (00effect element 14).
const KO_FX: u64 = FX_BASE | 1 << 39;

/// The key of a member's prize heal effect (00effect element 6).
pub fn heal_fx(index: usize) -> u64 {
    FX_BASE | 1 << 37 | index as u64
}
/// The key of a member's level-up effect (00effect element 15).
pub fn level_fx(index: usize) -> u64 {
    FX_BASE | 1 << 36 | index as u64
}
/// Effect keys of a party item's two effects.
const ITEM_FX: u64 = FX_BASE | 1 << 38;

impl MemberRt {
    /// [`numbers`] of this member.
    pub fn numbers(&self) -> [i32; 3] {
        numbers(&self.kind, &self.save)
    }

    /// The member as a target: its own Defence plus the equipment's,
    /// and the equipment's resists (status totals, FUN_1403c1d90).
    pub fn target(&self) -> combat::TargetStats {
        combat::TargetStats {
            defense: self.numbers()[2] + i32::from(self.gear.defense),
            weakness: self.gear.resist.map(i32::from),
            ..self.kind.target
        }
    }

    /// FUN_1403d69b0: a battle voice, picked from the vtbl rows of the
    /// character, asked of the member's voice player at the row's priority.
    pub fn say(&mut self, n: i16) {
        let character = self.kind.character;
        if let Some(line) = self.voices.as_mut().and_then(|v| v.pick_line(character, n)) {
            self.voice_lines.push(line);
        }
    }

    /// FUN_1403b5b40 of the member's weapon object (obj+0xd60 slot 0),
    /// which hangs from its hand bone (FUN_1403d9fe0): the shown frame's
    /// hand placed by the member's origin and heading, the member's origin
    /// without a hand pose; with the weapon's own sound bank. None for a
    /// member with no weapon object.
    pub fn sound_weapon(&self) -> Option<super::SoundWeapon> {
        self.kind.weapon.as_ref()?;
        let bank = self.kind.weapon_bank;
        let at = Vec3::from_array(self.follower.position);
        let Some(hand) = self.shown().and_then(|(d, f)| d.hand.get(f).copied()) else {
            return Some(super::SoundWeapon {
                at: self.follower.position,
                bank,
            });
        };
        let turn = Quat::from_rotation_y(self.follower.yaw);
        let at = (at + turn * hand.transform_point3(Vec3::ZERO)).to_array();
        Some(super::SoundWeapon { at, bank })
    }

    /// The clip the controller shows and its frame (the member's state's
    /// before the controller has started one).
    pub fn shown(&self) -> Option<(&MotionData, usize)> {
        let ctl = &self.follower.ctl;
        match ctl.clip {
            Some(clip) => {
                let bare = self.kind.bare.get(&ctl.motion);
                let d = bare
                    .filter(|d| ctl.field && d.slot == clip.slot)
                    .or_else(|| self.kind.data(ctl.motion, ctl.field))?;
                Some((d, d.frame_of(ctl.frame().max(0.) as u32)))
            }
            None => {
                let d = self.kind.motions.get(&self.follower.motion())?;
                Some((d, d.frame_of(self.follower.tick)))
            }
        }
    }

    /// The element ids of the frame triggers 1 the controller's clock passed
    /// since the last scan: all those up to the frame after a new start, the
    /// ones past the last frame otherwise (and from the loop's return frame
    /// after a wrap).
    fn motion_elements(&mut self) -> Vec<u16> {
        let ctl = self.follower.ctl;
        let Some((data, _)) = self.shown() else {
            return Vec::new();
        };
        let now = ctl.frame();
        let passed = |at: f32| match self.fx_at {
            Some((serial, last)) if serial == ctl.serial => {
                if now >= last {
                    at > last && at <= now
                } else {
                    at > last || (at >= data.loop_start as f32 && at <= now)
                }
            }
            _ => at <= now,
        };
        let ids = data
            .events
            .frames
            .iter()
            .filter(|f| f.kind == 1 && passed(f.frame as i16 as f32))
            .filter_map(|f| f.params.first().copied())
            .collect();
        self.fx_at = Some((ctl.serial, now));
        ids
    }

    /// Frame trigger 14 of the motion playing: the voices whose tick the
    /// motion has reached since the last scan.
    fn motion_voices(&mut self) {
        let Some((data, frame)) = self.shown() else {
            return;
        };
        let (slot, tick) = (data.slot as u16, frame as u32);
        let from = match self.voice_at {
            (m, t) if m == slot && t <= tick => Some(t),
            _ => None,
        };
        let due: Vec<i16> = data
            .voices
            .iter()
            .filter(|&&(at, _)| from.is_none_or(|f| at > f) && at <= tick)
            .map(|&(_, n)| n)
            .collect();
        self.voice_at = (slot, tick);
        for n in due {
            self.say(n);
        }
    }

    pub fn down(&self) -> bool {
        self.follower.down.is_some()
    }

    /// FUN_1403c33d0 (FRIEND vt+0xb0) at HP 0: the dead bit and the revive
    /// timer `obj+0xdc0` = PRTY word 6 times the member's Hyper Healing factor
    /// (abilities +0x60: 1, or SSTM +0x154 per Hyper Healing).
    /// FUN_1403c33d0: the dead bit and the revive timer (PRTY word 6 × the
    /// Hyper Healing factor); before them, the member's own ability 130
    /// asks for the party change (`party_change`).
    pub fn knock_out(&mut self) {
        self.auto_change = self.abilities.has(player::abilities::bit::AUTO_CHANGE);
        self.follower
            .ko(self.kind.ko_time * self.abilities.hyper_healing);
    }

    /// The model's HIT spheres at the member's pose: centre, radius and
    /// whether a hit on it flinches high.
    fn bodies(&self) -> Vec<(Vec3, f32, bool)> {
        let kind = &self.kind;
        let Some((data, frame)) = self
            .shown()
            .or_else(|| kind.motions.get(&0).map(|d| (d, 0)))
        else {
            return Vec::new();
        };
        let Some(centres) = data.hit.get(frame) else {
            return Vec::new();
        };
        let at = Vec3::from_array(self.follower.position);
        let turn = Quat::from_rotation_y(self.follower.yaw);
        centres
            .iter()
            .zip(&kind.hit_shapes)
            .map(|(c, &(r, high))| (at + turn * *c, r, high))
            .collect()
    }

    /// The live guard spheres of the member's weapon (an ATKP Type 2 or 3
    /// window): Goofy's shield (ATKP 139) in the idle, walk and run motions.
    fn guards(
        &self,
        row: &dyn Fn(u16) -> Option<data::battle_tables::Attack>,
    ) -> Vec<(Vec3, f32, u16)> {
        let kind = &self.kind;
        let Some((data, f)) = self.shown() else {
            return Vec::new();
        };
        if data.blade.is_empty() {
            return Vec::new();
        }
        let at = Vec3::from_array(self.follower.position);
        let turn = Quat::from_rotation_y(self.follower.yaw);
        let mut out = Vec::new();
        for &(start, end, atkp, group) in &data.hits {
            if (f as u32) < start || (f as u32) > end {
                continue;
            }
            if !row(atkp).is_some_and(|r| matches!(r.kind, 2 | 3)) {
                continue;
            }
            for &(offset, radius) in kind.spheres.get(&group).into_iter().flatten() {
                out.push((
                    at + turn * data.blade[f].transform_point3(offset),
                    radius,
                    atkp,
                ));
            }
        }
        out
    }
}

impl MemberRt {
    /// The ATKP ids of the weapon windows of the motion playing.
    pub fn window_atkps(&self) -> Vec<u16> {
        self.shown()
            .map(|(d, _)| d.hits.iter().chain(&d.body_hits).map(|h| h.2).collect())
            .unwrap_or_default()
    }
}

/// A room's objects are made anew: Sora and each member stand in their field
/// stance with their weapons hidden (the constructors FUN_1403d5840,
/// FUN_1403ef750).
pub fn room_loaded(game: &mut Game) {
    for m in &mut game.party {
        m.follower.room_loaded();
        m.weapon_draw = Default::default();
    }
    game.sora.player.room_loaded();
    super::party_warp::room_loaded(game);
}

/// The members stand in the order of `world`'s table (FUN_1403e3680: party
/// slot k's type). The slots are the follow offsets, the gauges and the
/// meshes' numbers (`renumber`). [I] It takes effect when the camp closes or
/// an area loads; a member a Drive form holds waits for the next area.
pub fn follow_party_table(game: &mut Game, world: u8) {
    let row = game_save::world_party(&game.save.party_table, world);
    // The members the row does not hold stay out of the field (the 100 Acre
    // Wood's row is Sora alone); one the row holds again comes back. Only a
    // row the save holds (or the 100 Acre Wood's, which nothing fills) says
    // so: the room starts its party from the first area's members without
    // writing that world's row, and the room's own row stands in for an
    // unset one.
    let known = world == game_save::WORLD_100_ACRE_WOOD
        || game
            .save
            .party_table
            .get(world as usize)
            .is_some_and(|r| *r != [0; 4]);
    let state: Vec<(u8, bool, bool)> = game
        .party
        .iter()
        .map(|m| (m.kind.character, m.away, m.stored))
        .collect();
    // With a code mod managing the party (`party_manage`) the mod says who
    // stands in the field, not the row.
    let full = crate::mods::code::party_managed();
    let mut moved = Vec::new();
    for (i, away) in row_moves(known && !full, row, &state) {
        let m = &mut game.party[i];
        m.away = away;
        m.stored = away;
        moved.push((m.kind.character, away));
    }
    if !moved.is_empty() {
        let tick = game.tick;
        game.event(
            serde_json::json!({"event":"party_away","tick":tick,"world":world,
            "row":row,"moved":moved}),
        );
    }
    // With a code mod managing the party the order stays: each member keeps
    // its gauge.
    if game.party.iter().any(|m| m.stored) || full {
        return;
    }
    let characters: Vec<u8> = game.party.iter().map(|m| m.kind.character).collect();
    let order = game_save::party_order(&row, &characters);
    if order.iter().enumerate().all(|(i, &o)| i == o) {
        return;
    }
    let mut members: Vec<Option<MemberRt>> = std::mem::take(&mut game.party)
        .into_iter()
        .map(Some)
        .collect();
    game.party = order.iter().filter_map(|&i| members[i].take()).collect();
    for (i, m) in game.party.iter_mut().enumerate() {
        m.follower.slot = i as u8;
    }
    // [rewrite design] A second reorder before `renumber` has run (the
    // meshes still carry the first one's old numbers) composes with it,
    // else the first is lost and the meshes follow the wrong members.
    let order = if game.save.party_moved {
        compose_orders(&game.save.party_order, &order)
    } else {
        order
    };
    game.save.party_moved = order.iter().enumerate().any(|(i, &o)| i != o);
    game.save.party_order = order;
    let tick = game.tick;
    let party: Vec<u8> = game.party.iter().map(|m| m.kind.character).collect();
    game.event(serde_json::json!({"event":"party_order","tick":tick,"world":world,"party":party}));
}

/// `follow_party_table`'s moves for members (character, away, stored): with
/// a `known` row, one it does not hold (the reserve slot counts) leaves the
/// field unless already stored, and one away that it holds comes back.
/// Returns (member index, away).
pub fn row_moves(known: bool, row: [u8; 4], members: &[(u8, bool, bool)]) -> Vec<(usize, bool)> {
    if !known {
        return Vec::new();
    }
    members
        .iter()
        .enumerate()
        .filter_map(|(i, &(character, away, stored))| {
            let t = game_save::character_type(character);
            let in_row = row[1..].iter().any(|&b| game_save::party_type(b) == t);
            if !in_row && !away && !stored {
                Some((i, true))
            } else if in_row && away {
                Some((i, false))
            } else {
                None
            }
        })
        .collect()
}

/// Two reorders in turn as one: `second` indexes the party `first` made,
/// and each entry of the result is the index before `first`.
pub fn compose_orders(first: &[usize], second: &[usize]) -> Vec<usize> {
    second
        .iter()
        .map(|&k| first.get(k).copied().unwrap_or(k))
        .collect()
}

/// The number member `k`'s meshes carry (`PartyRoot`, `PartyPart::member`):
/// `k`, or while a reorder waits for `renumber`, its index before it, which
/// `renumber` turns into `k`. [rewrite design]
pub fn mesh_number(game: &Game, k: usize) -> usize {
    if game.save.party_moved {
        game.save.party_order.get(k).copied().unwrap_or(k)
    } else {
        k
    }
}

/// Member `i` leaves while a reorder waits for `renumber`: its entry goes,
/// and the old numbers after its own move down, as its meshes' do.
pub fn drop_from_order(order: &mut Vec<usize>, i: usize) {
    if i >= order.len() {
        return;
    }
    let gone = order.remove(i);
    for o in order.iter_mut() {
        if *o > gone {
            *o -= 1;
        }
    }
}

/// The member index a mesh numbered `old` belongs to after `order`.
pub fn renumbered(order: &[usize], old: usize) -> usize {
    order.iter().position(|&o| o == old).unwrap_or(old)
}

/// The meshes, gauges and camp models follow `follow_party_table`.
pub fn renumber(
    mut game: ResMut<Game>,
    mut roots: Query<&mut PartyRoot>,
    mut parts: Query<&mut PartyPart>,
    mut hud: Option<ResMut<Hud>>,
    mut model: Option<ResMut<MenuModel>>,
) {
    if !std::mem::take(&mut game.save.party_moved) {
        return;
    }
    let order = std::mem::take(&mut game.save.party_order);
    let new_of = |old: usize| renumbered(&order, old);
    for mut r in &mut roots {
        r.0 = new_of(r.0);
    }
    for mut p in &mut parts {
        p.member = new_of(p.member);
    }
    let swapped = order == [1, 0];
    if let Some(h) = hud.as_mut()
        && swapped
    {
        // A gauge's slot is fixed when it is made: they are made again.
        h.friends = [None, None, None];
        h.friend_faces.swap(0, 1);
    }
    if let Some(m) = model.as_mut()
        && m.friends.len() >= 2
        && swapped
    {
        m.friends.swap(0, 1);
    }
}

/// Puts a member at a point facing a heading (the tour stages its cases).
pub fn place_member(game: &mut Game, member: usize, at: Vec3, yaw: f32) {
    if let Some(m) = game.party.get_mut(member) {
        m.follower.position = at.to_array();
        m.follower.yaw = yaw;
    }
}

/// Sets a member's HP (the tour puts one at the edge of a KO).
pub fn set_hp(game: &mut Game, member: usize, hp: i32) {
    if let Some(m) = game.party.get_mut(member) {
        m.hp = hp.clamp(0, m.max_hp);
    }
}

/// A member's push body (FUN_14040ad70's side of it): its kind-1 shapes
/// around it and its objentry weight. None for a member off the field or
/// without shapes (FUN_1403ba970's push-shape count).
pub fn push_body(m: &MemberRt) -> Option<player::body_push::Body> {
    if m.stored || m.kind.obj_shapes.is_empty() {
        return None;
    }
    Some(player::body_push::Body {
        shapes: super::actor_push::shapes(&m.kind.obj_shapes, m.follower.position, m.follower.yaw),
        weight: m.kind.weight,
        fixed: false,
    })
}

/// FUN_1403b9090 -> FUN_14040ad70 for each member's move: the member and
/// Sora, and the member and each later member, part by weight. [I] Once a
/// tick after the members moved, the pushed positions skipping the wall
/// sweep, as T260's Sora push does.
pub fn push_party(game: &mut Game, tick: u64) {
    for i in 0..game.party.len() {
        let Some(mut mine) = push_body(&game.party[i]) else {
            continue;
        };
        let mut pushes = Vec::new();
        // [I] A member a boss script holds on Sora's bones (B_EX170_LAST's
        // obj_attach of Riku with 0x4002, later Sora hung on Riku) moves
        // with that attachment, not by its own step, so FUN_1403b9090's
        // push never reaches the pair; pushing here walks the two away.
        let held = i == 0 && game.partner_lead.is_some();
        if !game.sora.player.dead() && !held {
            let mut sora = super::actor_push::sora(
                &game.target_state.sora_obj_shapes,
                game.sora_record.sora_weight,
                &game.sora.player,
                &game.clips,
            );
            let (moved, back) = player::body_push::resolve(&mut mine, &mut sora, [0.; 3]);
            if moved != [0.; 3] || back != [0.; 3] {
                let p = &mut game.sora.player.position;
                p[0] += moved[0];
                p[2] += moved[2];
                pushes.push(("Sora".to_owned(), moved, back));
            }
            let m = &mut game.party[i].follower.position;
            m[0] -= back[0];
            m[2] -= back[2];
        }
        for j in i + 1..game.party.len() {
            let Some(mine) = push_body(&game.party[i]) else {
                break;
            };
            let mut mine = mine;
            let Some(mut theirs) = push_body(&game.party[j]) else {
                continue;
            };
            let (moved, back) = player::body_push::resolve(&mut mine, &mut theirs, [0.; 3]);
            if moved == [0.; 3] && back == [0.; 3] {
                continue;
            }
            let p = &mut game.party[j].follower.position;
            p[0] += moved[0];
            p[2] += moved[2];
            let m = &mut game.party[i].follower.position;
            m[0] -= back[0];
            m[2] -= back[2];
            pushes.push((game.party[j].kind.name.to_owned(), moved, back));
        }
        let name = game.party[i].kind.name;
        for (other, moved, back) in pushes {
            game.event(
                serde_json::json!({"event":"body_push","tick":tick,"member":name,
                "other":other,"moved":moved,"back":back}),
            );
        }
    }
}

fn log_event(log: &mut Option<File>, record: serde_json::Value) {
    crate::event_log::write_to(log, &record);
}

/// What every member's frame reads of this tick and leaves unchanged.
#[derive(Clone, Copy)]
struct MemberView<'a> {
    tick: u64,
    /// The member volumes that struck last tick: member, attack key.
    struck_last: &'a [(usize, u64)],
    body: player::Body,
    spells: bool,
    hp: party_members::Vitals,
    mp_all: party_members::Vitals,
    battle: bool,
    /// A boss's pull on each member this tick (`boss::requests`).
    party_push: &'a [[f32; 3]],
    /// Each party slot's character, the partner a -3 voice sound names.
    slot_chars: &'a [u8],
    /// The system effect container (items, the KO marker).
    system_pax: &'a Option<Arc<data::object_effect::Pax>>,
    /// The live effects by key, as the spell acts read them.
    fx_live: &'a std::collections::HashMap<u64, player::magic::FxLive>,
    /// The guard spheres made last tick (a super guard reflects a shot).
    enemy_guards: &'a [(Vec3, f32)],
}

/// The member's own script act (Goofy's Bash, a guest's special): started,
/// last tick's struck volumes run their hit callbacks, then its tick, which
/// gives the motion the member follows and the act's attack volumes.
#[allow(clippy::too_many_arguments)]
fn member_act(
    view: &MemberView<'_>,
    m: &mut MemberRt,
    index: usize,
    kind: &PartyKind,
    bashing: bool,
    acting: Option<&str>,
    centre: Option<[f32; 3]>,
    world: &RoomWorld,
    player: &player::Player,
    fx_calls: &mut Vec<spell_fx::Call>,
    log: &mut Option<File>,
) -> (
    Option<party_members::Scripted>,
    Vec<super::enemy_script::ScriptAttack>,
) {
    let MemberView {
        tick, struck_last, ..
    } = *view;
    let mut scripted = None;
    let mut bash_attacks = Vec::new();
    let mut finished = false;
    if bashing {
        if m.blade.is_none()
            && let Some(payload) = kind.script.as_ref()
        {
            m.started = tick;
            m.blade = party_blade::Blade::start(
                payload,
                kind.blade_clips.clone(),
                world,
                party_blade::Start {
                    position: m.follower.position,
                    yaw: m.follower.yaw,
                    stats: m.target(),
                    sstm: kind.sstm,
                    target: centre,
                    records: kind.records,
                },
                acting.unwrap_or("blade"),
            )
            .map_err(|e| {
                eprintln!(
                    "{}: the act {} could not start: {e}",
                    kind.name,
                    acting.unwrap_or("blade")
                )
            })
            .ok();
        }
        // Volumes that struck last tick run their hit callbacks.
        if let Some(b) = m.blade.as_mut() {
            for (member, key) in struck_last {
                if *member == index
                    && let Some(&(_, slot)) = m.bash_keys.iter().find(|(k, _)| k == key)
                {
                    b.struck(world, slot, centre);
                }
            }
        }
        if let (Some(b), Some(a)) = (m.blade.as_mut(), m.follower.attack) {
            let hand = kind
                .motions
                .get(&a.motion)
                .and_then(|d| d.hand.get(a.tick as usize).copied())
                .unwrap_or(Mat4::IDENTITY);
            let f = b.tick(world, player.position, centre, hand);
            if f.spent_mp {
                m.mp.change(-10, CHARGE);
            }
            for id in &f.effects {
                fx_calls.push(spell_fx::Call {
                    pax: kind.pax.clone(),
                    fx: player::magic::Fx::Start {
                        key: FX_BASE
                            | (index as u64) << 40
                            | 1 << 36
                            | (tick << 4)
                            | *id as u64 & 15,
                        id: *id,
                        bound: Some(player::magic::Anchor::Party(index + 1)),
                        at: None,
                    },
                });
            }
            if !f.unsupported.is_empty() {
                log_event(
                    log,
                    serde_json::json!({"event":"party_act_unsupported","tick":tick,
                    "member":kind.name,"act":acting,"traps":f.unsupported}),
                );
            }
            if tick.is_multiple_of(30) || f.done || tick == m.started + 1 {
                log_event(
                    log,
                    serde_json::json!({"event":"party_bash","tick":tick,"member":kind.name,"act":acting,
                    "motion":f.motion,"motion_tick":f.tick,"position":f.position,
                    "shield":f.shield.map(|s| s.position),"attacks":f.attacks.len(),
                    "done":f.done}),
                );
            }
            m.shield = f.shield;
            scripted = Some(party_members::Scripted {
                motion: f.motion,
                tick: f.tick,
                serial: f.serial,
                blend: f.blend,
                queue: [f.queue.first().copied(), f.queue.get(1).copied()],
                position: f.position,
                yaw: f.yaw,
                done: f.done,
            });
            bash_attacks = f.attacks;
            finished = f.done;
        }
        // A finished act's runner is dropped: the next act (often begun
        // the following tick) starts a fresh one.
        if finished {
            m.blade = None;
        }
    }
    (scripted, bash_attacks)
}

/// The member's step: its scene (leader, target, motions, battle state),
/// the carry of what it stood on, the controller's tick (or the limit's
/// script), then what it rides now. Gives whether it was attacking before.
#[allow(clippy::too_many_arguments)]
fn member_step(
    view: &MemberView<'_>,
    m: &mut MemberRt,
    kind: &PartyKind,
    target: Option<Target>,
    centre: Option<[f32; 3]>,
    scripted: Option<party_members::Scripted>,
    world: &RoomWorld,
    player: &player::Player,
    log: &mut Option<File>,
) -> bool {
    let MemberView {
        tick,
        body,
        spells,
        hp,
        mp_all,
        battle,
        ..
    } = *view;
    let length = |id: u16| kind.motions.get(&id).map(|d| d.end() + 1);
    let root = |id: u16, t: u32| {
        kind.motions
            .get(&id)
            .and_then(|d| d.root.get(t as usize))
            .map_or([0.; 3], |r| r.to_array())
    };
    let range = |id: u16| kind.motions.get(&id).and_then(|d| d.range16);
    let actionable = |id: u16| kind.motions.get(&id).and_then(|d| d.actionable);
    // The members' floor test also finds the objects' meshes.
    let member_world = super::member_floor::MemberWorld(world);
    let scene = party_members::Scene {
        leader: player.position,
        leader_yaw: player.yaw,
        target,
        world: &member_world,
        body,
        length: &length,
        root: &root,
        centre,
        leader_y: player.position[1],
        range: &range,
        busy: m.cast.is_some() || m.forced.is_some(),
        mp: Some((m.mp.cur, m.mp.max, m.mp.charging())),
        spells,
        hp,
        mp_all,
        save: &m.save,
        works_as: &crate::mods::works_as,
        actionable: &actionable,
        sstm: kind.sstm,
        rates: kind.rates,
        battle,
        scripted,
        can_bash: kind.script.is_some(),
        clips: Some(&KindClips(kind, m.weapon_draw.shown)),
    };
    // FUN_1403b89a0 -> FUN_14040a0a0: what the member stood on after its
    // last move carries it and turns it first; its moves this tick go
    // through the shared solver, which keeps what it stands on after
    // them. [I] The carry is a solve of its own before the controller's
    // moves: the controller has no single move a tick to put it into.
    let map = match world {
        RoomWorld::Map(map) => Some(map),
        RoomWorld::Triangles(_) => None,
    };
    if let Some(map) = map {
        map.set_riding(m.riding);
        if m.limit.is_none()
            && let Some((feet, turn)) = map.ride_body(m.follower.position)
        {
            // [Log] Each carry: the feet before and after, the turn, and
            // CB+0x84's snap (DAT_14074b064) the carry solve used.
            log_event(
                log,
                serde_json::json!({"event":"member_carried","tick":tick,"member":kind.name,
                "on":m.riding,"from":m.follower.position,"to":feet,"turn":turn,
                "snap":enemy::env::RIDE_SNAP}),
            );
            m.follower.position = feet;
            m.follower.yaw += turn;
        } else if m.limit.is_none() && super::member_floor::stands_on_mesh(map, m.follower.position)
        {
            // FUN_1403b89a0 solves every object every tick: a member
            // standing on a mesh with no move of its own (just landed,
            // or still) names it ridden, as T641 does for Sora.
            m.follower.position = map.stand_body(m.follower.position);
        }
    }
    let was = m.follower.attack.is_some();
    match m.limit {
        Some(s) => m.follower.follow_script(s),
        None => m.follower.tick(kind.records, &scene),
    }
    if let Some(map) = map {
        let now = map.riding();
        if now != m.riding {
            log_event(
                log,
                serde_json::json!({"event":"member_rides","tick":tick,"member":kind.name,
                "on":now,"position":m.follower.position}),
            );
        }
        m.riding = now;
    }
    was
}

/// After the step: the weapon's own update (drawn, put away, its effect),
/// the leash cleared at the member's spot, a boss's pull, the voice partner,
/// the motion's voices and sounds, and the motion's frame-trigger effects.
#[allow(clippy::too_many_arguments)]
fn member_weapon_and_voices(
    view: &MemberView<'_>,
    m: &mut MemberRt,
    index: usize,
    kind: &PartyKind,
    target: Option<Target>,
    bashing: bool,
    world: &RoomWorld,
    fx_calls: &mut Vec<spell_fx::Call>,
    log: &mut Option<File>,
) {
    let MemberView {
        tick,
        body,
        battle,
        party_push,
        slot_chars,
        ..
    } = *view;
    // FUN_1403efa60, the weapon's own update. A limit's scene shows its
    // motion past the controller; the owner stays on the battle variant.
    let variant = m.follower.ctl.clip.map_or(0, |c| c.slot & 3);
    let weapon_motion = m.shield.is_some() || m.shown().is_some_and(|(d, _)| d.weapon_slot);
    let was_shown = m.weapon_draw.shown;
    // [User request, not the executable] The owner chose to have party
    // weapons put away after a battle: once the flag and the stance are
    // down and the put-away motion (6) is over, on a field variant, the
    // weapon fades out. The executable keeps it in hand here.
    let put_away = !battle
        && !m.follower.battle_stance
        && m.follower.ctl.motion != party_motion::STANCE_SWITCH
        && variant >= 2
        && m.limit.is_none()
        && m.shield.is_none();
    if m.weapon_draw.tick(weapon_motion, variant, put_away)
        && kind
            .weapon_pax
            .as_ref()
            .is_some_and(|p| p.by_id(0).is_some())
    {
        // FUN_1403b6670: element 0 of the weapon's own container. [I] Bound
        // to the member: effects have no weapon object to bind to yet.
        fx_calls.push(spell_fx::Call {
            pax: kind.weapon_pax.clone(),
            fx: player::magic::Fx::Start {
                key: FX_BASE | (index as u64) << 40 | 3 << 36 | (tick << 4),
                id: 0,
                bound: Some(player::magic::Anchor::Party(index + 1)),
                at: None,
            },
        });
    }
    if m.weapon_draw.shown != was_shown {
        log_event(
            log,
            serde_json::json!({"event":"party_weapon_draw","tick":tick,"member":kind.name,
            "shown":m.weapon_draw.shown,"motion":m.follower.ctl.motion,
            "slot":m.follower.ctl.clip.map(|c| c.slot)}),
        );
    }
    // FUN_1401b41a0: standing at its spot behind Sora clears the leash.
    if m.targeting.far
        && target.is_none()
        && m.follower.gait == party_members::Gait::Stand
        && m.follower.attack.is_none()
    {
        m.targeting.settled();
    }
    // A boss's vacuum pull (boss::requests) joins the member's movement
    // for this tick. [I] Applied after its own step, as one more slide
    // against the walls.
    if let Some(&pull) = party_push.get(index)
        && (pull[0] != 0. || pull[2] != 0.)
        && m.follower.down.is_none()
    {
        let moved = world.collide(m.follower.position, [pull[0], 0., pull[2]], false, &body);
        m.follower.position = moved.position;
    }
    let partner = m.voices.as_ref().map(|v| v.partner);
    super::voice_partner::aim_member(m, index, slot_chars);
    if m.voices.as_ref().map(|v| v.partner) != partner {
        log_event(
            log,
            serde_json::json!({"event":"voice_partner","tick":tick,"member":kind.name,
            "partner":m.voices.as_ref().map(|v| v.partner),
            "attack":m.follower.attack.map(|a| (format!("{:?}", a.spell), a.heal, a.item))}),
        );
    }
    m.motion_voices();
    super::member_sound::scan(m);
    // Frame trigger 1 of the motion playing (FUN_14040dd70 case 1): an
    // element of the member's own container, bound to it. The Bash's
    // act runs on the engine, which starts its own.
    if !bashing {
        for id in m.motion_elements() {
            fx_calls.push(spell_fx::Call {
                pax: kind.pax.clone(),
                fx: player::magic::Fx::Start {
                    key: FX_BASE | (index as u64) << 40 | 2 << 36 | (tick << 4) | id as u64 & 15,
                    id,
                    bound: Some(player::magic::Anchor::Party(index + 1)),
                    at: None,
                },
            });
            log_event(
                log,
                serde_json::json!({"event":"party_motion_effect","tick":tick,
                "member":kind.name,"motion":m.follower.ctl.motion,"id":id}),
            );
        }
    }
}

/// The member's item use at its trigger, the KO timer's revive, the DEAD
/// marker, the tour's ordered act, and the spell act the act manager starts.
#[allow(clippy::too_many_arguments)]
fn member_items_and_acts(
    view: &MemberView<'_>,
    m: &mut MemberRt,
    index: usize,
    kind: &PartyKind,
    target: Option<Target>,
    was: bool,
    party_items: &mut Vec<PendingItem>,
    fx_calls: &mut Vec<spell_fx::Call>,
    log: &mut Option<File>,
) {
    let MemberView {
        tick,
        system_pax,
        slot_chars,
        ..
    } = *view;
    // FUN_1403f6790 at the item-use trigger: the item leaves the member's
    // own slots (FUN_1403c49c0 with its character) and its heal is
    // queued; a hit before the trigger uses nothing.
    match m.follower.attack.and_then(|a| a.item.map(|i| (a, i))) {
        Some((a, (item, target)))
            if !m.item_fired
                && kind
                    .motions
                    .get(&a.motion)
                    .and_then(|d| d.item_use)
                    .is_some_and(|f| a.tick >= f) =>
        {
            m.item_fired = true;
            if m.save.take(item) {
                // The user's Item Boost (abilities +0x54).
                party_items.push(PendingItem {
                    delay: ITEM_DELAY,
                    item,
                    target,
                    boost: m.abilities.item_boost,
                });
                // FUN_1403f6b30's first update: system element 0 at the
                // user.
                fx_calls.push(spell_fx::Call {
                    pax: system_pax.clone(),
                    fx: player::magic::Fx::Start {
                        key: ITEM_FX | (index as u64) << 20 | tick,
                        id: 0,
                        bound: Some(player::magic::Anchor::Party(index + 1)),
                        at: None,
                    },
                });
                log_event(
                    log,
                    serde_json::json!({"event":"party_item_use","tick":tick,
                    "member":kind.name,"item":item,"target":target}),
                );
            }
        }
        None => m.item_fired = false,
        _ => {}
    }
    // FUN_1403c3660: the KO timer ran out; FUN_1403c3bd0 heals through
    // FUN_1403d2eb0, which revives the member.
    if m.follower.revive_due() {
        let amount = kind.rates.timer_heal(m.max_hp);
        heal_member(m, amount);
        log_event(
            log,
            serde_json::json!({"event":"party_revive","tick":tick,"member":kind.name,
            "hp":m.hp,"by":"timer"}),
        );
    }
    // The DEAD motion's marker (00effect element 14, FUN_1403c3660):
    // started with the motion, killed when another one plays.
    let laid = m.follower.motion() == party_hit::motion::DEAD;
    if laid && !m.ko_fx {
        m.ko_fx = true;
        fx_calls.push(spell_fx::Call {
            pax: system_pax.clone(),
            fx: player::magic::Fx::Start {
                key: KO_FX | index as u64,
                id: 14,
                bound: Some(player::magic::Anchor::Party(index + 1)),
                at: None,
            },
        });
    } else if !laid && m.ko_fx {
        m.ko_fx = false;
        fx_calls.push(spell_fx::Call {
            pax: None,
            fx: player::magic::Fx::Kill(KO_FX | index as u64),
        });
    }
    // The tour's order starts the act as the AI's pick would.
    if m.follower.attack.is_none()
        && m.follower.reaction.is_none()
        && !m.down()
        && m.cast.is_none()
        && let Some((record, heal)) = m.forced.take()
    {
        // With no enemy to face the act goes straight ahead.
        let ahead = Target {
            position: [
                m.follower.position[0] + m.follower.yaw.sin() * 300.,
                m.follower.position[1],
                m.follower.position[2] + m.follower.yaw.cos() * 300.,
            ],
            radius: 40.,
        };
        m.follower.begin(&record, &target.unwrap_or(ahead), heal);
        m.started = tick;
        // The Bash has no cast of its own: the engine runs the act.
        m.armed = record.spell.is_none_or(|s| s.act().is_none());
    }
    let now = m.follower.attack;
    if !was
        && !m.armed
        && let Some(a) = now
    {
        m.started = tick;
        // The Bash has no cast: the engine runs its own act.
        m.armed = a.spell.is_some_and(|s| s.act().is_none());
    }
    // The act manager starts the spell's act (FUN_1403caa90).
    if m.armed
        && let Some(a) = now
        && let Some(spell) = a.spell
    {
        m.armed = false;
        m.casts += 1;
        // The motion's blend holds its first frame: the act's wait for the
        // release counts those ticks too.
        let release = kind
            .motions
            .get(&a.motion)
            .and_then(|d| d.release)
            .unwrap_or(26)
            + a.hold;
        let key = FX_BASE | (index as u64) << 40 | m.casts << 8;
        m.cast = Some(
            party_spell::Cast::new(spell, index + 1, a.heal as usize, key, release)
                .with_range(kind.motions.get(&a.motion).and_then(|d| d.range16)),
        );
        m.cast_motion = a.motion;
        m.reflected = false;
        // The act first call, trap (1,262): 6 for Donald attack spells,
        // 21 when Cure heals himself and 3 for another member, whom
        // the act's target struct names (FUN_1401b7e50, `voice_partner`).
        super::voice_partner::aim_member(m, index, slot_chars);
        match spell {
            party_members::Spell::Cure => m.say(if a.heal as usize == index + 1 { 21 } else { 3 }),
            party_members::Spell::Fire
            | party_members::Spell::Blizzard
            | party_members::Spell::Thunder => m.say(6),
            _ => {}
        }
        log_event(
            log,
            serde_json::json!({"event":"party_cast","tick":tick,"member":kind.name,
            "spell":format!("{spell:?}"),"motion":a.motion,"release":release,
            "motion_end":kind.motions.get(&a.motion).map(|d| d.end()),
            "heal":a.heal,"mp":m.mp.cur,"charging":m.mp.charging(),
            "voice_partner":m.voices.as_ref().map(|v| v.partner)}),
        );
    }
    if let Some(a) = m.follower.attack
        && matches!(
            a.spell,
            Some(party_members::Spell::Tornado | party_members::Spell::Turbo)
        )
        && a.tick % 30 == 0
    {
        log_event(
            log,
            serde_json::json!({"event":"party_special","tick":tick,"member":kind.name,
            "motion_tick":a.tick,"position":m.follower.position,"yaw":m.follower.yaw,
            "enemy":target.map(|t| t.position)}),
        );
    }
}

/// The script act's attack objects (the shield's, ATKP 1161): offered to
/// the gallery and landed on the Shadow; a landed hit runs the script's hit
/// callback next tick.
#[allow(clippy::too_many_arguments)]
fn member_bash_volumes(
    view: &MemberView<'_>,
    m: &mut MemberRt,
    index: usize,
    kind: &PartyKind,
    bash_attacks: &[super::enemy_script::ScriptAttack],
    enemy: &mut Option<EnemyRuntime>,
    party_volumes: &mut Vec<OutVolume>,
    party_struck: &mut Vec<(usize, u64)>,
    sound_at: &mut Vec<(u32, &'static str, [f32; 3])>,
    fx_calls: &mut Vec<spell_fx::Call>,
    log: &mut Option<File>,
) {
    let tick = view.tick;
    m.bash_keys.clear();
    for a in bash_attacks {
        let key = KEY_BASE | 1 << 46 | (index as u64) << 40 | a.serial;
        m.bash_keys.push((key, a.slot));
        let v = player::magic::Volume {
            key,
            atkp: a.id as u16,
            sub: a.extra as u8,
            centre: a.position,
            radius: a.radius,
            height: a.radius,
            previous: a.previous,
            moving: None,
            role: player::magic::Role::Damage,
        };
        party_volumes.push(OutVolume {
            member: index,
            key,
            atkp: v.atkp,
            sub: v.sub,
            spheres: vec![(
                Vec3::from_array(v.centre),
                v.radius,
                v.height,
                v.previous.map(Vec3::from_array),
            )],
            moving: None,
            stats: attacker(kind, &m.save, &m.gear, &m.abilities),
            origin: Vec3::from_array(m.follower.position),
            spell: true,
            pax: kind.pax.clone(),
            container: None,
        });
        if let Some(rt) = enemy.as_mut() {
            let stats = attacker(kind, &m.save, &m.gear, &m.abilities);
            if let Some((at, dir, effect)) = land_volume(
                rt,
                index,
                kind.name,
                &stats,
                &v,
                key,
                Vec3::new(m.follower.yaw.sin(), 0., m.follower.yaw.cos()),
                tick,
                (sound_at, m.sound_weapon()),
                log,
            ) {
                // The next tick's callback keeps the shield on it.
                party_struck.push((index, key));
                if effect != 0
                    && let Some(pax) = &kind.pax
                    && let Some(calls) = spell_spark(
                        pax,
                        effect,
                        at.to_array(),
                        dir.to_array(),
                        1 << 62 | tick << 8 | (index as u64) << 4 | 8,
                        1,
                    )
                {
                    fx_calls.extend(calls);
                }
            }
        }
    }
}

/// The member's spell act this tick (FUN_1403ca7c0): its waits end when the
/// motion changes and it pauses while a damage motion plays; its effects,
/// MP, heals and volumes, offered to the gallery, checked against a super
/// guard, and landed on the Shadow.
#[allow(clippy::too_many_arguments)]
fn member_cast(
    view: &MemberView<'_>,
    m: &mut MemberRt,
    index: usize,
    kind: &PartyKind,
    centre: Option<[f32; 3]>,
    world: &RoomWorld,
    enemy: &mut Option<EnemyRuntime>,
    party_volumes: &mut Vec<OutVolume>,
    heals: &mut Vec<(usize, u16, usize)>,
    sound_at: &mut Vec<(u32, &'static str, [f32; 3])>,
    fx_calls: &mut Vec<spell_fx::Call>,
    log: &mut Option<File>,
) {
    let MemberView {
        tick,
        fx_live,
        enemy_guards,
        ..
    } = *view;
    let over = m.follower.attack.is_none();
    // The waits of the acts end when the member's motion changes, and
    // the act thread pauses while a damage motion plays (FUN_1403ca7c0).
    let same = m.follower.attack.is_some_and(|a| a.motion == m.cast_motion);
    let suspended = m
        .follower
        .reaction
        .is_some_and(|r| party_hit::motion::suspends_acts(r.motion));
    let reflected = std::mem::take(&mut m.reflected);
    if let Some(cast) = m.cast.as_mut() {
        let pos = m.follower.position;
        let facing = [m.follower.yaw.sin(), m.follower.yaw.cos()];
        let ground = |from: [f32; 3], max: f32| -> Option<[f32; 3]> {
            world
                .floor(from[0], from[2], from[1])
                .filter(|h| from[1] - h <= max)
                .map(|h| [from[0], h, from[2]])
        };
        let bg = |p: [f32; 3], _r: f32| -> bool {
            world.floor(p[0], p[2], p[1]).is_none() || {
                let w = world.resolve_walls([p[0], p[2]], 1., p[1] - 1., p[1] + 1.);
                (w[0] - p[0]).abs() > 1e-3 || (w[1] - p[2]).abs() > 1e-3
            }
        };
        let effect = |k: u64| fx_live.get(&k).copied();
        let ctx = party_spell::Context {
            caster: pos,
            facing,
            centre: [pos[0], pos[1] + kind.body_lift, pos[2]],
            target: centre,
            effect: &effect,
            ground: &ground,
            bg_hit: &bg,
            over,
            same,
            suspended,
            reflected,
        };
        let out = cast.tick(&ctx);
        let spell = cast.spell;
        if cast.finished() {
            m.cast = None;
        }
        for fx in out.fx {
            let pax = match &fx {
                player::magic::Fx::Start { .. } => kind.pax.clone(),
                _ => None,
            };
            fx_calls.push(spell_fx::Call { pax, fx });
        }
        if let Some(cost) = out.spend {
            m.mp.change(-(cost as i32), CHARGE);
            log_event(
                log,
                serde_json::json!({"event":"party_release","tick":tick,"member":kind.name,
                "spell":format!("{spell:?}"),"mp":m.mp.cur,"charging":m.mp.charging()}),
            );
        }
        for strike in out.strikes {
            heals.push((strike.party, strike.atkp, index));
        }
        // The same volumes, offered to the gallery enemies.
        for v in out
            .volumes
            .iter()
            .filter(|v| v.role == player::magic::Role::Damage)
        {
            party_volumes.push(OutVolume {
                member: index,
                key: KEY_BASE | 1 << 47 | (v.key & 0x7fff_ffff_ffff),
                atkp: v.atkp,
                sub: v.sub,
                spheres: vec![(
                    Vec3::from_array(v.centre),
                    v.radius,
                    v.height,
                    v.previous.map(Vec3::from_array),
                )],
                moving: v.moving.map(Vec3::from_array),
                stats: attacker(kind, &m.save, &m.gear, &m.abilities),
                origin: Vec3::from_array(pos),
                spell: true,
                pax: kind.pax.clone(),
                container: None,
            });
        }
        // FUN_1403d08e0: the shot (Type 1) clashes with another team's
        // super guard (Type 3); attack_is_reflect ends it next tick.
        for v in out
            .volumes
            .iter()
            .filter(|v| v.atkp == party_spell::BLIZZARD_ATKP)
        {
            let hit = combat::swept_volume(v.centre, v.previous, v.radius, v.height)
                .into_iter()
                .any(|c| {
                    enemy_guards
                        .iter()
                        .any(|(g, gr)| combat::spheres_overlap(c, v.radius, g.to_array(), *gr))
                });
            if hit {
                m.reflected = true;
                log_event(
                    log,
                    serde_json::json!({"event":"party_reflect","tick":tick,"member":kind.name,
                    "atkp":v.atkp}),
                );
            }
        }
        if let Some(rt) = enemy.as_mut() {
            let stats = attacker(kind, &m.save, &m.gear, &m.abilities);
            for v in &out.volumes {
                let key = KEY_BASE | 1 << 47 | (v.key & 0x7fff_ffff_ffff);
                if let Some((at, dir, effect)) = land_volume(
                    rt,
                    index,
                    kind.name,
                    &stats,
                    v,
                    key,
                    Vec3::new(facing[0], 0., facing[1]),
                    tick,
                    (sound_at, m.sound_weapon()),
                    log,
                ) && effect != 0
                    && let Some(pax) = &kind.pax
                    && let Some(calls) = spell_spark(
                        pax,
                        effect,
                        at.to_array(),
                        dir.to_array(),
                        1 << 62 | tick << 8 | (index as u64) << 4,
                        1,
                    )
                {
                    fx_calls.extend(calls);
                }
            }
        }
    }
}

/// The enemy's claws against the member (FUN_1401b0290), then the member's
/// weapon windows offered to the gallery enemies.
#[allow(clippy::too_many_arguments)]
fn member_claws_and_windows(
    view: &MemberView<'_>,
    m: &mut MemberRt,
    index: usize,
    kind: &PartyKind,
    world: &RoomWorld,
    enemy: &mut Option<EnemyRuntime>,
    party_volumes: &mut Vec<OutVolume>,
    effect_queue: &mut Vec<EffectRequest>,
    log: &mut Option<File>,
) {
    let tick = view.tick;
    // The enemy's claws against this member (FUN_1401b0290).
    if let Some(rt) = enemy.as_mut() {
        for id in m.window_atkps() {
            ensure_attack_rows(rt, id, 0);
        }
        let reflect = {
            let src = Source {
                samples: &rt.claws_now,
                attacker: &rt.shadow_attacker,
                difficulty: rt.difficulty,
                from: Vec3::from_array(rt.enemy.position),
                object: 0,
                key: SHADOW_KEY,
            };
            let row = |id: u16| rt.steps.get(&(id, 0)).map(|v| v[0]);
            receive(&src, &row, m, index, world, tick, effect_queue, log)
        };
        if let Some(Reflect { row, .. }) = reflect
            && row.refact_self != 2
            && row.reflect_motion != 0
        {
            rt.enemy
                .reflect(row.reflect_motion as usize, row.reflect_hit_back as f32);
        }
        // Code mods' enemy-side volumes (`enemy_attack_sphere`, host API
        // 1.15), each with its own numbers; nothing is there to turn away
        // when the member guards one.
        for (sample, stats) in &rt.mod_claws {
            let src = Source {
                samples: std::slice::from_ref(sample),
                attacker: stats,
                difficulty: rt.difficulty,
                from: sample.centre,
                object: 0,
                key: MOD_CLAW_KEY,
            };
            let row = |id: u16| rt.steps.get(&(id, 0)).map(|v| v[0]);
            let _ = receive(&src, &row, m, index, world, tick, effect_queue, log);
        }
    }
    // The weapon's attack windows, offered to the gallery enemies.
    if let Some(a) = m.follower.attack
        && let Some(data) = kind.motions.get(&a.motion)
    {
        let turn = Quat::from_rotation_y(m.follower.yaw);
        let at = Vec3::from_array(m.follower.position);
        for (w, atkp, list) in kind.open_windows(data, a.tick) {
            party_volumes.push(OutVolume {
                member: index,
                key: KEY_BASE | (index as u64) << 48 | m.started << 4 | w,
                atkp,
                sub: 0,
                spheres: list
                    .iter()
                    .map(|&(c, radius)| (at + turn * c, radius, radius, None))
                    .collect(),
                moving: None,
                stats: attacker(kind, &m.save, &m.gear, &m.abilities),
                origin: at,
                spell: false,
                pax: kind.weapon_pax.clone(),
                container: None,
            });
        }
    }
}

/// The member's weapon windows against the enemy's body: each window's
/// first sphere to touch it lands one counted hit (damage, sounds, spark).
#[allow(clippy::too_many_arguments)]
fn member_weapon_hits(
    view: &MemberView<'_>,
    m: &mut MemberRt,
    index: usize,
    kind: &PartyKind,
    enemy: &mut Option<EnemyRuntime>,
    sound_at: &mut Vec<(u32, &'static str, [f32; 3])>,
    effect_queue: &mut Vec<EffectRequest>,
    fx_calls: &mut Vec<spell_fx::Call>,
    log: &mut Option<File>,
) {
    let tick = view.tick;
    // The weapon's attack windows against the enemy's body.
    let (Some(a), Some(rt)) = (m.follower.attack, enemy.as_mut()) else {
        return;
    };
    let Some(data) = kind.motions.get(&a.motion) else {
        return;
    };
    if !rt.enabled || !rt.enemy.targetable() {
        return;
    }
    let turn = Quat::from_rotation_y(m.follower.yaw);
    let at = Vec3::from_array(m.follower.position);
    let enemy_at = Vec3::from_array(rt.enemy.position);
    let bodies = enemy_bodies(rt);
    for (w, atkp, list) in kind.open_windows(data, a.tick) {
        let key = KEY_BASE | (index as u64) << 48 | m.started << 4 | w;
        rt.instance_seen.insert(key, tick);
        let (aid, grp) = *rt.instance_ids.entry(key).or_insert_with(|| {
            (
                rt.ids.allocate(),
                combat::allocate_group(&mut rt.next_group),
            )
        });
        if rt.enemy.record.has(aid) || !ensure_attack_rows(rt, atkp, 0) {
            continue;
        }
        let mut hit = None;
        for &(local, radius) in &list {
            let c = at + turn * local;
            if let Some(&(b, r, high)) = bodies
                .iter()
                .find(|(b, r, _)| combat::spheres_overlap(c.to_array(), radius, b.to_array(), *r))
            {
                hit = Some((high, c, b, r));
                break;
            }
        }
        let Some((high, centre, body, body_radius)) = hit else {
            continue;
        };
        let rows = rt.steps[&(atkp, 0)].clone();
        let cure = matches!(rows[0].kind, 5 | 6);
        let (counted, row) = rt.enemy.record.hit(aid, grp, cure, |count| {
            let r = data::battle_tables::step_index(&rows, count);
            (r, rows[r].interval)
        });
        if !counted {
            continue;
        }
        let attack = params_of(&rows[row]);
        let dir = ((enemy_at - at) * Vec3::new(1., 0., 1.)).normalize_or(Vec3::new(
            m.follower.yaw.sin(),
            0.,
            m.follower.yaw.cos(),
        ));
        let stats = attacker(kind, &m.save, &m.gear, &m.abilities);
        if let Some(damage) =
            rt.enemy
                .hit_by(dir.to_array(), high, &attack, &stats, rt.difficulty, false)
        {
            rt.last_attacker = Attacker::Member(index);
            rt.hits_landed += 1;
            // FUN_1403dadf0: at the struck target; a 500xxx id from a
            // party-class attacker plays at its weapon.
            if let Some(&id) = rt.hit_sounds.get(&atkp)
                && id >= 0
            {
                let (id, from) =
                    super::object_sound(id as u32, rt.enemy.position, m.sound_weapon());
                sound_at.push((id, "party_hit", from));
            }
            // The victim's own hit sound (FUN_140410d60).
            effect_queue.push(EffectRequest::VictimSound {
                object: 0,
                reaction: rows[row].reaction,
                key: 0,
            });
            // The spark at the contact point on the Shadow's hit sphere
            // (FUN_1403d1b40), from the weapon's own container.
            let effect = rows[row].hit_effect;
            if effect != 0
                && let Some(pax) = &kind.weapon_pax
            {
                let v = centre - body;
                let y = v.y.clamp(-body_radius, body_radius);
                let across = Vec3::new(v.x, 0., v.z).normalize_or_zero()
                    * body_radius
                    * (1. - (y / body_radius).powi(2)).max(0.).sqrt();
                let contact = body + across + Vec3::Y * y;
                if let Some(calls) = spell_spark(
                    pax,
                    effect,
                    contact.to_array(),
                    dir.to_array(),
                    1 << 62 | tick << 8 | (index as u64) << 4 | 9,
                    1,
                ) {
                    fx_calls.extend(calls);
                }
            }
            log_event(
                log,
                serde_json::json!({"event":"party_hit","tick":tick,
                "member":kind.name,"atkp":atkp,"damage":damage,"enemy_hp":rt.enemy.hp,
                "spark":effect}),
            );
        }
    }
}

/// FUN_1403f6960: the members' queued items count down and heal when due
/// (FUN_1403c4ab0: the whole party for 5-7, else the one target), each with
/// the item's own element on its target.
#[allow(clippy::too_many_arguments)]
fn items_due(
    tick: u64,
    party_items: &mut Vec<PendingItem>,
    items: &Option<super::item_room::ItemRt>,
    party: &mut [MemberRt],
    enemy: &Option<EnemyRuntime>,
    vitals: &mut super::fighter::Vitals,
    player: &mut player::Player,
    system_pax: &Option<Arc<data::object_effect::Pax>>,
    fx_calls: &mut Vec<spell_fx::Call>,
    log: &mut Option<File>,
) {
    let mut due = Vec::new();
    party_items.retain_mut(|p| {
        p.delay -= 1.;
        if p.delay <= 0. {
            due.push((p.item, p.target, p.boost));
        }
        p.delay > 0.
    });
    for (item, target, boost) in due {
        let Some(info) = items
            .as_ref()
            .and_then(|rt| rt.src.items.get(&item).copied())
        else {
            continue;
        };
        let slots: Vec<usize> = if heals_all(info.works_as) {
            (0..=party.len().min(2)).collect()
        } else {
            vec![target as usize]
        };
        for slot in slots {
            // FUN_1403c4b80: a share of the maxima, the user's Item Boost
            // added to 100%.
            let pct = 100 + i32::from(boost);
            let share = |max: i32| (max * info.amount as i32 * pct + 9999) / 10000;
            let (hp_max, mp_max) = if slot == 0 {
                (enemy.as_ref().map(|_| vitals.target.max_hp), player.mp.max)
            } else if let Some(m) = party.get(slot - 1) {
                (Some(m.max_hp), m.mp.max)
            } else {
                continue;
            };
            let heal_hp = match info.works_as {
                1 | 2 | 5 | 4 | 7 => hp_max.map_or(0, share),
                _ => 0,
            };
            let heal_mp = match info.works_as {
                3 | 6 | 4 | 7 => share(mp_max),
                _ => 0,
            };
            let record = if slot == 0 {
                if enemy.is_some() {
                    vitals.hp = (vitals.hp + heal_hp).min(vitals.target.max_hp);
                }
                player.mp.add(heal_mp);
                serde_json::json!({"event":"party_item_heal","tick":tick,"item":item,
                    "target":"Sora","hp":heal_hp,"mp":heal_mp,
                    "sora_hp":enemy.as_ref().map(|_| vitals.hp),"mp_now":player.mp.cur})
            } else if let Some(m) = party.get_mut(slot - 1) {
                let was_down = heal_member(m, heal_hp);
                if heal_mp > 0 {
                    m.mp.add(heal_mp);
                }
                serde_json::json!({"event":"party_item_heal","tick":tick,"item":item,
                    "target":m.kind.name,"hp":heal_hp,"mp":heal_mp,"member_hp":m.hp,
                    "mp_now":m.mp.cur,"was_down":was_down})
            } else {
                continue;
            };
            log_event(log, record);
            // The item's own element on the target.
            fx_calls.push(spell_fx::Call {
                pax: system_pax.clone(),
                fx: player::magic::Fx::Start {
                    key: ITEM_FX | 1 << 30 | (slot as u64) << 20 | tick,
                    id: info.effect,
                    bound: Some(player::magic::Anchor::Party(slot)),
                    at: None,
                },
            });
        }
    }
}

/// One tick of every member: behaviour, the spell acts, then the hits their
/// weapons and spells land.
pub fn tick(game: &mut Game, tick: u64) {
    let Game {
        sora: Fighter { player, vitals, .. },
        params,
        world,
        party,
        target_state:
            crate::test_room::room_state::TargetState {
                selected_target,
                target_locked,
                party_forced,
                ..
            },
        fx_state:
            crate::test_room::room_state::FxState {
                effect_queue,
                fx_calls,
                fx_live,
                ..
            },
        enemy,
        party_state:
            crate::test_room::room_state::PartyState {
                party_spells,
                party_battle,
                enemy_guards,
                party_volumes,
                gallery_targets,
                party_fixed_target,
                party_items,
                party_struck,
                party_push,
                ..
            },
        unattended: crate::test_room::room_state::Unattended { magic_shift, .. },
        sound_requests: crate::test_room::room_state::SoundRequests { sound_at, .. },
        log,
        tours:
            super::room_state::Tours {
                magic: magic_tour,
                party_hit: party_hit_tour,
                party_anim: party_anim_tour,
                ..
            },
        drive,
        items,
        mission_state,
        ..
    } = game;
    let struck_last = std::mem::take(party_struck);
    party_volumes.clear();
    let fixed: Vec<GalleryTarget> = party_fixed_target.iter().copied().collect();
    // The battle flag follows an enemy near Sora or a live member attack
    // (FUN_1403ab4a0) after its delay; the KO timer reads it.
    let wanted = enemy.as_ref().is_some_and(|rt| {
        rt.enabled
            && rt.enemy.targetable()
            && Vec3::from_array(rt.enemy.position).distance(Vec3::from_array(player.position))
                < BATTLE_RANGE
    }) || party
        .iter()
        .any(|m| !m.stored && m.follower.attack.is_some())
        // The battle actors (FUN_1403ab6f0 walks every enemy-class object),
        // horizontally within the range.
        || gallery_targets.iter().any(|t| {
            let d = t.position - Vec3::from_array(player.position);
            d.x.hypot(d.z) < BATTLE_RANGE
        });
    party_battle.update(wanted);
    // A command cage holds the battle state (DAT_142a11404 = 2).
    if mission_state.command_cage {
        party_battle.on = true;
    }
    let battle = party_battle.on;
    let system_pax = drive.as_ref().and_then(|d| d.src.system_pax.clone());
    let body = player::Body {
        radius: params.radius,
        height: params.height,
        step: params.step_height,
    };
    let shadow_target = enemy
        .as_ref()
        .filter(|rt| rt.enabled && rt.enemy.targetable())
        .map(|rt| Target {
            position: rt.enemy.position,
            radius: 40.,
        });
    let shadow_centre = enemy
        .as_ref()
        .filter(|rt| rt.enabled && rt.enemy.targetable())
        .map(|rt| enemy_centre(rt).to_array());
    // The enemies the members may fight, and Sora's selection among them:
    // his current target (DAT_140ad6a78) and, while locked, his lock-on
    // (DAT_140ad6ac8).
    let enemies: Vec<GalleryTarget> = shadow_target
        .zip(shadow_centre)
        .map(|(t, c)| GalleryTarget {
            key: SHADOW_KEY,
            position: Vec3::from_array(t.position),
            centre: Vec3::from_array(c),
            radius: t.radius,
        })
        .into_iter()
        .chain(gallery_targets.iter().copied())
        .chain(fixed.iter().copied())
        .collect();
    let candidates: Vec<player::party_style::Candidate> = enemies
        .iter()
        .map(|e| player::party_style::Candidate {
            key: e.key,
            position: e.position.to_array(),
            radius: e.radius,
        })
        .collect();
    let sora_target = key_at(&enemies, *selected_target);
    let lock = sora_target.filter(|_| *target_locked);
    // A member out of the field (`away`) is no one to heal.
    let hp: party_members::Vitals = {
        let sora = enemy.as_ref().map(|_| (vitals.hp, vitals.target.max_hp));
        let mut hp = [sora, None, None, None];
        for (i, m) in party.iter().enumerate().take(3) {
            hp[i + 1] = (!m.away).then_some((m.hp, m.max_hp));
        }
        hp
    };
    // The MP of Sora and the members (a third with a code mod's
    // `party_full`), and Sora's item slots.
    let mp_all: party_members::Vitals = {
        let mut mp = [Some((player.mp.cur, player.mp.max)), None, None, None];
        for (i, m) in party.iter().enumerate().take(3) {
            mp[i + 1] = (!m.away).then_some((m.mp.cur, m.mp.max));
        }
        mp
    };
    // The tour orders its casts; the AI casts on its own elsewhere.
    let spells = (*party_spells || visual::env::is_set("KH2RW_PARTY_COMBAT"))
        && (!*magic_tour
            || *party_hit_tour
            || *party_anim_tour
            || super::magic_tour::free_party(tick, *magic_shift));
    // Heals the acts land this tick: party slot, ATKP id, healer index.
    let mut heals: Vec<(usize, u16, usize)> = Vec::new();
    // Each party slot's character, the partner a -3 voice sound names.
    let slot_chars = super::voice_partner::slot_characters(party);
    let view = MemberView {
        tick,
        struck_last: &struck_last,
        body,
        spells,
        hp,
        mp_all,
        battle,
        party_push,
        slot_chars: &slot_chars,
        system_pax: &system_pax,
        fx_live,
        enemy_guards,
    };
    for (index, m) in party.iter_mut().enumerate() {
        if m.stored {
            continue;
        }
        // FUN_1403d68b0: the MP Charge runs only while the member is up, at
        // 1 + its own MP Haste terms (status +0x20c, FUN_1403c0de0), as Sora's.
        if !m.down() {
            m.mp.tick(1., m.abilities.mp_haste);
        }
        // FUN_1403cf4b0: the member's hit record advances once a tick, its
        // group lock held while a damage motion plays.
        m.record
            .tick(1., party_hit::motion::is_damage(m.follower.motion()));
        let kind = m.kind.clone();
        // The battle style's target (FUN_1401b8910).
        let field = player::party_style::Field {
            me: m.follower.position,
            sora: player.position,
            attacker: m.attacker,
            lock,
            sora_target,
            enemies: &candidates,
            acted: m.follower.acted(),
        };
        let was = (m.targeting.target, m.targeting.far);
        let key = m.targeting.update(m.save.style, battle, &field);
        if (m.targeting.target, m.targeting.far) != was {
            log_event(
                log,
                serde_json::json!({"event":"party_target","tick":tick,"member":kind.name,
                "style":m.save.style,"target":m.targeting.target,"far":m.targeting.far}),
            );
        }
        let chosen = key.and_then(|k| enemies.iter().find(|e| e.key == k));
        let mut target = chosen.map(|e| Target {
            position: e.position.to_array(),
            radius: e.radius,
        });
        // `friend_set_target` (10:14) mode 1 holds the member's target at
        // the script's place (FUN_1401b8070, +0xbf8).
        let forced = party_forced.get(index).copied().flatten();
        if let Some(p) = forced {
            target = Some(Target {
                position: p,
                radius: 0.,
            });
        }
        let centre = chosen.map(|e| e.centre.to_array());
        // The Bash: the engine runs the `blade` act of Goofy's own script, and
        // the member follows what it says.
        // An act of the member's own script (Goofy's Bash, a guest's
        // special): the engine runs it and the member follows what it says.
        let acting = m
            .follower
            .attack
            .and_then(|a| a.spell)
            .and_then(|s| s.act());
        let bashing = acting.is_some();
        if !bashing {
            m.blade = None;
            m.shield = None;
            m.bash_keys.clear();
        }
        let (scripted, bash_attacks) = member_act(
            &view, m, index, &kind, bashing, acting, centre, world, player, fx_calls, log,
        );
        let was = member_step(
            &view, m, &kind, target, centre, scripted, world, player, log,
        );
        member_weapon_and_voices(
            &view, m, index, &kind, target, bashing, world, fx_calls, log,
        );
        member_items_and_acts(
            &view,
            m,
            index,
            &kind,
            target,
            was,
            party_items,
            fx_calls,
            log,
        );
        member_bash_volumes(
            &view,
            m,
            index,
            &kind,
            &bash_attacks,
            enemy,
            party_volumes,
            party_struck,
            sound_at,
            fx_calls,
            log,
        );
        member_cast(
            &view,
            m,
            index,
            &kind,
            centre,
            world,
            enemy,
            party_volumes,
            &mut heals,
            sound_at,
            fx_calls,
            log,
        );
        member_claws_and_windows(
            &view,
            m,
            index,
            &kind,
            world,
            enemy,
            party_volumes,
            effect_queue,
            log,
        );
        member_weapon_hits(
            &view,
            m,
            index,
            &kind,
            enemy,
            sound_at,
            effect_queue,
            fx_calls,
            log,
        );
    }
    // The guard spheres are read once, by the tick that follows their
    // making.
    enemy_guards.clear();
    items_due(
        tick,
        party_items,
        items,
        party,
        enemy,
        vitals,
        player,
        &system_pax,
        fx_calls,
        log,
    );
    // attack_strike on the chosen member: Cure's heal is an ATKP Type 6 row,
    // (Power x Magic + 99) / 100 with the healer's Magic, clamped to the
    // maximum HP.
    for (slot, atkp, healer) in heals {
        let Some((stats, healer_name)) = party.get(healer).map(|m| {
            (
                attacker(&m.kind, &m.save, &m.gear, &m.abilities),
                m.kind.name,
            )
        }) else {
            continue;
        };
        let Some(rt) = enemy.as_mut() else { continue };
        if !ensure_attack_rows(rt, atkp, 0) {
            continue;
        }
        let attack = params_of(&rt.steps[&(atkp, 0)][0]);
        let full = combat::TargetState::full(vitals.target.max_hp);
        let amount = combat::damage_with(&stats, &attack, &vitals.target, &full);
        let record = if slot == 0 {
            vitals.hp = (vitals.hp + amount).min(vitals.target.max_hp);
            serde_json::json!({"event":"party_heal","tick":tick,"healer":healer_name,
                "atkp":atkp,"amount":amount,"target":"Sora","hp":vitals.hp})
        } else if let Some(member) = party.get_mut(slot - 1) {
            let was_down = heal_member(member, amount);
            serde_json::json!({"event":"party_heal","tick":tick,"healer":healer_name,
                "atkp":atkp,"amount":amount,"target":member.kind.name,"hp":member.hp,
                "was_down":was_down})
        } else {
            continue;
        };
        log_event(log, record);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Meshes made while a reorder waits for `renumber` (a loaded save's
    /// party, then the room's spawn), a second reorder, a leaver: each mesh
    /// ends on the member it was made for.
    #[test]
    fn meshes_follow_party_reorders() {
        // The pending order as `mesh_number` reads it.
        let number = |order: &[usize], k: usize| order.get(k).copied().unwrap_or(k);
        // A save's row swaps [Donald, Goofy]; the room spawns after it.
        let order = vec![1, 0];
        let spawned: Vec<usize> = (0..2).map(|k| number(&order, k)).collect();
        let after: Vec<usize> = spawned.iter().map(|&n| renumbered(&order, n)).collect();
        assert_eq!(after, [0, 1]);
        // Two reorders before `renumber`: three members, then a swap back.
        let first = vec![2, 0, 1];
        let both = compose_orders(&first, &[1, 2, 0]);
        // Member k now was member both[k] before either: its meshes land on k.
        for (k, &old) in both.iter().enumerate() {
            assert_eq!(renumbered(&both, old), k);
        }
        assert_eq!(both, [0, 1, 2]);
        // A leaver while the order waits.
        let mut order = vec![2, 0, 1];
        drop_from_order(&mut order, 0);
        assert_eq!(order, [0, 1]);
        let mut order = vec![2, 0, 1];
        drop_from_order(&mut order, 1);
        assert_eq!(order, [1, 0]);
    }
}

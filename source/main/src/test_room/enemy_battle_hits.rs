//! Contact bridge for admitted gallery brains and the existing player battle
//! context. The legacy battle step advances the shared player hit record first.
use super::debug_menu::overlay;
use super::{
    EffectRequest, Fighter, Game, HitContainer, enemy_combat::WorldShape,
    enemy_gallery::GalleryActor, ensure_attack_rows, magic_room, params_of, party_room,
};
use bevy::prelude::*;
use data::battle_tables;
use player::abilities;
use player::{World, combat};
use std::collections::HashMap;

#[derive(Default)]
pub struct ContactState {
    pub incoming_ids: HashMap<(u64, usize), (u8, i32)>,
    /// A script attack object's id and group by its window: it keeps them
    /// until the script frees the object (`attack_free`), across acts.
    pub script_ids: HashMap<usize, (u8, i32)>,
    pub previous: HashMap<(u64, usize, usize), Vec3>,
    pub outgoing_previous: HashMap<(u64, usize), Vec3>,
    /// The attacks of Sora's each script attack has met, by its window: the
    /// attack's own record (+0x3c, FUN_1403d2140).
    met: HashMap<usize, Vec<u8>>,
    serial: Option<u64>,
    rewarded: bool,
}
impl ContactState {
    fn defeat_reward(&mut self, hp: i32) -> bool {
        if hp > 0 || self.rewarded {
            false
        } else {
            self.rewarded = true;
            true
        }
    }
}

/// Volume keys of the party host's enemies' attacks on this game's Sora: this
/// bit, then the attack's number (`shared_fight::Aimed::instance`).
/// [rewrite design: the key space]
const AIMED_KEY: u64 = 1 << 57;
/// How far past its reach another player may stand for an attack to go to his
/// game: he is shown here some ticks behind. [rewrite design]
const AIMED_NEAR: f32 = 600.;

/// Something of an enemy that can hit Sora this frame: a motion attack window
/// or an attack object its script placed. Shapes are (kind, ordinal, centre,
/// radius, height, the previous centre to sweep from).
struct Candidate {
    window: usize,
    atkp: u16,
    sub: u8,
    script_slot: Option<usize>,
    /// A script attack's own combo group (its +0x24 before the ATKP row's
    /// byte is applied); negative for none and for a motion window.
    group: i32,
    /// Applied by `attack_strike`: no hit callback runs for it.
    direct: bool,
    shapes: Vec<(u8, usize, Vec3, f32, f32, Option<Vec3>)>,
    /// A script attack's direction rule (`YS::ATTACK_MAGIC`); `None` for a
    /// motion window, an `YS::ATTACK_OBJ` of the actor itself.
    strike: Option<combat::StrikeFrom>,
}

/// The direction rule of an actor's motion window: the actor is its owner
/// and direction object, unless an ATKP row of team 1 names Sora
/// (FUN_1403cf830).
fn window_strike(at: Vec3, team: u8, sora_at: Vec3) -> combat::StrikeFrom {
    let source = if combat::strike_from_player(team) {
        sora_at
    } else {
        at
    };
    combat::StrikeFrom::Object {
        source: Some(source.to_array()),
        owner: at.to_array(),
    }
}

/// Script attack objects use window numbers from here up so they never collide
/// with a motion window's.
const SCRIPT_WINDOW: usize = 0x1000;

#[derive(Clone)]
struct Volume {
    key: u64,
    atkp: u16,
    sub: u8,
    centres: Vec<VolumeCentre>,
    moving: Option<Vec3>,
    magic: Option<u64>,
    guard: bool,
    /// A party member's volume (party_room::OutVolume): the member, its
    /// attacker stats and origin, and whether it sweeps like a spell's.
    /// `origin` is also a Keyblade window's: the Keyblade object plays the
    /// window, so it is the attack's owner and direction object
    /// (FUN_1403cf830); `None` is Sora's place.
    member: Option<usize>,
    stats: Option<combat::AttackerStats>,
    origin: Option<Vec3>,
    swept: bool,
    pax: Option<std::sync::Arc<data::object_effect::Pax>>,
    /// The running limit's container (party_room::OutVolume::container).
    container: Option<std::sync::Arc<data::object_effect::Pax>>,
    /// The battle actor whose motion window carries the attack, for an
    /// attack Sora owns there (an ATKP row of team 1; `enemy_window_volumes`):
    /// it does not strike its own carrier, and its OBJ_ATTACK runs on a hit.
    from_actor: Option<u64>,
    /// The one battle actor the volume strikes: a direct strike of the
    /// actor's own script on itself (`enemy_strike_volumes`).
    only_actor: Option<u64>,
    /// The attack's team mask (+0x39), for an enemy's window that strikes
    /// the other actors of the teams in it (`enemy_window_volumes`).
    teams: Option<u8>,
}
type VolumeCentre = (Vec3, f32, f32, Option<Vec3>);

/// The places of the weapons a hit sound can play at this tick: Sora's two
/// Keyblade slots and each member's slot-0 weapon.
struct Weapons {
    blades: [Option<super::SoundWeapon>; 2],
    members: Vec<Option<super::SoundWeapon>>,
}

impl Weapons {
    /// FUN_1403dadf0's weapon for volume `v`'s owner: a member's slot-0
    /// weapon, the Keyblade that plays the window, or for Sora's own windows
    /// his slot-0 weapon (obj+0xd60). [I] A spell's owner is taken as not of
    /// the PARTY or WEAPON class.
    fn of(&self, v: &Volume) -> Option<super::SoundWeapon> {
        if let Some(i) = v.member {
            return self.members.get(i).copied().flatten();
        }
        if v.magic.is_some() {
            return None;
        }
        match (v.key >> 5) & 3 {
            1 => self.blades[1],
            _ => self.blades[0],
        }
    }
}

/// FUN_1403c94c0 between an attack volume (a sphere, else a round kind-0
/// shape) and a target shape of kind 0, 1 or 3.
fn overlap(centre: Vec3, radius: f32, height: f32, sphere: bool, target: &WorldShape) -> bool {
    use player::body_push::{CYLINDER, SPHERE, Shape, overlap};
    overlap(
        &Shape {
            kind: if sphere { SPHERE } else { CYLINDER },
            centre: centre.to_array(),
            radius,
            height,
        },
        &Shape {
            kind: target.shape,
            centre: target.centre.to_array(),
            radius: target.radius,
            height: target.height,
        },
    )
}

fn allocate(ids: &mut combat::AttackIds, next_group: &mut i32, combo: u8) -> (u8, i32) {
    allocate_in(ids, next_group, combo, -1)
}

/// FUN_1403cf830's +0x24: the ATKP row's combo byte (+0x2c) when it is not
/// zero, else the group the attack was made with when that is not negative
/// (a script's `attack_new` argument), else a new one (FUN_1403cf490).
fn allocate_in(
    ids: &mut combat::AttackIds,
    next_group: &mut i32,
    combo: u8,
    given: i32,
) -> (u8, i32) {
    let group = match (combo, given) {
        (0, g) if g >= 0 => g,
        (0, _) => combat::allocate_group(next_group),
        (c, _) => c as i32,
    };
    (ids.allocate(), group)
}

fn event(log: &mut Option<std::fs::File>, value: serde_json::Value) {
    if let Some(file) = log {
        let _ = serde_json::to_writer(&mut *file, &value);
        let _ = std::io::Write::write_all(file, b"\n");
    }
}

/// Sora's own attack volumes this frame: each Keyblade's windows on its
/// blade spheres, and his body's attack windows on his attack shapes.
#[allow(clippy::too_many_arguments)]
fn sora_volumes(
    rt: &mut super::room_enemy::EnemyRuntime,
    cp: &super::clip_poses::ClipPoses,
    frame: usize,
    sora_at: Vec3,
    sora_turn: Quat,
    action_started: u64,
    sora_attack: &HashMap<u8, Vec<super::character_kit::AttackShape>>,
) -> Vec<Volume> {
    let mut volumes = Vec::new();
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
        // The Keyblade object's place (+0x888: its world matrix's
        // translation, keyblade_origin): the windows' direction object.
        let blade_at =
            sora_at + sora_turn * weapon[f.min(weapon.len() - 1)].transform_point3(Vec3::ZERO);
        for (window, &(start, end, atkp, group)) in hits.iter().enumerate() {
            if frame < start as usize || frame >= end as usize || !ensure_attack_rows(rt, atkp, 0) {
                continue;
            }
            let centres = rt.blade[hand]
                .get(&group)
                .into_iter()
                .flatten()
                .map(|&(offset, radius)| {
                    (
                        sora_at + sora_turn * to_model.transform_point3(offset),
                        radius,
                        radius,
                        None,
                    )
                })
                .collect();
            volumes.push(Volume {
                key: (action_started << 7) | (hand as u64) << 5 | window as u64,
                atkp,
                sub: 0,
                centres,
                moving: None,
                magic: None,
                guard: matches!(rt.rows[&atkp].kind, 2 | 3),
                member: None,
                stats: None,
                origin: Some(blade_at),
                swept: false,
                pax: None,
                container: None,
                from_actor: None,
                only_actor: None,
                teams: None,
            });
        }
    }
    if let Some(bones) = cp.body.get(frame.min(cp.body.len().saturating_sub(1))) {
        for (window, &(start, end, atkp, group)) in cp.actor_hits.iter().enumerate() {
            if frame < start as usize || frame >= end as usize || !ensure_attack_rows(rt, atkp, 0) {
                continue;
            }
            let centres = sora_attack
                .get(&group)
                .into_iter()
                .flatten()
                .filter_map(|s| {
                    Some((
                        s.centre(bones, sora_at, sora_turn)?,
                        s.radius,
                        s.height,
                        None,
                    ))
                })
                .collect();
            volumes.push(Volume {
                key: (action_started << 7) | 2 << 5 | window as u64,
                atkp,
                sub: 0,
                centres,
                moving: None,
                magic: None,
                guard: matches!(rt.rows[&atkp].kind, 2 | 3),
                member: None,
                stats: None,
                origin: None,
                swept: false,
                pax: None,
                container: None,
                from_actor: None,
                only_actor: None,
                teams: None,
            });
        }
    }
    volumes
}

/// The other attack volumes Sora's enemies are struck by: his spells', a
/// created move's, the final ride's vehicle shots and the party's (one
/// tick old; the combat tour keeps the party out), and code mods' attacks.
#[allow(clippy::too_many_arguments)]
fn push_other_volumes(
    volumes: &mut Vec<Volume>,
    rt: &mut super::room_enemy::EnemyRuntime,
    magic: &Option<magic_room::MagicRt>,
    move_runner: &super::move_runner::Runner,
    mod_attacks: &[super::screen_compose::ActiveVolume],
    vehicle: &[super::minigame_room::VehicleVolume],
    party_volumes: &[party_room::OutVolume],
    enemy_battle_tour: bool,
) {
    if let Some(m) = magic.as_ref() {
        for v in &m.volumes {
            if !ensure_attack_rows(rt, v.atkp, v.sub) {
                continue;
            }
            volumes.push(Volume {
                key: magic_room::KEY_BASE | v.key,
                atkp: v.atkp,
                sub: v.sub,
                centres: vec![(
                    Vec3::from_array(v.centre),
                    v.radius,
                    v.height,
                    v.previous.map(Vec3::from_array),
                )],
                moving: v.moving.map(Vec3::from_array),
                magic: Some(v.key),
                guard: v.role == player::magic::Role::Guard,
                member: None,
                stats: None,
                origin: None,
                swept: false,
                pax: None,
                container: None,
                from_actor: None,
                only_actor: None,
                teams: None,
            });
        }
    }
    // A created move's own volumes and flying hits (`move_runner`).
    for (key, atkp, spheres) in move_runner.volumes.iter().cloned() {
        if !ensure_attack_rows(rt, atkp, 0) {
            continue;
        }
        volumes.push(Volume {
            key,
            atkp,
            sub: 0,
            centres: spheres
                .into_iter()
                .map(|(c, r, h)| (c, r, h, None))
                .collect(),
            moving: move_runner.moving(key).map(Vec3::from_array),
            magic: None,
            guard: false,
            member: None,
            stats: None,
            origin: None,
            swept: false,
            pax: None,
            container: None,
            from_actor: None,
            only_actor: None,
            teams: None,
        });
    }
    // Code mods' attack volumes (`mod_hooks`): Sora's numbers, struck from
    // his own object, one attack id per key while the mod keeps it.
    // [rewrite design: the original has no mods]
    for (key, atkp, spheres) in mod_attacks.iter().cloned() {
        if !ensure_attack_rows(rt, atkp, 0) {
            continue;
        }
        volumes.push(Volume {
            key,
            atkp,
            sub: 0,
            centres: spheres
                .into_iter()
                .map(|(c, r, h)| (c, r, h, None))
                .collect(),
            moving: None,
            magic: None,
            guard: matches!(rt.rows[&atkp].kind, 2 | 3),
            member: None,
            stats: None,
            origin: None,
            swept: false,
            pax: None,
            container: None,
            from_actor: None,
            only_actor: None,
            teams: None,
        });
    }
    // The final ride's vehicle attacks (minigame_room.rs): Laser's homing
    // shots, each an attack sphere of its own, and the Megalaser's lines.
    for (key, atkp, spheres) in vehicle.iter().cloned() {
        if !ensure_attack_rows(rt, atkp, 0) {
            continue;
        }
        volumes.push(Volume {
            key: super::minigame_room::VEHICLE_KEY | key,
            atkp,
            sub: 0,
            centres: spheres
                .into_iter()
                .map(|(centre, radius)| (centre, radius, radius, None))
                .collect(),
            moving: None,
            magic: None,
            guard: false,
            member: None,
            stats: None,
            origin: None,
            swept: false,
            pax: None,
            container: None,
            from_actor: None,
            only_actor: None,
            teams: None,
        });
    }
    // The party's attacks (party_room::tick, one tick old).
    // The combat tour is Sora's exercise of three actors: the party stays out.
    // `KH2RW_PARTY_COMBAT` lets the party fight in it for a one-off check.
    let party_out = enemy_battle_tour && !visual::env::is_set("KH2RW_PARTY_COMBAT");
    for pv in party_volumes.iter().filter(|_| !party_out) {
        if !ensure_attack_rows(rt, pv.atkp, pv.sub) {
            continue;
        }
        volumes.push(Volume {
            key: pv.key,
            atkp: pv.atkp,
            sub: pv.sub,
            centres: pv.spheres.clone(),
            moving: pv.moving,
            magic: None,
            guard: false,
            member: (pv.member != party_room::SCENE_MEMBER).then_some(pv.member),
            stats: Some(pv.stats),
            origin: Some(pv.origin),
            swept: pv.spell,
            pax: pv.pax.clone(),
            container: pv.container.clone(),
            from_actor: None,
            only_actor: None,
            teams: None,
        });
    }
}

/// Volume keys of the enemies' windows Sora owns, by the actor, the window's
/// collision group and its ATKP: the attack set (+0xc10, FUN_1403d25d0)
/// keeps the attack of a group and owner while its window stays open, a
/// restarted motion included, so one hit id lives that long and what it
/// struck is not struck again. [rewrite design: the key space]
const ENEMY_WINDOW_KEY: u64 = 1 << 59;

/// Whether an ATKP row of team 1 makes Sora the attack's owner
/// (FUN_1403cf830: +0x10 becomes DAT_142a105d0, the team byte +0x38 is 1,
/// and the mask +0x39 = !(1 << 1 | 1) leaves teams 0 and 1 out).
fn sora_owns(assets: &super::enemy_combat::EnemyCombat, atkp: u16) -> bool {
    assets.attack_steps(atkp, 0).is_ok_and(|rows| {
        rows.first()
            .is_some_and(|r| combat::strike_from_player(r.team))
    })
}

/// Whether the mask of a motion window's attack holds Sora's team: not for
/// one he owns, nor for an ally's (team 1).
fn reaches_sora(battle: &super::enemy_battle::BattleActor, atkp: u16) -> bool {
    let row_team = (battle.assets.attack_steps(atkp, 0).ok())
        .and_then(|rows| rows.first().map(|r| r.team))
        .unwrap_or(0);
    let mask = attack_mask(row_team, battle.brain.team());
    team_in(mask, super::enemy_script::SORA_TEAM.into())
}

/// The open motion windows of the battle actors whose attack Sora owns:
/// they strike the other actors as his own volumes do, with his numbers,
/// and never him. The final ride's gauge enemies take this way into the
/// dragon (EH_G_EX290's `blow_to_boss`, motion 181, ATKP 1626 of team 1).
///
/// The other windows strike the other actors too, as an attack of any object
/// strikes any object whose team its mask holds: FUN_1403cf830 gives a row of
/// team 0 its owner's team (+0x4dc, 3 read as 4) and the mask leaves team 0
/// and that team out. The battle objects are team 2 (FUN_140411700), so their
/// windows pass over each other; Lock, Shock and Barrel's toys (team 1) in
/// Halloween Town's Wrapping Room strike the presents (team 2), whose
/// OBJ_DAMAGE takes ATKP 268, 272 and 277 as `hit_trio`. [I] Such a window
/// strikes with the owner's ENMP numbers through Sora's hit path, as the
/// windows he owns do, and is tested only against the actors (Sora takes the
/// windows as before).
fn enemy_window_volumes(
    volumes: &mut Vec<Volume>,
    rt: &mut super::room_enemy::EnemyRuntime,
    actors: &[GalleryActor],
) {
    let teams: Vec<i32> = actors
        .iter()
        .filter_map(|a| a.battle.as_ref())
        .filter(|b| b.error.is_none() && b.brain.alive())
        .map(|b| b.brain.team())
        .collect();
    for actor in actors {
        let Some(battle) = actor.battle.as_ref() else {
            continue;
        };
        // [Rewrite debug] Doesn't attack back: its attacks reach no one.
        if battle.error.is_some() || battle.paused || !battle.brain.alive() || battle.rules.harmless
        {
            continue;
        }
        for w in &battle.windows {
            if !w.active(battle.frame)
                || !ensure_attack_rows(rt, w.id, 0)
                || only_meets(&rt.steps[&(w.id, 0)][0])
            {
                continue;
            }
            let mask = if sora_owns(&battle.assets, w.id) {
                None
            } else {
                let row_team = rt.steps[&(w.id, 0)][0].team;
                let mask = attack_mask(row_team, battle.brain.team());
                if !teams.iter().any(|&t| team_in(mask, t)) {
                    continue;
                }
                Some(mask)
            };
            let centres = battle
                .pose
                .attacks
                .get(&w.group)
                .into_iter()
                .flatten()
                .map(|s| (s.centre, s.radius, s.height, None))
                .collect();
            volumes.push(Volume {
                key: ENEMY_WINDOW_KEY
                    | (actor.id & 0xffff) << 32
                    | u64::from(w.group) << 16
                    | u64::from(w.id),
                atkp: w.id,
                sub: 0,
                centres,
                moving: None,
                magic: None,
                guard: false,
                member: None,
                stats: mask.map(|_| battle.assets.attacker),
                origin: Some(actor.position),
                swept: false,
                pax: None,
                container: None,
                from_actor: Some(actor.id),
                only_actor: None,
                teams: mask,
            });
        }
    }
}

/// Whether the volume strikes an object of `team` (FUN_1403d2060: the
/// attack's mask holds the object's team, except for the healing types 5 and
/// 6). Sora and the members are team 1, and no mask holds team 0: the allies
/// of the battle rooms (objentry type 9: Hercules, Leon, Tron) have it, so
/// nothing of Sora's hurts them. What a script strikes itself with
/// (`only_actor`) asks no team.
fn reaches_team(v: &Volume, row: &battle_tables::Attack, team: i32) -> bool {
    let mask = v
        .teams
        .unwrap_or_else(|| attack_mask(row.team, super::enemy_script::SORA_TEAM.into()));
    v.only_actor.is_some() || heals(row) || team_in(mask, team)
}

/// ATKP types 5 and 6 heal, and ask no team.
fn heals(row: &battle_tables::Attack) -> bool {
    matches!(row.kind, 5 | 6)
}

/// What Sora strikes with leaves an object of `team` out, as the allies of
/// the battle rooms (`reaches_team`).
pub fn sora_spares(team: i32) -> bool {
    !team_in(attack_mask(0, super::enemy_script::SORA_TEAM.into()), team)
}

/// FUN_1403cf830's team mask (+0x39) for an ATKP row of `row_team` its owner
/// of team `owner` plays.
fn attack_mask(row_team: u8, owner: i32) -> u8 {
    let t = if row_team == 0 {
        owner as u32 & 0xff
    } else {
        u32::from(row_team)
    };
    let t = if t == 3 { 4 } else { t };
    !((1u32.checked_shl(t).unwrap_or(0) | 1) as u8)
}

/// The mask holds `team`.
fn team_in(mask: u8, team: i32) -> bool {
    (0..8).contains(&team) && mask >> team & 1 != 0
}

/// Volume keys of the attacks the scripts place: the maker, the attack's
/// serial and its slot. [rewrite design: the key space]
const SCRIPT_ATTACK_KEY: u64 = 1 << 54;

/// The attacks the battle actors' scripts place (`attack_new`) strike the
/// other actors whose team their mask holds, like any attack: Hercules' ball
/// (ATKP 1189 of team 1) turned at Hades strikes him, and Hades' fire strikes
/// Hercules. One that strikes is marked hit, which ends most of their threads.
///
/// Halloween Town's wrapping gun is the player (YS::NMPLAYER), so the shots
/// its script's magic threads place (F_NM180's `attack_new` of ATKP 972..974,
/// team 4) are the player's attacks: they strike the other actors (the
/// presents' OBJ_DAMAGE counts them) with his numbers, and never the gun or
/// Sora, who stands in it.
fn script_attack_volumes(
    volumes: &mut Vec<Volume>,
    rt: &mut super::room_enemy::EnemyRuntime,
    actors: &[GalleryActor],
) {
    let teams: Vec<(u64, i32)> = actors
        .iter()
        .filter_map(|a| Some((a.id, a.battle.as_ref()?)))
        .filter(|(_, b)| b.error.is_none() && b.brain.alive())
        .map(|(id, b)| (id, b.brain.team()))
        .collect();
    for actor in actors {
        let Some(battle) = actor.battle.as_ref() else {
            continue;
        };
        if battle.error.is_some() || !battle.brain.alive() || battle.rules.harmless {
            continue;
        }
        let gun = super::nm_gun::is_gun(battle.assets.object_id);
        for a in battle.brain.script_attacks() {
            let (Ok(atkp), Ok(sub), Ok(slot)) = (
                u16::try_from(a.id),
                u8::try_from(a.extra.max(0)),
                u16::try_from(a.slot),
            ) else {
                continue;
            };
            let reaches = if gun {
                team_in(a.teams, 2)
            } else {
                (teams.iter()).any(|&(id, t)| id != actor.id && team_in(a.teams, t))
            };
            if !reaches
                || !ensure_attack_rows(rt, atkp, sub)
                || only_meets(&rt.steps[&(atkp, sub)][0])
            {
                continue;
            }
            let at = Vec3::from_array(a.position);
            volumes.push(Volume {
                key: SCRIPT_ATTACK_KEY
                    | (actor.id & 0xffff) << 32
                    | (a.serial & 0xffff) << 16
                    | u64::from(slot),
                atkp,
                sub,
                centres: vec![(at, a.radius, a.radius, a.previous.map(Vec3::from_array))],
                moving: a.previous.map(|p| at - Vec3::from_array(p)),
                magic: None,
                guard: false,
                member: None,
                stats: (!gun).then_some(battle.assets.attacker),
                origin: Some(actor.position),
                swept: true,
                pax: None,
                container: None,
                from_actor: Some(actor.id),
                only_actor: None,
                teams: (!gun).then_some(a.teams),
            });
        }
    }
}

/// The attacks a battle actor's script strikes on the actor itself
/// (`attack_strike` with its own handle, 2:17): Twilight Thorn's reaction
/// commands (B_EX100's trigger 17 makes ATKP 1305..1307 with the player as
/// owner and strikes itself, FUN_1401b8250). The strike lands on the actor's
/// body without a shape of its own, so the volume is the first body shape
/// that is on, for that actor only.
fn enemy_strike_volumes(
    volumes: &mut Vec<Volume>,
    rt: &mut super::room_enemy::EnemyRuntime,
    actors: &mut [GalleryActor],
) {
    for actor in actors {
        let Some(battle) = actor.battle.as_mut() else {
            continue;
        };
        let super::enemy_battle::Brain::Script(brain) = &mut battle.brain else {
            continue;
        };
        let strikes = brain.take_enemy_strikes();
        if battle.error.is_some() || !battle.brain.alive() {
            continue;
        }
        let groups = battle.assets.default_groups;
        let Some(shape) = battle
            .pose
            .body
            .iter()
            .find(|s| battle.brain.group_on(s.group, groups))
        else {
            continue;
        };
        for (_, [id, extra], serial, from) in strikes {
            let from = from.map(Vec3::from_array);
            let (Ok(atkp), Ok(sub)) = (u16::try_from(id), u8::try_from(extra)) else {
                continue;
            };
            if !ensure_attack_rows(rt, atkp, sub) {
                continue;
            }
            volumes.push(Volume {
                key: ENEMY_WINDOW_KEY
                    | 1 << 58
                    | (actor.id & 0xffff) << 40
                    | (serial & 0xff_ffff_ffff),
                atkp,
                sub,
                centres: vec![(shape.centre, shape.radius, shape.height, None)],
                moving: from.map(|f| shape.centre - f),
                magic: None,
                guard: false,
                member: None,
                stats: None,
                origin: from,
                swept: false,
                pax: None,
                container: None,
                from_actor: None,
                only_actor: Some(actor.id),
                teams: None,
            });
        }
    }
}

/// What the phases of `tick`'s per-actor loop share: this tick's reads and
/// the game state they change.
struct Hits<'a> {
    tick: u64,
    sora_at: Vec3,
    sora_facing: Vec3,
    damage_motion: bool,
    weapons: &'a Weapons,
    volumes: &'a [Volume],
    sora_body: &'a [(Vec3, f32, bool)],
    rt: &'a mut super::room_enemy::EnemyRuntime,
    player: &'a mut player::Player,
    vitals: &'a mut super::fighter::Vitals,
    clips: &'a mut player::Clips,
    magic: &'a mut Option<magic_room::MagicRt>,
    drive: &'a mut Option<super::drive_room::DriveRt>,
    party: &'a mut Vec<party_room::MemberRt>,
    world: &'a mut super::room_area::RoomWorld,
    wall: &'a mut super::wall_hit::WallHit,
    items: &'a mut Option<super::item_room::ItemRt>,
    move_runner: &'a mut super::move_runner::Runner,
    log: &'a mut Option<std::fs::File>,
    sound_at: &'a mut Vec<(u32, &'static str, [f32; 3])>,
    effect_queue: &'a mut Vec<EffectRequest>,
    fx_calls: &'a mut Vec<super::spell_fx::Call>,
    party_struck: &'a mut Vec<(usize, u64)>,
    enemy_guards: &'a mut Vec<(Vec3, f32)>,
    gallery_targets: &'a mut Vec<party_room::GalleryTarget>,
    struggle_prize: &'a mut bool,
    struggle_orbs: &'a mut Vec<super::struggle_orbs::StruggleOrb>,
    colosseum_prize: &'a mut bool,
    battle_won: &'a mut bool,
    defeated_keys: &'a mut Vec<u16>,
    hero_hit_tick: &'a mut Option<u64>,
    /// A blow on Sora takes him off what carries him (FUN_1403d2fe0).
    sora_let_go: bool,
    action_started: &'a mut u64,
    enemy_incoming_hits: &'a mut u64,
    enemy_outgoing_hits: &'a mut u64,
    sora_damages: &'a mut Vec<super::enemy_script::SoraDamage>,
    cheats: &'a mut super::debug_menu::Cheats,
    enemy_battle_tour: &'a mut bool,
    /// The actors whose attack reached another this tick, the attack with
    /// its slot when the script placed it, and the struck actor
    /// (`enemy_window_volumes`, `script_attack_volumes`).
    carried_hits: Vec<(u64, u16, Option<usize>, u64)>,
    /// [Rewrite design] Where the other players' Soras of a party's host
    /// stand (none: no other player): their games test the actors' attacks on
    /// them, and take their own share of what the actors leave.
    others: Vec<Vec3>,
}

/// One shape of an attack this tick: its kind, centre, radius and height, and
/// where the sweep to it starts.
type Swung = (u8, Vec3, f32, f32, Option<Vec3>);

/// Whose attack it is that Sora takes: its actor, where it stands, and its
/// numbers.
struct Striker<'a> {
    id: u64,
    /// Its object in the scripts' list.
    script: Option<u32>,
    object: u32,
    at: Vec3,
    stats: &'a combat::AttackerStats,
    sstm: &'a player::actor_physics::Sstm,
}

/// What came of an attack that reached Sora.
struct Landed {
    counted: bool,
    row: usize,
    direction: Vec3,
}

/// The fields of a gallery actor the phases read or set beside its battle.
struct ActorRef<'a> {
    id: u64,
    /// The other player it is after, and where he stands (None: this game's
    /// Sora, `GalleryActor::chase_slot`).
    after: Option<(u8, Vec3)>,
    position: Vec3,
    error: &'a mut Option<String>,
}

/// The attack that reaches Sora first: ids, ATKP rows, high, ATKP id,
/// (claw, body, body radius), the script slot, applied directly, the strike.
type IncomingHit = (
    (u8, i32),
    Vec<battle_tables::Attack>,
    bool,
    u16,
    (Vec3, Vec3, f32),
    Option<usize>,
    bool,
    Option<combat::StrikeFrom>,
);

/// The actor's TARGET point for the party's AI, its scattered and dropped
/// prizes, and a defeat's EXP, Drive EXP and record.
#[allow(clippy::too_many_arguments)]
fn actor_aim_and_prizes(
    cx: &mut Hits<'_>,
    actor: &mut ActorRef<'_>,
    battle: &mut super::enemy_battle::BattleActor,
) {
    let enemy_battle_tour = &mut *cx.enemy_battle_tour;
    let gallery_targets = &mut *cx.gallery_targets;
    let player = &mut *cx.player;
    let party = &mut *cx.party;
    let colosseum_prize = &mut *cx.colosseum_prize;
    let struggle_orbs = &mut *cx.struggle_orbs;
    let log = &mut *cx.log;
    let world = &mut *cx.world;
    let rt = &mut *cx.rt;
    let items = &mut *cx.items;
    let defeated_keys = &mut *cx.defeated_keys;
    let vitals = &mut *cx.vitals;
    let drive = &mut *cx.drive;
    let tick = cx.tick;
    // [Rewrite design] Each other player's game gives him his own prizes and
    // EXP of it (`shared_rewards`).
    use super::shared_rewards::{What, note as note_reward};
    let shared = !cx.others.is_empty();
    // Where the party's AI may aim: the actor's TARGET point.
    if !(*enemy_battle_tour && !visual::env::is_set("KH2RW_PARTY_COMBAT"))
        && battle.brain.targetable()
        && let Some(shape) = battle.pose.targets.first()
    {
        gallery_targets.push(party_room::GalleryTarget {
            key: actor.id + 1,
            position: Vec3::from_array(battle.brain.position()),
            centre: shape.centre,
            radius: 40.,
        });
    }
    // A script scatters its own prize row when its death act asks
    // (`obj_scatter_prize`); the hand ports drop the bound row at the
    // kill.
    let mut scatter: Vec<(data::battle_tables::Prize, [f32; 3])> = match &mut battle.brain {
        super::enemy_battle::Brain::Script(a) => std::mem::take(&mut a.prizes)
            .into_iter()
            .filter_map(|(id, at)| Some((battle.assets.prize_row(id)?, at)))
            .collect(),
        _ => Vec::new(),
    };
    // `prize_appear_num`: the prizes start where the script says, with the
    // drop's random velocity (FUN_1403dc3d0).
    if let super::enemy_battle::Brain::Script(a) = &mut battle.brain {
        for (kind, count, at) in std::mem::take(&mut a.prize_orbs) {
            if shared {
                note_reward(
                    tick,
                    actor.id,
                    at,
                    What::Orbs {
                        kind,
                        count: count.min(255) as u8,
                    },
                );
            }
            for _ in 0..count {
                let random = [(); 3].map(|_| rt.rng.range(0., 1.));
                rt.orbs
                    .push(player::enemy_prizes::Orb::spawn(kind, at, random));
            }
            event(
                log,
                serde_json::json!({"event":"prize_appear_num","tick":tick,"actor":actor.id,
                    "kind":kind,"count":count,"at":at}),
            );
        }
    }
    // `PRIZE_TR`'s prizes: made at a place, or all sent into an object.
    if let super::enemy_battle::Brain::Script(a) = &mut battle.brain {
        for (model, count, at) in std::mem::take(&mut a.pool_prizes) {
            super::struggle_orbs::pool_spawn(struggle_orbs, model, count, at, &mut || {
                rt.rng.range(0., 1.)
            });
            event(
                log,
                serde_json::json!({"event":"pool_prizes","tick":tick,"actor":actor.id,
                    "model":format!("{model:?}"),"count":count,"at":at}),
            );
        }
        // `PRIZE_MU`'s, only while the room holds one (FUN_140414220 tests
        // DAT_142aea388).
        for (value, at) in std::mem::take(&mut a.mulan_prizes) {
            let n = if super::struggle_orbs::mulan_prize() {
                super::struggle_orbs::mulan_spawn(struggle_orbs, value, at, &mut || {
                    rt.rng.range(0., 1.)
                })
            } else {
                0
            };
            event(
                log,
                serde_json::json!({"event":"mulan_prizes","tick":tick,"actor":actor.id,
                    "value":value,"count":n,"at":at}),
            );
        }
        let own = a.position();
        for to in std::mem::take(&mut a.tr_take_all) {
            use super::struggle_orbs::Taker;
            let (taker, at) = match to {
                Some(p) => (Taker::Place(p), p),
                None => (Taker::Actor(actor.id), own),
            };
            let sound_at = &mut *cx.sound_at;
            let n = super::struggle_orbs::tron_take_all(struggle_orbs, taker, at, sound_at);
            event(
                log,
                serde_json::json!({"event":"tron_prizes_take_all","tick":tick,"actor":actor.id,
                    "count":n}),
            );
        }
    }
    let defeated = battle.contacts.defeat_reward(battle.brain.hp());
    if defeated
        && !matches!(battle.brain, super::enemy_battle::Brain::Script(_))
        && let Some(prize) = battle.assets.prize
    {
        scatter.push((prize, battle.brain.position()));
    }
    // FUN_1403dc170 / FUN_1403aba40: the party's prize rates.
    let rates = party_room::prize_rates(&player.abilities, party);
    for (prize, at) in scatter {
        if shared {
            note_reward(tick, actor.id, at, What::Prize(prize));
        }
        let from = over_floor(world, at);
        // FUN_1403dc170 ends with the Coliseum prize's scoring and prizes.
        if *colosseum_prize
            && let Some((points, small, big)) =
                super::boss::colosseum_kill(&prize.counts, rates.jackpot)
        {
            event(
                log,
                serde_json::json!({"event":"colosseum_points","tick":tick,"actor":actor.id,
                    "points":points,"small":small,"big":big}),
            );
            super::struggle_orbs::colosseum_spawn(struggle_orbs, small, big, from, &mut || {
                rt.rng.range(0., 1.)
            });
        }
        // FUN_140414700: and with Phil's training prize up, its prizes.
        if super::struggle_orbs::hercules_prize() {
            let n = super::struggle_orbs::hercules_spawn(
                struggle_orbs,
                &prize.counts,
                from,
                &mut || rt.rng.range(0., 1.),
            );
            event(
                log,
                serde_json::json!({"event":"hercules_prizes","tick":tick,"actor":actor.id,
                    "count":n}),
            );
        }
        drop_prize(rt, items, log, (tick, actor.id), &prize, from, &rates);
    }
    // FUN_140419b40 / FUN_140419ec0: a dead object's presents fall where it
    // stands (FUN_1403f8310, Halloween Town); not the leader's, so no
    // signal.
    if defeated && let super::enemy_battle::Brain::Script(a) = &mut battle.brain {
        let n = a.take_presents();
        if n > 0 {
            let at = a.position();
            let floor = world
                .floor(at[0], at[2], at[1] + 30.)
                .unwrap_or(at[1].max(0.));
            super::prize_room::drop_presents(rt, n, [at[0], floor.max(at[1]) + 20., at[2]]);
            event(
                log,
                serde_json::json!({"event":"presents_fall","tick":tick,"actor":actor.id,"count":n}),
            );
        }
    }
    if defeated {
        // FUN_14017ca70 at the actor's TARGET point (FUN_1403b58c0), else its
        // body's centre.
        let at = battle
            .pose
            .targets
            .first()
            .or(battle.pose.body.first())
            .map_or(Vec3::from_array(battle.brain.position()), |s| s.centre);
        let (exp, character) = (battle.assets.exp, battle.assets.character);
        if shared {
            let what = What::Defeat { exp, character };
            note_reward(tick, actor.id, at.to_array(), what);
        }
        give_kill(
            (rt, vitals, drive, defeated_keys, log),
            &player.abilities,
            (tick, actor.id),
            (exp, character, at),
        );
    }
}

/// Where a prize scattered at `at` starts: over the floor under it.
fn over_floor(world: &super::room_area::RoomWorld, at: [f32; 3]) -> [f32; 3] {
    let floor = world
        .floor(at[0], at[2], at[1] + 30.)
        .unwrap_or(at[1].max(0.));
    [at[0], floor.max(at[1]) + 20., at[2]]
}

/// A prize row's prizes and item boxes fall at `from` (FUN_1403dc170), left by
/// `actor`.
fn drop_prize(
    rt: &mut super::room_enemy::EnemyRuntime,
    items: &Option<super::item_room::ItemRt>,
    log: &mut Option<std::fs::File>,
    (tick, actor): (u64, u64),
    prize: &battle_tables::Prize,
    from: [f32; 3],
    rates: &player::enemy_prizes::PartyRates,
) {
    for (kind, count) in player::enemy_prizes::drops(&prize.counts, rates.jackpot, rates.converter)
    {
        for _ in 0..count {
            let random = [
                rt.rng.range(0., 1.),
                rt.rng.range(0., 1.),
                rt.rng.range(0., 1.),
            ];
            rt.orbs
                .push(player::enemy_prizes::Orb::spawn(kind, from, random));
        }
    }
    for (item, chance) in prize.items {
        if item != 0 && rt.rng.range(0., 100.) < (chance as f32 * rates.lucky) {
            event(
                log,
                serde_json::json!({"event":"gallery_item_drop","tick":tick,"actor":actor,"item":item}),
            );
            // FUN_1403f8170: the item's treasure box at the kill, as
            // `prize_room::kill` drops it; `prize_room::tick` lands
            // it and gives it to Sora when he comes near.
            if let Some(style) = items
                .as_ref()
                .and_then(|i| i.src.box_styles.get(&item))
                .and_then(|&s| player::enemy_prizes::box_style(s))
            {
                let id = rt.next_drop;
                rt.next_drop += 1;
                let r = [(); 4].map(|_| rt.rng.range(0., 1.));
                rt.drops.push(player::enemy_prizes::ItemDrop::spawn(
                    id, item, style, from, r,
                ));
            }
        }
    }
}

/// What a defeat gives this game's Sora: its EXP (its number shown at `at`),
/// Drive EXP and record.
fn give_kill(
    (rt, vitals, drive, defeated_keys, log): (
        &mut super::room_enemy::EnemyRuntime,
        &mut super::fighter::Vitals,
        &mut Option<super::drive_room::DriveRt>,
        &mut Vec<u16>,
        &mut Option<std::fs::File>,
    ),
    abilities: &abilities::Abilities,
    (tick, actor): (u64, u64),
    (exp, character, at): ((u16, u16), u16, Vec3),
) {
    defeated_keys.push(character);
    let low = vitals.hp * 2 <= vitals.target.max_hp;
    let exp = player::enemy_prizes::kill_exp(
        exp.0,
        exp.1,
        rt.difficulty == combat::Difficulty::Critical,
        low.then_some(abilities.experience_boost as u32),
    );
    // FUN_1403ed110: No Experience (bit 116) takes the kill's EXP.
    if !abilities.has(abilities::bit::NO_EXPERIENCE) {
        // [Rewrite debug] The debug menu's EXP rate (100 % by default).
        let exp = player::debug_config::scale_u32(exp, &player::debug_config::EXP_RATE);
        let to_next = super::prize_room::grant_exp(rt, vitals, exp, log, tick);
        if exp > 0 && to_next > 0 {
            rt.exp_popups.push((at, exp, to_next));
        }
    }
    if let Some(d) = drive.as_mut()
        && d.active
    {
        d.pending_exp += player::forms::kill_exp(d.form, character);
    }
    event(
        log,
        serde_json::json!({"event":"gallery_defeat","tick":tick,"actor":actor,"exp":exp,"character":character}),
    );
}

/// [Rewrite design] A party guest's own share of what one of the host's
/// enemies left (`shared_rewards`), by his own abilities, as if it had fallen
/// in his room.
pub fn take_reward(game: &mut Game, r: &super::shared_rewards::Reward) {
    use super::shared_rewards::What;
    let tick = game.tick;
    let Game {
        sora: Fighter { player, vitals, .. },
        hit_state: super::room_state::HitState { defeated_keys, .. },
        enemy,
        drive,
        party,
        items,
        world,
        log,
        ..
    } = game;
    let Some(rt) = enemy.as_mut() else { return };
    let who = (tick, u64::from(r.actor));
    match &r.what {
        What::Orbs { kind, count } => {
            for _ in 0..*count {
                let random = [(); 3].map(|_| rt.rng.range(0., 1.));
                rt.orbs
                    .push(player::enemy_prizes::Orb::spawn(*kind, r.at, random));
            }
        }
        What::Prize(prize) => {
            let rates = party_room::prize_rates(&player.abilities, party);
            let from = over_floor(world, r.at);
            drop_prize(rt, items, log, who, prize, from, &rates);
        }
        What::Defeat { exp, character } => give_kill(
            (rt, vitals, drive, defeated_keys, log),
            &player.abilities,
            who,
            (*exp, *character, Vec3::from_array(r.at)),
        ),
    }
}

/// The first of a target's `shapes` that one of volume `v`'s own reaches this
/// tick, swept from `previous`, and where.
fn volume_meets<'s>(
    v: &Volume,
    (centre, radius, height): (Vec3, f32, f32),
    previous: Option<Vec3>,
    shapes: impl Iterator<Item = &'s WorldShape> + Clone,
) -> Option<(&'s WorldShape, Vec3)> {
    let (at, from) = (centre.to_array(), previous.map(|p| p.to_array()));
    let swept = if v.magic.is_some() || v.swept {
        combat::swept_volume(at, from, radius, height)
    } else {
        combat::swept(at, from, radius)
    };
    swept.into_iter().find_map(|c| {
        let c = Vec3::from_array(c);
        let shape = shapes
            .clone()
            .find(|s| overlap(c, radius, height, radius == height, s))?;
        Some((shape, c))
    })
}

/// The actor's record ticks, and the first of the volumes (Sora's, the
/// party's, spells) that reaches its body this tick. Gives where the actor
/// stands and that contact.
fn outgoing_contact(
    cx: &mut Hits<'_>,
    actor: u64,
    battle: &mut super::enemy_battle::BattleActor,
) -> (Vec3, Option<(Volume, WorldShape, Vec3, Vec3)>) {
    let rt = &mut *cx.rt;
    let volumes = cx.volumes;
    let at = Vec3::from_array(battle.brain.position());
    let mut outgoing = None;
    for v in volumes {
        let (aid, _) = rt.instance_ids[&v.key];
        for (sphere, (centre, radius, height, prior)) in v.centres.iter().enumerate() {
            let previous = if v.magic.is_some() || v.swept {
                *prior
            } else {
                battle
                    .contacts
                    .outgoing_previous
                    .insert((v.key, sphere), *centre)
            };
            if v.guard
                || v.from_actor == Some(actor)
                || v.only_actor.is_some_and(|only| only != actor)
                || !reaches_team(v, &rt.steps[&(v.atkp, v.sub)][0], battle.brain.team())
                || !battle.brain.strikable()
                || battle.brain.record_mut().has(aid)
                || outgoing.is_some()
            {
                continue;
            }
            // Only shapes whose group is on (FUN_1403ba550) are hit.
            let groups = battle.assets.default_groups;
            let brain = &battle.brain;
            let on = battle
                .pose
                .body
                .iter()
                .filter(|s| brain.group_on(s.group, groups));
            if let Some((shape, c)) = volume_meets(v, (*centre, *radius, *height), previous, on) {
                outgoing = Some((v.clone(), shape.clone(), c, *centre));
            }
        }
    }
    let live_keys: Vec<_> = volumes.iter().map(|v| v.key).collect();
    battle
        .contacts
        .outgoing_previous
        .retain(|(key, _), _| live_keys.contains(key));
    (at, outgoing)
}

/// A counted hit on the actor's brain. Gives the damage dealt.
///
/// The engine has one object list: while the struck fighter's OBJ_DAMAGE
/// runs, the other fighters' objects stand in its list as in its tick
/// (B_EX400's Merge looks its twin up by unit argument,
/// `obj_search_by_unit_arg`, from OBJ_DAMAGE).
fn strike_brain(
    battle: &mut super::enemy_battle::BattleActor,
    [before, after]: [&mut [GalleryActor]; 2],
    (direction, high): (Vec3, bool),
    (attack, stats): (&combat::AttackParams, &combat::AttackerStats),
    difficulty: combat::Difficulty,
    record: super::enemy_battle::HitRecordInfo,
) -> Option<i32> {
    if let super::enemy_battle::Brain::Script(me) = &mut battle.brain {
        for other in before.iter_mut().chain(after.iter_mut()) {
            if let Some(other) = super::enemy_battle::fighter_brain(other) {
                other.lend_objects(me);
            }
        }
    }
    let damage = battle.brain.hit(
        direction.to_array(),
        high,
        attack,
        stats,
        difficulty,
        record,
    );
    if let super::enemy_battle::Brain::Script(me) = &mut battle.brain {
        for other in before.iter_mut().chain(after.iter_mut()) {
            if let Some(other) = super::enemy_battle::fighter_brain(other) {
                other.take_back_objects(me);
            }
        }
    }
    damage
}

/// The held pool's damage event of a hit that dealt damage: the struck
/// shape's pool and its HP after the hit.
fn note_pool(battle: &mut super::enemy_battle::BattleActor, parts: u8) {
    let after = match parts {
        0 => Some(battle.brain.hp()),
        pool => battle.brain.pool(usize::from(pool)).map(|p| p.0),
    };
    if let Some(after) = after {
        battle.hp_events.push((parts, after));
    }
}

/// FUN_1403d2fe0 -> FUN_140410100: a struck Struggle opponent's orbs.
fn opponent_orbs(cx: &mut Hits<'_>, actor: u64, at: [f32; 3], reaction: u8) {
    if !*cx.struggle_prize {
        return;
    }
    let n = super::struggle_orbs::hit(cx.struggle_orbs, 1, reaction, at, &mut || {
        cx.rt.rng.range(0., 1.)
    });
    if n > 0 {
        event(
            cx.log,
            serde_json::json!({"event":"struggle_orbs_out","tick":cx.tick,"side":1,
                "actor":actor,"orbs":n}),
        );
    }
}

/// Sora's own hit that landed on an enemy (`struck`: its id and its class
/// flags, `middle` where it stands) feeds his combo, HP, Drive and Valor EXP.
fn sora_connects(
    cx: &mut Hits<'_>,
    atkp: u16,
    row: &battle_tables::Attack,
    (struck, class): (u64, u32),
    middle: [f32; 3],
) {
    let player = &mut *cx.player;
    let vitals = &mut *cx.vitals;
    player.connected = true;
    // A created hit's hit stop and On hit, at the enemy's middle
    // (`move_runner`). [rewrite design]
    cx.move_runner
        .landed(atkp, [middle[0], middle[1] + 60., middle[2]]);
    // The enemy last hit, for created moves' Last hit windows and parts
    // (`move_runner`). [rewrite design]
    cx.move_runner.struck(struck, cx.tick);
    // FUN_1403d1730: ATKP +0x2f comes back as HP (vt+0xe8, FUN_1403a75f0 ->
    // FUN_1403d5e50).
    vitals.hp = (vitals.hp + i32::from(row.hp_drain)).min(vitals.target.max_hp);
    // FUN_1403a8800: DriveDrain counts only on an ENEMY (+0x6c8 bit 4);
    // ×0.75 (or the form's ×0.2) on a ZAKO (bit 11), in full on a boss.
    if class & enemy::sysobj::class_flag::ENEMY != 0 {
        player.drive.hit(
            row.drive_drain,
            class & enemy::sysobj::class_flag::ZAKO != 0,
            player.mp_charging,
            player.abilities.drive_boost,
        );
    }
    if let Some(d) = cx.drive.as_mut()
        && d.active
        && d.form == player::forms::VALOR
    {
        d.pending_exp += 1;
    }
}

/// The volume that reached the actor first lands: its counted hit, damage,
/// reaction, sounds, effects, the Struggle orbs and the move's own hit.
#[allow(clippy::too_many_arguments)]
fn actor_takes_hit(
    cx: &mut Hits<'_>,
    actor: &mut ActorRef<'_>,
    battle: &mut super::enemy_battle::BattleActor,
    others: [&mut [GalleryActor]; 2],
    at: Vec3,
    outgoing: Option<(Volume, WorldShape, Vec3, Vec3)>,
) {
    let tick = cx.tick;
    if let Some((v, target, centre, volume_centre)) = outgoing {
        // The volume hit an actor: it no longer tests the map (wall_hit.rs).
        cx.wall.struck(v.key);
        // A window Sora owns on another actor: that actor's OBJ_ATTACK runs
        // whether or not this one could be damaged (FUN_1403d1730 -> vt+0xe0).
        if let Some(from) = v.from_actor {
            let slot = (v.key & SCRIPT_ATTACK_KEY != 0).then_some((v.key & 0xffff) as usize);
            cx.carried_hits.push((from, v.atkp, slot, actor.id));
        }
        let rows = cx.rt.steps[&(v.atkp, v.sub)].clone();
        let (aid, group) = cx.rt.instance_ids[&v.key];
        let (counted, row) =
            battle
                .brain
                .record_mut()
                .hit(aid, group, matches!(rows[0].kind, 5 | 6), |count| {
                    let index = battle_tables::step_index(&rows, count);
                    (index, rows[index].interval)
                });
        let attack = params_of(&rows[row]);
        let heading = Vec3::new(battle.brain.yaw().sin(), 0., battle.brain.yaw().cos());
        let direction = Vec3::from_array(combat::strike_direction(
            volume_strike(&v, volume_centre, rows[row].team, cx.sora_at),
            rows[row].reaction,
            at.to_array(),
            heading.to_array(),
        ));
        // FUN_1403d1730 reads the victim before the hit lands: its
        // "cannot be damaged" test and the record pick the spark's
        // context; FUN_1403ce740 its resists.
        let gate = battle.brain.hit_gate();
        let context = gate.context(counted);
        let zero = gate.zero(rows[row].element);
        let damage = if counted {
            strike_brain(
                battle,
                others,
                (direction, target.high),
                (&attack, v.stats.as_ref().unwrap_or(&cx.vitals.attacker)),
                cx.rt.difficulty,
                super::enemy_battle::HitRecordInfo {
                    param_id: v.atkp,
                    revenge: rows[row].revenge,
                    tr_reaction: rows[row].tr_reaction,
                    pool: target.parts,
                    // Sora's own volumes (blade, body, spells) are the
                    // leader's; a member's are a party member's.
                    by_leader: v.member.is_none(),
                    by_party: v.member.is_some(),
                },
            )
        } else {
            None
        };
        // [Rewrite] The code mods' HIT event (host API 1.3).
        if counted {
            use code_mods::frame::event::who;
            crate::mods::code::note_hit(crate::mods::code::HitNote {
                damage: damage.unwrap_or(0),
                target: actor.id as u32 as i32,
                attacker: match v.member {
                    Some(i) => who::PARTY - i as i32,
                    None if v.key & super::mod_hooks::MOD_ATTACK_KEY != 0 => who::MOD,
                    None => who::SORA,
                },
                at: centre.to_array(),
                guarded: false,
            });
        }
        if !gate.ignores {
            // [Rewrite design] The other players' games show it on the
            // enemy as they draw it (`shared_enemies`).
            let place = HitPlace {
                centre,
                target_centre: target.centre,
                radius: target.radius,
                height: target.height,
                direction,
            };
            super::shared_enemies::note_struck(
                tick,
                super::shared_enemies::Struck {
                    serial: 0,
                    by: None,
                    blow: 0,
                    id: actor.id as u32,
                    contact: (place.contact() - actor.position).to_array(),
                    direction: direction.to_array(),
                    effect: rows[row].hit_effect,
                    random: rows[row].hit_effect_random,
                    container: container_number(container_of(&v, &rows[row])),
                    context: context as u8,
                    zero,
                    hit_sound: rows[row].hit_sound,
                    reaction: rows[row].reaction,
                    damage_effect: if gate.no_damage_effect {
                        0
                    } else {
                        rows[row].damage_effect
                    },
                    object: battle.assets.object_id,
                    damage: damage.unwrap_or(-1),
                    age: 0,
                },
            );
            hit_feedback(
                &v,
                &rows[row],
                place,
                HitFlags {
                    context,
                    zero,
                    damage_effect: !gate.no_damage_effect,
                },
                (battle.assets.object_id, actor.id),
                (aid, tick),
                cx.magic,
                (cx.sound_at, actor.position.to_array(), cx.weapons.of(&v)),
                cx.effect_queue,
                cx.fx_calls,
            );
        }
        if damage.is_some() {
            opponent_orbs(cx, actor.id, battle.brain.position(), attack.reaction);
        }
        if let Some(damage) = damage {
            note_pool(battle, target.parts);
            // A member's volume that landed (Goofy's Bash keeps his shield
            // on the enemy through its hit callback).
            if let Some(member) = v.member {
                cx.party_struck.push((member, v.key));
            } else if v.key & party_room::SCENE_VOLUME == party_room::SCENE_VOLUME {
                cx.party_struck.push((party_room::SCENE_MEMBER, v.key));
            }
            if damage > 0 {
                *cx.enemy_outgoing_hits += 1;
            }
            if v.member.is_none() {
                sora_connects(
                    cx,
                    v.atkp,
                    &rows[row],
                    (actor.id, battle.brain.class_flags()),
                    battle.brain.position(),
                );
            }
            if let Some(key) = v.magic
                && let Some(m) = cx.magic.as_mut()
            {
                m.feedback.hit.push(key);
                // The struck object for the hit callback (gallery key).
                m.struck.push((key, actor.id + 1));
                if combat::reaction_class(attack.reaction) == 5 {
                    let radius = cx
                        .rt
                        .rng
                        .range(rows[row].knockback[0] as f32, rows[row].knockback[1] as f32);
                    if let Some(volume) = m.volumes.iter().find(|volume| volume.key == key)
                        && !battle.brain.capture(
                            key,
                            volume.centre,
                            (radius, rows[row].spin as f32),
                            battle.assets.centres[0].to_array(),
                        )
                    {
                        let error = "this source brain's magic capture is unqualified".to_string();
                        battle.error = Some(error.clone());
                        *actor.error = Some(error);
                    }
                }
            }
            if counted {
                overlay::note_damage(target.centre, damage, false);
            }
            event(
                cx.log,
                serde_json::json!({"event":"gallery_hit","tick":tick,"actor":actor.id,"member":v.member,"atkp":v.atkp,"sub":v.sub,"damage":damage,"hp":battle.brain.hp(),"step":row,"parts":target.parts}),
            );
        }
    }
}

/// [Rewrite design] A blow another player's own game landed on this enemy
/// (`shared_fight`; his record of it counted the hit): it takes it with his
/// numbers, and it is seen and heard here as this Sora's own are. False when
/// it did not, and his game is told no more of it.
fn actor_takes_blow(
    cx: &mut Hits<'_>,
    actor: &mut ActorRef<'_>,
    battle: &mut super::enemy_battle::BattleActor,
    others: [&mut [GalleryActor]; 2],
    slot: u8,
    blow: &super::shared_fight::Blow,
) -> bool {
    if !battle.brain.strikable()
        || cx.rt.mod_untouchable.contains(&actor.id)
        || !ensure_attack_rows(cx.rt, blow.atkp, blow.sub)
    {
        return false;
    }
    let Some(row) = cx.rt.steps[&(blow.atkp, blow.sub)]
        .get(usize::from(blow.row))
        .copied()
    else {
        return false;
    };
    let gate = battle.brain.hit_gate();
    let direction = Vec3::from_array(blow.direction);
    let contact = actor.position + Vec3::from_array(blow.contact);
    let damage = strike_brain(
        battle,
        others,
        (direction, blow.high),
        (&params_of(&row), &blow.attacker),
        cx.rt.difficulty,
        super::enemy_battle::HitRecordInfo {
            param_id: blow.atkp,
            revenge: row.revenge,
            tr_reaction: row.tr_reaction,
            pool: blow.parts,
            // His own Sora leads there, as in a game of one.
            by_leader: !blow.member,
            by_party: blow.member,
        },
    );
    crate::mods::code::note_hit(crate::mods::code::HitNote {
        damage: damage.unwrap_or(0),
        target: actor.id as u32 as i32,
        attacker: code_mods::frame::event::who::FRIEND,
        at: contact.to_array(),
        guarded: false,
    });
    if !gate.ignores {
        let struck = super::shared_enemies::Struck {
            serial: 0,
            by: Some(slot),
            blow: blow.serial,
            id: actor.id as u32,
            contact: blow.contact,
            direction: blow.direction,
            effect: row.hit_effect,
            random: row.hit_effect_random,
            container: blow.container,
            context: gate.context(true) as u8,
            zero: gate.zero(row.element),
            hit_sound: row.hit_sound,
            reaction: row.reaction,
            damage_effect: if gate.no_damage_effect {
                0
            } else {
                row.damage_effect
            },
            object: battle.assets.object_id,
            damage: damage.unwrap_or(-1),
            age: 0,
        };
        super::shared_enemies::strike_shown(
            &struck,
            (actor.id, actor.position),
            cx.sound_at,
            cx.effect_queue,
        );
        super::shared_enemies::note_struck(cx.tick, struck);
    }
    let Some(damage) = damage else {
        return !gate.ignores;
    };
    opponent_orbs(cx, actor.id, battle.brain.position(), row.reaction);
    note_pool(battle, blow.parts);
    if let Some((key, centre)) = blow.hold {
        let radius = cx
            .rt
            .rng
            .range(row.knockback[0] as f32, row.knockback[1] as f32);
        if !battle.brain.capture(
            super::shared_fight::hold_key(slot, key),
            centre,
            (radius, row.spin as f32),
            battle.assets.centres[0].to_array(),
        ) {
            let error = "this source brain's magic capture is unqualified".to_string();
            battle.error = Some(error.clone());
            *actor.error = Some(error);
        }
    }
    overlay::note_damage(contact, damage, false);
    event(
        cx.log,
        serde_json::json!({"event":"gallery_friend_hit","tick":cx.tick,"actor":actor.id,"slot":slot,"serial":blow.serial,"atkp":blow.atkp,"sub":blow.sub,"damage":damage,"hp":battle.brain.hp(),"step":blow.row,"parts":blow.parts}),
    );
    !gate.ignores
}

/// [Rewrite design] One on an object this enemy's script made, as his own
/// game drew it (`drawn_made_take_hits`): `script_objects_take_hits`' part
/// once the record has counted the hit. (The enemy may be hidden while they
/// fly.)
fn made_takes_blow(
    cx: &mut Hits<'_>,
    actor: &ActorRef<'_>,
    battle: &mut super::enemy_battle::BattleActor,
    made: u32,
    slot: u8,
    blow: &super::shared_fight::Blow,
) {
    if cx.rt.mod_untouchable.contains(&actor.id) || !ensure_attack_rows(cx.rt, blow.atkp, blow.sub)
    {
        return;
    }
    let rows = &cx.rt.steps[&(blow.atkp, blow.sub)];
    let Some(row) = rows.get(usize::from(blow.row)).copied() else {
        return;
    };
    let super::enemy_battle::Brain::Script(brain) = &mut battle.brain else {
        return;
    };
    // (It may have ended while the blow was on its way.)
    if !brain.made_targets().iter().any(|t| t.id == made) {
        return;
    }
    let gate = brain
        .made_hit_gate(made)
        .unwrap_or(super::enemy_battle::HitGate::OPEN);
    brain.hit_made(
        made,
        &enemy::damage::Hit {
            direction: blow.direction,
            high: false,
            attack: &params_of(&row),
            attacker: &blow.attacker,
            difficulty: cx.rt.difficulty,
            param_id: u32::from(blow.atkp),
            revenge: row.revenge,
            tr_reaction: row.tr_reaction,
            pool: 0,
            by_leader: !blow.member,
            by_party: blow.member,
        },
    );
    if !gate.ignores {
        let struck = made_struck(
            &row,
            &gate,
            true,
            (blow.contact, blow.direction),
            blow.container,
        );
        let struck = super::shared_enemies::Struck {
            by: Some(slot),
            id: actor.id as u32,
            ..struck
        };
        super::shared_enemies::strike_shown(
            &struck,
            (actor.id, actor.position),
            cx.sound_at,
            cx.effect_queue,
        );
        super::shared_enemies::note_struck(cx.tick, struck);
    }
    event(
        cx.log,
        serde_json::json!({"event":"made_object_hit","tick":cx.tick,"actor":actor.id,"object":made,
            "atkp":blow.atkp,"slot":slot,"serial":blow.serial}),
    );
}

/// How a hit on an object a script made is seen and heard in the other
/// players' games: as `hit_feedback` has it here, by its own entry being
/// untracked with no damage effect.
fn made_struck(
    row: &battle_tables::Attack,
    gate: &super::enemy_battle::HitGate,
    counted: bool,
    (contact, direction): ([f32; 3], [f32; 3]),
    container: u8,
) -> super::shared_enemies::Struck {
    super::shared_enemies::Struck {
        serial: 0,
        by: None,
        blow: 0,
        id: 0,
        contact,
        direction,
        effect: row.hit_effect,
        random: row.hit_effect_random,
        container,
        context: gate.context(counted) as u8,
        zero: gate.zero(row.element),
        hit_sound: row.hit_sound,
        reaction: row.reaction,
        damage_effect: 0,
        object: UNTRACKED_OBJECT,
        damage: -1,
        age: 0,
    }
}

/// A container by its number between the games (`Struck::container`).
fn container_number(c: HitContainer) -> u8 {
    match c {
        HitContainer::Second => 1,
        HitContainer::Own => 2,
        _ => 0,
    }
}

/// Ticks after which what an attack did is no more for its owner to act on.
const REPORT_LATE: u8 = 30;

/// [Rewrite design] What another player's own game made of one of this
/// actor's attacks on him (`shared_fight`), `from` where he (`seat`) is shown
/// here: its spark and sound on him, and the actor hears of it as it does of
/// one on this Sora.
fn actor_hears(
    cx: &mut Hits<'_>,
    actor: &mut ActorRef<'_>,
    battle: &mut super::enemy_battle::BattleActor,
    (seat, from): (u8, Vec3),
    report: &super::shared_fight::Report,
) {
    use super::shared_fight::Met;
    let table = battle.assets.attack_table();
    let Ok(rows) = table.steps(report.atkp, report.sub) else {
        return;
    };
    let script_slot = super::shared_fight::slot_of(report);
    // (Of one it hears of long after, as after a drop of the network, its
    // script's attack still landed, but there is nothing to follow up.)
    if report.age > REPORT_LATE {
        match (report.met, script_slot) {
            (Met::Reached { direct: false, .. }, Some(slot)) => {
                battle.brain.mark_script_attack(slot);
            }
            (Met::Turned { guard, .. }, Some(slot)) => {
                let passes = rows[0].refact_self == 2;
                battle
                    .brain
                    .mark_script_attack_reflected(slot, guard.0, passes);
            }
            _ => {}
        }
        return;
    }
    let contact = from + Vec3::from_array(report.at);
    match report.met {
        Met::Reached {
            counted,
            direct,
            row,
            body,
            radius,
            direction,
        } => {
            let Some(row) = rows.get(usize::from(row)) else {
                return;
            };
            sora_hit_feedback(
                Spark::of(row),
                battle.assets.object_id,
                (contact, from + Vec3::from_array(body), radius),
                Vec3::new(direction[0], 0., direction[1]),
                (if counted { 1 } else { 4 }, [100; 7]),
                (cx.sound_at, from.to_array()),
                cx.effect_queue,
            );
            // (A script attack whose object is gone has no owner to tell.)
            if !direct && report.slot.is_some() == script_slot.is_some() {
                if let Some(slot) = script_slot {
                    battle.brain.mark_script_attack(slot);
                }
                // (Its script's Sora is the one it is after: a grab must not
                // take him for the one it struck.)
                if actor.after.is_some_and(|a| a.0 == seat) {
                    battle.reached = Some(cx.tick);
                    battle.brain.attack_reached_player(script_slot, report.atkp);
                }
            }
        }
        Met::Turned { guard, element } => {
            if let Some(slot) = script_slot {
                let passes = rows[0].refact_self == 2;
                battle
                    .brain
                    .mark_script_attack_reflected(slot, guard.0, passes);
            }
            if ensure_attack_rows(cx.rt, guard.0, guard.1) {
                let guard = &cx.rt.steps[&guard][0];
                cx.effect_queue.push(EffectRequest::ClashSpark {
                    object: battle.assets.object_id,
                    effect: rows[0].hit_effect,
                    own: rows[0].refact_self == 2,
                    guard: Some((guard.hit_effect, guard.refact_self == 2)),
                    member: None,
                    element: u16::from(element),
                    at: contact,
                });
            }
            // (FUN_1403d2140: an attack a script made tells its own callback
            // only, never its owner.)
            if report.slot.is_none() {
                turned_back(battle, actor.error, &rows[0], guard.0);
            }
        }
    }
    event(
        cx.log,
        serde_json::json!({"event":"gallery_other_hit","tick":cx.tick,"actor":actor.id,
            "serial":report.serial,"atkp":report.atkp,"met":format!("{:?}", report.met)}),
    );
}

/// [Rewrite design] A party guest's drawn copy of one of the host's enemies
/// (`shared_enemies`, standing at `at`, facing `yaw`) under this tick's
/// volumes, as an actor that fights here is under them (`outgoing_contact`,
/// `actor_takes_hit`): what lands is seen, heard and felt here at once, and
/// goes to the host's game for the enemy to take (`shared_fight::Blow`).
fn drawn_takes_hit(
    cx: &mut Hits<'_>,
    (id, at, yaw): (u64, Vec3, f32),
    fight: &mut super::shared_fight::DrawnFight,
) {
    let volumes = cx.volumes;
    let mut met = None;
    for v in volumes {
        let (aid, _) = cx.rt.instance_ids[&v.key];
        for (sphere, &(centre, radius, height, prior)) in v.centres.iter().enumerate() {
            let previous = if v.magic.is_some() || v.swept {
                prior
            } else {
                fight.previous.insert((v.key, sphere), centre)
            };
            if v.guard
                || v.only_actor.is_some()
                || v.teams.is_some()
                || (fight.ally && !heals(&cx.rt.steps[&(v.atkp, v.sub)][0]))
                || !fight.targetable
                || met.is_some()
                || fight.record.has(aid)
            {
                continue;
            }
            met = volume_meets(v, (centre, radius, height), previous, fight.shapes.iter())
                .map(|(shape, c)| (v, shape.clone(), c, centre));
        }
    }
    fight
        .previous
        .retain(|(key, _), _| volumes.iter().any(|v| v.key == *key));
    let Some((v, target, centre, volume_centre)) = met else {
        return;
    };
    cx.wall.struck(v.key);
    let rows = cx.rt.steps[&(v.atkp, v.sub)].clone();
    let (aid, group) = cx.rt.instance_ids[&v.key];
    let (counted, row) = fight
        .record
        .hit(aid, group, matches!(rows[0].kind, 5 | 6), |count| {
            let index = battle_tables::step_index(&rows, count);
            (index, rows[index].interval)
        });
    let direction = Vec3::from_array(combat::strike_direction(
        volume_strike(v, volume_centre, rows[row].team, cx.sora_at),
        rows[row].reaction,
        at.to_array(),
        [yaw.sin(), 0., yaw.cos()],
    ));
    let place = HitPlace {
        centre,
        target_centre: target.centre,
        radius: target.radius,
        height: target.height,
        direction,
    };
    let contact = place.contact();
    let gate = fight.gate;
    if !gate.ignores {
        hit_feedback(
            v,
            &rows[row],
            place,
            HitFlags {
                context: gate.context(counted),
                zero: gate.zero(rows[row].element),
                damage_effect: !gate.no_damage_effect,
            },
            (fight.object, id),
            (aid, cx.tick),
            cx.magic,
            (cx.sound_at, at.to_array(), cx.weapons.of(v)),
            cx.effect_queue,
            cx.fx_calls,
        );
    }
    if !counted {
        return;
    }
    let holds = combat::reaction_class(rows[row].reaction) == 5;
    let blow = super::shared_fight::note_blow(
        cx.tick,
        super::shared_fight::Blow {
            serial: 0,
            actor: fight.host,
            atkp: v.atkp,
            sub: v.sub,
            row: row as u8,
            high: target.high,
            parts: target.parts,
            member: v.member.is_some(),
            container: container_number(container_of(v, &rows[row])),
            direction: direction.to_array(),
            contact: (contact - at).to_array(),
            attacker: v.stats.unwrap_or(cx.vitals.attacker),
            hold: v
                .magic
                .filter(|_| holds)
                .map(|key| (key as u32, volume_centre.to_array())),
            made: None,
        },
    );
    event(
        cx.log,
        serde_json::json!({"event":"drawn_hit","tick":cx.tick,"actor":id,"host_actor":fight.host,"member":v.member,"atkp":v.atkp,"sub":v.sub,"step":row,"parts":target.parts}),
    );
    // (As `Brain::hit` gives no damage then.)
    if gate.ignores || gate.invulnerable {
        return;
    }
    takes_at_once(
        cx,
        (id, at, yaw),
        fight,
        &super::shared_taking::Struck {
            attack: &params_of(&rows[row]),
            attacker: &v.stats.unwrap_or(cx.vitals.attacker),
            direction: direction.to_array(),
            high: target.high,
            pool: target.parts,
            member: v.member.is_some(),
        },
        (blow, contact),
    );
    if let Some(member) = v.member {
        cx.party_struck.push((member, v.key));
    } else if v.key & party_room::SCENE_VOLUME == party_room::SCENE_VOLUME {
        cx.party_struck.push((party_room::SCENE_MEMBER, v.key));
    }
    *cx.enemy_outgoing_hits += 1;
    if v.member.is_none() {
        sora_connects(cx, v.atkp, &rows[row], (id, fight.class), at.to_array());
    }
    if let Some(key) = v.magic
        && let Some(m) = cx.magic.as_mut()
    {
        m.feedback.hit.push(key);
        m.struck.push((key, id + 1));
    }
}

/// [Rewrite design] The objects a drawn enemy's script made in the host's game
/// under this tick's volumes, as `script_objects_take_hits` has those of this
/// game's own: what lands is seen and heard here at once, and goes to the
/// host's game for the object to take.
fn drawn_made_take_hits(
    cx: &mut Hits<'_>,
    (id, at): (u64, Vec3),
    fight: &mut super::shared_fight::DrawnFight,
) {
    let volumes = cx.volumes;
    let host = fight.host;
    for m in &mut fight.made {
        m.record.tick(1., false);
        let met = volumes
            .iter()
            .filter(|v| !v.guard && v.only_actor.is_none() && v.teams.is_none())
            .filter(|v| !m.record.has(cx.rt.instance_ids[&v.key].0))
            .find_map(|v| {
                v.centres.iter().find_map(|&(c, r, ..)| {
                    let near = |s: &&(Vec3, f32)| c.distance(s.0) <= r + s.1;
                    Some((v, c, *m.spheres.iter().find(near)?))
                })
            });
        let Some((v, volume_centre, (centre, radius))) = met else {
            continue;
        };
        let rows = cx.rt.steps[&(v.atkp, v.sub)].clone();
        let (aid, group) = cx.rt.instance_ids[&v.key];
        let (counted, row) = m
            .record
            .hit(aid, group, matches!(rows[0].kind, 5 | 6), |count| {
                let index = battle_tables::step_index(&rows, count);
                (index, rows[index].interval)
            });
        let direction = Vec3::from_array(combat::strike_direction(
            volume_strike(v, volume_centre, rows[row].team, cx.sora_at),
            rows[row].reaction,
            m.at.to_array(),
            [m.yaw.sin(), 0., m.yaw.cos()],
        ));
        let place = HitPlace {
            centre: volume_centre,
            target_centre: centre,
            radius,
            height: radius,
            direction,
        };
        let contact = place.contact();
        if !m.gate.ignores {
            hit_feedback(
                v,
                &rows[row],
                place,
                HitFlags {
                    context: m.gate.context(counted),
                    zero: m.gate.zero(rows[row].element),
                    damage_effect: false,
                },
                (UNTRACKED_OBJECT, 0),
                (aid, cx.tick),
                cx.magic,
                (cx.sound_at, centre.to_array(), cx.weapons.of(v)),
                cx.effect_queue,
                cx.fx_calls,
            );
        }
        if !counted {
            continue;
        }
        super::shared_fight::note_blow(
            cx.tick,
            super::shared_fight::Blow {
                serial: 0,
                actor: host,
                atkp: v.atkp,
                sub: v.sub,
                row: row as u8,
                high: false,
                parts: 0,
                member: v.member.is_some(),
                container: container_number(container_of(v, &rows[row])),
                direction: direction.to_array(),
                contact: (contact - at).to_array(),
                attacker: v.stats.unwrap_or(cx.vitals.attacker),
                hold: None,
                made: Some(m.id),
            },
        );
        event(
            cx.log,
            serde_json::json!({"event":"drawn_made_hit","tick":cx.tick,"actor":id,
                "host_actor":host,"object":m.id,"atkp":v.atkp}),
        );
    }
}

/// [Rewrite design] What `blow` does to a drawn enemy as far as this game can
/// tell (`shared_taking`): its number, HP and motion do not wait for the
/// host's word.
fn takes_at_once(
    cx: &mut Hits<'_>,
    (id, at, yaw): (u64, Vec3, f32),
    fight: &mut super::shared_fight::DrawnFight,
    k: &super::shared_taking::Struck,
    (blow, contact): (u32, Vec3),
) {
    let Some(taking) = fight.taking else {
        return;
    };
    let (difficulty, scale) = fight.scale;
    let hp = fight.hp_left();
    let damage = taking.damage(k, (hp, fight.hp.1), difficulty, scale);
    fight.unanswered.push(super::shared_fight::Unanswered {
        blow,
        tick: cx.tick,
        damage,
        pool: k.pool,
    });
    overlay::note_damage(contact, damage, false);
    crate::mods::code::note_hit(crate::mods::code::HitNote {
        damage,
        target: id as u32 as i32,
        attacker: code_mods::frame::event::who::SORA,
        at: contact.to_array(),
        guarded: false,
    });
    let motion = taking.motion(k, at.to_array(), yaw, cx.sora_at.to_array());
    let choice = motion.and_then(|m| {
        let row = |slot: usize| fight.motions.iter().position(|&s| s == Some(slot));
        m.slots.iter().find_map(|&s| row(s))
    });
    if let (Some(m), Some(choice)) = (motion, choice.and_then(|c| u16::try_from(c).ok())) {
        fight.flinch = Some(super::shared_fight::Flinch {
            blow,
            tick: cx.tick,
            choice,
            yaw: m.yaw,
            at: 0.,
            answered: None,
            joined: false,
        });
    }
    event(
        cx.log,
        serde_json::json!({"event":"drawn_takes","tick":cx.tick,"actor":id,"blow":blow,
            "damage":damage,"hp":fight.hp_left(),"motion":motion.map(|m| m.slots[0]),"choice":choice}),
    );
}

/// Objects the actor's script made with HIT spheres (Shadow Flare's
/// carriers, B_EX360) take the volumes too, their own records keeping one
/// hit per volume (FUN_1403cf830 tests every object's HIT shapes).
#[allow(clippy::too_many_arguments)]
fn script_objects_take_hits(
    cx: &mut Hits<'_>,
    actor: &mut ActorRef<'_>,
    battle: &mut super::enemy_battle::BattleActor,
) {
    let rt = &mut *cx.rt;
    let sora_at = cx.sora_at;
    let magic = &mut *cx.magic;
    let sound_at = &mut *cx.sound_at;
    let weapons = cx.weapons;
    let effect_queue = &mut *cx.effect_queue;
    let fx_calls = &mut *cx.fx_calls;
    let vitals = &mut *cx.vitals;
    let log = &mut *cx.log;
    let volumes = cx.volumes;
    let tick = cx.tick;
    // Objects the actor's script made with HIT spheres (Shadow Flare's
    // carriers, B_EX360) take the volumes too, their own records keeping
    // one hit per volume (FUN_1403cf830 tests every object's HIT shapes).
    if let super::enemy_battle::Brain::Script(brain) = &mut battle.brain {
        for t in brain.made_targets() {
            let found = volumes
                .iter()
                .filter(|v| !v.guard && v.from_actor != Some(actor.id) && v.only_actor.is_none())
                .find_map(|v| {
                    let &(aid, group) = rt.instance_ids.get(&v.key)?;
                    v.centres.iter().find_map(|(c, r, ..)| {
                        let &(s, sr) = t.spheres.iter().find(|(s, sr)| c.distance(*s) <= r + sr)?;
                        Some((v, aid, group, *c, (s, sr)))
                    })
                });
            let Some((v, aid, group, contact, sphere)) = found else {
                continue;
            };
            let Some(rows) = rt.steps.get(&(v.atkp, v.sub)) else {
                continue;
            };
            let Some(record) = brain.made_record_mut(t.id) else {
                continue;
            };
            if record.has(aid) {
                continue;
            }
            let (counted, row) = record.hit(aid, group, matches!(rows[0].kind, 5 | 6), |count| {
                let index = battle_tables::step_index(rows, count);
                (index, rows[index].interval)
            });
            // FUN_1403ce740 on the made object: its place and heading.
            let direction = Vec3::from_array(combat::strike_direction(
                volume_strike(v, contact, rows[row].team, sora_at),
                rows[row].reaction,
                t.position.to_array(),
                [t.yaw.sin(), 0., t.yaw.cos()],
            ));
            // The same spark and sound as on the actor (FUN_1403cff40
            // walks every battle object), on the struck HIT sphere.
            // [U] The made object's entry is not tracked, so its own
            // victim sound and damage effect are not started.
            let gate = brain
                .made_hit_gate(t.id)
                .unwrap_or(super::enemy_battle::HitGate::OPEN);
            if !gate.ignores {
                hit_feedback(
                    v,
                    &rows[row],
                    HitPlace {
                        centre: contact,
                        target_centre: sphere.0,
                        radius: sphere.1,
                        height: sphere.1,
                        direction,
                    },
                    HitFlags {
                        context: gate.context(counted),
                        zero: gate.zero(rows[row].element),
                        damage_effect: false,
                    },
                    (UNTRACKED_OBJECT, 0),
                    (aid, tick),
                    magic,
                    // [I] At the struck HIT sphere: the made object's
                    // origin is not tracked.
                    (sound_at, sphere.0.to_array(), weapons.of(v)),
                    effect_queue,
                    fx_calls,
                );
            }
            if !counted {
                continue;
            }
            // [Rewrite design] The other players' games show it too.
            if !gate.ignores {
                let place = HitPlace {
                    centre: contact,
                    target_centre: sphere.0,
                    radius: sphere.1,
                    height: sphere.1,
                    direction,
                };
                let from = (place.contact() - actor.position).to_array();
                let container = container_number(container_of(v, &rows[row]));
                let ways = (from, direction.to_array());
                super::shared_enemies::note_struck(
                    tick,
                    super::shared_enemies::Struck {
                        id: actor.id as u32,
                        ..made_struck(&rows[row], &gate, true, ways, container)
                    },
                );
            }
            let attack = params_of(&rows[row]);
            brain.hit_made(
                t.id,
                &enemy::damage::Hit {
                    direction: direction.to_array(),
                    high: false,
                    attack: &attack,
                    attacker: v.stats.as_ref().unwrap_or(&vitals.attacker),
                    difficulty: rt.difficulty,
                    param_id: u32::from(v.atkp),
                    revenge: rows[row].revenge,
                    tr_reaction: rows[row].tr_reaction,
                    pool: 0,
                    by_leader: v.member.is_none(),
                    by_party: v.member.is_some(),
                },
            );
            event(
                log,
                serde_json::json!({"event":"made_object_hit","tick":tick,"actor":actor.id,"object":t.id,"atkp":v.atkp}),
            );
        }
    }
}

/// The attacks that may reach Sora this tick: the motion's open windows,
/// the attack objects the script placed, and its direct strikes (at
/// `struck`, the first body sphere of the Sora it is after).
fn sora_attack_candidates(
    battle: &mut super::enemy_battle::BattleActor,
    struck: Option<Vec3>,
) -> Vec<Candidate> {
    let mut candidates = placed_attacks(battle);
    // An attack a script applied to Sora directly (`attack_strike`) lands
    // on her first body sphere without a sweep.
    for (slot, [id, extra, group], strike) in battle.brain.take_script_strikes() {
        let (Ok(id), Ok(sub), Some(body)) = (u16::try_from(id), u8::try_from(extra.max(0)), struck)
        else {
            continue;
        };
        candidates.push(Candidate {
            window: SCRIPT_WINDOW + 0x8000 + slot,
            atkp: id,
            sub,
            script_slot: Some(slot),
            group,
            direct: true,
            shapes: vec![(3, 0, body, 0., 0., None)],
            strike: Some(strike),
        });
    }
    candidates
}

/// The actor's attacks that stand in the room this tick and can reach Sora.
fn placed_attacks(battle: &super::enemy_battle::BattleActor) -> Vec<Candidate> {
    // The motion's attack windows, then the attack objects the script placed.
    // A window whose attack Sora owns leaves his team out of its mask
    // (`enemy_window_volumes`).
    let keys = super::enemy_combat::hit_keys(&battle.windows);
    // A motion window's attack is read at the sheet's attack level
    // (FUN_1403d25d0 -> FUN_14040f1c0). [I] A level whose rows the table
    // lacks (the game would read no row) falls back to 0.
    let level = battle.brain.attack_level();
    let sub_of = |id: u16| {
        if level == 0 || battle.assets.attack_steps(id, level).is_ok() {
            level
        } else {
            0
        }
    };
    let mut candidates: Vec<Candidate> = battle
        .windows
        .iter()
        .enumerate()
        .filter(|(_, w)| w.active(battle.frame) && reaches_sora(battle, w.id))
        .map(|(window, w)| Candidate {
            window: keys[window],
            atkp: w.id,
            sub: sub_of(w.id),
            script_slot: None,
            group: -1,
            direct: false,
            shapes: battle
                .pose
                .attacks
                .get(&w.group)
                .into_iter()
                .flatten()
                .map(|s| (s.shape, s.ordinal, s.centre, s.radius, s.height, None))
                .collect(),
            strike: None,
        })
        .collect();
    // The wrapping gun's shots are Sora's own (`script_attack_volumes`).
    let gun = super::nm_gun::is_gun(battle.assets.object_id);
    for a in battle.brain.script_attacks() {
        let (Ok(id), Ok(sub)) = (u16::try_from(a.id), u8::try_from(a.extra.max(0))) else {
            continue;
        };
        // The attack's team mask has to include Sora's team.
        if !a.hits_sora || gun {
            continue;
        }
        candidates.push(Candidate {
            window: SCRIPT_WINDOW + a.serial as usize,
            atkp: id,
            sub,
            script_slot: Some(a.slot),
            group: a.group,
            direct: false,
            shapes: vec![(
                3,
                0,
                Vec3::from_array(a.position),
                a.radius,
                a.radius,
                a.previous.map(Vec3::from_array),
            )],
            strike: Some(a.strike),
        });
    }
    candidates
}

/// ATKP types 2 and 3 are guards: they meet other attacks and never strike a
/// body (FUN_1403d0ac0).
fn only_meets(row: &battle_tables::Attack) -> bool {
    matches!(row.kind, 2 | 3)
}

/// A new tick for the actor's hit record, and its contacts from the start
/// when it plays another motion.
fn contacts_begin(battle: &mut super::enemy_battle::BattleActor) {
    battle.brain.record_mut().tick(1., false);
    if battle.contacts.serial != Some(battle.serial) {
        battle.contacts.previous.clear();
        battle.contacts.incoming_ids.clear();
        battle.contacts.serial = Some(battle.serial);
    }
}

/// The hit id and combo group of one of the actor's attacks.
fn candidate_ids(
    rt: &mut super::room_enemy::EnemyRuntime,
    battle: &mut super::enemy_battle::BattleActor,
    cand: &Candidate,
    combo: u8,
) -> (u8, i32) {
    let new_ids = || allocate_in(&mut rt.ids, &mut rt.next_group, combo, cand.group);
    if cand.script_slot.is_some() && !cand.direct {
        *battle
            .contacts
            .script_ids
            .entry(cand.window)
            .or_insert_with(new_ids)
    } else {
        *battle
            .contacts
            .incoming_ids
            .entry((battle.serial, cand.window))
            .or_insert_with(new_ids)
    }
}

/// Sora's swings against the actor's attacks, before either strikes a body
/// (FUN_1403d08e0): two attacks of different teams whose types may meet
/// (DAT_1405c5e98), neither in the other's record or its owner's, that touch
/// and look at each other. Each side then hears of the other (FUN_1403d2140).
/// So a blow of Sora's turns a claw back and strikes no body behind it, and
/// his Aura Sphere swing (ATKP 1156) sends Hercules' ball (1155) at Hades.
///
/// His Guard is met with the bodies (`meet_sora`). [U] His spells and the
/// members' attacks meet attacks too in the original, and do not here.
fn swings_meet(
    cx: &mut Hits<'_>,
    actor: &mut ActorRef<'_>,
    battle: &mut super::enemy_battle::BattleActor,
) {
    let volumes = cx.volumes;
    if !volumes.iter().any(own_swing) {
        return;
    }
    let at = Vec3::from_array(battle.brain.position());
    let facing = Vec3::new(battle.brain.yaw().sin(), 0., battle.brain.yaw().cos());
    let toward = ((cx.sora_at - at) * Vec3::new(1., 0., 1.)).normalize_or_zero();
    for cand in placed_attacks(battle) {
        // (An attack that turned the actor's motion ends its other windows.)
        if battle.brain.serial() != battle.serial || battle.error.is_some() {
            return;
        }
        let Ok(rows) = battle
            .assets
            .attack_table()
            .steps(cand.atkp, cand.sub)
            .map(|r| r.to_vec())
        else {
            continue;
        };
        let row = rows[0];
        let ids = candidate_ids(cx.rt, battle, &cand, row.combo_group);
        if cx.vitals.record.has(ids.0) {
            continue;
        }
        let shapes: Vec<Swung> = cand
            .shapes
            .iter()
            .map(|&(kind, ordinal, centre, radius, height, forced)| {
                let last = &battle.contacts.previous;
                let last = last.get(&(battle.serial, cand.window, ordinal)).copied();
                (kind, centre, radius, height, forced.or(last))
            })
            .collect();
        let met = volumes
            .iter()
            .enumerate()
            .filter(|(_, v)| own_swing(v))
            .find_map(|(n, v)| {
                let (aid, _) = cx.rt.instance_ids[&v.key];
                let known = match cand.script_slot {
                    Some(_) => {
                        (battle.contacts.met.get(&cand.window)).is_some_and(|m| m.contains(&aid))
                    }
                    None => battle.brain.record_mut().has(aid),
                };
                let swing = &cx.rt.steps[&(v.atkp, v.sub)][0];
                if known || !clashes(swing, &row, cx.sora_facing, facing, toward) {
                    return None;
                }
                Some((n, aid, swing_touches(v, &shapes)?))
            });
        let Some((n, aid, contact)) = met else {
            continue;
        };
        let turner = volumes[n].atkp;
        match cand.script_slot {
            Some(slot) => {
                battle
                    .contacts
                    .met
                    .entry(cand.window)
                    .or_default()
                    .push(aid);
                battle
                    .brain
                    .mark_script_attack_reflected(slot, turner, row.refact_self == 2);
            }
            None => battle.brain.record_mut().mark(aid),
        }
        let from = Striker {
            id: actor.id,
            script: battle.brain.script_object(),
            object: battle.assets.object_id,
            at,
            stats: &battle.assets.attacker,
            sstm: &battle.assets.sstm,
        };
        guard_turns(cx, n, (ids.0, cand.atkp, &row), &from, contact, toward);
        if cand.script_slot.is_none() {
            turned_back(battle, actor.error, &row, turner);
        }
    }
}

/// Sora's own swing or blow: no guard, spell, member's or enemy's attack.
fn own_swing(v: &Volume) -> bool {
    !(v.guard
        || v.magic.is_some()
        || v.member.is_some()
        || v.from_actor.is_some()
        || v.only_actor.is_some()
        || v.teams.is_some())
}

/// [Rewrite design] `swings_meet` in a party guest's game: his swings against
/// the attacks of the host's enemies as he has them this tick
/// (`shared_fight`). The host's game hears of each, for the script and the
/// enemy to answer it (`actor_hears`).
fn swings_meet_shared(cx: &mut Hits<'_>, actors: &mut [GalleryActor]) {
    use super::shared_fight::{self, Met};
    let volumes = cx.volumes;
    if !volumes.iter().any(own_swing) {
        return;
    }
    let sstm = cx.rt.enemy.sstm;
    let mut attacks = shared_fight::take_attacks();
    // The enemies whose motion a swing turned: its other windows end with it.
    let mut turned: Vec<u32> = Vec::new();
    for heard in attacks.iter_mut().filter(|h| h.fresh && !h.attack.direct) {
        if heard.attack.slot.is_none() && turned.contains(&heard.attack.actor) {
            continue;
        }
        if !ensure_attack_rows(cx.rt, heard.attack.atkp, heard.attack.sub) {
            continue;
        }
        let ids = shared_ids(cx, &heard.attack);
        if cx.vitals.record.has(ids.0) {
            continue;
        }
        let shapes = heard_shapes(heard);
        let a = &heard.attack;
        let row = cx.rt.steps[&(a.atkp, a.sub)][0];
        let mut drawn = actors.iter_mut().find_map(|d| {
            let fight = d.drawn_fight.as_mut().filter(|f| f.host == a.actor)?;
            Some((d.id, &mut fight.record))
        });
        let (from, facing, toward) = shared_striker(cx, a, drawn.as_ref().map(|d| d.0), &sstm);
        let met = volumes
            .iter()
            .enumerate()
            .filter(|(_, v)| own_swing(v))
            .find_map(|(n, v)| {
                let (aid, _) = cx.rt.instance_ids[&v.key];
                let known = match a.slot {
                    Some(_) => heard.met.contains(&aid),
                    None => drawn.as_ref().is_some_and(|d| d.1.has(aid)),
                };
                let swing = &cx.rt.steps[&(v.atkp, v.sub)][0];
                if known || !clashes(swing, &row, cx.sora_facing, facing, toward) {
                    return None;
                }
                Some((n, aid, swing_touches(v, &shapes)?))
            });
        let Some((n, aid, contact)) = met else {
            continue;
        };
        match (a.slot, drawn.as_mut()) {
            (Some(_), _) => heard.met.push(aid),
            (None, Some(d)) => d.1.mark(aid),
            (None, None) => {}
        }
        let recoils = row.reflect_motion != 0 || row.reflect_act.get().is_some();
        if a.slot.is_none() && row.refact_self != 2 && recoils {
            turned.push(a.actor);
        }
        let element = guard_turns(cx, n, (ids.0, a.atkp, &row), &from, contact, toward);
        let met = Met::Turned {
            guard: (volumes[n].atkp, volumes[n].sub),
            element: element as u8,
        };
        shared_fight::note_report(cx.tick, report_of(a, contact - cx.sora_at, met));
    }
    let ended =
        |a: &shared_fight::Aimed| a.slot.is_none() && !a.direct && turned.contains(&a.actor);
    for heard in attacks.iter().filter(|h| ended(&h.attack)) {
        let ids = shared_ids(cx, &heard.attack);
        cx.vitals.record.mark(ids.0);
    }
    shared_fight::keep_attacks(attacks);
}

/// Where Sora's volume touches an attack's shapes, on the volume's surface.
fn swing_touches(v: &Volume, shapes: &[Swung]) -> Option<Vec3> {
    use player::body_push::{SPHERE, Shape, overlap};
    for &(kind, centre, radius, height, prior) in shapes {
        for c in combat::swept(centre.to_array(), prior.map(|p| p.to_array()), radius) {
            let attack = Shape {
                kind,
                centre: c,
                radius,
                height,
            };
            for &(at, r, _, _) in &v.centres {
                let swing = Shape {
                    kind: SPHERE,
                    centre: at.to_array(),
                    radius: r,
                    height: r,
                };
                if overlap(&attack, &swing) {
                    return Some(at + (Vec3::from_array(c) - at).normalize_or_zero() * r);
                }
            }
        }
    }
    None
}

/// One attack's shapes this tick against Sora's guards, then his body (the
/// first contact goes into `body`: where, the body sphere and its radius, and
/// whether it is a high one). Gives the guard that turned it (its place in
/// the volumes) and where they met.
fn meet_sora(
    cx: &Hits<'_>,
    row: &battle_tables::Attack,
    shapes: &[Swung],
    (facing, toward): (Vec3, Vec3),
    body: &mut Option<(Vec3, Vec3, f32, bool)>,
) -> Option<(usize, Vec3)> {
    use player::body_push::{SPHERE, Shape, overlap};
    for &(kind, centre, radius, height, prior) in shapes {
        // Each shape by its own kind (FUN_1403c94c0: 0 round, 1 an
        // upright cylinder, 3 a sphere) against Sora's spheres.
        // [I] Every kind is swept between ticks as the spheres are.
        let attack = |c: [f32; 3]| Shape {
            kind,
            centre: c,
            radius,
            height,
        };
        let sphere = |c: Vec3, r: f32| Shape {
            kind: SPHERE,
            centre: c.to_array(),
            radius: r,
            height: r,
        };
        for c in combat::swept(centre.to_array(), prior.map(|p| p.to_array()), radius) {
            let centre = Vec3::from_array(c);
            for (n, guard) in cx.volumes.iter().enumerate().filter(|(_, v)| v.guard) {
                let guard_row = &cx.rt.steps[&(guard.atkp, guard.sub)][0];
                if !clashes(guard_row, row, cx.sora_facing, facing, toward) {
                    continue;
                }
                for &(at, r, _, _) in &guard.centres {
                    if overlap(&attack(c), &sphere(at, r)) {
                        return Some((n, at + (centre - at).normalize_or_zero() * r));
                    }
                }
            }
            if body.is_none()
                && let Some(&(at, r, high)) = cx
                    .sora_body
                    .iter()
                    .find(|(at, r, _)| overlap(&attack(c), &sphere(*at, *r)))
            {
                *body = Some((centre, at, r, high));
            }
        }
    }
    None
}

/// Sora's guard (`cx.volumes[guard]`) turned the attack `row` of ATKP `atkp`
/// and hit id `aid`, at `contact`: his record has it, and he recoils, bounces
/// or stands with their spark. Gives the spark's system element.
fn guard_turns(
    cx: &mut Hits<'_>,
    guard: usize,
    (aid, atkp, row): (u8, u16, &battle_tables::Attack),
    from: &Striker<'_>,
    contact: Vec3,
    toward: Vec3,
) -> u16 {
    let guard = &cx.volumes[guard];
    let guard_row = cx.rt.steps[&(guard.atkp, guard.sub)][0];
    // (FUN_1403d2140: an attack that stands as a guard is not recorded.)
    if !(only_meets(row) && row.refact_self == 2) {
        cx.vitals.record.mark(aid);
    }
    cx.player.connected = true;
    if let Some(key) = guard.magic
        && let Some(m) = cx.magic.as_mut()
    {
        *m.reflected.entry(key).or_insert(0) += 1;
    }
    let mut element = 13;
    if guard_row.refact_self == 2 || row.refact_other == 2 {
        // (Nobody moves.)
    } else if !cx.player.action.airborne() && (guard_row.refact_self != 0 || row.refact_other != 0)
    {
        element = 11;
        if cx
            .player
            .guard_recoil([toward.x, toward.z], cx.clips)
            .is_some()
        {
            *cx.action_started = cx.tick;
        }
        cx.vitals.invulnerable = 80.;
    } else if cx.player.guard_bounce(from.sstm, cx.clips).is_some() {
        *cx.action_started = cx.tick;
    }
    cx.effect_queue.push(EffectRequest::ClashSpark {
        object: from.object,
        effect: row.hit_effect,
        own: row.refact_self == 2,
        guard: Some((guard_row.hit_effect, guard_row.refact_self == 2)),
        member: None,
        element,
        at: contact,
    });
    event(
        cx.log,
        serde_json::json!({"event":"gallery_guard","tick":cx.tick,"actor":from.id,"atkp":atkp,"guard_atkp":guard.atkp}),
    );
    // [Rewrite] The code mods' HIT event, guarded.
    crate::mods::code::note_hit(crate::mods::code::HitNote {
        damage: 0,
        target: code_mods::frame::event::who::SORA,
        attacker: from.id as u32 as i32,
        at: contact.to_array(),
        guarded: true,
    });
    element
}

/// Sora's guard of ATKP `guard` turned the actor's own attack `row` back.
fn turned_back(
    battle: &mut super::enemy_battle::BattleActor,
    actor_error: &mut Option<String>,
    row: &battle_tables::Attack,
    guard: u16,
) {
    if !battle.brain.reflect(row, guard, true) {
        let error = "this source brain's reflect reaction is unqualified".to_string();
        battle.error = Some(error.clone());
        *actor_error = Some(error);
    }
}

/// The actor's attack candidates against Sora's body (the first contact is
/// `incoming`) and their spheres for the party members (returned). They go to
/// the other players' games too, each of which tests them on its own Sora
/// (`shared_fight`): an attack reaches every player it touches, whichever the
/// actor is after; only what a script strikes directly is one player's.
fn attack_contacts(
    cx: &mut Hits<'_>,
    actor: &mut ActorRef<'_>,
    battle: &mut super::enemy_battle::BattleActor,
    candidates: &[Candidate],
    facing: Vec3,
    toward: Vec3,
    incoming: &mut Option<IncomingHit>,
) -> Vec<party_room::ClawSample> {
    // The spheres of this actor's attacks, for the party members.
    let mut member_samples: Vec<party_room::ClawSample> = Vec::new();
    for cand in candidates {
        let (window, w_id) = (cand.window, cand.atkp);
        if battle.brain.serial() != battle.serial || battle.error.is_some() {
            break;
        }
        let table = battle.assets.attack_table();
        let rows = match table.steps(cand.atkp, cand.sub) {
            Ok(rows) => rows,
            Err(_) if cand.script_slot.is_some() => continue,
            Err(error) => {
                let error = error.to_string();
                battle.error = Some(error.clone());
                *actor.error = Some(error);
                break;
            }
        };
        let bodiless = only_meets(&rows[0]) && !cand.direct;
        let rows = rows.to_vec();
        let ids = candidate_ids(cx.rt, battle, cand, rows[0].combo_group);
        // The sweep's start is kept for every sphere, whoever it hits.
        let mut priors: Vec<Option<Vec3>> = Vec::with_capacity(cand.shapes.len());
        for &(_, ordinal, centre, radius, _, forced_prior) in &cand.shapes {
            let prior = battle
                .contacts
                .previous
                .insert((battle.serial, window, ordinal), centre);
            let prior = forced_prior.or(prior);
            priors.push(prior);
            // A Type 3 attack is a super guard: what a Type 1 shot
            // clashes with (CLASH pair 1-3).
            if rows[0].kind == 3 && !cx.party.is_empty() {
                cx.enemy_guards.push((centre, radius));
            }
            if bodiless {
                continue;
            }
            member_samples.push(party_room::ClawSample {
                instance: ids.0 as u64,
                object: battle.assets.object_id,
                atkp: w_id,
                aid: ids.0,
                group: ids.1,
                radius,
                centre,
                points: combat::swept(centre.to_array(), prior.map(|p| p.to_array()), radius),
                rows: rows.to_vec(),
                only: None,
                strike: cand.strike,
            });
        }
        let near = |at: Vec3, r: f32| cx.others.iter().any(|o| o.distance(at) < r + AIMED_NEAR);
        let seat = match (cand.direct, actor.after) {
            (true, after) => after.map(|a| a.0),
            (false, _) => cand
                .shapes
                .iter()
                .any(|s| near(s.2, s.3.max(s.4)))
                .then_some(super::shared_fight::EVERYONE),
        };
        // [Rewrite debug] (Enemies ignore Sora: they reach no one.)
        if let Some(seat) =
            seat.filter(|_| !player::debug_config::on(&player::debug_config::ENEMIES_IGNORE))
        {
            super::shared_fight::note_attack(super::shared_fight::Aimed {
                instance: super::shared_fight::instance(ids.0),
                actor: actor.id as u32,
                object: battle.assets.object_id,
                from: battle.brain.position(),
                yaw: battle.brain.yaw(),
                attacker: battle.assets.attacker,
                seat,
                tick: cx.tick as u32,
                atkp: cand.atkp,
                sub: cand.sub,
                group: ids.1,
                slot: cand.script_slot.and_then(|s| u16::try_from(s).ok()),
                direct: cand.direct,
                strike: cand.strike,
                shapes: cand
                    .shapes
                    .iter()
                    .map(|&(kind, ordinal, centre, radius, height, before)| {
                        super::shared_fight::Reach {
                            kind,
                            ordinal: ordinal as u8,
                            centre: centre.to_array(),
                            radius,
                            height,
                            before: before.map(|p| p.to_array()),
                        }
                    })
                    .collect(),
            });
        }
        // What a script strikes another player with directly is his alone.
        if cand.direct && actor.after.is_some() {
            continue;
        }
        if cx.vitals.record.has(ids.0) {
            continue;
        }
        let shapes: Vec<Swung> = cand
            .shapes
            .iter()
            .zip(&priors)
            .map(|(&(kind, _, centre, radius, height, _), &prior)| {
                (kind, centre, radius, height, prior)
            })
            .collect();
        let mut body = None;
        let guard = meet_sora(cx, &rows[0], &shapes, (facing, toward), &mut body);
        if let Some((guard, contact)) = guard {
            if let Some(slot) = cand.script_slot {
                battle.brain.mark_script_attack_reflected(
                    slot,
                    cx.volumes[guard].atkp,
                    rows[0].refact_self == 2,
                );
            }
            let from = Striker {
                id: actor.id,
                script: battle.brain.script_object(),
                object: battle.assets.object_id,
                at: Vec3::from_array(battle.brain.position()),
                stats: &battle.assets.attacker,
                sstm: &battle.assets.sstm,
            };
            let guard_atkp = cx.volumes[guard].atkp;
            guard_turns(cx, guard, (ids.0, w_id, &rows[0]), &from, contact, toward);
            if cand.script_slot.is_none() {
                turned_back(battle, actor.error, &rows[0], guard_atkp);
            }
        }
        if incoming.is_none()
            && !bodiless
            && *cx.hero_hit_tick != Some(cx.tick)
            && let Some((centre, body, body_radius, high)) = body
        {
            *incoming = Some((
                ids,
                rows.to_vec(),
                high,
                w_id,
                (centre, body, body_radius),
                cand.script_slot.filter(|_| !cand.direct),
                cand.direct,
                cand.strike,
            ));
        }
    }
    member_samples
}

/// Donald and Goofy take the actor's attacks (FUN_1401b0290).
#[allow(clippy::too_many_arguments)]
fn party_takes_attacks(
    cx: &mut Hits<'_>,
    actor: &mut ActorRef<'_>,
    battle: &mut super::enemy_battle::BattleActor,
    at: Vec3,
    member_samples: Vec<party_room::ClawSample>,
) {
    let party = &mut *cx.party;
    let rt = &mut *cx.rt;
    let world = &mut *cx.world;
    let effect_queue = &mut *cx.effect_queue;
    let log = &mut *cx.log;
    let tick = cx.tick;
    // Donald and Goofy take the same attacks (FUN_1401b0290).
    if !member_samples.is_empty() && !party.is_empty() {
        let src = party_room::Source {
            samples: &member_samples,
            attacker: &battle.assets.attacker,
            difficulty: rt.difficulty,
            from: at,
            object: battle.assets.object_id,
            key: actor.id + 1,
        };
        let assets = &battle.assets;
        for (i, m) in party.iter_mut().enumerate() {
            let row = |id: u16| {
                assets
                    .attack_steps(id, 0)
                    .ok()
                    .and_then(|v| v.first().copied())
            };
            if let Some(r) = party_room::receive(&src, &row, m, i, &*world, tick, effect_queue, log)
                && !battle.brain.reflect(&r.row, r.guard, false)
            {
                let error = "this source brain's reflect reaction is unqualified".to_string();
                battle.error = Some(error.clone());
                *actor.error = Some(error);
            }
        }
    }
}

/// The actor's chosen attack on Sora ([`sora_is_hit`]), and the owner's
/// OBJ_ATTACK.
fn sora_takes_hit(
    cx: &mut Hits<'_>,
    actor: &mut ActorRef<'_>,
    battle: &mut super::enemy_battle::BattleActor,
    at: Vec3,
    incoming: Option<IncomingHit>,
) {
    // [Rewrite debug] Enemies ignore Sora (or this one does not attack
    // back): their hits on him do not count.
    if player::debug_config::on(&player::debug_config::ENEMIES_IGNORE) || battle.rules.harmless {
        return;
    }
    let Some(hit) = incoming else {
        return;
    };
    let (atkp, script_slot, direct) = (hit.3, hit.5, hit.6);
    if let Some(slot) = script_slot {
        battle.brain.mark_script_attack(slot);
    }
    let from = Striker {
        id: actor.id,
        script: battle.brain.script_object(),
        object: battle.assets.object_id,
        at,
        stats: &battle.assets.attacker,
        sstm: &battle.assets.sstm,
    };
    // FUN_1403d1730 ends with the owner's vt+0xe0 (OBJ_ATTACK), whether or
    // not Sora was hurt.
    // (Of one that is after another player, not: its script's Sora is he.)
    if sora_is_hit(cx, &from, hit).is_some() && !direct && actor.after.is_none() {
        battle.reached = Some(cx.tick);
        battle.brain.attack_reached_player(script_slot, atkp);
    }
}

/// An attack that reached Sora: invulnerable feedback, or the counted hit
/// with its damage, reaction, sounds and the Struggle orbs. None: he is down.
fn sora_is_hit(cx: &mut Hits<'_>, from: &Striker<'_>, incoming: IncomingHit) -> Option<Landed> {
    let hero_hit_tick = &mut *cx.hero_hit_tick;
    let sora_at = cx.sora_at;
    let sora_facing = cx.sora_facing;
    let vitals = &mut *cx.vitals;
    let player = &mut *cx.player;
    let clips = &mut *cx.clips;
    let cheats = &mut *cx.cheats;
    let battle_won = &mut *cx.battle_won;
    let sound_at = &mut *cx.sound_at;
    let effect_queue = &mut *cx.effect_queue;
    let log = &mut *cx.log;
    let rt = &mut *cx.rt;
    let damage_motion = cx.damage_motion;
    let enemy_incoming_hits = &mut *cx.enemy_incoming_hits;
    let sora_damages = &mut *cx.sora_damages;
    let struggle_prize = &mut *cx.struggle_prize;
    let struggle_orbs = &mut *cx.struggle_orbs;
    let action_started = &mut *cx.action_started;
    let sora_let_go = &mut cx.sora_let_go;
    let tick = cx.tick;
    let ((aid, group), rows, high, atkp, (claw_at, body_at, body_radius), script_slot, _, strike) =
        incoming;
    *hero_hit_tick = Some(tick);
    // FUN_1403ce740 on Sora: his place and heading.
    let strike_to_sora = |row: &battle_tables::Attack| {
        Vec3::from_array(combat::strike_direction(
            strike.unwrap_or_else(|| window_strike(from.at, row.team, sora_at)),
            row.reaction,
            sora_at.to_array(),
            sora_facing.to_array(),
        ))
    };
    // DAT_142a11400 bit 1 (a won mission) keeps Sora unhurt too
    // (FUN_1403d65a0), and so does a script that holds him (flag bit 8).
    if vitals.invulnerable > 0.
        || enemy::world::player_shielded()
        || player.range_invulnerable(clips)
        || cheats.invincible
        || *battle_won
    {
        vitals.record.hit(aid, group, false, |_| (0, 0));
        // FUN_1403d1730 still runs the hit: the ATKP sound and the
        // victim element (FUN_1403d12c0), and the spark with context
        // 4 (Sora's vt+0xb8 says "cannot be damaged").
        sora_hit_feedback(
            Spark::of(&rows[0]),
            from.object,
            (claw_at, body_at, body_radius),
            strike_to_sora(&rows[0]),
            (4, vitals.target.weakness),
            (sound_at, player.position),
            effect_queue,
        );
        event(
            log,
            serde_json::json!({"event":"gallery_sora_hit_invulnerable","tick":tick,"actor":from.id,"atkp":atkp}),
        );
        return Some(Landed {
            counted: false,
            row: 0,
            direction: strike_to_sora(&rows[0]),
        });
    }
    if vitals.hp <= 0 {
        return None;
    }
    let (counted, row) = vitals
        .record
        .hit(aid, group, matches!(rows[0].kind, 5 | 6), |count| {
            let index = battle_tables::step_index(&rows, count);
            (index, rows[index].interval)
        });
    let attack = params_of(&rows[row]);
    let ab = &player.abilities;
    let state = combat::TargetState {
        hp: vitals.hp,
        player_type: true,
        defender: ab.defender as i32,
        damage_control: ab.damage_control,
        damage_control_ratio: 50,
        difficulty: rt.difficulty,
        antiform: player.drive.antiform(),
        leader: true,
        battle_scale: super::boss::battle_scale(),
    };
    let damage = if counted {
        let d = combat::damage_with(from.stats, &attack, &vitals.target, &state);
        let d = player::debug_config::scale(d, &player::debug_config::ENEMY_DAMAGE);
        // [rewrite design] A code mod's rate (`damage_scale`).
        player::mod_rules::scale(d, &player::mod_rules::SORA_TAKES)
    } else {
        0
    };
    // FUN_1403d3ba0 holds the HP at the pool's floor (a script's 1:231).
    let floor = super::boss::player_floor();
    let veto = combat::kill_veto(ab.has(127), ab.has(128), vitals.hp, floor, damage_motion);
    let hp_before = vitals.hp;
    vitals.hp = combat::apply_damage(
        vitals.hp,
        floor,
        vitals.target.max_hp,
        damage,
        veto && counted,
    );
    if vitals.hp < hp_before {
        *enemy_incoming_hits += 1;
    }
    if counted && sora_damages.len() < 32 {
        sora_damages.push((damage, attack.attack_type, from.script));
    }
    // FUN_140410100: Sora's orbs, when the hit counted.
    if counted && *struggle_prize {
        let n = super::struggle_orbs::hit(
            struggle_orbs,
            0,
            attack.reaction,
            player.position,
            &mut || rt.rng.range(0., 1.),
        );
        if n > 0 {
            event(
                log,
                serde_json::json!({"event":"struggle_orbs_out","tick":tick,"side":0,
                    "actor":from.id,"orbs":n}),
            );
        }
    }
    let direction = strike_to_sora(&rows[row]);
    let hit = player::Hit {
        reaction: attack.reaction,
        original: attack.reaction,
        direction: [direction.x, direction.z],
        high,
        knockback: attack.knockback,
    };
    if counted {
        super::carpet_room::blown(&hit, from.sstm);
    }
    // FUN_1403d2fe0's part before its switch: an object that carries him lets
    // him go on any reaction whose class is not 0 or 2.
    *sora_let_go |= counted && combat::reaction_class(hit.reaction) & !2 != 0;
    if counted && player.react(&hit, from.sstm, clips).is_some() {
        *action_started = tick;
    }
    // FUN_1403d2fe0 case 4 on the leader: a blow costs Sora a present
    // (FUN_1403f8310(sora, 1)); `prize_room::tick` drops it.
    if counted
        && combat::reaction_class(hit.reaction) == 4
        && let Ok(mut t) = super::enemy_script::fighters_teamwork().lock()
    {
        t.presents.blows += 1;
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
    // No victim sound for Sora: FUN_140410d60 is reached only from
    // enemy-type classes.
    // The ATKP sound, the victim element and the attacker's spark
    // on Sora's hit shape, counted or not (context 4 when not).
    sora_hit_feedback(
        Spark::of(&rows[row]),
        from.object,
        (claw_at, body_at, body_radius),
        direction,
        (if counted { 1 } else { 4 }, vitals.target.weakness),
        (sound_at, player.position),
        effect_queue,
    );
    if vitals.hp == 0 && player.die(clips).is_some() {
        *action_started = tick;
    }
    if counted {
        overlay::note_damage(
            Vec3::from_array(player.position) + Vec3::Y * overlay::SORA_LABEL_HEIGHT,
            damage,
            true,
        );
    }
    event(
        log,
        serde_json::json!({"event":"gallery_sora_hit","tick":tick,"actor":from.id,"atkp":atkp,"damage":damage,"counted":counted,"hp":vitals.hp,"step":row,"group":group,"script":script_slot.is_some()}),
    );
    // [Rewrite] The code mods' HIT event (host API 1.3).
    if counted {
        crate::mods::code::note_hit(crate::mods::code::HitNote {
            damage,
            target: code_mods::frame::event::who::SORA,
            attacker: from.id as u32 as i32,
            at: claw_at.to_array(),
            guarded: false,
        });
    }
    Some(Landed {
        counted,
        row,
        direction,
    })
}

/// The hit id and group an attack of the host's enemies keeps here for as long
/// as his game has it: what it hit it does not hit again.
fn shared_ids(cx: &mut Hits<'_>, a: &super::shared_fight::Aimed) -> (u8, i32) {
    let key = AIMED_KEY | u64::from(a.instance);
    cx.rt.instance_seen.insert(key, cx.tick);
    if let Some(&ids) = cx.rt.instance_ids.get(&key) {
        return ids;
    }
    let ids = (cx.rt.ids.allocate(), a.group);
    cx.rt.instance_ids.insert(key, ids);
    ids
}

/// Its shapes and where the sweep to each starts (`shared_fight::sweep_from`).
fn heard_shapes(heard: &super::shared_fight::Incoming) -> Vec<Swung> {
    let a = &heard.attack;
    let skipped = heard.tested.is_some_and(|t| a.tick > t + 1);
    let shapes = a.shapes.iter().map(|s| {
        let last = heard.previous.get(&s.ordinal).copied();
        let prior = super::shared_fight::sweep_from(skipped, last, s.before);
        let prior = prior.map(Vec3::from_array);
        let centre = Vec3::from_array(s.centre);
        (s.kind, centre, s.radius, s.height, prior)
    });
    shapes.collect()
}

/// Whose it is (`drawn`: the actor that shows it here), the way that one faces
/// and the way to Sora.
fn shared_striker<'a>(
    cx: &Hits<'_>,
    a: &'a super::shared_fight::Aimed,
    drawn: Option<u64>,
    sstm: &'a player::actor_physics::Sstm,
) -> (Striker<'a>, Vec3, Vec3) {
    let at = Vec3::from_array(a.from);
    let from = Striker {
        id: drawn.unwrap_or(u64::MAX),
        script: None,
        object: a.object,
        at,
        stats: &a.attacker,
        sstm,
    };
    let facing = Vec3::new(a.yaw.sin(), 0., a.yaw.cos());
    let toward = ((cx.sora_at - at) * Vec3::new(1., 0., 1.)).normalize_or_zero();
    (from, facing, toward)
}

/// What came of it `at` so far from this Sora, for its owner to hear.
fn report_of(
    a: &super::shared_fight::Aimed,
    at: Vec3,
    met: super::shared_fight::Met,
) -> super::shared_fight::Report {
    super::shared_fight::Report {
        serial: 0,
        age: 0,
        instance: a.instance,
        actor: a.actor,
        atkp: a.atkp,
        sub: a.sub,
        slot: a.slot,
        at: at.to_array(),
        met,
    }
}

/// [Rewrite design] The party host's enemies' attacks on this game's Sora, as
/// his game has them this tick (`shared_fight`): tested on him here, against
/// his own guards and hit record, and taken as one of this room's own is
/// (`attack_contacts`, `sora_takes_hit`). What came of each goes back for its
/// owner to hear.
/// (`sheltered`: his own summon has the enemies stopped, as in a game alone.)
fn sora_takes_shared(cx: &mut Hits<'_>, actors: &[GalleryActor], sheltered: bool) {
    use super::shared_fight::{self, Met};
    let tick = cx.tick;
    let sstm = cx.rt.enemy.sstm;
    let mut attacks = shared_fight::take_attacks();
    for heard in &mut attacks {
        if !ensure_attack_rows(cx.rt, heard.attack.atkp, heard.attack.sub) {
            continue;
        }
        let ids = shared_ids(cx, &heard.attack);
        if !std::mem::take(&mut heard.fresh) || sheltered {
            continue;
        }
        let swung = heard_shapes(heard);
        let a = &heard.attack;
        heard.tested = Some(a.tick);
        let here = a.shapes.iter().map(|s| (s.ordinal, s.centre));
        heard.previous.extend(here);
        let shapes: Vec<Swung> = if a.direct {
            // It lands on his first body sphere without a sweep.
            let first = cx.sora_body.first().map(|b| b.0);
            first
                .into_iter()
                .map(|at| (player::body_push::SPHERE, at, 0., 0., None))
                .collect()
        } else {
            swung
        };
        if cx.vitals.record.has(ids.0) {
            continue;
        }
        let rows = cx.rt.steps[&(a.atkp, a.sub)].clone();
        let drawn = actors
            .iter()
            .find(|d| d.drawn_fight.as_ref().is_some_and(|f| f.host == a.actor));
        let (from, facing, toward) = shared_striker(cx, a, drawn.map(|d| d.id), &sstm);
        let mut body = None;
        let guard = meet_sora(cx, &rows[0], &shapes, (facing, toward), &mut body);
        if let Some((guard, contact)) = guard {
            let turner = (cx.volumes[guard].atkp, cx.volumes[guard].sub);
            let element = guard_turns(cx, guard, (ids.0, a.atkp, &rows[0]), &from, contact, toward);
            let met = Met::Turned {
                guard: turner,
                element: element as u8,
            };
            shared_fight::note_report(tick, report_of(a, contact - cx.sora_at, met));
        }
        // (A guard of theirs only meets other attacks, as in `attack_contacts`.)
        if (a.direct || !only_meets(&rows[0]))
            && *cx.hero_hit_tick != Some(tick)
            && !player::debug_config::on(&player::debug_config::ENEMIES_IGNORE)
            && let Some((centre, body, radius, high)) = body
        {
            let hit = (
                ids,
                rows,
                high,
                a.atkp,
                (centre, body, radius),
                a.slot.map(usize::from),
                a.direct,
                a.strike,
            );
            if let Some(landed) = sora_is_hit(cx, &from, hit) {
                let met = Met::Reached {
                    counted: landed.counted,
                    direct: a.direct,
                    row: landed.row as u8,
                    body: (body - cx.sora_at).to_array(),
                    radius,
                    direction: [landed.direction.x, landed.direction.z],
                };
                shared_fight::note_report(tick, report_of(a, centre - cx.sora_at, met));
            }
        }
    }
    shared_fight::keep_attacks(attacks);
}

pub fn tick(
    game: &mut Game,
    actors: &mut [GalleryActor],
    tick: u64,
    vehicle: &[super::minigame_room::VehicleVolume],
) {
    // Where a 500xxx hit sound of each side's weapon plays (FUN_1403dadf0).
    let weapons = Weapons {
        blades: [
            super::keyblade_sound_weapon(game, 0),
            super::keyblade_sound_weapon(game, 1),
        ],
        members: game.party.iter().map(|m| m.sound_weapon()).collect(),
    };
    // Created moves' Last hit pulls, their goals on Sora as he now stands.
    let pulls = super::move_runner::pull_goals(game);
    // The other players an actor of this game (a party's host) can reach.
    let seats: Vec<(u8, Vec3)> = super::shared_enemies::other_soras(game)
        .map(|r| (r.slot, Vec3::from_array(r.fighter.player.position)))
        .collect();
    let sheltered = super::summon::stops_enemies(game);
    let Game {
        sora: Fighter { player, vitals, .. },
        clips,
        clip_poses,
        poses,
        fx_state:
            crate::test_room::room_state::FxState {
                effect_queue,
                fx_calls,
                ..
            },
        hit_state:
            crate::test_room::room_state::HitState {
                action_started,
                hero_hit_tick,
                enemy_incoming_hits,
                sora_damages,
                enemy_outgoing_hits,
                defeated_keys,
                ..
            },
        enemy,
        magic,
        battle_rules:
            crate::test_room::room_state::BattleRules {
                battle_won,
                colosseum_prize,
                struggle_prize,
                struggle_orbs,
                ..
            },
        sora_record: crate::test_room::room_state::SoraRecord { sora_attack, .. },
        drive,
        party_state:
            crate::test_room::room_state::PartyState {
                enemy_guards,
                party_volumes,
                party_struck,
                gallery_targets,
                ..
            },
        sound_requests: crate::test_room::room_state::SoundRequests { sound_at, .. },
        unattended: crate::test_room::room_state::Unattended { cheats, .. },
        log,
        world,
        wall,
        party,
        tours:
            super::room_state::Tours {
                enemy_battle: enemy_battle_tour,
                ..
            },
        items,
        move_runner,
        mod_attacks,
        ..
    } = game;
    let Some(rt) = enemy.as_mut() else { return };
    let sora_at = Vec3::from_array(player.position);
    let sora_turn = Quat::from_rotation_y(player.yaw);
    let sora_facing = Vec3::new(player.yaw.sin(), 0., player.yaw.cos());
    let Some(&clip) = poses.get(&player.pose_key()) else {
        return;
    };
    // What the other players' games said of their blows on this game's
    // enemies and of the enemies' on them (`shared_fight`).
    let (blows, reports) = super::shared_fight::take_heard();
    let mut answered: Vec<(u8, u32)> = Vec::new();
    let cp = &clip_poses[clip];
    let frame = player.motion_frame(clips) as usize;
    let mut volumes = sora_volumes(
        rt,
        cp,
        frame,
        sora_at,
        sora_turn,
        *action_started,
        sora_attack,
    );
    // [Test] On the Light Cycle, where Sora's own attack spheres reach this
    // frame, in his frame (x right, z ahead), for aiming the autoplay's
    // swings (#169).
    if player.cycle_tuning.is_some() && !volumes.is_empty() {
        let back = sora_turn.inverse();
        let spheres: Vec<_> = volumes
            .iter()
            .flat_map(|v| v.centres.iter().map(|c| (v.atkp, c.0, c.1)))
            .map(|(atkp, c, r)| {
                let l = back * (c - sora_at);
                serde_json::json!([atkp, [l.x, l.y, l.z], r])
            })
            .collect();
        event(
            log,
            serde_json::json!({"event":"cycle_swing_volume","tick":tick,
                "motion":player.motion_id(clips),"frame":frame,"spheres":spheres}),
        );
    }
    push_other_volumes(
        &mut volumes,
        rt,
        magic,
        move_runner,
        mod_attacks,
        vehicle,
        party_volumes,
        *enemy_battle_tour,
    );
    enemy_window_volumes(&mut volumes, rt, actors);
    enemy_strike_volumes(&mut volumes, rt, actors);
    script_attack_volumes(&mut volumes, rt, actors);
    gallery_targets.clear();
    for volume in &volumes {
        rt.instance_seen.insert(volume.key, tick);
        if let std::collections::hash_map::Entry::Vacant(entry) = rt.instance_ids.entry(volume.key)
        {
            let combo = rt.steps[&(volume.atkp, volume.sub)][0].combo_group;
            let id = allocate(&mut rt.ids, &mut rt.next_group, combo);
            entry.insert(id);
        }
    }
    let ab = &player.abilities;
    vitals.attacker.mods = combat::AttackerMods {
        player_type: true,
        mp_charging: player.mp_charging,
        berserk_strength: ab.berserk_strength as i32,
        element_percent: ab.element.map(i32::from),
        combo_step: player.combo.step as i32,
        ground_limit: ab.ground_combo as i32,
        air_limit: ab.air_combo as i32,
        combo_boost: ab.combo_boost as i32,
        air_combo_boost: ab.air_combo_boost as i32,
        reaction_boost: ab.reaction_boost as i32,
        combo_boost_enabled: ab.has(abilities::bit::COMBO_BOOST),
        air_combo_boost_enabled: ab.has(abilities::bit::AIR_COMBO_BOOST),
        reaction_boost_enabled: ab.has(abilities::bit::REACTION_BOOST),
    };
    let sora_body: Vec<_> = cp
        .body
        .get(frame.min(cp.body.len().saturating_sub(1)))
        .into_iter()
        .flat_map(|bones| {
            rt.sora_body
                .iter()
                .filter_map(move |&(bone, offset, radius, high)| {
                    Some((
                        sora_at + sora_turn * bones.get(&bone)?.transform_point3(offset),
                        radius,
                        high,
                    ))
                })
        })
        .collect();
    let damage_motion = (10..=39).contains(&player.motion_id(clips));
    let mut cx = Hits {
        tick,
        sora_at,
        sora_facing,
        damage_motion,
        weapons: &weapons,
        volumes: &volumes,
        sora_body: &sora_body,
        rt: &mut *rt,
        player: &mut *player,
        vitals: &mut *vitals,
        clips: &mut *clips,
        magic: &mut *magic,
        drive: &mut *drive,
        party: &mut *party,
        world: &mut *world,
        wall: &mut *wall,
        items: &mut *items,
        move_runner: &mut *move_runner,
        log: &mut *log,
        sound_at: &mut *sound_at,
        effect_queue: &mut *effect_queue,
        fx_calls: &mut *fx_calls,
        party_struck: &mut *party_struck,
        enemy_guards: &mut *enemy_guards,
        gallery_targets: &mut *gallery_targets,
        struggle_prize: &mut *struggle_prize,
        struggle_orbs: &mut *struggle_orbs,
        colosseum_prize: &mut *colosseum_prize,
        battle_won: &mut *battle_won,
        defeated_keys: &mut *defeated_keys,
        hero_hit_tick: &mut *hero_hit_tick,
        sora_let_go: false,
        action_started: &mut *action_started,
        enemy_incoming_hits: &mut *enemy_incoming_hits,
        enemy_outgoing_hits: &mut *enemy_outgoing_hits,
        sora_damages: &mut *sora_damages,
        cheats: &mut *cheats,
        enemy_battle_tour: &mut *enemy_battle_tour,
        carried_hits: Vec::new(),
        others: seats.iter().map(|s| s.1).collect(),
    };
    // [Rewrite debug] The debug menu's hitbox view: this tick's attack
    // volumes and Sora's body.
    let shown = overlay::hits_wanted();
    if shown {
        overlay::begin_hits(
            volumes
                .iter()
                .flat_map(|v| v.centres.iter().map(|c| (c.0, c.1))),
            sora_body.iter().map(|b| (b.0, b.1)),
        );
    }
    // (Before the swings meet anything, as `contacts_begin`.)
    let drawn = actors.iter_mut().filter(|a| a.battle.is_none());
    for fight in drawn.filter_map(|a| a.drawn_fight.as_mut()) {
        fight.record.tick(1., false);
    }
    if super::shared_enemies::following() && !sheltered {
        swings_meet_shared(&mut cx, actors);
    }
    for k in 0..actors.len() {
        let (before, rest) = actors.split_at_mut(k);
        let Some((actor, after_it)) = rest.split_first_mut() else {
            continue;
        };
        let chase = actor.chase_slot;
        let after = chase.and_then(|slot| seats.iter().find(|s| s.0 == slot).copied());
        let Some(battle) = actor.battle.as_mut() else {
            // A party guest's copy of one of the host's enemies.
            if let Some(fight) = actor.drawn_fight.as_mut() {
                // Where the party's AI and the moves' windows find it.
                if fight.targetable
                    && let Some((_, shape)) =
                        actor.drawn_lock.as_ref().and_then(|l| l.shapes.first())
                {
                    cx.gallery_targets.push(party_room::GalleryTarget {
                        key: actor.id + 1,
                        position: actor.position,
                        centre: Vec3::from_array(shape.centre),
                        radius: 40.,
                    });
                }
                drawn_takes_hit(&mut cx, (actor.id, actor.position, actor.yaw), fight);
                drawn_made_take_hits(&mut cx, (actor.id, actor.position), fight);
            }
            continue;
        };
        let mut actor = ActorRef {
            id: actor.id,
            after,
            position: actor.position,
            error: &mut actor.error,
        };
        battle.hp_events.clear();
        if battle.error.is_some() {
            continue;
        }
        // [Rewrite debug] Infinite health: full before any hit lands.
        if battle.rules.endless_hp {
            battle.brain.hold_hp();
        }
        actor_aim_and_prizes(&mut cx, &mut actor, battle);
        contacts_begin(battle);
        // (What its script runs of here asks about the Sora it is after.)
        let own_shield = enemy::world::player_shielded();
        let shield_of = |seat: Option<u8>,
                         battle: &super::enemy_battle::BattleActor,
                         others: [&[GalleryActor]; 2]| {
            let shields = super::enemy_battle::shields;
            let mut rest = others.into_iter().flatten();
            shields(seat, chase, Some(battle))
                || rest.any(|a| shields(seat, a.chase_slot, a.battle.as_ref()))
        };
        if after.is_some() {
            let others = [&*before, &*after_it];
            enemy::world::set_player_shielded(shield_of(chase, battle, others));
        }
        if !battle.paused
            && !battle.rules.harmless
            && battle.brain.alive()
            && battle.brain.serial() == battle.serial
        {
            swings_meet(&mut cx, &mut actor, battle);
        }
        let (at, outgoing) = outgoing_contact(&mut cx, actor.id, battle);
        // [rewrite design] An enemy a code mod keeps from harm
        // (`enemy_invulnerable`): no volume reaches it.
        let outgoing = outgoing.filter(|_| !cx.rt.mod_untouchable.contains(&actor.id));
        let others = [&mut *before, &mut *after_it];
        actor_takes_hit(&mut cx, &mut actor, battle, others, at, outgoing);
        let id = actor.id as u32;
        for (slot, blow) in blows.iter().filter(|(_, b)| b.actor == id) {
            let others = [&mut *before, &mut *after_it];
            if let Some(made) = blow.made {
                made_takes_blow(&mut cx, &actor, battle, made, *slot, blow);
                answered.push((*slot, blow.serial));
            } else if actor_takes_blow(&mut cx, &mut actor, battle, others, *slot, blow) {
                answered.push((*slot, blow.serial));
            }
        }
        for (slot, report) in reports.iter().filter(|(_, r)| r.actor == id) {
            if let Some(&from) = seats.iter().find(|s| s.0 == *slot) {
                let others = [&*before, &*after_it];
                enemy::world::set_player_shielded(shield_of(Some(*slot), battle, others));
                actor_hears(&mut cx, &mut actor, battle, from, report);
                enemy::world::set_player_shielded(match after {
                    Some(_) => shield_of(chase, battle, others),
                    None => own_shield,
                });
            }
        }
        script_objects_take_hits(&mut cx, &mut actor, battle);
        if after.is_some() {
            enemy::world::set_player_shielded(own_shield);
        }
        if battle.paused || !battle.brain.alive() || battle.brain.serial() != battle.serial {
            continue;
        }
        let facing = Vec3::new(battle.brain.yaw().sin(), 0., battle.brain.yaw().cos());
        let toward = ((sora_at - at) * Vec3::new(1., 0., 1.)).normalize_or_zero();
        let mut incoming = None;
        let struck = match after {
            Some((_, at)) => Some(at),
            None => sora_body.first().map(|b| b.0),
        };
        let mut candidates = sora_attack_candidates(battle, struck);
        // [Rewrite debug] Doesn't attack back: its attacks reach no one (the
        // script's strikes are still taken off its queue).
        if battle.rules.harmless {
            candidates.clear();
        }
        if shown {
            overlay::note_enemy_attacks(
                candidates
                    .iter()
                    .flat_map(|c| c.shapes.iter().map(|s| (s.2, s.3, s.4))),
            );
        }
        let member_samples = attack_contacts(
            &mut cx,
            &mut actor,
            battle,
            &candidates,
            facing,
            toward,
            &mut incoming,
        );
        party_takes_attacks(&mut cx, &mut actor, battle, at, member_samples);
        sora_takes_hit(&mut cx, &mut actor, battle, at, incoming);
    }
    // The strikers' games wait for a word of each of their blows: of one that
    // reached nobody (gone, or not to be struck now) they get a no.
    for (slot, blow) in &blows {
        if !answered.contains(&(*slot, blow.serial)) {
            super::shared_enemies::note_refused(tick, *slot, blow.serial);
            event(
                cx.log,
                serde_json::json!({"event":"gallery_friend_refused","tick":tick,
                    "actor":blow.actor,"slot":slot,"serial":blow.serial}),
            );
        }
    }
    if super::shared_enemies::following() {
        sora_takes_shared(&mut cx, actors, sheltered);
        // The spells that hold what they hit, for the host's enemies.
        let mut holds = Vec::new();
        for v in cx.volumes {
            let class = combat::reaction_class(cx.rt.steps[&(v.atkp, v.sub)][0].reaction);
            if let (Some(key), 5, Some(c)) = (v.magic, class, v.centres.first()) {
                holds.push((key as u32, c.0.to_array()));
            }
        }
        super::shared_fight::set_holds(holds);
    }
    if cx.sora_let_go {
        for battle in actors.iter_mut().filter_map(|a| a.battle.as_mut()) {
            battle.brain.let_go_of_player();
        }
    }
    // The carriers' OBJ_ATTACK with the struck object (EH_G_EX290's: ATKP
    // 1626 that reached its boss reference ends it, `290_dead`;
    // F_NM170_CATCH's ATKP 877 that reached one of the trio catches it).
    // The struck fighter's objects stand in the carrier's list while it
    // runs, as in its tick. [I] A struck actor without a script world of
    // its own has Sora's object stand in.
    for (from, atkp, slot, struck) in std::mem::take(&mut cx.carried_hits) {
        let Some(c) = actors.iter().position(|a| a.id == from) else {
            continue;
        };
        let lent = actors
            .iter()
            .position(|a| a.id == struck)
            .filter(|&v| v != c)
            .and_then(|v| {
                let (carrier, victim) = if c < v {
                    let (a, b) = actors.split_at_mut(v);
                    (&mut a[c], &mut b[0])
                } else {
                    let (a, b) = actors.split_at_mut(c);
                    (&mut b[0], &mut a[v])
                };
                let me = super::enemy_battle::fighter_brain(carrier)?;
                let other = super::enemy_battle::fighter_brain(victim)?;
                let id = other.object_id();
                other.lend_objects(me);
                me.attack_reached_object(id, slot, i32::from(atkp));
                other.take_back_objects(me);
                Some(())
            });
        if lent.is_none()
            && let Some(battle) = actors[c].battle.as_mut()
        {
            if let Some(slot) = slot {
                battle.brain.mark_script_attack(slot);
            }
            battle.brain.attack_reached_player(slot, atkp);
        }
        event(
            &mut *cx.log,
            serde_json::json!({"event":"carried_attack_reached","tick":tick,"actor":from,
                "atkp":atkp,"struck":struck,"as_object":lent.is_some()}),
        );
    }
    apply_pulls(rt, actors, &pulls, move_runner, world, log, tick);
}

/// Created moves' Last hit pulls on the room's enemy and the battle actors,
/// their releases, and where each live enemy now stands. [rewrite design]
fn apply_pulls(
    rt: &mut super::room_enemy::EnemyRuntime,
    actors: &mut [GalleryActor],
    pulls: &[super::move_runner::PullGoal],
    move_runner: &mut super::move_runner::Runner,
    world: &super::room_area::RoomWorld,
    log: &mut Option<std::fs::File>,
    tick: u64,
) {
    // Created moves' Last hit pulls draw the enemies they act on toward
    // their goals, the rest of the way over the ticks left (then held
    // there), stopped by the map's walls and kept above its floor; a window
    // that ended lets its enemies go as it says; and where every live enemy
    // stands is kept for the windows' next tick (the enemy last hit's too:
    // none once it is gone or defeated). [rewrite design]
    move_runner.last_hit_at = None;
    move_runner.held.clear();
    move_runner.enemies.clear();
    let releases = std::mem::take(&mut move_runner.releases);
    let last = move_runner.last_hit.map(|l| l.0);
    // The room's own enemy (`room_enemy::combat_tick` records it).
    let room = super::magic_room::ROOM_ENEMY;
    {
        let e = &mut rt.enemy;
        if rt.enabled && !e.gone && e.alive() {
            let mine: Vec<_> = pulls.iter().filter(|p| p.who == room).collect();
            let at = Vec3::from_array(e.position);
            let to = pulled(at, &mine, world);
            if to != at {
                e.position = to.to_array();
            }
            if let Some(g) = mine.first()
                && tick.is_multiple_of(4)
            {
                event(
                    log,
                    serde_json::json!({"event":"move_pull","tick":tick,"enemy":room,
                    "at":e.position,"goal":g.goal,"left":g.left}),
                );
            }
            for (_, how, facing) in releases.iter().filter(|r| r.0 == room) {
                let_go_shadow(e, *how, *facing, world);
                event(
                    log,
                    serde_json::json!({"event":"move_release","tick":tick,"enemy":room,
                    "how":format!("{how:?}"),"at":e.position}),
                );
            }
            move_runner.enemies.push((room, e.position));
            if last == Some(room) {
                move_runner.last_hit_at = Some(e.position);
            }
            if !mine.is_empty() {
                move_runner.held.push(room);
            }
        }
    }
    for actor in actors.iter_mut() {
        let id = actor.id;
        // Another player's game's: where it stands, though that game moves it.
        if let Some(fight) = actor.drawn_fight.as_ref()
            && fight.targetable
        {
            let p = actor.position.to_array();
            move_runner.enemies.push((id, p));
            if last == Some(id) {
                move_runner.last_hit_at = Some(p);
            }
            continue;
        }
        let Some(battle) = actor
            .battle
            .as_mut()
            .filter(|b| b.error.is_none() && b.brain.alive())
        else {
            continue;
        };
        let mine: Vec<_> = pulls.iter().filter(|p| p.who == id).collect();
        let at = Vec3::from_array(battle.brain.position());
        let to = pulled(at, &mine, world);
        if to != at {
            battle.brain.nudge((to - at).to_array());
        }
        for &(_, how, facing) in releases.iter().filter(|r| r.0 == id) {
            event(
                log,
                serde_json::json!({"event":"move_release","tick":tick,"enemy":id,
                "how":format!("{how:?}"),"at":battle.brain.position()}),
            );
            match &mut battle.brain {
                super::enemy_battle::Brain::Shadow(s) => let_go_shadow(s, how, facing, world),
                brain => {
                    // (Other kinds have no knock away the runner can start:
                    // a fling or knock down slides them along Sora's
                    // facing, walls stopping them.)
                    let at = Vec3::from_array(brain.position());
                    let by = match how {
                        data::creations::Release::LetGo => continue,
                        data::creations::Release::Drop => {
                            let floor = world.floor(at.x, at.z, at.y + 30.).unwrap_or(at.y);
                            Vec3::new(0., floor.min(at.y) - at.y, 0.)
                        }
                        data::creations::Release::Fling(speed) => {
                            Vec3::from_array(facing) * speed * 8.
                        }
                        data::creations::Release::KnockDown => Vec3::from_array(facing) * 120.,
                    };
                    let goal = super::move_runner::PullGoal {
                        who: id,
                        goal: (at + by).to_array(),
                        left: 1.,
                        near: 0.,
                    };
                    let to = pulled(at, &[&goal], world);
                    brain.nudge((to - at).to_array());
                }
            }
        }
        let p = battle.brain.position();
        move_runner.enemies.push((id, p));
        if last == Some(id) {
            move_runner.last_hit_at = Some(p);
        }
        if !mine.is_empty() {
            move_runner.held.push(id);
        }
    }
}

/// Where an enemy at `at` goes this tick under its Last hit pulls: toward
/// each goal the rest of the way over its ticks left (stopping `near` it),
/// its feet stopped by the map's walls and kept on or above the floor.
/// [rewrite design]
fn pulled(
    at: Vec3,
    pulls: &[&super::move_runner::PullGoal],
    world: &super::room_area::RoomWorld,
) -> Vec3 {
    let mut p = at;
    for g in pulls {
        let d = Vec3::from_array(g.goal) - p;
        let gap = d.length() - g.near;
        if gap > 0. {
            p += d.normalize_or_zero() * gap / g.left.max(1.);
        }
    }
    if p == at {
        return p;
    }
    let [x, z] = world.resolve_walls([p.x, p.z], 30., p.y + 10., p.y + 100.);
    p.x = x;
    p.z = z;
    if let Some(floor) = world.floor(p.x, p.z, p.y.max(at.y) + 60.) {
        p.y = p.y.max(floor);
    }
    p
}

/// A Shadow a Last hit window let go: dropped to the floor under it, or
/// knocked away by the game's own blow along Sora's facing (flung low at a
/// speed, or knocked down at its own blow's height and speed).
/// [rewrite design]
fn let_go_shadow(
    e: &mut player::shadow::Shadow,
    how: data::creations::Release,
    facing: [f32; 3],
    world: &super::room_area::RoomWorld,
) {
    use data::creations::Release;
    let blow = |knockback: [i16; 2]| player::combat::AttackParams {
        reaction: 4,
        knockback,
        ..Default::default()
    };
    match how {
        Release::LetGo => {}
        Release::Drop => {
            let [x, y, z] = e.position;
            if let Some(floor) = world.floor(x, z, y + 30.) {
                e.position[1] = floor.min(y);
            }
        }
        Release::Fling(speed) => {
            // (Thrown low: a little up, so it flies before it lands.)
            let _ = e.take_damage(0, facing, false, &blow([4, speed.round() as i16]), true);
        }
        Release::KnockDown => {
            let _ = e.take_damage(0, facing, false, &blow([0, 0]), true);
        }
    }
}

/// What a volume of Sora's side measures its hit direction from
/// (combat::strike_direction). A spell's and a member's spell are
/// `YS::ATTACK_MAGIC`: its movement or its centre (`centre`, +0xe4). The
/// others are motion windows (`YS::ATTACK_OBJ`) of the object that plays
/// them: the Keyblade, the member, else Sora; an ATKP row of team 1 measures
/// from Sora instead (FUN_1403cf830).
fn volume_strike(v: &Volume, centre: Vec3, team: u8, sora_at: Vec3) -> combat::StrikeFrom {
    if v.magic.is_some() || v.swept {
        return combat::StrikeFrom::Magic {
            line: false,
            motion: v.moving.map(|m| m.to_array()),
            centre: centre.to_array(),
        };
    }
    let owner = v.origin.unwrap_or(sora_at);
    let source = if combat::strike_from_player(team) {
        sora_at
    } else {
        owner
    };
    combat::StrikeFrom::Object {
        source: Some(source.to_array()),
        owner: owner.to_array(),
    }
}

/// FUN_1403d12c0's sound and FUN_1403d1b40's spark for an enemy attack on
/// Sora's hit shape (a sphere, so height = radius), from the attacker's own
/// container (`object`). `(context, weakness)`: FUN_1403d1730's context and
/// Sora's resists; a zero resist (FUN_1403ce740) plays no sound and starts
/// 00effect element 0x12.
pub(super) fn sora_hit_feedback(
    row: Spark,
    object: u32,
    (claw_at, body_at, body_radius): (Vec3, Vec3, f32),
    direction: Vec3,
    (context, weakness): (u64, [i32; 7]),
    (sound_at, sora_at): (&mut super::PlacedSounds, [f32; 3]),
    effect_queue: &mut Vec<EffectRequest>,
) {
    let gate = super::enemy_battle::HitGate {
        weakness,
        ..super::enemy_battle::HitGate::OPEN
    };
    let zero = gate.zero(row.element);
    // At the struck target, Sora (FUN_1403dadf0) [I: an enemy attacker
    // is not of the PARTY or WEAPON class].
    if !zero && row.hit_sound >= 0 {
        sound_at.push((row.hit_sound as u32, "sora_hit", sora_at));
    }
    if row.hit_effect == 0 {
        return;
    }
    let contact = HitPlace {
        centre: claw_at,
        target_centre: body_at,
        radius: body_radius,
        height: body_radius,
        direction,
    }
    .contact();
    effect_queue.push(if zero {
        EffectRequest::Hit {
            effect: row.hit_effect,
            random: row.hit_effect_random,
            contact,
            direction,
            container: HitContainer::Weapon,
            context,
            zero: true,
        }
    } else {
        EffectRequest::EnemyHit {
            object,
            effect: row.hit_effect,
            random: row.hit_effect_random,
            contact,
            direction,
            victim: super::HitVictim::Sora,
            context,
        }
    });
}

/// What of an ATKP row the hit's sound and spark on Sora read.
#[derive(Clone, Copy, Debug)]
pub(super) struct Spark {
    pub element: u8,
    pub hit_sound: i32,
    pub hit_effect: u8,
    pub hit_effect_random: u8,
}

impl Spark {
    pub fn of(row: &battle_tables::Attack) -> Spark {
        Spark {
            element: row.element,
            hit_sound: row.hit_sound,
            hit_effect: row.hit_effect,
            hit_effect_random: row.hit_effect_random,
        }
    }
}

/// An object id no effect container or sound bank is loaded for.
const UNTRACKED_OBJECT: u32 = u32::MAX;

/// Where a volume met a target shape: the volume sphere's centre, the
/// shape's centre, radius and half height, and the hit direction.
struct HitPlace {
    centre: Vec3,
    target_centre: Vec3,
    radius: f32,
    height: f32,
    direction: Vec3,
}

impl HitPlace {
    /// FUN_1403d1b40's contact point (DAT_14074c0d8): the offset from the
    /// shape's centre, its height clamped to ±h, carried out horizontally
    /// to the shape's surface at that height (r·sqrt(1 − (y/h)²)).
    fn contact(&self) -> Vec3 {
        let delta = self.centre - self.target_centre;
        let y = delta.y.clamp(-self.height, self.height);
        let across = Vec3::new(delta.x, 0., delta.z).normalize_or_zero()
            * self.radius
            * (1. - (y / self.height).powi(2)).max(0.).sqrt();
        self.target_centre + across + Vec3::Y * y
    }
}

/// What the victim and the record made of the hit ([`super::enemy_battle::HitGate`]).
struct HitFlags {
    /// FUN_1403d1730's category context (1 or 4).
    context: u64,
    /// FUN_1403ce740's flag bit 2.
    zero: bool,
    /// The victim allows its damage effect (+0x120 bit 9 clear).
    damage_effect: bool,
}

/// ATTACK+0x28 for a volume of Sora's side (FUN_1403cf830): the limit's
/// container for an ATKP row with flags bit 1, else the object that plays
/// the window's motion (the Keyblade, the second Keyblade or Sora).
fn container_of(v: &Volume, row: &battle_tables::Attack) -> HitContainer {
    if row.flags & 2 != 0
        && let Some(p) = &v.container
    {
        return HitContainer::Pax(p.clone());
    }
    match (v.member.is_none() && v.magic.is_none(), (v.key >> 5) & 3) {
        (true, 2) => HitContainer::Own,
        (true, 1) => HitContainer::Second,
        _ => HitContainer::Weapon,
    }
}

/// The feedback of a volume of Sora's side meeting a battle enemy's shape,
/// counted or not: the ATKP hit sound (FUN_1403d12c0), the victim's own
/// sound (FUN_140410d60), the hit spark and the victim's damage effect
/// (FUN_1403d1b40). A zero-damage hit plays neither sound and starts
/// 00effect element 0x12 in place of the spark.
#[allow(clippy::too_many_arguments)]
fn hit_feedback(
    v: &Volume,
    row: &battle_tables::Attack,
    place: HitPlace,
    flags: HitFlags,
    (object, victim_key): (u32, u64),
    (aid, tick): (u8, u64),
    magic: &mut Option<magic_room::MagicRt>,
    (sound_at, target_at, weapon): (
        &mut super::PlacedSounds,
        [f32; 3],
        Option<super::SoundWeapon>,
    ),
    effect_queue: &mut Vec<EffectRequest>,
    fx_calls: &mut Vec<super::spell_fx::Call>,
) {
    if !flags.zero {
        // At the struck object's origin, a 500xxx id at the weapon
        // (FUN_1403dadf0).
        if row.hit_sound >= 0 {
            let (id, at) = super::object_sound(row.hit_sound as u32, target_at, weapon);
            sound_at.push((id, "hit", at));
        }
        effect_queue.push(EffectRequest::VictimSound {
            object,
            reaction: row.reaction,
            key: victim_key,
        });
    }
    let contact = place.contact();
    if row.hit_effect != 0 {
        // A spell's spark comes from the spell's own PAX, a member's
        // spell's from the member's.
        let spell = if flags.zero {
            None
        } else {
            v.magic
                .and_then(|key| {
                    magic.as_mut().and_then(|m| {
                        magic_room::spark(
                            m,
                            key,
                            row.hit_effect,
                            contact.to_array(),
                            place.direction.to_array(),
                            flags.context,
                        )
                    })
                })
                .or_else(|| {
                    v.pax.as_ref().and_then(|p| {
                        party_room::spell_spark(
                            p,
                            row.hit_effect,
                            contact.to_array(),
                            place.direction.to_array(),
                            1 << 62 | tick << 8 | u64::from(aid),
                            flags.context,
                        )
                    })
                })
        };
        match spell {
            Some(calls) => fx_calls.extend(calls),
            None => effect_queue.push(EffectRequest::Hit {
                effect: row.hit_effect,
                random: row.hit_effect_random,
                contact,
                direction: place.direction,
                container: container_of(v, row),
                context: flags.context,
                zero: flags.zero,
            }),
        }
    }
    if !flags.zero && flags.damage_effect && row.damage_effect != 0 {
        effect_queue.push(EffectRequest::Damage {
            object,
            effect: row.damage_effect,
            at: contact,
        });
    }
}

/// Destroy expired owned attacks at the end of this field update. Native
/// destruction clears their seen bit on every actor before freeing the ID.
pub fn retire(game: &mut Game, actors: &mut [GalleryActor], tick: u64) {
    let Some(rt) = game.enemy.as_mut() else {
        return;
    };
    let mut expired = Vec::new();
    rt.instance_ids.retain(|key, (id, _)| {
        let keep = rt.instance_seen.get(key) == Some(&tick);
        if !keep {
            expired.push(*id)
        }
        keep
    });
    rt.instance_seen.retain(|_, seen| *seen == tick);
    let live_instances = &rt.instance_ids;
    rt.previous
        .retain(|(key, _), _| live_instances.contains_key(key));
    rt.claw_previous
        .retain(|(key, _), _| live_instances.contains_key(key));
    let mut live = rt
        .instance_ids
        .values()
        .map(|(id, _)| *id)
        .collect::<Vec<_>>();
    for actor in actors.iter_mut() {
        let Some(battle) = actor.battle.as_mut() else {
            continue;
        };
        let serial = battle.brain.serial();
        let valid = battle.brain.alive()
            && serial == battle.serial
            && battle.error.is_none()
            && actor.error.is_none();
        // A continuing window holds the id of the one it continues.
        let keys = super::enemy_combat::hit_keys(&battle.windows);
        battle
            .contacts
            .incoming_ids
            .retain(|(started, window), (id, _)| {
                let keep = valid
                    && *started == serial
                    && battle
                        .windows
                        .iter()
                        .zip(&keys)
                        .any(|(w, k)| k == window && w.active(battle.frame));
                if !keep {
                    expired.push(*id)
                }
                keep
            });
        // A script attack's id lives as long as its object (destruction
        // clears its seen bit, so its Interval re-hits run on the record).
        let objects: Vec<usize> = battle
            .brain
            .script_attacks()
            .iter()
            .map(|a| SCRIPT_WINDOW + a.serial as usize)
            .collect();
        let alive = battle.brain.alive() && battle.error.is_none() && actor.error.is_none();
        battle.contacts.script_ids.retain(|window, (id, _)| {
            let keep = alive && objects.contains(window);
            if !keep {
                expired.push(*id)
            }
            keep
        });
        let scripts = &battle.contacts.script_ids;
        battle.contacts.met.retain(|w, _| scripts.contains_key(w));
        live.extend(battle.contacts.incoming_ids.values().map(|(id, _)| *id));
        live.extend(battle.contacts.script_ids.values().map(|(id, _)| *id));
        let ids = &battle.contacts.incoming_ids;
        battle
            .contacts
            .previous
            .retain(|(serial, window, _), _| ids.contains_key(&(*serial, *window)));
    }
    // This also retires IDs owned by an actor removed through the debug menu.
    expired.extend(rt.ids.live_ids().filter(|id| !live.contains(id)));
    expired.sort_unstable();
    expired.dedup();
    for id in expired {
        rt.enemy.record.clear_seen(id);
        game.sora.vitals.record.clear_seen(id);
        for r in &mut game.rivals {
            r.fighter.vitals.record.clear_seen(id);
        }
        for m in &mut game.party {
            m.record.clear_seen(id);
        }
        for actor in actors.iter_mut() {
            if let Some(fight) = actor.drawn_fight.as_mut() {
                fight.record.clear_seen(id);
                for m in &mut fight.made {
                    m.record.clear_seen(id);
                }
            }
            if let Some(battle) = actor.battle.as_mut() {
                for met in battle.contacts.met.values_mut() {
                    met.retain(|&m| m != id);
                }
                battle.brain.record_mut().clear_seen(id);
                if let super::enemy_battle::Brain::Script(a) = &mut battle.brain {
                    a.clear_made_seen(id);
                }
            }
        }
        rt.ids.release(id);
        super::shared_fight::retired(id);
    }
}

fn clashes(
    guard: &battle_tables::Attack,
    attack: &battle_tables::Attack,
    sora_facing: Vec3,
    enemy_facing: Vec3,
    toward: Vec3,
) -> bool {
    let pair = (guard.kind.min(attack.kind), guard.kind.max(attack.kind));
    let cone = |row: &battle_tables::Attack, facing: Vec3, delta: Vec3| {
        row.reflect_range == 0
            || delta
                .dot(Quat::from_rotation_y((row.reflect_angle as f32 * 2.).to_radians()) * facing)
                < -(row.reflect_range as f32).to_radians().cos()
    };
    matches!(pair, (0, 0) | (0, 2) | (0, 3) | (1, 3))
        && cone(guard, sora_facing, toward)
        && cone(attack, enemy_facing, -toward)
}

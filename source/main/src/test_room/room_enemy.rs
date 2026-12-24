//! The room's own enemy (the Shadow and its kin): clips, runtime state,
//! loading, and the combat tick between Sora and enemies.

use super::clip_poses::{ClipPoses, clip_for};
use super::fighter::Fighter;
use super::room_area::RoomFloor;
use super::room_config::EnemyConfig;
use super::room_effects::{EffectRequest, HitContainer, HitVictim};
use super::room_input::AUTOPLAY_BLOWS;
use super::room_load::{bar_entry, bar_entry_typed, ensure_attack_rows, params_of, read_archive};
use super::room_sound::{SoundWeapon, object_sound, slot_sound, sound_triggers};
use super::room_state::Game;
use super::screen_compose::ActiveVolume;
use super::{
    actor_push, character_kit, level_growth, magic_room, magic_tour, motion_sound, party_room,
    summon,
};
use bevy::prelude::*;
use data::probe_source::ProbeSource;
use data::{model_inspection, motion, object_collision};
use player::shadow::{ScriptRandom, Shadow};
use player::{abilities, combat, shadow};
use std::collections::HashMap;
use std::path::Path;

/// One enemy clip: skinned positions, HIT-bone matrices and root
/// translation per tick, plus its loop start.
pub struct EnemyClip {
    pub frames: Vec<Vec<Vec3>>,
    pub bones: Vec<HashMap<usize, Mat4>>,
    /// Every bone's matrix each frame (root removed), kept only when a
    /// mod gives the enemy a look of its own (`user_look`).
    pub look: Vec<Vec<[f32; 16]>>,
    pub root: Vec<Vec3>,
    pub loop_start: u32,
    /// Attack windows (range trigger 10): start, end, ATKP id, group.
    pub windows: Vec<(u32, u32, u16, u8)>,
    /// Frame trigger 8 sounds: (tick, sound id).
    pub sounds: Vec<(u32, u32)>,
}

pub struct EnemyClips(pub HashMap<usize, EnemyClip>);

impl shadow::Clips for EnemyClips {
    fn length(&self, slot: usize) -> u32 {
        self.0.get(&slot).map_or(1, |c| c.frames.len() as u32)
    }
    fn loop_start(&self, slot: usize) -> u32 {
        self.0.get(&slot).map_or(0, |c| c.loop_start)
    }
    fn root(&self, slot: usize, tick: u32) -> [f32; 3] {
        self.0
            .get(&slot)
            .and_then(|c| c.root.get(tick as usize))
            .map_or([0.; 3], |r| r.to_array())
    }
}

/// Live enemy state for the session.
pub struct EnemyRuntime {
    pub sora_target_radius: f32,
    pub enabled: bool,
    pub battle_level: u16,
    pub clips: EnemyClips,
    pub body: Vec<(usize, Vec3, f32, bool)>,
    pub targets: Vec<(usize, Vec3, f32, f32)>,
    /// Each hand's Keyblade attack spheres by collision group: offset,
    /// radius.
    pub blade: [character_kit::Blade; 2],
    /// Every ATKP step row by (id, sub-table); FUN_1403eb230 picks one per
    /// hit count. Spell rows are added when a spell first hits.
    pub steps: HashMap<(u16, u8), Vec<data::battle_tables::Attack>>,
    /// The ATKP table, for spell rows by sub-table.
    pub atkp: Vec<u8>,
    pub enemy: Shadow,
    pub rng: ScriptRandom,
    pub claws: HashMap<u8, Vec<(usize, Vec3, f32)>>,
    pub shadow_attacker: combat::AttackerStats,
    pub sora_body: Vec<(usize, Vec3, f32, bool)>,
    /// Summed TARGET radii for aerial hops (FUN_1403d7520).
    pub target_reach: f32,
    /// Attack ids and combo groups of live attack instances.
    pub ids: combat::AttackIds,
    pub instance_ids: HashMap<u64, (u8, i32)>,
    pub instance_seen: HashMap<u64, u64>,
    pub next_group: i32,
    pub difficulty: combat::Difficulty,
    pub claw_previous: HashMap<(u64, usize), Vec3>,
    /// The kill's EXP inputs, przt record and Sora's LVUP rows.
    pub exp_rule: (u16, u16),
    pub prize: data::battle_tables::Prize,
    pub sora_levels: Vec<data::battle_tables::PlayerLevel>,
    /// Sora's EXP, munny, the prizes in the world, and whether the enemy
    /// was dead last tick (his level is `Game::sora.vitals`).
    pub exp_total: u32,
    /// The total the party's records were last brought up to and the bonus
    /// rows waiting for them (`party_growth`).
    pub party_exp: u32,
    pub party_bonuses: Vec<data::battle_tables::Bonus>,
    pub munny: u32,
    pub orbs: Vec<player::enemy_prizes::Orb>,
    /// Treasure boxes of dropped items waiting on the ground.
    pub drops: Vec<player::enemy_prizes::ItemDrop>,
    pub next_drop: u32,
    pub was_dead: bool,
    /// Ability items learned by level-ups, waiting for the camp.
    pub learned: Vec<u16>,
    /// Status numbers changed (level-up): the camp refreshes them.
    pub numbers_dirty: bool,
    /// Level-up and bonus panels waiting for the HUD, whether the level-up
    /// effect is due, and the bonus levels taken.
    pub panels: Vec<level_growth::Panel>,
    pub level_effect: bool,
    /// Ticks left of the heal effect on Sora (FUN_1403d7bd0: +0xd40).
    pub heal_ticks: f32,
    pub bonus_taken: Vec<u8>,
    /// Kills that open an EXP popup: (scene point, EXP, EXP Sora still
    /// needs), and the munny of each prize picked up, for the HUD.
    pub exp_popups: Vec<(Vec3, u32, u32)>,
    pub munny_pickups: Vec<u32>,
    /// Last frame's attack sphere centres by (window instance, sphere).
    pub previous: HashMap<(u64, usize), Vec3>,
    pub indices: Vec<Vec<u32>>,
    /// ATKP HitSound by id (Keyblade, then claws).
    pub hit_sounds: HashMap<u16, i32>,
    /// ATKP hit effect and its random count by id (Keyblade).
    pub hit_effects: HashMap<u16, (u8, u8)>,
    /// Full ATKP rows (Keyblade, guard and claws) for the clash rules.
    pub rows: HashMap<u16, data::battle_tables::Attack>,
    /// Motion serial and tick already scanned for sound triggers.
    pub sound_tick: Option<(u32, u32)>,
    /// The claw spheres of this tick, for the party members' hit tests
    /// (party_room): the Shadow's attack windows swept from last tick.
    pub claws_now: Vec<party_room::ClawSample>,
    /// Code mods' enemy-side volumes of this tick, for the party members
    /// (`enemy_attack_sphere`, host API 1.15), each with its attacker's
    /// numbers. [rewrite design: the original has no mods]
    pub mod_claws: Vec<(party_room::ClawSample, combat::AttackerStats)>,
    /// Enemies a code mod keeps from harm (`enemy_invulnerable`, host API
    /// 1.16). [rewrite design]
    pub mod_untouchable: Vec<u64>,
    /// The last player-side attacker of the Shadow (obj+0xd40,
    /// FUN_140411300): the revenge target.
    pub last_attacker: party_room::Attacker,
    /// Hits that landed on it (Sora's, the members', a limit scene's): a
    /// party limit's combo counter counts them.
    pub hits_landed: u32,
    /// Body shapes and objentry weight (+0x50): Sora and it push each
    /// other apart (FUN_14040ad70).
    pub obj_shapes: Vec<object_collision::Entry>,
    pub weight: f32,
}

/// A placeholder for a spell's hit volume: the spell effects (the `.mag`
/// PAX containers) are not drawn yet, so each live ATTACK_MAGIC volume shows
/// as a translucent shape tinted by its element.
#[derive(Component)]
pub struct SpellVolume(pub usize);

/// Tints by ATKP id: fire, blizzard, thunder, cure, magnet, reflect.
pub fn spell_tint(atkp: u16) -> [f32; 4] {
    match atkp {
        502 => [1., 0.45, 0.1, 0.35],
        248 => [0.5, 0.85, 1., 0.45],
        249..=251 => [1., 0.95, 0.3, 0.35],
        708 | 709 => [0.3, 1., 0.5, 0.35],
        658 | 976 | 1440 => [0.7, 0.4, 1., 0.3],
        573 | 1247 => [0.9, 0.9, 1., 0.3],
        574..=578 | 667..=669 => [0.9, 0.5, 1., 0.4],
        _ => [1., 1., 1., 0.3],
    }
}

#[derive(Component)]
pub struct EnemyRoot;

#[derive(Component)]
pub struct EnemyPart(pub usize);

pub struct EnemySource {
    pub sora_target_radius: f32,
    pub battle_level: u16,
    pub model: model_inspection::InspectionModel,
    pub clips: EnemyClips,
    /// HIT spheres: bone, offset, radius, high-flinch argument.
    pub body: Vec<(usize, Vec3, f32, bool)>,
    /// TARGET shapes (type 3, enabled): bone, offset, radius, height.
    pub targets: Vec<(usize, Vec3, f32, f32)>,
    /// Keyblade attack spheres by collision group: offset, radius.
    pub blade: HashMap<u8, Vec<(Vec3, f32)>>,
    pub steps: HashMap<(u16, u8), Vec<data::battle_tables::Attack>>,
    pub atkp: Vec<u8>,
    pub difficulty: combat::Difficulty,
    pub sora: combat::AttackerStats,
    pub stats: combat::TargetStats,
    pub offset: Vec3,
    pub claws: HashMap<u8, Vec<(usize, Vec3, f32)>>,
    pub shadow_attacker: combat::AttackerStats,
    pub sora_target: combat::TargetStats,
    pub sora_body: Vec<(usize, Vec3, f32, bool)>,
    /// Summed TARGET radii for aerial hops (FUN_1403d7520).
    pub target_reach: f32,
    pub hit_sounds: HashMap<u16, i32>,
    pub hit_effects: HashMap<u16, (u8, u8)>,
    pub rows: HashMap<u16, data::battle_tables::Attack>,
    /// The kill's EXP (enmp +0x56 x the level row's EXP) and the przt
    /// record its death scatters.
    pub exp: (u16, u16),
    pub prize: data::battle_tables::Prize,
    /// Sora's LVUP rows, levels 1..=99.
    pub sora_levels: Vec<data::battle_tables::PlayerLevel>,
    /// Body shapes (kind 1, groups on by default; FUN_14040ad70).
    pub obj_shapes: Vec<object_collision::Entry>,
}

/// Shadow (or another enemy) for the test room: model, direct-slot clips,
/// HIT spheres, the Keyblade's attack spheres and the ATKP/ENMP/LVPM/LVUP
/// rows the damage routine reads.
pub fn load_enemy(
    source: &ProbeSource,
    base: &Path,
    config: &EnemyConfig,
    battle: &[u8],
    clip_poses: &[ClipPoses],
    sora_body: Vec<(usize, Vec3, f32, bool)>,
    sora_target_radius: f32,
) -> Result<EnemySource, Box<dyn std::error::Error>> {
    use data::battle_tables;
    super::enemy_combat::keep_stop_table(battle);
    let mut models =
        model_inspection::read_selected_models(source, &base.join(&config.model_selection))?;
    if models.is_empty() {
        return Err("the enemy's archive holds no model".into());
    }
    let mut model = models.remove(0);
    model.merge_parts_by_texture();
    let collision_archive = read_archive(source, &config.model)?;
    let collision_bytes = bar_entry_typed(&collision_archive, 23)?;
    let collision = object_collision::read(collision_bytes)?;
    let groups = object_collision::default_groups(collision_bytes)?;
    let obj_shapes: Vec<_> = collision
        .iter()
        .filter(|c| c.kind == 1 && groups >> (c.group & 31) & 1 != 0)
        .copied()
        .collect();
    // FUN_1403d7520: Sora's TARGET radius plus the target's own shape
    // radius (FUN_1403be0f0) [I: the enemy's TARGET entry].
    let target_reach = sora_target_radius
        + collision
            .iter()
            .find(|c| c.kind == object_collision::TARGET)
            .map_or(0., |c| c.radius as f32);
    let mut claws: HashMap<u8, Vec<(usize, Vec3, f32)>> = HashMap::new();
    for e in collision
        .iter()
        .filter(|e| e.kind == object_collision::ATTACK && e.bone >= 0)
    {
        claws.entry(e.group).or_default().push((
            e.bone as usize,
            Vec3::new(
                e.position[0] as f32,
                e.position[1] as f32,
                e.position[2] as f32,
            ),
            e.radius as f32,
        ));
    }
    let body: Vec<_> = collision
        .iter()
        .filter(|e| e.kind == object_collision::HIT && e.group == 0 && e.bone >= 0)
        .map(|e| {
            (
                e.bone as usize,
                Vec3::new(
                    e.position[0] as f32,
                    e.position[1] as f32,
                    e.position[2] as f32,
                ),
                e.radius as f32,
                matches!(e.argument, 0 | 2 | 3 | 4 | 5),
            )
        })
        .collect();
    // TARGET entries on bones: what the attack chooser and the automatic
    // target measure (FUN_1403bdac0 / FUN_1403be4b0).
    let targets: Vec<_> = collision
        .iter()
        .filter(|e| e.kind == object_collision::TARGET && e.bone >= 0)
        .map(|e| {
            (
                e.bone as usize,
                Vec3::new(
                    e.position[0] as f32,
                    e.position[1] as f32,
                    e.position[2] as f32,
                ),
                e.radius as f32,
                e.height as f32,
            )
        })
        .collect();
    let weapon_collision = object_collision::read(bar_entry_typed(
        &read_archive(source, &config.weapon_model)?,
        23,
    )?)?;
    let mut blade: HashMap<u8, Vec<(Vec3, f32)>> = HashMap::new();
    for e in weapon_collision
        .iter()
        .filter(|e| e.kind == object_collision::ATTACK && e.bone == 2)
    {
        blade.entry(e.group).or_default().push((
            Vec3::new(
                e.position[0] as f32,
                e.position[1] as f32,
                e.position[2] as f32,
            ),
            e.radius as f32,
        ));
    }
    let slots = shadow::motion::ALL;
    let selected = motion::read_slots(
        source,
        &config.motion_set.index,
        config.motion_set.ordinal,
        config.motion_set.name_hash,
        &slots,
    )?;
    let mut clips = HashMap::new();
    // A mod's own look for the Shadow keeps every bone of each frame.
    // (Row 34 is the Shadow, M_EX020.)
    let look = config.enmp_id == 34 && crate::mods::look("M_EX020").is_some();
    if look
        && let Ok(rest) = model
            .skinning
            .bind_pose(data::model_pose::PoseProfile::Legacy)
    {
        super::user_look::set_rest(
            rest.matrix_bits
                .iter()
                .map(|m| m.map(f32::from_bits))
                .collect(),
        );
    }
    for sel in &selected {
        let (clip, key_start) = clip_for(sel)?;
        let mut frames = Vec::new();
        let mut bones = Vec::new();
        let mut look_bones = Vec::new();
        let mut root = Vec::new();
        let windows: Vec<(u32, u32, u16, u8)> = sel
            .triggers
            .iter()
            .flat_map(|t| &t.records.ranges)
            .filter(|r| r.trigger == 10 && r.parameters.len() >= 2)
            .map(|r| {
                (
                    r.start_frame.max(0) as u32,
                    if r.end_frame < 0 {
                        clip.end
                    } else {
                        r.end_frame as u32
                    },
                    r.parameters[0] as u16,
                    r.parameters[1] as u8,
                )
            })
            .collect();
        // The bones of the HIT shapes, the claws and the TARGET shapes (the
        // lock-on and the party's spells read the last).
        let mut bone_list: Vec<usize> = body
            .iter()
            .map(|b| b.0)
            .chain(claws.values().flatten().map(|c| c.0))
            .chain(targets.iter().map(|t| t.0))
            .collect();
        bone_list.sort_unstable();
        bone_list.dedup();
        for offset in 0..=clip.end {
            let (pose, evaluated) = model
                .skinning
                .sample_evaluated(&sel.motion, (key_start + offset) as f32)?;
            let r = Vec3::from_array(evaluated.root_translation);
            root.push(r);
            frames.push(
                pose.position_bits
                    .iter()
                    .map(|p| Vec3::from_array(p.map(f32::from_bits)) - r)
                    .collect(),
            );
            if look {
                look_bones.push(
                    pose.matrix_bits
                        .iter()
                        .map(|m| {
                            let mut m = m.map(f32::from_bits);
                            m[12] -= r.x;
                            m[13] -= r.y;
                            m[14] -= r.z;
                            m
                        })
                        .collect(),
                );
            }
            bones.push(
                bone_list
                    .iter()
                    .filter_map(|&b| {
                        let m = pose.matrix_bits.get(b)?;
                        let mut m = Mat4::from_cols_array(&m.map(f32::from_bits));
                        m.w_axis -= r.extend(0.);
                        Some((b, m))
                    })
                    .collect(),
            );
        }
        clips.insert(
            sel.slot,
            EnemyClip {
                frames,
                bones,
                look: look_bones,
                root,
                loop_start: clip.loop_start,
                windows,
                sounds: sound_triggers(sel, -1),
            },
        );
    }
    let atkp = bar_entry(battle, b"atkp")?;
    let mut steps = HashMap::new();
    let mut hit_sounds = HashMap::new();
    let mut hit_effects = HashMap::new();
    let mut rows = HashMap::new();
    for (_, _, id, _) in clip_poses.iter().flat_map(|c| &c.hits) {
        let all = battle_tables::attack_steps(atkp, *id)?;
        let a = all[0];
        steps.insert((*id, 0), all);
        rows.insert(*id, a);
        hit_sounds.insert(*id, a.hit_sound);
        hit_effects.insert(*id, (a.hit_effect, a.hit_effect_random));
    }
    for (_, _, id, _) in clips.values().flat_map(|c: &EnemyClip| &c.windows) {
        let all = battle_tables::attack_steps(atkp, *id)?;
        let a = all[0];
        steps.insert((*id, 0), all);
        hit_sounds.insert(*id, a.hit_sound);
        rows.insert(*id, a);
    }
    let enemy = battle_tables::enemy(
        bar_entry(battle, b"enmp")?,
        crate::mods::enemy_stand_in(config.enmp_id),
    )?;
    let level = if enemy.level == 0 {
        config.battle_level
    } else {
        enemy.level
    };
    let row = battle_tables::enemy_level(bar_entry(battle, b"lvpm")?, level)?;
    let stats = combat::TargetStats::enemy(
        enemy.hp_percent,
        enemy.damage_cap,
        enemy.damage_min,
        enemy.weakness,
        row.hp,
        row.defense,
    );
    // Sora at level 1: LVUP row + PLRP (id 0, char 1, Str byte 6); the
    // equipment's stat rows are added by `Game::refresh_gear`.
    let lv = battle_tables::player_level(bar_entry(battle, b"lvup")?, 1, 1)?;
    let plrp = bar_entry(battle, b"plrp")?;
    let plrp_str = plrp.get(8 + 6).copied().unwrap_or(0) as i32;
    let plrp_mag = plrp.get(8 + 7).copied().unwrap_or(0) as i32;
    let sora = combat::AttackerStats {
        strength: lv.strength as i32 + plrp_str,
        magic: lv.magic as i32 + plrp_mag,
        max: 99999,
        min: 1,
        ..combat::AttackerStats::default()
    };
    // Enemy as attacker: LVPM Str with its max/min clamps; Sora as target:
    // LVUP + PLRP defence, player clamps 99999/1, weaknesses 100.
    let shadow_attacker = combat::AttackerStats {
        strength: row.strength as i32,
        magic: row.strength as i32,
        max: row.max_strength as i32,
        min: row.min_strength as i32,
        ..combat::AttackerStats::default()
    };
    let plrp_hp = plrp.get(8 + 3).copied().unwrap_or(20) as i32;
    let plrp_def = plrp.get(8 + 8).copied().unwrap_or(0) as i32;
    let sora_target = combat::TargetStats {
        max_hp: plrp_hp,
        defense: lv.defense as i32 + plrp_def,
        cap: 99999,
        min: 1,
        weakness: [100; 7],
    };
    // The Shadow's AI dead act scatters przt 2 (ai-01); enmp +0x58 is 0.
    let prize_id = if enemy.prize != 0 { enemy.prize } else { 2 };
    let prize = battle_tables::prize(bar_entry(battle, b"przt")?, prize_id)?;
    let lvup_all = bar_entry(battle, b"lvup")?;
    let sora_levels = (1..=99)
        .map(|l| battle_tables::player_level(lvup_all, 1, l))
        .collect::<Result<Vec<_>, _>>()?;
    Ok(EnemySource {
        sora_target_radius,
        battle_level: config.battle_level,
        exp: (enemy.exp, row.exp),
        prize,
        sora_levels,
        model,
        clips: EnemyClips(clips),
        body,
        targets,
        blade,
        steps,
        atkp: atkp.to_vec(),
        difficulty: match config.difficulty {
            0 => combat::Difficulty::Beginner,
            2 => combat::Difficulty::Proud,
            3 => combat::Difficulty::Critical,
            _ => combat::Difficulty::Standard,
        },
        sora,
        stats,
        offset: Vec3::from_array(config.offset),
        claws,
        shadow_attacker,
        sora_target,
        sora_body,
        target_reach,
        hit_sounds,
        hit_effects,
        rows,
        obj_shapes,
    })
}

/// One tick of the Keyblade's attack windows against the enemy, then the
/// enemy's own tick. Attack spheres: weapon bone 2 entries of the window's
/// collision group, placed through Sora's hand and swept from last frame;
/// target spheres: the enemy's HIT entries on its animated bones.
/// The enemy's TARGET shapes this tick, in simulation space.
pub fn enemy_targets(rt: &EnemyRuntime) -> Vec<player::ptya::Target> {
    if !rt.enabled {
        return Vec::new();
    }
    let e = &rt.enemy;
    let turn = Quat::from_rotation_y(e.yaw);
    let at = Vec3::from_array(e.position);
    let Some(ec) = rt.clips.0.get(&e.motion) else {
        return Vec::new();
    };
    let Some(bones) = ec
        .bones
        .get((e.motion_tick as usize).min(ec.bones.len().saturating_sub(1)))
    else {
        return Vec::new();
    };
    rt.targets
        .iter()
        .filter_map(|&(b, offset, radius, height)| {
            let m = bones.get(&b)?;
            Some(player::ptya::Target {
                centre: (at + turn * m.transform_point3(offset)).to_array(),
                radius,
                height,
            })
        })
        .collect()
}

/// What the steps of `combat_tick` read of this tick and leave unchanged.
#[derive(Clone, Copy)]
struct CombatView<'a> {
    tick: u64,
    sora_at: Vec3,
    sora_turn: Quat,
    enemy_at: Vec3,
    enemy_turn: Quat,
    /// Sora's motion frame and his clip's poses.
    frame: usize,
    cp: &'a ClipPoses,
    /// The Shadow takes hits this tick.
    targetable: bool,
    /// The Shadow's HIT spheres: centre, radius, high.
    body: &'a [(Vec3, f32, bool)],
    /// Each Keyblade slot's place, where a weapon-bank hit sound plays.
    blades: &'a [Option<SoundWeapon>; 2],
}

/// A live guard sphere: centre, radius, ATKP, its spell volume's key.
type Guard = (Vec3, f32, u16, Option<u64>);
/// The first volume to reach the Shadow this tick.
type WeaponHit = (
    u64,
    u16,
    u8,
    bool,
    (Vec3, Vec3, f32),
    Option<Vec3>,
    Option<u64>,
);
/// A Shadow claw that reached Sora.
type SoraHit = (u64, u16, bool, (Vec3, Vec3, f32));
/// A Shadow claw against one of Sora's guards.
type Clash = (u64, u16, u16, Vec3, Vec3, f32, Option<u64>);

/// Whose attack reached Sora: the room's Shadow, or a code mod's volume
/// (`enemy_attack_sphere`, host API 1.15).
#[derive(Clone, Copy)]
struct ClawOwner {
    /// Where the attack comes from: the hit throws Sora away from it.
    at: Vec3,
    stats: combat::AttackerStats,
    /// The attacker as the mods' hit events name it.
    who: i32,
    /// The Shadow itself: a guarded claw turns it away.
    shadow: bool,
}

/// Instance keys of the mods' enemy-side volumes: this tag, the mod's
/// slot, then the mod's own key.
const MOD_CLAW: u64 = 3 << 62;

/// The attack windows this frame (both Keyblade slots, Sora's own shapes,
/// a created move's volumes) against the Shadow's HIT spheres. Gives the
/// first hit and the live guard spheres.
fn weapon_volumes(
    view: &CombatView<'_>,
    rt: &mut EnemyRuntime,
    action_started: &mut u64,
    sora_attack: &mut HashMap<u8, Vec<super::character_kit::AttackShape>>,
    move_runner: &mut super::move_runner::Runner,
    mod_attacks: &[ActiveVolume],
) -> (Option<WeaponHit>, Vec<Guard>) {
    let CombatView {
        tick,
        sora_at,
        sora_turn,
        frame,
        cp,
        targetable,
        body,
        ..
    } = *view;
    let mut hit = None;
    // Live guard (ATKP Type 2/3) spheres: centre, radius, ATKP.
    let mut guards: Vec<(Vec3, f32, u16, Option<u64>)> = Vec::new();
    // The attack windows this frame: slot 0's Keyblade, slot 1's (Valor,
    // Master and Final), then Sora's own (the drive motions' ATKP 124 /
    // 125 on his object's attack shapes), each with its spheres.
    let mut active: Vec<ActiveVolume> = Vec::new();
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
            if (frame as u32) < start || frame as u32 > end {
                continue;
            }
            let spheres = rt.blade[hand]
                .get(&group)
                .into_iter()
                .flatten()
                .map(|&(offset, radius)| {
                    (
                        sora_at + sora_turn * to_model.transform_point3(offset),
                        radius,
                        radius,
                    )
                })
                .collect();
            active.push((
                (*action_started << 7) | (hand as u64) << 5 | w as u64,
                atkp,
                spheres,
            ));
        }
    }
    if let Some(bones) = cp.body.get(frame.min(cp.body.len().saturating_sub(1))) {
        for (w, &(start, end, atkp, group)) in cp.actor_hits.iter().enumerate() {
            if (frame as u32) < start || frame as u32 > end {
                continue;
            }
            let spheres = sora_attack
                .get(&group)
                .into_iter()
                .flatten()
                .filter_map(|s| Some((s.centre(bones, sora_at, sora_turn)?, s.radius, s.height)))
                .collect();
            active.push(((*action_started << 7) | 2 << 5 | w as u64, atkp, spheres));
        }
    }
    // A created move's own volumes (`move_runner`), and code mods'
    // (`mod_hooks`).
    active.extend(move_runner.volumes.iter().cloned());
    active.extend(mod_attacks.iter().cloned());
    for (instance, atkp, spheres) in active {
        ensure_attack_rows(rt, atkp, 0);
        // Guard types never test bodies (FUN_1403cff40).
        let guard = rt.rows.get(&atkp).is_some_and(|r| matches!(r.kind, 2 | 3));
        // FUN_1403cf400 / FUN_1403cf490: the attack's id and combo group
        // (ATKP ComboGroup, else a fresh one per attack).
        rt.instance_seen.insert(instance, tick);
        let (aid, _) = *rt.instance_ids.entry(instance).or_insert_with(|| {
            let combo = rt
                .steps
                .get(&(atkp, 0))
                .map_or(0, |r| r[0].combo_group as i32);
            let group = if combo != 0 {
                combo
            } else {
                combat::allocate_group(&mut rt.next_group)
            };
            (rt.ids.allocate(), group)
        });
        // FUN_1403d2060: an attack hits a target once per record bit.
        if !guard && rt.enemy.record.has(aid) {
            continue;
        }
        for (i, (centre, radius, height)) in spheres.into_iter().enumerate() {
            let previous = rt.previous.insert((instance, i), centre);
            if guard {
                guards.push((centre, radius, atkp, None));
                continue;
            }
            if !targetable {
                continue;
            }
            for c in combat::swept(centre.to_array(), previous.map(|p| p.to_array()), radius) {
                if hit.is_none()
                    && let Some(&(target, target_radius, high)) = body.iter().find(|(b, r, _)| {
                        combat::volume_hits_sphere(c, radius, height, b.to_array(), *r)
                    })
                {
                    let at = (Vec3::from_array(c), target, target_radius);
                    hit = Some((instance, atkp, 0u8, high, at, None::<Vec3>, None::<u64>));
                }
            }
        }
    }
    (hit, guards)
}

/// Spell volumes (YS::ATTACK_MAGIC): guards join the clash list, damaging
/// volumes are tested against the Shadow's HIT spheres after the weapon
/// (one body hit per target per frame, FUN_1403cff40).
fn spell_volumes(
    view: &CombatView<'_>,
    magic: &mut Option<super::magic_room::MagicRt>,
    rt: &mut EnemyRuntime,
    guards: &mut Vec<Guard>,
    hit: &mut Option<WeaponHit>,
) {
    let CombatView {
        tick,
        targetable,
        body,
        ..
    } = *view;
    // Spell volumes (YS::ATTACK_MAGIC): guards join the clash list, damaging
    // volumes are tested against the Shadow's HIT spheres after the weapon
    // (one body hit per target per frame, FUN_1403cff40).
    if let Some(m) = magic.as_mut() {
        let volumes = m.volumes.clone();
        for v in &volumes {
            ensure_attack_rows(rt, v.atkp, v.sub);
        }
        for v in &volumes {
            let centre = Vec3::from_array(v.centre);
            match v.role {
                player::magic::Role::Guard => {
                    guards.push((centre, v.radius, v.atkp, Some(v.key)));
                }
                player::magic::Role::Damage => {
                    if !targetable || hit.is_some() {
                        continue;
                    }
                    let key = magic_room::KEY_BASE | v.key;
                    rt.instance_seen.insert(key, tick);
                    let (aid, _) = *rt.instance_ids.entry(key).or_insert_with(|| {
                        let combo = rt
                            .steps
                            .get(&(v.atkp, v.sub))
                            .map_or(0, |r| r[0].combo_group as i32);
                        let group = if combo != 0 {
                            combo
                        } else {
                            combat::allocate_group(&mut rt.next_group)
                        };
                        (rt.ids.allocate(), group)
                    });
                    if rt.enemy.record.has(aid) {
                        continue;
                    }
                    for c in combat::swept_volume(v.centre, v.previous, v.radius, v.height) {
                        if hit.is_none()
                            && let Some(&(target, target_radius, high)) =
                                body.iter().find(|(b, r, _)| {
                                    combat::volume_hits_sphere(
                                        c,
                                        v.radius,
                                        v.height,
                                        b.to_array(),
                                        *r,
                                    )
                                })
                        {
                            let at = (Vec3::from_array(c), target, target_radius);
                            let moving = v.moving.map(Vec3::from_array);
                            *hit = Some((key, v.atkp, v.sub, high, at, moving, Some(v.key)));
                        }
                    }
                }
            }
        }
    }
}

/// The volume that reached the Shadow lands: its counted hit, damage,
/// reaction, sounds, effects and the move's own hit.
#[allow(clippy::too_many_arguments)]
fn enemy_takes_hit(
    view: &CombatView<'_>,
    hit: Option<WeaponHit>,
    rt: &mut EnemyRuntime,
    player: &mut player::Player,
    vitals: &mut super::fighter::Vitals,
    move_runner: &mut super::move_runner::Runner,
    effect_queue: &mut Vec<EffectRequest>,
    drive: &mut Option<super::drive_room::DriveRt>,
    sound_at: &mut Vec<(u32, &'static str, [f32; 3])>,
    magic: &mut Option<super::magic_room::MagicRt>,
    fx_calls: &mut Vec<super::spell_fx::Call>,
    log: &mut Option<std::fs::File>,
) {
    let CombatView {
        tick,
        sora_at,
        enemy_at,
        blades,
        ..
    } = *view;
    if let Some((instance, atkp, sub, high, (attack_centre, target, target_radius), moving, key)) =
        hit
        && let Some(rows) = rt.steps.get(&(atkp, sub))
        && let Some(&(aid, group)) = rt.instance_ids.get(&instance)
    {
        // The hit direction (FUN_1404373e0): a moving volume's direction,
        // else toward the target from the volume's centre; the weapon uses
        // Sora's facing toward the Shadow.
        let d = match (moving, key) {
            (Some(m), _) => m,
            (None, Some(_)) => enemy_at - attack_centre,
            (None, None) => enemy_at - sora_at,
        } * Vec3::new(1., 0., 1.);
        let dir = d.normalize_or(Vec3::new(player.yaw.sin(), 0., player.yaw.cos()));
        // FUN_1403cf600: record the hit; the consecutive-hit count of its
        // combo group picks the ATKP level row (FUN_1403eb230).
        let cure = matches!(rows[0].kind, 5 | 6);
        let (counted, row) = rt.enemy.record.hit(aid, group, cure, |count| {
            let r = data::battle_tables::step_index(rows, count);
            (r, rows[r].interval)
        });
        let attack = params_of(&rows[row]);
        // The attacker's ability terms (FUN_1403c12f0).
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
        if !counted {
            // Recorded but not counted: no damage and no reaction.
        } else if let Some(damage) = rt.enemy.hit(
            dir.to_array(),
            high,
            &attack,
            &vitals.attacker,
            rt.difficulty,
        ) {
            // FUN_140411300: the Shadow remembers who hit it last.
            rt.last_attacker = party_room::Attacker::Sora;
            // FUN_1403d12c0: the attacker's obj+0x120 bit 25, which lets
            // the next press chain the combo.
            player.connected = true;
            // A created hit's hit stop, and the room's enemy as the enemy
            // last hit, for created moves' Last hit windows and parts
            // (`move_runner`), as `enemy_battle_hits` does for the
            // gallery's. [rewrite design]
            let middle = rt.enemy.position;
            move_runner.landed(atkp, [middle[0], middle[1] + 60., middle[2]]);
            move_runner.struck(magic_room::ROOM_ENEMY, tick);
            // FUN_1403d1730: ATKP +0x2f comes back as HP (vt+0xe8,
            // FUN_1403a75f0 -> FUN_1403d5e50).
            vitals.hp = (vitals.hp + i32::from(rows[row].hp_drain)).min(vitals.target.max_hp);
            effect_queue.push(EffectRequest::VictimSound {
                object: 0,
                reaction: rows[row].reaction,
                key: 0,
            });
            // FUN_1403a8800: the row's DriveDrain fills the gauge (the
            // Shadow is a ZAKO).
            let (mp_charging, boost) = (player.mp_charging, player.abilities.drive_boost);
            // FUN_1403e86b0: each hit Sora lands is Valor Form EXP.
            if let Some(d) = drive.as_mut()
                && d.active
                && d.form == player::forms::VALOR
            {
                d.pending_exp += 1;
            }
            player
                .drive
                .hit(rows[row].drive_drain, true, mp_charging, boost);
            // ATKP HitSound (FUN_1403d12c0 → FUN_1403dadf0); 500xxx ids
            // resolve to the equipped weapon's bank, 500 for this Keyblade.
            // It plays at the struck enemy, a 500xxx id at the Keyblade that
            // owns the window (Sora's own windows: his slot-0 weapon,
            // obj+0xd60); [I] a spell's at the enemy.
            if let Some(&id) = rt.hit_sounds.get(&atkp)
                && id >= 0
            {
                let weapon = match key {
                    Some(_) => None,
                    None if (instance >> 5) & 3 == 1 => blades[1],
                    None => blades[0],
                };
                let (id, at) = object_sound(id as u32, rt.enemy.position, weapon);
                sound_at.push((id, "hit", at));
            }
            // Spark at the contact point on the target's hit shape
            // (FUN_1403d1b40; a sphere here, so height = radius).
            // A spell's row names its own spark.
            let spark = rt
                .hit_effects
                .get(&atkp)
                .copied()
                .or_else(|| key.map(|_| (rows[row].hit_effect, rows[row].hit_effect_random)));
            if let Some((effect, random)) = spark
                && effect != 0
            {
                let v = attack_centre - target;
                let h = target_radius;
                let y = v.y.clamp(-h, h);
                let across = Vec3::new(v.x, 0., v.z).normalize_or_zero()
                    * target_radius
                    * (1. - (y / h) * (y / h)).max(0.).sqrt();
                let contact = target + across + Vec3::Y * y;
                // A spell's spark comes from the spell's own PAX.
                let spell_spark = key.and_then(|k| {
                    magic.as_mut().and_then(|m| {
                        magic_room::spark(m, k, effect, contact.to_array(), dir.to_array(), 1)
                    })
                });
                match spell_spark {
                    Some(calls) => fx_calls.extend(calls),
                    None => effect_queue.push(EffectRequest::Hit {
                        effect,
                        random,
                        contact,
                        direction: dir,
                        container: match (key, (instance >> 5) & 3) {
                            (None, 2) => HitContainer::Own,
                            (None, 1) => HitContainer::Second,
                            _ => HitContainer::Weapon,
                        },
                        // [I] The legacy Shadow sparks only on a counted,
                        // damaging hit; it has no "cannot be damaged" state
                        // or zero resist.
                        context: 1,
                        zero: false,
                    }),
                }
            }
            if let (Some(k), Some(m)) = (key, magic.as_mut()) {
                m.feedback.hit.push(k);
                // The struck object for the hit callback: the room's enemy.
                m.struck.push((k, magic_room::ROOM_ENEMY));
                // Reaction 5 (Magnet): held at a radius drawn between KB1
                // and KB2 (DAT_140783ca0 LCG), spinning by ATKP +0x10.
                if combat::reaction_class(attack.reaction) == 5
                    && let Some(v) = m.volumes.iter().find(|v| v.key == k)
                {
                    let r = &rows[row];
                    let hold = rt.rng.range(r.knockback[0] as f32, r.knockback[1] as f32);
                    rt.enemy.capture(
                        k,
                        Vec3::from_array(v.centre).to_array(),
                        hold,
                        r.spin as f32,
                    );
                }
            }
            rt.hits_landed += 1;
            // [Rewrite] The code mods' HIT event (host API 1.3).
            crate::mods::code::note_hit(crate::mods::code::HitNote {
                damage,
                target: super::mod_hooks::OWN_SHADOW as i32,
                attacker: if instance & super::mod_hooks::MOD_ATTACK_KEY != 0 {
                    code_mods::frame::event::who::MOD
                } else {
                    code_mods::frame::event::who::SORA
                },
                at: attack_centre.to_array(),
                guarded: false,
            });
            let record = serde_json::json!({"event":"hit","tick":tick,"atkp":atkp,"sub":sub,"damage":damage,
                "step":row,"combo":player.combo.step,"enemy_hp":rt.enemy.hp,"reaction":format!("{:?}", rt.enemy.reaction),
                "act":format!("{:?}", rt.enemy.current_act()),"high":high});
            if let Some(file) = log.as_mut() {
                let _ = serde_json::to_writer(&mut *file, &record);
                let _ = std::io::Write::write_all(file, b"\n");
            }
        }
    }
}

/// The Shadow's claws against Sora's HIT spheres and guards, and their
/// spheres for the party members. Gives the claw that reached Sora, the
/// claw a guard met, and the Shadow's direction to Sora.
fn claws_on_sora(
    view: &CombatView<'_>,
    rt: &mut EnemyRuntime,
    player: &mut player::Player,
    vitals: &mut super::fighter::Vitals,
    guards: &[Guard],
) -> (Option<SoraHit>, Option<Clash>, Vec3) {
    let CombatView {
        tick,
        sora_at,
        sora_turn,
        enemy_at,
        enemy_turn,
        frame,
        cp,
        ..
    } = *view;
    // The Shadow's claws against Sora's HIT spheres.
    let e = &rt.enemy;
    let ec = &rt.clips.0[&e.motion];
    let tick_in = e.motion_tick;
    let mut sora_hit = None;
    let mut clash = None;
    // FUN_1403d1f40: R = ReflectRange (0: no test); the attacker of the
    // other attack must lie within R° of this attack's owner's facing.
    let cone = |row: &data::battle_tables::Attack, facing: Vec3, v: Vec3| {
        if row.reflect_range == 0 {
            return true;
        }
        let turn = Quat::from_rotation_y((row.reflect_angle as f32 * 2.).to_radians());
        let f = turn * facing;
        v.dot(f) < -(row.reflect_range as f32).to_radians().cos()
    };
    let sora_facing = Vec3::new(player.yaw.sin(), 0., player.yaw.cos());
    let shadow_facing = Vec3::new(e.yaw.sin(), 0., e.yaw.cos());
    let from_shadow = ((sora_at - enemy_at) * Vec3::new(1., 0., 1.)).normalize_or_zero();
    let clashes = |guard: u16, claw: u16| {
        let (Some(g), Some(c)) = (rt.rows.get(&guard), rt.rows.get(&claw)) else {
            return false;
        };
        // DAT_1405c5e98: the symmetric clash pairs 0-0, 0-2, 0-3, 1-3.
        let pair = (g.kind.min(c.kind), g.kind.max(c.kind));
        matches!(pair, (0, 0) | (0, 2) | (0, 3) | (1, 3))
            && cone(g, sora_facing, from_shadow)
            && cone(c, shadow_facing, -from_shadow)
    };
    let mut claw_samples: Vec<party_room::ClawSample> = Vec::new();
    if rt.enabled && e.alive() && !e.sunk {
        let bones = &ec.bones[(tick_in as usize).min(ec.bones.len() - 1)];
        let sora_bones = &cp.body[frame.min(cp.body.len().saturating_sub(1))];
        let sora_spheres: Vec<(Vec3, f32, bool)> = rt
            .sora_body
            .iter()
            .filter_map(|&(b, offset, r, high)| {
                let m = sora_bones.get(&b)?;
                Some((sora_at + sora_turn * m.transform_point3(offset), r, high))
            })
            .collect();
        for (w, &(start, end, atkp, group)) in ec.windows.iter().enumerate() {
            if tick_in < start || tick_in > end {
                continue;
            }
            let instance = (1 << 63) | ((e.motion_serial as u64) << 4) | w as u64;
            rt.instance_seen.insert(instance, tick);
            let (aid, _) = *rt.instance_ids.entry(instance).or_insert_with(|| {
                let combo = rt
                    .steps
                    .get(&(atkp, 0))
                    .map_or(0, |r| r[0].combo_group as i32);
                let group = if combo != 0 {
                    combo
                } else {
                    combat::allocate_group(&mut rt.next_group)
                };
                (rt.ids.allocate(), group)
            });
            let sora_has = vitals.record.has(aid);
            let group_id = rt.instance_ids[&instance].1;
            for (i, &(b, offset, radius)) in rt.claws.get(&group).into_iter().flatten().enumerate()
            {
                let Some(m) = bones.get(&b) else { continue };
                let centre = enemy_at + enemy_turn * m.transform_point3(offset);
                let previous = rt.claw_previous.insert((instance, i), centre);
                let points =
                    combat::swept(centre.to_array(), previous.map(|p| p.to_array()), radius);
                if let Some(rows) = rt.steps.get(&(atkp, 0)) {
                    claw_samples.push(party_room::ClawSample {
                        instance,
                        object: 0,
                        atkp,
                        aid,
                        group: group_id,
                        radius,
                        centre,
                        points: points.clone(),
                        rows: rows.clone(),
                        only: None,
                        strike: None,
                    });
                }
                if sora_has {
                    continue;
                }
                for c in points {
                    // Attack-vs-attack clashes run before the body pass.
                    if clash.is_none()
                        && let Some(&(g, gr, guard, gkey)) =
                            guards.iter().find(|(g, gr, guard, _)| {
                                combat::spheres_overlap(c, radius, g.to_array(), *gr)
                                    && clashes(*guard, atkp)
                            })
                    {
                        clash = Some((instance, atkp, guard, Vec3::from_array(c), g, gr, gkey));
                    }
                    if sora_hit.is_none()
                        && clash.is_none_or(|k| k.0 != instance)
                        && let Some(&(body, body_radius, high)) = sora_spheres
                            .iter()
                            .find(|(b, r, _)| combat::spheres_overlap(c, radius, b.to_array(), *r))
                    {
                        sora_hit = Some((
                            instance,
                            atkp,
                            high,
                            (Vec3::from_array(c), body, body_radius),
                        ));
                    }
                }
            }
        }
    }
    rt.claws_now = claw_samples;
    (sora_hit, clash, from_shadow)
}

/// What the mods' volumes of a tick did: the one that reached Sora and the
/// one a guard met, each with its attacker.
type ModVolumeHits = (Option<(SoraHit, ClawOwner)>, Option<(Clash, ClawOwner)>);

/// Code mods' enemy-side volumes (`enemy_attack_sphere`, host API 1.15)
/// against Sora's HIT spheres and guards, tested as the Shadow's claws
/// are, and their spheres for the party members.
/// [rewrite design: the original has no mods]
fn mod_volumes_on_sora(
    view: &CombatView<'_>,
    rt: &mut EnemyRuntime,
    player: &player::Player,
    vitals: &super::fighter::Vitals,
    guards: &[Guard],
    volumes: &[(usize, code_mods::frame::EnemyAttack)],
) -> ModVolumeHits {
    use player::body_push::{CYLINDER, SPHERE, Shape, overlap};
    rt.mod_claws.clear();
    if volumes.is_empty() {
        return (None, None);
    }
    let CombatView {
        tick,
        sora_at,
        sora_turn,
        frame,
        cp,
        ..
    } = *view;
    // Row 0 is the room's own enemy's claw: the first row its motions use.
    let default = rt
        .clips
        .0
        .values()
        .flat_map(|c| c.windows.iter().map(|w| w.2))
        .min()
        .unwrap_or(0);
    let mut sora_spheres: Vec<(Vec3, f32, bool)> = cp
        .body
        .get(frame.min(cp.body.len().saturating_sub(1)))
        .map(|bones| {
            rt.sora_body
                .iter()
                .filter_map(|&(b, offset, r, high)| {
                    let m = bones.get(&b)?;
                    Some((sora_at + sora_turn * m.transform_point3(offset), r, high))
                })
                .collect()
        })
        .unwrap_or_default();
    if sora_spheres.is_empty() {
        // (A pose with no HIT sphere: his push shape stands in.)
        let [radius, _, up] = super::field_npcs::SORA_OBJ;
        sora_spheres.push((sora_at + Vec3::Y * up, radius, false));
    }
    let sora_facing = Vec3::new(player.yaw.sin(), 0., player.yaw.cos());
    let (mut sora_hit, mut clash) = (None, None);
    let mut spheres_of: HashMap<u64, usize> = HashMap::new();
    for (slot, a) in volumes {
        let atkp = if a.atkp == 0 { default } else { a.atkp };
        if atkp == 0 || !ensure_attack_rows(rt, atkp, 0) {
            continue;
        }
        let instance = MOD_CLAW | (*slot as u64 & 0xffff) << 32 | u64::from(a.key);
        rt.instance_seen.insert(instance, tick);
        let (aid, group_id) = *rt.instance_ids.entry(instance).or_insert_with(|| {
            let combo = rt
                .steps
                .get(&(atkp, 0))
                .map_or(0, |r| r[0].combo_group as i32);
            let group = if combo != 0 {
                combo
            } else {
                combat::allocate_group(&mut rt.next_group)
            };
            (rt.ids.allocate(), group)
        });
        let n = spheres_of.entry(instance).or_insert(0);
        let index = *n;
        *n += 1;
        let centre = Vec3::from_array(a.centre);
        let previous = rt.claw_previous.insert((instance, index), centre);
        let points = combat::swept(centre.to_array(), previous.map(|p| p.to_array()), a.radius);
        // Its numbers: the power it names, else the room's enemy level.
        let stats = if a.power > 0 {
            combat::AttackerStats {
                strength: i32::from(a.power),
                magic: i32::from(a.power),
                max: 99999,
                min: 1,
                ..combat::AttackerStats::default()
            }
        } else {
            rt.shadow_attacker
        };
        let owner = ClawOwner {
            at: centre,
            stats,
            who: code_mods::frame::event::who::MOD,
            shadow: false,
        };
        if let Some(rows) = rt.steps.get(&(atkp, 0)) {
            rt.mod_claws.push((
                party_room::ClawSample {
                    instance,
                    object: 0,
                    atkp,
                    aid,
                    group: group_id,
                    radius: a.radius,
                    centre,
                    points: points.clone(),
                    rows: rows.clone(),
                    only: None,
                    strike: None,
                },
                stats,
            ));
        }
        if vitals.record.has(aid) {
            continue;
        }
        // A sphere, or an upright cylinder of its height.
        let shape = |c: [f32; 3]| Shape {
            kind: if a.height > 0. { CYLINDER } else { SPHERE },
            centre: c,
            radius: a.radius,
            height: a.height,
        };
        let ball = |c: Vec3, r: f32| Shape {
            kind: SPHERE,
            centre: c.to_array(),
            radius: r,
            height: r,
        };
        let from = ((sora_at - centre) * Vec3::new(1., 0., 1.)).normalize_or_zero();
        // DAT_1405c5e98's clash pairs and the guard's own cone
        // (FUN_1403d1f40), as `claws_on_sora` tests them; the volume has
        // no facing of its own.
        let clashes = |guard: u16| {
            let (Some(g), Some(c)) = (rt.rows.get(&guard), rt.rows.get(&atkp)) else {
                return false;
            };
            let pair = (g.kind.min(c.kind), g.kind.max(c.kind));
            let cone = g.reflect_range == 0 || {
                let turn = Quat::from_rotation_y((g.reflect_angle as f32 * 2.).to_radians());
                from.dot(turn * sora_facing) < -(g.reflect_range as f32).to_radians().cos()
            };
            matches!(pair, (0, 0) | (0, 2) | (0, 3) | (1, 3)) && cone
        };
        for c in points {
            if clash.is_none()
                && let Some(&(g, gr, guard, gkey)) = guards
                    .iter()
                    .find(|(g, gr, guard, _)| overlap(&shape(c), &ball(*g, *gr)) && clashes(*guard))
            {
                clash = Some((
                    (instance, atkp, guard, Vec3::from_array(c), g, gr, gkey),
                    owner,
                ));
            }
            if sora_hit.is_none()
                && clash.as_ref().is_none_or(|(k, _)| k.0 != instance)
                && let Some(&(body, body_radius, high)) = sora_spheres
                    .iter()
                    .find(|(b, r, _)| overlap(&shape(c), &ball(*b, *r)))
            {
                sora_hit = Some((
                    (
                        instance,
                        atkp,
                        high,
                        (Vec3::from_array(c), body, body_radius),
                    ),
                    owner,
                ));
            }
        }
    }
    (sora_hit, clash)
}

/// A guarded claw: FUN_1403d2140 both ways, Sora's FUN_1403d61d0 and the
/// Shadow's FUN_140411060.
#[allow(clippy::too_many_arguments)]
fn clash_lands(
    tick: u64,
    clash: Option<Clash>,
    from_shadow: Vec3,
    owner: &ClawOwner,
    rt: &mut EnemyRuntime,
    magic: &mut Option<super::magic_room::MagicRt>,
    vitals: &mut super::fighter::Vitals,
    player: &mut player::Player,
    clips: &mut player::Clips,
    effect_queue: &mut Vec<EffectRequest>,
    action_started: &mut u64,
    log: &mut Option<std::fs::File>,
) {
    if let Some((instance, claw, guard, claw_at, g, gr, gkey)) = clash
        && let (Some(&gr_row), Some(&claw_row)) = (rt.rows.get(&guard), rt.rows.get(&claw))
    {
        // attack_get_reflect_count (+0xb0): each clash bumps the guard's
        // counter, which Reflect's counter tiers read.
        if let (Some(k), Some(m)) = (gkey, magic.as_mut()) {
            *m.reflected.entry(k).or_insert(0) += 1;
        }
        if let Some(&(aid, _)) = rt.instance_ids.get(&instance) {
            vitals.record.mark(aid);
        }
        // FUN_1403d61d0 first sets obj+0x120 bit 25 ("connected").
        player.connected = true;
        // FUN_1403d0f00: at the guard sphere's surface toward the claw.
        let contact = g + (claw_at - g).normalize_or_zero() * gr;
        let (s, t) = (gr_row.refact_self, claw_row.refact_other);
        let outcome = if s == 2 || t == 2 {
            effect_queue.push(EffectRequest::ClashSpark {
                object: 0,
                effect: claw_row.hit_effect,
                own: claw_row.refact_self == 2,
                guard: Some((gr_row.hit_effect, gr_row.refact_self == 2)),
                member: None,
                element: 13,
                at: contact,
            });
            "pass"
        } else if !player.action.airborne() && (s != 0 || t != 0) {
            // Sora is the player character (0x6c8 bit 7): effect 11.
            effect_queue.push(EffectRequest::ClashSpark {
                object: 0,
                effect: claw_row.hit_effect,
                own: claw_row.refact_self == 2,
                guard: Some((gr_row.hit_effect, gr_row.refact_self == 2)),
                member: None,
                element: 11,
                at: contact,
            });
            if player
                .guard_recoil([from_shadow.x, from_shadow.z], clips)
                .is_some()
            {
                *action_started = tick;
            }
            vitals.invulnerable = 80.;
            "guard"
        } else {
            // FUN_1403d61d0's last branch: the bounce.
            effect_queue.push(EffectRequest::ClashSpark {
                object: 0,
                effect: claw_row.hit_effect,
                own: claw_row.refact_self == 2,
                guard: Some((gr_row.hit_effect, gr_row.refact_self == 2)),
                member: None,
                element: 13,
                at: contact,
            });
            if player.guard_bounce(&rt.enemy.sstm, clips).is_some() {
                *action_started = tick;
            }
            "bounce"
        };
        if owner.shadow && claw_row.refact_self != 2 && claw_row.reflect_motion != 0 {
            rt.enemy.reflect(
                claw_row.reflect_motion as usize,
                claw_row.reflect_hit_back as f32,
            );
        }
        crate::mods::code::note_hit(crate::mods::code::HitNote {
            damage: 0,
            target: code_mods::frame::event::who::SORA,
            attacker: owner.who,
            at: contact.to_array(),
            guarded: true,
        });
        let record = serde_json::json!({"event":"guard","tick":tick,"outcome":outcome,
            "guard_atkp":guard,"claw_atkp":claw,"reflect_motion":claw_row.reflect_motion,
            "contact":contact.to_array()});
        if let Some(file) = log.as_mut() {
            let _ = serde_json::to_writer(&mut *file, &record);
            let _ = std::io::Write::write_all(file, b"\n");
        }
    }
}

/// The claw that reached Sora: a hit he cannot take, or the counted hit
/// with its damage, reaction, sounds and feedback.
#[allow(clippy::too_many_arguments)]
fn sora_takes_claw(
    view: &CombatView<'_>,
    sora_hit: Option<SoraHit>,
    owner: &ClawOwner,
    in_damage_motion: bool,
    vitals: &mut super::fighter::Vitals,
    rt: &mut EnemyRuntime,
    player: &mut player::Player,
    clips: &mut player::Clips,
    sound_at: &mut Vec<(u32, &'static str, [f32; 3])>,
    effect_queue: &mut Vec<EffectRequest>,
    hero_hit_tick: &mut Option<u64>,
    action_started: &mut u64,
    log: &mut Option<std::fs::File>,
) {
    let CombatView { tick, sora_at, .. } = *view;
    let enemy_at = owner.at;
    if let Some((instance, atkp, _, _)) = sora_hit
        && vitals.invulnerable > 0.
    {
        // FUN_1403d65a0: no damage while +0xd70 runs (the hit is still
        // recorded).
        if let Some(&(aid, group)) = rt.instance_ids.get(&instance) {
            vitals.record.hit(aid, group, false, |_| (0, 0));
        }
        let record = serde_json::json!({"event":"sora_hit_invulnerable","tick":tick,"atkp":atkp});
        if let Some(file) = log.as_mut() {
            let _ = serde_json::to_writer(&mut *file, &record);
            let _ = std::io::Write::write_all(file, b"\n");
        }
    } else if let Some((instance, atkp, high, (claw_at, body_at, body_radius))) = sora_hit
        && let Some(rows) = rt.steps.get(&(atkp, 0))
        && let Some(&(aid, group)) = rt.instance_ids.get(&instance)
        && vitals.hp > 0
    {
        // FUN_1403cf600 on Sora's record (obj+0xc98): a player-type object
        // locks out other attack groups for 30 ticks.
        let cure = matches!(rows[0].kind, 5 | 6);
        let (counted, row) = vitals.record.hit(aid, group, cure, |count| {
            let r = data::battle_tables::step_index(rows, count);
            (r, rows[r].interval)
        });
        let attack = params_of(&rows[row]);
        if let Some(&id) = rt.hit_sounds.get(&atkp)
            && id >= 0
        {
            sound_at.push((id as u32, "sora_hit", player.position));
        }
        // No victim sound for Sora: FUN_140410d60 is reached only from
        // enemy-type classes.
        // The claw's spark on Sora's hit shape, from the Shadow's own
        // effects (FUN_1403d1b40; a sphere here, so height = radius).
        if counted && rows[row].hit_effect != 0 {
            let v = claw_at - body_at;
            let y = v.y.clamp(-body_radius, body_radius);
            let across = Vec3::new(v.x, 0., v.z).normalize_or_zero()
                * body_radius
                * (1. - (y / body_radius).powi(2)).max(0.).sqrt();
            let heading = (sora_at - enemy_at) * Vec3::new(1., 0., 1.);
            effect_queue.push(EffectRequest::EnemyHit {
                object: 0,
                effect: rows[row].hit_effect,
                random: rows[row].hit_effect_random,
                contact: body_at + across + Vec3::Y * y,
                direction: heading.normalize_or(Vec3::Z),
                victim: HitVictim::Sora,
                context: 1,
            });
        }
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
        if counted {
            *hero_hit_tick = Some(tick);
        }
        let damage = if counted {
            let d = combat::damage_with(&owner.stats, &attack, &vitals.target, &state);
            let d = player::debug_config::scale(d, &player::debug_config::ENEMY_DAMAGE);
            // [rewrite design] A code mod's rate (`damage_scale`).
            player::mod_rules::scale(d, &player::mod_rules::SORA_TAKES)
        } else {
            0
        };
        // FUN_1403d6670: Second Chance (ability 127) and Once More (128).
        let floor = super::boss::player_floor();
        let veto = combat::kill_veto(ab.has(127), ab.has(128), vitals.hp, floor, in_damage_motion);
        vitals.hp = combat::apply_damage(
            vitals.hp,
            floor,
            vitals.target.max_hp,
            damage,
            veto && counted,
        );

        let d = (sora_at - enemy_at) * Vec3::new(1., 0., 1.);
        let dir = d.normalize_or(Vec3::Z);
        // FUN_1403d2fe0: the reaction class picks the motion and physics
        // (flinch and slide, air flinch and hop, blow).
        let hit = player::Hit {
            reaction: attack.reaction,
            original: attack.reaction,
            direction: [dir.x, dir.z],
            high,
            knockback: attack.knockback,
        };
        let started = if counted {
            super::carpet_room::blown(&hit, &rt.enemy.sstm);
            player.react(&hit, &rt.enemy.sstm, clips)
        } else {
            None
        };
        if started.is_some() {
            *action_started = tick;
        }
        // Damage Drive (FUN_1403a85f0): damage taken fills the gauge.
        let damage_drive = player.abilities.damage_drive;
        player.drive.damaged(
            damage,
            vitals.target.max_hp,
            damage_drive,
            player.mp.charging(),
            player.abilities.drive_boost,
        );
        // MP Rage (FUN_1403d5e50): damage taken outside MP Charge gives
        // MP by its share of max HP × the ability's value.
        if damage > 0 && !player.mp.charging() && player.abilities.mp_rage > 0. {
            let gain =
                (damage as f32 / vitals.target.max_hp as f32 * player.abilities.mp_rage) as i32;
            if gain > 0 {
                player.mp.add(gain);
            }
        }
        // FUN_140404d60: HP 0 plays DEAD.
        if vitals.hp == 0 && player.die(clips).is_some() {
            *action_started = tick;
        }
        if counted {
            crate::mods::code::note_hit(crate::mods::code::HitNote {
                damage,
                target: code_mods::frame::event::who::SORA,
                attacker: owner.who,
                at: claw_at.to_array(),
                guarded: false,
            });
        }
        let record = serde_json::json!({"event":"sora_hit","tick":tick,"atkp":atkp,"damage":damage,
            "counted":counted,"step":row,"sora_hp":vitals.hp,"reaction":format!("{started:?}")});
        if let Some(file) = log.as_mut() {
            let _ = serde_json::to_writer(&mut *file, &record);
            let _ = std::io::Write::write_all(file, b"\n");
        }
    }
}

/// [test-room] Ticks a knocked-out Sora lies where no game over comes.
const KO_REFILL: u32 = 120;

/// [test-room] No game-over flow: a knocked-out Sora stands up with full HP
/// after `KO_REFILL` ticks. [Duel rule] In a duel he stays down until the
/// next round fills him up (`duel_hits::refill`): with more than one player
/// a side the round goes on without him.
fn ko_refill(versus: bool, hp: i32, ko_ticks: &mut u32) -> bool {
    if versus || hp != 0 {
        return false;
    }
    *ko_ticks += 1;
    *ko_ticks >= KO_REFILL
}

pub fn combat_tick(game: &mut Game, tick: u64) {
    // A summon's call stops the enemies until it is out (FUN_1403b4320 from
    // FUN_1403de460, FUN_1403baad0).
    let summon_stop = summon::stops_enemies(game);
    // (A code mod holds the arena's Shadow, `enemy_freeze`.)
    let mod_frozen = game.mod_ui.room.frozen(super::mod_hooks::OWN_SHADOW);
    let Game {
        sora: Fighter { player, vitals, .. },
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
                ..
            },
        enemy,
        magic,
        target_state:
            crate::test_room::room_state::TargetState {
                sora_obj_shapes, ..
            },
        sora_record:
            crate::test_room::room_state::SoraRecord {
                sora_weight,
                sora_attack,
                ..
            },
        clips,
        clip_poses,
        poses,
        params,
        world,
        sound_requests:
            crate::test_room::room_state::SoundRequests {
                sound_at,
                sound_owned,
                sound_keys,
                sound_fades,
                motion_sounds,
                ..
            },
        unattended:
            crate::test_room::room_state::Unattended {
                autoplay,
                debug_blow,
                cheats,
                magic_shift,
                ..
            },
        log,
        drive,
        tours:
            super::room_state::Tours {
                enemy_battle: enemy_battle_tour,
                sephiroth: sephiroth_tour,
                magic: magic_tour,
                ..
            },
        wall,
        party,
        versus,
        move_runner,
        mod_attacks,
        mod_ui:
            super::mod_ui::ModUi {
                enemy_attacks: mod_enemy_attacks,
                ..
            },
        ..
    } = game;
    let Some(rt) = enemy.as_mut() else { return };
    // The unattended run's test blows (not with another player: that
    // Sora's hits are the test there; not on the Light Cycle, where a blow
    // turns the rider off the lane into a wall).
    let debug_blow = std::mem::take(debug_blow)
        || (autoplay.is_some()
            && player.cycle_tuning.is_none()
            && !*enemy_battle_tour
            && !*sephiroth_tour
            && !*magic_tour
            && !*versus
            && !super::room_input::autoplay_quiet()
            && AUTOPLAY_BLOWS.contains(&tick));
    let act_at_start = rt.enemy.current_act();
    let place = if *magic_tour {
        magic_tour::place(tick, *magic_shift)
    } else {
        tick == 380
    };
    if autoplay.is_some() && !*enemy_battle_tour && place {
        // Unattended runs place the target just ahead of Sora.
        let f = Vec3::new(player.yaw.sin(), 0., player.yaw.cos());
        let distance = if *magic_tour {
            magic_tour::place_distance(tick, *magic_shift)
        } else {
            110.
        };
        let at = Vec3::from_array(player.position) + f * distance;
        rt.enemy.position = at.to_array();
        rt.enemy.spawn = at.to_array();
    }
    let sora_at = Vec3::from_array(player.position);
    let sora_turn = Quat::from_rotation_y(player.yaw);
    let clip = poses[&player.pose_key()];
    let frame = player.motion_frame(clips) as usize;
    let cp = &clip_poses[clip];
    // Each Keyblade slot's place (`keyblade_origin`): a weapon-bank hit
    // sound plays there.
    let blades = [&cp.weapon, &cp.weapon2].map(|w| {
        let m = w.get(frame.min(w.len().checked_sub(1)?))?;
        let at = (sora_at + sora_turn * m.transform_point3(Vec3::ZERO)).to_array();
        Some(SoundWeapon { at, bank: None })
    });
    let e = &rt.enemy;
    let targetable = rt.enabled && e.targetable();
    let enemy_turn = Quat::from_rotation_y(e.yaw);
    let enemy_at = Vec3::from_array(e.position);
    let ec = &rt.clips.0[&e.motion];
    let bones = &ec.bones[(e.motion_tick as usize).min(ec.bones.len() - 1)];
    let body: Vec<(Vec3, f32, bool)> = rt
        .body
        .iter()
        .filter_map(|&(b, offset, r, high)| {
            let m = bones.get(&b)?;
            Some((enemy_at + enemy_turn * m.transform_point3(offset), r, high))
        })
        .collect();
    let view = CombatView {
        tick,
        sora_at,
        sora_turn,
        enemy_at,
        enemy_turn,
        frame,
        cp,
        targetable,
        body: &body,
        blades: &blades,
    };
    let (mut hit, mut guards) = weapon_volumes(
        &view,
        rt,
        action_started,
        sora_attack,
        move_runner,
        mod_attacks,
    );
    spell_volumes(&view, magic, rt, &mut guards, &mut hit);
    // The enemy's record advances once a tick (FUN_1403cf4b0), like Sora's.
    let in_damage_motion = (10..=39).contains(&player.motion_id(clips));
    vitals.record.tick(1., in_damage_motion);
    rt.enemy.record.tick(1., false);
    if let Some((instance, ..)) = &hit {
        // The volume hit an actor: it no longer tests the map (wall_hit.rs).
        wall.struck(*instance);
    }
    enemy_takes_hit(
        &view,
        hit,
        rt,
        player,
        vitals,
        move_runner,
        effect_queue,
        drive,
        sound_at,
        magic,
        fx_calls,
        log,
    );
    let _ = params;
    let (sora_hit, clash, from_shadow) = claws_on_sora(&view, rt, player, vitals, &guards);
    let shadow = ClawOwner {
        at: enemy_at,
        stats: rt.shadow_attacker,
        who: super::mod_hooks::OWN_SHADOW as i32,
        shadow: true,
    };
    clash_lands(
        tick,
        clash,
        from_shadow,
        &shadow,
        rt,
        magic,
        vitals,
        player,
        clips,
        effect_queue,
        action_started,
        log,
    );
    // The mods' enemy-side volumes, guarded and taken as a claw is.
    let (mod_hit, mod_clash) =
        mod_volumes_on_sora(&view, rt, player, vitals, &guards, mod_enemy_attacks);
    if let Some((clash, owner)) = mod_clash {
        let from = ((sora_at - owner.at) * Vec3::new(1., 0., 1.)).normalize_or_zero();
        clash_lands(
            tick,
            Some(clash),
            from,
            &owner,
            rt,
            magic,
            vitals,
            player,
            clips,
            effect_queue,
            action_started,
            log,
        );
    }
    vitals.invulnerable = (vitals.invulnerable - 1.).max(0.);
    if debug_blow && vitals.hp > 0 {
        // Reaction 4 with KB1 and KB2 both 0 (the SSTM blow), away from
        // the enemy; no damage.
        let d = ((sora_at - enemy_at) * Vec3::new(1., 0., 1.)).normalize_or(Vec3::Z);
        let hit = player::Hit {
            reaction: 4,
            original: 4,
            direction: [d.x, d.z],
            high: true,
            knockback: [0, 0],
        };
        super::carpet_room::blown(&hit, &rt.enemy.sstm);
        let started = player.react(&hit, &rt.enemy.sstm, clips);
        if started.is_some() {
            *action_started = tick;
        }
        let record = serde_json::json!({"event":"sora_blow_debug","tick":tick,
            "reaction":format!("{started:?}")});
        if let Some(file) = log.as_mut() {
            let _ = serde_json::to_writer(&mut *file, &record);
            let _ = std::io::Write::write_all(file, b"\n");
        }
    }
    // Aerial Recovery's range 27 (obj+0x18c bit 22) takes no damage.
    if player.range_invulnerable(clips) || cheats.invincible {
        vitals.invulnerable = vitals.invulnerable.max(1.);
    }
    sora_takes_claw(
        &view,
        sora_hit,
        &shadow,
        in_damage_motion,
        vitals,
        rt,
        player,
        clips,
        sound_at,
        effect_queue,
        hero_hit_tick,
        action_started,
        log,
    );
    if let Some((hit, owner)) = mod_hit {
        sora_takes_claw(
            &view,
            Some(hit),
            &owner,
            in_damage_motion,
            vitals,
            rt,
            player,
            clips,
            sound_at,
            effect_queue,
            hero_hit_tick,
            action_started,
            log,
        );
    }
    if ko_refill(*versus, vitals.hp, &mut vitals.ko_ticks) {
        vitals.hp = vitals.target.max_hp;
        vitals.ko_ticks = 0;
    }
    // Healed while dead (the camp, a Cure): FUN_1403c3c30 stands him up.
    // [Duel rule] Not in a duel: only the next round's refill does.
    if player.dead() && vitals.hp > 0 {
        if *versus {
            vitals.hp = 0;
        } else {
            player.revive();
            *action_started = tick;
        }
    }
    // A Magnet's hold follows its volume and ends with it.
    if let Some(h) = rt.enemy.held {
        match magic
            .as_ref()
            .and_then(|m| m.volumes.iter().find(|v| v.key == h.key))
        {
            Some(v) => {
                if let Some(held) = rt.enemy.held.as_mut() {
                    held.centre = v.centre;
                }
            }
            None => rt.enemy.release_held(),
        }
    }
    let before = rt.enemy.current_act();
    // The revenge target: the last player-side attacker, when it is alive.
    rt.enemy.attacker_pos = match rt.last_attacker {
        party_room::Attacker::Sora => Some(player.position),
        party_room::Attacker::Member(i) => party
            .get(i)
            .filter(|m| !m.stored && m.follower.down.is_none())
            .map(|m| m.follower.position),
    };
    if rt.enabled && !cheats.enemy_frozen && !summon_stop && !mod_frozen {
        rt.enemy.tick(
            &mut rt.rng,
            &rt.clips,
            &RoomFloor(world),
            player.position,
            player.position,
        );
    }
    // FUN_1403b9090 → FUN_14040ad70: Sora and the Shadow push each other
    // apart by weight (a dead or gone Shadow has no active shapes,
    // FUN_1403ba970). [I] Resolved once a tick after both moved; the
    // pushed positions skip the wall sweep.
    // (Not while a created move's Last hit pull holds it on Sora: pushed
    // apart, he would slide away from where the pull puts it, `move_runner`.)
    if rt.enabled
        && !rt.enemy.gone
        && rt.enemy.current_act() != Some(shadow::ActKind::Dead)
        && !player.dead()
        && !move_runner.held.contains(&magic_room::ROOM_ENEMY)
    {
        let mut sora = actor_push::sora(sora_obj_shapes, *sora_weight, player, clips);
        let mut other = player::body_push::Body {
            shapes: actor_push::shapes(&rt.obj_shapes, rt.enemy.position, rt.enemy.yaw),
            weight: rt.weight,
            fixed: false,
        };
        let (moved, back) = player::body_push::resolve(&mut sora, &mut other, [0.; 3]);
        if moved != [0.; 3] || back != [0.; 3] {
            rt.enemy.position[0] += moved[0];
            rt.enemy.position[2] += moved[2];
            player.position[0] -= back[0];
            player.position[2] -= back[2];
        }
    }
    // The enemy motion's frame-8 sounds reached this tick, through its own
    // slots (FUN_1403c8280); a new motion fades the last one's first
    // (FUN_1403c8a40 -> FUN_1403c7300).
    let e = &rt.enemy;
    let slots = motion_sounds
        .entry(motion_sound::Owner::RoomEnemy)
        .or_default();
    if rt
        .sound_tick
        .is_some_and(|(serial, _)| serial != e.motion_serial)
    {
        sound_fades.extend(slots.clear());
    }
    let from = match rt.sound_tick {
        Some((serial, t)) if serial == e.motion_serial && t <= e.motion_tick => Some(t),
        _ => None,
    };
    if !e.gone
        && let Some(c) = rt.clips.0.get(&e.motion)
    {
        for &(at, id) in &c.sounds {
            if from.is_none_or(|t| at > t) && at <= e.motion_tick {
                slot_sound(
                    slots,
                    sound_keys,
                    sound_owned,
                    sound_at,
                    (id, "enemy", motion_sound::Owner::RoomEnemy, e.position),
                );
            }
        }
    }
    rt.sound_tick = Some((e.motion_serial, e.motion_tick));
    let after = rt.enemy.current_act();
    if act_at_start != after && after == Some(shadow::ActKind::Dead) {
        effect_queue.push(EffectRequest::EnemyDead);
    }
    if before != after
        && let Some(file) = log.as_mut()
    {
        let record = serde_json::json!({"event":"enemy_act","tick":tick,"act":format!("{after:?}"),
            "motion":rt.enemy.motion,"position":rt.enemy.position});
        let _ = serde_json::to_writer(&mut *file, &record);
        let _ = std::io::Write::write_all(file, b"\n");
    }
}

/// Places the spell-volume placeholders on this tick's volumes.
pub fn present_spells(
    game: Res<Game>,
    mut volumes: Query<(
        &SpellVolume,
        &mut Transform,
        &mut Visibility,
        &MeshMaterial3d<StandardMaterial>,
    )>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let live: Vec<_> = game
        .magic
        .as_ref()
        .map(|m| m.volumes.clone())
        .unwrap_or_default();
    let shown = game.unattended.show_collision;
    for (slot, mut transform, mut visibility, material) in &mut volumes {
        match live.get(slot.0).filter(|_| shown) {
            Some(v) => {
                *visibility = Visibility::Visible;
                transform.translation = Vec3::from_array(v.centre);
                // Horizontal radius r, vertical half-extent h.
                transform.scale = Vec3::new(v.radius, v.height, v.radius);
                if let Some(mut m) = materials.get_mut(&material.0) {
                    let c = spell_tint(v.atkp);
                    m.base_color = Color::srgba(c[0], c[1], c[2], c[3]);
                }
            }
            None => *visibility = Visibility::Hidden,
        }
    }
}

pub fn present_enemy(
    game: Res<Game>,
    mut roots: Query<(&mut Transform, &mut Visibility), With<EnemyRoot>>,
    parts: Query<(&EnemyPart, &Mesh3d)>,
    mut meshes: ResMut<Assets<Mesh>>,
) {
    let Some(rt) = &game.enemy else { return };
    let e = &rt.enemy;
    if let Ok((mut t, mut v)) = roots.single_mut() {
        t.translation = Vec3::from_array(e.position);
        t.rotation = Quat::from_rotation_y(e.yaw);
        t.scale = Vec3::new(1., e.scale_y.max(0.01), 1.);
        // Alpha fades are shown as visible/hidden at half alpha.
        *v = if !rt.enabled || e.gone || e.alpha < 0.5 {
            Visibility::Hidden
        } else {
            Visibility::Inherited
        };
    }
    let clip = &rt.clips.0[&e.motion];
    let pose = &clip.frames[(e.motion_tick as usize).min(clip.frames.len() - 1)];
    for (part, handle) in &parts {
        let positions = rt.indices[part.0]
            .iter()
            .map(|&i| pose[i as usize].to_array());
        visual::room::set_positions(&mut meshes, &handle.0, positions);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_knocked_out_sora_stays_down_in_a_duel() {
        let mut ticks = 0;
        assert!((0..10_000).all(|_| !ko_refill(true, 0, &mut ticks)));
        let up = (1..=KO_REFILL).position(|_| ko_refill(false, 0, &mut ticks));
        assert_eq!(up, Some(KO_REFILL as usize - 1), "outside one he stands up");
        assert!(!ko_refill(false, 1, &mut ticks), "nobody on his feet");
    }
}

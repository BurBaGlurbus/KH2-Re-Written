//! Stable live actor/shape targeting, the Scan gauge feed and the lock-on
//! reticle's inputs. The Scan gauge is the native GAUGE_ENEMY object
//! (visual::enemy_gauge) and the reticle the native dk::LockOn
//! (visual::lock_on).
use super::camp_menu::CampRes;
use super::room_area::to_world;
use super::room_enemy::enemy_targets;
use super::room_state::Game;
use super::{drive_room, enemy_combat, enemy_gallery, rival};
use bevy::prelude::*;
use data::sprite_sequence;
use player::follow_camera;
use player::targeting::{self, Candidate, ManualCandidate, ManualInput, StableHolder, State};
use visual::enemy_gauge::EnemyGauge;

pub const SCAN_ITEM: u16 = 138;
pub const SCAN_BIT: u16 = 19;

pub fn set_scan(game: &mut Game, camp: Option<&mut CampRes>, enabled: bool) -> Result<(), String> {
    if !game
        .sora_record
        .ability_source
        .items
        .get(&SCAN_ITEM)
        .is_some_and(|&(bit, _)| bit == SCAN_BIT)
    {
        return Err("Selected-source Scan item/ability binding differs".into());
    }
    set_scan_slots(&mut game.sora_record.ability_slots, enabled)?;
    if let Some(camp) = camp {
        camp.ability_slots
            .clone_from(&game.sora_record.ability_slots);
    }
    drive_room::rebuild_abilities(game, None);
    Ok(())
}

/// [Tour aid] `KH2RW_TOUR_SCAN=<tick>`: Scan is equipped and the lock-on
/// pressed on that tick (T638: a boss's shapes and their HP pools on the
/// Scan gauge).
pub fn tour_scan(game: &mut Game) {
    let Some(at) = visual::env::var("KH2RW_TOUR_SCAN")
        .map(str::to_owned)
        .and_then(|v| v.trim().parse::<u64>().ok())
    else {
        return;
    };
    if game.tick == at {
        let result = set_scan(game, None, true);
        game.input_queues.lock_queued = true;
        let tick = game.tick;
        game.event(serde_json::json!({"event":"tour_scan","tick":tick,
            "result":format!("{result:?}")}));
    }
}

fn set_scan_slots(slots: &mut [u16], enabled: bool) -> Result<(), String> {
    let mut found = false;
    for slot in slots.iter_mut().filter(|slot| **slot & 0x7fff == SCAN_ITEM) {
        *slot = SCAN_ITEM | if enabled { 0x8000 } else { 0 };
        found = true;
    }
    if found {
        Ok(())
    } else {
        Err("Scan is not present in the current learned ability inventory".into())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TargetId {
    Legacy(usize),
    Gallery(u64, usize),
    /// Another Sora, by slot.
    Rival(u8),
}

#[derive(Resource, Default)]
pub struct Targeting {
    pub holder: StableHolder<TargetId>,
    pub limitation: Option<&'static str>,
    queued_cycle: Option<f32>,
}

impl Targeting {
    /// Preserve the native cycle direction if input is released before the
    /// next fixed simulation update consumes its queued request.
    pub fn queue_cycle(&mut self, logical_pressed: u64) {
        if let Some(direction) = cycle_direction(logical_pressed) {
            self.queued_cycle = Some(direction);
        }
    }
}

fn cycle_direction(logical: u64) -> Option<f32> {
    if logical & (1 << 36) != 0 {
        Some(-1.)
    } else if logical & (1 << 37) != 0 {
        Some(1.)
    } else {
        None
    }
}

pub struct Selection {
    pub shapes: Vec<player::ptya::Target>,
    pub target: Option<player::ptya::Target>,
    pub id: Option<TargetId>,
    pub locked: bool,
}

pub fn player_targetcentre(game: &Game) -> Option<[f32; 3]> {
    let Some(shape) = game.target_state.player_target_shape.as_ref() else {
        return Some(game.sora.player.position);
    };
    let bone = usize::try_from(shape.bone).ok()?;
    let matrix = if bone == 0x4000 {
        Mat4::IDENTITY
    } else {
        let index = *game.poses.get(&game.sora.player.pose_key())?;
        let clip = game.clip_poses.get(index)?;
        let frame = game.sora.player.motion_frame(&game.clips) as usize;
        *clip
            .body
            .get(frame.min(clip.body.len().saturating_sub(1)))?
            .get(&bone)?
    };
    let offset = Vec3::from_array(shape.position.map(|value| value as f32));
    let local = matrix.transform_point3(offset) + Vec3::Y * shape.position_height as f32;
    let centre = Vec3::from_array(game.sora.player.position)
        + Quat::from_rotation_y(game.sora.player.yaw) * local;
    centre.is_finite().then(|| centre.to_array())
}

/// A battle actor's TARGET shapes the lock choosers may pick (FUN_1403be4b0,
/// FUN_1403bea30, FUN_1403bd460, FUN_1403bd750), each with the ordinal its
/// lock reference is keyed by:
/// - only shapes whose collision group is on count (FUN_1403b4f10 with kind
///   3 walks the table through FUN_1403ba550), and a shape whose entry has
///   byte 2 bit 0 set (`unlockable`) is passed over;
/// - the reference a chooser stores is the actor and the shape's group, not
///   the shape (`ref[1] = *entry`): every shape of one group stands for the
///   group's first live shape, which is where FUN_1403be0f0 resolves it.
///
/// The choosers make no line-of-sight or screen test: a target behind a wall
/// or off the screen is chosen like any other.
pub fn lock_shapes<'a>(
    targets: &'a [enemy_combat::WorldShape],
    group_on: impl Fn(u8) -> bool,
    unlockable: &[usize],
) -> Vec<(usize, &'a enemy_combat::WorldShape)> {
    targets
        .iter()
        .filter(|s| group_on(s.group) && !unlockable.contains(&s.ordinal))
        .filter_map(|s| Some((first_of_group(targets, &group_on, s.group)?.ordinal, s)))
        .collect()
}

/// FUN_1403b5650 with kind 3: the first TARGET shape of `group` whose group
/// is on.
fn first_of_group<'a>(
    targets: &'a [enemy_combat::WorldShape],
    group_on: &impl Fn(u8) -> bool,
    group: u8,
) -> Option<&'a enemy_combat::WorldShape> {
    targets
        .iter()
        .find(|s| s.group == group && group_on(s.group))
}

/// FUN_1403be0f0: the shape a lock reference keyed by `ordinal` stands for:
/// the first live TARGET shape of that entry's group, else the actor's first
/// live TARGET shape of any group (FUN_1403b4f10), else none (the executable
/// then takes the object's position).
pub fn held_shape(
    targets: &[enemy_combat::WorldShape],
    group_on: impl Fn(u8) -> bool,
    ordinal: usize,
) -> Option<&enemy_combat::WorldShape> {
    let group = targets.iter().find(|s| s.ordinal == ordinal)?.group;
    group_shape(targets, group_on, group)
}

/// FUN_1403be0f0 for a reference keyed by collision `group` (a reaction
/// target's `ref[1]`): the first live TARGET shape of that group, else the
/// first live TARGET shape of any group.
pub fn group_shape(
    targets: &[enemy_combat::WorldShape],
    group_on: impl Fn(u8) -> bool,
    group: u8,
) -> Option<&enemy_combat::WorldShape> {
    first_of_group(targets, &group_on, group).or_else(|| targets.iter().find(|s| group_on(s.group)))
}

/// A battle actor's live TARGET shape for `ordinal` ([`held_shape`]).
fn battle_held_shape(
    battle: &super::enemy_battle::BattleActor,
    ordinal: usize,
) -> Option<&enemy_combat::WorldShape> {
    let groups = battle.assets.default_groups;
    held_shape(
        &battle.pose.targets,
        |g| battle.brain.group_on(g, groups),
        ordinal,
    )
}

/// The lock candidates. `held` is the manual lock (state 2), which
/// FUN_1403dcd70 keeps while FUN_1403ba260 holds for its actor (any TARGET
/// shape live), whatever its own group does: when its group has gone off,
/// it is kept as a candidate at the shape FUN_1403be0f0 now resolves it to.
pub fn candidates(
    game: &Game,
    gallery: &enemy_gallery::EnemyGallery,
    held: Option<TargetId>,
) -> Vec<Candidate<TargetId>> {
    let mut out = Vec::new();
    if let Some(rt) = &game.enemy
        && rt.enabled
        && rt.enemy.targetable()
        && let Some(clip) = rt.clips.0.get(&rt.enemy.motion)
        && let Some(bones) = clip
            .bones
            .get((rt.enemy.motion_tick as usize).min(clip.bones.len().saturating_sub(1)))
    {
        let origin = Vec3::from_array(rt.enemy.position);
        let turn = Quat::from_rotation_y(rt.enemy.yaw);
        for (ordinal, &(bone, offset, radius, height)) in rt.targets.iter().enumerate() {
            if let Some(matrix) = bones.get(&bone) {
                out.push(Candidate {
                    key: TargetId::Legacy(ordinal),
                    shape: player::ptya::Target {
                        centre: (origin + turn * matrix.transform_point3(offset)).to_array(),
                        radius,
                        height,
                    },
                });
            }
        }
    }
    if let Some(kit) = &game.rival_kit {
        // Another player's Sora in a party (not a duel) is a friend: no
        // lock-on. [rewrite design: the original has no multiplayer]
        for r in game.rivals.iter().filter(|r| {
            r.fighter.vitals.hp > 0 && (game.versus || r.control != rival::Control::Remote)
        }) {
            out.push(Candidate {
                key: TargetId::Rival(r.slot),
                shape: player::ptya::Target {
                    centre: rival::rival_centre(r),
                    radius: kit.target_radius,
                    height: kit.target_radius,
                },
            });
        }
    }
    let target = |shape: &enemy_combat::WorldShape| player::ptya::Target {
        centre: shape.centre.to_array(),
        radius: shape.radius,
        height: shape.height,
    };
    for actor in &gallery.actors {
        if let Some(battle) = &actor.battle
            && battle.error.is_none()
            && battle.brain.targetable()
        {
            let groups = battle.assets.default_groups;
            let live = lock_shapes(
                &battle.pose.targets,
                |g| battle.brain.group_on(g, groups),
                &battle.assets.unlockable_targets,
            );
            if let Some(TargetId::Gallery(id, ordinal)) = held
                && id == actor.id
                && !live.iter().any(|&(key, _)| key == ordinal)
                && let Some(shape) = battle_held_shape(battle, ordinal)
            {
                out.push(Candidate {
                    key: TargetId::Gallery(actor.id, ordinal),
                    shape: target(shape),
                });
            }
            out.extend(live.into_iter().map(|(key, shape)| Candidate {
                key: TargetId::Gallery(actor.id, key),
                shape: target(shape),
            }));
        } else if let Some(lock) = &actor.drawn_lock {
            // [Rewrite design] A party guest's copy of one of the host's
            // enemies: the shapes the host's game lets a Sora lock onto. A
            // held lock whose shape went is kept on the first one left.
            if let Some(TargetId::Gallery(id, ordinal)) = held
                && id == actor.id
                && !lock.shapes.iter().any(|&(key, _)| key == ordinal)
                && let Some(&(_, shape)) = lock.shapes.first()
            {
                out.push(Candidate {
                    key: TargetId::Gallery(actor.id, ordinal),
                    shape,
                });
            }
            out.extend(lock.shapes.iter().map(|&(key, shape)| Candidate {
                key: TargetId::Gallery(actor.id, key),
                shape,
            }));
        }
    }
    out
}

/// A party guest's drawn enemy's lock shape for `ordinal` (else its first).
fn drawn_shape(
    gallery: &enemy_gallery::EnemyGallery,
    actor: u64,
    ordinal: usize,
) -> Option<player::ptya::Target> {
    let lock = gallery
        .actors
        .iter()
        .find(|a| a.id == actor && a.battle.is_none())?
        .drawn_lock
        .as_ref()?;
    lock.shapes
        .iter()
        .find(|(key, _)| *key == ordinal)
        .or(lock.shapes.first())
        .map(|&(_, shape)| shape)
}

pub fn select(
    game: &Game,
    gallery: &enemy_gallery::EnemyGallery,
    state: &mut Targeting,
    toggle: bool,
    cycle: bool,
    dt: f32,
) -> Selection {
    let held = (state.holder.state == State::Locked)
        .then_some(state.holder.target)
        .flatten();
    let candidates = candidates(game, gallery, held);
    let cycle_direction = if cycle {
        state
            .queued_cycle
            .take()
            .or_else(|| cycle_direction(game.input_queues.pad.pressed | game.input_queues.pad.held))
    } else {
        None
    };
    state.limitation = None;
    if let Some(params) = &gallery.target_params {
        let mut manual = ManualInput {
            toggle,
            initial_choice: None,
            cycle_choice: None,
        };
        let initial = toggle && state.holder.state == State::None;
        if initial || (cycle && state.holder.state == State::Locked) {
            if let (Some(origin), Some(range)) = (player_targetcentre(game), gallery.lock_range) {
                let shapes = candidates
                    .iter()
                    .map(|&candidate| ManualCandidate {
                        candidate: Candidate {
                            key: candidate.key,
                            shape: player::ptya::Target {
                                centre: to_world(candidate.shape.centre),
                                ..candidate.shape
                            },
                        },
                        // Ordinary development-room actors are constructed without
                        // the native special range-bypass flag. Boss hosts differ.
                        bypass_range: false,
                    })
                    .collect::<Vec<_>>();
                if initial {
                    manual.initial_choice =
                        targeting::choose_manual(to_world(origin), range, &shapes);
                } else if let Some(current) = state.holder.target {
                    if let Some(direction) = cycle_direction {
                        manual.cycle_choice = targeting::cycle_manual(
                            to_world(origin),
                            range,
                            current,
                            direction,
                            &shapes,
                        );
                    } else {
                        state.limitation = Some("Manual cycle input producer unqualified");
                    }
                }
            } else {
                state.limitation = Some("Source manual target origin/range unavailable");
            }
        }
        state.holder.update(
            params,
            game.sora.player.position,
            [game.sora.player.yaw.sin(), game.sora.player.yaw.cos()],
            &candidates,
            manual,
            dt,
        );
    } else {
        state.holder = StableHolder::default();
        state.limitation = Some("Selected-source player targeting parameters unavailable");
    }
    selection(state, &candidates)
}

fn selection(state: &Targeting, candidates: &[Candidate<TargetId>]) -> Selection {
    let index = state.holder.index(candidates);
    let target = index.map(|index| candidates[index].shape);
    let mut shapes = candidates
        .iter()
        .map(|candidate| candidate.shape)
        .collect::<Vec<_>>();
    if let Some(index) = index {
        shapes.swap(0, index);
    }
    Selection {
        shapes,
        target,
        id: state.holder.target,
        locked: state.holder.state == State::Locked,
    }
}

/// `trap_player_lockon` (FUN_1403dd650): a script sets the lock-on's state
/// (0 none, 1 automatic, 2 locked) on the actor of spawn serial `serial`.
/// Mode 2 then reads as a lock by hand (its sound and 0x9e). Returns
/// whether the actor was found.
pub fn force(
    game: &Game,
    gallery: &enemy_gallery::EnemyGallery,
    state: &mut Targeting,
    mode: i32,
    serial: u16,
) -> bool {
    if mode == 0 {
        state.holder = StableHolder::default();
        return true;
    }
    let Some(actor) = gallery
        .actors
        .iter()
        .find(|a| serial != 0 && a.spawn_serial == serial)
        .map(|a| a.id)
    else {
        return false;
    };
    let candidates = candidates(game, gallery, None);
    let Some(key) = candidates
        .iter()
        .map(|c| c.key)
        .find(|k| matches!(k, TargetId::Gallery(id, _) if *id == actor))
    else {
        return false;
    };
    state.holder = StableHolder {
        state: if mode == 2 {
            State::Locked
        } else {
            State::Automatic
        },
        target: Some(key),
        timer: 0.,
    };
    true
}

/// Source attack acquisition/hold, preserving a manual lock's stable identity.
pub fn acquire(
    game: &Game,
    gallery: &enemy_gallery::EnemyGallery,
    state: &mut Targeting,
) -> Selection {
    let held = (state.holder.state == State::Locked)
        .then_some(state.holder.target)
        .flatten();
    let candidates = candidates(game, gallery, held);
    if let Some(params) = &gallery.target_params {
        state.holder.acquire(
            params,
            game.sora.player.position,
            [game.sora.player.yaw.sin(), game.sora.player.yaw.cos()],
            &candidates,
        );
        state.holder.hold(params);
    }
    selection(state, &candidates)
}

pub fn camera_anchor(
    game: &Game,
    gallery: &enemy_gallery::EnemyGallery,
    id: TargetId,
) -> Option<[f32; 3]> {
    match id {
        TargetId::Gallery(actor, ordinal) => {
            let Some(battle) = gallery
                .actors
                .iter()
                .find(|a| a.id == actor)?
                .battle
                .as_ref()
            else {
                return drawn_shape(gallery, actor, ordinal).map(|s| s.centre);
            };
            // FUN_1403bdbe0: the lock reference is keyed by the held TARGET
            // record's group: the camera anchor is the first live kind-7
            // record of that group (FUN_1403b5650 with kind 7), else the
            // shape FUN_1403be0f0 resolves the reference to.
            let group = battle
                .pose
                .targets
                .iter()
                .find(|s| s.ordinal == ordinal)?
                .group;
            let groups = battle.assets.default_groups;
            let anchor = battle
                .pose
                .camera
                .iter()
                .find(|shape| shape.group == group && battle.brain.group_on(group, groups));
            Some(
                anchor
                    .or_else(|| battle_held_shape(battle, ordinal))?
                    .centre
                    .to_array(),
            )
        }
        TargetId::Legacy(ordinal) => game
            .enemy
            .as_ref()
            .and_then(|rt| enemy_targets(rt).get(ordinal).map(|s| s.centre)),
        TargetId::Rival(slot) => rival_centre(game, slot),
    }
}

/// A rival Sora's TARGET centre, while he is there.
fn rival_centre(game: &Game, slot: u8) -> Option<[f32; 3]> {
    let r = game.rivals.iter().find(|r| r.slot == slot)?;
    Some(rival::rival_centre(r))
}

/// The dynamic camera-collision spheres of the gallery's live actors
/// (FUN_140167c20 collects them from every actor each time the camera clips),
/// capped at the executable's list size. FUN_1403b3e90 walks each object's
/// kind-18 entries through FUN_1403ba550, so a sphere whose group a script
/// or motion has switched off does not stop the camera.
pub fn camera_spheres(
    gallery: &enemy_gallery::EnemyGallery,
    to_world: impl Fn([f32; 3]) -> [f32; 3],
) -> Vec<follow_camera::Sphere> {
    gallery
        .actors
        .iter()
        .filter_map(|actor| actor.battle.as_ref())
        .flat_map(|battle| {
            let groups = battle.assets.default_groups;
            battle
                .pose
                .spheres
                .iter()
                .filter(move |shape| battle.brain.group_on(shape.group, groups))
        })
        .take(follow_camera::MAX_SPHERES)
        .map(|shape| follow_camera::Sphere {
            centre: to_world(shape.centre.to_array()),
            radius: shape.radius,
        })
        .collect()
}

/// The held target's actor still exists but can no longer be targeted: the
/// lock manager's release through FUN_1403ba260 (which plays se000 #8). A
/// vanished actor or a range release goes through FUN_1403dd280 silently.
pub fn untargetable_but_present(
    game: &Game,
    gallery: &enemy_gallery::EnemyGallery,
    id: TargetId,
) -> bool {
    match id {
        TargetId::Legacy(_) => game
            .enemy
            .as_ref()
            .is_some_and(|rt| rt.enabled && !rt.enemy.targetable()),
        TargetId::Gallery(actor, _) => {
            gallery
                .actors
                .iter()
                .find(|a| a.id == actor)
                .is_some_and(|a| match (&a.battle, &a.drawn_lock) {
                    (Some(battle), _) => !battle.brain.targetable(),
                    (None, Some(lock)) => lock.shapes.is_empty(),
                    (None, None) => false,
                })
        }
        TargetId::Rival(slot) => game
            .rivals
            .iter()
            .any(|r| r.slot == slot && r.fighter.vitals.hp <= 0),
    }
}

/// The HP pool a target shape names (its TARGET record's byte 1): 0 the
/// object's own HP. The lock manager stores it (+0x30) when it takes the
/// reference, from the shape FUN_1403be0f0 resolves it to then, which is the
/// reference's own entry (its group's first live shape); a manual lock that
/// outlives its group keeps that pool.
fn pool_index(gallery: &enemy_gallery::EnemyGallery, id: TargetId) -> u8 {
    match id {
        TargetId::Gallery(actor, ordinal) => gallery
            .actors
            .iter()
            .find(|a| a.id == actor)
            .and_then(|a| a.battle.as_ref())
            .and_then(|battle| battle.pose.targets.iter().find(|s| s.ordinal == ordinal))
            .map_or(0, |shape| shape.parts),
        TargetId::Legacy(_) | TargetId::Rival(_) => 0,
    }
}

/// A target's HP pool, live: current and maximum HP of an enabled,
/// targetable actor; a shape naming a pool above 0 reads that pool
/// (FUN_1403dd440: the target sheet's pool `index * 12`, +0 HP, +4 max).
fn hp_pool(game: &Game, gallery: &enemy_gallery::EnemyGallery, id: TargetId) -> Option<(i32, i32)> {
    let pool = pool_index(gallery, id);
    match id {
        TargetId::Legacy(_) => {
            let rt = game
                .enemy
                .as_ref()
                .filter(|rt| rt.enabled && rt.enemy.targetable())?;
            Some((rt.enemy.hp, rt.enemy.stats.max_hp))
        }
        TargetId::Gallery(id, _) => {
            let actor = gallery.actors.iter().find(|actor| actor.id == id)?;
            let Some(battle) = &actor.battle else {
                // A party guest's copy of the host's enemy: the host's HP.
                let lock = actor.drawn_lock.as_ref()?;
                return (!lock.shapes.is_empty()).then_some((lock.hp, lock.max_hp));
            };
            let battle = Some(battle).filter(|battle| battle.brain.targetable())?;
            match pool {
                0 => Some((battle.brain.hp(), battle.assets.stats.max_hp)),
                pool => battle.brain.pool(usize::from(pool)),
            }
        }
        TargetId::Rival(slot) => {
            let r = game.rivals.iter().find(|r| r.slot == slot)?;
            let v = &r.fighter.vitals;
            (v.hp > 0).then_some((v.hp, v.target.max_hp))
        }
    }
}

/// The held pool's damage events: FUN_1403d2eb0 / FUN_1403d2c50 pass a hit
/// on only when the lock manager's target and pool index are the hit's.
fn hp_events(gallery: &enemy_gallery::EnemyGallery, id: TargetId) -> Vec<i32> {
    let pool = pool_index(gallery, id);
    match id {
        TargetId::Gallery(id, _) => gallery
            .actors
            .iter()
            .find(|actor| actor.id == id)
            .and_then(|actor| actor.battle.as_ref())
            .map(|battle| {
                battle
                    .hp_events
                    .iter()
                    .filter(|(p, _)| *p == pool)
                    .map(|(_, hp)| *hp)
                    .collect()
            })
            .unwrap_or_default(),
        TargetId::Legacy(_) | TargetId::Rival(_) => Vec::new(),
    }
}

/// Whether the shape's HP pool is the primary one (TARGET record byte 1 is 0).
fn flagged(gallery: &enemy_gallery::EnemyGallery, id: TargetId) -> bool {
    match id {
        TargetId::Gallery(actor, _) => gallery
            .actors
            .iter()
            .find(|a| a.id == actor)
            .and_then(|a| a.battle.as_ref())
            .is_some_and(|b| b.brain.carries()),
        TargetId::Legacy(_) | TargetId::Rival(_) => false,
    }
}

fn primary_pool(gallery: &enemy_gallery::EnemyGallery, id: TargetId) -> bool {
    pool_index(gallery, id) == 0
}

/// What FUN_1403dd440 would show for the current target: the owner has Scan
/// (ability word bit 19, equipped through the selected source's item table)
/// and the target is a live actor; the gauge shows the HP pool the held
/// shape names.
pub struct ScanView {
    pub id: TargetId,
    /// Manual lock (state 2) rather than the automatic target (state 1).
    pub manual: bool,
    pub hp: i32,
    pub max_hp: i32,
    /// The HP pool the held shape names (0 the object's own).
    pub pool: u8,
    /// The HP after each hit this tick (empty when the actor reports none);
    /// every one is its own damage event, a zero-damage hit included.
    pub events: Vec<i32>,
}

pub fn scan_view(
    game: &Game,
    gallery: &enemy_gallery::EnemyGallery,
    state: &Targeting,
) -> Option<ScanView> {
    // [Duel rule] The other Sora's HP stays on the Scan gauge for the whole
    // duel, Scan equipped or not, down to zero at a knock-out.
    if game.versus
        && let Some(r) = game.rivals.first()
    {
        let v = &r.fighter.vitals;
        return Some(ScanView {
            id: TargetId::Rival(r.slot),
            manual: false,
            hp: v.hp.max(0),
            max_hp: v.target.max_hp,
            pool: 0,
            events: Vec::new(),
        });
    }
    let equipped = game
        .sora_record
        .ability_source
        .items
        .get(&SCAN_ITEM)
        .is_some_and(|&(bit, _)| bit == SCAN_BIT)
        && game.sora.player.abilities.has(SCAN_BIT);
    if !equipped {
        return None;
    }
    let id = state.holder.target?;
    let (hp, max_hp) = hp_pool(game, gallery, id)?;
    Some(ScanView {
        id,
        manual: state.holder.state == State::Locked,
        hp,
        max_hp,
        pool: pool_index(gallery, id),
        events: hp_events(gallery, id),
    })
}

/// The reticle's inputs (FUN_1403dd770): the held target's TARGET shape centre
/// in game world space and how it is held (auto or manual, primary pool).
pub fn reticle_view(
    game: &Game,
    gallery: &enemy_gallery::EnemyGallery,
    state: &Targeting,
) -> Option<(visual::lock_on::Held, [f32; 3])> {
    if state.holder.state == State::None {
        return None;
    }
    let id = state.holder.target?;
    hp_pool(game, gallery, id)?;
    let (centre, key) = match id {
        TargetId::Legacy(ordinal) => (
            game.enemy
                .as_ref()
                .and_then(|rt| enemy_targets(rt).get(ordinal).map(|s| s.centre))?,
            1 << 40 | ordinal as u64,
        ),
        TargetId::Gallery(actor, ordinal) => (
            match gallery
                .actors
                .iter()
                .find(|a| a.id == actor)?
                .battle
                .as_ref()
            {
                Some(battle) => battle_held_shape(battle, ordinal).map(|s| s.centre.to_array())?,
                None => drawn_shape(gallery, actor, ordinal)?.centre,
            },
            (actor & 0xff_ffff) << 16 | (ordinal as u64 & 0xffff),
        ),
        TargetId::Rival(slot) => (rival_centre(game, slot)?, 2 << 40 | u64::from(slot)),
    };
    Some((
        visual::lock_on::Held {
            key,
            manual: state.holder.state == State::Locked,
            primary_pool: primary_pool(gallery, id),
            // FUN_1403dd770: the side panel for a battle object holding
            // medals or presents. [U] Nothing the room runs sets the
            // manager's hide flag.
            flagged: flagged(gallery, id),
            ..visual::lock_on::Held::default()
        },
        to_world(centre),
    ))
}

/// Drives the gauge like the lock manager: a new target, or the same target
/// changing between the automatic and the manual lock (FUN_1403dcd70 releases
/// and re-creates it), re-creates it from the pool (FUN_1403dd440); the same target's
/// HP falling is a damage event (FUN_1403dcc10, with the trail) and rising a
/// heal (FUN_1403dcbb0).
#[derive(Default)]
pub struct ScanTracker {
    shown: Option<(TargetId, bool, i32)>,
}

impl ScanTracker {
    /// The target the gauge shows.
    pub fn shown_id(&self) -> Option<TargetId> {
        self.shown.map(|s| s.0)
    }

    pub fn step(
        &mut self,
        gauge: &mut EnemyGauge,
        seq: &sprite_sequence::Sequence,
        slots: &visual::hud_slots::HudSlots,
        view: Option<ScanView>,
    ) {
        match (self.shown, view) {
            (_, None) => {
                if self.shown.take().is_some() {
                    gauge.hide();
                }
            }
            (Some((id, manual, hp)), Some(view)) if id == view.id && manual == view.manual => {
                // Each reported hit is an event of its own (FUN_1403dcc10 for
                // delta < 1, FUN_1403dcbb0 above); any change they do not
                // explain is applied as one more.
                let mut known = hp;
                for &after in &view.events {
                    if after <= known {
                        gauge.damage(seq, after);
                    } else {
                        gauge.set_hp(seq, after);
                    }
                    known = after;
                }
                match view.hp.cmp(&known) {
                    std::cmp::Ordering::Less => gauge.damage(seq, view.hp),
                    std::cmp::Ordering::Greater => gauge.set_hp(seq, view.hp),
                    std::cmp::Ordering::Equal => {}
                }
                self.shown = Some((id, manual, view.hp));
            }
            (_, Some(view)) => {
                gauge.hide();
                gauge.show(seq, view.hp, view.max_hp);
                self.shown = Some((view.id, view.manual, view.hp));
            }
        }
        gauge.update(seq, slots);
    }
}

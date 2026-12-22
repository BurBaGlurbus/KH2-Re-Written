//! Bounded debug-room fight exercise. It checks actual damage dispatch and
//! source-driven action progress; it does not establish installed equivalence.
use super::camp_menu::CampRes;
use super::room_state::Game;
use super::{
    area_enemies, debug_menu, drive_room, enemy_battle, enemy_combat, enemy_gallery, enemy_target,
};
use bevy::prelude::*;
use std::collections::HashMap;

pub const END: u64 = 1800;
pub const CAPTURES: &[u64] = &[100, 160, 200, 250, 320, 600, 800, 1100, 1400, 1800];
const DEFAULT_MODELS: &[&str] = &["M_EX020", "M_EX990", "M_EX010"];

/// `KH2RW_TOUR_ROSTER=1`: every enemy that can fight, one after another
/// (`KH2RW_TOUR_MODELS` narrows the list). Each gets [`ROSTER_SLOT`] ticks:
/// summoned 250 in front of Sora (healed below a third), its AI on, Sora still until
/// [`ROSTER_ATTACK`], then attacking every 20 ticks, a summary at the end.
pub fn roster() -> bool {
    visual::env::is_set("KH2RW_TOUR_ROSTER")
}
/// The roster and the area run take every reaction command an enemy offers
/// (Triangle every 10 ticks while one shows) [tour setup].
pub fn presses_reactions() -> bool {
    roster() || area_enemies::enabled()
}
/// The tick's Triangle while an enemy's command shows: the roster presses
/// every tick (a command can show for one tick, and Sora's command windows
/// are short; Attack is held meanwhile); the area run keeps its every 10
/// ticks unless `KH2RW_TOUR_RC_MASH` asks it to do as the roster does.
pub fn reaction_press(tick: u64) -> bool {
    mashes() || tick.is_multiple_of(10)
}
pub fn mashes() -> bool {
    roster() || visual::env::is_set("KH2RW_TOUR_RC_MASH")
}
const ROSTER_SLOT: u64 = 720;
/// `KH2RW_TOUR_SLOT=<ticks>`: a longer roster slot (the act sweep needs
/// one).
fn roster_slot() -> u64 {
    visual::env::var("KH2RW_TOUR_SLOT")
        .map(str::to_owned)
        .and_then(|v| v.parse().ok())
        .unwrap_or(ROSTER_SLOT)
}
const ROSTER_ENABLE: u64 = 10;
const ROSTER_ATTACK: u64 = 390;

/// The tour ends itself when the roster is done.
pub fn end() -> u64 {
    if roster() {
        u64::MAX / 2
    } else if super::drive_tour::enabled() {
        // The Drive tour ends itself once its forms are done.
        visual::env::var("KH2RW_TOUR_END")
            .map(str::to_owned)
            .and_then(|v| v.parse().ok())
            .unwrap_or(40_000)
    } else if area_enemies::enabled() {
        // `KH2RW_TOUR_END`: a longer area run.
        visual::env::var("KH2RW_TOUR_END")
            .map(str::to_owned)
            .and_then(|v| v.parse().ok())
            .unwrap_or(END)
    } else {
        END
    }
}
/// `KH2RW_TOUR_CAPTURE_TICKS=<tick>,...`: the shots at these ticks instead
/// of [`CAPTURES`] [tour setup].
pub fn captures() -> Vec<u64> {
    if let Some(list) = visual::env::var("KH2RW_TOUR_CAPTURE_TICKS") {
        list.split(',')
            .filter_map(|t| t.trim().parse().ok())
            .collect()
    } else if roster() {
        Vec::new()
    } else if super::drive_tour::enabled() {
        // The Drive tour asks for its shots as its forms come.
        vec![300]
    } else {
        CAPTURES.to_vec()
    }
}
/// Sora's Attack press (the plain tour: every 20 ticks from 700 to 1300).
pub fn attack_pressed(tick: u64) -> bool {
    // `KH2RW_TOUR_TAP_ATTACK=<n>`: Attack every n ticks whatever shows, so a
    // command a script put in the Attack row is taken (a large n keeps Sora
    // from closing in) [tour setup].
    if let Some(n) = visual::env::var("KH2RW_TOUR_TAP_ATTACK")
        .map(str::to_owned)
        .and_then(|v| v.parse::<u64>().ok())
        .filter(|&n| n > 0)
        && (roster() || area_enemies::enabled())
    {
        return tick >= 300 && tick.is_multiple_of(n);
    }
    if roster() {
        let start = ROSTER_START.load(std::sync::atomic::Ordering::Relaxed);
        tick >= start + ROSTER_ATTACK
            && tick.is_multiple_of(20)
            && !OFFER_SHOWN.load(std::sync::atomic::Ordering::Relaxed)
    } else if area_enemies::enabled() {
        tick >= 300
            && tick.is_multiple_of(20)
            && !(mashes() && OFFER_SHOWN.load(std::sync::atomic::Ordering::Relaxed))
    } else {
        (700..1300).contains(&tick) && tick.is_multiple_of(20)
    }
}

/// `KH2RW_TOUR_GUARD=<n>`: Sora guards every n ticks, so an enemy whose
/// attack his Guard repels plays its reflect motion (the Samurai's Duel
/// Stance comes in one) [tour setup].
pub fn guard_pressed(tick: u64) -> bool {
    visual::env::var("KH2RW_TOUR_GUARD")
        .map(str::to_owned)
        .and_then(|v| v.parse::<u64>().ok())
        .filter(|&n| n > 0)
        .is_some_and(|n| tick >= 300 && tick.is_multiple_of(n))
}

/// An enemy's reaction command shows: the roster holds its Attack presses
/// so Sora's command windows open for Triangle, as a player would
/// [tour setup].
static OFFER_SHOWN: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
pub fn set_offer_shown(shown: bool) {
    OFFER_SHOWN.store(shown, std::sync::atomic::Ordering::Relaxed);
}

/// The tick the running roster slot started (for Sora's presses).
static ROSTER_START: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(u64::MAX / 4);

/// What one roster slot saw.
#[derive(Default)]
struct Slot {
    entry: usize,
    start: u64,
    /// The AI was asked for; the summary was written.
    enabling: bool,
    summarized: bool,
    acts: Vec<String>,
    motions: std::collections::BTreeSet<usize>,
    incoming: u64,
    outgoing: u64,
    orbs: usize,
    spawn: Option<[f32; 3]>,
    travelled: f32,
    closest: f32,
    died: Option<u64>,
    fault: Option<String>,
}

/// The models the tour summons: `KH2RW_TOUR_MODELS=N_HB630` (comma
/// separated) replaces the three ordinary enemies, for one-boss runs.
fn models() -> Vec<String> {
    match std::env::var("KH2RW_TOUR_MODELS") {
        Ok(list) if !list.is_empty() => list.split(',').map(str::to_owned).collect(),
        _ => DEFAULT_MODELS.iter().map(|m| (*m).to_owned()).collect(),
    }
}

#[derive(Resource, Default)]
pub struct Checks {
    scan_hidden: bool,
    scan_locked: bool,
    lock_released: bool,
    /// The lock before the tour's cycle press, and whether the press moved
    /// it to another actor while it stayed locked.
    before_cycle: Option<enemy_target::TargetId>,
    cycled: bool,
    /// The roster's catalog entries still to run, and the one running.
    queue: Option<std::collections::VecDeque<usize>>,
    slot: Option<Slot>,
    ran: u32,
    clean: u32,
    /// The area run's view of each model and each actor.
    models: std::collections::BTreeMap<String, ModelStats>,
    tracks: HashMap<u64, ActorTrack>,
}

/// What an area run saw of one model, over all its actors.
#[derive(Default)]
struct ModelStats {
    actors: std::collections::BTreeSet<u64>,
    acts: std::collections::BTreeSet<String>,
    motions: std::collections::BTreeSet<usize>,
    /// Motions the script played that have no clip.
    no_clip: std::collections::BTreeSet<usize>,
    faults: std::collections::BTreeSet<String>,
    unsupported: std::collections::BTreeSet<&'static str>,
    services: std::collections::BTreeSet<&'static str>,
    motion_events: std::collections::BTreeSet<String>,
    /// How far an actor rose or sank from where it began.
    rise: f32,
    sink: f32,
    travelled: f32,
    /// The longest one actor stayed on one motion in place, and where.
    longest_still: u64,
    still_in: String,
    non_finite: bool,
    died: u32,
}

/// One actor from tick to tick.
struct ActorTrack {
    start: [f32; 3],
    last: [f32; 3],
    motion: usize,
    since: u64,
    alive: bool,
}

/// Every tick of an area run: what each actor does.
fn area_track(game: &mut Game, gallery: &enemy_gallery::EnemyGallery, checks: &mut Checks) {
    let tick = game.tick;
    if tick >= 20 {
        // Sora takes the hits but is topped up before he falls.
        let v = &mut game.sora.vitals;
        if v.hp * 3 < v.target.max_hp && !(v.hp == 0 && visual::env::is_set("KH2RW_TOUR_FALL")) {
            v.hp = v.target.max_hp;
        }
    }
    for a in &gallery.actors {
        let Some(b) = a.battle.as_ref() else {
            continue;
        };
        let model = gallery.catalog.entries[a.entry].model_name.clone();
        let stats = checks.models.entry(model).or_default();
        stats.actors.insert(a.id);
        let at = b.brain.position();
        let motion = b.brain.motion();
        let alive = b.brain.alive();
        let track = checks.tracks.entry(a.id).or_insert(ActorTrack {
            start: at,
            last: at,
            motion,
            since: tick,
            alive,
        });
        if !at.iter().all(|v| v.is_finite()) {
            stats.non_finite = true;
            continue;
        }
        let d = [
            at[0] - track.last[0],
            at[1] - track.last[1],
            at[2] - track.last[2],
        ];
        let step = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
        stats.travelled += step;
        stats.rise = stats.rise.max(at[1] - track.start[1]);
        stats.sink = stats.sink.max(track.start[1] - at[1]);
        if motion != track.motion || step > 0.01 || !alive {
            track.motion = motion;
            track.since = tick;
        } else if tick - track.since > stats.longest_still {
            stats.longest_still = tick - track.since;
            stats.still_in = format!("{} motion {motion}", b.brain.description());
        }
        track.last = at;
        if track.alive && !alive {
            stats.died += 1;
        }
        track.alive = alive;
        if alive {
            stats.acts.insert(b.brain.description());
            stats.motions.insert(motion);
        }
        if let Some(e) = b
            .error
            .clone()
            .or_else(|| b.brain.fault())
            .or(a.error.clone())
        {
            stats.faults.insert(e);
        }
        if let enemy_battle::Brain::Script(s) = &b.brain {
            if alive && !s.has_clip() {
                stats.no_clip.insert(motion);
            }
            stats.unsupported.extend(s.unsupported.iter().copied());
            stats.services.extend(s.services.iter().copied());
            stats.motion_events.extend(
                s.motion_events
                    .iter()
                    .map(|&(r, k)| format!("{}{k}", if r { "range " } else { "frame " })),
            );
        }
    }
    if tick == end() {
        let models = std::mem::take(&mut checks.models);
        for (model, s) in models {
            game.event(
                serde_json::json!({"event":"area_enemy_model","tick":tick,"model":model,
                "actors":s.actors.len(),"died":s.died,"acts":s.acts,"motions":s.motions,
                "no_clip":s.no_clip,"faults":s.faults,"unsupported":s.unsupported,
                "services":s.services,"motion_events":s.motion_events,"rise":s.rise,"sink":s.sink,
                "travelled":s.travelled,"longest_still":s.longest_still,"still_in":s.still_in,
                "non_finite":s.non_finite}),
            );
        }
    }
}

/// With `KH2RW_AREA_ENEMIES` the tour is the area's own enemies
/// (`area_enemies`): their state at checkpoints and a verdict at the end
/// (every placed actor fought without a fault).
/// [Tour setup] `KH2RW_TOUR_CAST=<ticks>`: Sora casts Thunder, Blizzard and Fire
/// in turn, one every that many ticks, for the fights that turn on magic
/// (B_CA050's medals). `KH2RW_TOUR_CAST_MAGNET=1` casts Magnet each time
/// instead, for the enemies' pull reaction (class 5), and
/// `KH2RW_TOUR_CAST_REFLECT=1` Reflect, whose shield turns their attacks.
pub fn cast(tick: u64) -> Option<u8> {
    use player::magic;
    let every = visual::env::var("KH2RW_TOUR_CAST")
        .map(str::to_owned)?
        .parse::<u64>()
        .ok()
        .filter(|&n| n != 0)?;
    if visual::env::is_set("KH2RW_TOUR_CAST_MAGNET") {
        return tick.is_multiple_of(every).then_some(magic::MAGNET);
    }
    if visual::env::is_set("KH2RW_TOUR_CAST_REFLECT") {
        return tick.is_multiple_of(every).then_some(magic::REFLECT);
    }
    tick.is_multiple_of(every)
        .then(|| [magic::THUNDER, magic::BLIZZARD, magic::FIRE][(tick / every % 3) as usize])
}

/// [Tour setup] `KH2RW_TOUR_LOW=<tick>`: Sora stops falling, and at that tick
/// each boss drops to 1 HP, so the run reaches its death and the mission's
/// clear (a finisher must still land the last blow).
/// `KH2RW_TOUR_ACT_SWEEP=<ticks>`: every so many ticks each script actor
/// starts the next act of its own table (all but death, leaving, freeze and
/// event acts), so a run reaches the states its reaction commands come in;
/// each start is logged [tour setup].
fn act_sweep(game: &mut Game, gallery: &mut enemy_gallery::EnemyGallery, since: u64) {
    let Some(every) = visual::env::var("KH2RW_TOUR_ACT_SWEEP")
        .map(str::to_owned)
        .and_then(|v| v.parse::<u64>().ok())
        .filter(|&n| n > 0)
    else {
        return;
    };
    // The swept enemies stay up so every act gets its turn.
    for b in gallery.actors.iter_mut().filter_map(|a| a.battle.as_mut()) {
        if b.brain.hp() <= 3
            && let enemy_battle::Brain::Script(s) = &mut b.brain
            && !s.boss()
        {
            s.set_hp(40);
        }
    }
    if !since.is_multiple_of(every) {
        return;
    }
    // A reaction command's sequence (Sora held in a capture) runs to its end
    // first: a forced act would cut the boss's half of it (B_EX400's Merge
    // throw, 300 frames of motion 151 before its vanish).
    if matches!(game.sora.player.action, player::Action::Scripted(_)) {
        return;
    }
    let step = (since / every) as usize;
    let tick = game.tick;
    // `KH2RW_TOUR_ACT_ACTOR=<id>`: only that actor (a fight's second copy of
    // a boss left to its own script).
    let actor: Option<u32> = visual::env::var("KH2RW_TOUR_ACT_ACTOR")
        .map(str::to_owned)
        .and_then(|v| v.parse().ok());
    for a in gallery.actors.iter_mut() {
        if actor.is_some_and(|id| id != a.id as u32) {
            continue;
        }
        let Some(b) = a.battle.as_mut() else { continue };
        let enemy_battle::Brain::Script(s) = &mut b.brain else {
            continue;
        };
        // `KH2RW_TOUR_ACTS=<act,...>`: only these acts, where the actor has
        // them.
        let only: Vec<Vec<u8>> = std::env::var("KH2RW_TOUR_ACTS")
            .map(|l| l.split(',').map(|n| n.as_bytes().to_vec()).collect())
            .unwrap_or_default();
        let names: Vec<Vec<u8>> = s
            .act_names()
            .into_iter()
            .filter(|n| only.is_empty() || only.contains(n))
            .filter(|n| {
                !n.is_empty()
                    && !["dead", "leave", "freeze", "event"]
                        .iter()
                        .any(|skip| n.as_slice() == skip.as_bytes())
            })
            .collect();
        if names.is_empty() {
            continue;
        }
        let name = &names[step % names.len()];
        s.start_act(name);
        game.event(
            serde_json::json!({"event":"tour_act_sweep","tick":tick,"actor":a.id,
            "act":String::from_utf8_lossy(name)}),
        );
    }
}

/// `KH2RW_TOUR_KEEP=<distance>`: Sora is put back to that distance from the
/// nearest script actor whenever he is farther (a player walking in) [tour
/// setup]. `KH2RW_TOUR_KEEP_CYCLE=<model>:<ticks>`: instead, from the
/// actors of that model in turn, the next one every that many ticks (a
/// player trying each of Space Paranoids' twenty F_TR020 cores).
fn keep_near(game: &mut Game, gallery: &enemy_gallery::EnemyGallery) {
    let Some(keep) = visual::env::var("KH2RW_TOUR_KEEP")
        .map(str::to_owned)
        .and_then(|v| v.parse::<f32>().ok())
    else {
        return;
    };
    let sora = game.sora.player.position;
    let flat = |p: [f32; 3]| ((p[0] - sora[0]).powi(2) + (p[2] - sora[2]).powi(2)).sqrt();
    // `KH2RW_TOUR_FETCH`: Sora first steps onto the nearest box resting on
    // the ground (Halloween Town's presents) [tour setup].
    if visual::env::is_set("KH2RW_TOUR_FETCH")
        && let Some(p) = game.enemy.as_ref().and_then(|e| {
            e.drops
                .iter()
                .filter(|d| d.rested && d.flight.is_none())
                .map(|d| d.position)
                .min_by(|a, b| flat(*a).total_cmp(&flat(*b)))
        })
    {
        let pos = &mut game.sora.player.position;
        pos[0] = p[0];
        pos[2] = p[2];
        return;
    }
    let cycle = visual::env::var("KH2RW_TOUR_KEEP_CYCLE").and_then(|v| {
        let (model, ticks) = v.split_once(':')?;
        Some((
            model.to_owned(),
            ticks.parse::<u64>().ok().filter(|&t| t > 0)?,
        ))
    });
    let nearest = if let Some((model, ticks)) = &cycle {
        let of_model: Vec<[f32; 3]> = gallery
            .actors
            .iter()
            .filter(|a| gallery.catalog.entries[a.entry].model_name == *model)
            .filter_map(|a| a.battle.as_ref())
            .filter(|b| b.brain.alive())
            .map(|b| b.brain.position())
            .collect();
        (!of_model.is_empty()).then(|| of_model[(game.tick / *ticks) as usize % of_model.len()])
    } else {
        gallery
            .actors
            .iter()
            .filter_map(|a| a.battle.as_ref())
            .filter(|b| matches!(b.brain, enemy_battle::Brain::Script(_)) && b.brain.alive())
            .map(|b| b.brain.position())
            .min_by(|a, b| flat(*a).total_cmp(&flat(*b)))
    };
    // `KH2RW_TOUR_KEEP_AIM=<model,...>:<act>[:<act>,...]`: while an actor
    // of those models is in the first act (Halloween Town's trio fainted),
    // Sora stands on the far side of the nearest actor of the cycle's model
    // from it, facing it, so what he knocks flies at it (the catch boxes);
    // otherwise he keeps near the nearest of those actors not in the acts
    // after it (fighting the ones not caught) [tour setup].
    if let Some((models, act, skip)) = visual::env::var("KH2RW_TOUR_KEEP_AIM").and_then(|v| {
        let mut parts = v.split(':');
        let models: Vec<String> = parts.next()?.split(',').map(str::to_owned).collect();
        let act = parts.next()?.to_owned();
        let skip: Vec<String> = parts
            .next()
            .map(|l| l.split(',').map(str::to_owned).collect())
            .unwrap_or_default();
        Some((models, act, skip))
    }) {
        let aimed = |want_act: bool| {
            gallery
                .actors
                .iter()
                .filter(|a| models.contains(&gallery.catalog.entries[a.entry].model_name))
                .filter_map(|a| a.battle.as_ref())
                .filter(|b| {
                    let now = b.brain.description();
                    b.brain.alive()
                        && (now == act) == want_act
                        && (want_act || !skip.contains(&now))
                })
                .map(|b| b.brain.position())
                .min_by(|a, b| flat(*a).total_cmp(&flat(*b)))
        };
        let tool = cycle.as_ref().and_then(|(model, _)| {
            let g = aimed(true)?;
            gallery
                .actors
                .iter()
                .filter(|a| gallery.catalog.entries[a.entry].model_name == *model)
                .filter_map(|a| a.battle.as_ref())
                .map(|b| b.brain.position())
                .min_by(|a, b| {
                    let d = |q: &[f32; 3]| (q[0] - g[0]).hypot(q[2] - g[2]);
                    d(a).total_cmp(&d(b))
                })
                .map(|p| (p, g))
        });
        if let Some((p, g)) = tool {
            let (dx, dz) = (p[0] - g[0], p[2] - g[2]);
            let len = dx.hypot(dz).max(1e-3);
            let player = &mut game.sora.player;
            player.position[0] = p[0] + dx / len * keep;
            player.position[2] = p[2] + dz / len * keep;
            player.yaw = (-dx).atan2(-dz);
            return;
        }
        if let Some(p) = aimed(false).or_else(|| aimed(true))
            && flat(p) > keep
        {
            let d = flat(p);
            let pos = &mut game.sora.player.position;
            pos[0] = p[0] + (sora[0] - p[0]) * keep / d;
            pos[2] = p[2] + (sora[2] - p[2]) * keep / d;
        }
        return;
    }
    if let Some(p) = nearest
        && flat(p) > keep
    {
        let d = flat(p);
        let pos = &mut game.sora.player.position;
        pos[0] = p[0] + (sora[0] - p[0]) * keep / d;
        pos[2] = p[2] + (sora[2] - p[2]) * keep / d;
    }
}

fn area_low(game: &mut Game, gallery: &mut enemy_gallery::EnemyGallery) {
    let Some(at) = visual::env::var("KH2RW_TOUR_LOW")
        .map(str::to_owned)
        .and_then(|v| v.parse::<u64>().ok())
    else {
        return;
    };
    let v = &mut game.sora.vitals;
    if v.hp * 3 < v.target.max_hp {
        v.hp = v.target.max_hp;
    }
    let mp = &mut game.sora.player.mp;
    if visual::env::is_set("KH2RW_TOUR_CAST") && mp.cur * 2 < mp.max {
        mp.cur = mp.max;
    }
    // `KH2RW_TOUR_LOW_PERCENT=<p>`: bosses drop to that share of their pool
    // 0 instead of 1 HP, for the late phases of a fight [tour setup].
    let percent = visual::env::var("KH2RW_TOUR_LOW_PERCENT")
        .map(str::to_owned)
        .and_then(|v| v.parse::<i32>().ok());
    if game.tick >= at && game.tick.is_multiple_of(60) {
        for b in gallery.actors.iter_mut().filter_map(|a| a.battle.as_mut()) {
            let enemy_battle::Brain::Script(s) = &b.brain else {
                continue;
            };
            if !s.boss() {
                continue;
            }
            let low = match (percent, s.pool(0)) {
                (Some(p), Some((_, max))) => (max * p / 100).max(1),
                _ => 1,
            };
            if b.brain.hp() > low {
                b.brain.set_hp(low);
            }
        }
    }
}

fn area_checkpoints(game: &mut Game, gallery: &enemy_gallery::EnemyGallery) {
    let tick = game.tick;
    if !(tick.is_multiple_of(300) || tick == end()) {
        return;
    }
    let actors: Vec<_> = gallery
        .actors
        .iter()
        .map(|a| {
            let battle = a.battle.as_ref().map(|b| {
                let centres = |shapes: &mut dyn Iterator<Item = &enemy_combat::WorldShape>| {
                    shapes
                        .map(|s| [s.group as f32, s.centre.x, s.centre.y, s.centre.z, s.radius])
                        .collect::<Vec<_>>()
                };
                let p = &b.pose;
                serde_json::json!({"hp":b.brain.hp(),"alive":b.brain.alive(),
                    "body":centres(&mut p.body.iter()),"targets":centres(&mut p.targets.iter()),
                    "reactions":centres(&mut p.reactions.iter().map(|(s, ..)| s)),
                    "attacks":centres(&mut p.attacks.values().flatten()),
                    "act":b.brain.description(),"motion":b.brain.motion(),
                    "position":b.brain.position(),"error":b.error,"state":b.brain.boss_state()})
            });
            serde_json::json!({"actor":a.id,"model":gallery.catalog.entries[a.entry].model_name,
                "serial":a.spawn_serial,"error":a.error,"battle":battle})
        })
        .collect();
    let (incoming, outgoing) = (
        game.hit_state.enemy_incoming_hits,
        game.hit_state.enemy_outgoing_hits,
    );
    let sora = game.sora.player.position;
    game.event(serde_json::json!({"event":"area_enemies_checkpoint","tick":tick,
        "actors":actors,"sora":sora,"positive_damage_to_player":incoming,"positive_damage_to_enemies":outgoing}));
    if tick == end() {
        let pass = !gallery.actors.is_empty()
            && gallery
                .actors
                .iter()
                .filter(|a| !a.kind.scripts.is_empty())
                .all(|a| a.error.is_none() && a.battle.as_ref().is_some_and(|b| b.error.is_none()));
        game.unattended.autoplay_failed |= !pass;
        game.event(
            serde_json::json!({"event":"area_enemies_verdict","tick":tick,"pass":pass,
            "actors":gallery.actors.len(),"installed_comparison":"NOT RUN"}),
        );
    }
}

/// One tick of the roster (see [`roster`]).
fn roster_tick(game: &mut Game, gallery: &mut enemy_gallery::EnemyGallery, checks: &mut Checks) {
    let tick = game.tick;
    if tick < 20 {
        return;
    }
    // Sora takes the hits (so they show) but is topped up before he falls.
    let v = &mut game.sora.vitals;
    if v.hp * 3 < v.target.max_hp {
        v.hp = v.target.max_hp;
    }
    let queue = checks.queue.get_or_insert_with(|| {
        let only: Vec<String> = std::env::var("KH2RW_TOUR_MODELS")
            .map(|l| l.split(',').map(str::to_owned).collect())
            .unwrap_or_default();
        gallery
            .catalog
            .entries
            .iter()
            .enumerate()
            .filter(|(_, e)| {
                e.model_available
                    && e.motions_available
                    && enemy_battle::supported(e)
                    && e.object_id != enemy_battle::SEPHIROTH
                    && (only.is_empty() || only.contains(&e.model_name))
            })
            .map(|(k, _)| k)
            .collect()
    });
    // The field can stand still for a tick or more (a menu, a load), so the
    // steps go by the ticks since the slot started.
    if checks
        .slot
        .as_ref()
        .is_none_or(|s| s.summarized && tick >= s.start + roster_slot())
    {
        gallery.clear();
        let Some(entry) = queue.pop_front() else {
            let (ran, clean) = (checks.ran, checks.clean);
            game.event(serde_json::json!({"event":"enemy_roster_done","tick":tick,
                "ran":ran,"clean":clean,"installed_comparison":"NOT RUN"}));
            game.unattended.autoplay_end = tick;
            return;
        };
        let at = Vec3::from_array(game.sora.player.position) + Vec3::new(0., 0., 250.);
        gallery.queue_summon(entry, at, std::f32::consts::PI);
        ROSTER_START.store(tick, std::sync::atomic::Ordering::Relaxed);
        checks.slot = Some(Slot {
            entry,
            start: tick,
            closest: f32::MAX,
            orbs: game.enemy.as_ref().map_or(0, |rt| rt.orbs.len()),
            incoming: game.hit_state.enemy_incoming_hits,
            outgoing: game.hit_state.enemy_outgoing_hits,
            ..Default::default()
        });
        return;
    }
    let Some(slot) = checks.slot.as_mut() else {
        return;
    };
    let elapsed = tick - slot.start;
    // A summoned enemy's captures go into Sora's kit first (they are in it
    // before an area's enemies appear in play) [tour setup].
    if !slot.enabling
        && elapsed >= ROSTER_ENABLE
        && !game.drive.as_ref().is_some_and(|d| d.kit_pending())
        && let Some(id) = gallery.actors.first().map(|a| a.id)
    {
        slot.enabling = true;
        gallery.select(id);
        gallery.queue_battle();
    }
    let sora = game.sora.player.position;
    if let Some(actor) = gallery.actors.first() {
        if slot.fault.is_none() {
            slot.fault = actor
                .error
                .clone()
                .or_else(|| actor.battle.as_ref().and_then(|b| b.error.clone()));
        }
        if let Some(b) = actor.battle.as_ref() {
            let p = b.brain.position();
            let spawn = *slot.spawn.get_or_insert(p);
            slot.travelled = slot
                .travelled
                .max(((p[0] - spawn[0]).powi(2) + (p[2] - spawn[2]).powi(2)).sqrt());
            slot.closest = slot
                .closest
                .min(((p[0] - sora[0]).powi(2) + (p[2] - sora[2]).powi(2)).sqrt());
            let act = b.brain.description();
            if slot.acts.last() != Some(&act) && slot.acts.len() < 40 {
                slot.acts.push(act);
            }
            slot.motions.insert(b.brain.motion());
            if slot.died.is_none() && !b.brain.alive() {
                slot.died = Some(tick - slot.start);
            }
        }
    }
    if elapsed >= ROSTER_ATTACK {
        act_sweep(game, gallery, elapsed - ROSTER_ATTACK);
        keep_near(game, gallery);
    }
    let Some(slot) = checks.slot.as_mut() else {
        return;
    };
    if !slot.summarized && elapsed + 10 >= roster_slot() {
        slot.summarized = true;
        let e = &gallery.catalog.entries[slot.entry];
        let actor = gallery.actors.first();
        let (unsupported, services, motion_events): (Vec<_>, Vec<_>, Vec<_>) = actor
            .and_then(|a| a.battle.as_ref())
            .and_then(|b| match &b.brain {
                enemy_battle::Brain::Script(s) => Some((
                    s.unsupported.iter().copied().collect(),
                    s.services.iter().copied().collect(),
                    s.motion_events
                        .iter()
                        .map(|&(r, k)| format!("{}{k}", if r { "range " } else { "frame " }))
                        .collect(),
                )),
                _ => None,
            })
            .unwrap_or_default();
        let enabled = actor.is_some_and(|a| a.battle.is_some());
        if !enabled && slot.fault.is_none() {
            // The summon or the AI's load failed; the gallery says why.
            slot.fault = Some(gallery.status.clone());
        }
        let incoming = game.hit_state.enemy_incoming_hits - slot.incoming;
        let outgoing = game.hit_state.enemy_outgoing_hits - slot.outgoing;
        let orbs = game
            .enemy
            .as_ref()
            .map_or(0, |rt| rt.orbs.len())
            .saturating_sub(slot.orbs);
        checks.ran += 1;
        let clean = enabled && slot.fault.is_none();
        checks.clean += u32::from(clean);
        game.event(serde_json::json!({"event":"enemy_roster_slot","tick":tick,
            "model":e.model_name,"object":e.object_id,"name":e.name,"type":e.object_type,
            "enabled":enabled,"fault":slot.fault,"acts":slot.acts,
            "motions":slot.motions,"hits_on_sora":incoming,"hits_on_enemy":outgoing,
            "orbs":orbs,"died_after":slot.died,"travelled":slot.travelled,
            "closest_to_sora":slot.closest,"unsupported":unsupported,"services":services,
            "motion_events":motion_events}));
    }
}

/// The lock is engaged at 150 and toggled off at 180; the cycle presses
/// land between: right, then left if right found no other actor.
const CYCLE: u64 = 165;
const CYCLE_AGAIN: u64 = 170;
/// Logical bits of the cycle presses (`enemy_target::cycle_direction`).
const CYCLE_LEFT: u64 = 1 << 36;
const CYCLE_RIGHT: u64 = 1 << 37;

pub fn tick(
    mut game: ResMut<Game>,
    mut gallery: ResMut<enemy_gallery::EnemyGallery>,
    mut debug: ResMut<debug_menu::DebugMenu>,
    mut camp: Option<ResMut<CampRes>>,
    mut checks: ResMut<Checks>,
    mut targeting: ResMut<enemy_target::Targeting>,
) {
    if !game.tours.enemy_battle {
        return;
    }
    // `KH2RW_TOUR_BODY=<model>`: Sora wears that body (Roxas, lion Sora)
    // from tick 5, as the place's story would have him [tour setup].
    if game.tick == 5
        && let Ok(model) = std::env::var("KH2RW_TOUR_BODY")
        && let Some(id) = game.drive.as_ref().and_then(|d| {
            d.src
                .outfits
                .iter()
                .find(|o| o.model == model)
                .map(|o| o.object_id)
        })
    {
        drive_room::set_outfit(&mut game, Some(id));
        game.event(serde_json::json!({"event":"tour_body","model":model,"object":id}));
    }
    if roster() {
        roster_tick(&mut game, &mut gallery, &mut checks);
        return;
    }
    if area_enemies::enabled() {
        let since = game.tick.saturating_sub(300);
        if game.tick >= 300 {
            act_sweep(&mut game, &mut gallery, since);
            keep_near(&mut game, &gallery);
        }
        area_low(&mut game, &mut gallery);
        area_track(&mut game, &gallery, &mut checks);
        area_checkpoints(&mut game, &gallery);
        return;
    }
    let tick = game.tick;
    if tick == 5 {
        for (model, offset) in models().iter().zip([
            Vec3::new(-80., 0., 150.),
            Vec3::new(80., 0., 180.),
            Vec3::new(150., 0., 250.),
        ]) {
            if let Some(entry) = gallery.catalog.entries.iter().position(|e| {
                e.model_name == model.as_str() && e.model_available && e.motions_available
            }) {
                let at = Vec3::from_array(game.sora.player.position) + offset;
                gallery.queue_summon(entry, at, std::f32::consts::PI);
                game.event(serde_json::json!({"event":"enemy_combat_tour_summon",
                    "tick":tick,"model":model,"debug_position":at.to_array(),
                    "authored_debug_placement":true}));
            } else {
                game.unattended.autoplay_failed = true;
                game.event(
                    serde_json::json!({"event":"enemy_combat_tour_missing_model",
                    "tick":tick,"model":model}),
                );
            }
        }
    }
    if tick == 60 {
        if let Err(error) = enemy_target::set_scan(&mut game, camp.as_deref_mut(), true) {
            game.unattended.autoplay_failed = true;
            game.event(
                serde_json::json!({"event":"combat_tour_scan_failed","tick":tick,"reason":error}),
            );
        }
        let ids: Vec<_> = gallery.actors.iter().map(|actor| actor.id).collect();
        for id in ids {
            gallery.select(id);
            gallery.queue_battle();
            game.event(serde_json::json!({"event":"enemy_combat_tour_enable",
                "tick":tick,"actor":id}));
        }
    }
    if [150, 180].contains(&tick) {
        game.input_queues.lock_queued = true;
    }
    // Switching the lock between the actors (cycle right).
    if tick == CYCLE {
        checks.before_cycle = targeting.holder.target;
        targeting.queue_cycle(CYCLE_RIGHT);
        game.input_queues.cycle_queued = true;
    }
    if tick == CYCLE_AGAIN && !checks.cycled {
        targeting.queue_cycle(CYCLE_LEFT);
        game.input_queues.cycle_queued = true;
    }
    if [CYCLE + 1, CYCLE_AGAIN + 1].contains(&tick) {
        let locked = game.target_state.target_locked;
        game.event(
            serde_json::json!({"event":"enemy_combat_tour_cycle","tick":tick,
            "target":format!("{:?}",targeting.holder.target),"locked":locked,
            "limitation":targeting.limitation}),
        );
    }
    if (CYCLE + 1..180).contains(&tick)
        && game.target_state.target_locked
        && targeting.holder.target.is_some()
        && checks.before_cycle.is_some()
        && targeting.holder.target != checks.before_cycle
    {
        checks.cycled = true;
    }
    if [80, 140].contains(&tick) {
        let enabled = tick == 140;
        if let Err(error) = enemy_target::set_scan(&mut game, camp.as_deref_mut(), enabled) {
            game.unattended.autoplay_failed = true;
            game.event(
                serde_json::json!({"event":"combat_tour_scan_failed","tick":tick,"reason":error}),
            );
        }
        game.event(
            serde_json::json!({"event":"combat_tour_scan_toggle","tick":tick,"enabled":enabled}),
        );
    }
    if [100, 160, 300, 600, 800, 1100, 1400, END].contains(&tick) {
        let actors = gallery
            .actors
            .iter()
            .map(|actor| {
                let battle = actor.battle.as_ref().map(|battle| {
                    serde_json::json!({"hp":battle.brain.hp(),
                        "alive":battle.brain.alive(),"targetable":battle.brain.targetable(),
                        "action":battle.brain.description(),"motion":battle.brain.motion(),
                        "serial":battle.brain.serial(),"error":battle.error})
                });
                serde_json::json!({"actor":actor.id,
                    "model":gallery.catalog.entries[actor.entry].model_name,
                    "battle_enabled":actor.battle.is_some(),
                    "motion_choice":actor.motion_choice,"frame":actor.frame,
                    "position":actor.position.to_array(),"error":actor.error,"battle":battle})
            })
            .collect::<Vec<_>>();
        let incoming = game.hit_state.enemy_incoming_hits;
        let outgoing = game.hit_state.enemy_outgoing_hits;
        let scan_enabled = game.sora.player.abilities.has(enemy_target::SCAN_BIT);
        let locked = game.target_state.target_locked;
        let target = game.target_state.selected_target;
        match tick {
            100 => checks.scan_hidden = !scan_enabled,
            160 => checks.scan_locked = scan_enabled && locked && target.is_some(),
            600 => checks.lock_released = !locked,
            _ => {}
        }
        game.event(serde_json::json!({"event":"enemy_combat_tour_checkpoint",
            "tick":tick,"actors":actors,"positive_damage_to_player":incoming,
            "positive_damage_to_enemies":outgoing,
            "scan_enabled":scan_enabled,
            "locked":locked,"target":target,
            "installed_comparison":"NOT RUN"}));
    }
    if tick == END {
        // This finite exercise requires both directions of actual damage.
        // It does not pass an AI, timing, enemy inventory or gameplay gate.
        let models = models();
        let pass = gallery.actors.len() == models.len()
            && models.iter().all(|model| {
                gallery.actors.iter().any(|actor| {
                    gallery.catalog.entries[actor.entry].model_name == model.as_str()
                        && actor.battle.is_some()
                        && actor.error.is_none()
                        && actor
                            .battle
                            .as_ref()
                            .is_some_and(|battle| battle.error.is_none())
                })
            })
            && game.hit_state.enemy_incoming_hits > 0
            && game.hit_state.enemy_outgoing_hits > 0
            && checks.scan_hidden
            && checks.scan_locked
            && checks.lock_released
            && checks.cycled;
        game.unattended.autoplay_failed |= !pass;
        let incoming = game.hit_state.enemy_incoming_hits;
        let outgoing = game.hit_state.enemy_outgoing_hits;
        game.event(serde_json::json!({"event":"enemy_combat_tour_verdict",
            "tick":tick,"pass":pass,"positive_damage_to_player":incoming,
            "positive_damage_to_enemies":outgoing,
            "scan_hidden":checks.scan_hidden,"scan_locked":checks.scan_locked,
            "lock_released":checks.lock_released,"lock_cycled":checks.cycled,
            "boundary":"three ordinary actors in an authored debug arena",
            "installed_comparison":"NOT RUN"}));
        debug.show_enemy_actors();
    }
}

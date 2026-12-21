//! The rewrite's move runner (Mythril Studio's docs/creator-kit.md, "Move builder"): what a
//! mod's created attack adds beyond its animation and Keyblade windows,
//! played while Sora plays that attack's motion. Effect files are started
//! at their frames where the move builder placed them (on the caster, the
//! Keyblade hand, the blade's tip or a bone, at an offset in Sora's
//! facing), sized, tinted and faded after their length; a hit with a
//! volume of its own is tested as the room tests the Keyblade's spheres,
//! with the hit's attack row; a push moves Sora over its window, easing
//! out. The move's sounds and rule windows are the motion's own triggers
//! (`data::creations::with_move_triggers`) and play as the game's do.
//! A created spell with a timeline runs it here in place of the program of
//! the spell it is like, counted in ticks from its cast's start: its hits
//! with the spell's own attack row, its effects, its sounds (played here:
//! the cast motion is shared), its pushes and its cannot-be-hurt windows.
//! [rewrite design: the original game has no move builder; its motions
//! start only their object's own effect elements (frame trigger 1)]
use super::room_state::Game;
use super::screen_compose::ActiveVolume;
use super::{drive_fx, motion_sound, room_sound};
use crate::mods::CreatedMove;
use bevy::prelude::*;
use data::creations::MoveAnchor;
use data::probe_source::ProbeSource;
use player::Action;
use std::collections::HashMap;
use std::sync::Arc;

/// The effects' owner (their fades and release).
pub const MOVE_OWNER: u8 = 0xd8;
/// Attack instance keys of the runner's volumes (apart from the spells' 1 << 62, the party's and the vehicle's 1 << 61).
const KEYS: u64 = 0x6d << 56;

struct RunMove {
    m: CreatedMove,
    /// Each effect's container, read once.
    paxes: Vec<Option<Arc<data::object_effect::Pax>>>,
    /// Each On hit effect's container (`timeline.landings`), read once.
    land_paxes: Vec<Option<Arc<data::object_effect::Pax>>>,
}

/// What a hit that landed starts (`MoveLanding`): it, its effect's
/// container and where it landed.
type Landing = (
    data::creations::MoveLanding,
    Option<Arc<data::object_effect::Pax>>,
    [f32; 3],
);

/// A created spell's timeline running: its place in the runner's spells,
/// the tick its cast started, the last frame seen, its run's serial and
/// its last frame.
#[derive(Clone, Copy, Debug)]
struct SpellRun {
    index: usize,
    start: u64,
    last: Option<u32>,
    serial: u64,
    end: u32,
}

/// The runner: the created moves (read once the game has read the files
/// the creations change), the move playing and this tick's volumes.
pub struct Runner {
    source: Arc<ProbeSource>,
    moves: Option<Vec<RunMove>>,
    /// The created spells with a timeline, by magic type, with the game
    /// programs each starts (frame, magic type, tier).
    spells: Vec<(u8, RunMove)>,
    spell_programs: Vec<Vec<(i16, u8, u8)>>,
    spell: Option<SpellRun>,
    /// The move playing (its place in `moves`) and the last frame seen.
    scan: Option<(usize, u32)>,
    /// Each run of a move gets its own attack instance keys.
    serial: u64,
    /// This tick's volumes: instance key, attack row, spheres.
    pub volumes: Vec<ActiveVolume>,
    /// Effects that follow their anchor: key, anchor, offset, the tick
    /// their fade is over; and each one's place and direction this tick
    /// (`drive_fx::Anchor::Bullet` reads them).
    follows: Vec<(u64, MoveAnchor, [f32; 3], u64)>,
    pub points: Vec<(u64, [f32; 3], [f32; 3])>,
    follow_serial: u64,
    /// Flying hits: their run's serial, their place in the move's hits,
    /// where they are, which way they fly, the frame they were moved to
    /// and the tick they were last moved.
    shots: Vec<Shot>,
    tails: Vec<Tail>,
    /// Game spells' programs due this tick (the created spell's magic
    /// type, the program's magic type, its tier): `magic_room::tick`
    /// starts them.
    pub programs: Vec<(u8, u8, u8)>,
    /// A created hit's hit stop.
    hit_stop: HitStop,
    /// The enemy Sora last hit (its gallery actor) and the tick it was
    /// hit; where it stands (none once it is gone or defeated); this
    /// tick's pulls of it, which the enemies' update takes (`pull_goals`,
    /// `enemy_battle_hits`); and the enemy a pull held last tick, which
    /// does not push Sora apart from it (its goal is on him). [rewrite
    /// design]
    pub last_hit: Option<(u64, u64)>,
    pub last_hit_at: Option<[f32; 3]>,
    pulls: Vec<Pull>,
    pub held: Vec<u64>,
    /// The Last hit windows whose condition held: their run's serial,
    /// their window's place, the tick it held and a fixed pull's goal.
    latches: Vec<Latch>,
    /// Every enemy Sora hit and the tick he last hit it; where each live
    /// enemy stood last tick (`enemy_battle_hits` fills it); and the
    /// enemies a Last hit window let go this tick, with how and Sora's
    /// facing. [rewrite design]
    pub recent: Vec<(u64, u64)>,
    pub enemies: Vec<(u64, [f32; 3])>,
    pub releases: Vec<(u64, data::creations::Release, [f32; 3])>,
    /// What the hits that landed start, taken by `land`; and the camera
    /// shakes they started (the tick, strength, ticks).
    landings: Vec<Landing>,
    pub(super) shakes: Vec<(u64, f32, u16)>,
}

/// A Last hit pull asked for this tick of enemy `who`: toward its anchor's
/// place (with the offset in Sora's facing), the rest of the way over
/// `left` ticks, to `near` of it; a fixed one at the place its window's
/// latch keeps for it (a hold: where the enemy was).
#[derive(Clone, Copy, Debug)]
struct Pull {
    who: u64,
    to: MoveAnchor,
    offset: [f32; 3],
    fixed: Option<(u64, usize)>,
    left: f32,
    near: f32,
}

/// A pull's goal this tick, for the enemies' update: the enemy, where it
/// goes, the ticks left to get there and how near it stops.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PullGoal {
    pub who: u64,
    pub goal: [f32; 3],
    pub left: f32,
    pub near: f32,
}

/// A Last hit window that found its enemies (see `Runner::latches`): the
/// ones it acts on, each one's fixed goal, how a pull or hold lets go and
/// whether it did.
#[derive(Clone, Debug)]
struct Latch {
    serial: u64,
    window: usize,
    from: u64,
    who: Vec<u64>,
    spots: Vec<(u64, [f32; 3])>,
    release: data::creations::Release,
    grips: bool,
    done: bool,
}

/// A created hit's hit stop: the ticks still to hold and whether this tick
/// is held. A hit landing while one runs neither restarts nor lengthens it.
/// [rewrite design]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct HitStop {
    left: u8,
    held: bool,
}

impl HitStop {
    fn start(&mut self, ticks: u8) {
        if !self.holding() {
            self.left = ticks;
        }
    }

    /// Spends a tick of the stop: whether this tick is held.
    fn hold(&mut self) -> bool {
        self.held = self.left > 0;
        self.left = self.left.saturating_sub(1);
        self.held
    }

    fn holding(&self) -> bool {
        self.held || self.left > 0
    }
}

#[derive(Clone, Copy, Debug)]
struct Shot {
    serial: u64,
    hit: usize,
    pos: [f32; 3],
    dir: [f32; 3],
    frame: u32,
    seen: u64,
}

/// Keys of the runner's followed effects (`drive_fx::bullet_at`).
pub const FOLLOW_KEYS: u64 = 0x6d6f_7665 << 32;

impl Runner {
    /// A flying hit's direction this tick, by its volume's key.
    pub fn moving(&self, key: u64) -> Option<[f32; 3]> {
        self.shots
            .iter()
            .find(|s| KEYS | s.serial << 8 | s.hit as u64 == key)
            .map(|s| s.dir)
    }

    /// A followed effect's place and direction this tick.
    pub fn point(&self, key: u64) -> Option<([f32; 3], [f32; 3])> {
        self.points.iter().find(|p| p.0 == key).map(|p| (p.1, p.2))
    }
}

impl Runner {
    pub fn new(source: Arc<ProbeSource>) -> Self {
        Self {
            source,
            moves: None,
            spells: Vec::new(),
            spell_programs: Vec::new(),
            spell: None,
            scan: None,
            serial: 0,
            volumes: Vec::new(),
            follows: Vec::new(),
            points: Vec::new(),
            follow_serial: 0,
            shots: Vec::new(),
            tails: Vec::new(),
            programs: Vec::new(),
            hit_stop: HitStop::default(),
            last_hit: None,
            last_hit_at: None,
            pulls: Vec::new(),
            held: Vec::new(),
            latches: Vec::new(),
            recent: Vec::new(),
            enemies: Vec::new(),
            releases: Vec::new(),
            landings: Vec::new(),
            shakes: Vec::new(),
        }
    }

    /// Sora's hit struck enemy `id` at `tick`: it is the enemy last hit,
    /// and among those he hit (kept 30 seconds).
    pub fn struck(&mut self, id: u64, tick: u64) {
        self.last_hit = Some((id, tick));
        self.recent
            .retain(|r| r.0 != id && tick.saturating_sub(r.1) <= 1800);
        self.recent.push((id, tick));
    }

    /// A hit of Sora's landed with attack row `atkp` at `at`: what a
    /// created hit starts where it lands is queued for `land`, and one
    /// with a hit stop holds the room for that many ticks. Only a created
    /// hit's own row has one (created rows are numbered past the game's
    /// highest, never 0), so the game's attacks never stop.
    pub fn landed(&mut self, atkp: u16, at: [f32; 3]) {
        if atkp == 0 {
            return;
        }
        for r in self
            .moves
            .iter()
            .flatten()
            .chain(self.spells.iter().map(|s| &s.1))
        {
            for (n, _) in r.m.hits.iter().enumerate().filter(|(_, h)| h.1 == atkp) {
                for (l, pax) in r.m.timeline.landings.iter().zip(&r.land_paxes) {
                    if usize::from(l.hit) == n {
                        self.landings.push((l.clone(), pax.clone(), at));
                    }
                }
            }
        }
        if self.hit_stop.holding() {
            return;
        }
        let stop = self
            .moves
            .iter()
            .flatten()
            .chain(self.spells.iter().map(|s| &s.1))
            .flat_map(|r| &r.m.hits)
            .find(|(_, row)| *row == atkp)
            .and_then(|(h, _)| h.on_hit.hit_stop)
            .unwrap_or(0);
        self.hit_stop.start(stop);
    }

    /// Whether the room holds still this tick (a hit stop running), and a
    /// tick of it spent. `simulate` calls it once a tick, first.
    pub fn hold(&mut self) -> bool {
        self.hit_stop.hold()
    }

    /// Whether this tick is held (what the last `hold` said, or a stop
    /// just started): the enemies' update reads it after `simulate`.
    pub fn holding(&self) -> bool {
        self.hit_stop.holding()
    }

    /// The created moves read again at their next use (the recipes were
    /// read again, `mods::reload_created`): runs of the old ones end.
    /// [rewrite design]
    fn reset(&mut self) {
        self.moves = None;
        self.spells.clear();
        self.spell_programs.clear();
        self.spell = None;
        self.scan = None;
        self.tails.clear();
        self.shots.clear();
        self.latches.clear();
    }

    fn load(&mut self, log: &mut Vec<serde_json::Value>) {
        if self.moves.is_some() {
            return;
        }
        let Some(created) = crate::mods::created_moves() else {
            return;
        };
        let mut library = data::path_lookup::Library::open(&self.source).ok();
        let mut read: HashMap<String, Option<Arc<data::object_effect::Pax>>> = HashMap::new();
        let mut moves = Vec::new();
        let spell_list: Vec<crate::mods::CreatedSpell> = crate::mods::created_spells()
            .into_iter()
            .filter(|s| s.has_timeline())
            .collect();
        self.spell_programs = spell_list.iter().map(|s| s.programs.clone()).collect();
        let spells: Vec<(u8, CreatedMove)> = spell_list
            .into_iter()
            .map(|s| {
                (
                    s.magic_type,
                    CreatedMove {
                        name: s.name,
                        motion: 0,
                        record: 0,
                        gates: Vec::new(),
                        sequence: None,
                        items: Vec::new(),
                        speed: 1.,
                        hits: s.hits,
                        timeline: s.timeline,
                    },
                )
            })
            .collect();
        let spell_types: Vec<u8> = spells.iter().map(|s| s.0).collect();
        for m in created.into_iter().chain(spells.into_iter().map(|s| s.1)) {
            let mut pax_of = |file: &str| {
                read.entry(file.to_ascii_lowercase())
                    .or_insert_with(|| {
                        let lib = library.as_mut()?;
                        data::object_effect::read_file_pax(lib, file).map(Arc::new)
                    })
                    .clone()
            };
            let paxes = m
                .timeline
                .effects
                .iter()
                .map(|e| pax_of(&e.file))
                .collect::<Vec<_>>();
            let land_paxes = m
                .timeline
                .landings
                .iter()
                .map(|l| l.effect.as_ref().and_then(|e| pax_of(&e.file)))
                .collect::<Vec<_>>();
            log.push(serde_json::json!({"event":"move_loaded","move":m.name,"motion":m.motion,
                "effects":m.timeline.effects.len(),"effects_read":paxes.iter().filter(|p| p.is_some()).count(),
                "sounds":m.timeline.sounds.len(),"pushes":m.timeline.pushes.len(),"rules":m.timeline.rules.len(),
                "own_volumes":m.hits.iter().filter(|(h, _)| h.shape.is_some()).count(),
                "landings":m.timeline.landings.len()}));
            moves.push(RunMove {
                m,
                paxes,
                land_paxes,
            });
        }
        let attacks = moves.len() - spell_types.len();
        self.spells = spell_types
            .into_iter()
            .zip(moves.split_off(attacks))
            .collect();
        self.moves = Some(moves);
    }
}

/// A frame of the recipe (the game's, before the move's speed) as the
/// copy plays it.
fn at_speed(frame: i16, speed: f32) -> f32 {
    f32::from(frame.max(0)) / speed.max(0.01)
}

/// The move Sora plays now, by its motion: its place in the runner's list.
fn playing(game: &Game) -> Option<usize> {
    let moves = game.move_runner.moves.as_ref()?;
    if !matches!(
        game.sora.player.action,
        Action::Attack(_) | Action::AirAttack(_)
    ) {
        return None;
    }
    let motion = game.sora.player.motion_id(&game.clips);
    moves.iter().position(|r| r.m.motion == motion)
}

/// An anchor's place in scene coordinates this frame, with the offset
/// turned by Sora's heading.
fn anchor_point(game: &Game, anchor: MoveAnchor, offset: [f32; 3]) -> Vec3 {
    let p = game.sora.player.position;
    let turn = Quat::from_rotation_y(game.sora.player.yaw);
    let base = match anchor {
        MoveAnchor::Caster => None,
        MoveAnchor::LastHit(within) => last_hit_point(game, within),
        MoveAnchor::Hand => room_sound::keyblade_origin(game, 0).map(Vec3::from_array),
        MoveAnchor::Tip => drive_fx::blade_tip(game, 0),
        MoveAnchor::Shaft => room_sound::keyblade_origin(game, 0)
            .map(Vec3::from_array)
            .zip(drive_fx::blade_tip(game, 0))
            .map(|(hand, tip)| hand.lerp(tip, 0.5)),
        MoveAnchor::Bone(b) => drive_fx::sora_bone(game, usize::from(b)),
        MoveAnchor::Hit(n) => shot_point(game, n).map(Vec3::from_array),
    }
    .filter(|v| v.is_finite())
    .unwrap_or(Vec3::from_array(p));
    base + turn * Vec3::from_array(offset)
}

/// Where the enemy Sora last hit stands, if that hit was at most `within`
/// ticks ago and it is still there.
fn last_hit_point(game: &Game, within: u16) -> Option<Vec3> {
    let (_, at) = game.move_runner.last_hit?;
    if game.tick.saturating_sub(at) > u64::from(within) {
        return None;
    }
    game.move_runner.last_hit_at.map(Vec3::from_array)
}

/// Where enemy `id` stood last tick (`Runner::enemies`).
fn enemy_at(game: &Game, id: u64) -> Option<Vec3> {
    game.move_runner
        .enemies
        .iter()
        .find(|e| e.0 == id)
        .map(|e| Vec3::from_array(e.1))
}

/// The enemies a window acts on (`LastHitPick`): the one last hit, the
/// locked target (the enemy standing at its place; none locked, the one
/// last hit), the one nearest Sora, or every one hit within its time.
fn picked(game: &Game, w: &data::creations::MoveLastHit) -> Vec<u64> {
    use data::creations::LastHitPick;
    let r = &game.move_runner;
    let last = r.last_hit.map(|l| l.0).into_iter().collect::<Vec<_>>();
    let nearest = |to: Vec3, most: f32| {
        r.enemies
            .iter()
            .map(|e| (e.0, Vec3::from_array(e.1).distance(to)))
            .filter(|e| e.1 <= most)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|e| e.0)
    };
    match w.pick {
        LastHitPick::LastHit => last,
        LastHitPick::Locked => game
            .target_state
            .selected_target
            .and_then(|t| nearest(Vec3::from_array(t), 250.))
            .map_or(last, |id| vec![id]),
        LastHitPick::Nearest => nearest(Vec3::from_array(game.sora.player.position), f32::MAX)
            .into_iter()
            .collect(),
        LastHitPick::AllHit => r
            .recent
            .iter()
            .filter(|h| game.tick.saturating_sub(h.1) <= u64::from(w.within))
            .map(|h| h.0)
            .collect(),
    }
}

/// A Last hit window that pulled or held its enemies lets them go as it
/// says (`Release`), once.
fn release(game: &mut Game, latch: usize) {
    let yaw = game.sora.player.yaw;
    let facing = [yaw.sin(), 0., yaw.cos()];
    let r = &mut game.move_runner;
    let l = &mut r.latches[latch];
    if l.done {
        return;
    }
    l.done = true;
    if !l.grips {
        return;
    }
    let (who, how) = (l.who.clone(), l.release);
    for id in who {
        r.releases.push((id, how, facing));
    }
}

/// This tick's "Last hit" windows of a run at `frame` (its serial). A
/// window asks once (or, with `every`, every tick): did Sora hit an enemy
/// at most `within` ticks ago? From the first tick he did, the window acts
/// on the enemies it picks until it ends: a pull asks the enemies' update
/// to draw them to its goal over the pull's ticks, a hold keeps them where
/// they were; Sora homes in on, is put by, or turns to the first. When the
/// window ends, a pull or hold lets its enemies go as it says.
fn last_hit_windows(
    game: &mut Game,
    windows: &[data::creations::MoveLastHit],
    frame: f32,
    speed: f32,
    serial: u64,
) -> Vec3 {
    use data::creations::LastHitAct;
    let mut push = Vec3::ZERO;
    let sora = Vec3::from_array(game.sora.player.position);
    let now = game.tick;
    for (i, w) in windows.iter().enumerate() {
        let window = [at_speed(w.frames[0], speed), at_speed(w.frames[1], speed)];
        let latched = game
            .move_runner
            .latches
            .iter()
            .position(|l| l.serial == serial && l.window == i);
        if frame > window[1] {
            if let Some(n) = latched {
                release(game, n);
            }
            continue;
        }
        if frame < window[0] {
            continue;
        }
        let recent = game
            .move_runner
            .last_hit
            .is_some_and(|(_, at)| now.saturating_sub(at) <= u64::from(w.within));
        if !recent && (latched.is_none() || w.every) {
            continue;
        }
        let who: Vec<u64> = match latched {
            Some(n) if !w.every => game.move_runner.latches[n].who.clone(),
            _ => picked(game, w),
        }
        .into_iter()
        .filter(|id| enemy_at(game, *id).is_some())
        .collect();
        let Some(first) = who.first().and_then(|id| enemy_at(game, *id)) else {
            continue;
        };
        let latch = match latched {
            Some(n) => {
                game.move_runner.latches[n].who = who.clone();
                n
            }
            None => {
                let latches = &mut game.move_runner.latches;
                latches.retain(|l| l.serial == serial || !l.done);
                latches.push(Latch {
                    serial,
                    window: i,
                    from: now,
                    who: who.clone(),
                    spots: Vec::new(),
                    release: w.release,
                    grips: matches!(w.act, LastHitAct::Pull { .. } | LastHitAct::Hold),
                    done: false,
                });
                latches.len() - 1
            }
        };
        let mut d = first - sora;
        d.y = 0.;
        let face = |game: &mut Game| {
            if d.length() > 1e-3 {
                game.sora.player.yaw = d.x.atan2(d.z);
            }
        };
        match w.act {
            LastHitAct::Pull {
                to,
                offset,
                fixed,
                ticks,
            } => {
                let from = game.move_runner.latches[latch].from;
                let left = u64::from(ticks).saturating_sub(now - from).max(1) as f32;
                for id in who {
                    game.move_runner.pulls.push(Pull {
                        who: id,
                        to,
                        offset,
                        fixed: fixed.then_some((serial, i)),
                        left,
                        near: w.near,
                    });
                }
            }
            LastHitAct::Hold => {
                for id in who {
                    let Some(at) = enemy_at(game, id) else {
                        continue;
                    };
                    let l = &mut game.move_runner.latches[latch];
                    if !l.spots.iter().any(|s| s.0 == id) {
                        l.spots.push((id, at.to_array()));
                    }
                    game.move_runner.pulls.push(Pull {
                        who: id,
                        to: MoveAnchor::Caster,
                        offset: [0.; 3],
                        fixed: Some((serial, i)),
                        left: 1.,
                        near: 0.,
                    });
                }
            }
            LastHitAct::Home => {
                face(game);
                let gap = d.length() - w.near;
                if gap > 0. {
                    push += d.normalize_or_zero() * gap.min(w.speed);
                }
            }
            LastHitAct::Face => face(game),
            LastHitAct::Teleport => {
                // (Once, as the window first acts: a push the whole way,
                // which Sora's collision still stops at walls.)
                if latched.is_none() {
                    face(game);
                    let gap = d.length() - w.near;
                    if gap > 0. {
                        push += d.normalize_or_zero() * gap;
                    }
                }
            }
        }
    }
    push
}

/// The Last hit windows of runs that ended (another motion, the spell
/// over) before their window did let their enemies go.
fn release_ended(game: &mut Game, live: &[u64]) {
    for n in 0..game.move_runner.latches.len() {
        let l = &game.move_runner.latches[n];
        if !l.done && !live.contains(&l.serial) {
            release(game, n);
        }
    }
}

/// This tick's Last hit pulls (the enemy, goal, ticks left to get there,
/// near), taken by the enemies' update after Sora's: each goal is its
/// anchor as he stands and is posed once he has moved, as he is drawn (the
/// move builder's preview places it so), not as he was before his update.
/// A fixed pull keeps the place it first had for each enemy (a hold: where
/// the enemy was).
pub fn pull_goals(game: &mut Game) -> Vec<PullGoal> {
    let pulls = std::mem::take(&mut game.move_runner.pulls);
    pulls
        .into_iter()
        .map(|p| {
            let here = anchor_point(game, p.to, p.offset).to_array();
            let latch = p.fixed.and_then(|(serial, window)| {
                game.move_runner
                    .latches
                    .iter_mut()
                    .find(|l| l.serial == serial && l.window == window)
            });
            let goal = match latch {
                Some(l) => match l.spots.iter().find(|s| s.0 == p.who) {
                    Some(s) => s.1,
                    None => {
                        l.spots.push((p.who, here));
                        here
                    }
                },
                None => here,
            };
            PullGoal {
                who: p.who,
                goal,
                left: p.left,
                near: p.near,
            }
        })
        .collect()
}

/// Where the newest flying hit `n` is now.
fn shot_point(game: &Game, n: u16) -> Option<[f32; 3]> {
    game.move_runner
        .shots
        .iter()
        .filter(|s| s.hit == usize::from(n))
        .max_by_key(|s| s.serial)
        .map(|s| s.pos)
}

/// What a homing hit turns toward: the locked target, else the room's
/// enemy's middle.
fn homing_target(game: &Game) -> Option<[f32; 3]> {
    game.target_state.selected_target.or_else(|| {
        let e = &game.enemy.as_ref()?.enemy;
        Some([e.position[0], e.position[1] + 60., e.position[2]])
    })
}

/// The push of a window at frame `f` (eased out): how far along it is.
fn eased(f: f32, window: [f32; 2]) -> f32 {
    let t = ((f - window[0]) / (window[1] - window[0]).max(1.)).clamp(0., 1.);
    1. - (1. - t) * (1. - t)
}

/// A created spell's cast started (`magic_room::request`): its timeline
/// runs from this tick when it has one. Returns whether it does (the
/// spell's program then does not run).
pub fn cast(game: &mut Game, magic_type: u8) -> bool {
    let mut log = Vec::new();
    game.move_runner.load(&mut log);
    for l in log {
        game.event(l);
    }
    let r = &mut game.move_runner;
    let Some(index) = r.spells.iter().position(|s| s.0 == magic_type) else {
        return false;
    };
    let m = &r.spells[index].1.m;
    let end = m
        .hits
        .iter()
        .map(|h| h.0.frames[1])
        .chain(m.timeline.effects.iter().map(|e| e.frames[1]))
        .chain(m.timeline.sounds.iter().map(|s| s.frame))
        .chain(m.timeline.pushes.iter().map(|p| p.frames[1]))
        .chain(m.timeline.rules.iter().map(|r| r.frames[1]))
        .chain(
            r.spell_programs
                .get(index)
                .into_iter()
                .flatten()
                .map(|p| p.0),
        )
        .max()
        .unwrap_or(0)
        .max(0) as u32;
    let name = m.name.clone();
    r.serial += 1;
    r.spell = Some(SpellRun {
        index,
        start: game.tick,
        last: None,
        serial: r.serial,
        end,
    });
    let tick = game.tick;
    game.event(
        serde_json::json!({"event":"move_spell_cast","tick":tick,"magic":magic_type,
        "move":name,"frames":end}),
    );
    true
}

/// One run this tick: the move, its frame in the game's frames (an
/// attack's at its speed), the frame last seen (none: it starts now), its
/// serial and whether it is a spell's.
struct Now {
    m: CreatedMove,
    paxes: Vec<Option<Arc<data::object_effect::Pax>>>,
    frame: u32,
    from: Option<u32>,
    serial: u64,
    spell: bool,
    /// An attack's flying hits after its motion ended: only they go on.
    tail: bool,
}

/// An attack whose motion ended while one of its hits still flies: its
/// place in the moves, its run's serial, the frame it ended on, the tick
/// it ended and the last frame a hit flies.
#[derive(Clone, Copy, Debug)]
struct Tail {
    index: usize,
    serial: u64,
    frame: u32,
    tick: u64,
    end: u32,
}

/// The runs of this tick: the attack Sora plays (by its motion) and the
/// created spell whose timeline runs.
fn runs(game: &mut Game) -> Vec<Now> {
    let mut out = Vec::new();
    let now_playing = playing(game);
    // A run that ended (another motion, or the same one again) leaves its
    // flying hits flying on the clock.
    if let Some((was, f)) = game.move_runner.scan
        && (now_playing != Some(was) || game.sora.player.frame < f)
        && let Some(run) = game.move_runner.moves.as_ref().and_then(|m| m.get(was))
    {
        let end = run
            .m
            .hits
            .iter()
            .filter(|h| h.0.shape.is_some_and(|s| s.travel.is_some()))
            .map(|h| at_speed(h.0.frames[1], run.m.speed) as u32)
            .max();
        if let Some(end) = end.filter(|e| *e > f) {
            game.move_runner.tails.push(Tail {
                index: was,
                serial: game.move_runner.serial,
                frame: f,
                tick: game.tick.saturating_sub(1),
                end,
            });
        }
    }
    let mut tails = std::mem::take(&mut game.move_runner.tails);
    tails.retain(|t| {
        let frame = t.frame + game.tick.saturating_sub(t.tick) as u32;
        if frame > t.end {
            return false;
        }
        if let Some(run) = game.move_runner.moves.as_ref().and_then(|m| m.get(t.index)) {
            out.push(Now {
                m: run.m.clone(),
                paxes: Vec::new(),
                frame,
                from: Some(frame - 1),
                serial: t.serial,
                spell: false,
                tail: true,
            });
        }
        true
    });
    game.move_runner.tails = tails;
    match now_playing {
        Some(i) => {
            let frame = game.sora.player.frame;
            // A new run of the move: a new motion or its frame gone back.
            let from = match game.move_runner.scan {
                Some((was, f)) if was == i && f <= frame => Some(f),
                _ => {
                    game.move_runner.serial += 1;
                    None
                }
            };
            game.move_runner.scan = Some((i, frame));
            if let Some(run) = game.move_runner.moves.as_ref().map(|m| &m[i]) {
                out.push(Now {
                    m: run.m.clone(),
                    paxes: run.paxes.clone(),
                    frame,
                    from,
                    serial: game.move_runner.serial,
                    spell: false,
                    tail: false,
                });
            }
        }
        None => game.move_runner.scan = None,
    }
    if let Some(mut s) = game.move_runner.spell {
        let frame = game.tick.saturating_sub(s.start) as u32;
        if frame > s.end {
            game.move_runner.spell = None;
            let tick = game.tick;
            game.event(serde_json::json!({"event":"move_spell_end","tick":tick}));
        } else if let Some((_, run)) = game.move_runner.spells.get(s.index) {
            out.push(Now {
                m: run.m.clone(),
                paxes: run.paxes.clone(),
                frame,
                from: s.last,
                serial: s.serial,
                spell: true,
                tail: false,
            });
            s.last = Some(frame);
            game.move_runner.spell = Some(s);
        }
    }
    out
}

/// Before Sora's tick: the created attacks whose conditions beyond their
/// record's do not hold now are held back from the attack chooser (in a
/// Drive form, Drive bars, HP below a share, MP, none of the items its
/// sequence needs worn). Their sequences go to the chooser.
fn gate(game: &mut Game) {
    let Some(moves) = game.move_runner.moves.as_ref() else {
        return;
    };
    let form = game.drive.as_ref().is_some_and(|d| d.active);
    let bars = game.sora.player.drive.level;
    let (hp, max_hp) = (
        game.sora.vitals.hp as f32,
        game.sora.vitals.target.max_hp as f32,
    );
    let mp = game.sora.player.mp.cur as f32;
    let worn = &game.sora_record.equipment;
    let wearing = |item: &u16| {
        worn.weapon == *item || worn.armor.contains(item) || worn.accessories.contains(item)
    };
    let blocked: Vec<u8> = moves
        .iter()
        .filter(|r| {
            r.m.gates
                .iter()
                .any(|g| !g.holds(form, bars, hp, max_hp, mp))
                || (!r.m.items.is_empty() && !r.m.items.iter().any(wearing))
        })
        .map(|r| r.m.record)
        .collect();
    // (A rebuilt player starts with none: they are given again.)
    let sequenced = moves.iter().filter(|r| r.m.sequence.is_some()).count();
    if game.sora.player.sequences.len() != sequenced {
        game.sora.player.sequences = moves.iter().filter_map(|r| r.m.sequence.clone()).collect();
    }
    if blocked != game.sora.player.blocked_records {
        let tick = game.tick;
        game.event(
            serde_json::json!({"event":"move_gates","tick":tick,"blocked":blocked,
            "form":form,"bars":bars,"hp":hp,"max_hp":max_hp,"mp":mp}),
        );
        game.sora.player.blocked_records = blocked;
    }
}

/// Before Sora's tick: a push window of the move playing moves him by this
/// tick's share, in his facing (summed into his movement before
/// collision, `Player::push`).
pub fn push(game: &mut Game) {
    // (Pulls a held tick left untaken are not carried over.)
    game.move_runner.pulls.clear();
    let mut log = Vec::new();
    // Mythril Studio's Reload changes: the recipes read again, and the
    // moves with them; what could not be taken waits for a restart.
    if crate::mods::reload_asked(game.tick) {
        let tick = game.tick;
        log.push(match crate::mods::reload_created() {
            Ok(r) => {
                game.move_runner.reset();
                let kept: Vec<serde_json::Value> = r
                    .kept
                    .iter()
                    .map(|(name, why)| serde_json::json!({"move":name,"why":why}))
                    .collect();
                serde_json::json!({"event":"moves_reloaded","tick":tick,"taken":r.taken,"kept":kept})
            }
            Err(why) => serde_json::json!({"event":"moves_reloaded","tick":tick,"error":why}),
        });
    }
    game.move_runner.load(&mut log);
    for l in log {
        game.event(l);
    }
    gate(game);
    let turn = Quat::from_rotation_y(game.sora.player.yaw);
    let mut total = Vec3::ZERO;
    let mut at = None;
    let mut hover = false;
    if let Some(i) = playing(game)
        && let Some(moves) = game.move_runner.moves.as_ref()
    {
        let m = &moves[i].m;
        let frame = game.sora.player.frame as f32;
        at = Some(frame);
        // From its first up or down push to its end the attack holds
        // Sora's height: on the floor such a push is turned into the floor
        // plane (nothing is left of a push straight up) and in the air the
        // jump arc pulls him back to its curve (`Player::move_hover`).
        hover = m
            .timeline
            .pushes
            .iter()
            .any(|p| p.by[1] != 0. && frame >= at_speed(p.frames[0], m.speed));
        for p in &m.timeline.pushes {
            let window = [
                at_speed(p.frames[0], m.speed),
                at_speed(p.frames[1], m.speed),
            ];
            total +=
                turn * Vec3::from_array(p.by) * (eased(frame + 1., window) - eased(frame, window));
        }
        let (windows, speed) = (m.timeline.last_hit.clone(), m.speed);
        let serial = game.move_runner.serial;
        total += last_hit_windows(game, &windows, frame, speed, serial);
    }
    if let Some(s) = game.move_runner.spell
        && let Some((_, run)) = game.move_runner.spells.get(s.index)
    {
        // (This tick's frame of the spell's run: `tick` counts it next.)
        let frame = game.tick.saturating_sub(s.start) as f32;
        at = Some(frame);
        for p in &run.m.timeline.pushes {
            let window = [f32::from(p.frames[0]), f32::from(p.frames[1])];
            total +=
                turn * Vec3::from_array(p.by) * (eased(frame + 1., window) - eased(frame, window));
        }
        let windows = run.m.timeline.last_hit.clone();
        total += last_hit_windows(game, &windows, frame, 1., s.serial);
    }
    let live: Vec<u64> = playing(game)
        .map(|_| game.move_runner.serial)
        .into_iter()
        .chain(game.move_runner.spell.map(|s| s.serial))
        .collect();
    release_ended(game, &live);
    game.sora.player.move_hover = hover;
    if total != Vec3::ZERO {
        let push = &mut game.sora.player.push;
        push[0] += total.x;
        push[1] += total.y;
        push[2] += total.z;
        if game.logging() {
            let tick = game.tick;
            game.event(
                serde_json::json!({"event":"move_push","tick":tick,"frame":at,
                "by":total.to_array(),"position":game.sora.player.position,"hover":hover}),
            );
        }
    }
}

/// After Sora's tick: the moves' effects due this frame start, and their
/// own hit volumes are placed for `combat_tick`.
pub fn tick(game: &mut Game) {
    game.move_runner.volumes.clear();
    let was = game.screen_state.move_camera;
    game.screen_state.move_camera = (0., [0.; 2]);
    for now in runs(game) {
        play(game, now);
    }
    follow(game);
    // The camera shakes hits started where they landed (`land`).
    let tick = game.tick;
    let mut shakes = std::mem::take(&mut game.move_runner.shakes);
    shakes.retain(|&(from, strength, ticks)| {
        let shake = data::creations::MoveCamera {
            frames: [0, ticks.min(i16::MAX as u16) as i16],
            shake: true,
            strength,
        };
        let f = tick.saturating_sub(from) as f32;
        let (_, by) = shake.at(f);
        let cam = &mut game.screen_state.move_camera;
        cam.1 = [cam.1[0] + by[0], cam.1[1] + by[1]];
        f <= f32::from(ticks)
    });
    game.move_runner.shakes = shakes;
    let c = game.screen_state.move_camera;
    if game.logging() && (c != was) && (c.0 > 0. || c.1 != [0.; 2] || was.0 > 0.) {
        let tick = game.tick;
        if tick.is_multiple_of(4) || was == (0., [0.; 2]) {
            game.event(
                serde_json::json!({"event":"move_camera","tick":tick,"look":c.0,
                "shake":c.1,"target":homing_target(game)}),
            );
        }
    }
}

/// What the hits that landed start where they landed (a hit's On hit:
/// `MoveLanding`): the effect's elements placed there, the sound played
/// from there, a white screen flash (the game's own fade, when no other
/// fade runs) and a camera shake. Called every frame, a hit stop or not,
/// so they start as the hit lands. [rewrite design]
pub fn land(game: &mut Game) {
    let landings = std::mem::take(&mut game.move_runner.landings);
    let (tick, yaw) = (game.tick, game.sora.player.yaw);
    for (l, pax, at) in landings {
        let mut elements = 0;
        if let (Some(e), Some(pax)) = (&l.effect, &pax) {
            let ids: Vec<u16> = match e.element {
                Some(n) => pax
                    .elements
                    .get(usize::from(n))
                    .map(|el| el.id)
                    .into_iter()
                    .collect(),
                None => pax.elements.iter().map(|el| el.id).collect(),
            };
            elements = ids.len();
            for id in ids {
                game.fx_state.fx_styled.push((
                    drive_fx::Placed {
                        req: drive_fx::FxRequest {
                            pax: Arc::clone(pax),
                            id,
                            owner: MOVE_OWNER,
                        },
                        anchor: drive_fx::Anchor::World {
                            at: Vec3::from_array(at),
                            pitch: 0.,
                            yaw,
                        },
                    },
                    drive_fx::Style {
                        scale: e.scale,
                        ..drive_fx::Style::default()
                    },
                ));
            }
        }
        if let Some((bank, sound, volume)) = l.sound {
            let id = u32::from(bank) * 1000 + u32::from(sound);
            let weapon = room_sound::keyblade_sound_weapon(game, 0);
            let (played, from) = room_sound::object_sound(id, at, weapon);
            if (volume - 1.).abs() < 1e-3 {
                game.play_slot_sound_as(id, played, "move_se", motion_sound::Owner::Sora, from);
            } else {
                let shape = data::creations::SoundShape {
                    volume,
                    start: 0.,
                    fade_in: 0.,
                    fade_out: 0.,
                    end: None,
                };
                game.sound_requests
                    .move_sounds
                    .push((played, from, shape, 1.));
            }
        }
        if l.flash > 0 && game.screen_state.screen_fade.state == visual::fade::State::Idle {
            game.screen_state
                .screen_fade
                .fade_in(u32::from(l.flash).div_ceil(2), true);
        }
        if let Some((strength, ticks)) = l.shake {
            game.move_runner.shakes.push((tick, strength, ticks));
        }
        let stop = game.move_runner.holding();
        game.event(
            serde_json::json!({"event":"move_landing","tick":tick,"hit":l.hit,
            "at":at,"effect":l.effect.as_ref().map(|e| e.file.clone()),"elements":elements,
            "sound":l.sound.map(|s| [s.0, s.1]),"flash":l.flash,"shake":l.shake.map(|s| s.0),
            "hit_stop":stop,"fade":format!("{:?}", game.screen_state.screen_fade.state)}),
        );
    }
}

/// The followed effects' places this tick: each on its anchor as it is
/// now, turned with Sora (the effect is placed there before it draws).
fn follow(game: &mut Game) {
    let tick = game.tick;
    let mut follows = std::mem::take(&mut game.move_runner.follows);
    follows.retain(|f| f.3 > tick);
    let yaw = game.sora.player.yaw;
    let dir = [yaw.sin(), 0., yaw.cos()];
    // Flying hits not moved this tick have ended.
    game.move_runner.shots.retain(|s| s.seen == tick);
    let points: Vec<(u64, [f32; 3], [f32; 3])> = follows
        .iter()
        .filter_map(|&(key, anchor, offset, _)| {
            // An effect riding a flying hit stays where the hit ended.
            if let MoveAnchor::Hit(n) = anchor {
                let shot = game
                    .move_runner
                    .shots
                    .iter()
                    .filter(|s| s.hit == usize::from(n))
                    .max_by_key(|s| s.serial)?;
                return Some((key, shot.pos, shot.dir));
            }
            Some((key, anchor_point(game, anchor, offset).to_array(), dir))
        })
        .collect();
    if game.logging() && tick.is_multiple_of(8) {
        for (key, at, _) in &points {
            game.event(serde_json::json!({"event":"move_follow","tick":tick,
                "key":key & 0xffff_ffff,"at":at}));
        }
    }
    game.move_runner.points = points;
    game.move_runner.follows = follows;
}

fn play(game: &mut Game, now: Now) {
    let Now {
        m,
        paxes,
        frame,
        from,
        serial,
        spell,
        tail,
    } = now;
    let speed = if spell { 1. } else { m.speed };
    let due = |start: f32| from.is_none_or(|f| start > f as f32) && start <= frame as f32;
    let yaw = game.sora.player.yaw;
    let tick = game.tick;
    let mut log = Vec::new();
    for (n, (hit, atkp)) in m.hits.iter().enumerate() {
        let Some(shape) = hit.shape.filter(|s| !tail || s.travel.is_some()) else {
            continue;
        };
        let window = [
            at_speed(hit.frames[0], speed),
            at_speed(hit.frames[1], speed),
        ];
        if (frame as f32) < window[0] || frame as f32 > window[1] {
            continue;
        }
        let first = from.is_none_or(|f| (f as f32) < window[0]);
        // A hit on the last-hit enemy is there only while that enemy is.
        if let MoveAnchor::LastHit(within) = shape.anchor
            && last_hit_point(game, within).is_none()
        {
            continue;
        }
        let centre = match shape.travel {
            None => anchor_point(game, shape.anchor, shape.offset),
            // A flying hit starts at its anchor and flies a step a frame.
            Some(travel) => {
                let target = homing_target(game);
                let shots = &game.move_runner.shots;
                let found = shots.iter().position(|s| s.serial == serial && s.hit == n);
                let mut shot = match found {
                    Some(i) => shots[i],
                    None => {
                        let turn = Quat::from_rotation_y(yaw);
                        Shot {
                            serial,
                            hit: n,
                            pos: anchor_point(game, shape.anchor, shape.offset).to_array(),
                            dir: (turn * Vec3::from_array(travel.direction))
                                .normalize_or(Vec3::Z)
                                .to_array(),
                            frame,
                            seen: tick,
                        }
                    }
                };
                for _ in shot.frame..frame {
                    travel.step(&mut shot.pos, &mut shot.dir, target);
                }
                shot.frame = frame;
                shot.seen = tick;
                match found {
                    Some(i) => game.move_runner.shots[i] = shot,
                    None => game.move_runner.shots.push(shot),
                }
                if game.logging() && (first || frame.is_multiple_of(6)) {
                    log.push(
                        serde_json::json!({"event":"move_shot","tick":tick,"frame":frame,
                        "hit":n,"at":shot.pos,"dir":shot.dir,"homing":travel.homing,
                        "target":target}),
                    );
                }
                Vec3::from_array(shot.pos)
            }
        };
        // A capsule: a row of spheres from its anchor to its far end (as
        // the game tests the Keyblade's own row of spheres).
        let spheres: Vec<(Vec3, f32, f32)> = match shape.to.filter(|_| shape.travel.is_none()) {
            Some(to) => data::creations::capsule_centres(
                centre.to_array(),
                anchor_point(game, to, [0.; 3]).to_array(),
                shape.radius,
            )
            .into_iter()
            .map(|c| (Vec3::from_array(c), shape.radius, shape.radius))
            .collect(),
            None => vec![(centre, shape.radius, shape.height)],
        };
        if first {
            log.push(
                serde_json::json!({"event":"move_volume","tick":tick,"frame":frame,"hit":n,
                "atkp":atkp,"centre":centre.to_array(),"radius":shape.radius,"height":shape.height,
                "spell":spell,"flies":shape.travel.is_some(),"spheres":spheres.len()}),
            );
        }
        game.move_runner
            .volumes
            .push((KEYS | serial << 8 | n as u64, *atkp, spheres));
    }
    if tail {
        for l in log {
            game.event(l);
        }
        return;
    }
    for (e, pax) in m.timeline.effects.iter().zip(&paxes) {
        let start = at_speed(e.frames[0], speed);
        if !due(start) {
            continue;
        }
        let at = anchor_point(game, e.anchor, e.offset);
        let Some(pax) = pax else {
            log.push(serde_json::json!({"event":"move_effect_missing","tick":tick,"file":e.file}));
            continue;
        };
        let life = (at_speed(e.frames[1], speed) - start).max(1.);
        // A following effect rides a point the runner moves every tick.
        let anchor = if e.follow {
            game.move_runner.follow_serial += 1;
            let key = FOLLOW_KEYS | game.move_runner.follow_serial;
            game.move_runner
                .follows
                .push((key, e.anchor, e.offset, tick + life as u64 + 30));
            let dir = [yaw.sin(), 0., yaw.cos()];
            game.move_runner.points.push((key, at.to_array(), dir));
            drive_fx::Anchor::Bullet(key)
        } else {
            drive_fx::Anchor::World { at, pitch: 0., yaw }
        };
        let ids: Vec<u16> = match e.element {
            Some(n) => pax
                .elements
                .get(usize::from(n))
                .map(|el| el.id)
                .into_iter()
                .collect(),
            None => pax.elements.iter().map(|el| el.id).collect(),
        };
        for id in &ids {
            game.fx_state.fx_styled.push((
                drive_fx::Placed {
                    req: drive_fx::FxRequest {
                        pax: Arc::clone(pax),
                        id: *id,
                        owner: MOVE_OWNER,
                    },
                    anchor,
                },
                drive_fx::Style {
                    scale: e.scale,
                    tint: e.tint,
                    life: Some(life),
                    ..drive_fx::Style::default()
                },
            ));
        }
        log.push(serde_json::json!({"event":"move_effect","tick":tick,"frame":frame,
            "file":e.file,"elements":ids.len(),"anchor":format!("{:?}", e.anchor),"at":at.to_array(),
            "spell":spell,"follow":e.follow}));
    }
    // A spell's game moves: the programs of the game's spells due now.
    if spell
        && let Some(s) = game.move_runner.spell
        && let Some(own) = game.move_runner.spells.get(s.index).map(|x| x.0)
    {
        let due_now: Vec<(u8, u8, u8)> = game
            .move_runner
            .spell_programs
            .get(s.index)
            .into_iter()
            .flatten()
            .filter(|p| due(f32::from(p.0)))
            .map(|p| (own, p.1, p.2))
            .collect();
        for p in &due_now {
            log.push(
                serde_json::json!({"event":"move_program","tick":tick,"frame":frame,
                "program":p.1,"tier":p.2}),
            );
        }
        game.move_runner.programs.extend(due_now);
    }
    // A spell's sounds play here (its cast motion is shared by every
    // spell that moves like it, so they are not written into it), and any
    // move's shaped sounds (volume, trim, fades: the trigger has none).
    let origin = game.sora.player.position;
    let weapon = room_sound::keyblade_sound_weapon(game, 0);
    for s in &m.timeline.sounds {
        if !(spell || s.shaped.is_some()) || !due(at_speed(s.frame, speed)) {
            continue;
        }
        let id = u32::from(s.bank) * 1000 + u32::from(s.sound);
        let (played, at) = room_sound::object_sound(id, origin, weapon);
        match s.shaped {
            Some(mut shape) => {
                // (Its stop frame counted from its own start.)
                shape.end = shape.end.map(|e| e - s.frame);
                game.sound_requests
                    .move_sounds
                    .push((played, at, shape, speed));
            }
            None => game.play_slot_sound_as(id, played, "move_se", motion_sound::Owner::Sora, at),
        }
        log.push(
            serde_json::json!({"event":"move_sound","tick":tick,"frame":frame,
            "id":played,"shaped":s.shaped.is_some()}),
        );
    }
    // Camera windows: the strongest look and the summed shake.
    for c in &m.timeline.camera {
        let scaled = data::creations::MoveCamera {
            frames: [
                at_speed(c.frames[0], speed) as i16,
                at_speed(c.frames[1], speed) as i16,
            ],
            ..*c
        };
        let (look, shake) = scaled.at(frame as f32);
        let cam = &mut game.screen_state.move_camera;
        cam.0 = cam.0.max(look);
        cam.1 = [cam.1[0] + shake[0], cam.1[1] + shake[1]];
    }
    // A rule window entered: what the body's triggers make of it now (a
    // spell's cannot-be-hurt window is kept here; its other rules have no
    // carrier).
    for r in &m.timeline.rules {
        let window = [at_speed(r.frames[0], speed), at_speed(r.frames[1], speed)];
        if spell
            && r.trigger == data::creations::RULE_INVINCIBLE
            && (frame as f32) >= window[0]
            && (frame as f32) <= window[1]
        {
            let v = &mut game.sora.vitals.invulnerable;
            *v = v.max(window[1] - frame as f32 + 1.);
        }
        if due(window[0]) {
            log.push(
                serde_json::json!({"event":"move_rule","tick":tick,"frame":frame,
                "trigger":r.trigger,"spell":spell,
                "invulnerable":game.sora.player.range_invulnerable(&game.clips)
                    || game.sora.vitals.invulnerable > 0.}),
            );
        }
    }
    if from.is_none() {
        log.push(
            serde_json::json!({"event":"move_start","tick":tick,"move":m.name,"motion":m.motion,
            "spell":spell,"invulnerable":game.sora.player.range_invulnerable(&game.clips)}),
        );
    }
    for l in log {
        game.event(l);
    }
}

#[cfg(test)]
mod tests {
    use super::HitStop;

    #[test]
    fn a_hit_stop_is_not_lengthened_and_runs_out() {
        let mut stop = HitStop::default();
        assert!(!stop.holding());
        stop.start(3);
        // Hits landing while it runs (and on its last tick) change nothing.
        stop.start(9);
        let mut held = Vec::new();
        for _ in 0..5 {
            held.push(stop.hold());
            stop.start(9);
        }
        // Three ticks held; the hit on the first free tick starts a new one.
        assert_eq!(held, [true, true, true, false, true]);
        // No stop: no tick is held.
        let mut none = HitStop::default();
        none.start(0);
        assert!(!none.hold() && !none.holding());
    }
}

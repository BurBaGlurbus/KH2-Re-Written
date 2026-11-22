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
use super::*;
use crate::mods::CreatedMove;
use data::creations::MoveAnchor;

/// The effects' owner (their fades and release).
pub const MOVE_OWNER: u8 = 0xd8;
/// Attack instance keys of the runner's volumes (apart from the spells' 1 << 62, the party's and the vehicle's 1 << 61).
const KEYS: u64 = 0x6d << 56;

struct RunMove {
    m: CreatedMove,
    /// Each effect's container, read once.
    paxes: Vec<Option<Arc<data::object_effect::Pax>>>,
}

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
        }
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
                        speed: 1.,
                        hits: s.hits,
                        timeline: s.timeline,
                    },
                )
            })
            .collect();
        let spell_types: Vec<u8> = spells.iter().map(|s| s.0).collect();
        for m in created.into_iter().chain(spells.into_iter().map(|s| s.1)) {
            let paxes = m
                .timeline
                .effects
                .iter()
                .map(|e| {
                    read.entry(e.file.to_ascii_lowercase())
                        .or_insert_with(|| {
                            let lib = library.as_mut()?;
                            data::object_effect::read_file_pax(lib, &e.file).map(Arc::new)
                        })
                        .clone()
                })
                .collect::<Vec<_>>();
            log.push(serde_json::json!({"event":"move_loaded","move":m.name,"motion":m.motion,
                "effects":m.timeline.effects.len(),"effects_read":paxes.iter().filter(|p| p.is_some()).count(),
                "sounds":m.timeline.sounds.len(),"pushes":m.timeline.pushes.len(),"rules":m.timeline.rules.len(),
                "own_volumes":m.hits.iter().filter(|(h, _)| h.shape.is_some()).count()}));
            moves.push(RunMove { m, paxes });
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
        MoveAnchor::Hand => room_sound::keyblade_origin(game, 0).map(Vec3::from_array),
        MoveAnchor::Tip => drive_fx::blade_tip(game, 0),
        MoveAnchor::Bone(b) => drive_fx::sora_bone(game, usize::from(b)),
        MoveAnchor::Hit(n) => shot_point(game, n).map(Vec3::from_array),
    }
    .filter(|v| v.is_finite())
    .unwrap_or(Vec3::from_array(p));
    base + turn * Vec3::from_array(offset)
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
    game.selected_target.or_else(|| {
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
/// Drive form, Drive bars, HP below a share, MP).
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
    let blocked: Vec<u8> = moves
        .iter()
        .filter(|r| {
            r.m.gates
                .iter()
                .any(|g| !g.holds(form, bars, hp, max_hp, mp))
        })
        .map(|r| r.m.record)
        .collect();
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
    let mut log = Vec::new();
    game.move_runner.load(&mut log);
    for l in log {
        game.event(l);
    }
    gate(game);
    let turn = Quat::from_rotation_y(game.sora.player.yaw);
    let mut total = Vec3::ZERO;
    let mut at = None;
    if let Some(i) = playing(game)
        && let Some(moves) = game.move_runner.moves.as_ref()
    {
        let m = &moves[i].m;
        let frame = game.sora.player.frame as f32;
        at = Some(frame);
        for p in &m.timeline.pushes {
            let window = [
                at_speed(p.frames[0], m.speed),
                at_speed(p.frames[1], m.speed),
            ];
            total +=
                turn * Vec3::from_array(p.by) * (eased(frame + 1., window) - eased(frame, window));
        }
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
    }
    if total != Vec3::ZERO {
        let push = &mut game.sora.player.push;
        push[0] += total.x;
        push[1] += total.y;
        push[2] += total.z;
        if game.logging() {
            let tick = game.tick;
            game.event(
                serde_json::json!({"event":"move_push","tick":tick,"frame":at,
                "by":total.to_array(),"position":game.sora.player.position}),
            );
        }
    }
}

/// After Sora's tick: the moves' effects due this frame start, and their
/// own hit volumes are placed for `combat_tick`.
pub fn tick(game: &mut Game) {
    game.move_runner.volumes.clear();
    let was = game.move_camera;
    game.move_camera = (0., [0.; 2]);
    for now in runs(game) {
        play(game, now);
    }
    follow(game);
    let c = game.move_camera;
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
        if first {
            log.push(
                serde_json::json!({"event":"move_volume","tick":tick,"frame":frame,"hit":n,
                "atkp":atkp,"centre":centre.to_array(),"radius":shape.radius,"height":shape.height,
                "spell":spell,"flies":shape.travel.is_some()}),
            );
        }
        game.move_runner.volumes.push((
            KEYS | serial << 8 | n as u64,
            *atkp,
            vec![(centre, shape.radius, shape.height)],
        ));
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
            game.fx_styled.push((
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
                game.move_sounds.push((played, at, shape, speed));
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
        let cam = &mut game.move_camera;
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

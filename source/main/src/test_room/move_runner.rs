//! The rewrite's move runner (docs/creator-kit.md, "Move builder"): what a
//! mod's created attack adds beyond its animation and Keyblade windows,
//! played while Sora plays that attack's motion. Effect files are started
//! at their frames where the move builder placed them (on the caster, the
//! Keyblade hand, the blade's tip or a bone, at an offset in Sora's
//! facing), sized, tinted and faded after their length; a hit with a
//! volume of its own is tested as the room tests the Keyblade's spheres,
//! with the hit's attack row; a push moves Sora over its window, easing
//! out. The move's sounds and rule windows are the motion's own triggers
//! (`data::creations::with_move_triggers`) and play as the game's do.
//! [rewrite design: the original game has no move builder; its motions
//! start only their object's own effect elements (frame trigger 1)]
use super::*;
use crate::mods::CreatedMove;
use data::creations::MoveAnchor;

/// The effects' owner (their fades and release).
pub const MOVE_OWNER: u8 = 0xd8;
/// Attack instance keys of the runner's volumes.
const KEYS: u64 = 1 << 62;

struct RunMove {
    m: CreatedMove,
    /// Each effect's container, read once.
    paxes: Vec<Option<Arc<data::object_effect::Pax>>>,
}

/// The runner: the created moves (read once the game has read the files
/// the creations change), the move playing and this tick's volumes.
pub struct Runner {
    source: Arc<ProbeSource>,
    moves: Option<Vec<RunMove>>,
    /// The move playing (its place in `moves`) and the last frame seen.
    scan: Option<(usize, u32)>,
    /// Each run of a move gets its own attack instance keys.
    serial: u64,
    /// This tick's volumes: instance key, attack row, spheres.
    pub volumes: Vec<ActiveVolume>,
}

impl Runner {
    pub fn new(source: Arc<ProbeSource>) -> Self {
        Self {
            source,
            moves: None,
            scan: None,
            serial: 0,
            volumes: Vec::new(),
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
        for m in created {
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
    }
    .filter(|v| v.is_finite())
    .unwrap_or(Vec3::from_array(p));
    base + turn * Vec3::from_array(offset)
}

/// The push of a window at frame `f` (eased out): how far along it is.
fn eased(f: f32, window: [f32; 2]) -> f32 {
    let t = ((f - window[0]) / (window[1] - window[0]).max(1.)).clamp(0., 1.);
    1. - (1. - t) * (1. - t)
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
    let Some(i) = playing(game) else { return };
    let frame = game.sora.player.frame as f32;
    let turn = Quat::from_rotation_y(game.sora.player.yaw);
    let Some(moves) = game.move_runner.moves.as_ref() else {
        return;
    };
    let m = &moves[i].m;
    let mut total = Vec3::ZERO;
    for p in &m.timeline.pushes {
        let window = [
            at_speed(p.frames[0], m.speed),
            at_speed(p.frames[1], m.speed),
        ];
        let share = eased(frame + 1., window) - eased(frame, window);
        total += turn * Vec3::from_array(p.by) * share;
    }
    if total != Vec3::ZERO {
        let push = &mut game.sora.player.push;
        push[0] += total.x;
        push[1] += total.y;
        push[2] += total.z;
        if game.logging() {
            let tick = game.tick;
            game.event(
                serde_json::json!({"event":"move_push","tick":tick,"frame":frame,
                "by":total.to_array(),"position":game.sora.player.position}),
            );
        }
    }
}

/// After Sora's tick: the move's effects due this frame start, and its own
/// hit volumes are placed for `combat_tick`.
pub fn tick(game: &mut Game) {
    game.move_runner.volumes.clear();
    let Some(i) = playing(game) else {
        game.move_runner.scan = None;
        return;
    };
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
    let serial = game.move_runner.serial;
    let Some(run) = game.move_runner.moves.as_ref().map(|m| &m[i]) else {
        return;
    };
    let m = run.m.clone();
    let paxes = run.paxes.clone();
    let due = |start: f32| from.is_none_or(|f| start > f as f32) && start <= frame as f32;
    let yaw = game.sora.player.yaw;
    let tick = game.tick;
    let mut log = Vec::new();
    for (e, pax) in m.timeline.effects.iter().zip(&paxes) {
        let start = at_speed(e.frames[0], m.speed);
        if !due(start) {
            continue;
        }
        let at = anchor_point(game, e.anchor, e.offset);
        let Some(pax) = pax else {
            log.push(serde_json::json!({"event":"move_effect_missing","tick":tick,"file":e.file}));
            continue;
        };
        let life = (at_speed(e.frames[1], m.speed) - start).max(1.);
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
                    anchor: drive_fx::Anchor::World { at, pitch: 0., yaw },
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
            "file":e.file,"elements":ids.len(),"anchor":format!("{:?}", e.anchor),"at":at.to_array()}));
    }
    for (n, (hit, atkp)) in m.hits.iter().enumerate() {
        let Some(shape) = hit.shape else { continue };
        let window = [
            at_speed(hit.frames[0], m.speed),
            at_speed(hit.frames[1], m.speed),
        ];
        if (frame as f32) < window[0] || frame as f32 > window[1] {
            continue;
        }
        let centre = anchor_point(game, shape.anchor, shape.offset);
        if from.is_none_or(|f| (f as f32) < window[0]) {
            log.push(serde_json::json!({"event":"move_volume","tick":tick,"frame":frame,"hit":n,
                "atkp":atkp,"centre":centre.to_array(),"radius":shape.radius,"height":shape.height}));
        }
        game.move_runner.volumes.push((
            KEYS | serial << 8 | n as u64,
            *atkp,
            vec![(centre, shape.radius, shape.height)],
        ));
    }
    // A rule window entered: what the body's triggers make of it now.
    for r in &m.timeline.rules {
        if due(at_speed(r.frames[0], m.speed)) {
            log.push(serde_json::json!({"event":"move_rule","tick":tick,"frame":frame,
                "trigger":r.trigger,"invulnerable":game.sora.player.range_invulnerable(&game.clips)}));
        }
    }
    if from.is_none() {
        log.push(
            serde_json::json!({"event":"move_start","tick":tick,"move":m.name,"motion":m.motion,
            "invulnerable":game.sora.player.range_invulnerable(&game.clips)}),
        );
    }
    for l in log {
        game.event(l);
    }
}

//! SeqBgcol (0x0C): event actors through the map collision, as the PC
//! executable (Steam build 15194255) runs every object each tick.
//!
//! - An event object (FUN_1403df930 with id bit 30 → FUN_140419230 →
//!   FUN_1403b3200) has class 6 (CB+0x70 |= 0x34, which the event class does
//!   not change), the ground action (YS::ACTION_IDLE, action 0) and a map
//!   body from its first object-collision entry of kind 0 or 4.
//! - The script writes its position directly: SeqActorPosition (0x02,
//!   FUN_1403b6100) once, SeqPosMove (0x47, the task FUN_1402d6af0 →
//!   FUN_1403b64d0) every tick of the move.
//! - FUN_1403b89a0 then moves it: the action's displacement is taken every
//!   second tick with dt 2 and half of it applied each tick; with map
//!   collision on (`event::map_collision`) FUN_1403b9090 hands it to the
//!   map solve (FUN_14016fec0, `collision::solve`), which on the ground
//!   snaps the feet onto the floor under them. Without, the position just
//!   adds the displacement.
//! - No floor in reach on the ground: the class's +0x50 (FUN_1403b7850) →
//!   IDLE +0x20 (FUN_140409b00): FUN_1403cbc30(obj, 0) and the jump action
//!   (YS::ACTION_JUMP): a fall from rest under gravity, at most FallMax
//!   (SSTM +0x14, the FUN_14040a440 default of +0x138) a tick
//!   (FUN_1403cb360). The air query lands it (+0x58, FUN_1403b7890: the
//!   ground action again).
//!
//! The ground action's own displacement (FUN_140422350) is taken as zero:
//! an event object has no move request [I]. The motion root's change
//! (FUN_1403b7ca0, `root_motion`) is added to the displacement every tick.
use super::{ActorRuntime, Event};
use bevy::prelude::*;
use collision::{Body, Query, Solved, World};
use event::Timeline;
use player::actor_physics::{Arc, PHYSICS_STEP};
use std::collections::HashMap;

static NO_EVENT_COLLISION: std::sync::LazyLock<bool> = std::sync::LazyLock::new(|| {
    std::env::var_os("KH2RW_NO_EVENT_COLLISION").is_some_and(|v| v == "1")
});

/// FUN_1403b3200's default class (CB+0x70 = (x & 0xffffffb4) | 0x34).
pub const EVENT_CLASS: u32 = 6;

/// An event object's map body: the first object-collision entry of kind 0
/// or 4 (FUN_1403c9bc0(collision, 0x11) in FUN_1403b3200), mode 1 when its
/// kind is not 0. Objentry types 7, 0x16 and 0x18 are made on their own
/// class even in an event (FUN_1403df930's mask 0x1400080); they are left
/// without one [U: their classes are not traced].
pub fn event_body(entries: &[data::object_collision::Entry], object_type: u8) -> Option<Body> {
    if matches!(object_type, 7 | 0x16 | 0x18) {
        return None;
    }
    let e = entries.iter().find(|e| e.kind == 0 || e.kind == 4)?;
    Some(Body {
        radius: f32::from(e.radius),
        height: f32::from(e.height),
        offset: f32::from(e.position_height),
        mode: u32::from(e.kind != 0),
        class: EVENT_CLASS,
    })
}

/// One actor's object state (engine space, Y down).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ground {
    /// The script's position last tick and the placement record it came
    /// from, to see when the script writes the position again.
    pub script: [f32; 3],
    pub placed: Option<i32>,
    /// The object's feet (+0x670).
    pub position: [f32; 3],
    /// The jump action's fall (+0xf0..+0xfc); None in the ground action.
    pub arc: Option<Arc>,
    /// +0xb98: the half displacement applied each tick.
    pub step: [f32; 3],
    /// +0xba8: ticks until the action's displacement is taken again.
    pub timer: f32,
    /// The motion clock's root sample (`root_motion`).
    pub clock: Option<super::root_motion::Clock>,
    /// The motion's root this tick, turned into the y-down world: the part
    /// of the object's place the model's bones already draw.
    pub root: [f32; 3],
}

impl Ground {
    pub fn new(script: [f32; 3], placed: Option<i32>) -> Self {
        Ground {
            script,
            placed,
            position: script,
            arc: None,
            step: [0.; 3],
            timer: 0.,
            clock: None,
            root: [0.; 3],
        }
    }
}

/// What a tick changed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Change {
    /// No floor under the body on the ground: the fall begins.
    Leave,
    /// The fall met a floor.
    Land,
}

/// One tick of FUN_1403b89a0 for an event object. `root` is the motion
/// root's change this tick in the y-down world (FUN_1403b7ca0). `solve` is
/// the map solve from the feet by a displacement (`airborne` = the air
/// query).
#[allow(clippy::too_many_arguments)]
pub fn tick(
    g: &mut Ground,
    script: [f32; 3],
    placed: Option<i32>,
    root: [f32; 3],
    on: bool,
    fall_max: f32,
    solve: impl Fn([f32; 3], [f32; 3], bool) -> Solved,
) -> Option<Change> {
    // The script's write (0x02 once, 0x47 each tick of its move).
    if placed != g.placed || script != g.script {
        g.position = script;
    }
    g.script = script;
    g.placed = placed;
    // The action's displacement every second tick (+0xba8), half a tick.
    g.timer -= 1.;
    if g.timer < 0. {
        let d = match g.arc.as_mut() {
            // FUN_1403cb360: no steering (no request, velocity 0); the
            // fall's height toward the curve, capped at FallMax a tick.
            Some(arc) => [
                0.,
                -arc.step(-g.position[1], fall_max, false, PHYSICS_STEP),
                0.,
            ],
            // FUN_140422350 with no request [I].
            None => [0.; 3],
        };
        g.step = d.map(|c| c / PHYSICS_STEP);
        g.timer += PHYSICS_STEP;
    }
    // FUN_1403b89a0: the half action displacement plus the root's change.
    let disp = add(g.step, root);
    if !on {
        // FUN_1403b9090 without a body move: the displacement alone.
        g.position = add(g.position, disp);
        return None;
    }
    let airborne = g.arc.is_some();
    let start = g.position;
    let s = solve(start, disp, airborne);
    g.position = s.position;
    // FUN_1403b89a0: the fall's base follows what the collision changed.
    if let Some(arc) = g.arc.as_mut() {
        arc.base += (s.position[1] - start[1]) - disp[1];
    }
    if !airborne && s.no_floor {
        // FUN_1403b7850 → FUN_140409b00 → FUN_1403cbc30(obj, 0), action 1
        // (FUN_1403b4da0 clears +0xba8).
        g.arc = Some(Arc::launch(-g.position[1], 0.));
        g.timer = 0.;
        return Some(Change::Leave);
    }
    // FUN_1403ba1e0 holds for the jump action (flags 0x181).
    if airborne && disp[1] >= 0. && !s.no_floor {
        g.arc = None;
        g.timer = 0.;
        return Some(Change::Land);
    }
    None
}

fn add(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

/// The event's map collision and every actor's object state.
#[derive(Resource)]
pub struct Grounds {
    pub world: Option<World>,
    /// The background groups the collision has (they switch its meshes as
    /// they switch the map's, FUN_140162a00 / FUN_1401629b0).
    pub mask: u64,
    /// SSTM FallMax.
    pub fall_max: f32,
    /// By actor index.
    pub actors: HashMap<usize, Ground>,
    /// Map collision on, per actor index, last tick (for the log).
    pub on: HashMap<usize, bool>,
    /// The last landing per actor index (`landing`).
    pub landed: HashMap<usize, super::landing::Landed>,
    /// Each object's `offset` the tick before. [rewrite design]
    pub before: HashMap<usize, Vec3>,
    /// How far the drawn picture is past the last tick, in ticks (0..1),
    /// set by the presenter each frame: above 60 frames a second a falling
    /// object's offset goes on between ticks (`offset`). 0 elsewhere.
    /// [rewrite design]
    pub ahead: f32,
}

impl Grounds {
    pub fn new(world: Option<World>, fall_max: f32) -> Self {
        Grounds {
            world,
            mask: u64::MAX,
            fall_max,
            actors: HashMap::new(),
            on: HashMap::new(),
            landed: HashMap::new(),
            before: HashMap::new(),
            ahead: 0.,
        }
    }

    /// Actor `index`'s last landing.
    pub fn landed(&self, index: usize) -> Option<super::landing::Landed> {
        self.landed.get(&index).copied()
    }

    /// Whether actor `index` meets the map this tick (FUN_1403ba940) in the
    /// ground action (not falling).
    pub fn on_ground(&self, index: usize) -> bool {
        self.on.get(&index).copied().unwrap_or(false)
            && self.actors.get(&index).is_some_and(|g| g.arc.is_none())
    }

    /// Where the object stands against where the script put it (added to
    /// the drawn placement). A picture drawn between two ticks (`ahead`)
    /// carries a fall on from the tick before, as the script's own moves
    /// are drawn at the picture's frame; an object on the ground stands as
    /// the last tick left it (a looping walk's root wraps within a tick).
    /// [rewrite design: the original draws once a tick]
    pub fn offset(&self, actor: usize) -> Option<Vec3> {
        let now = self.offset_at_tick(actor)?;
        let falling = self.actors.get(&actor).is_some_and(|g| g.arc.is_some());
        Some(match self.before.get(&actor) {
            Some(before) if falling && self.ahead > 0. => now + (now - *before) * self.ahead,
            _ => now,
        })
    }

    /// `offset` as the last tick left it.
    fn offset_at_tick(&self, actor: usize) -> Option<Vec3> {
        let g = self.actors.get(&actor)?;
        Some(Vec3::from_array(g.position) - Vec3::from_array(g.script) - Vec3::from_array(g.root))
    }
}

/// The script's position of actor `id` at `frame` and the placement it
/// came from (the drawn placement before the turn about the body centre).
fn script_position(timeline: &Timeline, id: i16, frame: f32) -> Option<([f32; 3], Option<i32>)> {
    let state = timeline.actor_at(id, frame)?;
    let moved = timeline.motion.pose(id, frame);
    let placed = state.placement.map(|p| p.frame);
    let position = moved.position.or(state.placement.map(|p| p.position))?;
    Some((position, placed))
}

/// The script's turn of actor `id` at `frame` (degrees), as the event
/// player draws it: the placement's, its yaw replaced while a turn (0x29)
/// runs.
fn script_turn(timeline: &Timeline, id: i16, frame: f32) -> [f32; 3] {
    let placed = timeline
        .actor_at(id, frame)
        .and_then(|s| s.placement)
        .map_or([0.; 3], |p| p.rotation);
    let moved = timeline.motion.pose(id, frame);
    [placed[0], moved.ry.unwrap_or(placed[1]), placed[2]]
}

/// The motion root's change this tick and the root itself, both in the
/// y-down world (`root_motion`); zero for an actor without its motion.
fn root_change(
    timeline: &Timeline,
    actor: &ActorRuntime,
    frame: f32,
    clock: &mut Option<super::root_motion::Clock>,
    landed: Option<super::landing::Landed>,
) -> ([f32; 3], [f32; 3]) {
    let Some(state) = timeline.actor_at(actor.id, frame) else {
        return ([0.; 3], [0.; 3]);
    };
    // The record's motion, or after a landing the set's (`landing`).
    let (motion, start, elapsed, key) = match actor
        .landing
        .as_ref()
        .and_then(|l| super::landing::playing(l, landed, state.animation.start, frame))
    {
        Some((m, start, t, key)) => (m, start, t, key),
        None => {
            let Some(motion) = actor.motions.get(&state.animation.name) else {
                return ([0.; 3], [0.; 3]);
            };
            (
                &**motion,
                state.animation.motion_start as f32,
                state.elapsed,
                state.animation.start,
            )
        }
    };
    let window = motion.frame_window().unwrap_or((0., 1., 30., 0.));
    let fps = window.2;
    let at = super::root_motion::shown(start, elapsed, window);
    let root = |f: f32| {
        data::motion_eval::root_at(motion, f * 60. / fps)
            .map_or(Vec3::ZERO, |l| Vec3::from_array(l.translation))
    };
    let change = super::root_motion::advance(clock, key, at, root);
    let turn = super::frame::scene_rotation(script_turn(timeline, actor.id, frame));
    (
        super::root_motion::to_world(turn, change),
        super::root_motion::to_world(turn, root(at.frame)),
    )
}

/// Runs after the event's tick: each event object, its root motion and,
/// with a map body, the map collision.
pub fn step(event: Res<Event>, bg: Res<super::BgGroups>, mut grounds: ResMut<Grounds>) {
    // `KH2RW_NO_EVENT_COLLISION=1` leaves every actor at the script's
    // place (comparison aid).
    if *NO_EVENT_COLLISION {
        return;
    }
    step_objects(
        &event.timeline,
        &event.actors,
        event.frame,
        bg.initial,
        &mut grounds,
        |line| eprintln!("{line}"),
    );
}

/// One tick of every event object at event frame `frame`: its root motion
/// and, with a map body, the map collision. `initial` is the background
/// groups the event starts with; `report` takes the test log's lines.
pub(super) fn step_objects(
    timeline: &Timeline,
    actors: &[ActorRuntime],
    frame: f32,
    initial: u64,
    grounds: &mut Grounds,
    mut report: impl FnMut(serde_json::Value),
) {
    grounds.before = grounds
        .actors
        .keys()
        .filter_map(|&i| Some((i, grounds.offset_at_tick(i)?)))
        .collect();
    let Grounds {
        world,
        mask: shown_mask,
        fall_max,
        actors: objects,
        on: was_on,
        landed,
        ..
    } = grounds;
    // The collision's groups follow the event's background groups.
    if let Some(world) = world.as_mut() {
        let mask = timeline.bg_mask(initial, frame);
        if mask != *shown_mask {
            for bit in 0..64u8 {
                let on = mask >> bit & 1 != 0;
                if on != (*shown_mask >> bit & 1 != 0) {
                    world.set_group(bit, on);
                }
            }
            *shown_mask = mask;
        }
    }
    let world = world.as_ref();
    for (index, actor) in actors.iter().enumerate() {
        if !actor.root_motion && actor.body.is_none() {
            continue;
        }
        let Some((script, placed)) = script_position(timeline, actor.id, frame) else {
            // The object went away; the next one starts afresh.
            objects.remove(&index);
            was_on.remove(&index);
            landed.remove(&index);
            continue;
        };
        // A new record leaves the landed motions.
        if let Some(state) = timeline.actor_at(actor.id, frame)
            && landed
                .get(&index)
                .is_some_and(|l| super::landing::left(*l, state.animation.start))
        {
            landed.remove(&index);
        }
        let attached = event::map_collision::attached(timeline, actor.id, frame);
        let on = actor.body.is_some()
            && world.is_some()
            && event::map_collision::switched_on(&timeline.other, timeline, actor.id, frame)
            && !attached;
        let g = objects
            .entry(index)
            .or_insert_with(|| Ground::new(script, placed));
        // FUN_1403b7ca0: nothing for an object with a parent.
        let (root, shown) = if actor.root_motion && !attached {
            root_change(
                timeline,
                actor,
                frame,
                &mut g.clock,
                landed.get(&index).copied(),
            )
        } else {
            g.clock = None;
            ([0.; 3], [0.; 3])
        };
        g.root = shown;
        let change = tick(
            g,
            script,
            placed,
            root,
            on,
            *fall_max,
            |start, disp, airborne| {
                let (Some(world), Some(body)) = (world, actor.body.as_ref()) else {
                    return Solved {
                        position: add(start, disp),
                        ..Default::default()
                    };
                };
                collision::solve(
                    world,
                    body,
                    &Query {
                        start,
                        displacement: disp,
                        airborne,
                        extra_snap: 0.,
                    },
                )
            },
        );
        // FUN_1403b7890 / FUN_1403cb940: the set's motion 5, then 0.
        if change == Some(Change::Land)
            && actor.landing.is_some()
            && let Some(state) = timeline.actor_at(actor.id, frame)
        {
            landed.insert(
                index,
                super::landing::Landed {
                    frame,
                    record: state.animation.start,
                },
            );
        }
        let switched = was_on.insert(index, on) != Some(on);
        if switched || change.is_some() {
            report(
                serde_json::json!({"event":"event_collision","actor":actor.id,
                    "frame":frame.floor() as i32,"on":on,"change":change.map(|c| format!("{c:?}")),
                    "script":g.script,"position":g.position,"root":g.root,
                    "land_motion":change == Some(Change::Land) && actor.landing.is_some()}),
            );
        }
    }
}

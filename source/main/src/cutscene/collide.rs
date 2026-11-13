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
//! an event object has no move request [I]. Root-motion curves
//! (FUN_1403b7ca0) are not applied by the event player at all.
use super::Event;
use bevy::prelude::*;
use collision::{Body, Query, Solved, World};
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

/// One tick of FUN_1403b89a0 for an event object. `solve` is the map solve
/// from the feet by a displacement (`airborne` = the air query).
pub fn tick(
    g: &mut Ground,
    script: [f32; 3],
    placed: Option<i32>,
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
    let disp = g.step;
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
}

impl Grounds {
    pub fn new(world: Option<World>, fall_max: f32) -> Self {
        Grounds {
            world,
            mask: u64::MAX,
            fall_max,
            actors: HashMap::new(),
            on: HashMap::new(),
        }
    }

    /// Where the object stands against where the script put it (added to
    /// the drawn placement).
    pub fn offset(&self, actor: usize) -> Option<Vec3> {
        let g = self.actors.get(&actor)?;
        Some(Vec3::from_array(g.position) - Vec3::from_array(g.script))
    }
}

/// The script's position of actor `id` at `frame` and the placement it
/// came from (the drawn placement before the turn about the body centre).
fn script_position(event: &Event, id: i16, frame: f32) -> Option<([f32; 3], Option<i32>)> {
    let state = event.timeline.actor_at(id, frame)?;
    let moved = event.timeline.motion.pose(id, frame);
    let placed = state.placement.map(|p| p.frame);
    let position = moved.position.or(state.placement.map(|p| p.position))?;
    Some((position, placed))
}

/// Runs after the event's tick: each actor with a map body.
pub fn step(event: Res<Event>, bg: Res<super::BgGroups>, mut grounds: ResMut<Grounds>) {
    let grounds = &mut *grounds;
    // `KH2RW_NO_EVENT_COLLISION=1` leaves every actor at the script's
    // place (comparison aid).
    if *NO_EVENT_COLLISION {
        return;
    }
    let Some(world) = grounds.world.as_mut() else {
        return;
    };
    // The collision's groups follow the event's background groups.
    let mask = event.timeline.bg_mask(bg.initial, event.frame);
    if mask != grounds.mask {
        for bit in 0..64u8 {
            let on = mask >> bit & 1 != 0;
            if on != (grounds.mask >> bit & 1 != 0) {
                world.set_group(bit, on);
            }
        }
        grounds.mask = mask;
    }
    let frame = event.frame;
    for (index, actor) in event.actors.iter().enumerate() {
        let Some(body) = actor.body else {
            continue;
        };
        let Some((script, placed)) = script_position(&event, actor.id, frame) else {
            // The object went away; the next one starts afresh.
            grounds.actors.remove(&index);
            grounds.on.remove(&index);
            continue;
        };
        let on = event::map_collision::switched_on(
            &event.timeline.other,
            &event.timeline,
            actor.id,
            frame,
        ) && !event::map_collision::attached(&event.timeline, actor.id, frame);
        let g = grounds
            .actors
            .entry(index)
            .or_insert_with(|| Ground::new(script, placed));
        let world = &*world;
        let change = tick(
            g,
            script,
            placed,
            on,
            grounds.fall_max,
            |start, disp, airborne| {
                collision::solve(
                    world,
                    &body,
                    &Query {
                        start,
                        displacement: disp,
                        airborne,
                        extra_snap: 0.,
                    },
                )
            },
        );
        let switched = grounds.on.insert(index, on) != Some(on);
        if switched || change.is_some() {
            eprintln!(
                "{}",
                serde_json::json!({"event":"event_collision","actor":actor.id,
                    "frame":frame.floor() as i32,"on":on,"change":change.map(|c| format!("{c:?}")),
                    "script":g.script,"position":g.position})
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A flat floor at engine y = 0 (Y down): the ground query snaps feet
    /// from 24 above to 115 below onto it (Sora-sized body); the air query
    /// lands once the feet are at or below it.
    fn flat(start: [f32; 3], disp: [f32; 3], airborne: bool) -> Solved {
        let end = add(start, disp);
        let mut s = Solved {
            position: end,
            ..Default::default()
        };
        if airborne {
            if end[1] >= 0. {
                s.position[1] = 0.;
            } else {
                s.no_floor = true;
            }
        } else if (-24. ..=115.).contains(&end[1]) {
            s.position[1] = 0.;
        } else {
            s.no_floor = true;
        }
        s
    }

    #[test]
    fn a_body_comes_from_the_first_kind_0_or_4_entry_with_class_6() {
        let entry = |kind, r| data::object_collision::Entry {
            group: 0,
            parts: 0,
            argument: 0,
            kind,
            shape: 0,
            bone: 0,
            position: [0; 3],
            position_height: 115,
            radius: r,
            height: 90,
        };
        let body = event_body(&[entry(1, 35), entry(4, 90), entry(0, 50)], 2).unwrap();
        assert_eq!(
            (body.radius, body.offset, body.mode, body.class),
            (90., 115., 1, 6)
        );
        assert!(event_body(&[entry(1, 35)], 2).is_none());
        assert!(event_body(&[entry(4, 90)], 7).is_none());
    }

    #[test]
    fn on_the_ground_the_feet_snap_onto_the_floor() {
        let mut g = Ground::new([0., -10., 0.], Some(0));
        assert_eq!(tick(&mut g, [0., -10., 0.], Some(0), true, 16., flat), None);
        assert_eq!(g.position, [0., 0., 0.]);
        // Held while the script does not write again.
        assert_eq!(tick(&mut g, [0., -10., 0.], Some(0), true, 16., flat), None);
        assert_eq!(g.position[1], 0.);
        // Off: it stays where the collision left it.
        tick(&mut g, [0., -10., 0.], Some(0), false, 16., flat);
        assert_eq!(g.position[1], 0.);
        // A new placement record puts it back on the script's point.
        tick(&mut g, [0., -10., 0.], Some(30), false, 16., flat);
        assert_eq!(g.position[1], -10.);
    }

    #[test]
    fn with_no_floor_in_reach_it_falls_and_lands() {
        // 200 above the floor (engine y -200).
        let mut g = Ground::new([0., -200., 0.], Some(0));
        assert_eq!(
            tick(&mut g, [0., -200., 0.], Some(0), true, 16., flat),
            Some(Change::Leave)
        );
        let mut ticks = 0;
        let mut landed = false;
        let mut last = g.position[1];
        while ticks < 200 {
            ticks += 1;
            match tick(&mut g, [0., -200., 0.], Some(0), true, 16., flat) {
                Some(Change::Land) => {
                    landed = true;
                    break;
                }
                Some(Change::Leave) => panic!("left the ground twice"),
                None => {}
            }
            // Down only, at most FallMax a tick.
            assert!(g.position[1] >= last && g.position[1] - last <= 16. + 1e-3);
            last = g.position[1];
        }
        assert!(landed);
        assert_eq!(g.position[1], 0.);
        assert!(g.arc.is_none());
        // The gravity curve: about √(2·200/g) ≈ 31 ticks to fall 200,
        // spread by the two-tick steps.
        assert!((25..=45).contains(&ticks), "{ticks}");
    }
}

//! Other players' Gummi ships on the world map (host API 1.7 `players`): a
//! copy of the cursor's ship for each other player, flown from where their
//! games say their ships are, and this game's ship handed to the mods to
//! send. Each map flies only its own ship. [rewrite design: the original
//! has no multiplayer]

use super::*;
use code_mods::players::{self, Ask, Shown};

/// The share of the way to the newest place a shown ship goes a tick.
const FOLLOW: f32 = 0.3;
/// A ship further than this from where its game says it is was put there
/// (a warp, a landing): it does not fly there.
const PUT_THERE: f32 = 2000.;
/// Faster than this a tick, the ship plays its fast motion.
const FAST: f32 = 6.;
/// A name stands this far over a ship (engine units, Y down).
const NAME_HEIGHT: f32 = 60.;

/// One copy of the cursor's ship a slot, hidden until a ship is sent.
pub(super) fn add(actors: &mut Vec<Actor>, cursor: usize) {
    for slot in 1..players::SLOTS as u8 {
        let a = &actors[cursor];
        let copy = Actor {
            live_sounds: Vec::new(),
            kind: Kind::Other(slot),
            model: a.model.clone(),
            motions: a.motions.clone(),
            // No sounds, effects or pushes of its own: its flight is
            // another game's.
            triggers: TriggerMap::default(),
            ranges: RangeMap::default(),
            push: Vec::new(),
            weight: a.weight,
            position: a.position,
            yaw: a.yaw,
            motion: CURSOR_IDLE,
            time: 0.,
            drawn: false,
            tint: [1.; 4],
            shapes: Vec::new(),
            reacts: false,
            pax: None,
            hidden_parts: 0,
            clock: None,
            held: [None; 3],
            episode_effect: None,
            applied: (0, 0),
            blend: 0.,
        };
        actors.push(copy);
    }
}

/// Where each other player's ship is going (x, y, z, yaw), by slot.
#[derive(Default)]
pub(super) struct Targets([Option<[f32; 4]>; players::SLOTS]);

/// One tick: this ship to the mods, the others' asks taken, each shown ship
/// moved toward its newest place.
pub(super) fn tick(mut wm: ResMut<WorldMap>, mut targets: Local<Targets>) {
    if !wm.started {
        return;
    }
    let me = &wm.actors[wm.cursor];
    players::set_ship(Some([
        me.position[0],
        me.position[1],
        me.position[2],
        me.yaw,
    ]));
    let (asks, cleared) = players::take();
    if cleared {
        targets.0 = [None; players::SLOTS];
    }
    for a in asks {
        match a {
            Ask::Ship { slot, at, .. } => targets.0[usize::from(slot)] = Some(at),
            Ask::HideShip { slot } => targets.0[usize::from(slot)] = None,
            // Soras are the field's: none stands on the map.
            Ask::Show { .. } | Ask::Hide { .. } => {}
        }
    }
    for i in 0..wm.actors.len() {
        let Kind::Other(slot) = wm.actors[i].kind else {
            continue;
        };
        let a = &mut wm.actors[i];
        let Some([x, y, z, yaw]) = targets.0[usize::from(slot)] else {
            if a.drawn {
                a.drawn = false;
                players::set_shown(slot, None);
            }
            continue;
        };
        let to = [x, y, z];
        let far = (0..3)
            .map(|k| (to[k] - a.position[k]).powi(2))
            .sum::<f32>()
            .sqrt();
        let step = if !a.drawn || far > PUT_THERE {
            a.position = to;
            a.yaw = yaw;
            0.
        } else {
            for (p, t) in a.position.iter_mut().zip(to) {
                *p += (t - *p) * FOLLOW;
            }
            let turn = (yaw - a.yaw + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU)
                - std::f32::consts::PI;
            a.yaw += turn * FOLLOW;
            far * FOLLOW
        };
        a.drawn = true;
        let wanted = if step > FAST {
            CURSOR_FAST
        } else {
            CURSOR_IDLE
        };
        if a.motion != wanted {
            set_motion(a, wanted, cursor::BLEND);
        }
    }
}

/// Each shown ship's place for the mods, with its point on the HUD's canvas
/// for a name over it.
pub(super) fn shown(
    wm: Res<WorldMap>,
    camera: Query<(&Camera, &GlobalTransform), With<MapCamera>>,
    window: Query<&Window, With<bevy::window::PrimaryWindow>>,
) {
    let camera = camera.single().ok();
    let aspect = window
        .single()
        .ok()
        .map_or(16. / 9., |w| w.width() / w.height().max(1.));
    // A player with no ship drawn here: no place (his Sora's from the room
    // this game left would keep his name hanging over the map).
    for slot in 1..players::SLOTS as u8 {
        let drawn = wm
            .actors
            .iter()
            .any(|a| a.drawn && matches!(a.kind, Kind::Other(s) if s == slot));
        if !drawn && players::shown(slot).is_some() {
            players::set_shown(slot, None);
        }
    }
    for a in &wm.actors {
        let Kind::Other(slot) = a.kind else { continue };
        if !a.drawn {
            continue;
        }
        let over = [a.position[0], a.position[1] - NAME_HEIGHT, a.position[2]];
        let screen = camera.and_then(|(c, at)| {
            crate::test_room::canvas_point(c, at, present::to_scene(over), aspect)
        });
        players::set_shown(
            slot,
            Some(Shown {
                at: a.position,
                yaw: a.yaw,
                top: over[1],
                screen,
            }),
        );
    }
}

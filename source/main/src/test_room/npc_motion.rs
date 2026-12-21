//! The townspeople's moves and their push against Sora and each other, as
//! each object's tick does it (look-02 §2): FUN_1403b89a0 takes the
//! object's own step (the motion root's travel) plus what others pushed
//! into its obj+0xa48, after FUN_1403b9090 has run FUN_14040ad70
//! (`player::body_push::resolve`) against every other object with push
//! shapes (the kind-1 entries; the shop and item keepers have none). The
//! sum goes through the map solve with the object's body (FUN_14016fec0,
//! grounded: turned into the floor plane), so walls stop a push and a
//! walker keeps to the floor. a48 is cleared after the move; a push given
//! to an object that has already moved this frame waits for its next one.
//!
//! [I] Every townsperson's script runs before the moves (the exe moves each
//! one right after its own script), and Sora's share goes through its own
//! solve after his move rather than inside it.
use super::room_area::RoomWorld;
use super::room_state::Game;
use crate::npcs::FieldNpc;
use bevy::prelude::*;
use player::body_push::{Body, resolve};

fn npc_body(n: &FieldNpc, kind: &crate::npcs::NpcKind, immovable: bool) -> Body {
    Body {
        shapes: super::actor_push::shapes(
            &kind.push_shapes,
            (n.position + n.pushed).to_array(),
            n.yaw,
        ),
        weight: crate::npcs::NPC_WEIGHT,
        fixed: immovable,
    }
}

/// P_EX100's kind-1 entry 1 (shape 0, centre 85 up, radius 35, height 55)
/// and Sora's objentry weight 100, for a room that loaded no collision
/// archive for him (npc-01 §4).
const SORA_PUSH: player::body_push::Shape = player::body_push::Shape {
    kind: player::body_push::CYLINDER,
    centre: [0., 85., 0.],
    radius: 35.,
    height: 55.,
};
const SORA_WEIGHT: f32 = 100.;

fn sora_body(game: &Game) -> Body {
    if game.target_state.sora_obj_shapes.is_empty() {
        let p = game.sora.player.position;
        let c = SORA_PUSH.centre;
        return Body {
            shapes: vec![player::body_push::Shape {
                centre: [p[0] + c[0], p[1] + c[1], p[2] + c[2]],
                ..SORA_PUSH
            }],
            weight: SORA_WEIGHT,
            fixed: false,
        };
    }
    super::actor_push::sora(
        &game.target_state.sora_obj_shapes,
        game.sora_record.sora_weight,
        &game.sora.player,
        &game.clips,
    )
}

/// Moves Sora by his push and each live townsperson by its step and push.
/// `talking` is the townsperson in a talk (immovable); `sora_push` holds
/// what the townspeople pushed into Sora for his next move. Returns the
/// tick's push records for the log.
pub fn move_townspeople(
    game: &mut Game,
    npcs: &mut [FieldNpc],
    kinds: &[crate::npcs::NpcKind],
    talking: Option<usize>,
    sora_push: &mut Vec3,
) -> Vec<serde_json::Value> {
    let mut log = Vec::new();
    let pushes = |n: &FieldNpc| n.alive && !n.hidden && !kinds[n.kind].push_shapes.is_empty();
    // Sora's move (he is first in the object list): his a48 and his own
    // pair loop against the townspeople as they stood after their moves.
    let mut acc = std::mem::take(sora_push);
    let mut sora = sora_body(game);
    for (i, n) in npcs.iter_mut().enumerate() {
        if !pushes(n) {
            continue;
        }
        let mut theirs = npc_body(n, &kinds[n.kind], n.immovable(talking == Some(i)));
        let (moved, back) = resolve(&mut sora, &mut theirs, acc.to_array());
        n.pushed += Vec3::from_array(moved);
        acc -= Vec3::from_array(back);
    }
    if acc != Vec3::ZERO {
        let from = Vec3::from_array(game.sora.player.position);
        let to = match &game.world {
            RoomWorld::Map(map) => {
                let airborne = game.sora.player.in_air();
                let (feet, _, _) = map.body_move(
                    &crate::area::SORA_BODY,
                    from.to_array(),
                    acc.to_array(),
                    airborne,
                    crate::area::FLOOR_NONE.0,
                    None,
                );
                Vec3::from_array(feet)
            }
            _ => from + acc,
        };
        // A grounded solve may settle him on the floor; only the push's
        // horizontal travel is his share.
        game.sora.player.position[0] = to.x;
        game.sora.player.position[2] = to.z;
        log.push(
            serde_json::json!({"event":"npc_push","sora_from":from.to_array(),
            "sora_to":to.to_array()}),
        );
    }
    // Each townsperson's move, in list order.
    let sora_at = game.sora.player.position;
    for i in 0..npcs.len() {
        if !npcs[i].alive {
            continue;
        }
        let kind = &kinds[npcs[i].kind];
        let mut acc = npcs[i].pushed;
        if pushes(&npcs[i]) {
            let mut mine = npc_body(&npcs[i], kind, npcs[i].immovable(talking == Some(i)));
            // Sora's shapes stand where the pushes given him so far this
            // frame put them (they wait in his a48 for his next move).
            let mut sora = sora_body(game);
            for s in &mut sora.shapes {
                for (c, d) in s.centre.iter_mut().zip(sora_push.to_array()) {
                    *c += d;
                }
            }
            let (moved, back) = resolve(&mut mine, &mut sora, acc.to_array());
            *sora_push += Vec3::from_array(moved);
            acc -= Vec3::from_array(back);
            for (j, other) in npcs.iter_mut().enumerate() {
                if j == i || !pushes(other) {
                    continue;
                }
                let mut theirs = npc_body(
                    other,
                    &kinds[other.kind],
                    other.immovable(talking == Some(j)),
                );
                let (moved, back) = resolve(&mut mine, &mut theirs, acc.to_array());
                other.pushed += Vec3::from_array(moved);
                acc -= Vec3::from_array(back);
            }
        }
        let n = &mut npcs[i];
        n.pushed = Vec3::ZERO;
        let d = std::mem::take(&mut n.step) + acc;
        if d == Vec3::ZERO {
            continue;
        }
        if acc != Vec3::ZERO {
            log.push(serde_json::json!({"event":"npc_pushed","serial":n.serial,
                "push":acc.to_array(),"sora":sora_at}));
        }
        match (&game.world, kind.map_body.as_ref()) {
            (RoomWorld::Map(map), Some(body)) => {
                let (feet, _, normal) = map.body_move(
                    body,
                    n.position.to_array(),
                    d.to_array(),
                    false,
                    n.floor_normal,
                    None,
                );
                n.position = Vec3::from_array(feet);
                n.floor_normal = normal;
            }
            _ => n.position += d,
        }
    }
    log
}

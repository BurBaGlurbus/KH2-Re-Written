//! Where the party stands when an area starts. The entrance's spawn group
//! holds the leader (objentry PLAYER 0x236) and the two members' places
//! (FRIEND_1 0x237, FRIEND_2 0x238); the area loader makes each member's
//! object anew at its place. A member with no place of its own (an entrance
//! without the FRIEND entry, a third member a code mod keeps in the field,
//! or a place far from where Sora was put) stands at FUN_1403c2fc0's spot
//! round Sora (`forms::return_spot`), as a member does after a Drive form.
//!
//! Before this, an area change moved Sora alone: the members kept the old
//! area's coordinates, far off in the new one (or over no floor), and a
//! battle area's warp block kept them there.

use super::super::room_state::Game;
use bevy::prelude::Vec3;

/// [I] A FRIEND place farther than this (scene units, across the floor)
/// from Sora is not his entrance's: a test run that puts Sora elsewhere.
const PLACE_REACH: f32 = 1000.;

/// The entrance's FRIEND_1 and FRIEND_2 places: scene position (Y up) and
/// scene yaw, read as the leader's place is (`area::loading`).
pub fn friend_places(spawns: &[::area::Spawn]) -> [Option<([f32; 3], f32)>; 2] {
    [::area::FRIEND_1, ::area::FRIEND_2].map(|object| {
        spawns.iter().find(|s| s.entity.object == object).map(|s| {
            let [x, y, z] = s.entity.position;
            ([x, -y, -z], std::f32::consts::PI - s.yaw)
        })
    })
}

/// Puts every member at its place for the area that just started (after
/// `follow_party_table`, so a member the row brings back is placed too).
/// The k-th member in the field takes FRIEND_(k+1); an away member stands
/// by Sora unseen, for when it comes back.
pub fn place_at_entrance(game: &mut Game, places: [Option<([f32; 3], f32)>; 2]) {
    let sora = game.sora.player.position;
    let mut seed = game.tick as u32 | 1;
    let mut sector = 0u8;
    let mut in_field = 0usize;
    let mut placed = Vec::new();
    for i in 0..game.party.len() {
        let away = game.party[i].away;
        let place = if away {
            None
        } else {
            in_field += 1;
            places
                .get(in_field - 1)
                .copied()
                .flatten()
                .filter(|(at, _)| near(*at, sora))
        };
        let (at, yaw, from) = match place {
            Some((at, yaw)) => (at, yaw, "friend_point"),
            None => {
                let (at, yaw) =
                    player::forms::return_spot(&game.world, sora, &mut seed, &mut sector);
                (at, yaw, "ring")
            }
        };
        let m = &mut game.party[i];
        m.follower.enter_area(at, yaw);
        m.riding = None;
        placed.push(serde_json::json!({"member":m.kind.name,"at":at,"yaw":yaw,
            "from":from,"away":m.away,"stored":m.stored}));
    }
    if !placed.is_empty() {
        let tick = game.tick;
        game.event(serde_json::json!({"event":"party_entrance","tick":tick,
            "sora":sora,"placed":placed}));
    }
}

fn near(at: [f32; 3], sora: [f32; 3]) -> bool {
    let d = Vec3::from_array(at) - Vec3::from_array(sora);
    d.x.hypot(d.z) <= PLACE_REACH && d.y.abs() <= PLACE_REACH
}

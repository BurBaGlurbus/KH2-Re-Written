//! Port Royal's medals left by an object that isn't a battle object. Every
//! object's spawn setup (FUN_1403b4bd0 / FUN_1403b3080, through each class's
//! vtable) reads its spawn record's byte +0x31 by world: in Port Royal
//! (0x10) a battle object (+0x6c8 bit 1, set by YS::BTLOBJ's constructor
//! FUN_1403d2da0) carries that many medals (+0xd1c, `Carried`); any other
//! object scatters them around itself at once (FUN_14040b6c0) onto the
//! medal list (DAT_142ae9e80, the YS::PRIZE_CA object whose constructor
//! FUN_14040b540 registers it).
//!
//! The objects of objentry type 22 are made by FUN_1404129d0 by their sub
//! type; none of them is a battle object (sub 6 is YS::PRIZE_CA, a
//! PRIZEOBJ). In the installed Port Royal areas the only such record with
//! the byte is ca01's PRIZE_CA_SEA (set b_61, 123 medals), which program 54
//! (CA01_MS204) places; the PLAYER and M_EX950 records with it are battle
//! objects.
use super::enemy_script;
use super::room_area::{RoomWorld, to_world};
use super::room_state::Game;
use crate::area::AreaSource;

/// FUN_1404129d0's objects (the prize managers and their kin).
const PRIZE_OBJECT_TYPE: u8 = 22;
/// DAT_140717008 for Port Royal.
const PORT_ROYAL: u8 = 0x10;

/// The map's segment query in the executable's frame (as the crowds use
/// it, FUN_14040c2b0 -> FUN_140171350).
struct MapFloor<'a>(&'a RoomWorld);

impl enemy::crowd::Floor for MapFloor<'_> {
    fn floor(&self, from: [f32; 3], to: [f32; 3], mask: u32) -> Option<[f32; 3]> {
        match self.0 {
            RoomWorld::Map(map) => map
                .line(to_world(from), to_world(to), mask)
                .map(|(p, _)| to_world(p)),
            RoomWorld::Triangles(_) => None,
        }
    }
}

/// Called with the spawns an area places: each Port Royal prize object with
/// medals scatters them where it stands.
pub fn at_spawn(game: &mut Game, spawns: &[::area::Spawn], world: u8, source: &AreaSource) {
    if world != PORT_ROYAL {
        return;
    }
    let mut made = Vec::new();
    for s in spawns {
        let n = s.entity.raw[0x31];
        let prize = source
            .object(s.entity.object)
            .is_some_and(|o| o.object_type == PRIZE_OBJECT_TYPE);
        if n == 0 || !prize {
            continue;
        }
        // The object's own position (+0x670) is its spawn point as it is
        // set up [I]; the executable's frame (Y down) throughout.
        let at = s.entity.position;
        let mut rng = game
            .enemy
            .as_mut()
            .map_or_else(Default::default, |e| std::mem::take(&mut e.rng));
        let offsets = enemy::traps::medal::scatter_offsets(u32::from(n), || {
            rng.0 = rng.0.wrapping_mul(0x10dcd);
            rng.0
        });
        if let Some(e) = game.enemy.as_mut() {
            e.rng = rng;
        }
        for [ox, oz] in offsets {
            // FUN_1403f3dd0(p, p, 1000, 200, 4): onto the floor between 200
            // above and 1200 below, else where it is; then 6.2 above.
            let p = [at[0] + ox, at[1], at[2] + oz];
            let mut p = enemy::crowd::drop_to_floor(&MapFloor(&game.world), p);
            p[1] -= enemy::traps::medal::SCATTER_LIFT;
            made.push(enemy::traps::medal::sitting_medal(to_world(p)));
        }
        let heights: Vec<f32> = made.iter().map(|m| m.orb.position[1]).collect();
        let low = heights.iter().copied().fold(f32::INFINITY, f32::min);
        let high = heights.iter().copied().fold(f32::NEG_INFINITY, f32::max);
        let tick = game.tick;
        game.event(serde_json::json!({"event":"medal_scatter","tick":tick,
            "object":s.entity.object,"serial":s.entity.serial,"count":n,"at":to_world(at),
            "heights":[low, high],"first":made.iter().take(3).map(|m| m.orb.position).collect::<Vec<_>>()}));
    }
    if made.is_empty() {
        return;
    }
    if let Ok(mut t) = enemy_script::fighters_teamwork().lock() {
        t.medals.prizes.extend(made);
    }
}

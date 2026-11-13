//! [Tour aid] `KH2RW_TOUR_RIDE_BODY=<tick>,<actor>,<rider>`: on `tick` a
//! party member (`m0`, `m1`, ...) or another battle actor (`a<id>`) is put 60
//! above the middle of `actor`'s largest floor polygon, so that it lands on
//! that object's collision mesh and rides it (FUN_14040a0a0) as the object
//! moves. Not the executable: unattended runs have no other way to get a
//! member or an enemy onto a moving mesh.

use super::{Game, enemy_gallery::GalleryActor};

/// Who is dropped onto the mesh.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Rider {
    /// A party member, by its index in the room's party.
    Member(usize),
    /// Another battle actor, by its id.
    Actor(u64),
}

/// The drop asked for: tick, the actor whose meshes are ridden, the rider.
pub fn parse(v: &str) -> Option<(u64, u64, Rider)> {
    let mut parts = v.split(',').map(str::trim);
    let tick = parts.next()?.parse().ok()?;
    let actor = parts.next()?.parse().ok()?;
    let rider = parts.next()?;
    let rider = if let Some(m) = rider.strip_prefix('m') {
        Rider::Member(m.parse().ok()?)
    } else {
        Rider::Actor(rider.strip_prefix('a')?.parse().ok()?)
    };
    parts.next().is_none().then_some((tick, actor, rider))
}

fn asked() -> Option<(u64, u64, Rider)> {
    static ASKED: std::sync::OnceLock<Option<(u64, u64, Rider)>> = std::sync::OnceLock::new();
    *ASKED.get_or_init(|| parse(&std::env::var("KH2RW_TOUR_RIDE_BODY").ok()?))
}

/// The centre of the largest polygon that faces up among `meshes` placed by
/// `place` (engine-frame row-vector matrices), scene side.
pub fn floor_point(
    meshes: &[(i32, collision::World)],
    place: impl Fn(i32) -> Option<[f32; 16]>,
) -> Option<[f32; 3]> {
    let mut best: Option<(f32, [f32; 3])> = None;
    for (bone, world) in meshes {
        let Some(t) = place(*bone) else { continue };
        let at = |v: [f32; 3]| {
            [0, 1, 2].map(|i| v[0] * t[i] + v[1] * t[4 + i] + v[2] * t[8 + i] + t[12 + i])
        };
        for (i, p) in world.polygons().iter().enumerate() {
            let c: Vec<[f32; 3]> = p.corners.iter().map(|&v| at(v)).collect();
            if c.len() < 3 {
                continue;
            }
            // The polygon's own normal, turned by the placement: a floor
            // faces up (engine -y).
            let Some(n) = world.polygon_normal(i as u16) else {
                continue;
            };
            let up = n[0] * t[1] + n[1] * t[5] + n[2] * t[9];
            let len = (0..3)
                .map(|k| {
                    let v = n[0] * t[k] + n[1] * t[4 + k] + n[2] * t[8 + k];
                    v * v
                })
                .sum::<f32>()
                .sqrt();
            if len <= 0. || up / len > -0.5 {
                continue;
            }
            // Twice its area seen from above.
            let area = (1..c.len() - 1)
                .map(|k| {
                    let a = [c[k][0] - c[0][0], c[k][2] - c[0][2]];
                    let b = [c[k + 1][0] - c[0][0], c[k + 1][2] - c[0][2]];
                    (a[0] * b[1] - a[1] * b[0]).abs()
                })
                .sum::<f32>();
            if area <= 0. {
                continue;
            }
            let count = c.len() as f32;
            let centre = [0, 1, 2].map(|k| c.iter().map(|v| v[k]).sum::<f32>() / count);
            if best.is_none_or(|(a, _)| area > a) {
                best = Some((area, [centre[0], -centre[1], -centre[2]]));
            }
        }
    }
    best.map(|(_, p)| p)
}

/// Runs the drop on its tick (after the actors' update).
pub fn drop(game: &mut Game, actors: &mut [GalleryActor], tick: u64) {
    let Some((at, owner, rider)) = asked() else {
        return;
    };
    if tick > at && tick <= at + PROBE_TICKS {
        probe(game, actors, tick, rider);
        return;
    }
    if tick != at {
        return;
    }
    let point = actors.iter().find(|a| a.id == owner).and_then(|a| {
        let battle = a.battle.as_ref()?;
        let meshes = battle.assets.meshes.as_ref()?;
        let (position, yaw) = (a.position, a.yaw);
        floor_point(&meshes.meshes, |bone| {
            super::enemy_combat::mesh_matrix(bone, &battle.bones, position, yaw)
        })
    });
    let mut placed = false;
    if let Some([x, y, z]) = point {
        let to = [x, y + 60., z];
        match rider {
            Rider::Member(i) => {
                if let Some(m) = game.party.get_mut(i) {
                    m.follower.position = to;
                    placed = true;
                }
            }
            Rider::Actor(id) => {
                if let Some(a) = actors.iter_mut().find(|a| a.id == id)
                    && let Some(super::enemy_battle::Brain::Script(s)) =
                        a.battle.as_mut().map(|b| &mut b.brain)
                {
                    s.set_position(to);
                    a.position = bevy::prelude::Vec3::from_array(to);
                    placed = true;
                }
            }
        }
    }
    game.event(
        serde_json::json!({"event":"tour_ride_drop","tick":tick,"actor":owner,
        "rider":format!("{rider:?}"),"at":point,"placed":placed}),
    );
}

/// Ticks after the drop whose rider is logged.
const PROBE_TICKS: u64 = 150;

/// [Log] The rider each tick after the drop: where it is, what it rides, and
/// the floor under it (the map's alone and with the meshes).
fn probe(game: &mut Game, actors: &[GalleryActor], tick: u64, rider: Rider) {
    let (position, riding) = match rider {
        Rider::Member(i) => match game.party.get(i) {
            Some(m) => (m.follower.position, m.riding.map(|r| [r.0, r.1 as u64])),
            None => return,
        },
        Rider::Actor(id) => match actors.iter().find(|a| a.id == id) {
            Some(a) => {
                let riding = match a.battle.as_ref().map(|b| &b.brain) {
                    Some(super::enemy_battle::Brain::Script(s)) => {
                        s.riding().map(|r| [r.owner, r.mesh as u64])
                    }
                    _ => None,
                };
                (a.position.to_array(), riding)
            }
            None => return,
        },
    };
    let floors = match &game.world {
        super::RoomWorld::Map(map) => {
            let [x, y, z] = position;
            let top = y + 1.;
            Some([
                player::World::floor(map, x, z, top),
                map.floor_with_meshes(x, z, top),
            ])
        }
        super::RoomWorld::Triangles(_) => None,
    };
    game.event(serde_json::json!({"event":"tour_ride_probe","tick":tick,
        "rider":format!("{rider:?}"),"position":position,"riding":riding,"floors":floors}));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_drop_names_a_member_or_an_actor() {
        assert_eq!(parse("2160,1,m0"), Some((2160, 1, Rider::Member(0))));
        assert_eq!(parse("10, 2, a7"), Some((10, 2, Rider::Actor(7))));
        assert_eq!(parse("10,2,x7"), None);
        assert_eq!(parse("10,2"), None);
        assert_eq!(parse("10,2,m0,4"), None);
    }
}

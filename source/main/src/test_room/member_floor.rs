//! The room's world as the party members' controller sees it: the same
//! solver, but its "on the floor" test also finds the objects' collision
//! meshes.
//!
//! The executable's members move through FUN_1403b9090 like every object,
//! and whether they stand is the solve's own answer (CB+0x74, FUN_1403ba9a0):
//! FUN_14016fec0 takes the highest floor among the objects' meshes
//! (FUN_140163750) before the map's. The members' controller here asks a
//! floor ray instead ([`player::party_members::Follower::airborne`] and its
//! fall after a flying special), which saw only the map: a member standing on
//! an object's mesh above the map's floor was taken to be in the air, fell
//! in place every tick through air queries, and so never rode the mesh
//! (FUN_140409e70 names a ridden mesh only after a move outside the air
//! query). [I] The ray stands in for the solve's floor bits, as it already
//! did for the map.

use super::RoomWorld;
use player::World;

pub struct MemberWorld<'a>(pub &'a RoomWorld);

/// Feet at `at` (scene) stand on an object's mesh: the highest floor under
/// them is a mesh's, above the map's, and they are on it.
pub fn stands_on_mesh(map: &crate::area::MapWorld, at: [f32; 3]) -> bool {
    let [x, y, z] = at;
    let top = y + 1.;
    let Some(floor) = map.floor_with_meshes(x, z, top) else {
        return false;
    };
    let below = World::floor(map, x, z, top);
    (y - floor).abs() <= 1. && below.is_none_or(|b| floor > b + 1.)
}

impl World for MemberWorld<'_> {
    fn floor(&self, x: f32, z: f32, top: f32) -> Option<f32> {
        match self.0 {
            RoomWorld::Map(m) => m.floor_with_meshes(x, z, top),
            w => w.floor(x, z, top),
        }
    }
    fn resolve_walls(&self, position: [f32; 2], radius: f32, low: f32, high: f32) -> [f32; 2] {
        self.0.resolve_walls(position, radius, low, high)
    }
    fn ledges(&self) -> Option<&dyn player::ledge_hang::Ledges> {
        self.0.ledges()
    }
    fn collide(
        &self,
        start: player::Vec3,
        displacement: player::Vec3,
        airborne: bool,
        body: &player::Body,
    ) -> player::Collided {
        self.0.collide(start, displacement, airborne, body)
    }
    fn collide_riding(
        &self,
        start: player::Vec3,
        displacement: player::Vec3,
        carry: player::Vec3,
        airborne: bool,
        refuse_edges: bool,
        body: &player::Body,
    ) -> player::Collided {
        self.0
            .collide_riding(start, displacement, carry, airborne, refuse_edges, body)
    }
    fn last_edge_refused(&self) -> bool {
        self.0.last_edge_refused()
    }
    fn last_floor_on_object(&self) -> bool {
        self.0.last_floor_on_object()
    }
}

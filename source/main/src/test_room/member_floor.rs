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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::area::MapWorld;
    use data::room_collision::{CollisionMesh, Node, Polygon, RoomCollision};

    /// A generated 2000-square floor at y = 0 (engine frame, Y down).
    fn floor() -> collision::World {
        let v = |x: f32, z: f32| [x, 0., z, 1.].map(f32::to_bits);
        let c = RoomCollision {
            version: 1,
            depth: 0,
            kind: 0,
            table_spans: [[0; 2]; 8],
            nodes: vec![Node {
                children: [-1; 8],
                bounds: [-2000, -2000, -2000, 2000, 2000, 2000],
                mesh_range: [0, 1],
            }],
            meshes: vec![CollisionMesh {
                bounds: [-1000, -10, -1000, 1000, 10, 1000],
                polygon_range: [0, 1],
                visibility: 0,
                group: 0,
                padding: 0,
            }],
            polygons: vec![Polygon {
                ground: 3,
                floor_level: 0,
                vertices: [0, 1, 2, 3],
                plane: 0,
                bounding_box: -1,
                attribute: 0,
            }],
            vertex_bits: vec![
                v(-1000., -1000.),
                v(1000., -1000.),
                v(1000., 1000.),
                v(-1000., 1000.),
            ],
            plane_bits: vec![[0., -1., 0., 0.].map(f32::to_bits)],
            bounding_boxes: vec![],
            attributes: vec![0x11],
        };
        collision::World::new(&c, !0).unwrap()
    }

    /// A translation in the engine's row-vector form.
    fn moved(x: f32, y: f32, z: f32) -> [f32; 16] {
        [1., 0., 0., 0., 0., 1., 0., 0., 0., 0., 1., 0., x, y, z, 1.]
    }

    #[test]
    fn a_member_on_a_raised_mesh_stands_names_it_and_rides_it() {
        // The map's floor at scene y = 0; object 9's mesh, the same square
        // raised to y = 200.
        let map = MapWorld::new(floor());
        map.add_colliders(9, false, vec![(0, floor())]);
        map.place_colliders(9, |_| Some(moved(0., -200., 0.)));
        // The map's ray alone finds 0 under a member on the mesh; with the
        // meshes it is 200, so the member is not in the air.
        assert_eq!(World::floor(&map, 5., 0., 201.), Some(0.));
        let f = map.floor_with_meshes(5., 0., 201.).unwrap();
        assert!((f - 200.).abs() < 1e-3, "{f}");
        let room = RoomWorld::Map(map);
        let RoomWorld::Map(map) = &room else {
            unreachable!()
        };
        let member = MemberWorld(&room);
        assert!((member.floor(5., 0., 201.).unwrap() - 200.).abs() < 1e-3);
        assert!(stands_on_mesh(map, [5., 200., 0.]));
        // On the map's own floor, or in the air above the mesh: no.
        assert!(!stands_on_mesh(map, [5., 0., 0.]));
        assert!(!stands_on_mesh(map, [5., 260., 0.]));
        // A still member on it: the solve of nothing names the mesh ridden.
        map.set_riding(None);
        let feet = map.stand_body([5., 200., 0.]);
        assert!((feet[1] - 200.).abs() < 1e-3, "{feet:?}");
        assert_eq!(map.riding(), Some((9, 0)));
        // The mesh rises 20: the next tick's carry takes the member with it.
        map.place_colliders(9, |_| Some(moved(0., -220., 0.)));
        let (feet, turn) = map.ride_body(feet).expect("riding");
        assert!((feet[1] - 220.).abs() < 1e-3, "{feet:?}");
        assert_eq!(turn, 0.);
        assert_eq!(map.riding(), Some((9, 0)));
    }
}

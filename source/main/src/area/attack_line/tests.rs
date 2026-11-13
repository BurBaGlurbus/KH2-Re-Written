//! The attack ray against generated meshes: a map floor and an object's copy
//! of it raised above.
use super::*;
use data::room_collision::{CollisionMesh, Node, Polygon, RoomCollision};

/// A generated 2000-square floor at y = 0 (engine frame, Y down) whose one
/// polygon has attribute `attr` (0x80: class 4; nibble 1 or 2).
fn floor(attr: u32) -> collision::World {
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
        attributes: vec![attr],
    };
    collision::World::new(&c, !0).unwrap()
}

/// A placement in the engine's row-vector form: uniform scale, then a
/// translation.
fn placed(scale: f32, x: f32, y: f32, z: f32) -> [f32; 16] {
    [
        scale, 0., 0., 0., 0., scale, 0., 0., 0., 0., scale, 0., x, y, z, 1.,
    ]
}

#[test]
fn the_attack_ray_meets_an_object_mesh_before_the_map_and_reads_its_polygon() {
    let map = MapWorld::new(floor(0x91));
    // Object 9's mesh at scene y = 200, surface nibble 2.
    let id = map.add_colliders(9, false, vec![(0, floor(0x82))]);
    map.place_colliders(9, |_| Some(placed(1., 0., -200., 0.)));
    // Straight down from scene y = 500: the mesh is crossed first.
    let (hit, token) = map
        .attack_line([0., 500., 0.], [0., -500., 0.], 4)
        .expect("a hit");
    assert!((hit.point[1] - 200.).abs() < 1e-3, "{:?}", hit.point);
    assert_eq!(hit.material, 2);
    assert_ne!(token, 0);
    assert_eq!(token >> 8, id);
    assert_eq!(map.collider_surface(token, hit.polygon), Some(2));
    let n = map.collider_normal(token, hit.polygon).expect("normal");
    assert!((n[1] - 1.).abs() < 1e-5, "{n:?}");
    // The Keyblade's form of the same test.
    assert_eq!(
        map.attack_hit([0., 500., 0.], [0., -500., 0.])
            .unwrap()
            .material,
        2
    );
    // From below the mesh only the map is left: collider 0.
    let (hit, token) = map
        .attack_line([0., 100., 0.], [0., -500., 0.], 4)
        .expect("a hit");
    assert!(hit.point[1].abs() < 1e-3 && token == 0 && hit.material == 1);
    // Another class sees neither.
    assert!(
        map.attack_line([0., 500., 0.], [0., -500., 0.], 5)
            .is_none()
    );
}

#[test]
fn a_switched_off_or_collapsed_mesh_is_not_tried() {
    let map = MapWorld::new(floor(0x91));
    map.add_colliders(9, false, vec![(0, floor(0x82))]);
    map.place_colliders(9, |_| Some(placed(1., 0., -200., 0.)));
    map.switch_colliders(9, None, false);
    let (_, token) = map.attack_line([0., 500., 0.], [0., -500., 0.], 4).unwrap();
    assert_eq!(token, 0);
    map.switch_colliders(9, None, true);
    // FUN_140173ef0: a row of squared length under 0.01.
    map.place_colliders(9, |_| Some(placed(0.05, 0., -200., 0.)));
    let (_, token) = map.attack_line([0., 500., 0.], [0., -500., 0.], 4).unwrap();
    assert_eq!(token, 0);
    // A token whose owner left reads nothing.
    map.place_colliders(9, |_| Some(placed(1., 0., -200., 0.)));
    let (hit, token) = map.attack_line([0., 500., 0.], [0., -500., 0.], 4).unwrap();
    assert_ne!(token, 0);
    map.clear_colliders(9);
    assert_eq!(map.collider_surface(token, hit.polygon), None);
}

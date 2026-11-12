use super::*;
use data::room_collision::{CollisionMesh, Node as CNode, Polygon, RoomCollision};

/// Sora's body (P_EX100 BAR type 23 entry 0: kind 4, r 90, h 90, ph 115).
const SORA: Body = Body {
    radius: 90.,
    height: 90.,
    offset: 115.,
    mode: 1,
    class: 0,
};

const FLOOR: u32 = 0x11;
const WALL: u32 = 0x12;

/// A 2000-square floor at y = 0 and a wall plane x = 300 facing −x.
fn room(wall_attr: u32) -> RoomCollision {
    let v = |x: f32, y: f32, z: f32| [x, y, z, 1.].map(f32::to_bits);
    let vertex_bits = vec![
        v(-1000., 0., -1000.),
        v(1000., 0., -1000.),
        v(1000., 0., 1000.),
        v(-1000., 0., 1000.),
        // Wall at x = 300 from y = 0 up to y = −400 (Y down).
        v(300., 0., -1000.),
        v(300., 0., 1000.),
        v(300., -400., 1000.),
        v(300., -400., -1000.),
    ];
    let plane_bits = vec![
        [0., -1., 0., 0.].map(f32::to_bits),
        // Normal −x: signed distance = −x + 300.
        [-1., 0., 0., 300.].map(f32::to_bits),
    ];
    let polygons = vec![
        Polygon {
            ground: 3,
            floor_level: 0,
            vertices: [0, 1, 2, 3],
            plane: 0,
            bounding_box: -1,
            attribute: 0,
        },
        Polygon {
            ground: 0,
            floor_level: 0,
            vertices: [4, 7, 6, 5],
            plane: 1,
            bounding_box: -1,
            attribute: 1,
        },
    ];
    RoomCollision {
        version: 1,
        depth: 0,
        kind: 0,
        table_spans: [[0; 2]; 8],
        nodes: vec![CNode {
            children: [-1; 8],
            bounds: [-2000, -2000, -2000, 2000, 2000, 2000],
            mesh_range: [0, 2],
        }],
        meshes: vec![
            CollisionMesh {
                bounds: [-1000, -10, -1000, 1000, 10, 1000],
                polygon_range: [0, 1],
                visibility: 0,
                group: 0,
                padding: 0,
            },
            CollisionMesh {
                bounds: [299, -400, -1000, 301, 0, 1000],
                polygon_range: [1, 2],
                visibility: 0,
                group: 1,
                padding: 0,
            },
        ],
        polygons,
        vertex_bits,
        plane_bits,
        bounding_boxes: vec![],
        attributes: vec![FLOOR, wall_attr],
    }
}

#[test]
fn walking_stays_on_the_floor() {
    let w = World::new(&room(WALL), !0).unwrap();
    let s = solve(
        &w,
        &SORA,
        &Query {
            start: [0., 0., 0.],
            displacement: [10., 0., 5.],
            airborne: false,
            extra_snap: 0.,
        },
    );
    assert!(!s.no_floor);
    assert_eq!(s.floor_polygon, Some(0));
    assert_eq!(s.position, [10., 0., 5.]);
    assert_eq!(floor_info(&w, &s).normal, [0., -1., 0.]);
    assert_eq!(floor_info(&w, &s).ground, 3);
}

#[test]
fn wall_pushes_the_sphere_back_with_clearance() {
    let w = World::new(&room(WALL), !0).unwrap();
    let s = solve(
        &w,
        &SORA,
        &Query {
            start: [180., 0., 0.],
            displacement: [60., 0., 0.],
            airborne: false,
            extra_snap: 0.,
        },
    );
    // The sphere stops r + 0.008 off the wall plane.
    assert!(
        (s.position[0] - (300. - 90. - CLEARANCE)).abs() < 1e-3,
        "{s:?}"
    );
    // The knee sphere did the push; knee pushes are not counted, so the
    // sweep reports no touch (FUN_140174640).
    assert!(!s.touched);
}

#[test]
fn hidden_group_and_non_solid_walls_do_not_block() {
    for (mask, attr) in [(1u64, WALL), (!0, 0x02)] {
        let w = World::new(&room(attr), mask).unwrap();
        let s = solve(
            &w,
            &SORA,
            &Query {
                start: [180., 0., 0.],
                displacement: [60., 0., 0.],
                airborne: false,
                extra_snap: 0.,
            },
        );
        assert_eq!(s.position[0], 240.);
    }
}

#[test]
fn snap_down_limit_is_offset_minus_height() {
    // A floor 24 below snaps; 26 below is a walk-off.
    for (drop, falls) in [(24., false), (26., true)] {
        let w = World::new(&room(WALL), !0).unwrap();
        let s = solve(
            &w,
            &SORA,
            &Query {
                start: [0., -drop, 0.],
                displacement: [5., 0., 0.],
                airborne: false,
                extra_snap: 0.,
            },
        );
        assert_eq!(s.no_floor, falls, "drop {drop}");
        if !falls {
            assert_eq!(s.position[1], 0.);
        }
    }
}

#[test]
fn air_landing_needs_the_feet_behind_the_plane() {
    let w = World::new(&room(WALL), !0).unwrap();
    let above = solve(
        &w,
        &SORA,
        &Query {
            start: [0., -50., 0.],
            displacement: [0., 10., 0.],
            airborne: true,
            extra_snap: 0.,
        },
    );
    assert!(above.no_floor);
    assert_eq!(above.position[1], -40.);
    let through = solve(
        &w,
        &SORA,
        &Query {
            start: [0., -5., 0.],
            displacement: [0., 10., 0.],
            airborne: true,
            extra_snap: 0.,
        },
    );
    assert!(!through.no_floor);
    assert_eq!(through.position[1], 0.);
}

#[test]
fn ray_misses_without_floor() {
    let w = World::new(&room(WALL), 2).unwrap();
    let s = solve(
        &w,
        &SORA,
        &Query {
            start: [0., 0., 0.],
            displacement: [5., 0., 0.],
            airborne: false,
            extra_snap: 0.,
        },
    );
    assert!(s.ray_missed && s.no_floor);
    assert_eq!(s.floor_y, NO_FLOOR);
}

#[test]
fn projection_keeps_length_along_a_slope() {
    // A 45° floor: −normal (down) = (0.7071, 0.7071, 0).
    let h = std::f32::consts::FRAC_1_SQRT_2;
    let p = project_on_floor([10., 0., 0.], [h, h, 0.]);
    assert!((dot(p, p).sqrt() - 10.).abs() < 1e-4);
    assert!(dot(p, [h, h, 0.]).abs() < 1e-4);
}

#[test]
fn the_camera_ray_keeps_nibble_four_polygons_and_reports_normal_and_surface() {
    let (from, to) = ([0., -100., 0.], [600., -100., 0.]);
    // The body query skips nibble-4 polygons; the camera query clears the filter.
    let w = World::new(&room(0x14), !0).unwrap();
    assert!(w.ray(from, to, 0xf).is_none());
    let hit = w.camera_ray(from, to).unwrap();
    assert_eq!(hit.point, [300., -100., 0.]);
    assert_eq!(hit.normal, [-1., 0., 0.]);
    assert_eq!(hit.surface, 4);
    let w = World::new(&room(0x15), !0).unwrap();
    assert_eq!(w.camera_ray(from, to).unwrap().surface, 5);
    // Back faces are not hit.
    assert!(w.camera_ray(to, from).is_none());
}

#[test]
fn attack_ray_hits_only_class_four_polygons() {
    // Bit 7 marks a polygon the attack test sees; the wall's normal faces
    // −x, so a segment moving toward +x crosses its front.
    let solid = World::new(&room(WALL | 0x80), !0).unwrap();
    let hit = solid
        .attack_ray([250., -100., 0.], [350., -100., 0.])
        .expect("the wall is hit");
    assert!((hit.point[0] - 300.).abs() < 1e-3);
    assert_eq!(hit.normal, [-1., 0., 0.]);
    assert_eq!(hit.material, 2);
    assert_eq!(hit.polygon, 1);
    // Without bit 7 the wall does not stop an attack.
    let plain = World::new(&room(WALL), !0).unwrap();
    assert!(
        plain
            .attack_ray([250., -100., 0.], [350., -100., 0.])
            .is_none()
    );
    // The back of the plane and a segment that stops short are misses.
    assert!(
        solid
            .attack_ray([350., -100., 0.], [250., -100., 0.])
            .is_none()
    );
    assert!(
        solid
            .attack_ray([250., -100., 0.], [290., -100., 0.])
            .is_none()
    );
    // The surface nibble is reported (material 1 selects category 0x100).
    let ground = World::new(&room(0x81), !0).unwrap();
    assert_eq!(
        ground
            .attack_ray([250., -100., 0.], [350., -100., 0.])
            .map(|h| h.material),
        Some(1)
    );
}

#[test]
fn the_script_segment_keeps_nibble_four_polygons_of_its_class_only() {
    let (from, to) = ([0., -100., 0.], [600., -100., 0.]);
    // A nibble-4 wall for class 1 (attribute bit 5): the body ray skips it,
    // the script's segment does not; class 2 (bit 6) passes through.
    let w = World::new(&room(0x24), !0).unwrap();
    assert!(w.ray(from, to, 1).is_none());
    assert_eq!(w.segment(from, to, 1).unwrap().0, [300., -100., 0.]);
    assert!(w.segment(from, to, 2).is_none());
}

#[test]
fn push_walls_moves_a_circle_sideways_out_of_walls_only() {
    let w = World::new(&room(WALL), !0).unwrap();
    // Overlapping the wall at x = 300 over its height: pushed to r + 0.008
    // off the plane, z untouched.
    let [x, z] = w.push_walls([280., 50.], 30., -200., -100., 0);
    assert!((x - (300. - 30. - CLEARANCE)).abs() < 1e-3, "{x}");
    assert_eq!(z, 50.);
    // Clear of the wall, or above its top (y < -400), nothing moves; the
    // floor under the circle never pushes.
    assert_eq!(w.push_walls([0., 0.], 30., -60., 10., 0), [0., 0.]);
    assert_eq!(w.push_walls([280., 50.], 30., -600., -500., 0), [280., 50.]);
    // A class whose bit the wall lacks passes through it.
    assert_eq!(w.push_walls([280., 50.], 30., -200., -100., 1), [280., 50.]);
}

/// A translation by (x, y, z) in the engine's row-vector form.
fn moved(x: f32, y: f32, z: f32) -> [f32; 16] {
    [1., 0., 0., 0., 0., 1., 0., 0., 0., 0., 1., 0., x, y, z, 1.]
}

#[test]
fn a_moved_mesh_answers_rays_and_normals_in_the_world() {
    let mut w = World::new(&room(WALL | 0x80), !0).unwrap();
    // The wall at x = 300 moves to x = 400.
    w.set_matrix(moved(100., 0., 0.));
    let hit = w
        .attack_ray([350., -100., 0.], [450., -100., 0.])
        .expect("the moved wall is hit");
    assert!((hit.point[0] - 400.).abs() < 1e-3, "{hit:?}");
    assert_eq!(hit.normal, [-1., 0., 0.]);
    assert!(w.attack_ray([250., -100., 0.], [350., -100., 0.]).is_none());
    // The identity puts it back.
    w.set_matrix(moved(0., 0., 0.));
    assert!(w.attack_ray([250., -100., 0.], [350., -100., 0.]).is_some());
}

#[test]
fn a_raised_collider_floor_wins_and_names_its_collider() {
    // The map's floor at y = 0 and a platform copy raised 200 (Y down).
    let map = World::new(&room(WALL), 1).unwrap();
    let mut platform = World::new(&room(WALL), 1).unwrap();
    platform.set_matrix(moved(0., -200., 0.));
    let colliders = [Collider {
        id: 7,
        world: &platform,
        solid: false,
    }];
    // Falling onto it from above.
    let q = Query {
        start: [0., -220., 0.],
        displacement: [0., 30., 0.],
        airborne: true,
        extra_snap: 0.,
    };
    let s = solve_with(&map, &colliders, None, &SORA, &q);
    assert_eq!(s.collider, Some(0));
    assert!(s.floor_from_collider);
    assert!(!s.no_floor, "{s:?}");
    assert!((s.position[1] + 200.).abs() < 1e-3, "{s:?}");
    assert_eq!(floor_info_with(&map, &colliders, &s).normal, [0., -1., 0.]);
    // Its own collider is left out: the fall goes on toward the map.
    let s = solve_with(&map, &colliders, Some(7), &SORA, &q);
    assert_eq!(s.collider, None);
    assert!(s.position[1] > -200.);
}

#[test]
fn a_solid_moved_wall_pushes_and_a_floor_only_one_does_not() {
    // The map has only its floor (the wall group hidden); a collider copy's
    // wall moves to x = 400.
    let map = World::new(&room(WALL), 1).unwrap();
    let mut wall = World::new(&room(WALL), !0).unwrap();
    wall.set_matrix(moved(100., 0., 0.));
    let q = Query {
        start: [280., 0., 0.],
        displacement: [60., 0., 0.],
        airborne: false,
        extra_snap: 0.,
    };
    for (solid, stops) in [(true, true), (false, false)] {
        let colliders = [Collider {
            id: 3,
            world: &wall,
            solid,
        }];
        // A body without the knee sphere (mode 0): FUN_1401638f0 keeps a
        // collider's push only when the sweep reports a touch, and knee
        // pushes are not counted.
        let body = Body { mode: 0, ..SORA };
        let s = solve_with(&map, &colliders, None, &body, &q);
        if stops {
            assert!(
                (s.position[0] - (400. - 90. - CLEARANCE)).abs() < 1e-3,
                "{s:?}"
            );
        } else {
            assert_eq!(s.position[0], 340.);
        }
    }
}

/// A floor at y = 0 and, in its own mesh, a ledge strip 50 wide at y = −1000
/// (Y down) along x from 0 to 600 over z −850..−800, wound so its z = −850
/// edge runs toward +x.
fn ledge_room(strip_attr: u32) -> RoomCollision {
    let mut c = room(WALL);
    let v = |x: f32, y: f32, z: f32| [x, y, z, 1.].map(f32::to_bits);
    let base = c.vertex_bits.len() as i16;
    c.vertex_bits.extend([
        v(0., -1000., -850.),
        v(600., -1000., -850.),
        v(600., -1000., -800.),
        v(0., -1000., -800.),
    ]);
    c.polygons.push(Polygon {
        ground: 0,
        floor_level: 0,
        vertices: [base, base + 1, base + 2, base + 3],
        plane: 0,
        bounding_box: -1,
        attribute: 2,
    });
    c.attributes.push(strip_attr);
    c.meshes.push(CollisionMesh {
        bounds: [0, -1010, -860, 600, -990, -790],
        polygon_range: [2, 3],
        visibility: 0,
        group: 2,
        padding: 0,
    });
    c.nodes[0].mesh_range = [0, 3];
    c
}

#[test]
fn the_ledge_search_takes_the_nearest_edge_of_a_flagged_polygon() {
    let w = World::new(&ledge_room(0x402), !0).unwrap();
    // Sora's hang point 150 above his feet, 60 out from the strip's outer
    // edge, facing it (+z).
    let p = [300., -1010., -910.];
    let bx = [190., -1040., -1020., 410., -950., -800.];
    let l = w.ledge(p, bx, [0., 0., 1.]).expect("ledge");
    assert_eq!(l.polygon, 2);
    assert_eq!(l.point, [300., -1000., -850.]);
    assert_eq!((l.from, l.to), ([0., -1000., -850.], [600., -1000., -850.]));
    // Without bit 10 the strip is not a ledge.
    let plain = World::new(&ledge_room(0x2), !0).unwrap();
    assert_eq!(plain.ledge(p, bx, [0., 0., 1.]), None);
}

#[test]
fn a_ledge_in_a_mesh_switched_off_is_not_live() {
    let mut w = World::new(&ledge_room(0x402), !0).unwrap();
    assert!(w.polygon_live(2));
    w.set_group(2, false);
    assert!(!w.polygon_live(2));
    assert!(w.polygon_live(0xffff));
    // A switched-off mesh is not gathered either.
    let bx = [190., -1040., -1020., 410., -950., -800.];
    assert_eq!(w.ledge([300., -1010., -910.], bx, [0., 0., 1.]), None);
}

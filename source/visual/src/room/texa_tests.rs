use super::*;

#[test]
fn a_render_target_resizes_without_copying_its_old_texture() {
    let image = render_target(4, 4, TextureFormat::Rgba8UnormSrgb);
    assert!(image.data.is_none());
    // Bevy would copy the old texture, which has no COPY_SRC: a validation
    // error that quits the game at the first resize (fullscreen).
    assert!(!image.copy_on_resize);
    assert!(
        !image
            .texture_descriptor
            .usage
            .contains(bevy::render::render_resource::TextureUsages::COPY_SRC)
    );
}

#[test]
fn animated_positions_keep_storage_and_exact_vertex_bytes() {
    let mut reused = mesh(vec![[0.; 3]; 12], vec![[0.25, 0.75]; 12], vec![[1.; 4]; 12]);
    let mut replaced = reused.clone();
    let storage = match reused.attribute(Mesh::ATTRIBUTE_POSITION).unwrap() {
        VertexAttributeValues::Float32x3(values) => (values.as_ptr(), values.capacity()),
        _ => unreachable!(),
    };
    // Preserve signed zero, subnormals, infinities and NaN payloads too:
    // this presentation helper copies bits and does not reinterpret them.
    let words = [0, 0x80000000, 1, 0x3f800001, 0x7f800000, 0x7fc01234];
    for count in [12, 3, 0, 9, 12] {
        let positions = || {
            (0..count).map(|i| {
                std::array::from_fn(|axis| f32::from_bits(words[(i + axis) % words.len()]))
            })
        };
        replaced.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions().collect::<Vec<_>>());
        update_positions(&mut reused, positions());
        assert_eq!(
            reused.create_packed_vertex_buffer_data(),
            replaced.create_packed_vertex_buffer_data()
        );
        match reused.attribute(Mesh::ATTRIBUTE_POSITION).unwrap() {
            VertexAttributeValues::Float32x3(values) => {
                assert_eq!(values.as_ptr(), storage.0);
                assert_eq!(values.capacity(), storage.1);
                assert_eq!(values.len(), count);
            }
            _ => unreachable!(),
        }
    }
}

#[test]
fn a_part_mesh_shares_vertices_and_draws_the_same_corners() {
    // Two triangles over vertices 0 1 2 / 2 1 3; corner 4 repeats vertex 1
    // with another UV, so only corner 3 is shared.
    let corners = [0, 1, 2, 2, 1, 3];
    let at = |v: u32| [v as f32, 1., 2.];
    let positions: Vec<_> = corners.iter().map(|&v| at(v)).collect();
    let mut uvs = vec![[0.; 2]; 6];
    uvs[4] = [0.5, 0.];
    let colors = vec![[1.; 4]; 6];
    let mesh = part_mesh(&corners, positions.clone(), uvs, colors);
    assert_eq!(mesh.count_vertices(), 5);
    let Some(Indices::U32(indices)) = mesh.indices() else {
        panic!("no indices");
    };
    let Some(VertexAttributeValues::Float32x3(held)) = mesh.attribute(Mesh::ATTRIBUTE_POSITION)
    else {
        panic!("no positions");
    };
    let drawn: Vec<_> = indices.iter().map(|&i| held[i as usize]).collect();
    assert_eq!(drawn, positions);
}

#[test]
fn a_part_mesh_takes_positions_corner_by_corner() {
    let corners = [0, 1, 2, 2, 1, 3];
    let at = |v: u32, k: f32| [v as f32 * k, k, 0.];
    let positions = |k: f32| corners.iter().map(|&v| at(v, k)).collect::<Vec<_>>();
    let mut meshes = Assets::<Mesh>::default();
    let id = meshes.add(part_mesh(
        &corners,
        positions(1.),
        vec![[0.; 2]; 6],
        vec![[1.; 4]; 6],
    ));
    set_positions(&mut meshes, &id, positions(2.));
    let mesh = meshes.get(&id).unwrap();
    let Some(Indices::U32(indices)) = mesh.indices() else {
        panic!("no indices");
    };
    let Some(VertexAttributeValues::Float32x3(held)) = mesh.attribute(Mesh::ATTRIBUTE_POSITION)
    else {
        panic!("no positions");
    };
    let drawn: Vec<_> = indices.iter().map(|&i| held[i as usize]).collect();
    assert_eq!(drawn, positions(2.));
}

#[test]
fn animated_positions_create_and_grow_missing_storage() {
    let mut reused = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::MAIN_WORLD,
    );
    let mut replaced = reused.clone();
    for count in [0, 3, 257, 1] {
        let positions = || (0..count).map(|i| [i as f32, -0., 0.5]);
        replaced.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions().collect::<Vec<_>>());
        update_positions(&mut reused, positions());
        assert_eq!(
            reused.create_packed_vertex_buffer_data(),
            replaced.create_packed_vertex_buffer_data()
        );
    }
}

#[test]
fn arena_floor_ends_at_walls_when_tile_does_not_divide_width() {
    let (room, mesh) = arena(1000., 800., 300.);
    let floor: Vec<_> = room
        .collision_triangles
        .iter()
        .filter(|t| t.surface_flags == ARENA_FLOOR)
        .collect();
    assert_eq!(floor.len(), 7 * 7 * 2);
    for t in &floor {
        for p in t.corners {
            assert!((-1000. ..=1000.).contains(&p.x));
            assert!((-1000. ..=1000.).contains(&p.z));
            assert_eq!(p.y, 0.);
        }
    }
    for edge in [-1000., 1000.] {
        assert!(floor.iter().any(|t| t.corners.iter().any(|p| p.x == edge)));
        assert!(floor.iter().any(|t| t.corners.iter().any(|p| p.z == edge)));
    }
    assert_eq!(mesh.positions.len(), room.collision_triangles.len() * 3);
}

fn texa(frames: Vec<[u16; 4]>) -> Texa {
    Texa {
        env: 0,
        x: 2,
        y: 1,
        w: 2,
        h: 4,
        sprites: vec![vec![1; 2 * 4 * 4], vec![2; 2 * 4 * 4]],
        frames,
        start: 0,
    }
}

#[test]
fn frames_hold_then_show_sprites_and_jump_back() {
    // hold 2, sprite 0 for 2, sprite 1 for 2, jump back 3 frames.
    let t = texa(vec![
        [1, 2, 2, 0],
        [0, 2, 2, 0],
        [0, 2, 2, 1],
        [0xfff2, 0, 0, 0],
    ]);
    // 0xfff2: ctrl nibble 2, jump (i16)0xfff2 >> 4 = -1 frame.
    let mut p = TexaPlayer::default();
    let mut seen = Vec::new();
    for _ in 0..14 {
        seen.push(p.tick(&t));
    }
    assert_eq!(seen[0], None);
    assert!(seen.contains(&Some(0)));
    assert!(seen.contains(&Some(1)));
    // The cycle repeats sprite 1 after the jump.
    assert_eq!(seen.last().copied().flatten(), Some(1));
}

#[test]
fn upload_keeps_the_border_rows() {
    let t = texa(vec![[0, 1, 1, 1]]);
    let (w, h) = (4u32, 6u32);
    let mut data = vec![9u8; (w * h * 4) as usize];
    texa_upload(&t, 1, [0, 0], w, h, &mut data);
    let px = |x: u32, y: u32| data[((y * w + x) * 4) as usize];
    assert_eq!(px(2, 1), 9, "row 0 of the sprite stays");
    assert_eq!(px(2, 2), 2);
    assert_eq!(px(3, 3), 2);
    assert_eq!(px(2, 4), 9, "last sprite row stays");
    assert_eq!(px(1, 2), 9, "outside the rectangle");
}

#[test]
fn alpha_chunks_draw_batch_by_batch_in_leader_order() {
    // Same layer: chunks 0 and 2 share a texture and are one batch, drawn
    // at chunk 0's slot, before chunk 1; chunk 3's layer sorts it apart
    // but its leader's index still places it last.
    let d = [
        (5, 0, 16, 1, 0x4000),
        (6, 0, 16, 1, 0x4000),
        (5, 0, 16, 1, 0x4000),
        (5, 0, 18, 1, 0x4000),
    ];
    assert_eq!(draw_order(&d, &[0; 4], &[]), [0, 2, 1, 3]);
    // An isolated texture is never merged.
    assert_eq!(draw_order(&d, &[0; 4], &[5]), [0, 1, 2, 3]);
}

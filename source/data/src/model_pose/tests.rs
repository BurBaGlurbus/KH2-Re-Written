use super::*;
fn bone(parent: i32, scale: f32, x: f32) -> BoneRecord {
    BoneRecord {
        header_i32: [0, parent, 0, 0],
        header_i16: [0, 0, parent as i16, 0, 0, 0, 0, 0],
        transform_bits: [scale, scale, scale, 0., 0., 0., 0., 0., x, 0., 0., 0.].map(f32::to_bits),
    }
}
fn skinning(bones: Vec<BoneRecord>, assignments: Vec<Vec<Influence>>) -> Skinning {
    let mut ends = Vec::new();
    let mut influences = Vec::new();
    for assignment in assignments {
        influences.extend(assignment);
        ends.push(influences.len() as u32);
    }
    Skinning {
        bones,
        influences,
        ends,
        shadow: None,
    }
}
#[test]
fn weighted_vertices_sum_as_the_full_transform_does() {
    let v = [1.5, -2.25, 0.125, 0.75].map(f32::to_bits);
    let w = [-3.5, 0.5, 7., 0.25].map(f32::to_bits);
    let skin = skinning(
        vec![bone(-1, 1., 10.), bone(0, 1., 1.)],
        vec![vec![
            Influence {
                matrix: 0,
                vertex_bits: v,
            },
            Influence {
                matrix: 1,
                vertex_bits: w,
            },
        ]],
    );
    let turn = |k: f32| {
        let mut m = IDENTITY;
        m[0] = [k.cos(), k.sin(), 0.1, 0.];
        m[1] = [-k.sin(), k.cos(), 0.2, 0.];
        m[3] = [k, 2. * k, 3. * k, 1.];
        m
    };
    let matrices = [turn(0.3), turn(1.7)];
    let a = transform4(v.map(f32::from_bits), &matrices[0]);
    let b = transform4(w.map(f32::from_bits), &matrices[1]);
    let expected: [f32; 3] = std::array::from_fn(|i| 0. + a[i] + b[i]);
    let got = skin.positions_with(&matrices).unwrap();
    assert_eq!(got[0].map(f32::to_bits), expected.map(f32::to_bits));
}
#[test]
fn skinning_serializes_as_one_list_per_vertex() {
    let skin = skinning(
        Vec::new(),
        vec![
            vec![Influence {
                matrix: 1,
                vertex_bits: [1, 2, 3, 4],
            }],
            vec![
                Influence {
                    matrix: 0,
                    vertex_bits: [5, 6, 7, 8],
                },
                Influence {
                    matrix: 2,
                    vertex_bits: [9, 10, 11, 12],
                },
            ],
        ],
    );
    assert_eq!(
        serde_json::to_value(&skin).unwrap(),
        serde_json::json!({"bones": [], "assignments": [
            [{"matrix": 1, "vertex_bits": [1, 2, 3, 4]}],
            [{"matrix": 0, "vertex_bits": [5, 6, 7, 8]},
             {"matrix": 2, "vertex_bits": [9, 10, 11, 12]}],
        ]})
    );
}
#[test]
fn retained_skinning_reuses_single_and_weighted_bindings_without_packets() {
    let skin = skinning(
        vec![bone(-1, 1., 10.), bone(0, 1., 1.)],
        vec![
            vec![Influence {
                matrix: 1,
                vertex_bits: [2., 0., 0., 0.].map(f32::to_bits),
            }],
            vec![
                Influence {
                    matrix: 0,
                    vertex_bits: [1., 0., 0., 0.5].map(f32::to_bits),
                },
                Influence {
                    matrix: 1,
                    vertex_bits: [2., 0., 0., 0.5].map(f32::to_bits),
                },
            ],
        ],
    );
    let pose = skin.bind_pose(PoseProfile::Legacy).unwrap();
    assert_eq!(pose.position_bits[0].map(f32::from_bits), [13., 0., 0.]);
    assert_eq!(pose.position_bits[1].map(f32::from_bits), [13.5, 0., 0.]);
    assert!(skin.pose(vec![], PoseProfile::Legacy, "authored").is_err());
    assert_eq!(
        skin.bind_pose(PoseProfile::Legacy).unwrap().position_bits,
        pose.position_bits
    );
}
#[test]
fn raw_source_matrices_skin_directly_without_fabricated_parent_or_ik_poses() {
    let skin = skinning(
        vec![bone(-1, 1., 100.), bone(0, 1., 200.)],
        vec![vec![Influence {
            matrix: 1,
            vertex_bits: [2., 0., 0., 0.].map(f32::to_bits),
        }]],
    );
    let mut bytes = vec![0; 0x90 + 224];
    let body = &mut bytes[0x90..];
    body[..4].copy_from_slice(&1u32.to_le_bytes());
    body[8..12].copy_from_slice(&224u32.to_le_bytes());
    for (at, value) in [(16, 2u32), (32, 0), (36, 1), (40, 96)] {
        body[at..at + 4].copy_from_slice(&value.to_le_bytes());
    }
    for (matrix, x) in [10f32, 20.].into_iter().enumerate() {
        let at = 96 + matrix * 64;
        for (word, value) in [(0, 1f32), (5, 1.), (10, 1.), (15, 1.), (12, x)] {
            body[at + word * 4..at + word * 4 + 4].copy_from_slice(&value.to_le_bytes());
        }
    }
    let motion = crate::motion::read_interpolated(&bytes).unwrap();
    assert!(motion.sample_fk(&skin.bones, 0).is_err());
    assert!(crate::motion_eval::evaluate(&skin.bones, &motion, 0.).is_err());
    let (pose, metadata) = skin.sample_evaluated(&motion, 0.).unwrap();
    assert_eq!(pose.position_bits[0].map(f32::from_bits), [22., 0., 0.]);
    assert_eq!(pose.matrix_bits[1][12], 20f32.to_bits());
    assert!(metadata.joints.is_empty());
    assert_eq!(
        skin.sample_fk(&motion, 0).unwrap().position_bits,
        pose.position_bits
    );
}
#[test]
fn distinct_parent_scale_routes_and_homogeneous_weights() {
    let b = [bone(-1, 2., 10.), bone(0, 1., 1.)];
    let legacy = bind_matrices(&b, PoseProfile::Legacy).unwrap();
    let modern = bind_matrices(&b, PoseProfile::Modern).unwrap();
    assert_eq!(legacy[1][3][0], 11.);
    assert_eq!(modern[1][3][0], 12.);
    assert_eq!(transform3([2., 0., 0.], &legacy[1])[0], 13.);
    assert_eq!(transform3([2., 0., 0.], &modern[1])[0], 16.);
    assert_eq!(
        transform4([1., 0., 0., 0.5], &legacy[0])[0] + transform4([2., 0., 0., 0.5], &legacy[1])[0],
        13.5
    );
    assert_eq!(
        transform4([1., 0., 0., 0.5], &modern[0])[0] + transform4([2., 0., 0., 0.5], &modern[1])[0],
        17.
    );
}
#[test]
fn fused_vector_order_retains_small_cancellation_result() {
    let mut m = [[0.; 4]; 4];
    m[0][0] = -f32::from_bits(0x3f800002);
    m[1][0] = f32::from_bits(0x3f800001);
    let result = transform4([1., f32::from_bits(0x3f800001), 0., 0.], &m);
    assert_eq!(result[0].to_bits(), 0x28800000);
}
#[test]
fn quaternion_order_and_matrix_preserve_authored_axis_permutation() {
    let a = [0.5; 4];
    let b = [0., 0., 1., 0.];
    assert_eq!(quaternion_product(a, b), [0.5, -0.5, 0.5, -0.5]);
    assert_eq!(quaternion_product(b, a), [-0.5, 0.5, 0.5, -0.5]);
    assert_eq!(
        transform3([1., 2., 3.], &quaternion_matrix(a)),
        [3., 1., 2.]
    );
}
#[test]
fn rejects_overflow_and_unknown_profiles_without_substitution() {
    assert!(
        bind_matrices(
            &[bone(-1, 1., f32::MAX), bone(0, 1., f32::MAX)],
            PoseProfile::Legacy
        )
        .is_err()
    );
    assert!(
        bind_matrices(
            &[bone(-1, f32::MAX, 0.), bone(0, f32::MAX, 0.)],
            PoseProfile::Modern
        )
        .is_err()
    );
    assert!(serde_json::from_str::<PoseProfile>("\"unknown\"").is_err());
    assert!(read_pose(&[], PoseProfile::Legacy).is_err());
}
#[test]
fn rejects_forward_parents_nonfinite_and_oversized_bone_arrays() {
    for profile in [PoseProfile::Legacy, PoseProfile::Modern] {
        assert!(bind_matrices(&[bone(0, 1., 0.)], profile).is_err());
        assert!(bind_matrices(&[bone(-1, f32::NAN, 0.)], profile).is_err());
        let bones: Vec<_> = (0..2049).map(|_| bone(-1, 1., 0.)).collect();
        assert!(bind_matrices(&bones, profile).is_err());
    }
}

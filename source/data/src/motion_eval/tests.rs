use super::*;

#[test]
fn euler_round_trip_and_composition_order() {
    let e = [0.3, -0.4, 1.1];
    let back = to_euler(from_euler(e));
    for i in 0..3 {
        assert!((back[i] - e[i]).abs() < 1e-5, "{back:?}");
    }
    // Rz*Ry*Rx applies X first: rotate +Y by X 90deg -> +Z, then Z 90deg keeps +Z.
    let v = rotate(
        from_euler([std::f32::consts::FRAC_PI_2, 0., std::f32::consts::FRAC_PI_2]),
        [0., 1., 0.],
    );
    assert!((v[2] - 1.).abs() < 1e-5, "{v:?}");
}

#[test]
fn two_joint_ik_reaches_reachable_target() {
    let locals = [
        Local {
            scale: [1.; 3],
            rotation: [0.; 3],
            translation: [0.; 3],
        },
        Local {
            scale: [1.; 3],
            rotation: [0., 0., 0.15],
            translation: [30., 0., 0.],
        },
        Local {
            scale: [1.; 3],
            rotation: [0.; 3],
            translation: [40., 0., 0.],
        },
    ];
    let root = World {
        rotation: IDENTITY,
        translation: [0., 100., 0.],
        scale: [1.; 3],
    };
    let mut world = vec![World::compose(&root, &locals[0])];
    world.push(World::compose(&world[0], &locals[1]));
    world.push(World::compose(&world[1], &locals[2]));
    let target = [10., 50., 20.];
    solve_two_joint(
        &mut world,
        &locals,
        [30., 40.],
        root,
        false,
        [0, 1, 2],
        target,
        None,
    );
    let d = length(sub(world[2].translation, target));
    assert!(d < 1e-3, "end misses target by {d}");
    // Segment lengths are preserved.
    assert!((length(sub(world[1].translation, world[0].translation)) - 30.).abs() < 1e-3);
    // Unreachable targets stretch to full extension toward the target.
    solve_two_joint(
        &mut world,
        &locals,
        [30., 40.],
        root,
        false,
        [0, 1, 2],
        [0., -100., 0.],
        None,
    );
    assert!((length(sub(world[2].translation, world[0].translation)) - 70.).abs() < 0.01);
}

#[test]
fn blend_poses_ends_and_keeps_bone_lengths() {
    // A two-joint chain; the pose swings its second joint a quarter turn.
    let parents = [-1, 0];
    let pose = |angle: f32| {
        let root = World {
            rotation: IDENTITY,
            translation: [0., 100., 0.],
            scale: [1.; 3],
        };
        let child = World::compose(
            &root,
            &Local {
                scale: [1.; 3],
                rotation: [0., 0., angle],
                translation: [40., 0., 0.],
            },
        );
        [root, child]
    };
    let (a, b) = (pose(0.), pose(std::f32::consts::FRAC_PI_2));
    let at0 = blend_poses(&parents, &a, &b, 0.);
    let at1 = blend_poses(&parents, &a, &b, 1.);
    for k in 0..3 {
        assert!((at0[1].translation[k] - a[1].translation[k]).abs() < 1e-4);
        assert!((at1[1].translation[k] - b[1].translation[k]).abs() < 1e-4);
    }
    let dot = |p: Quat, q: Quat| p.iter().zip(&q).map(|(x, y)| x * y).sum::<f32>().abs();
    assert!(dot(at1[1].rotation, b[1].rotation) > 0.9999);
    // Halfway the rotation is a half-way turn (nlerp of two axes) and
    // the root offset still holds: a plain mix of the joints would
    // shorten the bone.
    let mid = blend_poses(&parents, &a, &b, 0.5);
    let reach = length(sub(mid[1].translation, mid[0].translation));
    assert!((reach - 40.).abs() < 1e-3, "{reach}");
    let turn = (std::f32::consts::FRAC_PI_4 / 2.).sin();
    assert!(
        (mid[1].rotation[2] - turn).abs() < 5e-3,
        "{:?}",
        mid[1].rotation
    );
}

#[test]
fn a_helper_that_turns_over_does_not_carry_its_children_with_it() {
    // Root, a helper under it that turns 172 degrees between the poses,
    // and a joint under the helper whose own place stays put.
    let parents = [-1, 0, 1];
    let helpers = [false, true, false];
    let root = World {
        rotation: IDENTITY,
        translation: [0., 60., 0.],
        scale: [1.; 3],
    };
    let child = World {
        rotation: axis_angle([1., 0., 0.], 0.3),
        translation: [10., 90., 5.],
        scale: [1.; 3],
    };
    let pose = |turn: f32| {
        let helper = World {
            rotation: axis_angle([0., 1., 0.], turn),
            translation: [0., 70., 0.],
            scale: [1.; 3],
        };
        [root, helper, child]
    };
    let (a, b) = (pose(0.), pose(172f32.to_radians()));
    for w in [0.25, 0.5, 0.75] {
        let mid = blend_poses_with_helpers(&parents, &helpers, &a, &b, w);
        for k in 0..3 {
            assert!((mid[2].translation[k] - child.translation[k]).abs() < 1e-3);
        }
        let q = mid[1].rotation;
        let norm = q.iter().map(|c| c * c).sum::<f32>().sqrt();
        assert!((norm - 1.).abs() < 1e-3, "{q:?}");
    }
    // Without the helper mark the child swings with the helper's turn.
    let plain = blend_poses(&parents, &a, &b, 0.5);
    assert!(length(sub(plain[2].translation, child.translation)) > 1.);
}

#[test]
fn the_aligned_axes_blend_keeps_the_axis_a_turn_is_about() {
    // A 172 degree turn about Y keeps Y: halfway the Y axis is still Y.
    let a = IDENTITY;
    let b = axis_angle([0., 1., 0.], 172f32.to_radians());
    let mid = blend_axes_aligned(a, b, 0.5);
    let y = rotate(mid, [0., 1., 0.]);
    assert!((y[1] - 1.).abs() < 1e-4, "{y:?}");
    let x0 = blend_axes_aligned(a, b, 0.);
    assert!(dot(rotate(x0, [1., 0., 0.]), [1., 0., 0.]) > 0.9999);
}

/// A generated leg: root 0, a helper 1 the chain hangs from, the chain
/// top 2 (a helper, as on the installed players), middle 3, end 4 (a
/// helper) and a toe 5. The middle joint sits one top length along the
/// top's X and bends about Z after its roll; the end sits one middle
/// length along the middle joint's X.
fn leg(top: Vec3, bend: f32, roll: f32, hip: f32) -> (Vec<i32>, Vec<bool>, Vec<f32>, Vec<World>) {
    let parents = vec![-1, 0, 1, 2, 3, 4];
    let helpers = vec![false, true, true, false, true, false];
    let lengths = vec![0., 0., 30., 28., 6., 3.];
    let locals = [
        ([0., 0.2, 0.], [5., 90., -3.]),
        ([0., 0., hip], [8., -4., 2.]),
        (top, [3., -2., 1.]),
        ([roll, 0., bend], [30., 0., 0.]),
        ([0.1, -0.2, 0.3], [28., 0., 0.]),
        ([0., 0.4, 0.], [6., 0., 0.]),
    ];
    let root = World {
        rotation: IDENTITY,
        translation: [0.; 3],
        scale: [1.; 3],
    };
    let mut world: Vec<World> = Vec::new();
    for (j, (rotation, translation)) in locals.into_iter().enumerate() {
        let p = if parents[j] < 0 {
            root
        } else {
            world[parents[j] as usize]
        };
        world.push(World::compose(
            &p,
            &Local {
                scale: [1.; 3],
                rotation,
                translation,
            },
        ));
    }
    (parents, helpers, lengths, world)
}

fn leg_chain(roll: f32) -> Vec<ChainTop> {
    vec![ChainTop {
        joint: 2,
        level: 2,
        mid_roll: roll,
    }]
}

fn same_world(a: &World, b: &World, tolerance: f32) -> bool {
    let (ma, mb) = (a.matrix(), b.matrix());
    (0..4).all(|r| (0..3).all(|k| (ma[r][k] - mb[r][k]).abs() <= tolerance))
}

#[test]
fn a_chain_blend_ends_on_each_pose() {
    let (parents, helpers, lengths, a) = leg([0.3, -0.5, -1.2], 0.9, 0.4, 0.2);
    let (_, _, _, b) = leg([-0.6, 0.4, -0.7], 1.4, -0.7, -0.5);
    let chains = ChainBlend {
        lengths: &lengths,
        from: &leg_chain(0.4),
        to: &leg_chain(-0.7),
    };
    for (w, pose) in [(0., &a), (1., &b)] {
        let out = blend_poses_with_chains(&parents, &helpers, &chains, &a, &b, w);
        for j in 0..6 {
            assert!(
                same_world(&out[j], &pose[j], 2e-4),
                "weight {w} joint {j}: {:?} vs {:?}",
                out[j],
                pose[j]
            );
        }
    }
}

#[test]
fn a_blended_chain_keeps_its_bones_and_reaches_the_mixed_target() {
    let (parents, helpers, lengths, a) = leg([0.3, -0.5, -1.2], 0.9, 0.4, 0.2);
    let (_, _, _, b) = leg([-0.6, 0.4, -0.7], 1.4, -0.7, -0.5);
    let chains = ChainBlend {
        lengths: &lengths,
        from: &leg_chain(0.4),
        to: &leg_chain(-0.7),
    };
    let reach = |pose: &[World]| {
        add(
            pose[3].translation,
            rotate(pose[3].rotation, [lengths[3], 0., 0.]),
        )
    };
    for w in [0.25, 0.5, 0.75] {
        let out = blend_poses_with_chains(&parents, &helpers, &chains, &a, &b, w);
        // The hip and its helper are the same in both poses' frames, so
        // the mixed records are the mixed world points.
        let start: Vec3 = std::array::from_fn(|k| {
            a[2].translation[k] + (b[2].translation[k] - a[2].translation[k]) * w
        });
        let target: Vec3 = std::array::from_fn(|k| {
            let (ra, rb) = (reach(&a), reach(&b));
            ra[k] + (rb[k] - ra[k]) * w
        });
        assert!(length(sub(out[2].translation, start)) < 1e-3);
        let thigh = length(sub(out[3].translation, out[2].translation));
        assert!((thigh - 30.).abs() < 1e-3, "{thigh}");
        assert!(length(sub(out[4].translation, target)) < 1e-3);
        assert!((length(sub(out[4].translation, out[3].translation)) - 28.).abs() < 1e-3);
        // The axis mix alone neither keeps the target nor the knee.
        let plain = blend_poses_with_helpers(&parents, &helpers, &a, &b, w);
        assert!(length(sub(plain[4].translation, target)) > 0.5);
        // Joints outside the chain blend as before.
        for j in [0, 1] {
            assert!(same_world(&out[j], &plain[j], 1e-6));
        }
    }
}

#[test]
fn chains_the_poses_do_not_share_blend_as_plain_joints() {
    let (parents, helpers, lengths, a) = leg([0.3, -0.5, -1.2], 0.9, 0.4, 0.2);
    let (_, _, _, b) = leg([-0.6, 0.4, -0.7], 1.4, -0.7, -0.5);
    let plain = blend_poses_with_helpers(&parents, &helpers, &a, &b, 0.5);
    let arm = [ChainTop {
        joint: 2,
        level: 3,
        mid_roll: 0.,
    }];
    // Only one pose lists the chain, or the levels differ.
    for (from, to) in [
        (&leg_chain(0.4)[..], &[][..]),
        (&[][..], &leg_chain(0.4)[..]),
        (&leg_chain(0.4)[..], &arm[..]),
    ] {
        let chains = ChainBlend {
            lengths: &lengths,
            from,
            to,
        };
        let out = blend_poses_with_chains(&parents, &helpers, &chains, &a, &b, 0.5);
        for j in 0..6 {
            assert!(same_world(&out[j], &plain[j], 0.));
        }
    }
}

#[test]
fn a_chain_on_a_middle_joint_stops_the_walk() {
    // Two legs on one hip: chains at 2 and 6. A listed chain at 3 (the
    // first chain's middle joint) is never reached, and its cursor then
    // holds back the chain at 6 too (0x1401c3e6a).
    let (mut parents, mut helpers, mut lengths, a) = leg([0.3, -0.5, -1.2], 0.9, 0.4, 0.2);
    let (_, _, _, b) = leg([-0.6, 0.4, -0.7], 1.4, -0.7, -0.5);
    let (_, _, _, a2) = leg([0.1, 0.2, -1.0], 0.5, 0.1, 0.2);
    let (_, _, _, b2) = leg([-0.4, 0.1, -0.9], 1.1, 0.3, -0.5);
    let mut a = a;
    let mut b = b;
    parents.extend([1, 6, 7, 8]);
    helpers.extend([true, false, true, false]);
    lengths.extend([30., 28., 6., 3.]);
    a.extend_from_slice(&a2[2..]);
    b.extend_from_slice(&b2[2..]);
    let top = |joint: usize| ChainTop {
        joint,
        level: 2,
        mid_roll: 0.,
    };
    let solve = |list: &[ChainTop]| {
        let chains = ChainBlend {
            lengths: &lengths,
            from: list,
            to: list,
        };
        blend_poses_with_chains(&parents, &helpers, &chains, &a, &b, 0.5)
    };
    let both = solve(&[top(2), top(6)]);
    let stuck = solve(&[top(2), top(3), top(6)]);
    let plain = blend_poses_with_helpers(&parents, &helpers, &a, &b, 0.5);
    assert!(!same_world(&both[7], &plain[7], 1e-3));
    for j in 0..10 {
        assert!(same_world(&stuck[j], &both[j], 0.) || j >= 6, "joint {j}");
    }
    for j in 6..10 {
        assert!(same_world(&stuck[j], &plain[j], 0.), "joint {j}");
    }
}

#[test]
fn a_middle_roll_mixes_the_short_way_round() {
    let pi = std::f32::consts::PI;
    // 3 and -3 are 0.28 apart across pi, not 6 apart through zero.
    assert!((mix_angle(3.0, -3.0, 0.5).abs() - pi).abs() < 1e-3);
    assert!((mix_angle(3.0, -3.0, 0.25) - (3. + (2. * pi - 6.) / 4.)).abs() < 1e-5);
    assert!((mix_angle(0.5, 1.5, 0.25) - 0.75).abs() < 1e-6);
    assert!((mix_angle(-3.0, 3.0, 1.) - 3.0).abs() < 1e-5);
}

#[test]
fn chain_tops_take_ik_levels_two_and_three_sorted() {
    let locals: Vec<Local> = (0..40)
        .map(|j| Local {
            scale: [1.; 3],
            rotation: [j as f32 * 0.01, 0., 0.],
            translation: [0.; 3],
        })
        .collect();
    // Joint order entries (joint, flags): levels 0..3, one past the
    // model bones, unsorted.
    let order = [(9, 2), (4, 1), (2, 3 | 64), (30, 2), (6, 0), (5, 2 | 128)];
    let chains = chain_tops(&order, 20, &locals);
    let got: Vec<(usize, u8)> = chains.iter().map(|c| (c.joint, c.level)).collect();
    assert_eq!(got, [(2, 3), (5, 2), (9, 2)]);
    assert!((chains[0].mid_roll - 0.03).abs() < 1e-6);
    // At most 32, taken in table order before the sort.
    let many: Vec<(usize, u8)> = (0..40).rev().map(|j| (j, 2)).collect();
    let chains = chain_tops(&many, 40, &locals);
    assert_eq!(chains.len(), 32);
    assert_eq!(chains[0].joint, 8);
}

#[test]
fn aim_axes_default_and_pole() {
    // Aiming along +X with no pole: Y = (-0, 1, 0), Z = X x Y.
    let (y, z) = aim_axes([1., 0., 0.], None);
    assert!(
        (y[1] - 1.).abs() < 1e-6 && (z[2] - 1.).abs() < 1e-6,
        "{y:?} {z:?}"
    );
    // A pole off to +Z (perpendicular to the aim) becomes Y; Z = X x Y.
    let (y, z) = aim_axes([1., 0., 0.], Some([0., 0., 5.]));
    assert!((y[2] - 1.).abs() < 1e-6, "{y:?}");
    assert!((z[1] + 1.).abs() < 1e-6, "{z:?}");
    // Only the pole's part perpendicular to the aim counts.
    let (y, _) = aim_axes([1., 0., 0.], Some([3., 4., 0.]));
    assert!((y[1] - 1.).abs() < 1e-6, "{y:?}");
}

#[test]
fn euler_near_keeps_the_previous_branch() {
    // A solved rotation is written back as the angles nearest the old
    // ones, so a channel that sat past a half turn keeps counting.
    let q = from_euler([0.3, -0.2, 0.4]);
    let e = euler_near(q, [0.3 + std::f32::consts::TAU, -0.2, 0.4]);
    assert!((e[0] - (0.3 + std::f32::consts::TAU)).abs() < 1e-4, "{e:?}");
    // The alternate solution (x + pi, pi - y, z + pi) is taken when it
    // is the shorter turn from the previous angles.
    let pi = std::f32::consts::PI;
    let e = euler_near(q, [0.3 + pi, pi + 0.2, 0.4 + pi]);
    assert!((e[0] - (0.3 + pi)).abs() < 1e-4, "{e:?}");
    assert!((e[1] - (pi + 0.2)).abs() < 1e-4, "{e:?}");
    assert!((e[2] - (0.4 + pi)).abs() < 1e-4, "{e:?}");
    // Gimbal lock (y = +-90 degrees): the angles still rebuild the
    // rotation.
    let q = from_euler([0.5, std::f32::consts::FRAC_PI_2, 0.2]);
    let e = euler_near(q, [0.; 3]);
    let again = from_euler(e);
    let dot = q.iter().zip(&again).map(|(a, b)| a * b).sum::<f32>().abs();
    assert!(dot > 0.9999, "{e:?} {dot}");
}

/// Two linear keys: (0, 1) with tangents in 0.5 / out 2, and (10, 3) with
/// in 0.25 / out 0.75, at 30 fps. Synthetic bytes only.
fn two_key_motion() -> (InterpolatedMotion, Curve) {
    let table = || crate::motion::Table {
        offset: 0,
        stride: 0,
        bytes: Vec::new(),
    };
    let mut header = vec![0u32; 36];
    header[34] = 30f32.to_bits();
    let m = InterpolatedMotion {
        raw: None,
        header_words: [0; 4],
        interpolated_header_words: header,
        bone_count: 1,
        total_bone_count: 1,
        initial_poses: Vec::new(),
        forward_curves: Vec::new(),
        inverse_curves: Vec::new(),
        keys: vec![[1, 0, 0, 1], [(1 << 2) | 1, 1, 2, 3]],
        key_tail_bytes: Vec::new(),
        time_bits: vec![0f32.to_bits(), 10f32.to_bits()],
        value_bits: vec![1f32.to_bits(), 3f32.to_bits()],
        tangent_bits: [0.5f32, 2., 0.25, 0.75].map(f32::to_bits).to_vec(),
        constraints: table(),
        activations: table(),
        limiters: table(),
        expressions: table(),
        expression_nodes: table(),
        helpers: table(),
        joints: table(),
        root: table(),
        external_effectors: table(),
        extra_sha256: String::new(),
        extra_size: 0,
        eval_plan: Default::default(),
    };
    let curve = Curve {
        joint_id: 0,
        channel: 3,
        key_count: 2,
        key_start: 0,
    };
    (m, curve)
}

#[test]
fn timed_activations_switch_a_constraint() {
    // No entries: the record's flag.
    assert!(constraint_active(true, &[], 10.));
    assert!(!constraint_active(false, &[], 10.));
    // Guard's shape: on, off from 4, on again from 74.
    let entries = [(-6e7, true), (4., false), (74., true)];
    assert!(constraint_active(false, &entries, 0.));
    assert!(!constraint_active(true, &entries, 4.));
    assert!(!constraint_active(true, &entries, 60.));
    assert!(constraint_active(false, &entries, 74.));
    assert!(constraint_active(false, &entries, 200.));
    // Before the first entry: the opposite of its flag.
    assert!(constraint_active(false, &[(10., false), (20., true)], 5.));
    assert!(!constraint_active(true, &[(10., true), (20., false)], 5.));
    // Halving across many entries lands on the one the time falls in.
    let many: Vec<(f32, bool)> = (0..9).map(|k| (k as f32 * 10., k % 2 == 0)).collect();
    for k in 0..8 {
        let t = k as f32 * 10. + 5.;
        assert_eq!(constraint_active(false, &many, t), k % 2 == 0, "at {t}");
    }
    assert!(!constraint_active(false, &many, 30.));
}

#[test]
fn curve_cycles_past_the_keys() {
    let (m, mut curve) = two_key_motion();
    let at = |curve: &Curve, t: f32| sample_curve(&m, curve, t).unwrap().unwrap();
    assert_eq!(at(&curve, 5.), 2.);
    // Type 0 holds the end keys.
    assert_eq!(at(&curve, 12.), 3.);
    assert_eq!(at(&curve, -2.), 1.);
    // Type 1 extends along the last key's out-tangent and the first
    // key's in-tangent.
    curve.channel = 3 | (1 << 4) | (1 << 6);
    assert_eq!(at(&curve, 12.), 3. + 2. * 0.75);
    assert_eq!(at(&curve, -2.), 1. - 2. * 0.5);
    // Type 2 repeats the key span, type 3 gives zero.
    curve.channel = 3 | (2 << 4) | (2 << 6);
    assert_eq!(at(&curve, 15.), 2.);
    assert_eq!(at(&curve, -5.), 2.);
    curve.channel = 3 | (3 << 4) | (3 << 6);
    assert_eq!(at(&curve, 12.), 0.);
    assert_eq!(at(&curve, -2.), 0.);
}

#[test]
fn expression_curve_nodes_scale_time_and_convert_degrees() {
    let (mut m, curve) = two_key_motion();
    m.forward_curves = vec![curve];
    let node = |kind: i8, value: f32, car: i16, cdr: i16| Node {
        kind,
        global: false,
        element: -1,
        value,
        car,
        cdr,
    };
    // Curve 0 at 2.5 * 60 / 30 = 5 gives 2; kind 43 returns degrees.
    let nodes = [
        node(43, 0., 2, 0),
        node(15, 0., 2, 0),
        node(31, 2.5, -1, -1),
    ];
    let ctx = ExprContext {
        nodes: &nodes,
        locals: &[],
        world: &[],
        clock: 0.,
        motion: &m,
    };
    assert_eq!(ctx.eval(1, 0), Some(2.));
    assert_eq!(ctx.eval(0, 0), Some(2. * RAD_TO_DEG));
}

#[test]
fn reference_limiter_rules() {
    let base = Limiter {
        kind: 1,
        global: false,
        enabled: [false; 6],
        min: [75.; 3],
        max: [75.; 3],
        width: 10.,
        strength: 0.,
    };
    // Hard sphere limits leave the value unchanged (reference behaviour).
    assert_eq!(base.apply([0.; 3], [0., 150., 0.]), [0., 150., 0.]);
    // Soft sphere limits approach the radius.
    let soft = Limiter {
        strength: 0.2,
        ..base
    };
    let p = soft.apply([0.; 3], [0., 150., 0.]);
    assert!(p[1] > 65. && p[1] < 75., "{p:?}");
    // Axis limits clamp relative to the centre.
    let floor = Limiter {
        kind: 2,
        enabled: [false, false, true, false, false, false],
        min: [-999., 15., -999.],
        max: [999.; 3],
        ..base
    };
    assert_eq!(floor.apply([1., 1., 1.], [3., 2., 1.]), [3., 16., 1.]);
    // Type 0 limiters ignore the centre.
    let rotation = Limiter { kind: 0, ..floor };
    assert_eq!(rotation.apply([1., 1., 1.], [3., 2., 1.]), [3., 15., 1.]);
}

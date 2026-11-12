use super::*;

fn tuning() -> JumpTuning {
    // the installed values (po_08 MCF2) re-typed as a synthetic record
    let mut r = vec![0u8; 0x180];
    let mut put = |o: usize, v: f32| r[o..o + 4].copy_from_slice(&v.to_le_bytes());
    put(0, 1.2);
    put(4, 32.0);
    put(8, 32.0);
    put(0xc, 6.0);
    let a = [
        80.0, 350.0, 250.0, 330.0, 250.0, 260.0, 250.0, 260.0, 250.0, 330.0, 1800.0, 5500.0,
    ];
    let b = [
        6.0, 10.0, 9.0, 18.0, 6.0, 12.0, 6.0, 12.0, 12.0, 18.0, 30.0, 30.0,
    ];
    for k in 0..12 {
        put(0x10 + 4 * k, a[k]);
        put(0x40 + 4 * k, b[k]);
    }
    put(0x70, 1200.0);
    put(0x74, 30.0);
    put(0x7c, 100.0);
    put(0x80, 200.0);
    put(0x84, 300.0);
    put(0x88, 400.0);
    put(0x90, 8.0);
    put(0x94, 0.1);
    put(0x98, 0.5);
    put(0x9c, 1.5);
    put(0xa0, 45.0);
    put(0xa4, -0.0872665);
    put(0xa8, 0.349066);
    put(0xac, 10.0);
    put(0xb0, 0.5);
    put(0xb4, 1.7);
    put(0xb8, 20.0);
    put(0xcc, 0.2);
    put(0xd8, 3.0);
    put(0xdc, 200.0);
    put(0xe0, 500.0);
    put(0xe4, 0.3);
    put(0xe8, 0.3);
    put(0xec, 150.0);
    put(0xf0, 2.0);
    put(0xf4, 200.0);
    put(0xf8, 450.0);
    put(0xfc, 0.3);
    put(0x100, 0.3);
    put(0x104, 150.0);
    r[0x8c..0x90].copy_from_slice(&5i32.to_le_bytes());
    JumpTuning::from_record(&r).unwrap()
}

#[test]
fn trampoline_rests_flat_and_sags_under_a_push() {
    let mut tr = Trampoline::new();
    assert_eq!(tr.limits(), (-650.0, 650.0));
    assert!(tr.height(0.0).abs() < 1e-6);
    for _ in 0..5 {
        tr.push(0.0, -50.0);
        tr.step();
    }
    assert!(tr.height(0.0) < -0.001);
    assert_eq!(tr.height(9.0), 0.0);
}

#[test]
fn untimed_bounce_reaches_table_zero() {
    let t = tuning();
    let mut w = BounceWorld::new(t.clone(), [vec![], vec![], vec![]], 2, 1);
    let mut p = Player::enter([0.0, 0.0, 0.0], &t);
    let mut top: f32 = 0.0;
    let mut landed = 0;
    for _ in 0..600 {
        let ev = p.step(&PlayerInput::default(), &mut w);
        w.step_objects();
        top = top.max(p.arc.h);
        landed += ev
            .iter()
            .filter(|e| matches!(e, ObjEvent::Combo(0)))
            .count();
    }
    assert!(landed >= 2);
    // plain trampoline launches aim at A[0] = 80 cm
    assert!(top < 0.85, "{top}");
}

#[test]
fn timed_bounce_goes_higher() {
    let t = tuning();
    let mut w = BounceWorld::new(t.clone(), [vec![], vec![], vec![]], 2, 1);
    let mut p = Player::enter([0.0, 0.0, 0.0], &t);
    let mut top: f32 = 0.0;
    for _ in 0..400 {
        let press = p.arc.grounded && p.arc.t >= 6.0;
        p.step(
            &PlayerInput {
                stick: [0.0; 2],
                bounce: press,
            },
            &mut w,
        );
        w.step_objects();
        top = top.max(p.arc.h);
    }
    assert!(top > 3.0, "{top}");
}

#[test]
fn balloon_launch_uses_kind_table_and_pops() {
    let t = tuning();
    let rows = vec![PrizeRow {
        combo_max: 5,
        rings: vec![(2, 3)],
    }];
    let mut w = BounceWorld::new(t.clone(), [rows, vec![], vec![]], 1, 3);
    let row = BalloonRow {
        heading: 0,
        speed: 0,
        mode: 0,
        delay: 0,
        flags: 0,
        sways: 0,
        sequence: -1,
    };
    w.balloons.push(Balloon::new(
        2,
        row,
        [0.0, -900.0, 0.0],
        0.0,
        None,
        None,
        &t,
    ));
    let mut p = Player::enter([0.0, -1200.0, 0.0], &t);
    p.arc = Arc {
        gravity: 10.0,
        target: 9.0,
        base: 9.0,
        v0: 0.0,
        h: 9.0,
        vy: -0.1,
        t: 1.0,
        grounded: false,
        good: false,
    };
    p.pos = [0.0, world_y(9.0), 0.0];
    p.prev = p.pos;
    p.apex = 0.0;
    let mut popped = false;
    let mut scored = 0;
    for _ in 0..200 {
        let ev = p.step(&PlayerInput::default(), &mut w);
        w.step_objects();
        for e in ev {
            match e {
                ObjEvent::Prizes(v) => {
                    popped = true;
                    assert_eq!(v.len(), 3);
                    assert_eq!(v[0].kind, 2);
                }
                ObjEvent::Score { counter: 0, delta } => scored += delta,
                _ => {}
            }
        }
        if popped {
            break;
        }
    }
    assert!(popped);
    assert_eq!(scored, 1);
    assert_eq!(w.mg.combo, 1);
}

#[test]
fn sequencer_loops_and_returns() {
    let t = tuning();
    let step = |s: u16, v: [u8; 4]| Msq2Step {
        second: s,
        pad: 0,
        value: v,
    };
    let g = vec![
        Msq2Group {
            a: 0,
            b: 0,
            steps: vec![step(0, *b"m_15"), step(2, [1, 0, 0, 0])],
        },
        Msq2Group {
            a: 0,
            b: 1,
            steps: vec![step(0, *b"m_11"), step(1, [2, 0, 0, 0])],
        },
    ];
    let mut s = Sequencer::default();
    let first = s.step(&g, 0, &t);
    assert_eq!(first, vec![*b"m_15"]);
    let mut loops = 0;
    for _ in 0..200 {
        let v = s.step(&g, 0, &t);
        if !v.is_empty() {
            loops += 1;
        }
    }
    assert!(loops >= 1);
    s.start_special(1);
    assert_eq!(s.step(&g, 0, &t), vec![*b"m_11"]);
    for _ in 0..60 {
        s.step(&g, 0, &t);
    }
    assert_eq!(s.seq, 0);
    assert!(!s.special);
}

#[test]
fn balloon_path_travels_then_sways() {
    let t = tuning();
    let row = BalloonRow {
        heading: 0,
        speed: 4,
        mode: 1,
        delay: 0,
        flags: 0,
        sways: 2,
        sequence: -1,
    };
    let mut b = Balloon::new(
        0,
        row,
        [0.0, -500.0, 0.0],
        0.0,
        Some([0.0, -500.0, 0.0]),
        Some([400.0, -500.0, 0.0]),
        &t,
    );
    assert!(b.path);
    assert_eq!(b.travel_frames, 100.0);
    for _ in 0..100 {
        b.step(&t);
    }
    assert!((b.pos[0] - 400.0).abs() < 8.0, "{:?}", b.pos);
    b.land(&t);
    let y = b.pos[1];
    for _ in 0..40 {
        b.step(&t);
    }
    assert!(b.pos[1] > y + 90.0);
}

#[test]
fn mpz8_and_kinds() {
    let mut bytes = b"MPZ8".to_vec();
    bytes.extend_from_slice(&1u32.to_le_bytes());
    bytes.extend_from_slice(&2u32.to_le_bytes());
    bytes.extend_from_slice(&0u32.to_le_bytes());
    let mut row = [0u8; 32];
    row[0] = 5;
    row[2] = 1;
    row[4] = 2;
    row[5] = 3;
    bytes.extend_from_slice(&row);
    row[0] = 10;
    bytes.extend_from_slice(&row);
    let rows = read_mpz8(&bytes).unwrap();
    let tables = [rows.clone(), rows.clone(), rows];
    assert_eq!(prize_row(&tables, false, false, 7).unwrap().combo_max, 10);
    assert_eq!(prize_row(&tables, false, false, 99).unwrap().combo_max, 10);
    assert_eq!(balloon_kind(0x667), Some(3));
    assert_eq!(balloon_kind(0x664), Some(2));
}

#[test]
fn hoppers_stay_in_their_lanes_and_bounds() {
    let t = tuning();
    let tr = Trampoline::new();
    let mut rng = Rand::new(5);
    let mut h = HopperState::enter(Hopper::Tigger, [0.0, 0.0, 0.0], &t, &mut rng);
    let mut motion = MotionNow {
        motion: HOP_JUMP,
        time: 10.0,
        busy: false,
    };
    for _ in 0..2000 {
        let ev = h.step(motion, [300.0, -400.0, 0.0], &tr, &t, &mut rng);
        for e in ev {
            if let ObjEvent::Motion { motion: m, .. } = e {
                motion = MotionNow {
                    motion: m,
                    time: 0.0,
                    busy: false,
                };
            }
            if let ObjEvent::QueueMotion { motion: m, .. } = e {
                motion = MotionNow {
                    motion: m,
                    time: 0.0,
                    busy: false,
                };
            }
        }
        motion.time += 1.0;
        assert_eq!(h.pos[2], 100.0);
        assert!(h.pos[0].abs() <= 650.0 * 0.95 + 1e-3);
    }
}

#[test]
fn camera_pitch_moves_with_the_ramp() {
    let t = tuning();
    let (e0, l0) = camera([100.0, -380.0, 0.0], 0.0, &t);
    let (e1, _) = camera([100.0, -380.0, 0.0], 45.0, &t);
    assert_eq!(l0[0], 50.0);
    assert!(e0[1] < e1[1]);
    assert!((len(sub(e0, [50.0, -380.0, 0.0])) - 1900.0).abs() < 1.0);
}

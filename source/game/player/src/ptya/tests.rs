use super::*;

fn rec(id: u8, kind: u8, alternate: i8, flags: u32, motion: u16) -> Record {
    Record {
        id,
        kind,
        alternate,
        flags,
        motion,
        cos_min: 0.99996,
        cos_max: 1.,
        ..Record::default()
    }
}

/// Sora's ground chain without a target: records 6 (0x1b), 8 (3),
/// 21 (5) and the fallback 6 of 5's alternate.
fn sora() -> Vec<Record> {
    let mut leap = rec(0x1b, kind::ALWAYS, -1, flag::FINISHER, 165);
    leap.ability = 93;
    let mut near = rec(4, kind::ANY, -1, 0, 152);
    (near.far, near.high, near.low) = (180., -20., -110.);
    (near.cos_min, near.cos_max) = (-std::f32::consts::FRAC_1_SQRT_2, 0.92388);
    let mut dash = rec(6, kind::TARGET, -1, 0, 153);
    (dash.near, dash.far, dash.high, dash.low) = (180., 300., -20., -110.);
    vec![
        leap,
        rec(3, kind::ALWAYS, 2, flag::FINISHER, 155),
        rec(2, kind::ANY, -1, flag::FINISHER, 154),
        dash,
        near,
        rec(5, kind::ALWAYS, 6, 0, 151),
        rec(9, kind::ALWAYS, 10, flag::AIR, 181),
        rec(10, kind::TARGET, -1, flag::AIR | 8, 182),
    ]
}

fn state(a: &Abilities) -> State<'_> {
    State {
        abilities: a,
        airborne: false,
        mp_charging: false,
        combo_window: false,
        finisher_window: false,
        actionable: true,
    }
}

fn scene(motion: u16) -> Scene<'static> {
    Scene {
        origin: [0.; 3],
        facing: [0., 1.],
        target: None,
        others: &[],
        jump_height: 160.,
        current_motion: motion,
    }
}

#[test]
fn whiffs_alternate_and_hits_reach_the_finisher() {
    let a = Abilities::default();
    let records = sora();
    let mut c = Combo::default();
    let mut s = state(&a);
    // First press: fresh combo, record 5 (motion 151).
    assert!(advance(&mut c, &s, false));
    assert_eq!(c, Combo { step: 1, finish: 1 });
    let i = select(&records, &s, c, &scene(0), false).unwrap();
    assert_eq!(records[i].motion, 151);
    // A press in the combo window after a hit: step 2, and 5 would
    // repeat 151, so its alternate 6 (motion 153) plays.
    s.combo_window = true;
    s.actionable = false;
    assert!(advance(&mut c, &s, true));
    let i = select(&records, &s, c, &scene(151), false).unwrap();
    assert_eq!(records[i].motion, 153);
    // Third: the step reaches the limit 3, so the finisher (155).
    assert!(advance(&mut c, &s, true));
    assert_eq!(c.step, 3);
    let i = select(&records, &s, c, &scene(153), false).unwrap();
    assert_eq!(records[i].motion, 155);
    // A miss cannot chain inside the window without range 0–2.
    let mut d = Combo { step: 1, finish: 1 };
    assert!(!advance(&mut d, &s, false));
}

#[test]
fn finishing_plus_chains_the_finisher_into_its_alternate() {
    let a = Abilities {
        finishers: 2,
        ..Abilities::default()
    };
    let records = sora();
    let mut s = state(&a);
    s.finisher_window = true;
    s.actionable = false;
    let mut c = Combo { step: 3, finish: 1 };
    assert!(advance(&mut c, &s, true));
    assert_eq!(c, Combo { step: 4, finish: 2 });
    // 3 would repeat 155: its alternate 2 (154) is the fallback.
    let i = select(&records, &s, c, &scene(155), false).unwrap();
    assert_eq!(records[i].motion, 154);
    // Without the ability the window does not chain.
    let b = Abilities::default();
    let s2 = State { abilities: &b, ..s };
    let mut c2 = Combo { step: 3, finish: 1 };
    assert!(!advance(&mut c2, &s2, true));
}

#[test]
fn target_bands_pick_the_dash_and_side_swings() {
    let a = Abilities::default();
    let records = sora();
    let s = state(&a);
    let c = Combo { step: 1, finish: 1 };
    // A target 250 ahead (centre 50 up): the dash (6, motion 153).
    let far = Target {
        centre: [0., 50., 250.],
        radius: 10.,
        height: 20.,
    };
    let sc = Scene {
        target: Some(far),
        others: &[],
        ..scene(0)
    };
    assert_eq!(
        records[select(&records, &s, c, &sc, false).unwrap()].motion,
        153
    );
    // A shape 100 away to the side while facing +Z with no target:
    // record 4 (motion 152).
    let side = [Target {
        centre: [100., 50., 20.],
        radius: 10.,
        height: 20.,
    }];
    let sc = Scene {
        target: None,
        others: &side,
        ..scene(0)
    };
    assert_eq!(
        records[select(&records, &s, c, &sc, false).unwrap()].motion,
        152
    );
    // The ability gate: 0x1b needs bit 93.
    let mut b = Abilities::default();
    b.set(93);
    let s3 = state(&b);
    let fin = Combo { step: 3, finish: 1 };
    assert_eq!(
        records[select(&records, &s3, fin, &scene(0), false).unwrap()].motion,
        165
    );
}

#[test]
fn berserk_lifts_the_limit_while_mp_charges() {
    let mut a = Abilities::default();
    a.set(bit::BERSERK);
    let records = sora();
    let mut s = state(&a);
    s.mp_charging = true;
    let c = Combo { step: 5, finish: 5 };
    assert!(!limit_reached(&s, c));
    assert!(!finisher_allowed(&s, c, 0));
    let i = select(&records, &s, c, &scene(151), false).unwrap();
    assert_eq!(records[i].motion, 153);
}

#[test]
fn airborne_uses_the_air_set_and_falls_back_to_nine() {
    let a = Abilities::default();
    let records = sora();
    let mut s = state(&a);
    s.airborne = true;
    let c = Combo { step: 1, finish: 1 };
    let i = select(&records, &s, c, &scene(4), false).unwrap();
    assert_eq!(records[i].motion, 181);
    // Repeating 181: 9's alternate 10 (182).
    let i = select(&records, &s, c, &scene(181), false).unwrap();
    assert_eq!(records[i].motion, 182);
}

#[test]
fn record_bytes_round_trip() {
    let mut b = [0u8; 0x44];
    b[0] = 5;
    b[1] = 3;
    b[2] = 6;
    b[8..10].copy_from_slice(&151u16.to_le_bytes());
    b[0x30..0x34].copy_from_slice(&1f32.to_le_bytes());
    b[0x40..0x42].copy_from_slice(&97u16.to_le_bytes());
    let r = Record::read(&b).unwrap();
    assert_eq!(
        (r.id, r.kind, r.alternate, r.motion, r.ability),
        (5, 3, 6, 151, 97)
    );
    assert_eq!(r.cos_min, 1.);
    assert!(Record::read(&b[..10]).is_none());
}

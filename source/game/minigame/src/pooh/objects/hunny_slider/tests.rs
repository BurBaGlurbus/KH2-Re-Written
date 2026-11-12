#[test]
fn the_knocked_gopher_arcs_and_is_gone_when_it_lands() {
    use super::*;
    let mut t = SliderTuning {
        speed: 1.0,
        take_reach: 100.0,
        take_reach_with_pooh: 150.0,
        range_near: 0.0,
        range_far: 0.0,
        hit_stun: 90.0,
        pooh_hit_cooldown: 3.0,
        chatter_min: 100.0,
        chatter_max: 200.0,
        knock_speed: 10.0,
        knock_angle: std::f32::consts::FRAC_PI_3,
        knock_height: 50.0,
        pooh_push: 5.0,
        gopher_speed: 6.0,
        gopher_angle: std::f32::consts::FRAC_PI_4,
        prize_flight: 30.0,
    };
    let mut g = GopherKnock::knock(40.0, 0, &t);
    let mut frames = 0;
    while g.step() {
        frames += 1;
        assert!(frames < 200);
    }
    // pi - 60 degrees: it goes toward -x; vy 5.2, fall 1/6: about 62
    // frames up and down.
    assert!(g.offset < 0.0 && (55..70).contains(&frames), "{frames}");
    t.gopher_angle = 0.5;
    assert!(GopherKnock::knock(0.0, 1, &t).vx > 0.0);
    assert!(origin_pickup(7, 250.0) && !origin_pickup(7, 249.0) && !origin_pickup(6, 300.0));
}

#[test]
fn knocked_pooh_arcs_to_the_middle_lands_and_is_pushed() {
    use super::*;
    let t = SliderTuning {
        speed: 1.0,
        take_reach: 100.0,
        take_reach_with_pooh: 150.0,
        range_near: 0.0,
        range_far: 0.0,
        hit_stun: 90.0,
        pooh_hit_cooldown: 3.0,
        chatter_min: 100.0,
        chatter_max: 200.0,
        knock_speed: 10.0,
        knock_angle: std::f32::consts::FRAC_PI_4,
        knock_height: 50.0,
        pooh_push: 5.0,
        gopher_speed: 10.0,
        gopher_angle: 1.0,
        prize_flight: 30.0,
    };
    // Sora on the +x side: Pooh flies toward -x.
    let mut p = PoohOff::knock(100.0, 30.0, &t);
    let mut peak = 0.0f32;
    let mut frames = 0;
    while p.airborne {
        p.step(&t);
        peak = peak.max(p.height);
        frames += 1;
        assert!(frames < 100);
    }
    assert!((peak - 50.0).abs() < 4.0, "peak {peak}");
    assert!(p.lateral < 100.0);
    assert!(p.can_save());
    let landed = p.lateral;
    // He flew past the middle; a hazard on the ground pushes him away
    // from the side he is on, for 3 frames only.
    assert!(landed < 0.0);
    assert!(p.hit(&t));
    assert!(!p.hit(&t));
    for _ in 0..5 {
        p.step(&t);
    }
    assert_eq!(p.lateral, landed + 15.0);
    // Placed: inside the walls and 70 from Sora.
    let mut q = PoohOff::knock(100.0, 30.0, &t);
    q.lateral = 400.0;
    assert_eq!(q.place(0.0, -270.0, 270.0), 0.0);
    assert_eq!(q.lateral, 400.0f32.min(270.0));
    while q.airborne {
        q.step(&t);
    }
    q.lateral = 20.0;
    assert_eq!(q.place(0.0, -270.0, 270.0), 0.0);
    assert_eq!(q.lateral, 70.0);
}

use super::*;

fn t() -> SlideObjTuning {
    SlideObjTuning {
        stun: 90.0,
        knock: 10.0,
        knock_frames: 10.0,
        idle_min: 500.0,
        idle_max: 900.0,
    }
}

#[test]
fn pair_keeps_seventy_apart_inside_the_walls() {
    let (lo, hi) = bounds(-300.0, 300.0);
    let (s, p) = pair(0.0, 20.0, lo, hi, false);
    assert_eq!((s, p), (0.0, 70.0));
    let (s, p) = pair(260.0, 265.0, lo, hi, false);
    assert!(s <= hi && p <= hi);
    assert!((p - s).abs() >= 70.0 - 1e-3);
    let (_, p) = pair(0.0, 10.0, lo, hi, true);
    assert_eq!(p, 10.0);
}

#[test]
fn pooh_knock_and_cooldown() {
    let t = t();
    let mut p = Pooh {
        lateral: -50.0,
        ..Default::default()
    };
    let ev = p.hit(&t, true);
    assert_eq!(
        ev,
        vec![ObjEvent::Score {
            counter: 0,
            delta: -1
        }]
    );
    assert!(p.hit(&t, true).is_empty());
    for _ in 0..10 {
        p.want_lateral(&t);
    }
    assert_eq!(p.lateral, 50.0);
    assert_eq!(p.knock_left, 0.0);
}

#[test]
fn sora_hit_costs_a_counter_in_story_only() {
    let t = t();
    let mut s = SlidePlayer::default();
    let mut p = Pooh::default();
    let ev = s.hit(
        HitTest {
            hits: 1,
            immune: false,
        },
        false,
        true,
        &mut p,
        &t,
    );
    assert!(ev.contains(&ObjEvent::Score {
        counter: 0,
        delta: -1
    }));
    assert_eq!(s.stun, 90.0);
    // already in the hit motion: no second hit
    assert!(
        s.hit(
            HitTest {
                hits: 1,
                immune: false
            },
            false,
            true,
            &mut p,
            &t
        )
        .is_empty()
    );
    let mut s = SlidePlayer::default();
    let ev = s.hit(
        HitTest {
            hits: 1,
            immune: false,
        },
        false,
        false,
        &mut p,
        &t,
    );
    assert!(!ev.iter().any(|e| matches!(e, ObjEvent::Score { .. })));
}

#[test]
fn offers() {
    let mut s = SlidePlayer::default();
    let p = Pooh::default();
    let near = Near {
        gopher: Some((100.0, 400.0, false)),
        pooh: Some((50.0, 200.0)),
        course_free: true,
        paused: false,
    };
    assert_eq!(s.offer(&near, &p), Some(Command::GrabGopher));
    let near = Near {
        gopher: None,
        ..near
    };
    assert_eq!(s.offer(&near, &p), Some(Command::Save));
    let near = Near {
        course_free: false,
        ..near
    };
    assert_eq!(s.offer(&near, &p), None);
}

#[test]
fn gopher_hop_lands() {
    let mut g = Gopher {
        hopping: true,
        v: 2.0,
        ..Default::default()
    };
    let mut n = 0;
    while !g.step() {
        n += 1;
        assert!(n < 100);
    }
    assert!(!g.hopping);
    assert_eq!(lean(-1.0), (0x98, 0x9a));
}

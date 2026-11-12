use super::*;
use crate::pooh::formats::{MissionRecord, Segment, SubRecord};
use crate::pooh::mission::Outcome;

fn record(subs: Vec<SubRecord>) -> MissionRecord {
    MissionRecord {
        number: 0,
        flags: 0,
        class: 0x1f,
        done_bit: 0,
        subs,
    }
}

fn counter(first: u32, max: u32, number: u32) -> SubRecord {
    SubRecord {
        kind: 5,
        words: vec![first, max, 0, number << 24],
    }
}

#[test]
fn scroll_speeds_up_and_caps() {
    let mut s = Scroll {
        pos: 0.0,
        speed: 0.0,
        base: 1.0,
        held: false,
    };
    for _ in 0..40 {
        s.step(1.0, 1.0, 1.0, 10_000);
    }
    assert_eq!(s.speed, SCROLL_MAX);
    s.step(0.0, 0.0, 1.0, 10_000);
    assert!(s.speed < SCROLL_MAX);
    s.step(1.0, 1.0, 1.0, 5);
    assert_eq!(s.pos, 5.0);
}

#[test]
fn rescue_story_clears_on_message() {
    let m = Mission::new(
        Game::BlusteryRescue,
        Mode::Story,
        &record(vec![SubRecord {
            kind: 4,
            words: vec![180, 180, 0, 13],
        }]),
    );
    let mut g = BlusteryRescue::new(
        m,
        RescueTuning {
            scroll: 0.14,
            prize_param: 20.0,
        },
    );
    let ev = g.step(&RescueInput {
        frames: 1,
        path_len: 100,
        ..Default::default()
    });
    assert!(ev.is_empty());
    let ev = g.step(&RescueInput {
        frames: 1,
        message: Some(0x1f1),
        path_len: 100,
        ..Default::default()
    });
    assert!(ev.contains(&Event::MissionComplete));
}

fn course(start: i32, end: i32, segments: Vec<Segment>) -> Course {
    Course {
        start,
        end,
        course: 1,
        light: 1,
        rest: vec![],
        segments,
    }
}

fn slider_tuning() -> SliderTuning {
    SliderTuning {
        speed: 1.0,
        range_near: 8000.0,
        range_far: 8100.0,
        hit_stun: 90.0,
        pooh_hit_cooldown: 10.0,
        chatter_min: 100.0,
        chatter_max: 200.0,
        knock_speed: 10.0,
        knock_angle: 1.0,
        knock_height: 100.0,
        pooh_push: 5.0,
        gopher_speed: 10.0,
        gopher_angle: 1.0,
        take_reach: 100.0,
        take_reach_with_pooh: 150.0,
        prize_flight: 30.0,
    }
}

#[test]
fn slider_runs_courses_then_clears() {
    let seg = Segment {
        start: 2,
        end: 4,
        kind: 2,
        arg: 0,
        tail: 0,
    };
    let courses = vec![course(0, 4, vec![seg]), course(0, 2, vec![])];
    let m = Mission::new(
        Game::HunnySlider,
        Mode::Free,
        &record(vec![counter(0, 9999, 0)]),
    );
    let mut g = HunnySlider::new(m, courses, vec![slider_tuning()], 0, [1, 0, 0]);
    let mut all = Vec::new();
    for _ in 0..30 {
        all.extend(g.step(&SliderInput {
            frames: 1,
            prizes: vec![0],
            ..Default::default()
        }));
    }
    assert!(all.contains(&Event::Segment {
        kind: 2,
        arg: 0,
        frames: 6
    }));
    assert!(all.contains(&Event::Course(1)));
    assert!(all.contains(&Event::MissionComplete));
    assert_eq!(g.mission.counter(0).unwrap().value, 300);
}

#[test]
fn slider_story_hits_fail_at_zero() {
    let m = Mission::new(
        Game::HunnySlider,
        Mode::Story,
        &record(vec![counter(2, 2, 0)]),
    );
    let mut g = HunnySlider::new(
        m,
        vec![course(0, 999, vec![])],
        vec![slider_tuning()],
        0,
        [0; 3],
    );
    g.step(&SliderInput {
        frames: 1,
        sora_hit: true,
        ..Default::default()
    });
    let ev = g.step(&SliderInput {
        frames: 1,
        pooh_hit: true,
        ..Default::default()
    });
    assert!(ev.contains(&Event::MissionFailed));
    assert_eq!(g.mission.outcome, Some(Outcome::Failed));
}

fn bounce_tuning() -> BounceTuning {
    BounceTuning {
        height: [250.0; 12],
        speed: [10.0; 12],
        window: 30.0,
    }
}

#[test]
fn launch_reaches_its_height() {
    let l = launch(&bounce_tuning(), 1, true, None, 0.0, 0.0);
    assert_eq!(l.index, 5);
    // v^2 / (2g) is the reach (2.5 m) and the apex comes at v / g frames.
    assert!((l.speed * l.speed / (2.0 * l.gravity) - 2.5).abs() < 1e-5);
    assert!((l.apex_frames - 0.5).abs() < 1e-5);
    assert_eq!(
        launch(&bounce_tuning(), 0, false, Some(true), 0.0, 0.0).index,
        11
    );
}

#[test]
fn bounce_story_ten_bounces_clear() {
    let m = Mission::new(
        Game::BalloonBounce,
        Mode::Story,
        &record(vec![counter(0, 10, 0)]),
    );
    let mut g = BalloonBounce::new(m, bounce_tuning());
    let press = Contact {
        pressed: true,
        ..Default::default()
    };
    let mut all = Vec::new();
    for _ in 0..10 {
        all.extend(g.step(&BounceInput {
            frames: 1,
            contact: Some(press),
            ..Default::default()
        }));
    }
    assert!(all.contains(&Event::MissionComplete));
    assert_eq!(g.combo, 10);
}

#[test]
fn bounce_free_lives_end_the_run() {
    let rec = record(vec![
        counter(0, 99999, 0),
        counter(1, 1, 1),
        counter(0, 99999, 2),
    ]);
    let mut g = BalloonBounce::new(
        Mission::new(Game::BalloonBounce, Mode::Free, &rec),
        bounce_tuning(),
    );
    g.begin(ScoreRecord::default());
    let idle = Contact::default();
    // Untimed: hovers until the window passes.
    for _ in 0..30 {
        let ev = g.step(&BounceInput {
            frames: 1,
            contact: Some(idle),
            ..Default::default()
        });
        assert!(!ev.iter().any(|e| matches!(e, Event::Launch(_))));
    }
    let ev = g.step(&BounceInput {
        frames: 1,
        contact: Some(idle),
        prizes: vec![1],
        ..Default::default()
    });
    assert!(ev.iter().any(|e| matches!(e, Event::Launch(_))));
    let ev = g.step(&BounceInput {
        frames: 1,
        landed: true,
        ..Default::default()
    });
    assert!(ev.contains(&Event::RecordWritten {
        record: 19,
        state: 5,
        value: 5
    }));
    assert!(ev.contains(&Event::MissionComplete));
}

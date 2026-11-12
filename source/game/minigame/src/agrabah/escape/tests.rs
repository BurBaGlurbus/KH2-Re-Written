use super::*;
use crate::course::data::synth::{N, mpop, tiaf};
use crate::course::data::{read_mpop, read_tiaf};

fn hold(pos: [f32; 3]) -> Vec<([f32; 3], u32, [f32; 3], f32)> {
    vec![(pos, 1, [0.0; 3], 0.0)]
}

/// Two scripted-free-scripted sections; the course moves +x by 1 per
/// frame in section 2; camera sits on the course; Sora/carpet nodes at
/// the course point.
fn course() -> Escape {
    let m = mpop(&[(0, 3, 1), (4, 20, 2), (21, 24, 5)]);
    let mut nodes = Vec::new();
    for id in [1u8, 2, 5] {
        let root = nodes.len() as u8;
        nodes.push(N {
            id,
            sub: 0,
            parent: 0xff,
            flags: 0,
            keys: hold([0.0; 3]),
        });
        nodes.push(N {
            id,
            sub: 0,
            parent: root,
            flags: 0,
            keys: vec![
                ([0.0; 3], 0, [0.0; 3], 0.0),
                ([100.0, 0.0, 0.0], 0, [0.0; 3], 100.0),
            ],
        });
        let course = root + 1;
        nodes.push(N {
            id,
            sub: 1,
            parent: course,
            flags: 0,
            keys: hold([0.0; 3]),
        });
        nodes.push(N {
            id,
            sub: 2,
            parent: course,
            flags: 0,
            keys: hold([0.0, 0.0, -590.0]),
        });
        nodes.push(N {
            id,
            sub: 3,
            parent: course,
            flags: 0,
            keys: hold([0.0, 0.0, -590.0]),
        });
    }
    let t = tiaf(&nodes, true);
    Escape::new(read_mpop(&m).unwrap(), read_tiaf(&t).unwrap()).unwrap()
}

#[test]
fn advances_half_a_frame_per_tick_and_switches_sections() {
    let mut e = course();
    let mut ev = Vec::new();
    for _ in 0..8 {
        e.task_evaluate();
        ev.extend(e.task_advance(1.0));
    }
    // 0 -> 4.0 after 8 ticks: crosses end 3 + 1 on tick 8
    assert_eq!(ev, vec![Event::SectionChanged(1)]);
    assert_eq!(e.frame, 4.0);
    assert!(e.free_control());
}

#[test]
fn end_signal_repeats_every_other_tick() {
    let mut e = course();
    let mut hits = Vec::new();
    for tick in 0..200u32 {
        e.task_evaluate();
        for x in e.task_advance(1.0) {
            if x == Event::Signal(SIGNAL_COURSE_END) {
                hits.push(tick);
            }
        }
    }
    assert_eq!(hits[0] + 1, e.ticks_to_end(1.0) as u32);
    assert_eq!(hits[1] - hits[0], 2);
    assert_eq!(e.section, 2);
    assert!(e.frame == 24.0 || e.frame == 24.5);
}

#[test]
fn scripted_sections_ignore_the_stick() {
    let e = course();
    assert!(!e.free_control());
    assert_eq!(e.steer_wish([1.0, 0.0]), [0.0; 4]);
}

#[test]
fn steer_wish_scales_by_25() {
    let mut e = course();
    e.section = 1;
    let w = e.steer_wish([0.6, 0.8]);
    assert!((w[3] - 25.0).abs() < 1e-4);
    assert!((w[0] - 0.6).abs() < 1e-5 && (w[1] - 0.8).abs() < 1e-5);
}

#[test]
fn velocity_blends_toward_target() {
    let mut e = course();
    e.section = 1;
    e.task_evaluate();
    let mut s = Body::at([0.0; 3]);
    s.wish = [1.0, 0.0, 0.0, 25.0];
    let mv = e.sora_move(&mut s, 1.0);
    assert!((s.vel[0] - 5.0).abs() < 1e-4);
    assert!((mv[0] - 5.0).abs() < 1e-4);
    s.wish = [0.0; 4];
    e.sora_move(&mut s, 1.0);
    assert!((s.vel[0] - 4.0).abs() < 1e-4);
}

#[test]
fn clamp_keeps_sora_in_the_box() {
    let mut e = course();
    e.section = 1;
    e.task_evaluate();
    // camera at origin, identity: depth 590 -> half h = tan(30)*590
    let h = (30.0f32).to_radians().tan() * 590.0;
    let w = h * ASPECT;
    let push = e.clamp_move([0.0, 0.0, 590.0], [10_000.0, -10_000.0, 0.0], [0.0; 3]);
    let x = 10_000.0 + push[0];
    let y = -10_000.0 + push[1];
    assert!((x - (w - MARGIN_RIGHT)).abs() < 1e-2);
    assert!((y - (MARGIN_TOP - h)).abs() < 1e-2);
}

#[test]
fn free_tick_pins_depth_and_carries_with_camera() {
    let mut e = course();
    e.section = 1;
    e.frame = 10.0;
    e.task_evaluate();
    e.saved_camera = e.camera();
    e.frame = 11.0;
    e.task_evaluate();
    let mut s = Body::at([10.0 + 30.0, 5.0, 123.0]);
    e.sora_tick(&mut s);
    assert!((s.pos[0] - 41.0).abs() < 1e-3);
    assert!((s.pos[1] - 5.0).abs() < 1e-3);
    assert!((s.pos[2] - 590.0).abs() < 1e-3);
}

#[test]
fn scripted_tick_uses_sora_node() {
    let mut e = course();
    e.task_evaluate();
    let mut s = Body::at([1.0, 2.0, 3.0]);
    s.wish = [1.0, 0.0, 0.0, 3.0];
    e.sora_tick(&mut s);
    // node (1,2) local (0,0,-590) stored -> z flipped to +590
    assert!((s.pos[2] - 590.0).abs() < 1e-3);
    assert_eq!(s.wish, [0.0; 4]);
}

#[test]
fn full_run_reaches_the_end() {
    let mut e = course();
    let mut s = Body::at([0.0; 3]);
    let mut c = Body::at([0.0; 3]);
    let mut ended = false;
    for _ in 0..(e.ticks_to_end(1.0) + 1) {
        let ev = e.step(
            Input {
                stick: [1.0, 0.0],
                dt: 1.0,
            },
            &mut s,
            &mut c,
        );
        ended |= ev.contains(&Event::Signal(SIGNAL_COURSE_END));
    }
    assert!(ended);
    assert!(s.pos.iter().all(|v| v.is_finite()));
}

#[test]
fn missing_node_is_an_error() {
    let m = mpop(&[(0, 3, 7)]);
    let t = tiaf(
        &[N {
            id: 1,
            sub: 0,
            parent: 0xff,
            flags: 0,
            keys: hold([0.0; 3]),
        }],
        false,
    );
    let r = Escape::new(read_mpop(&m).unwrap(), read_tiaf(&t).unwrap());
    assert_eq!(r.err(), Some(EscapeError::MissingNode { id: 7, sub: 1 }));
}

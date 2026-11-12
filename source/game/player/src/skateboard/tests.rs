use super::*;

struct Flat(f32);
impl Ground for Flat {
    fn floor(&self, _: f32, _: f32, _: f32) -> Option<f32> {
        Some(self.0)
    }
}

/// A straight rail along +z at height `y`.
struct Line {
    y: f32,
    z0: f32,
    z1: f32,
    at: f32,
    forward: bool,
}
impl Rail for Line {
    fn id(&self) -> u64 {
        7
    }
    fn reset_to(&mut self, p: V3) {
        self.at = p[2].clamp(self.z0, self.z1);
    }
    fn position(&self) -> V3 {
        [0.0, self.y, self.at]
    }
    fn direction(&self) -> V3 {
        [0.0, 0.0, 1.0]
    }
    fn first_point(&self) -> V3 {
        [0.0, self.y, self.z0]
    }
    fn last_point(&self) -> V3 {
        [0.0, self.y, self.z1]
    }
    fn set_forward(&mut self, f: bool) {
        self.forward = f;
    }
    fn follow_direction(&mut self, p: V3, _: V3, ahead: f32, _: f32) -> V3 {
        self.reset_to(p);
        let s = if self.forward { 1.0 } else { -1.0 };
        let mut d = sub([0.0, self.y, self.at + s * ahead], p);
        normalize(&mut d);
        d
    }
}

fn record() -> Params {
    Params {
        walk: 4.0,
        run: 8.0,
        jump: 40.0,
        turn: 0.2,
        fall_max: 30.0,
    }
}

fn riding() -> Frame {
    Frame {
        ranges: (1 << 14) | 0x1c | 0x2,
        board_attached: true,
        ..Frame::default()
    }
}

#[test]
fn mounting_enters_ride_and_stands() {
    let mut r = Rider::new([0.0; 3], 0.0, record());
    let e = r.mount(&riding());
    assert_eq!(r.mode, Mode::Ride);
    assert_eq!(r.skate_state, 1);
    assert_eq!(r.params.jump, 385.0);
    assert!(e.contains(&Event::Motion {
        rider: 0xfc,
        board: Some(0x97),
        blend: 0.0,
        queued: false,
        capture: true
    }));
}

#[test]
fn pushing_reaches_slow_then_fast_speed() {
    let mut r = Rider::new([0.0; 3], 0.0, record());
    let f = riding();
    r.mount(&f);
    let input = Input {
        stick: [0.0, 1.0],
        ..Input::default()
    };
    for _ in 0..40 {
        r.step(&input, &f, &Flat(0.0), None);
    }
    assert_eq!(r.params.run, k::FAST_SPEED);
    assert_eq!(r.motion, motion::ROLL);
    // Converges on 20 per tick along +z.
    assert!((r.velocity[2] - 20.0).abs() < 0.01, "{:?}", r.velocity);
}

#[test]
fn coasting_loses_one_and_a_half_percent_per_step() {
    let mut r = Rider::new([0.0; 3], 0.0, record());
    let f = riding();
    r.mount(&f);
    r.velocity = [0.0, 0.0, 10.0];
    r.moved = [0.0, 0.0, 10.0];
    r.motion = motion::ROLL;
    let out = r.velocity_ride(2.0);
    assert!((r.velocity[2] - 9.85).abs() < 1e-4);
    assert!((out[2] - 19.7).abs() < 1e-3);
    // Sideways it skids at 10 %.
    r.velocity = [10.0, 0.0, 0.0];
    r.velocity_ride(2.0);
    assert!((r.velocity[0] - 9.0).abs() < 1e-4);
}

#[test]
fn ollie_waits_for_takeoff_and_rises_385() {
    let mut r = Rider::new([0.0; 3], 0.0, record());
    let f = riding();
    r.mount(&f);
    // The ollie motion's own ranges: a window (bit 4), not bit 2.
    let air = Frame {
        ranges: (1 << 14) | 0x10,
        ..f
    };
    let e = r.step(
        &Input {
            jump: true,
            ..Input::default()
        },
        &air,
        &Flat(0.0),
        None,
    );
    assert!(e.contains(&Event::Signal { code: 0x8c, arg: 1 }));
    assert_eq!(r.motion, motion::OLLIE);
    assert_eq!(r.mode, Mode::Ride);
    let t = Frame {
        takeoff: true,
        ..air
    };
    r.step(&Input::default(), &t, &Flat(0.0), None);
    assert_eq!(r.mode, Mode::Jump);
    assert_eq!(r.skate_state, 2);
    let mut top = 0.0f32;
    for _ in 0..200 {
        r.step(&Input::default(), &air, &Flat(0.0), None);
        top = top.min(r.position[1]);
        if r.mode == Mode::Ride {
            break;
        }
    }
    assert!((top + 385.0).abs() < 2.0, "apex {top}");
    assert_eq!(r.mode, Mode::Ride);
}

#[test]
fn combo_window_ends_with_signal_0x97() {
    let mut r = Rider::new([0.0; 3], 0.0, record());
    r.mount(&riding());
    r.add_points(10, 3.0);
    assert_eq!(r.combo, Some(3.0));
    r.combo_tick();
    r.combo_tick();
    r.combo_tick();
    assert!(r.events.contains(&Event::Signal { code: 0x97, arg: 0 }));
}

#[test]
fn grind_offer_hop_snap_and_new_rail_points() {
    let mut r = Rider::new([100.0, 0.0, 0.0], 0.0, record());
    let f = riding();
    r.mount(&f);
    let mut line = Line {
        y: -50.0,
        z0: -100.0,
        z1: 2000.0,
        at: 0.0,
        forward: true,
    };
    let e = r.step(&Input::default(), &f, &Flat(0.0), Some(&mut line));
    assert!(e.contains(&Event::OfferGrind));
    r.ride_edge(&mut line, &f);
    assert_eq!(r.mode, Mode::RideEdge);
    let mut snapped = false;
    for _ in 0..12 {
        let e = r.step(&Input::default(), &f, &Flat(0.0), Some(&mut line));
        if e.contains(&Event::Signal {
            code: 0x8c,
            arg: 20,
        }) {
            snapped = true;
            break;
        }
    }
    assert!(snapped);
    assert_eq!(r.mode, Mode::Edge);
    assert_eq!(r.skate_state, 3);
    // Grinds at 24 per tick along the rail.
    for _ in 0..4 {
        r.step(&Input::default(), &f, &Flat(0.0), Some(&mut line));
    }
    assert!((len(r.velocity) - 24.0).abs() < 1e-3);
}

#[test]
fn losing_range_14_ends_the_ride() {
    let mut r = Rider::new([0.0; 3], 0.0, record());
    r.mount(&riding());
    let f = Frame {
        ranges: 0x1c,
        board_attached: true,
        ..Frame::default()
    };
    r.step(&Input::default(), &f, &Flat(0.0), None);
    assert_eq!(r.mode, Mode::Off { airborne: false });
    assert_eq!(r.params, record());
}

#[test]
fn edge_jump_cleans_nan_and_sets_follow_motions() {
    let mut r = Rider::new([0.0; 3], 0.0, record());
    r.mount(&riding());
    r.edge_jump([f32::NAN, 200.0, 1.0, 5.0], 255);
    assert_eq!((r.fall_motion, r.land_motion), (256, 257));
    assert!(r.pending_takeoff);
    assert_eq!(r.takeoff_velocity, Some([0.0, 0.0, 5.0]));
}

#[test]
fn spin_scores_200_out_of_a_grind() {
    assert_eq!(spin_points(269), 200);
    assert_eq!(spin_points(255), 30);
}

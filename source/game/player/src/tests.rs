
use super::*;

fn params() -> Params {
    Params {
        walk_speed: 2.,
        run_speed: 8.,
        jump_height: 185.,
        turn_speed: 0.2618,
        fall_max: 16.,
        land_inertia: 0.9,
        land_drag: 0.8,
        head_height: 100.,
        hang: ledge_hang::Reach::default(),
        step_height: 20.,
        walk_threshold: 0.5,
        radius: 30.,
        height: 140.,
    }
}
fn attack(end: u32, window: (u32, u32), hop: f32) -> AttackStep {
    AttackStep {
        clip: Clip {
            end,
            loop_start: 0,
            combo_windows: vec![window],
            blend_to_idle: Some(end - 10),
            ..Clip::default()
        },
        hop,
        hop_speed: 0.,
        hop_max: 0.,
        hop_min: 0.,
        hop_speed_min: 0.,
        hop_reach: 0.,
        hop_jump_reach: false,
        blend: 0.,
        root: Vec::new(),
    }
}
/// A cut of Sora's set: finisher 3, the basic swing 5 (alternate 6),
/// the target dash 6, the air swings 9 (alternate 10) and 10,
/// Retaliating Slash, Upper Slash and Guard.
fn records() -> Vec<ptya::Record> {
    use ptya::{flag, kind};
    let r = |id, kind, alternate, flags, motion, jump| ptya::Record {
        id,
        kind,
        alternate,
        flags,
        motion,
        jump,
        cos_min: 0.99996,
        cos_max: 1.,
        ..ptya::Record::default()
    };
    vec![
        r(3, kind::ALWAYS, -1, flag::FINISHER, 155, 0.),
        r(5, kind::ALWAYS, 6, 0, 151, 0.),
        r(6, kind::TARGET, -1, 0, 153, 0.),
        r(9, kind::ALWAYS, 10, flag::AIR, 181, 21.),
        r(10, kind::TARGET, -1, flag::AIR, 182, 21.),
        ptya::Record {
            ability: 101,
            ..r(0x28, kind::MANUAL, -1, flag::AIR, 172, 0.)
        },
        ptya::Record {
            ability: 18,
            ..r(0x0c, kind::MANUAL, -1, 0, 161, 0.)
        },
        ptya::Record {
            ability: abilities::bit::GUARD,
            ..r(GUARD_RECORD, kind::MANUAL, -1, 0, 173, 0.)
        },
    ]
}
/// A loop with ANB range 0 over its whole length (always actionable).
fn open(end: u32) -> Clip {
    Clip {
        actionable: vec![(0, end)],
        ..Clip::looping(end, 0)
    }
}
fn slotted(slot: usize, end: u32) -> Clip {
    Clip { slot, ..open(end) }
}
fn clips() -> Clips {
    Clips {
        idle: slotted(0, 100),
        walk: slotted(4, 60),
        run: slotted(8, 40),
        field_idle: slotted(2, 90),
        field_walk: slotted(6, 50),
        field_run: slotted(10, 36),
        lowered_walk: slotted(7, 52),
        lowered_run: slotted(11, 38),
        draw: None,
        put_away: None,
        jump: open(30),
        fall: open(30),
        land: Clip::looping(12, 0),
        drive: Some(Clip::looping(40, 40)),
        drive_in: None,
        growth: Vec::new(),
        scripted: vec![(
            WALL_RECOIL_AIR,
            Clip {
                end: 40,
                ..Clip::default()
            },
            Vec::new(),
        )],
        records: records(),
        spells: vec![
            SpellClip {
                motion: 56,
                clip: Clip {
                    end: 40,
                    release: vec![(10, Some(56))],
                    combo_windows: vec![(30, 40)],
                    ..Clip::default()
                },
                root: Vec::new(),
            },
            SpellClip {
                motion: 57,
                clip: Clip {
                    end: 40,
                    release: vec![(12, Some(57))],
                    ..Clip::default()
                },
                root: Vec::new(),
            },
            SpellClip {
                motion: 58,
                clip: Clip {
                    end: 40,
                    release: vec![(12, Some(58))],
                    ..Clip::default()
                },
                root: Vec::new(),
            },
        ],
        attacks: vec![
            attack(50, (60, 60), 0.),
            attack(40, (10, 25), 0.),
            attack(40, (10, 25), 0.),
            attack(30, (8, 20), 20.),
            attack(30, (8, 20), 20.),
            attack(30, (8, 20), 0.),
            attack(40, (10, 25), 0.),
            attack(60, (60, 60), 0.),
        ],
        hurt: {
            let flat = |end| Clip {
                end,
                ..Clip::default()
            };
            let mut v = vec![flat(24); 4];
            // AIR_FRONT, AIR_BACK; BLOW_FRONT (loop from 4) and its
            // land, BLOW_BACK (loop from 3) and its land; Aerial
            // Recovery (range 27 to tick 16, range 1 from 24); DEAD.
            v.extend([flat(36), flat(36)]);
            v.push(Clip::looping(28, 4));
            v.push(Clip {
                blend_to_idle: Some(40),
                ..flat(50)
            });
            v.push(Clip::looping(26, 3));
            v.push(Clip {
                blend_to_idle: Some(40),
                ..flat(50)
            });
            v.push(Clip {
                actionable: vec![(24, 30)],
                invulnerable: vec![(0, 16)],
                ..flat(30)
            });
            v.push(Clip::looping(28, 4));
            v
        },
        guard: Some(Clip {
            end: 60,
            blend_to_idle: Some(52),
            ..Clip::default()
        }),
        guard_recoil: Some(Clip {
            end: 80,
            blend_to_idle: Some(40),
            ..Clip::default()
        }),
        wall_recoil: Some(Clip {
            end: 60,
            blend_to_idle: Some(40),
            combo_windows: vec![(16, 60)],
            ..Clip::default()
        }),
        item: Some(Clip {
            end: 60,
            blend_to_idle: Some(36),
            item_use: Some(18),
            ..Clip::default()
        }),
    }
}
/// A flat 2000-unit square floor with one wall along x = 500.
fn room() -> TriangleWorld {
    let f = [
        [-1000., 0., -1000.],
        [1000., 0., -1000.],
        [1000., 0., 1000.],
        [-1000., 0., 1000.],
    ];
    let w = [
        [500., 0., -1000.],
        [500., 300., -1000.],
        [500., 300., 1000.],
        [500., 0., 1000.],
    ];
    TriangleWorld::new(
        [
            [f[0], f[1], f[2]],
            [f[0], f[2], f[3]],
            [w[0], w[1], w[2]],
            [w[0], w[2], w[3]],
        ]
        .map(|t| (t, true, true)),
        0.5,
    )
}
fn hold(dir: [f32; 2]) -> Input {
    Input {
        direction: dir,
        ..Input::default()
    }
}

#[test]
fn splits_floors_from_walls() {
    assert_eq!(room().counts(), (2, 2));
    assert_eq!(room().floor(0., 0., 10.), Some(0.));
    assert_eq!(room().floor(0., 0., -10.), None);
    assert_eq!(room().floor(5000., 0., 10.), None);
}

#[test]
fn walks_and_runs_by_stick_magnitude_and_turns_at_rate_limit() {
    let (p, c, w) = (params(), clips(), room());
    let mut player = Player::new([0., 0., 0.], 0.);
    player.tick(&hold([0., 0.3]), &p, &c, &w);
    assert_eq!(player.action, Action::Walk);
    assert!((player.position[2] - 2.).abs() < 1e-5);
    // FUN_1403b89a0 samples the move request every second frame: the
    // run starts next frame, the walk velocity carries this one.
    player.tick(&hold([0., 1.]), &p, &c, &w);
    assert_eq!(player.action, Action::Run);
    assert!((player.position[2] - 4.).abs() < 1e-5);
    player.tick(&hold([0., 1.]), &p, &c, &w);
    assert!((player.position[2] - 12.).abs() < 1e-5);
    // Facing +X requires a quarter turn: limited per tick, while the
    // body moves along the stick (FUN_140422350) at the next sample.
    player.tick(&hold([1., 0.]), &p, &c, &w);
    assert!((player.yaw - 0.2618).abs() < 1e-5);
    assert!((player.position[2] - 20.).abs() < 1e-5);
    player.tick(&hold([1., 0.]), &p, &c, &w);
    assert!((player.position[0] - 8.).abs() < 1e-5);
    assert!((player.position[2] - 20.).abs() < 1e-5);
    player.tick(&Input::default(), &p, &c, &w);
    assert_eq!(player.action, Action::Idle);
}

#[test]
fn walk_to_run_keeps_the_gait_phase_and_blends_eight() {
    let (p, c, w) = (params(), clips(), room());
    let mut player = Player::new([0., 0., 0.], 0.);
    for _ in 0..20 {
        player.tick(&hold([0., 0.3]), &p, &c, &w);
    }
    // The blend holds frame 0 for six ticks, and 0 steps to 2.
    assert_eq!((player.action, player.motion_frame(&c)), (Action::Walk, 14));
    assert_eq!(player.blend, 8.);
    player.tick(&hold([0., 1.]), &p, &c, &w);
    // Field walk 50 → field run 36: 36 × (15 + 8) / 50 = 16.56.
    assert_eq!((player.action, player.frame), (Action::Run, 16));
    let jump = Input {
        jump: true,
        ..Input::default()
    };
    player.tick(&jump, &p, &c, &w);
    assert_eq!(player.blend, 0.);
}

#[test]
fn running_jump_carries_momentum_then_drags() {
    let (p, c, w) = (params(), clips(), room());
    let mut player = Player::new([-900., 0., 0.], 0.);
    let run_jump = Input {
        direction: [0., 1.],
        jump: true,
        ..Input::default()
    };
    player.tick(&run_jump, &p, &c, &w);
    assert_eq!(player.pending_jump, Some((185., [0., 8.])));
    // Stick released: FUN_1403b7ad0 scales the velocity by 0.95 per
    // two-frame sample, moving 7.6 on each of those frames.
    let z = player.position[2];
    player.tick(&Input::default(), &p, &c, &w);
    player.tick(&Input::default(), &p, &c, &w);
    assert!((player.position[2] - z - 15.2).abs() < 1e-4);
    // Stick sideways: 10% of the stick velocity at the next sample.
    player.tick(&hold([1., 0.]), &p, &c, &w);
    assert!((player.air_velocity[0] - 0.8).abs() < 1e-5);
    assert!((player.air_velocity[1] - 7.6 * 0.9).abs() < 1e-4);
}

#[test]
fn fall_motion_starts_five_ticks_before_the_apex() {
    let (p, c, w) = (params(), clips(), room());
    let mut player = Player::new([0., 0., 0.], 0.);
    let jump = Input {
        jump: true,
        ..Input::default()
    };
    player.tick(&jump, &p, &c, &w);
    let mut fell = None;
    for tick in 1..40 {
        let step = player.tick(&Input::default(), &p, &c, &w);
        if step.started == Some(Action::Fall) {
            fell = Some(tick);
            break;
        }
    }
    // rise √(2·185/g) = 30.1 ticks; FALL starts when rise ≤ t + 5. The
    // curve's t advances by 2 every second frame (t = 26 on tick 26).
    assert_eq!(fell, Some(26));
    assert_eq!(player.blend, 8.);
    assert!(player.position[1] < 185.);
}

/// The installed JUMP/LAND trigger layout: take-off at JUMP tick 4,
/// commands from JUMP tick 8; LAND locked until tick 12 and inertial
/// throughout (range 42).
fn installed_jump_land(c: &mut Clips) {
    c.jump = Clip {
        actionable: vec![(8, 26)],
        takeoff: Some(4),
        ..Clip::looping(26, 0)
    };
    c.land = Clip {
        actionable: vec![(12, 26)],
        inertia: vec![(0, 26)],
        blend_to_idle: Some(12),
        ..Clip::looping(26, 0)
    };
}

#[test]
fn jump_takes_off_at_the_jump_trigger() {
    let (p, mut c, w) = (params(), clips(), room());
    installed_jump_land(&mut c);
    let mut player = Player::new([0., 0., 0.], 0.);
    let jump = Input {
        jump: true,
        ..Input::default()
    };
    player.tick(&jump, &p, &c, &w);
    assert_eq!(player.action, Action::Jump);
    for _ in 1..3 {
        player.tick(&Input::default(), &p, &c, &w);
        assert_eq!(player.position[1], 0.);
        assert!(player.pending_jump.is_some());
    }
    // FUN_14040dd70: frame trigger 0 switches to the jump mode.
    player.tick(&Input::default(), &p, &c, &w);
    assert!(player.pending_jump.is_none());
    assert!(player.position[1] > 0.);
    // No air attack before JUMP's range-1 start (tick 8).
    let press = Input {
        attack: true,
        ..Input::default()
    };
    player.tick(&press, &p, &c, &w);
    assert_eq!(player.action, Action::Jump);
    for _ in 0..3 {
        player.tick(&Input::default(), &p, &c, &w);
    }
    player.tick(&press, &p, &c, &w);
    assert_eq!(player.action, Action::AirAttack(3));
}

#[test]
fn landing_locks_commands_and_slides_inertially() {
    let (p, mut c, w) = (params(), clips(), room());
    installed_jump_land(&mut c);
    let mut player = Player::new([-900., 0., 0.], 0.);
    let run_jump = Input {
        direction: [0., 1.],
        jump: true,
        ..Input::default()
    };
    player.tick(&run_jump, &p, &c, &w);
    let mut landed = false;
    for _ in 0..120 {
        if player.tick(&hold([0., 1.]), &p, &c, &w).landed {
            landed = true;
            break;
        }
    }
    assert!(landed);
    assert_eq!(player.action, Action::Land);
    // Locked until LAND tick 12: no jump, no switch to running and no
    // stick; range 42 eases the carried velocity by the PRTY drag.
    let push = Input {
        direction: [0., 1.],
        jump: true,
        ..Input::default()
    };
    for _ in 0..10 {
        player.tick(&push, &p, &c, &w);
        assert_eq!(player.action, Action::Land);
    }
    assert!(player.air_velocity[1] > 0.);
    player.tick(&hold([0., 1.]), &p, &c, &w);
    player.tick(&hold([0., 1.]), &p, &c, &w);
    assert_eq!(player.action, Action::Run);
}

#[test]
fn aerial_hop_heads_for_the_target() {
    let (p, mut c, w) = (params(), clips(), room());
    c.attacks[3].hop_max = 71.;
    c.attacks[3].hop_min = 21.;
    c.attacks[3].hop_speed_min = -8.;
    c.attacks[3].hop_speed = 8.;
    let mut player = Player::new([0., 0., 0.], 0.);
    let jump = Input {
        jump: true,
        ..Input::default()
    };
    player.tick(&jump, &p, &c, &w);
    for _ in 0..10 {
        player.tick(&Input::default(), &p, &c, &w);
    }
    let press = Input {
        attack: true,
        target: Some([400., 0.]),
        hop_vector: Some([400., -100., 0.]),
        ..Input::default()
    };
    player.tick(&press, &p, &c, &w);
    assert_eq!(player.action, Action::AirAttack(3));
    // Height clamps to the 21 minimum; speed 400 / √(2·21/g) > 8 caps
    // at 8 toward +X, then the first two-frame sample drags it ×0.95.
    assert!((player.arc.rise - actor_physics::rise_time(21.)).abs() < 1e-4);
    assert!((player.air_velocity[0] - 7.6).abs() < 1e-4);
}

#[test]
fn a_ground_attack_with_a_hop_takes_off() {
    // Master Form's ground records hop (PTYA +0xc = 41): the press from
    // the ground must leave it rather than land on the take-off tick.
    let (p, mut c, w) = (params(), clips(), room());
    c.records[1].jump = 41.;
    c.attacks[1].hop = 41.;
    c.attacks[1].hop_speed = 12.;
    let mut player = Player::new([0., 0., 0.], 0.);
    let press = Input {
        attack: true,
        ..Input::default()
    };
    player.tick(&press, &p, &c, &w);
    assert_eq!(player.action, Action::AirAttack(1));
    let mut top: f32 = 0.;
    for _ in 0..12 {
        player.tick(&Input::default(), &p, &c, &w);
        top = top.max(player.position[1]);
    }
    assert_eq!(player.action, Action::AirAttack(1));
    assert!(top > 30., "{top}");
}

#[test]
fn a_hop_after_a_hovering_swing_rises_instead_of_falling() {
    // Master Form: the first swing hovers (range 3 to its end); the
    // next swing's hop must not be re-seeded as a fall when the hover
    // ends with the motion change (FUN_1403cbd30 clears the bits).
    let (p, mut c, w) = (params(), clips(), room());
    c.records[1].jump = 41.;
    c.attacks[1].hop = 41.;
    c.attacks[1].clip.no_gravity = vec![(10, 40)];
    let mut player = Player::new([0., 0., 0.], 0.);
    let press = Input {
        attack: true,
        ..Input::default()
    };
    player.tick(&press, &p, &c, &w);
    for _ in 0..12 {
        player.tick(&Input::default(), &p, &c, &w);
    }
    assert!(player.was_floating);
    let before = player.position[1];
    player.connected = true;
    player.tick(&press, &p, &c, &w);
    assert_eq!(player.action, Action::AirAttack(3));
    for _ in 0..4 {
        player.tick(&Input::default(), &p, &c, &w);
    }
    assert!(
        player.position[1] > before,
        "{} {before}",
        player.position[1]
    );
}

#[test]
fn a_jump_reach_hop_may_rise_by_the_jump_height_above_its_cap() {
    let (p, mut c, w) = (params(), clips(), room());
    c.attacks[3].hop_max = 71.;
    c.attacks[3].hop_min = 21.;
    c.attacks[3].hop_speed = 8.;
    let launch = |c: &Clips| {
        let mut player = Player::new([0., 0., 0.], 0.);
        player.tick(
            &Input {
                jump: true,
                ..Input::default()
            },
            &p,
            c,
            &w,
        );
        for _ in 0..10 {
            player.tick(&Input::default(), &p, c, &w);
        }
        let press = Input {
            attack: true,
            target: Some([40., 0.]),
            hop_vector: Some([40., 150., 0.]),
            ..Input::default()
        };
        player.tick(&press, &p, c, &w);
        assert_eq!(player.action, Action::AirAttack(3));
        player.arc.rise
    };
    // A rise of 150 against a cap of 71 ...
    assert!((launch(&c) - actor_physics::rise_time(71.)).abs() < 1e-4);
    // ... or of 71 plus the jump height (185) with the flag.
    c.attacks[3].hop_jump_reach = true;
    assert!((launch(&c) - actor_physics::rise_time(150.)).abs() < 1e-4);
}

/// A world that counts collide calls and moves freely on a flat floor.
struct Counting(std::cell::Cell<u32>);
impl World for Counting {
    fn floor(&self, _x: f32, _z: f32, top: f32) -> Option<f32> {
        (top >= -1e-3).then_some(0.)
    }
    fn resolve_walls(&self, p: [f32; 2], _r: f32, _l: f32, _h: f32) -> [f32; 2] {
        p
    }
    fn collide(&self, start: Vec3, d: Vec3, airborne: bool, _b: &Body) -> Collided {
        self.0.set(self.0.get() + 1);
        let y = if airborne {
            (start[1] + d[1]).max(0.)
        } else {
            0.
        };
        Collided {
            position: [start[0] + d[0], y, start[2] + d[2]],
            on_floor: !airborne || (d[1] <= 0. && y == 0.),
        }
    }
}

#[test]
fn one_collide_call_per_tick_with_knock_and_movement() {
    let (p, c) = (params(), clips());
    let w = Counting(std::cell::Cell::new(0));
    let mut player = Player::new([0., 0., 0.], 0.);
    player.guard_recoil([0., -1.], &c);
    let jump = Input {
        jump: true,
        ..Input::default()
    };
    for t in 0..120u32 {
        let input = if t == 60 { jump } else { hold([1., 0.]) };
        let before = w.0.get();
        player.tick(&input, &p, &c, &w);
        assert!(w.0.get() - before <= 1, "tick {t}");
    }
    assert!(player.position[0] > 0.);
}

#[test]
fn walls_stop_the_body_radius_away() {
    let (p, c, w) = (params(), clips(), room());
    let mut player = Player::new([400., 0., 0.], std::f32::consts::FRAC_PI_2);
    for _ in 0..60 {
        player.tick(&hold([1., 0.]), &p, &c, &w);
    }
    assert!((player.position[0] - (500. - p.radius)).abs() < 1e-3);
}

#[test]
fn jump_reaches_parameter_height_then_lands() {
    let (p, c, w) = (params(), clips(), room());
    let mut player = Player::new([0., 0., 0.], 0.);
    let jump = Input {
        jump: true,
        ..Input::default()
    };
    assert_eq!(player.tick(&jump, &p, &c, &w).started, Some(Action::Jump));
    let mut apex: f32 = 0.;
    let mut landed = None;
    for t in 0..200 {
        let step = player.tick(&Input::default(), &p, &c, &w);
        apex = apex.max(player.position[1]);
        if step.landed {
            landed = Some(t);
            break;
        }
    }
    // FUN_1403cb500: the double-sine rise reaches 185 at t ≈ 30.1 and
    // the parabola lands at t ≈ 60.2.
    assert!(apex > 184.9 && apex <= 185.001, "apex {apex}");
    assert_eq!(landed, Some(60));
    assert_eq!(player.action, Action::Land);
    assert_eq!(player.position[1], 0.);
    for _ in 0..12 {
        player.tick(&Input::default(), &p, &c, &w);
    }
    assert_eq!(player.action, Action::Idle);
}

#[test]
fn frame_trigger_16_refuses_commands_for_its_ticks_inside_a_range() {
    let (p, mut c, w) = (params(), clips(), room());
    for clip in [&mut c.idle, &mut c.field_idle] {
        clip.actionable = vec![(0, 1000)];
        clip.command_lockout = vec![(3, 5.)];
    }
    let mut player = Player::new([0., 0., 0.], 0.);
    let mut open = Vec::new();
    for _ in 0..12 {
        player.tick(&Input::default(), &p, &c, &w);
        open.push(player.can_command(&c));
    }
    // Frame 2 is open, the trigger at frame 3 closes five ticks (the frame
    // itself counts one down at the next), then it reopens.
    assert_eq!(
        open,
        [
            true, false, false, false, false, false, true, true, true, true, true, true
        ]
    );
    // Outside a range the lockout is cleared at once.
    c.idle.actionable = vec![(0, 3)];
    c.field_idle.actionable = vec![(0, 3)];
    let mut player = Player::new([0., 0., 0.], 0.);
    for _ in 0..6 {
        player.tick(&Input::default(), &p, &c, &w);
    }
    assert_eq!(player.command_lock, 0.);
}

#[test]
fn range_46_blocks_first_person_while_it_holds() {
    let (p, mut c, w) = (params(), clips(), room());
    for clip in [&mut c.idle, &mut c.field_idle] {
        clip.no_first_person = vec![(2, 4)];
    }
    let mut player = Player::new([0., 0., 0.], 0.);
    let mut blocked = Vec::new();
    for _ in 0..6 {
        player.tick(&Input::default(), &p, &c, &w);
        blocked.push(player.first_person_blocked(&c));
    }
    // The first tick steps from frame 0 to 2.
    assert_eq!(blocked, [true, true, true, false, false, false]);
}

#[test]
fn a_reaction_command_resets_the_combo_and_applies_its_action() {
    let mut player = Player::new([0., 0., 0.], 0.);
    player.combo = ptya::Combo { step: 4, finish: 2 };
    player.knock = Some(actor_physics::Knock {
        direction: [1., 0., 0.],
        speed: 2.,
    });
    player.air_velocity = [3., 4.];
    // Action 0 leaves the knock-slide and the velocity alone.
    player.reaction_executed(0);
    assert_eq!(player.combo, ptya::Combo { step: 1, finish: 1 });
    assert!(player.knock.is_some());
    assert_eq!(player.air_velocity, [3., 4.]);
    // Action 2 stops him; action 1 on the ground keeps his velocity.
    player.reaction_executed(1);
    assert!(player.knock.is_none());
    assert_eq!(player.air_velocity, [3., 4.]);
    player.reaction_executed(2);
    assert_eq!(player.air_velocity, [0., 0.]);
    // In the air either falls from where he is with no speed.
    player.action = Action::Jump;
    player.position[1] = 120.;
    player.air_velocity = [5., 0.];
    player.reaction_executed(1);
    assert_eq!(player.air_velocity, [0., 0.]);
    assert_eq!(player.arc, actor_physics::Arc::fall(120., 0.));
}

#[test]
fn combo_chains_only_inside_allow_combo_windows() {
    let (p, c, w) = (params(), clips(), room());
    let mut player = Player::new([0., 0., 0.], 0.);
    let press = Input {
        attack: true,
        ..Input::default()
    };
    player.tick(&press, &p, &c, &w);
    assert_eq!(player.action, Action::Attack(1));
    assert_eq!(player.combo, ptya::Combo { step: 1, finish: 1 });
    // Presses last one frame: before the window nothing happens, and a
    // swing that missed cannot chain inside it either.
    for _ in 0..9 {
        player.tick(&press, &p, &c, &w);
        assert_eq!(player.action, Action::Attack(1));
    }
    player.tick(&press, &p, &c, &w);
    assert_eq!(player.action, Action::Attack(1));
    // After a hit the press in the window chains: 5 would repeat 151,
    // so its alternate 6 (153) plays.
    player.connected = true;
    player.tick(&press, &p, &c, &w);
    assert_eq!(player.action, Action::Attack(2));
    assert_eq!(player.combo.step, 2);
    assert!(!player.connected);
    for _ in 0..10 {
        player.tick(&Input::default(), &p, &c, &w);
    }
    // Third step reaches the limit 3: the finisher.
    player.connected = true;
    player.tick(&press, &p, &c, &w);
    assert_eq!(player.action, Action::Attack(0));
    // Without another press the step finishes and returns to idle.
    for _ in 0..60 {
        player.tick(&Input::default(), &p, &c, &w);
    }
    assert_eq!(player.action, Action::Idle);
}

/// Authored records/windows isolate the native combo gates without
/// reproducing a game table or relying on a recorded animation.
fn modifier_clips() -> Clips {
    let mut c = clips();
    c.records = [
        (3, 2, ptya::flag::FINISHER),
        (2, 3, ptya::flag::FINISHER),
        (5, 6, 0),
        (6, 5, 0),
        (11, 12, ptya::flag::AIR | ptya::flag::FINISHER),
        (12, 11, ptya::flag::AIR | ptya::flag::FINISHER),
        (9, 10, ptya::flag::AIR),
        (10, 9, ptya::flag::AIR),
    ]
    .into_iter()
    .enumerate()
    .map(|(i, (id, alternate, flags))| ptya::Record {
        id,
        alternate,
        flags,
        kind: ptya::kind::ALWAYS,
        motion: 1000 + i as u16,
        ..ptya::Record::default()
    })
    .collect();
    c.attacks = c
        .records
        .iter()
        .map(|r| AttackStep {
            clip: Clip {
                end: 12,
                combo_windows: if r.flags & ptya::flag::FINISHER == 0 {
                    vec![(2, 10)]
                } else {
                    Vec::new()
                },
                finisher_windows: if r.flags & ptya::flag::FINISHER != 0 {
                    vec![(2, 10)]
                } else {
                    Vec::new()
                },
                ..Clip::default()
            },
            ..attack(12, (2, 10), 0.)
        })
        .collect();
    c
}

fn modifier_abilities(items: &[u16]) -> abilities::Abilities {
    use abilities::{bit, item};
    let mut bytes = vec![0u8; 0x178];
    bytes[0x11c..0x11e].copy_from_slice(&2u16.to_le_bytes());
    bytes[0x130..0x132].copy_from_slice(&10u16.to_le_bytes());
    let rates = abilities::Rates::read(&bytes).unwrap();
    let slots: Vec<_> = items.iter().map(|id| id | 0x8000).collect();
    let mut a = abilities::Abilities::default();
    a.equip(
        &slots,
        None,
        |id| {
            Some((
                match id {
                    item::COMBO_BOOST => bit::COMBO_BOOST,
                    item::AIR_COMBO_BOOST => bit::AIR_COMBO_BOOST,
                    item::BERSERK_CHARGE => bit::BERSERK,
                    0x21b => bit::COMBO_MASTER,
                    // Synthetic bits for count adders: no record in
                    // this authored set gates on these particular bits.
                    _ => 40 + id % 8,
                },
                false,
            ))
        },
        &abilities::GROWTH,
        &rates,
    );
    a
}

fn modifier_press(player: &mut Player, c: &Clips, connected: bool) -> Step {
    if player.combo.step != 0 {
        player.tick(&Input::default(), &params(), c, &room());
    }
    player.connected = connected;
    player.tick(
        &Input {
            attack: true,
            ..Input::default()
        },
        &params(),
        c,
        &room(),
    )
}

fn modifier_damage(player: &Player, air: bool) -> i32 {
    let a = &player.abilities;
    combat::damage(
        &combat::AttackerStats {
            strength: 7,
            max: 100,
            min: 1,
            mods: combat::AttackerMods {
                player_type: true,
                mp_charging: player.mp_charging,
                berserk_strength: a.berserk_strength as i32,
                combo_step: player.combo.step as i32,
                ground_limit: a.ground_combo as i32,
                air_limit: a.air_combo as i32,
                combo_boost: a.combo_boost as i32,
                air_combo_boost: a.air_combo_boost as i32,
                combo_boost_enabled: a.has(abilities::bit::COMBO_BOOST),
                air_combo_boost_enabled: a.has(abilities::bit::AIR_COMBO_BOOST),
                ..combat::AttackerMods::default()
            },
            ..combat::AttackerStats::default()
        },
        &combat::AttackParams {
            power: 200,
            combo_kind: if air { 2 } else { 1 },
            ..combat::AttackParams::default()
        },
        &combat::TargetStats {
            max_hp: 100,
            defense: 2,
            cap: 100,
            min: 1,
            weakness: [100; 7],
        },
    )
}

#[test]
fn equipped_count_modifiers_finishers_and_boosts_drive_ground_and_air_attacks() {
    use abilities::item;
    let a = modifier_abilities(&[
        item::COMBO_PLUS,
        item::COMBO_PLUS,
        item::AIR_COMBO_PLUS,
        item::NEGATIVE_COMBO,
        item::FINISHING_PLUS,
        item::COMBO_BOOST,
        item::COMBO_BOOST,
        item::AIR_COMBO_BOOST,
    ]);
    assert_eq!((a.ground_combo, a.air_combo, a.finishers), (4, 3, 2));
    let c = modifier_clips();
    for (air, sequence, expected_damage) in [
        (false, vec![5, 6, 5, 3, 2], 18),
        (true, vec![9, 10, 11, 12], 13),
    ] {
        let mut player = Player::new([0., if air { 1000. } else { 0. }, 0.], 0.);
        player.abilities = a.clone();
        if air {
            player.action = Action::Fall;
            player.arc = actor_physics::Arc::fall(1000., 0.);
        }
        for (i, id) in sequence.into_iter().enumerate() {
            let started = modifier_press(&mut player, &c, true).started.unwrap();
            let index = match started {
                Action::Attack(i) | Action::AirAttack(i) => i,
                other => panic!("unexpected action {other:?}"),
            };
            assert_eq!(c.records[index].id, id);
            assert_eq!(player.combo.step as usize, i + 1);
            assert!(!player.connected);
            if player.combo.finish == 2 {
                assert_eq!(modifier_damage(&player, air), expected_damage);
            }
        }
        assert_eq!(player.combo.finish, 2);
        let stopped = player.combo;
        assert!(modifier_press(&mut player, &c, true).started.is_none());
        assert_eq!(player.combo, stopped);
    }
}

#[test]
fn combo_master_chains_misses_and_berserk_suppresses_finishers_only_during_charge() {
    use abilities::item;
    let c = modifier_clips();
    let mut without_master = Player::new([0.; 3], 0.);
    without_master.abilities = modifier_abilities(&[item::BERSERK_CHARGE]);
    without_master.mp.change(-without_master.mp.max - 1, 30.);
    assert!(
        modifier_press(&mut without_master, &c, false)
            .started
            .is_some()
    );
    assert!(
        modifier_press(&mut without_master, &c, false)
            .started
            .is_none()
    );
    assert_eq!(without_master.combo.step, 1);
    let mut player = Player::new([0.; 3], 0.);
    player.abilities = modifier_abilities(&[
        item::NEGATIVE_COMBO,
        item::NEGATIVE_COMBO,
        item::FINISHING_PLUS,
        item::BERSERK_CHARGE,
        0x21b,
    ]);
    assert_eq!(player.abilities.ground_combo, 1);
    player.mp.change(-player.mp.max - 1, 30.);
    for count in 1..=6 {
        let step = modifier_press(&mut player, &c, false);
        let Some(Action::Attack(index)) = step.started else {
            panic!("miss {count} did not chain");
        };
        assert_eq!(c.records[index].flags & ptya::flag::FINISHER, 0);
        assert_eq!(
            player.combo,
            ptya::Combo {
                step: count,
                finish: 1
            }
        );
        assert_eq!(modifier_damage(&player, false), 14);
    }
    player.mp.add(100);
    let Some(Action::Attack(index)) = modifier_press(&mut player, &c, false).started else {
        panic!("finisher did not return after charge");
    };
    assert_eq!(c.records[index].id, 3);
    assert_eq!(modifier_damage(&player, false), 10);
    // Count one makes Negative Combo select a finisher immediately
    // when the equipped Berserk ability has no active MP Charge.
    let mut fresh = Player::new([0.; 3], 0.);
    fresh.abilities = player.abilities.clone();
    assert_eq!(
        modifier_press(&mut fresh, &c, false).started,
        Some(Action::Attack(0))
    );
}

#[test]
fn a_negative_signed_limit_selects_a_finisher_and_caps_boost_damage_below_zero() {
    use abilities::item;
    let c = modifier_clips();
    let mut player = Player::new([0.; 3], 0.);
    player.abilities = modifier_abilities(&[
        item::NEGATIVE_COMBO,
        item::NEGATIVE_COMBO,
        item::NEGATIVE_COMBO,
        item::NEGATIVE_COMBO,
        item::COMBO_BOOST,
        item::COMBO_BOOST,
    ]);
    assert_eq!(player.abilities.ground_combo, -1);
    assert_eq!(
        modifier_press(&mut player, &c, false).started,
        Some(Action::Attack(0))
    );
    assert_eq!(player.combo.step, 1);
    // The native capped count remains signed: 10 + (-1 × 20 × 10
    // + 99) / 100 = 9, with division truncating toward zero.
    assert_eq!(modifier_damage(&player, false), 9);
}

#[test]
fn recovery_frames_allow_movement_cancel() {
    let (p, c, w) = (params(), clips(), room());
    let mut player = Player::new([0., 0., 0.], 0.);
    player.tick(
        &Input {
            attack: true,
            ..Input::default()
        },
        &p,
        &c,
        &w,
    );
    for _ in 0..20 {
        player.tick(&hold([0., 1.]), &p, &c, &w);
    }
    assert_eq!(player.action, Action::Attack(1));
    assert_eq!(player.position, [0., 0., 0.]);
    for _ in 0..15 {
        player.tick(&hold([0., 1.]), &p, &c, &w);
    }
    assert!(matches!(player.action, Action::Run | Action::Idle));
}

#[test]
fn air_attacks_hop_and_restart_from_the_fall() {
    let (p, c, w) = (params(), clips(), room());
    let mut player = Player::new([0., 0., 0.], 0.);
    let jump = Input {
        jump: true,
        ..Input::default()
    };
    let press = Input {
        attack: true,
        ..Input::default()
    };
    player.tick(&jump, &p, &c, &w);
    for _ in 0..25 {
        player.tick(&Input::default(), &p, &c, &w);
    }
    player.tick(&press, &p, &c, &w);
    assert_eq!(player.action, Action::AirAttack(3));
    assert!(player.vertical_speed > 0.);
    for _ in 0..40 {
        player.tick(&Input::default(), &p, &c, &w);
    }
    assert!(!matches!(player.action, Action::AirAttack(_)));
    // FALL is actionable (range 0): a new air combo starts from step 1
    // (FUN_1403d6ca0), so the exe allows another swing while airborne.
    if player.action == Action::Fall {
        player.tick(&press, &p, &c, &w);
        assert_eq!(player.action, Action::AirAttack(3));
        assert_eq!(player.combo.step, 1);
    }
}

#[test]
fn walking_off_a_ledge_falls() {
    let (p, c, _) = (params(), clips(), ());
    let high = [
        [-100., 100., -100.],
        [100., 100., -100.],
        [100., 100., 100.],
        [-100., 100., 100.],
    ];
    let low = [
        [-1000., 0., -1000.],
        [1000., 0., -1000.],
        [1000., 0., 1000.],
        [-1000., 0., 1000.],
    ];
    let w = TriangleWorld::new(
        [
            [high[0], high[1], high[2]],
            [high[0], high[2], high[3]],
            [low[0], low[1], low[2]],
            [low[0], low[2], low[3]],
        ]
        .map(|t| (t, true, true)),
        0.5,
    );
    let mut player = Player::new([0., 100., 0.], 0.);
    let mut fell = false;
    for _ in 0..80 {
        player.tick(&hold([0., 1.]), &p, &c, &w);
        fell |= player.action == Action::Fall;
    }
    assert!(fell);
    assert_eq!(player.position[1], 0.);
}

#[test]
fn surfaces_without_flags_are_ignored() {
    let f = [[-10., 0., -10.], [10., 0., -10.], [10., 0., 10.]];
    let w = [[0., 0., -10.], [0., 99., -10.], [0., 99., 10.]];
    let world = TriangleWorld::new([(f, false, true), (w, true, false)], 0.5);
    assert_eq!(world.counts(), (0, 0));
}

#[test]
fn the_stance_follows_the_battle_flag_with_its_motions() {
    let (p, w) = (params(), room());
    let c = Clips {
        draw: Some(Clip {
            loop_start: 26,
            ..slotted(24, 26)
        }),
        put_away: Some(Clip {
            loop_start: 70,
            ..slotted(27, 70)
        }),
        ..clips()
    };
    let mut player = Player::new([0., 0., 0.], 0.);
    let idle = Input::default();
    player.tick(&idle, &p, &c, &w);
    assert!(!player.armed);
    assert_eq!(player.clip(&c).slot, 2);
    // The flag: the draw, then battle idle, and it holds through a loop.
    player.battle_flag = true;
    player.tick(&idle, &p, &c, &w);
    assert!(player.armed);
    assert_eq!(player.action, Action::StanceSwitch);
    assert_eq!(player.clip(&c).slot, 24);
    while player.action == Action::StanceSwitch {
        player.tick(&idle, &p, &c, &w);
    }
    assert_eq!((player.action, player.blend), (Action::Idle, 0.));
    assert_eq!(player.clip(&c).slot, 0);
    for _ in 0..150 {
        player.tick(&idle, &p, &c, &w);
    }
    assert!(player.armed);
    assert_eq!(player.clip(&c).slot, 0);
    // The flag down: at the loop's end, the put-away, then field idle.
    player.battle_flag = false;
    let mut ticks = 0;
    while player.armed {
        player.tick(&idle, &p, &c, &w);
        ticks += 1;
    }
    assert!((1..=100).contains(&ticks));
    assert_eq!(player.action, Action::StanceSwitch);
    assert_eq!(player.clip(&c).slot, 27);
    while player.action == Action::StanceSwitch {
        player.tick(&idle, &p, &c, &w);
    }
    assert_eq!(player.clip(&c).slot, 2);
    // No second put-away, whatever the idle loop does.
    for _ in 0..200 {
        player.tick(&idle, &p, &c, &w);
        assert_eq!(player.action, Action::Idle);
    }
}

#[test]
fn walking_and_running_in_the_field_follow_the_keyblade() {
    let (p, c, w) = (params(), clips(), room());
    let mut player = Player::new([0., 0., 0.], 0.);
    let walk = Input {
        direction: [0., 0.3],
        ..Input::default()
    };
    player.tick(&walk, &p, &c, &w);
    assert_eq!(player.action, Action::Walk);
    assert_eq!(player.clip(&c).slot, 6);
    assert_eq!(player.pose_key(), (Action::Walk, false));
    player.weapon.shown = true;
    assert_eq!(player.clip(&c).slot, 7);
    assert_eq!(player.pose_key(), (Action::LoweredWalk, false));
    // The stance: a walk changes slot with no motion 6 in between.
    player.battle_flag = true;
    player.tick(&walk, &p, &c, &w);
    assert_eq!(player.action, Action::Walk);
    assert_eq!(player.clip(&c).slot, 4);
    assert_eq!(player.pose_key(), (Action::Walk, true));
}

#[test]
fn attacking_sets_the_stance_and_idle_lets_it_go_at_its_loop_end() {
    let (p, c, w) = (params(), clips(), room());
    let mut player = Player::new([0., 0., 0.], 0.);
    player.tick(
        &Input {
            attack: true,
            ..Input::default()
        },
        &p,
        &c,
        &w,
    );
    assert!(player.armed);
    for _ in 0..60 {
        player.tick(&Input::default(), &p, &c, &w);
    }
    assert_eq!(player.action, Action::Idle);
    assert!(player.armed);
    assert_eq!(player.clip(&c).slot, 0);
    for _ in 0..101 {
        player.tick(&Input::default(), &p, &c, &w);
    }
    assert!(!player.armed);
}

#[test]
fn attack_root_motion_moves_along_facing() {
    let (p, mut c, w) = (params(), clips(), room());
    c.attacks[1].root = (0..40).map(|f| [0., 0., f as f32 * 2.]).collect();
    // Facing +X: model +Z root motion moves the player along +X.
    let mut player = Player::new([0., 0., 0.], std::f32::consts::FRAC_PI_2);
    player.tick(
        &Input {
            attack: true,
            ..Input::default()
        },
        &p,
        &c,
        &w,
    );
    for _ in 0..10 {
        player.tick(&Input::default(), &p, &c, &w);
    }
    // Frame 11 after ten ticks: the first steps from 0 to 2.
    assert!(
        (player.position[0] - 22.).abs() < 1e-3,
        "{:?}",
        player.position
    );
    assert!(player.position[2].abs() < 1e-3);
}

#[test]
fn a_climbing_root_lifts_a_ground_attack_and_the_hover_skips_the_land() {
    let (p, mut c, w) = (params(), clips(), room());
    // Finishing Leap's shape: a hop to 60 by tick 24, back on the floor
    // at 28, the strike, then a leap to 150 by 64, all under a
    // no-gravity range from tick 1.
    let y = |f: f32| match f {
        f if f <= 24. => 60. * f / 24.,
        f if f <= 28. => 60. * (28. - f) / 4.,
        f if f <= 34. => 0.,
        f => 150. * (f - 34.) / 30.,
    };
    c.attacks[1].root = (0..=64).map(|f| [0., y(f as f32), f as f32]).collect();
    c.attacks[1].clip.no_gravity = vec![(1, 64)];
    c.attacks[1].clip.end = 64;
    c.attacks[1].clip.blend_to_idle = None;
    let mut player = Player::new([0., 0., 0.], 0.);
    let press = Input {
        attack: true,
        ..Input::default()
    };
    player.tick(&press, &p, &c, &w);
    assert_eq!(player.action, Action::Attack(1));
    let mut heights = Vec::new();
    while player.action == Action::Attack(1) {
        heights.push((player.frame, player.position[1]));
        player.tick(&Input::default(), &p, &c, &w);
    }
    let at = |f: u32| heights.iter().find(|h| h.0 == f).map(|h| h.1).unwrap();
    assert!((at(24) - 60.).abs() < 3., "{}", at(24));
    assert!(at(30).abs() < 1e-3, "{}", at(30));
    assert!(at(63) > 140., "{}", at(63));
    // The motion played out in the air (no LAND), then the fall.
    assert_eq!(player.action, Action::Fall);
    assert!(player.in_air());
}

#[test]
fn range_41_lets_the_stick_move_an_attack_without_turning_it() {
    let (p, w) = (params(), room());
    let walk = |c: &Clips| {
        let mut player = Player::new([0., 0., 0.], 0.);
        player.tick(
            &Input {
                attack: true,
                ..Input::default()
            },
            &p,
            c,
            &w,
        );
        assert_eq!(player.action, Action::Attack(1));
        let stick = Input {
            direction: [1., 0.],
            ..Input::default()
        };
        for _ in 0..10 {
            player.tick(&stick, &p, c, &w);
        }
        (player.action, player.position, player.yaw)
    };
    // Without range 41 the request is cleared: the swing stays put.
    let c = clips();
    let (action, at, _) = walk(&c);
    assert_eq!(action, Action::Attack(1));
    assert!(at[0].abs() < 1e-3, "{at:?}");
    // With it the stick moves the swing sideways; the facing stays.
    let mut c = clips();
    c.attacks[1].clip.stick_move = vec![(0, 40)];
    let (action, at, yaw) = walk(&c);
    assert_eq!(action, Action::Attack(1));
    assert!(at[0] > 10., "{at:?}");
    assert!(yaw.abs() < 1e-4, "{yaw}");
}

#[test]
fn an_air_attack_moves_by_its_root_curve() {
    let (p, mut c, w) = (params(), clips(), room());
    c.attacks[3].root = (0..30).map(|f| [0., 0., f as f32 * 3.]).collect();
    let mut player = Player::new([0., 0., 0.], std::f32::consts::FRAC_PI_2);
    player.tick(
        &Input {
            jump: true,
            ..Input::default()
        },
        &p,
        &c,
        &w,
    );
    for _ in 0..25 {
        player.tick(&Input::default(), &p, &c, &w);
    }
    let x = player.position[0];
    player.tick(
        &Input {
            attack: true,
            ..Input::default()
        },
        &p,
        &c,
        &w,
    );
    assert_eq!(player.action, Action::AirAttack(3));
    for _ in 0..10 {
        player.tick(&Input::default(), &p, &c, &w);
    }
    // The hop has no target speed here: the 33 units are root motion, to
    // frame 11.
    assert!(
        (player.position[0] - x - 33.).abs() < 1.,
        "{} -> {}",
        x,
        player.position[0]
    );
}

#[test]
fn rejects_invalid_parameters() {
    let mut p = params();
    assert!(p.validate().is_ok());
    p.run_speed = f32::NAN;
    assert!(p.validate().is_err());
}

#[test]
fn guard_turns_to_target_locks_and_recoils_with_a_knock_slide() {
    let (p, c, world) = (params(), clips(), room());
    let mut player = Player::new([0., 0., 0.], 0.);
    let press = Input {
        guard: true,
        ..Input::default()
    };
    // Guard needs its ability (bit 1).
    assert_eq!(player.tick(&press, &p, &c, &world).started, None);
    player.abilities.set(abilities::bit::GUARD);
    let press = Input {
        guard: true,
        target: Some([1., 0.]),
        ..Input::default()
    };
    let step = player.tick(&press, &p, &c, &world);
    assert_eq!(step.started, Some(Action::Guard));
    assert!((player.yaw - std::f32::consts::FRAC_PI_2).abs() < 1e-5);
    // Locked: moving does nothing until tick 51.
    let stick = Input {
        direction: [0., 1.],
        ..Input::default()
    };
    for _ in 1..51 {
        player.tick(&stick, &p, &c, &world);
    }
    assert_eq!(player.action, Action::Guard);
    player.tick(&stick, &p, &c, &world);
    assert_eq!(player.action, Action::Idle);
    // Recoil: face the attacker and slide away 20, ×0.9, until below 1.
    assert_eq!(
        player.guard_recoil([0., -1.], &c),
        Some(Action::GuardRecoil)
    );
    assert!(player.yaw.abs() < 1e-5);
    let start = player.position[2];
    for _ in 0..60 {
        player.tick(&Input::default(), &p, &c, &world);
    }
    let moved = start - player.position[2];
    let expected: f32 = (0..29).map(|k| 20. * 0.9f32.powi(k)).sum();
    assert!((moved - expected).abs() < 1e-2, "{moved} vs {expected}");
}

#[test]
fn hurt_plays_its_clip_slides_back_and_returns_to_idle() {
    let c = clips();
    let world = room();
    let mut player = Player::new([0.; 3], 0.);
    assert_eq!(player.hurt(1, [0., -1.], 100., &c), Some(Action::Hurt(1)));
    let p = params();
    player.tick(&Input::default(), &p, &c, &world);
    assert!((player.position[2] + 10.).abs() < 1e-3);
    player.tick(&Input::default(), &p, &c, &world);
    assert!((player.position[2] + 19.).abs() < 1e-3);
    for _ in 0..30 {
        player.tick(&Input::default(), &p, &c, &world);
    }
    assert_eq!(player.action, Action::Idle);
}

fn sstm() -> actor_physics::Sstm {
    actor_physics::Sstm {
        ceiling_stop: 0.,
        hang_above: 0.,
        hang_below: 0.,
        hang_side: 0.,
        fall_max: 16.,
        blow_brake_xz: 0.8,
        blow_min_xz: 0.1,
        blow_brake_up: 0.8,
        blow_up: 24.,
        blow_speed: 40.,
        blow_to_hit_back: 8.,
        hit_back: 200.,
        hit_back_small: 200.,
        hit_back_to_jump: 0.048,
        fly_blow_brake: 1.,
        fly_blow_stop: 0.,
        fly_blow_up: 1.,
    }
}

fn claw(direction: [f32; 2], reaction: u8) -> Hit {
    Hit {
        reaction,
        original: reaction,
        direction,
        high: true,
        // Claws carry KB1 0x7fff; a blow's KB1/KB2 are up and speed,
        // both 0 for the SSTM defaults.
        knockback: if reaction == 4 { [0, 0] } else { [0x7fff, 0] },
    }
}

#[test]
fn a_class_three_hit_on_the_ground_flinches_by_facing_and_slides() {
    let (c, s) = (clips(), sstm());
    // Facing +Z; the attacker is in front (the hit travels toward -Z).
    let mut front = Player::new([0.; 3], 0.);
    let hit = claw([0., -1.], 3);
    assert_eq!(front.react(&hit, &s, &c), Some(Action::Hurt(0)));
    assert!(front.yaw.abs() < 1e-5, "a ground flinch keeps the facing");
    // From behind, with a LOW sphere: BACK_LOW.
    let mut back = Player::new([0.; 3], 0.);
    let hit = Hit {
        high: false,
        ..claw([0., 1.], 3)
    };
    assert_eq!(back.react(&hit, &s, &c), Some(Action::Hurt(3)));
    assert_eq!(back.motion_id(&c), 13);
    // Class 2 flinches without a slide.
    let mut plain = Player::new([0.; 3], 0.);
    plain.react(&claw([0., -1.], 2), &s, &c);
    let p = params();
    plain.tick(&Input::default(), &p, &c, &room());
    assert_eq!(plain.position, [0.; 3]);
    // Class 1 slides without a motion.
    let mut slide = Player::new([0.; 3], 0.);
    assert_eq!(slide.react(&claw([0., -1.], 1), &s, &c), None);
    slide.tick(&Input::default(), &p, &c, &room());
    assert!((slide.position[2] + 20.).abs() < 1e-3);
}

#[test]
fn a_class_three_hit_in_the_air_flinches_and_hops() {
    let (p, c, s, w) = (params(), clips(), sstm(), room());
    let mut player = Player::new([0., 100., 0.], 0.);
    player.arc = actor_physics::Arc::fall(100., 0.);
    player.action = Action::Fall;
    // Hit from the front: AIR_FRONT, turned to face the attacker.
    let hit = claw([0., -1.], 3);
    assert_eq!(player.react(&hit, &s, &c), Some(Action::Hurt(hurt::AIR[0])));
    assert!(player.in_air());
    assert_eq!(player.motion_id(&c), 14);
    // 50 units up, 200 × 0.048 = 9.6 per tick away from the attacker.
    let mut top = 100f32;
    for _ in 0..30 {
        player.tick(&Input::default(), &p, &c, &w);
        top = top.max(player.position[1]);
    }
    assert!(top > 145. && top < 151., "{top}");
    assert!(player.position[2] < -50., "{}", player.position[2]);
    // The flinch ends into Fall, then Land.
    for _ in 0..200 {
        player.tick(&Input::default(), &p, &c, &w);
    }
    assert!(!player.in_air());
}

#[test]
fn a_blow_flies_lands_and_gets_up_after_its_land_motion() {
    let (p, c, s, w) = (params(), clips(), sstm(), room());
    let mut player = Player::new([0.; 3], 0.);
    // From behind: BLOW_BACK (motion 18), flying along the hit.
    let hit = claw([0., 1.], 4);
    assert_eq!(
        player.react(&hit, &s, &c),
        Some(Action::Hurt(hurt::BLOW[1]))
    );
    assert_eq!(player.motion_id(&c), 18);
    let mut peak = 0f32;
    let mut landed = None;
    for t in 1..400 {
        let step = player.tick(&Input::default(), &p, &c, &w);
        peak = peak.max(player.position[1]);
        if step.landed {
            landed = Some(t);
            break;
        }
    }
    let t = landed.expect("the blow lands");
    assert!(t > 20 && t < 120, "{t}");
    assert!(peak > 30., "{peak}");
    assert!(player.position[2] > 60., "{}", player.position[2]);
    assert_eq!(player.action, Action::Hurt(hurt::BLOW_LAND[1]));
    assert_eq!(player.motion_id(&c), 19);
    // Commands come back 40 ticks into the land motion.
    let at = player.position;
    for _ in 0..39 {
        player.tick(&Input::default(), &p, &c, &w);
    }
    assert_eq!(player.position, at);
    assert_eq!(player.action, Action::Hurt(hurt::BLOW_LAND[1]));
    let go = Input {
        direction: [1., 0.],
        ..Input::default()
    };
    for _ in 0..3 {
        player.tick(&go, &p, &c, &w);
    }
    assert_ne!(player.action, Action::Hurt(hurt::BLOW_LAND[1]));
}

#[test]
fn a_blow_uses_kb1_and_kb2_when_the_attack_has_them() {
    let (c, s) = (clips(), sstm());
    let mut a = Player::new([0.; 3], 0.);
    a.react(&claw([0., 1.], 4), &s, &c);
    let mut b = Player::new([0.; 3], 0.);
    b.react(
        &Hit {
            knockback: [60, 10],
            ..claw([0., 1.], 4)
        },
        &s,
        &c,
    );
    let (p, w) = (params(), room());
    let (mut a, mut b) = (a, b);
    for _ in 0..40 {
        a.tick(&Input::default(), &p, &c, &w);
        b.tick(&Input::default(), &p, &c, &w);
    }
    // KB1 60 rises higher than the default 24 and KB2 10 travels
    // slower than the default 40.
    assert!(b.position[2] < a.position[2]);
}

#[test]
fn aerial_recovery_needs_the_ability_and_sixteen_ticks_of_blow() {
    let (p, c, s, w) = (params(), clips(), sstm(), room());
    let mut with = Player::new([0.; 3], 0.);
    with.abilities.set(abilities::bit::AERIAL_RECOVERY);
    with.react(&claw([0., 1.], 4), &s, &c);
    let mut without = Player::new([0.; 3], 0.);
    without.react(&claw([0., 1.], 4), &s, &c);
    let jump = Input {
        jump: true,
        ..Input::default()
    };
    // Too early: nothing.
    for _ in 0..10 {
        with.tick(&jump, &p, &c, &w);
    }
    assert_eq!(with.action, Action::Hurt(hurt::BLOW[1]));
    for _ in 0..10 {
        with.tick(&jump, &p, &c, &w);
        without.tick(&jump, &p, &c, &w);
    }
    assert_eq!(with.action, Action::Hurt(hurt::RECOVERY));
    assert_eq!(with.motion_id(&c), 40);
    assert_eq!(without.action, Action::Hurt(hurt::BLOW[1]));
    // Range 27 holds for 16 ticks of the recovery.
    assert!(with.range_invulnerable(&c));
    for _ in 0..20 {
        with.tick(&Input::default(), &p, &c, &w);
    }
    assert!(!with.range_invulnerable(&c));
}

/// A growth table whose one row is LV1's installed values.
fn fmab() -> growth::Fmab {
    let mut t = vec![1u8, 0, 0, 0, 8, 0, 0, 0];
    for v in [
        235f32, 145., 18., 14., 30., 0.94, 0.93, 0., 16., 0.015, 0., 3., 0.91, 60., 10., 0.05236,
        10.,
    ] {
        t.extend(v.to_le_bytes());
    }
    growth::Fmab::read(&t).unwrap()
}

fn growth_clips() -> Clips {
    let mut c = clips();
    let roll = Clip {
        end: 40,
        actionable: vec![(36, 40)],
        ..Clip::default()
    };
    c.growth = vec![
        (201, open(30), Vec::new()),
        (202, open(30), Vec::new()),
        (203, Clip::looping(40, 40), Vec::new()),
        (204, Clip::looping(30, 30), Vec::new()),
        (205, open(60), Vec::new()),
        (206, open(60), Vec::new()),
        (207, open(60), Vec::new()),
        (208, open(60), Vec::new()),
        (209, roll, Vec::new()),
    ];
    c
}

fn grown(family: usize) -> Player {
    let mut player = Player::new([0.; 3], 0.);
    player.fmab = fmab();
    player.abilities.growth[family] = 1;
    player
}

#[test]
fn high_jump_uses_the_row_height_and_motion_201() {
    let (p, c, w) = (params(), growth_clips(), room());
    let mut player = grown(growth::HIGH_JUMP);
    let jump = Input {
        jump: true,
        ..Input::default()
    };
    assert_eq!(
        player.tick(&jump, &p, &c, &w).started,
        Some(Action::HighJump)
    );
    let mut apex: f32 = 0.;
    for _ in 0..200 {
        player.tick(&Input::default(), &p, &c, &w);
        apex = apex.max(player.position[1]);
    }
    assert!((apex - 235.).abs() < 0.5, "apex {apex}");
}

#[test]
fn aerial_dodge_relaunches_once_per_airtime() {
    let (p, c, w) = (params(), growth_clips(), room());
    let mut player = grown(growth::AERIAL_DODGE);
    let jump = Input {
        jump: true,
        ..Input::default()
    };
    player.tick(&jump, &p, &c, &w);
    for _ in 0..20 {
        player.tick(&Input::default(), &p, &c, &w);
    }
    let before = player.position[1];
    assert!(before > 50.);
    player.tick(&jump, &p, &c, &w);
    assert_eq!(player.action, Action::Growth(growth::motion::AERIAL_DODGE));
    let mut apex: f32 = 0.;
    for t in 0..30 {
        let input = if t == 10 { jump } else { Input::default() };
        player.tick(&input, &p, &c, &w);
        apex = apex.max(player.position[1]);
        if t == 10 {
            // A second press in the same airtime does nothing.
            assert_eq!(player.action, Action::Growth(growth::motion::AERIAL_DODGE));
            assert!(player.frame > 10);
        }
    }
    assert!(apex > before + 140., "{apex} from {before}");
}

#[test]
fn glide_holds_above_the_floor_until_square_is_released() {
    let (p, c, w) = (params(), growth_clips(), room());
    let mut player = grown(growth::GLIDE);
    let jump = Input {
        jump: true,
        ..Input::default()
    };
    player.tick(&jump, &p, &c, &w);
    for _ in 0..30 {
        player.tick(&Input::default(), &p, &c, &w);
    }
    let square = Input {
        guard: true,
        guard_held: true,
        ..Input::default()
    };
    player.tick(&square, &p, &c, &w);
    assert_eq!(player.action, Action::Growth(growth::motion::GLIDE_STAND));
    let held = Input {
        guard_held: true,
        direction: [0., 1.],
        ..Input::default()
    };
    let start = player.position;
    for _ in 0..40 {
        player.tick(&held, &p, &c, &w);
    }
    assert_eq!(player.action, Action::Growth(growth::motion::GLIDE));
    assert!(player.position[2] > start[2] + 100.);
    assert!(player.position[1] > 60.);
    player.tick(&Input::default(), &p, &c, &w);
    assert_eq!(player.action, Action::Fall);
}

#[test]
fn dodge_roll_and_quick_run_start_from_square_on_the_ground() {
    let (p, c, w) = (params(), growth_clips(), room());
    let mut roll = grown(growth::DODGE_ROLL);
    let square = Input {
        guard: true,
        guard_held: true,
        direction: [1., 0.],
        ..Input::default()
    };
    roll.tick(&square, &p, &c, &w);
    assert_eq!(roll.action, Action::Growth(growth::motion::DODGE_ROLL));
    assert!(roll.range_invulnerable(&c));
    let mut run = grown(growth::QUICK_RUN);
    run.tick(&square, &p, &c, &w);
    assert_eq!(run.action, Action::Growth(growth::motion::QUICK_RUN));
    let held = Input {
        guard_held: true,
        ..Input::default()
    };
    for _ in 0..10 {
        run.tick(&held, &p, &c, &w);
    }
    assert!(run.position[0] > 200., "{:?}", run.position);
    run.tick(&Input::default(), &p, &c, &w);
    assert_eq!(run.action, Action::Growth(growth::motion::QUICK_RUN_END));
}

fn lion_sora(dash: bool) -> Player {
    let mut player = Player::new([0.; 3], 0.);
    player.lion_tuning = Some(lion::Tuning {
        speed: 32.,
        inertia: 0.94,
        skid_cos: 0.819_152,
        time: 60.,
        trot_inertia: 0.95,
        stop_drag: 0.9,
        trot_speed: 12.,
    });
    if dash {
        player.abilities.set(lion::DASH_ABILITY);
    }
    player
}

#[test]
fn the_lion_dashes_on_square_while_moving_and_stops_after_release() {
    let (p, c, w) = (params(), growth_clips(), room());
    let square = Input {
        guard: true,
        guard_held: true,
        direction: [0., 1.],
        ..Input::default()
    };
    // Without ability bit 166 there is no dash.
    let mut plain = lion_sora(false);
    plain.tick(&square, &p, &c, &w);
    assert!(plain.lion.is_none());
    let mut lion = lion_sora(true);
    lion.tick(&square, &p, &c, &w);
    assert_eq!(lion.action, Action::Growth(lion::motion::BURST));
    let held = Input {
        guard_held: true,
        ..Input::default()
    };
    for _ in 0..10 {
        lion.tick(&held, &p, &c, &w);
    }
    // The held run keeps the dash speed with the stick centred.
    assert!(lion.position[2] > 280., "{:?}", lion.position);
    lion.tick(&Input::default(), &p, &c, &w);
    assert!(lion.lion.is_some_and(|d| !d.held));
    assert_eq!(lion.action, Action::Growth(lion::motion::BURST));
    for _ in 0..400 {
        lion.tick(&Input::default(), &p, &c, &w);
    }
    assert!(lion.lion.is_none());
    assert!(matches!(lion.action, Action::Idle | Action::Land));
}

#[test]
fn the_merman_swims_in_three_dimensions_without_gravity() {
    let (p, c, w) = (params(), clips(), room());
    let mut merman = Player::new([0., 100., 0.], 0.);
    merman.merman_tuning = Some(merman::Tuning {
        vertical_speed: 8.,
        dash_speed: 18.,
        dash_hold: 6.,
        dash_keep: 0.96,
    });
    // No input: he floats where he is.
    for _ in 0..30 {
        merman.tick(&Input::default(), &p, &c, &w);
    }
    assert_eq!(merman.position, [0., 100., 0.]);
    let forward = Input {
        direction: [0., 1.],
        ..Input::default()
    };
    for _ in 0..30 {
        merman.tick(&forward, &p, &c, &w);
    }
    assert!(merman.position[2] > 20., "{:?}", merman.position);
    assert_eq!(merman.position[1], 100.);
    assert_eq!(merman.action, Action::Run);
    merman.swim.vertical = 1.;
    for _ in 0..30 {
        merman.tick(&Input::default(), &p, &c, &w);
    }
    assert!(merman.position[1] > 120., "{:?}", merman.position);
}

#[test]
fn the_light_cycle_rides_strafes_turns_and_crashes_head_on() {
    let (p, c, _) = (params(), clips(), room());
    let f = [
        [-20000., 0., -20000.],
        [20000., 0., -20000.],
        [20000., 0., 20000.],
        [-20000., 0., 20000.],
    ];
    let flat = TriangleWorld::new(
        [[f[0], f[1], f[2]], [f[0], f[2], f[3]]].map(|t| (t, true, true)),
        0.5,
    );
    let mut rider = Player::new([0.; 3], 0.);
    rider.cycle_tuning = Some(light_cycle::Tuning {
        walk: 12.,
        run: 50.,
        object_keep: 0.95,
    });
    rider.cycle = light_cycle::Cycle::start(&light_cycle::Tuning {
        walk: 12.,
        run: 50.,
        object_keep: 0.95,
    });
    for _ in 0..10 {
        rider.tick(&Input::default(), &p, &c, &flat);
    }
    assert!(rider.position[2] > 400., "{:?}", rider.position);
    let x = rider.position[0];
    rider.tick(
        &Input {
            direction: [1., 0.],
            ..Input::default()
        },
        &p,
        &c,
        &flat,
    );
    rider.tick(&Input::default(), &p, &c, &flat);
    assert!(rider.position[0] > x, "{:?}", rider.position);
    rider.cycle.turn = Some(light_cycle::Side::Left);
    rider.tick(&Input::default(), &p, &c, &flat);
    assert!((rider.yaw - std::f32::consts::FRAC_PI_2).abs() < 1e-5);
    assert!(!rider.dead());
    rider.cycle.crashed = true;
    assert!(rider.dead());
}

#[test]
fn the_held_dash_jumps_forward_and_lands_into_a_dash() {
    let (p, c, w) = (params(), growth_clips(), room());
    let mut lion = lion_sora(true);
    lion.tick(
        &Input {
            guard: true,
            guard_held: true,
            direction: [0., 1.],
            ..Input::default()
        },
        &p,
        &c,
        &w,
    );
    let jump = Input {
        jump: true,
        guard_held: true,
        ..Input::default()
    };
    lion.tick(&jump, &p, &c, &w);
    assert_eq!(lion.action, Action::Jump);
    assert!(lion.lion.is_some_and(|d| d.air));
    let mut landed = false;
    for _ in 0..200 {
        let step = lion.tick(
            &Input {
                guard_held: true,
                ..Input::default()
            },
            &p,
            &c,
            &w,
        );
        if step.landed {
            landed = true;
            break;
        }
    }
    assert!(landed);
    assert_eq!(lion.action, Action::Growth(lion::motion::BURST));
    assert!(lion.lion.is_some_and(|d| !d.air && d.held));
}

#[test]
fn quick_run_starts_its_level_effect_from_the_second_level() {
    let (p, c, w) = (params(), growth_clips(), room());
    let square = Input {
        guard: true,
        guard_held: true,
        direction: [1., 0.],
        ..Input::default()
    };
    // Level 1 has no streak; levels 2 and 3 start element 0x6c + level
    // of Sora's effects (110 and 111), once per dash.
    for (level, want) in [(1u8, None), (2, Some(110u16)), (3, Some(111))] {
        let mut run = grown(growth::QUICK_RUN);
        run.abilities.growth[growth::QUICK_RUN] = level;
        run.tick(&square, &p, &c, &w);
        assert_eq!(run.action, Action::Growth(growth::motion::QUICK_RUN));
        assert_eq!(run.quick_run_effect.take(), want, "level {level}");
        assert_eq!(run.quick_run_effect, None);
    }
}

fn jump_peak(release_at: Option<u32>) -> f32 {
    let (p, c, w) = (params(), clips(), room());
    let mut player = Player::new([0.; 3], 0.);
    let press = Input {
        jump: true,
        ..Input::default()
    };
    player.tick(&press, &p, &c, &w);
    let mut peak: f32 = 0.;
    for t in 1..200 {
        let up = release_at.is_some_and(|r| t >= r);
        let input = Input {
            jump_up: up,
            ..Input::default()
        };
        player.tick(&input, &p, &c, &w);
        peak = peak.max(player.position[1]);
    }
    assert_eq!(player.position[1], 0.);
    peak
}

#[test]
fn releasing_jump_cuts_the_rise_after_six_ticks_of_arc() {
    let full = jump_peak(None);
    assert!((full - params().jump_height).abs() < 1.5, "{full}");
    // Released at once: the cut waits for the arc's time to pass 6,
    // then a 5-tick rise of g × 12.5 replaces the rest.
    let tap = jump_peak(Some(1));
    assert!(tap < full * 0.75, "{tap} vs {full}");
    // Later releases go higher; past rise − 5 nothing is cut.
    let mid = jump_peak(Some(14));
    assert!(tap < mid && mid < full, "{tap} {mid} {full}");
    let late = jump_peak(Some(40));
    assert!((late - full).abs() < 1e-3, "{late} vs {full}");
}

/// A flat floor at 0 under a ceiling at 60.
struct Ceiling;
impl World for Ceiling {
    fn floor(&self, _x: f32, _z: f32, top: f32) -> Option<f32> {
        (top >= -1e-3).then_some(0.)
    }
    fn resolve_walls(&self, p: [f32; 2], _r: f32, _l: f32, _h: f32) -> [f32; 2] {
        p
    }
    fn collide(&self, start: Vec3, d: Vec3, airborne: bool, _b: &Body) -> Collided {
        let y = if airborne {
            (start[1] + d[1]).clamp(0., 60.)
        } else {
            0.
        };
        Collided {
            position: [start[0] + d[0], y, start[2] + d[2]],
            on_floor: !airborne || (d[1] <= 0. && y == 0.),
        }
    }
}

#[test]
fn a_head_bump_ends_the_rise() {
    // The tick Sora lands again after a jump into the ceiling.
    let land = |ceiling_stop: f32| {
        let (p, c) = (params(), clips());
        let mut player = Player::new([0.; 3], 0.);
        player.ceiling_stop = ceiling_stop;
        let press = Input {
            jump: true,
            ..Input::default()
        };
        player.tick(&press, &p, &c, &Ceiling);
        (1..200)
            .find(|_| {
                player.tick(&Input::default(), &p, &c, &Ceiling);
                player.position[1] == 0. && !player.in_air()
            })
            .expect("lands")
    };
    // SSTM +0x00 (0.49 installed): the bump relaunches a fall of height 0,
    // so Sora comes down well before the arc's own apex would have let
    // him; with 0 he stays under the ceiling until the arc turns.
    let (bumped, pinned) = (land(0.49), land(0.));
    assert!(bumped + 10 < pinned, "{bumped} vs {pinned}");
}

#[test]
fn cut_hop_is_five_ticks_of_rise() {
    assert!((actor_physics::rise_time(actor_physics::JUMP_CUT_HOP) - 5.).abs() < 1e-4);
}

#[test]
fn upper_slash_takes_square_in_a_combo_window_after_a_hit() {
    let (p, c, w) = (params(), clips(), room());
    let mut player = Player::new([0.; 3], 0.);
    player.abilities.set(18);
    let swing = Input {
        attack: true,
        ..Input::default()
    };
    player.tick(&swing, &p, &c, &w);
    assert_eq!(player.action, Action::Attack(1));
    let square = Input {
        guard: true,
        ..Input::default()
    };
    // Outside the window, or before the swing connected: nothing.
    player.tick(&square, &p, &c, &w);
    assert_eq!(player.action, Action::Attack(1));
    for _ in 2..12 {
        player.tick(&Input::default(), &p, &c, &w);
    }
    player.tick(&square, &p, &c, &w);
    assert_eq!(player.action, Action::Attack(1));
    player.connected = true;
    player.tick(&square, &p, &c, &w);
    assert_eq!(player.action, Action::Attack(6));
    assert_eq!(player.motion_id(&c), 161);
    assert_eq!(player.combo, ptya::Combo { step: 2, finish: 1 });
}

#[test]
fn combo_master_does_not_let_square_abilities_chain_a_miss() {
    let (p, c, w) = (params(), clips(), room());
    let mut player = Player::new([0.; 3], 0.);
    player.abilities.set(18);
    player.abilities.set(abilities::bit::COMBO_MASTER);
    player.tick(
        &Input {
            attack: true,
            ..Input::default()
        },
        &p,
        &c,
        &w,
    );
    for _ in 1..12 {
        player.tick(&Input::default(), &p, &c, &w);
    }
    let square = Input {
        guard: true,
        ..Input::default()
    };
    player.tick(&square, &p, &c, &w);
    assert_eq!(player.action, Action::Attack(1));
    assert_eq!(player.combo, ptya::Combo { step: 1, finish: 1 });
    player.connected = true;
    player.tick(&square, &p, &c, &w);
    assert_eq!(player.action, Action::Attack(6));
}

/// Antiform's kit: record 0x0b with no ability and no guard model.
fn anti_glide_clips() -> Clips {
    let mut c = clips();
    c.guard = None;
    let i = ptya::find(&c.records, GUARD_RECORD).unwrap();
    c.records[i].ability = 0;
    c.attacks[i].clip.face_target = vec![(0, 360.)];
    c
}

#[test]
fn anti_glide_plays_the_guard_record_as_an_attack() {
    let (p, c, w) = (params(), anti_glide_clips(), room());
    let i = ptya::find(&c.records, GUARD_RECORD).unwrap();
    // Standing: no Guard bit needed, the record plays as an attack and
    // turns to the target at once.
    let mut player = Player::new([0.; 3], 0.);
    let square = Input {
        guard: true,
        target: Some([100., 0.]),
        ..Input::default()
    };
    assert_eq!(
        player.tick(&square, &p, &c, &w).started,
        Some(Action::Attack(i))
    );
    assert_eq!(player.motion_id(&c), 173);
    assert!((player.yaw - std::f32::consts::FRAC_PI_2).abs() < 1e-4);
    // Running with no growth ability: FUN_1403a81f0's last try is the
    // same record.
    let mut player = Player::new([0.; 3], 0.);
    let run = Input {
        direction: [0., 1.],
        ..Input::default()
    };
    for _ in 0..5 {
        player.tick(&run, &p, &c, &w);
    }
    assert_eq!(player.action, Action::Run);
    let square = Input { guard: true, ..run };
    assert_eq!(
        player.tick(&square, &p, &c, &w).started,
        Some(Action::Attack(i))
    );
}

#[test]
fn the_guard_record_needs_its_own_ability_and_the_ground() {
    let (p, mut c, w) = (params(), anti_glide_clips(), room());
    let i = ptya::find(&c.records, GUARD_RECORD).unwrap();
    c.records[i].ability = abilities::bit::GUARD;
    let square = Input {
        guard: true,
        ..Input::default()
    };
    let mut player = Player::new([0.; 3], 0.);
    assert_eq!(player.tick(&square, &p, &c, &w).started, None);
    player.abilities.set(abilities::bit::GUARD);
    assert_eq!(
        player.tick(&square, &p, &c, &w).started,
        Some(Action::Attack(i))
    );
    // A ground record (flag 1 clear) is refused in the air.
    let c = anti_glide_clips();
    let mut player = Player::new([0.; 3], 0.);
    player.tick(
        &Input {
            jump: true,
            ..Input::default()
        },
        &p,
        &c,
        &w,
    );
    for _ in 0..12 {
        player.tick(&Input::default(), &p, &c, &w);
    }
    assert!(player.in_air());
    assert_eq!(player.tick(&square, &p, &c, &w).started, None);
}

#[test]
fn square_abilities_need_their_ability() {
    let (p, c, w) = (params(), clips(), room());
    let mut player = Player::new([0.; 3], 0.);
    let swing = Input {
        attack: true,
        ..Input::default()
    };
    player.tick(&swing, &p, &c, &w);
    for _ in 1..12 {
        player.tick(&Input::default(), &p, &c, &w);
    }
    player.connected = true;
    let square = Input {
        guard: true,
        ..Input::default()
    };
    player.tick(&square, &p, &c, &w);
    assert_eq!(player.action, Action::Attack(1));
}

#[test]
fn retaliating_slash_starts_from_a_blow_with_its_ability() {
    let (p, c, s, w) = (params(), clips(), sstm(), room());
    let mut player = Player::new([0.; 3], 0.);
    player.abilities.set(101);
    player.react(&claw([0., 1.], 4), &s, &c);
    // The attack button does not start it; Square does.
    let attack = Input {
        attack: true,
        ..Input::default()
    };
    for _ in 0..17 {
        player.tick(&attack, &p, &c, &w);
    }
    assert!(matches!(player.action, Action::Hurt(_)));
    let swing = Input {
        guard: true,
        ..Input::default()
    };
    for _ in 0..3 {
        player.tick(&swing, &p, &c, &w);
    }
    assert_eq!(player.action, Action::AirAttack(5));
    assert_eq!(player.motion_id(&c), 172);
    assert_eq!(player.combo, ptya::Combo { step: 1, finish: 1 });
}

#[test]
fn death_holds_the_dead_motion_and_falls_in_the_air() {
    let (p, c, w) = (params(), clips(), room());
    let mut player = Player::new([0., 120., 0.], 0.);
    player.arc = actor_physics::Arc::fall(120., 0.);
    player.action = Action::Fall;
    assert_eq!(player.die(&c), Some(Action::Hurt(hurt::DEAD)));
    assert!(player.dead());
    let x = player.position[0];
    for _ in 0..200 {
        player.tick(
            &Input {
                direction: [1., 0.],
                attack: true,
                jump: true,
                ..Input::default()
            },
            &p,
            &c,
            &w,
        );
    }
    assert_eq!(player.position[1], 0.);
    assert_eq!(player.position[0], x);
    assert!(player.dead());
    // Hits and inputs do nothing; the revive stands him up.
    assert_eq!(player.react(&claw([0., -1.], 3), &sstm(), &c), None);
    player.revive();
    assert_eq!(player.action, Action::Idle);
}

#[test]
fn using_an_item_fires_at_trigger_six_and_unlocks_at_range_two() {
    let (p, c, w) = (params(), clips(), room());
    let mut player = Player::new([0.; 3], 0.);
    assert_eq!(player.use_item(&c), Some(Action::Item));
    assert_eq!(player.motion_id(&c), 9);
    // The combo counters are untouched.
    assert_eq!(player.combo, ptya::Combo::default());
    let mut fired = None;
    for t in 1..=40 {
        player.tick(&Input::default(), &p, &c, &w);
        if player.take_item() {
            fired = Some(t);
        }
        if t < 36 {
            assert_eq!(player.action, Action::Item, "locked at {t}");
        }
    }
    // Six ticks held by the blend, less the step from 0 to 2.
    assert_eq!(fired, Some(23));
    // Not in the air, not while locked, not while dead.
    let mut air = Player::new([0., 50., 0.], 0.);
    air.arc = actor_physics::Arc::fall(50., 0.);
    air.action = Action::Fall;
    assert_eq!(air.use_item(&c), None);
    let mut busy = Player::new([0.; 3], 0.);
    busy.use_item(&c);
    assert_eq!(busy.use_item(&c), None);
}

fn fire(level: u8) -> magic::Record {
    magic::Record {
        magic_type: magic::FIRE,
        level,
        world: 0,
        file: String::new(),
        item: 0x15,
        command: 0x31,
        ground: (56, 8),
        finisher: (57, 8),
        air: (58, 8),
        voice: 7,
        voice_finisher: 11,
        voice_self: -1,
    }
}

#[test]
fn a_cast_spends_mp_at_its_release_tick_and_counts_a_combo_hit() {
    let (p, c, w) = (params(), clips(), room());
    let mut player = Player::new([0., 0., 0.], 0.);
    player.mp = magic::Mp::new(100);
    let (action, start) = player.cast(&fire(1), 12, 0, false, &c).unwrap();
    assert_eq!(action, Action::Cast(0));
    assert_eq!((start.motion, start.row, start.finisher), (56, 0, false));
    assert_eq!(player.combo, ptya::Combo { step: 1, finish: 1 });
    // No MP is spent before the release frame (10).
    for _ in 0..8 {
        player.tick(&Input::default(), &p, &c, &w);
        assert_eq!(player.mp.cur, 100);
        assert!(player.take_released().is_none());
    }
    player.tick(&Input::default(), &p, &c, &w);
    let r = player.take_released().unwrap();
    assert_eq!((r.magic_type, r.level, r.row, r.airborne), (0, 1, 0, false));
    assert_eq!(player.mp.cur, 88);
    // The motion ends in idle.
    for _ in 0..40 {
        player.tick(&Input::default(), &p, &c, &w);
    }
    assert_eq!(player.action, Action::Idle);
    assert!(player.take_released().is_none());
}

#[test]
fn a_form_finisher_releases_several_times_and_spends_mp_once() {
    let (p, w) = (params(), room());
    let mut c = clips();
    // A motion with three release frames (Final Form's Blizzard finisher
    // releases five times).
    c.spells[0].clip.release = vec![(4, None), (8, None), (12, None)];
    let mut player = Player::new([0., 0., 0.], 0.);
    player.mp = magic::Mp::new(100);
    player.cast(&fire(1), 12, 0, false, &c).unwrap();
    let mut volleys = Vec::new();
    for _ in 0..20 {
        player.tick(&Input::default(), &p, &c, &w);
        if let Some(r) = player.take_released() {
            volleys.push((r.volley, player.mp.cur));
        }
    }
    assert_eq!(volleys, vec![(0, 88), (1, 88), (2, 88)]);
}

#[test]
fn spells_chain_without_contact_but_still_require_the_window_and_finisher_budget() {
    let mut c = clips();
    let mut player = Player::new([0.; 3], 0.);
    player.action = Action::Attack(1);
    player.combo = ptya::Combo { step: 1, finish: 1 };
    player.frame = 9;
    assert!(!player.connected);
    assert!(!player.abilities.has(abilities::bit::COMBO_MASTER));
    assert!(player.cast(&fire(1), 12, 0, false, &c).is_none());
    assert_eq!(player.combo.step, 1);
    player.frame = 12;
    assert_eq!(
        player.cast(&fire(1), 12, 0, false, &c).unwrap().0,
        Action::Cast(0)
    );
    assert_eq!(player.combo.step, 2);

    // A spell finisher's authored range 50 uses Finishing Plus's
    // budget even though command type 2 always supplies chain=1.
    c.spells[1].clip.finisher_windows = vec![(2, 8)];
    player.abilities = modifier_abilities(&[abilities::item::FINISHING_PLUS]);
    player.action = Action::Attack(1);
    player.frame = 12;
    assert_eq!(
        player.cast(&fire(1), 12, 0, false, &c).unwrap().0,
        Action::Cast(1)
    );
    assert_eq!(player.combo, ptya::Combo { step: 3, finish: 1 });
    player.frame = 2;
    assert_eq!(
        player.cast(&fire(1), 12, 0, false, &c).unwrap().0,
        Action::Cast(1)
    );
    assert_eq!(player.combo, ptya::Combo { step: 4, finish: 2 });
    player.frame = 2;
    assert!(player.cast(&fire(1), 12, 0, false, &c).is_none());
    assert_eq!(player.combo, ptya::Combo { step: 4, finish: 2 });
}

#[test]
fn the_third_hit_of_a_combo_casts_the_finisher_row() {
    let (_, c, _) = (params(), clips(), room());
    let mut player = Player::new([0., 0., 0.], 0.);
    // Two attacks already counted (limit 3), a hit connected.
    player.combo = ptya::Combo { step: 2, finish: 1 };
    player.connected = true;
    player.action = Action::Attack(1);
    player.frame = 12;
    let (action, start) = player.cast(&fire(2), 12, 0, false, &c).unwrap();
    assert_eq!(action, Action::Cast(1));
    assert_eq!((start.motion, start.row, start.finisher), (57, 3, true));
    assert_eq!(player.combo.step, 3);
}

#[test]
fn interrupted_casts_spend_nothing_and_cure_always_charges() {
    let (p, c, w) = (params(), clips(), room());
    let mut player = Player::new([0., 0., 0.], 0.);
    player.cast(&fire(1), 12, 0, false, &c).unwrap();
    for _ in 0..5 {
        player.tick(&Input::default(), &p, &c, &w);
    }
    player.hurt(0, [0., 1.], 125., &c);
    for _ in 0..20 {
        player.tick(&Input::default(), &p, &c, &w);
    }
    assert_eq!(player.mp.cur, 100);
    assert!(player.take_released().is_none());
    // Cost 0xff always takes MP below 0: a full-bar cast starts a charge.
    let mut cure = Player::new([0., 0., 0.], 0.);
    cure.cast(&fire(1), 0xff, 0, true, &c).unwrap();
    for _ in 0..11 {
        cure.tick(&Input::default(), &p, &c, &w);
    }
    assert!(cure.take_released().is_some());
    assert!(cure.mp.charging());
    assert_eq!(cure.mp.cur, 0);
    // MP Haste runs the charge down faster.
    let before = cure.mp.remaining;
    cure.abilities.mp_haste = 1.5;
    cure.tick(&Input::default(), &p, &c, &w);
    assert_eq!(cure.mp.remaining, before - 1.5);
}

#[test]
fn an_air_cast_hops_forty_and_lands() {
    let (p, c, w) = (params(), clips(), room());
    let mut player = Player::new([0., 0., 0.], 0.);
    let jump = Input {
        jump: true,
        ..Input::default()
    };
    player.tick(&jump, &p, &c, &w);
    for _ in 0..20 {
        player.tick(&Input::default(), &p, &c, &w);
    }
    assert!(player.in_air());
    let (action, start) = player.cast(&fire(1), 12, 0, false, &c).unwrap();
    assert_eq!(action, Action::AirCast(2));
    assert!(start.airborne);
    assert_eq!(start.row, 0);
    for _ in 0..13 {
        player.tick(&Input::default(), &p, &c, &w);
    }
    let r = player.take_released().unwrap();
    assert!(r.airborne);
    assert_eq!(player.mp.cur, 88);
}

#[test]
fn a_swing_that_meets_the_map_recoils_on_the_ground() {
    let (p, c, w) = (params(), clips(), room());
    let mut player = Player::new([0., 0., 0.], 0.);
    player.combo = ptya::Combo { step: 2, finish: 1 };
    let action = player.wall_recoil(&sstm(), &c);
    // Motion 0x29, connected, the combo step lowered by one.
    assert_eq!(action, Some(Action::WallRecoil));
    assert_eq!(player.motion_id(&c), WALL_RECOIL_GROUND);
    assert!(player.connected);
    assert_eq!(player.combo.step, 1);
    // The knock-slide of 50 × 0.1 per tick, decaying ×0.9, carries the
    // body backward (the player faces +Z).
    for _ in 0..30 {
        player.tick(&Input::default(), &p, &c, &w);
    }
    assert!(player.position[2] < -10., "{:?}", player.position);
    // Locked until the clip's range-2 tick, then the idle after the end.
    assert_eq!(player.action, Action::WallRecoil);
    for _ in 0..40 {
        player.tick(&Input::default(), &p, &c, &w);
    }
    assert_eq!(player.action, Action::Idle);
    // A step already at zero stays there.
    player.combo.step = 0;
    player.wall_recoil(&sstm(), &c);
    assert_eq!(player.combo.step, 0);
}

#[test]
fn the_guard_bounce_recoils_and_leaves_the_combo_alone() {
    let c = clips();
    let mut player = Player::new([0., 0., 0.], 0.);
    player.combo.step = 2;
    assert_eq!(player.guard_bounce(&sstm(), &c), Some(Action::WallRecoil));
    assert_eq!(player.combo.step, 2);
    assert!(!player.connected);
}

#[test]
fn a_captured_motion_with_motion_0_queued_ends_in_his_own_idle() {
    // FUN_1403cb940: the land motion, then FUN_1403c8310(ctl, 0, ...).
    let (p, c, w) = (params(), clips(), room());
    let mut player = Player::new([0., 0., 0.], 0.);
    assert!(player.capture_motion(WALL_RECOIL_AIR, 0., &c));
    player.queue_motion(0, 0.);
    for _ in 0..45 {
        player.tick(&Input::default(), &p, &c, &w);
    }
    assert_eq!(player.action, Action::Idle);
    // With nothing queued a ground scripted motion holds on.
    let mut held = Player::new([0., 0., 0.], 0.);
    assert!(held.capture_motion(WALL_RECOIL_AIR, 0., &c));
    for _ in 0..45 {
        held.tick(&Input::default(), &p, &c, &w);
    }
    assert_eq!(held.action, Action::Scripted(WALL_RECOIL_AIR));
}

#[test]
fn a_swing_that_meets_the_map_in_the_air_hops_back_and_falls() {
    let (p, c, w) = (params(), clips(), room());
    let mut player = Player::new([0., 100., 0.], 0.);
    player.action = Action::Fall;
    player.arc = actor_physics::Arc::fall(100., 0.);
    assert!(player.in_air());
    let action = player.wall_recoil(&sstm(), &c);
    // Motion 0x2b, the fall queued after it, the aerial hit's hop
    // (height 50) backward at 50 × HitBackToJump.
    assert_eq!(action, Some(Action::Scripted(WALL_RECOIL_AIR)));
    assert_eq!(player.queued, vec![(4, 0.)]);
    assert!((player.arc.rise - actor_physics::rise_time(AIR_HIT_HOP)).abs() < 1e-4);
    let speed = player.air_velocity[0].hypot(player.air_velocity[1]);
    assert!((speed - 50. * sstm().hit_back_to_jump).abs() < 1e-5);
    assert!(player.air_velocity[1] < 0.);
    let top = (0..30)
        .map(|_| {
            player.tick(&Input::default(), &p, &c, &w);
            player.position[1]
        })
        .fold(0f32, f32::max);
    assert!(top > 140., "{top}");
    // The recoil ends into the fall.
    for _ in 0..30 {
        player.tick(&Input::default(), &p, &c, &w);
    }
    assert!(matches!(
        player.action,
        Action::Fall | Action::Land | Action::Idle
    ));
}

#[test]
fn a_no_gravity_range_ends_in_a_soft_fall_not_a_catch_up() {
    let (p, mut c, w) = (params(), clips(), room());
    // The air attack hovers from tick 10 to 30 of its clip.
    c.attacks[3].clip.no_gravity = vec![(10, 30)];
    c.attacks[3].clip.end = 80;
    let mut player = Player::new([0., 0., 0.], 0.);
    let jump = Input {
        jump: true,
        ..Input::default()
    };
    player.tick(&jump, &p, &c, &w);
    for _ in 0..25 {
        player.tick(&Input::default(), &p, &c, &w);
    }
    let press = Input {
        attack: true,
        ..Input::default()
    };
    player.tick(&press, &p, &c, &w);
    assert_eq!(player.action, Action::AirAttack(3));
    // Let the hop finish and the hover begin.
    while player.frame < 14 {
        player.tick(&Input::default(), &p, &c, &w);
    }
    let held = player.position[1];
    while player.frame < 30 {
        player.tick(&Input::default(), &p, &c, &w);
        assert!((player.position[1] - held).abs() < 1., "hover drifts");
    }
    // Past the range the fall starts from rest and speeds up by about
    // g a tick: six ticks later it has dropped a few units, where the
    // curve's elapsed time (16+ ticks of hover) would have capped it.
    for _ in 0..6 {
        player.tick(&Input::default(), &p, &c, &w);
    }
    let dropped = held - player.position[1];
    assert!(dropped > 1. && dropped < 12., "dropped {dropped}");
    for _ in 0..10 {
        player.tick(&Input::default(), &p, &c, &w);
    }
    assert!(
        player.vertical_speed.abs() < 8.,
        "{}",
        player.vertical_speed
    );
}

/// A flat floor at y = 0 and one ledge edge along +x at y 1000, z 850
/// (scene; engine z −850), with room to hang anywhere.
struct LedgeWall {
    live: std::cell::Cell<bool>,
}
impl World for LedgeWall {
    fn floor(&self, _x: f32, _z: f32, top: f32) -> Option<f32> {
        (top >= -1e-3).then_some(0.)
    }
    fn resolve_walls(&self, p: [f32; 2], _r: f32, _l: f32, _h: f32) -> [f32; 2] {
        p
    }
    fn collide(&self, start: Vec3, d: Vec3, airborne: bool, _b: &Body) -> Collided {
        let y = (start[1] + d[1]).max(0.);
        Collided {
            position: [start[0] + d[0], y, start[2] + d[2]],
            on_floor: !airborne || (d[1] <= 0. && y == 0.),
        }
    }
    fn ledges(&self) -> Option<&dyn ledge_hang::Ledges> {
        Some(self)
    }
}
impl ledge_hang::Ledges for LedgeWall {
    fn ledge(&self, point: Vec3, bx: [f32; 6], _f: Vec3) -> Option<ledge_hang::Ledge> {
        let p = [point[0], -1000., -850.];
        (bx[2] <= p[2] && p[2] <= bx[5]).then_some(ledge_hang::Ledge {
            point: p,
            from: [-500., -1000., -850.],
            to: [500., -1000., -850.],
            polygon: 3,
        })
    }
    fn floor_below(&self) -> Option<f32> {
        Some(0.)
    }
    fn fits(&self, _feet: Vec3) -> bool {
        true
    }
    fn body_radius(&self) -> f32 {
        90.
    }
    fn polygon_live(&self, _: u16) -> bool {
        self.live.get()
    }
}

fn hang_clips() -> Clips {
    let mut c = clips();
    c.scripted
        .push((ledge_hang::HANG_MOTION, open(60), Vec::new()));
    // The climb rises 10 a frame for 20 frames.
    let rise = (0..=20).map(|f| [0., 10. * f as f32, 0.]).collect();
    c.scripted.push((
        ledge_hang::CLIMB_MOTION,
        Clip {
            end: 20,
            ..Clip::default()
        },
        rise,
    ));
    c
}

fn hang_params() -> Params {
    Params {
        hang: ledge_hang::Reach {
            height: 150.,
            margin: 210.,
            above: 30.,
            below: 60.,
            side: 20.,
        },
        ..params()
    }
}

/// Dropped beside the ledge, facing it: the fall catches it once the
/// ledge is in the window, and the feet hang 150 below it, 90 out.
fn hang_from_a_fall(w: &LedgeWall) -> Player {
    let (p, c) = (hang_params(), hang_clips());
    let mut player = Player::new([0., 0., 0.], 0.);
    player.tour_drop([0., 1000., 910.], std::f32::consts::PI);
    for _ in 0..60 {
        player.tick(&Input::default(), &p, &c, w);
        if player.hang.is_some() {
            break;
        }
    }
    player
}

#[test]
fn a_fall_past_a_ledge_hangs_from_it_and_starts_camera_mode_six() {
    let w = LedgeWall {
        live: std::cell::Cell::new(true),
    };
    let player = hang_from_a_fall(&w);
    assert_eq!(player.action, Action::Scripted(ledge_hang::HANG_MOTION));
    assert_eq!(player.position, [0., 850., 940.]);
    assert!((player.yaw.abs() - std::f32::consts::PI).abs() < 1e-5);
    assert!(player.hang_camera());
    // Fifteen ticks of fall first (DAT_140623bc0), then the window.
    assert!(player.arc.t == 0.);
}

#[test]
fn the_stick_up_climbs_by_the_motion_then_falls() {
    let (p, c) = (hang_params(), hang_clips());
    let w = LedgeWall {
        live: std::cell::Cell::new(true),
    };
    let mut player = hang_from_a_fall(&w);
    // Still while the stick is centred.
    for _ in 0..5 {
        player.tick(&Input::default(), &p, &c, &w);
    }
    assert_eq!(player.position, [0., 850., 940.]);
    let up = Input {
        stick_up: true,
        ..Input::default()
    };
    player.tick(&up, &p, &c, &w);
    assert_eq!(player.action, Action::Scripted(ledge_hang::CLIMB_MOTION));
    assert!(!player.hang_camera());
    for _ in 0..30 {
        player.tick(&Input::default(), &p, &c, &w);
        if player.hang.is_none() {
            break;
        }
    }
    assert_eq!(player.action, Action::Fall);
    assert!(player.position[1] >= 1040., "{:?}", player.position);
}

#[test]
fn jump_or_a_switched_off_ledge_lets_go() {
    let (p, c) = (hang_params(), hang_clips());
    let w = LedgeWall {
        live: std::cell::Cell::new(true),
    };
    let mut player = hang_from_a_fall(&w);
    let jump = Input {
        jump: true,
        ..Input::default()
    };
    player.tick(&jump, &p, &c, &w);
    assert_eq!(player.action, Action::Fall);
    assert_eq!(player.blend, ledge_hang::LET_GO_BLEND);
    assert!(player.hang.is_none());
    let mut player = hang_from_a_fall(&w);
    w.live.set(false);
    player.tick(&Input::default(), &p, &c, &w);
    assert_eq!(player.action, Action::Fall);
}

/// T638: the hang reads as airborne (ACTION_HANG's flags 0x105, bit 0),
/// so Attack takes an air record, whose hop leaves the hang through the
/// action's slot +0x18 (FUN_140409ad0) into the jump mode.
#[test]
fn attack_from_the_hang_hops_into_an_air_attack() {
    let (p, c) = (hang_params(), hang_clips());
    let w = LedgeWall {
        live: std::cell::Cell::new(true),
    };
    let mut player = hang_from_a_fall(&w);
    let attack = Input {
        attack: true,
        ..Input::default()
    };
    player.tick(&attack, &p, &c, &w);
    let Action::AirAttack(i) = player.action else {
        panic!("{:?}", player.action);
    };
    assert_eq!(c.records[i].id, 9);
    assert!(player.hang.is_none());
    assert!(!player.hang_camera());
    // FUN_1403d6ca0 out of a range 0-2 with no combo window: a new combo.
    assert_eq!(player.combo, ptya::Combo { step: 1, finish: 1 });
    // The record's hop (21) is launched from the hang.
    assert!(player.arc.rise > 0.);
    // Jump and Attack together: the hang lets go and the attack still
    // runs, now in the jump action.
    let mut player = hang_from_a_fall(&w);
    let both = Input {
        attack: true,
        jump: true,
        ..Input::default()
    };
    player.tick(&both, &p, &c, &w);
    assert!(matches!(player.action, Action::AirAttack(_)));
}

/// T638: Square from the hang starts the Glide standing (no stick in
/// action 2) when the feet are above its start height; without the
/// Glide, Square does nothing and the hang holds.
#[test]
fn square_from_the_hang_glides_only_with_the_glide() {
    let p = hang_params();
    let mut c = growth_clips();
    c.scripted = hang_clips().scripted;
    let w = LedgeWall {
        live: std::cell::Cell::new(true),
    };
    let square = Input {
        guard: true,
        guard_held: true,
        ..Input::default()
    };
    let mut player = hang_from_a_fall(&w);
    player.tick(&square, &p, &c, &w);
    assert_eq!(player.action, Action::Scripted(ledge_hang::HANG_MOTION));
    assert!(player.hang_camera());
    let mut player = hang_from_a_fall(&w);
    player.fmab = fmab();
    player.abilities.growth[growth::GLIDE] = 1;
    player.tick(&square, &p, &c, &w);
    assert_eq!(player.action, Action::Growth(growth::motion::GLIDE_STAND));
    assert!(player.hang.is_none());
}

/// T638: a spell from the hang is the air cast (the action's slot +0x20,
/// FUN_140409b00) and ends the hang; an item is refused (command flag
/// bit 1 while airborne).
#[test]
fn a_spell_from_the_hang_is_the_air_cast_and_items_are_refused() {
    let (p, c) = (hang_params(), hang_clips());
    let w = LedgeWall {
        live: std::cell::Cell::new(true),
    };
    let mut player = hang_from_a_fall(&w);
    assert_eq!(player.use_item(&c), None);
    player.mp = magic::Mp::new(100);
    let (action, start) = player.cast(&fire(1), 12, 0, false, &c).unwrap();
    assert_eq!(action, Action::AirCast(2));
    assert_eq!(start.motion, 58);
    player.tick(&Input::default(), &p, &c, &w);
    assert!(player.hang.is_none());
    assert_eq!(player.action, Action::AirCast(2));
}

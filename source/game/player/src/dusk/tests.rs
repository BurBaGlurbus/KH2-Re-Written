use super::*;

struct SyntheticClips;
impl Clips for SyntheticClips {
    fn length(&self, _slot: usize) -> u32 {
        8
    }
    fn loop_start(&self, _slot: usize) -> u32 {
        1
    }
    fn root(&self, slot: usize, tick: u32) -> Vec3 {
        if matches!(slot, 181 | 205) {
            [0., -(tick as f32), 0.]
        } else if slot == 2 {
            [0., 0., tick as f32 * 3.]
        } else {
            [0.; 3]
        }
    }
    fn range(&self, _slot: usize, tick: u32, range: u8) -> Option<bool> {
        Some(match range {
            1 => tick < 2,
            2 => (2..3).contains(&tick),
            _ => false,
        })
    }
}
struct Flat;
impl Env for Flat {
    fn floor(&self, _x: f32, _z: f32, _top: f32) -> Option<f32> {
        Some(0.)
    }
    fn check_step(&self, _position: Vec3, _direction: Vec3) -> Option<u8> {
        Some(0)
    }
}
fn actor() -> Dusk {
    Dusk::new(
        [0.; 3],
        0.,
        TargetStats::enemy(100, 10000, 0, [100; 7], 100, 0),
        actor_physics::Sstm {
            ceiling_stop: 0.,
            hang_above: 0.,
            hang_below: 0.,
            hang_side: 0.,
            fall_max: 20.,
            blow_brake_xz: 0.9,
            blow_min_xz: 1.,
            blow_brake_up: 0.9,
            blow_up: 10.,
            blow_speed: 5.,
            blow_to_hit_back: 1.,
            hit_back: 30.,
            hit_back_small: 10.,
            hit_back_to_jump: 0.1,
            fly_blow_brake: 1.,
            fly_blow_stop: 0.,
            fly_blow_up: 1.,
        },
    )
}
fn input(z: f32) -> Input {
    Input::arena([0., 0., z], [0., 0., z], 0.13)
}
fn isolated(kind: ActKind) -> Dusk {
    let mut actor = actor();
    actor.start(kind);
    actor
}

#[test]
fn queue_keeps_fifteen_fifo_requests_and_start_clears_them() {
    let mut actor = isolated(ActKind::Idle);
    for n in 0..20 {
        actor.push(if n % 2 == 0 {
            ActKind::Kick
        } else {
            ActKind::Claw
        });
    }
    assert_eq!(actor.queued_acts().len(), 15);
    assert_eq!(
        &actor.queued_acts()[..3],
        &[ActKind::Kick, ActKind::Claw, ActKind::Kick]
    );
    actor.start(ActKind::Footwork);
    assert!(actor.queued_acts().is_empty());
    actor.start(ActKind::Dead);
    actor.push(ActKind::Kick);
    actor.start(ActKind::Idle);
    assert_eq!(actor.current_act(), Some(ActKind::Dead));
    assert!(actor.queued_acts().is_empty());
}

#[test]
fn short_decision_retains_both_rng_draws_and_fifo_order() {
    for seed in 1..100 {
        let mut rng = ScriptRandom(seed);
        let mut expected_rng = rng;
        let r1 = expected_rng.getf(1.);
        let r2 = expected_rng.getf(1.);
        let expected = [
            if r1 < 0.2 {
                ActKind::Footwork
            } else if r1 < 0.5 {
                ActKind::MoveStep
            } else {
                ActKind::IdleTime
            },
            if r2 < 0.3 {
                ActKind::Kick
            } else if r2 < 0.8 {
                ActKind::WalkAttack
            } else {
                ActKind::MoveTarget
            },
        ];
        let mut actor = isolated(ActKind::BattleShort);
        let a = actor.action.unwrap();
        let halt = actor.run(a, input(500.), &SyntheticClips, &Flat, &mut rng, &mut None);
        assert!(!halt);
        assert_eq!(rng, expected_rng);
        assert_eq!(actor.current_act(), Some(ActKind::MoveTarget));
        assert_eq!(actor.queued_acts(), expected);
    }
}

#[test]
fn kick_movement_uses_source_range_and_step_target_not_visual_name() {
    let mut actor = isolated(ActKind::Kick);
    let mut rng = ScriptRandom::default();
    let mut input = input(500.);
    input.target_step = [500., 0., 0.];
    actor.tick(input, &SyntheticClips, &Flat, &mut rng);
    assert_eq!(actor.motion, 202);
    assert_eq!(actor.position, [10., 0., 0.]);
    assert_eq!(actor.motion_tick, 0);
    actor.motion_tick = 2;
    actor.tick(input, &SyntheticClips, &Flat, &mut rng);
    assert_eq!(actor.position, [10., 0., 0.]);
}

#[test]
fn missing_range_stops_visibly_instead_of_guessing_attack_phase() {
    struct NoRanges;
    impl Clips for NoRanges {
        fn length(&self, _slot: usize) -> u32 {
            4
        }
        fn loop_start(&self, _slot: usize) -> u32 {
            0
        }
        fn root(&self, _slot: usize, _tick: u32) -> Vec3 {
            [0.; 3]
        }
        fn range(&self, _slot: usize, _tick: u32, _range: u8) -> Option<bool> {
            None
        }
    }
    let mut actor = isolated(ActKind::Kick);
    actor.tick(input(500.), &NoRanges, &Flat, &mut ScriptRandom::default());
    assert_eq!(
        actor.fault,
        Some(Fault::MissingRange {
            slot: 202,
            range: 1
        })
    );
    assert_eq!(actor.position, [0.; 3]);
}

#[test]
fn fly_jump_requires_admitted_takeoff_events_before_leaving_the_ground() {
    let mut actor = isolated(ActKind::Jump);
    actor.tick(
        input(1000.),
        &SyntheticClips,
        &Flat,
        &mut ScriptRandom::default(),
    );
    assert_eq!(actor.fault, Some(Fault::MissingTakeoff(155)));
    assert_eq!(actor.position, [0.; 3]);
    assert!(!actor.airborne);
}

#[test]
fn fly_jump_waits_for_takeoff_then_falls_and_restores_ground_mode() {
    struct FlyClips;
    impl Clips for FlyClips {
        fn length(&self, _: usize) -> u32 {
            60
        }
        fn loop_start(&self, _: usize) -> u32 {
            60
        }
        fn root(&self, _: usize, _: u32) -> Vec3 {
            [0.; 3]
        }
        fn range(&self, _: usize, _: u32, _: u8) -> Option<bool> {
            Some(false)
        }
        fn takeoff(&self, slot: usize, t: u32) -> Option<bool> {
            Some(slot == 155 && t == 2)
        }
        fn gravity_frozen(&self, _: usize, _: u32) -> Option<bool> {
            Some(false)
        }
    }
    let mut actor = isolated(ActKind::Jump);
    let mut rng = ScriptRandom::default();
    for _ in 0..3 {
        actor.tick(input(1000.), &FlyClips, &Flat, &mut rng);
        assert!(!actor.airborne);
    }
    let mut peak = 0f32;
    let mut took_off = false;
    let mut fall = false;
    let mut landed = false;
    for _ in 0..180 {
        actor.tick(input(1000.), &FlyClips, &Flat, &mut rng);
        assert_eq!(actor.fault, None);
        peak = peak.max(actor.position[1]);
        took_off |= actor.airborne;
        fall |= actor.motion == 156;
        if took_off && !actor.airborne {
            landed = true;
            break;
        }
    }
    assert!(took_off && fall && landed);
    assert!(peak > 490. && peak <= 500.);
    assert_eq!(actor.motion, 157);
    assert_eq!(actor.position[1], 0.);
}

#[test]
fn reflection_interrupts_attack_without_dealing_damage_or_losing_revenge() {
    let mut actor = isolated(ActKind::Kick);
    actor.push(ActKind::WalkAttack);
    let hp = actor.hp;
    actor.reflect(140, -1.);
    assert_eq!(actor.hp, hp);
    assert_eq!(actor.motion, 140);
    assert_eq!(actor.reaction, Reaction::Flinch);
    assert_eq!(actor.current_act(), Some(ActKind::ModeRevenge));
    assert!(actor.queued_acts().is_empty());
    actor.tick(
        input(500.),
        &SyntheticClips,
        &Flat,
        &mut ScriptRandom::default(),
    );
    assert!(actor.position[2] < 0.);
    assert_eq!(actor.current_act(), Some(ActKind::ModeRevenge));
}

#[test]
fn immediate_blend_threshold_keeps_source_units_and_loop_readiness() {
    let mut actor = actor();
    for (blend, remaining) in [(0.35, 0.), (2., 0.), (2.01, 2.01), (8., 8.)] {
        assert!(actor.play(203, blend, &SyntheticClips));
        assert_eq!(actor.blend, remaining);
    }
}

#[test]
fn down_continuation_waits_for_collision_ratio_without_timeout() {
    let mut actor = isolated(ActKind::MoveDown);
    let mut rng = ScriptRandom::default();
    actor.tick(input(500.), &SyntheticClips, &Flat, &mut rng);
    actor.tick(input(500.), &SyntheticClips, &Flat, &mut rng);
    assert_eq!(actor.motion, 181);
    assert_eq!(actor.wished[1], -1.);
    assert_eq!(actor.moved[1], 0.);
    actor.tick(input(500.), &SyntheticClips, &Flat, &mut rng);
    assert_eq!(actor.motion, 182);
    // Missing vertical root data never causes a fabricated end timer.
    actor.start(ActKind::MoveDown);
    actor.wished = [0.; 3];
    actor.moved = [0.; 3];
    struct NoRoot;
    impl Clips for NoRoot {
        fn length(&self, _slot: usize) -> u32 {
            4
        }
        fn loop_start(&self, _slot: usize) -> u32 {
            1
        }
        fn root(&self, _slot: usize, _tick: u32) -> Vec3 {
            [0.; 3]
        }
        fn range(&self, _slot: usize, _tick: u32, _range: u8) -> Option<bool> {
            Some(false)
        }
    }
    for _ in 0..500 {
        actor.tick(input(500.), &NoRoot, &Flat, &mut rng);
    }
    assert_eq!(actor.motion, 181);
    assert_eq!(actor.current_act(), Some(ActKind::MoveDown));
    assert_eq!(actor.fault, None);
}

#[test]
fn lethal_hit_finishes_death_without_automatic_respawn() {
    let mut actor = actor();
    actor.hp = 1;
    let hit = AttackParams {
        power: 100,
        ..AttackParams::default()
    };
    let attacker = AttackerStats {
        strength: 100,
        max: 99999,
        min: 1,
        ..AttackerStats::default()
    };
    assert!(
        actor
            .hit(
                [0., 0., 1.],
                false,
                &hit,
                &attacker,
                combat::Difficulty::Standard
            )
            .is_some()
    );
    assert_eq!(actor.current_act(), Some(ActKind::Dead));
    assert!(!actor.targetable());
    let mut rng = ScriptRandom::default();
    for _ in 0..200 {
        actor.tick(input(100.), &SyntheticClips, &Flat, &mut rng);
    }
    assert!(actor.gone);
    assert_eq!(actor.hp, 0);
}

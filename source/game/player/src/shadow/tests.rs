use super::*;
use std::collections::HashMap;

struct TestClips(HashMap<usize, u32>);
impl Clips for TestClips {
    fn length(&self, slot: usize) -> u32 {
        *self.0.get(&slot).unwrap_or(&40)
    }
    fn loop_start(&self, _slot: usize) -> u32 {
        24
    }
    fn root(&self, _slot: usize, _tick: u32) -> Vec3 {
        [0.; 3]
    }
}
struct Flat;
impl Env for Flat {
    fn floor(&self, _x: f32, _z: f32, _top: f32) -> Option<f32> {
        Some(0.)
    }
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
        hit_back: 200.,
        hit_back_small: 200.,
        blow_to_hit_back: 8.,
        hit_back_to_jump: 0.048,
        fly_blow_brake: 1.,
        fly_blow_stop: 0.,
        fly_blow_up: 1.,
    }
}

fn stats() -> TargetStats {
    TargetStats::enemy(50, 10000, 1000, [100; 7], 20, 2)
}

#[test]
fn action_queue_keeps_native_capacity_order_and_locked_state() {
    let mut s = Shadow::new([0.; 3], 0., stats(), sstm());
    s.act_start(ActKind::BattleIdle);
    for i in 0..15 {
        s.act_push(if i % 2 == 0 {
            ActKind::ClawL
        } else {
            ActKind::ClawR
        });
    }
    s.act_push(ActKind::ClawF);
    assert_eq!(s.queue.len(), 15);
    for i in 0..15 {
        assert_eq!(
            s.queue[i],
            if i % 2 == 0 {
                ActKind::ClawL
            } else {
                ActKind::ClawR
            }
        );
    }
    s.act_start(ActKind::Dead);
    assert!(s.queue.is_empty());
    s.act_push(ActKind::ClawL);
    s.act_start(ActKind::BattleIdle);
    s.act_clear();
    assert_eq!(s.current_act(), Some(ActKind::Dead));
    assert!(s.queue.is_empty());
}
#[test]
fn script_random_matches_the_lcg() {
    let mut r = ScriptRandom::default();
    assert_eq!(r.getf(1.), 69069. / 4_294_967_296.);
    assert_eq!(r.0, 69069);
}

#[test]
fn appears_then_fights_near_the_target() {
    let clips = TestClips(HashMap::new());
    let mut rng = ScriptRandom::default();
    let mut s = Shadow::new([0.; 3], 0., stats(), sstm());
    assert_eq!(s.current_act(), Some(ActKind::AppearShadow));
    let mut acts = Vec::new();
    for _ in 0..600 {
        s.tick(&mut rng, &clips, &Flat, [0., 0., 120.], [0., 0., 120.]);
        if let Some(a) = s.current_act()
            && acts.last() != Some(&a)
        {
            acts.push(a);
        }
    }
    assert!(acts.contains(&ActKind::BattleIdle) || acts.contains(&ActKind::ClawL));
    assert!(
        acts.iter()
            .any(|a| matches!(a, ActKind::ClawL | ActKind::MoveShadowRound))
    );
}

#[test]
fn defeat_and_respawn() {
    let mut s = Shadow::new([1., 0., 2.], 0.5, stats(), sstm());
    s.defeat();
    assert_eq!(s.hp, 0);
    assert_eq!(s.current_act(), Some(ActKind::Dead));
    assert!(!s.alive());
    s.position = [9., 0., 9.];
    s.respawn();
    assert_eq!(s.hp, Shadow::new([1., 0., 2.], 0.5, stats(), sstm()).hp);
    assert!(s.hp > 0);
    assert_eq!(s.position, [1., 0., 2.]);
    assert_eq!(s.current_act(), Some(ActKind::AppearShadow));
}

#[test]
fn killing_hit_starts_dead_and_leaves() {
    let clips = TestClips(HashMap::new());
    let mut rng = ScriptRandom::default();
    let mut s = Shadow::new([0.; 3], 0., stats(), sstm());
    for _ in 0..200 {
        s.tick(&mut rng, &clips, &Flat, [0., 0., 500.], [0., 0., 500.]);
    }
    s.sunk = false;
    let finisher = AttackParams {
        power: 1000,
        stat: 0,
        element: 0,
        reaction: 7,
        knockback: [3, 45],
        ..AttackParams::default()
    };
    let sora = AttackerStats {
        strength: 5,
        magic: 7,
        max: 99999,
        min: 1,
        ..AttackerStats::default()
    };
    let standard = combat::Difficulty::Standard;
    assert!(
        s.hit([0., 0., 1.], true, &finisher, &sora, standard)
            .is_some()
    );
    assert_eq!(s.current_act(), Some(ActKind::Dead));
    // Dead objects cannot be hit again.
    assert!(
        s.hit([0., 0., 1.], true, &finisher, &sora, standard)
            .is_none()
    );
    for _ in 0..60 {
        s.tick(&mut rng, &clips, &Flat, [0., 0., 500.], [0., 0., 500.]);
    }
    assert!(s.gone);
}

#[test]
fn the_dummy_stands_takes_hits_and_never_dies() {
    let clips = TestClips(HashMap::new());
    let mut rng = ScriptRandom::default();
    let mut s = Shadow::new([0.; 3], 0., stats(), sstm());
    s.dummy = true;
    // Sora far away: a Shadow would leave; the dummy stays and stands.
    for _ in 0..400 {
        s.tick(&mut rng, &clips, &Flat, [0., 0., 3000.], [0., 0., 3000.]);
        assert!(s.alive() && !s.sunk);
        assert!(!matches!(
            s.current_act(),
            Some(
                ActKind::ClawL
                    | ActKind::ClawR
                    | ActKind::ClawF
                    | ActKind::MoveTarget
                    | ActKind::MoveShadowRound
                    | ActKind::Leave
            )
        ));
    }
    assert!(hlen(s.position) < 50., "{:?}", s.position);
    let finisher = AttackParams {
        power: 1000,
        stat: 0,
        element: 0,
        reaction: 7,
        knockback: [3, 45],
        ..AttackParams::default()
    };
    let sora = AttackerStats {
        strength: 5,
        magic: 7,
        max: 99999,
        min: 1,
        ..AttackerStats::default()
    };
    let standard = combat::Difficulty::Standard;
    let dealt = s
        .hit([0., 0., 1.], true, &finisher, &sora, standard)
        .unwrap();
    assert!(dealt >= s.stats.max_hp, "a killing hit");
    assert_ne!(s.current_act(), Some(ActKind::Dead));
    assert_eq!(s.hp, s.stats.max_hp, "HP fills again");
    assert!(matches!(s.reaction, Reaction::Blow { .. }), "still knocked");
    assert_eq!((s.dummy_hits, s.dummy_last, s.dummy_run), (1, dealt, dealt));
    s.hit([0., 0., 1.], true, &flinch(), &weak_attacker(), standard)
        .unwrap();
    assert_eq!(s.dummy_hits, 2);
    assert!(s.dummy_run > dealt);
    // A pause ends the run.
    for _ in 0..=DUMMY_RUN_GAP {
        s.tick(&mut rng, &clips, &Flat, [0., 0., 300.], [0., 0., 300.]);
    }
    let d = s
        .hit([0., 0., 1.], true, &flinch(), &weak_attacker(), standard)
        .unwrap();
    assert_eq!(s.dummy_run, d);
}

fn flinch() -> AttackParams {
    AttackParams {
        power: 1,
        stat: 0,
        element: 0,
        reaction: 3,
        knockback: [3, 0],
        ..AttackParams::default()
    }
}

fn weak_attacker() -> AttackerStats {
    AttackerStats {
        strength: 1,
        magic: 1,
        max: 99999,
        min: 1,
        ..AttackerStats::default()
    }
}

#[test]
fn a_reacting_hit_by_the_player_starts_revenge_and_by_a_party_member_starts_battle() {
    let clips = TestClips(HashMap::new());
    let standard = combat::Difficulty::Standard;
    for (by_player, want) in [(true, ActKind::ModeRevenge), (false, ActKind::ModeBattle)] {
        let mut rng = ScriptRandom::default();
        let mut s = Shadow::new([0.; 3], 0., stats(), sstm());
        for _ in 0..200 {
            s.tick(&mut rng, &clips, &Flat, [0., 0., 500.], [0., 0., 500.]);
        }
        s.sunk = false;
        s.hit_by(
            [0., 0., 1.],
            true,
            &flinch(),
            &weak_attacker(),
            standard,
            by_player,
        )
        .unwrap();
        assert_eq!(s.current_act(), Some(want), "by_player {by_player}");
    }
}

#[test]
fn revenge_turns_the_shadow_toward_the_last_attacker_and_battle_back_to_sora() {
    let clips = TestClips(HashMap::new());
    let mut rng = ScriptRandom::default();
    let mut s = Shadow::new([0.; 3], 0., stats(), sstm());
    for _ in 0..200 {
        s.tick(&mut rng, &clips, &Flat, [0., 0., 500.], [0., 0., 500.]);
    }
    s.sunk = false;
    // Sora stands north, the last attacker far to the east.
    s.attacker_pos = Some([800., 0., 0.]);
    s.act_clear();
    s.act_start(ActKind::ModeRevenge);
    s.tick(&mut rng, &clips, &Flat, [0., 0., 500.], [0., 0., 500.]);
    assert!(s.tracks_attacker);
    // d = 800 >= 600: rvg_long, which walks toward the attacker.
    assert!(matches!(
        s.current_act(),
        Some(ActKind::RvgLong | ActKind::MoveShadowRound | ActKind::Leave)
    ));
    // mode_battle searches Sora again.
    s.act_clear();
    s.act_start(ActKind::ModeBattle);
    s.tick(&mut rng, &clips, &Flat, [0., 0., 500.], [0., 0., 500.]);
    assert!(!s.tracks_attacker);
    // No live attacker: Sora.
    s.attacker_pos = None;
    s.act_clear();
    s.act_start(ActKind::ModeRevenge);
    s.tick(&mut rng, &clips, &Flat, [0., 0., 500.], [0., 0., 500.]);
    assert!(s.tracks_attacker);
}

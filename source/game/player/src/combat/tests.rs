use super::*;

fn close(a: Vec3, b: Vec3) -> bool {
    a.iter().zip(b).all(|(x, y)| (x - y).abs() < 1e-6)
}

#[test]
fn an_object_attack_strikes_from_its_source_and_flattens() {
    let from = StrikeFrom::Object {
        source: Some([0., 50., 0.]),
        owner: [10., 0., 0.],
    };
    // Target 30 along x and 40 along z, higher up: flat and unit.
    let d = strike_direction(from, 0, [30., 200., 40.], [0., 0., 1.]);
    assert!(close(d, [0.6, 0., 0.8]), "{d:?}");
    // On top of the source: zero stays zero.
    let d = strike_direction(from, 0, [0., 0., 0.], [0., 0., 1.]);
    assert_eq!(d, [0., 0., 0.]);
    // No source: the target's own heading reversed, untouched.
    let none = StrikeFrom::Object {
        source: None,
        owner: [0.; 3],
    };
    let d = strike_direction(none, 0, [5., 0., 5.], [0.6, 0., 0.8]);
    assert!(close(d, [-0.6, 0., -0.8]), "{d:?}");
}

#[test]
fn reaction_five_pulls_from_the_attacks_own_point() {
    // An object attack measures from its owner (vt+0x8), not the source.
    let from = StrikeFrom::Object {
        source: Some([100., 0., 0.]),
        owner: [0., 0., -10.],
    };
    let d = strike_direction(from, 5, [0., 30., 10.], [1., 0., 0.]);
    assert!(close(d, [0., 0., 1.]), "{d:?}");
    // A magic attack from its centre, even while it moves.
    let magic = StrikeFrom::Magic {
        line: true,
        motion: Some([1., 0., 0.]),
        centre: [0., 0., 0.],
    };
    let d = strike_direction(magic, 5, [-3., 9., 0.], [0., 0., 1.]);
    assert!(close(d, [-1., 0., 0.]), "{d:?}");
}

#[test]
fn a_magic_attack_takes_its_line_motion_or_centre() {
    let heading = [0., 0., 1.];
    let target = [10., 0., 0.];
    // A line: the target's heading reversed.
    let line = StrikeFrom::Magic {
        line: true,
        motion: Some([1., 0., 0.]),
        centre: [0.; 3],
    };
    assert!(close(
        strike_direction(line, 0, target, heading),
        [0., 0., -1.]
    ));
    // Moving: its movement, flattened.
    let moving = StrikeFrom::Magic {
        line: false,
        motion: Some([0., -4., 3.]),
        centre: [0.; 3],
    };
    assert!(close(
        strike_direction(moving, 0, target, heading),
        [0., 0., 1.]
    ));
    // Static: from its centre to the target.
    let still = StrikeFrom::Magic {
        line: false,
        motion: None,
        centre: [10., 0., -5.],
    };
    assert!(close(
        strike_direction(still, 0, target, heading),
        [0., 0., 1.]
    ));
    // Straight above or below: the heading reversed instead.
    let above = StrikeFrom::Magic {
        line: false,
        motion: None,
        centre: [10., 80., 0.],
    };
    assert!(close(
        strike_direction(above, 0, target, heading),
        [0., 0., -1.]
    ));
    let vertical = StrikeFrom::Magic {
        line: false,
        motion: Some([0., 1., 0.]),
        centre: [0.; 3],
    };
    assert!(close(
        strike_direction(vertical, 0, target, heading),
        [0., 0., -1.]
    ));
}

#[test]
fn only_team_one_rows_strike_from_sora() {
    assert!(strike_from_player(1));
    for team in [0, 2, 3, 4] {
        assert!(!strike_from_player(team));
    }
}

#[test]
fn owned_attack_ids_skip_live_entries_exhaust_and_reuse_only_released_ids() {
    let mut ids = AttackIds::default();
    let allocated = (0..255).map(|_| ids.allocate()).collect::<Vec<_>>();
    assert_eq!(&allocated[..4], &[2, 3, 4, 5]);
    assert_eq!(allocated[254], 1);
    assert_eq!(ids.live_ids().count(), 255);
    assert_eq!(ids.allocate(), 0);
    ids.release(100);
    assert_eq!(ids.allocate(), 100);
    assert_eq!(ids.allocate(), 0);
    for id in allocated {
        ids.release(id);
    }
    assert_eq!(ids.live_ids().count(), 0);
    let mut group = 0x1000_0000;
    assert_eq!(allocate_group(&mut group), 0x100);
}

#[test]
fn attack_destruction_preserves_interval_slots_and_combo_lock() {
    let mut record = HitRecord::new(true);
    assert!(record.hit(12, 0x104, false, |_| (0, 5)).0);
    let slots = record.slots;
    let group = (record.last_group, record.count, record.lock);
    record.clear_seen(12);
    assert!(!record.has(12));
    assert_eq!(record.slots, slots);
    assert_eq!((record.last_group, record.count, record.lock), group);
    assert!(!record.hit(13, 0x105, false, |_| (0, 0)).0);
}

fn shadow(level_hp: u16, level_def: u16) -> TargetStats {
    TargetStats::enemy(50, 10000, 1000, [100; 7], level_hp, level_def)
}

#[test]
fn damage_matches_the_traced_level_one_numbers() {
    let sora = AttackerStats {
        strength: 5,
        magic: 7,
        max: 99999,
        min: 1,
        ..AttackerStats::default()
    };
    let t = shadow(20, 2);
    assert_eq!((t.max_hp, t.cap, t.min), (10, 10, 1));
    let hit = |power| AttackParams {
        power,
        stat: 0,
        element: 0,
        reaction: 3,
        knockback: [125, 0],
        ..AttackParams::default()
    };
    assert_eq!(damage(&sora, &hit(100), &t), 3);
    assert_eq!(damage(&sora, &hit(65), &t), 2);
    assert_eq!(damage(&sora, &hit(200), &t), 6);
    // Level 3: HP 12, defence 3; the 10% minimum floor gives 2.
    let t3 = shadow(23, 3);
    assert_eq!(t3.max_hp, 12);
    assert_eq!(damage(&sora, &hit(100), &t3), 2);
}

fn sora_mods() -> AttackerStats {
    AttackerStats {
        strength: 5,
        magic: 7,
        max: 99999,
        min: 1,
        mods: AttackerMods {
            player_type: true,
            ..AttackerMods::default()
        },
    }
}

fn dummy() -> TargetStats {
    TargetStats {
        max_hp: 100,
        defense: 2,
        cap: 99999,
        min: 1,
        weakness: [100; 7],
    }
}

#[test]
fn ability_terms_follow_the_damage_routine() {
    let target = dummy();
    let finisher = AttackParams {
        power: 200,
        combo_kind: 1,
        ..AttackParams::default()
    };
    let base = damage(&sora_mods(), &finisher, &target);
    assert_eq!(base, 6);
    // Combo Boost: step 3 of limit 3 at 10% per step: +30%.
    let mut boosted = sora_mods();
    boosted.mods.combo_boost = 10;
    boosted.mods.combo_boost_enabled = true;
    boosted.mods.combo_step = 3;
    let expect = 6 + (3 * 10 * 6 + 99) / 100;
    assert_eq!(damage(&boosted, &finisher, &target), expect);
    // Beyond the limit the step is capped.
    boosted.mods.combo_step = 9;
    assert_eq!(damage(&boosted, &finisher, &target), expect);
    // A normal swing (Kind 0) takes no boost.
    let swing = AttackParams {
        power: 100,
        ..AttackParams::default()
    };
    assert_eq!(
        damage(&boosted, &swing, &target),
        damage(&sora_mods(), &swing, &target)
    );
    // Berserk Charge: +2 Strength only while MP charges.
    let mut b = sora_mods();
    b.mods.berserk_strength = 2;
    assert_eq!(damage(&b, &swing, &target), 3);
    b.mods.mp_charging = true;
    assert_eq!(damage(&b, &swing, &target), 5);
    // Fire Boost: +20% on element 1.
    let fire = AttackParams {
        power: 100,
        stat: 1,
        element: 1,
        ..AttackParams::default()
    };
    let mut f = sora_mods();
    assert_eq!(damage(&f, &fire, &target), 5);
    f.mods.element_percent[0] = 120;
    assert_eq!(damage(&f, &fire, &target), 6);
}

#[test]
fn boost_bits_control_branch_priority_even_with_a_zero_rate() {
    let target = dummy();
    let mixed = AttackParams {
        power: 200,
        combo_kind: 7,
        ..AttackParams::default()
    };
    let mut a = sora_mods();
    a.mods.combo_step = 3;
    a.mods.combo_boost = 10;
    a.mods.air_combo_boost = 20;
    a.mods.reaction_boost = 50;
    // Rates alone do not confer abilities.
    assert_eq!(damage(&a, &mixed, &target), 6);
    a.mods.reaction_boost_enabled = true;
    assert_eq!(damage(&a, &mixed, &target), 9);
    a.mods.air_combo_boost_enabled = true;
    assert_eq!(damage(&a, &mixed, &target), 10);
    a.mods.combo_boost_enabled = true;
    assert_eq!(damage(&a, &mixed, &target), 8);
    // A zero ground percent still selects that branch, suppressing
    // the air and reaction branches exactly like the native bit gate.
    a.mods.combo_boost = 0;
    assert_eq!(damage(&a, &mixed, &target), 6);
}

#[test]
fn boost_products_wrap_before_signed_division() {
    let target = dummy();
    let finisher = AttackParams {
        power: 200,
        combo_kind: 1,
        ..AttackParams::default()
    };
    let mut a = sora_mods();
    a.strength = 502;
    a.mods.combo_boost_enabled = true;
    a.mods.combo_step = 127;
    a.mods.ground_limit = 127;
    a.mods.combo_boost = 65535;
    // Base 1000; 127 × 65535 × 1000 + 99 wraps to -266989493.
    assert_eq!(damage(&a, &finisher, &target), -2_668_894);
}

#[test]
fn low_hp_terms_difficulty_and_veto() {
    let sora = TargetStats {
        max_hp: 20,
        ..dummy()
    };
    let claw = AttackerStats {
        strength: 5,
        magic: 5,
        max: 3,
        min: 1,
        ..AttackerStats::default()
    };
    let hit = AttackParams {
        power: 65,
        ..AttackParams::default()
    };
    let mut st = TargetState::full(20);
    st.player_type = true;
    assert_eq!(damage_with(&claw, &hit, &sora, &st), 2);
    // A stronger attacker makes the other terms visible.
    let big = AttackerStats {
        strength: 12,
        max: 99,
        ..claw
    };
    let hit = AttackParams { power: 100, ..hit };
    assert_eq!(damage_with(&big, &hit, &sora, &st), 10);
    // Defender below a quarter of HP removes 3 more Defence.
    st.hp = 5;
    st.defender = 3;
    assert_eq!(damage_with(&big, &hit, &sora, &st), 7);
    // Damage Control at 25%: the hit is halved at or below 5 HP.
    st.defender = 0;
    st.damage_control = 0.25;
    assert_eq!(damage_with(&big, &hit, &sora, &st), 5);
    st.hp = 6;
    assert_eq!(damage_with(&big, &hit, &sora, &st), 10);
    // Critical doubles what Sora takes; Beginner halves it.
    st.difficulty = Difficulty::Critical;
    assert_eq!(damage_with(&big, &hit, &sora, &st), 20);
    st.difficulty = Difficulty::Beginner;
    assert_eq!(damage_with(&big, &hit, &sora, &st), 5);
    // Antiform takes × 1.5, truncated, after the difficulty term.
    st.antiform = true;
    assert_eq!(damage_with(&big, &hit, &sora, &st), 7);
    st.difficulty = Difficulty::Standard;
    assert_eq!(damage_with(&big, &hit, &sora, &st), 15);
    // A veto leaves floor + 1.
    assert_eq!(apply_damage(3, 0, 20, 10, true), 1);
    assert_eq!(apply_damage(3, 0, 20, 10, false), 0);
    assert!(kill_veto(true, false, 5, 0, false));
    assert!(!kill_veto(true, false, 1, 0, false));
    assert!(kill_veto(false, true, 1, 0, true));
    assert!(!kill_veto(false, true, 1, 0, false));
}

#[test]
fn hit_record_locks_groups_and_rearms_intervals() {
    let mut r = HitRecord::new(true);
    let pick = |_| (0, 0u8);
    // First hit counts and arms the 30-tick lock.
    assert!(r.hit(1, 0x100, false, pick).0);
    // A different group during the lock is recorded, not counted, and
    // stays masked after the lock ends.
    assert!(!r.hit(2, 0x101, false, pick).0);
    assert!(r.has(2));
    // The lock is frozen while a damage motion plays.
    for _ in 0..40 {
        r.tick(1., true);
    }
    assert!(!r.hit(3, 0x102, false, pick).0);
    for _ in 0..30 {
        r.tick(1., false);
    }
    assert!(r.hit(4, 0x103, false, pick).0);
    // The same group keeps counting and selects the ATKP rows.
    let (new, row) = r.hit(5, 0x103, false, |c| (c as usize, 0));
    assert!(new);
    assert_eq!(row, 1);
    // Enemies never lock; Interval re-arms the id when it expires.
    let mut e = HitRecord::new(false);
    assert!(e.hit(9, 0x100, false, |_| (0, 4)).0);
    assert!(e.hit(10, 0x101, false, pick).0);
    assert!(e.has(9));
    for _ in 0..4 {
        e.tick(1., false);
    }
    assert!(!e.has(9));
    assert_eq!(AttackIds::default().allocate(), 2);
}

#[test]
fn sweep_fills_large_moves_and_spheres_are_strict() {
    assert_eq!(swept([0.; 3], Some([100., 0., 0.]), 40.).len(), 2);
    assert_eq!(swept([0.; 3], Some([130., 0., 0.]), 40.).len(), 3);
    assert_eq!(swept([0.; 3], Some([50., 0., 0.]), 40.).len(), 1);
    assert!(spheres_overlap([0.; 3], 1., [1.9, 0., 0.], 1.));
    assert!(!spheres_overlap([0.; 3], 1., [2., 0., 0.], 1.));
    // Ellipsoid 200 x 80 against a 50 sphere: reach 250 across, 130
    // up; strict at the edge.
    assert!(volume_hits_sphere([0.; 3], 200., 80., [240., 0., 0.], 50.));
    assert!(!volume_hits_sphere([0.; 3], 200., 80., [250., 0., 0.], 50.));
    assert!(!volume_hits_sphere([0.; 3], 200., 80., [0., 130., 0.], 50.));
    assert!(volume_hits_sphere([0.; 3], 80., 80., [0., 100., 0.], 30.));
    // A 40-unit shard moving 100 a tick fills the gap every 40.
    assert_eq!(
        swept_volume([0.; 3], Some([100., 0., 0.]), 40., 40.).len(),
        3
    );
    assert_eq!(
        swept_volume([0.; 3], Some([15., 0., 0.]), 40., 40.).len(),
        1
    );
    assert_eq!(reaction_class(7), 4);
    assert_eq!(reaction_class(3), 3);
}

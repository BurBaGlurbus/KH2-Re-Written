use super::*;

fn params() -> Params {
    Params {
        range: 300.,
        dy_min: -435.,
        dy_max: 50.,
        hold: 60.,
        height_weight: 0.4,
        angle_weight: 0.25,
    }
}

fn at(x: f32, z: f32) -> Target {
    Target {
        centre: [x, 50., z],
        radius: 45.,
        height: 45.,
    }
}

#[test]
fn ahead_beats_behind_and_range_limits() {
    let p = params();
    let c = [at(0., -150.), at(0., 200.)];
    assert_eq!(choose(&p, [0.; 3], [0., 1.], &c, 300.), Some(1));
    let far = [at(0., 400.)];
    assert_eq!(choose(&p, [0.; 3], [0., 1.], &far, 300.), None);
    assert_eq!(choose(&p, [0.; 3], [0., 1.], &far, 0.), Some(0));
}

#[test]
fn holding_keeps_a_target_out_of_range_until_the_timer_runs_out() {
    let p = params();
    let mut h = Holder::default();
    let near = [at(0., 100.)];
    h.update(&p, [0.; 3], [0., 1.], &near, |_| true, 1.);
    assert_eq!(h.target, Some(0));
    h.hold(&p);
    let gone = [at(0., 900.)];
    for _ in 0..60 {
        h.update(&p, [0.; 3], [0., 1.], &gone, |_| true, 1.);
        assert_eq!(h.target, Some(0));
    }
    h.update(&p, [0.; 3], [0., 1.], &gone, |_| true, 1.);
    assert_eq!(h.target, None);
}

fn manual(toggle: bool) -> ManualInput<u64> {
    ManualInput {
        toggle,
        initial_choice: None,
        cycle_choice: None,
    }
}

#[test]
fn stable_lock_keeps_actor_identity_when_an_earlier_actor_is_removed() {
    let mut holder = StableHolder::default();
    let p = params();
    let all = [
        Candidate {
            key: 11,
            shape: at(0., -200.),
        },
        Candidate {
            key: 22,
            shape: at(0., 100.),
        },
    ];
    holder.update(&p, [0.; 3], [0., 1.], &all, manual(false), 1.);
    holder.update(&p, [0.; 3], [0., 1.], &all, manual(true), 1.);
    assert_eq!(holder.state, State::Locked);
    assert_eq!(holder.target, Some(22));
    holder.update(&p, [0.; 3], [0., -1.], &all[1..], manual(false), 1.);
    assert_eq!(holder.index(&all[1..]), Some(0));
    assert_eq!(holder.target, Some(22));
    holder.update(&p, [0.; 3], [0., 1.], &all[..1], manual(false), 1.);
    assert_eq!(holder, StableHolder::default());
}

#[test]
fn lock_toggle_preserves_automatic_shape_then_releases_without_rechoosing() {
    let p = params();
    let mut holder = StableHolder::default();
    let all = [
        Candidate {
            key: 11,
            shape: at(0., 100.),
        },
        Candidate {
            key: 22,
            shape: at(0., -100.),
        },
    ];
    holder.update(&p, [0.; 3], [0., 1.], &all, manual(false), 1.);
    holder.update(&p, [0.; 3], [0., -1.], &all, manual(true), 1.);
    assert_eq!(holder.target, Some(11));
    holder.acquire(&p, [0.; 3], [0., -1.], &all);
    assert_eq!(holder.target, Some(11));
    holder.update(&p, [0.; 3], [0., -1.], &all, manual(true), 1.);
    assert_eq!(holder, StableHolder::default());
}

#[test]
fn manual_search_and_cycle_use_supplied_native_choice_not_array_order() {
    let p = params();
    let all = [
        Candidate {
            key: 11,
            shape: at(0., 100.),
        },
        Candidate {
            key: 22,
            shape: at(0., -100.),
        },
    ];
    let mut holder = StableHolder::default();
    holder.update(
        &p,
        [0.; 3],
        [0., 1.],
        &all,
        ManualInput {
            toggle: true,
            initial_choice: Some(22),
            cycle_choice: None,
        },
        1.,
    );
    assert_eq!(holder.target, Some(22));
    holder.update(
        &p,
        [0.; 3],
        [0., 1.],
        &all,
        ManualInput {
            toggle: false,
            initial_choice: None,
            cycle_choice: Some(999),
        },
        1.,
    );
    assert_eq!(holder.target, Some(22));
    holder.update(
        &p,
        [0.; 3],
        [0., 1.],
        &all,
        ManualInput {
            toggle: false,
            initial_choice: None,
            cycle_choice: Some(11),
        },
        1.,
    );
    assert_eq!(holder.target, Some(11));
}

fn manual_candidate(key: u64, centre: Vec3, radius: f32) -> ManualCandidate<u64> {
    ManualCandidate {
        candidate: Candidate {
            key,
            shape: Target {
                centre,
                radius,
                height: radius,
            },
        },
        bypass_range: false,
    }
}

#[test]
fn initial_manual_search_uses_three_dimensional_surface_distance() {
    let candidates = [
        manual_candidate(11, [0., 0., 200.], 10.),
        manual_candidate(22, [0., 0., -100.], 10.),
        manual_candidate(33, [0., 900., 0.], 10.),
    ];
    assert_eq!(choose_manual([0.; 3], 300., &candidates), Some(22));
    let at_boundary = [manual_candidate(44, [0., 0., 400.], 100.)];
    assert_eq!(choose_manual([0.; 3], 300., &at_boundary), Some(44));
    let mut far = [manual_candidate(55, [0., 0., 1000.], 10.)];
    assert_eq!(choose_manual([0.; 3], 300., &far), None);
    far[0].bypass_range = true;
    assert_eq!(choose_manual([0.; 3], 300., &far), Some(55));
}

#[test]
fn cycle_respects_signed_angle_and_does_not_wrap_to_the_opposite_half() {
    let candidates = [
        manual_candidate(11, [0., 0., 100.], 1.),
        manual_candidate(22, [100., 0., 0.], 1.),
        manual_candidate(33, [-100., 0., 0.], 1.),
    ];
    assert_eq!(cycle_manual([0.; 3], 300., 11, 1., &candidates), Some(22));
    assert_eq!(cycle_manual([0.; 3], 300., 11, -1., &candidates), Some(33));
    let no_right = [candidates[0], candidates[2]];
    assert_eq!(cycle_manual([0.; 3], 300., 11, 1., &no_right), None);
}

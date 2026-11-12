use super::*;

#[test]
fn a_weapon_starts_hidden_comes_out_on_variant_0_or_3_and_hides_without_a_motion() {
    let mut w = WeaponDraw::default();
    assert!(!w.shown);
    // Field idle (variant 2): its motion exists, the weapon stays hidden.
    assert!(!w.tick(true, 2, false));
    assert!(!w.shown);
    // The draw (slot 24, variant 0): out, fading in over 16 ticks.
    assert!(w.tick(true, 0, false));
    assert_eq!((w.shown, w.alpha), (true, 0.));
    for t in 1..=16 {
        assert!(!w.tick(true, 0, false));
        assert_eq!(w.alpha, t as f32 / WEAPON_FADE);
    }
    // The put-away (slot 27, variant 3) and field idle keep it out.
    assert!(!w.tick(true, 3, false));
    assert!(!w.tick(true, 2, false));
    assert!(w.shown);
    // A slot its set lacks (bare walk, slot 6) hides it at once.
    assert!(!w.tick(false, 2, false));
    assert_eq!(w, WeaponDraw::default());
    // A slot variant 3 brings it back.
    assert!(w.tick(true, 3, false));
}

#[test]
fn put_away_fades_the_weapon_out_and_a_new_battle_brings_it_back() {
    let mut w = WeaponDraw {
        shown: true,
        alpha: 1.,
    };
    for t in 1..16 {
        assert!(!w.tick(true, 2, true));
        assert!(w.shown);
        assert_eq!(w.alpha, 1. - t as f32 / WEAPON_FADE);
    }
    assert!(!w.tick(true, 2, true));
    assert_eq!(w, WeaponDraw::default());
    // Once hidden it stays hidden; a hidden weapon has nothing to fade.
    assert!(!w.tick(true, 2, true));
    assert!(!w.shown);
    // A battle during the fade turns it round, with no second element 0.
    assert!(w.tick(true, 0, false));
    for _ in 0..16 {
        w.tick(true, 0, false);
    }
    for _ in 0..4 {
        w.tick(true, 2, true);
    }
    assert_eq!(w.alpha, 0.75);
    assert!(!w.tick(true, 0, false));
    assert_eq!(w.alpha, 0.8125);
}

/// Idle (slots 0 battle, 2 field), walk (4, 7), run (8, 11), the stance
/// switch (24, 27) and an attack (604) with range 0 on the locomotion.
struct Set;
impl Clips for Set {
    fn clip(&self, motion: u16, field: bool) -> Option<Clip> {
        let (slot, length, loop_top) = match (motion, field) {
            (0, false) => (0, 400, 0),
            (0, true) => (2, 300, 0),
            (1, false) => (4, 52, 0),
            (1, true) => (7, 48, 0),
            (2, false) => (8, 36, 0),
            (2, true) => (11, 36, 0),
            (6, false) => (24, 26, 26),
            (6, true) => (27, 40, 40),
            (151, _) => (604, 64, 64),
            (4, _) => (16, 30, 0),
            _ => return None,
        };
        Some(Clip {
            slot,
            length,
            loop_top,
        })
    }
    fn range(&self, slot: usize, kind: u8, _: u32) -> bool {
        kind == 0 && slot < 12
    }
}

#[test]
fn the_first_step_jumps_from_0_to_2_and_a_loop_wraps_to_its_return_frame() {
    let mut c = Ctl::default();
    c.start(1, 0., false, &Set);
    c.advance(false, &Set);
    assert_eq!(c.clock, 2.);
    for _ in 0..49 {
        c.advance(false, &Set);
    }
    assert_eq!(c.clock, 51.);
    let s = c.advance(false, &Set);
    assert!(s.ended && s.stance_check && s.queued.is_none());
    assert_eq!(c.clock, 0.);
}

#[test]
fn a_blend_holds_the_start_frame_until_the_clock_reaches_it() {
    let mut c = Ctl::default();
    c.start(0, 0., false, &Set);
    c.start(151, BLEND, false, &Set);
    assert_eq!(c.clock, 2.);
    let mut weights = Vec::new();
    for _ in 0..5 {
        c.advance(false, &Set);
        weights.push(c.weight().unwrap());
        assert_eq!(c.frame(), 0.);
    }
    assert_eq!(weights, vec![3. / 8., 4. / 8., 5. / 8., 6. / 8., 7. / 8.]);
    c.advance(false, &Set);
    assert_eq!((c.weight(), c.clock), (None, 0.));
    assert_eq!(Ctl::hold(BLEND), 6);
}

#[test]
fn an_attack_ends_into_the_queued_idle_and_keeps_the_battle_stance() {
    let mut c = Ctl::default();
    c.start(151, 0., false, &Set);
    c.queue(0, 0.);
    let mut ticks = 1;
    let step = loop {
        let s = c.advance(false, &Set);
        if s.ended {
            break s;
        }
        ticks += 1;
    };
    assert_eq!(ticks, 63);
    assert_eq!(step.queued, Some(0));
    assert!(!step.stance_check);
    assert_eq!((c.motion, c.clock), (0, 0.));
}

#[test]
fn a_change_to_the_playing_slot_does_nothing_and_walk_to_run_keeps_the_phase() {
    let mut c = Ctl::default();
    c.start(1, 0., false, &Set);
    for _ in 0..10 {
        c.advance(false, &Set);
    }
    let serial = c.serial;
    c.change(1, BLEND, false, &Set);
    assert_eq!(c.serial, serial);
    assert_eq!(c.clock, 11.);
    c.change(2, BLEND, false, &Set);
    // fmod(36 × (11 + 1 + 8) / 52, 36) = 13.85; held through the blend.
    assert!((c.blend_frame - 36. * 20. / 52.).abs() < 1e-4);
    assert_eq!((c.motion, c.clock), (2, 2.));
}

#[test]
fn idle_in_the_other_stance_plays_the_switch_motion_first() {
    let mut c = Ctl::default();
    c.start(0, 0., false, &Set);
    c.change(0, BLEND, true, &Set);
    assert_eq!(c.motion, STANCE_SWITCH);
    assert_eq!(c.clip.unwrap().slot, 27);
    assert_eq!(c.queued().collect::<Vec<_>>(), vec![0]);
    // The switch has no blend and ends into the field idle.
    let mut n = 0;
    while c.motion == STANCE_SWITCH {
        c.advance(true, &Set);
        n += 1;
    }
    assert_eq!(n, 39);
    assert_eq!(c.clip.unwrap().slot, 2);
}

#[test]
fn the_wish_walks_in_and_out_of_a_run() {
    let mut w = Wish::default();
    let speeds: Vec<f32> = (0..8)
        .map(|_| w.smooth([0., 0., 1.], 8., 2., 8., false).1)
        .collect();
    // The first wish fills the history: the run starts at once.
    assert_eq!(speeds[0], 8.);
    // Stopping walks four ticks first; starting walks one.
    let stops: Vec<f32> = (0..6)
        .map(|_| w.smooth([0., 0., 1.], 0., 2., 8., false).1)
        .collect();
    assert_eq!(&stops, &[2., 2., 2., 2., 0., 0.]);
    let starts: Vec<f32> = (0..3)
        .map(|_| w.smooth([0., 0., 1.], 8., 2., 8., false).1)
        .collect();
    assert_eq!(&starts, &[2., 8., 8.]);
}

#[test]
fn follow_states_step_up_past_enter_and_down_inside_exit() {
    assert_eq!(FOLLOW.next(0, 150., Goal::Field), 0);
    assert_eq!(FOLLOW.next(0, 201., Goal::Field), 1);
    assert_eq!(FOLLOW.next(1, 241., Goal::Field), 2);
    assert_eq!(FOLLOW.next(2, 199., Goal::Field), 1);
    assert_eq!(FOLLOW.next(1, 159., Goal::Field), 0);
    // Toward an enemy, standing ends as soon as there is any distance.
    assert_eq!(FOLLOW.next(0, 1., Goal::Target), 1);
    assert_eq!(ground_motion(2., 2., 8.), WALK);
    assert_eq!(ground_motion(8., 2., 8.), RUN);
}

use super::*;
use data::sprite_sequence::{Animation, AnimationGroup, Sprite, SpritePart};

fn synthetic() -> Sequence {
    let animation = Animation {
        flags: data::sprite_sequence::IS_ACTIVE | data::sprite_sequence::LINEAR,
        sprite_group: 0,
        frames: [0, 69],
        translate: [0; 4],
        pivot: [0; 4],
        rotation: [0.; 6],
        scale: [1.; 2],
        scale_x: [1.; 2],
        scale_y: [1.; 2],
        curve: [0.; 4],
        bounce: [0.; 4],
        bounce_count: [0; 2],
        blend: 1,
        color: [0x8080_8080; 2],
    };
    let group = AnimationGroup {
        animations: 0..1,
        play_count: 0,
        loop_frames: [12, 0],
        light_position_x: 0,
        text_position_y: 0,
        text_scale: 0,
        ui_padding: 0,
        text_position_x: 0,
    };
    Sequence {
        sprites: vec![Sprite {
            uv: [0, 0, 10, 10],
            scroll: [0.; 2],
            colors: [0x8080_8080; 4],
        }],
        parts: vec![SpritePart {
            rect: [-14, -14, 14, 14],
            sprite: 0,
        }],
        sprite_groups: std::iter::once(0..1).collect(),
        animations: vec![animation],
        groups: vec![group; 40],
    }
}

#[test]
fn groups_follow_the_lock_state_and_hp_pool() {
    assert_eq!(group_for(false, false), 1);
    assert_eq!(group_for(false, true), 5);
    assert_eq!(group_for(true, false), 23);
    assert_eq!(group_for(true, true), 27);
}

#[test]
fn scale_grows_with_depth_between_one_half_and_one() {
    assert_eq!(scale_for(500), 0.5);
    assert_eq!(scale_for(10_000), 0.5);
    assert!((scale_for(40_000) - 0.8).abs() < 1e-6);
    assert_eq!(scale_for(1_000_000), 1.);
}

#[test]
fn position_truncates_toward_zero_and_distant_points_are_not_drawn() {
    let seq = synthetic();
    let mut lock = LockOn::new(&seq, 27);
    lock.update(&seq, [300.9, 120.9, 800.9]);
    assert_eq!(lock.screen, [300, 120, 800]);
    let Some(Draw::Quads { quads, .. }) = lock.draw(&seq, 2) else {
        panic!("reticle quads")
    };
    // 28 wide at half scale, centred on the truncated position.
    assert!((quads[0].corners[0][0] - (300. - 7.)).abs() < 1e-3);
    lock.update(&seq, [0., 0., 0.5]);
    assert!(lock.draw(&seq, 2).is_none());
    lock.update(&seq, [0., 0., 5_000_000.]);
    assert!(lock.draw(&seq, 2).is_none());
}

#[test]
fn the_reticle_restarts_on_a_new_target_and_vanishes_without_one() {
    let seq = synthetic();
    let mut reticle = Reticle::default();
    let held = |key| {
        Some((
            Held {
                key,
                manual: true,
                primary_pool: true,
                ..Held::default()
            },
            [256., 208., 600.],
        ))
    };
    assert!(reticle.step(&seq, held(1), &|p| p, 3).is_some());
    for _ in 0..30 {
        reticle.step(&seq, held(1), &|p| p, 3);
    }
    let time = reticle.shown.as_ref().unwrap().lock.player.time;
    assert!(time > 12.);
    reticle.step(&seq, held(2), &|p| p, 3);
    assert!(reticle.shown.as_ref().unwrap().lock.player.time < 2.);
    // A release retires the sprite through its outro (the synthetic outro
    // group loops, so it stays).
    reticle.step(&seq, None, &|p| p, 3);
    assert!(reticle.shown.is_none());
    assert_eq!(reticle.outros.len(), 1);
}

#[test]
fn a_flagged_target_adds_the_side_panel_and_the_hide_flag_removes_the_reticle() {
    let seq = synthetic();
    let mut reticle = Reticle::default();
    let held = |flagged, hidden| {
        Some((
            Held {
                key: 7,
                manual: false,
                primary_pool: true,
                flagged,
                hidden,
            },
            [256., 208., 600.],
        ))
    };
    let quads = |draw: Option<Draw>| match draw {
        Some(Draw::Quads { quads, .. }) => quads.len(),
        _ => 0,
    };
    let plain = quads(reticle.step(&seq, held(false, false), &|p| p, 3));
    assert_eq!(plain, 1);
    // The panel is frozen while hidden: it has not even started.
    assert_eq!(reticle.shown.as_ref().unwrap().panel.player.state, 1);
    // Shown, it starts on its first frame and then advances.
    assert_eq!(quads(reticle.step(&seq, held(true, false), &|p| p, 3)), 2);
    assert_eq!(quads(reticle.step(&seq, held(true, false), &|p| p, 3)), 2);
    assert!(reticle.shown.as_ref().unwrap().panel.player.time > 0.);
    let paused = reticle.shown.as_ref().unwrap().panel.player.time;
    assert_eq!(quads(reticle.step(&seq, held(false, false), &|p| p, 3)), 1);
    assert_eq!(reticle.shown.as_ref().unwrap().panel.player.time, paused);
    // The hide flag destroys the reticle, so the animation restarts after.
    reticle.step(&seq, held(false, true), &|p| p, 3);
    assert!(reticle.shown.is_none());
    // The restarted reticle and its panel draw next to the old outro.
    assert_eq!(quads(reticle.step(&seq, held(true, false), &|p| p, 3)), 3);
}

#[test]
fn a_release_plays_the_group_before_and_a_same_class_retarget_does_not() {
    let mut seq = synthetic();
    // Group 26 (manual primary's outro) runs ten frames once.
    let mut short = seq.animations[0];
    short.frames = [0, 9];
    seq.animations.push(short);
    seq.groups[26] = AnimationGroup {
        animations: 1..2,
        play_count: 1,
        loop_frames: [0, 0],
        ..seq.groups[26].clone()
    };
    let mut reticle = Reticle::default();
    let held = |key| {
        Some((
            Held {
                key,
                manual: true,
                primary_pool: true,
                ..Held::default()
            },
            [256., 208., 600.],
        ))
    };
    let quads = |draw: Option<Draw>| match draw {
        Some(Draw::Quads { quads, .. }) => quads.len(),
        _ => 0,
    };
    reticle.step(&seq, held(1), &|p| p, 3);
    // Another target in the same class replaces the sprite at once.
    reticle.step(&seq, held(2), &|p| p, 3);
    assert!(reticle.outros.is_empty());
    // Releasing keeps drawing the outro for its ten frames, then removes it.
    let mut shown = 0;
    while quads(reticle.step(&seq, None, &|p| p, 3)) > 0 {
        shown += 1;
        assert!(shown < 30);
    }
    assert_eq!(shown, 10);
    assert!(reticle.outros.is_empty());
    // A change of class (auto -> manual) overlaps the outro with the new
    // sprite.
    let auto = Some((
        Held {
            key: 3,
            manual: false,
            primary_pool: true,
            ..Held::default()
        },
        [256., 208., 600.],
    ));
    reticle.step(&seq, auto, &|p| p, 3);
    assert_eq!(quads(reticle.step(&seq, held(3), &|p| p, 3)), 2);
}

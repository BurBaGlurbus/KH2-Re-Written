use super::*;
use std::f32::consts::FRAC_PI_2;

fn running(owner: u8, rival: Option<u8>, group: Option<u8>) -> Running {
    let dpd = super::super::cleanup::tests::effect_dpd();
    Running {
        instance: Instance::new(dpd.clone(), 0, ::effect::math::IDENTITY, 0.).unwrap(),
        dpd,
        bind: None,
        rival,
        owner,
        enemy_element: None,
        actor_element: None,
        member_element: None,
        trail: None,
        group,
        sound_id: None,
        own_sound: None,
        spark: 0,
        bullet: None,
        sound: None,
        sound_wait: 0.,
        followed: None,
        tint: [1.; 4],
        life: None,
        styled: None,
        hidden: false,
        camera: None,
        motion: None,
        end: MotionEnd::Stay,
    }
}

/// Steps every element until `frames` game frames have passed, as the
/// tick does, and drops the finished.
fn step(fx: &mut DriveFx, frames: usize) {
    let mut rng = Rng::default();
    for _ in 0..frames {
        for r in &mut fx.running {
            r.instance.frame(&::effect::math::IDENTITY, &mut rng);
        }
        fx.running.retain(|r| !r.instance.finished());
    }
}

#[test]
fn a_map_element_takes_the_scene_tint_and_keeps_its_alpha() {
    let mut c = [1., 1., 1., 0.25];
    map_tint_colour(&mut c, [0x80, 0x40, 0]);
    assert_eq!(c, [1., 0.5, 0., 0.25]);
    map_tint_colour(&mut c, [0xff, 0x80, 0x80]);
    assert_eq!(c, [255. / 128., 1., 1., 0.25]);
}

#[test]
fn the_map_effects_stop_once_at_black_and_restart_once_after() {
    let mut latch = false;
    assert_eq!(map_black_switch(&mut latch, [0x80; 3]), None);
    assert_eq!(map_black_switch(&mut latch, [0, 0, 1]), None);
    assert_eq!(map_black_switch(&mut latch, [0; 3]), Some(true));
    assert_eq!(map_black_switch(&mut latch, [0; 3]), None);
    assert_eq!(map_black_switch(&mut latch, [0, 2, 0]), Some(false));
    assert_eq!(map_black_switch(&mut latch, [0x80; 3]), None);
}

#[test]
fn a_form_s_effects_end_with_it_on_the_sora_who_left_it_only() {
    let mut fx = DriveFx::default();
    fx.running.push(running(forms_final(), None, None));
    fx.running.push(running(forms_final(), Some(1), None));
    fx.running.push(running(0xff, Some(1), None));
    fx.fade_owner(Some(1), forms_final());
    step(&mut fx, 40);
    let left: Vec<_> = fx.running.iter().map(|r| (r.owner, r.rival)).collect();
    assert_eq!(left, [(forms_final(), None), (0xff, Some(1))]);
}

fn forms_final() -> u8 {
    player::forms::FINAL
}

#[test]
fn a_round_s_end_ends_every_sora_s_effects_and_keeps_the_map_s() {
    let mut fx = DriveFx::default();
    fx.running.push(running(forms_final(), None, None));
    fx.running.push(running(forms_final(), Some(1), None));
    fx.running.push(running(0xff, Some(1), None));
    fx.running.push(running(0xfd, None, Some(3)));
    let mut stops = Vec::new();
    assert_eq!(fx.end_fighters(8., &mut stops, None), 3);
    step(&mut fx, 20);
    let left: Vec<_> = fx.running.iter().map(|r| r.group).collect();
    assert_eq!(left, [Some(3)]);
}

#[test]
fn a_door_keeps_the_form_s_bound_effects_and_ends_the_rest() {
    let bound = |owner, rival| {
        let mut r = running(owner, rival, None);
        r.bind = Some(bind(0, [0.; 3]));
        r
    };
    let mut fx = DriveFx::default();
    fx.running.push(bound(forms_final(), None));
    fx.running[0].own_sound = Some(77);
    // Left in the old room, another kit's, and the other Sora's.
    fx.running.push(running(forms_final(), None, None));
    fx.running.push(bound(0xff, None));
    fx.running.push(bound(forms_final(), Some(1)));
    let mut stops = Vec::new();
    assert_eq!(fx.end_fighters(0., &mut stops, Some(forms_final())), 3);
    step(&mut fx, 1);
    assert_eq!(fx.running.len(), 1);
    assert_eq!(fx.running[0].owner, forms_final());
    assert_eq!(fx.held_sounds(), [77]);
    // A round's end does not keep it.
    assert_eq!(fx.end_fighters(8., &mut stops, None), 1);
    assert!(fx.held_sounds().is_empty());
    step(&mut fx, 20);
    assert!(fx.running.is_empty());
}

#[test]
fn the_ceiling_takes_the_oldest_and_the_map_s_last() {
    let mut fx = DriveFx::default();
    fx.running.push(running(1, None, Some(0)));
    for k in 0..super::super::cleanup::MAX_RUNNING + 2 {
        fx.running.push(running((k % 200) as u8, None, None));
    }
    assert_eq!(fx.cap_running(), 3);
    assert_eq!(fx.running.len(), super::super::cleanup::MAX_RUNNING);
    assert_eq!(fx.running[0].group, Some(0));
    assert_eq!(fx.running[1].owner, 3);
}

#[test]
fn a_container_nothing_holds_leaves_the_caches() {
    let mut fx = DriveFx::default();
    let held = super::super::cleanup::tests::effect_dpd();
    fx.dpds.push(held.clone());
    fx.dpds.push(super::super::cleanup::tests::effect_dpd());
    let gone = Arc::as_ptr(&fx.dpds[1]) as usize;
    let kept = Arc::as_ptr(&held) as usize;
    fx.models.insert((gone, 1), None);
    fx.models.insert((kept, 1), None);
    let out = fx.release_unused();
    assert_eq!((out.dpds, out.models), (1, 1));
    assert_eq!(fx.dpds.len(), 1);
    assert!(fx.models.contains_key(&(kept, 1)));
}

#[test]
fn weapon_codes_sit_on_the_tip_the_grip_and_the_middle() {
    // A bone with its x axis along +y: a reach of -78 runs down the blade.
    let bone =
        Mat4::from_rotation_translation(Quat::from_rotation_z(FRAC_PI_2), Vec3::new(1., 2., 3.));
    let at = |code| slot_matrix(bone, -78., code).w_axis.truncate();
    assert!(at(0x4003).distance(Vec3::new(1., -76., 3.)) < 1e-3);
    assert_eq!(at(0x4006), Vec3::new(1., 2., 3.));
    assert!(at(0x4008).distance(Vec3::new(1., -37., 3.)) < 1e-3);
    // The bone's axes are kept.
    assert_eq!(slot_matrix(bone, -78., 0x4003).x_axis, bone.x_axis);
}

fn bind(flags: u32, t: [f32; 3]) -> Bind {
    Bind {
        bone: 0x4000,
        t,
        r: [0.; 3],
        s: [2.; 3],
        flags,
        wait: 0.,
    }
}

fn pose_at(yaw: f32, at: Vec3) -> SoraPose {
    SoraPose {
        root: Mat4::from_rotation_translation(Quat::from_rotation_y(yaw), at),
        bones: None,
        slots: [None, None],
        hand: None,
        motion: (0, Action::Idle),
        body_lift: 85.,
        heal_lift: 105.,
    }
}

#[test]
fn a_bound_element_takes_the_bones_turn_and_flag_4_only_its_place() {
    let pose = pose_at(FRAC_PI_2, Vec3::new(10., 0., 0.));
    let turned = bound_world(&pose, &bind(1, [0., 0., 5.]));
    let kept = bound_world(&pose, &bind(5, [0., 0., 5.]));
    // Both sit at the same place, the element's offset turned with him.
    assert!(Vec3::from_slice(&turned[3][..3]).distance(Vec3::from_slice(&kept[3][..3])) < 1e-3);
    // Flag 4 keeps the element's own axes; plain binding turns them.
    assert_eq!(kept[0][0], 2.);
    assert!(turned[0][0].abs() < 1e-3);
}

#[test]
fn an_element_ends_with_its_motion_as_its_flags_say() {
    let element = |flags, fadeout_frame| object_effect::Element {
        effect_number: 0,
        id: 0,
        group: 0,
        fadeout_frame,
        bone: 0,
        category: 0,
        flags,
        start_wait: 0.,
        sound: -1,
        translation: [0.; 3],
        rotation: [0.; 3],
        scale: [1.; 3],
        bone_pos: Default::default(),
    };
    assert!(matches!(
        MotionEnd::of(&element(0xa1, 0)),
        MotionEnd::Release
    ));
    assert!(matches!(MotionEnd::of(&element(0x61, 8)), MotionEnd::Fade(f) if f == 8.));
    assert!(matches!(MotionEnd::of(&element(0x21, 0)), MotionEnd::Stay));
}

use super::*;

fn input(position: Vec3, forward: Vec3) -> CameraInput {
    CameraInput {
        player_position: position,
        player_forward: forward,
        speed: 8.,
        ..Default::default()
    }
}

fn locked(position: Vec3, forward: Vec3, anchor: Vec3) -> (FollowCamera, CameraInput) {
    let mut step = input(position, forward);
    let camera = FollowCamera::new(OUTDOOR, &step);
    step.lock_target = Some(anchor);
    (camera, step)
}

#[test]
fn lock_looks_between_actors_but_keeps_the_eye_on_the_player_anchor() {
    let (mut camera, step) = locked([0.; 3], [0., 0., 1.], [100., -50., 200.]);
    camera.tick(&step, &|_, _| None);
    // On screen: the radius returns toward the lock radius one unit a frame.
    assert_eq!(camera.radius, 419.);
    for (got, want) in camera.look_at_target.into_iter().zip([30., -134., 60.]) {
        assert!((got - want).abs() < 1e-3);
    }
    assert!(camera.eye_target[0].abs() < 0.001);
    assert!((camera.eye_target[2] + 419.).abs() < 0.001);
    for _ in 0..60 {
        camera.tick(&step, &|_, _| None);
    }
    assert_eq!(camera.radius, 380.);
}

#[test]
fn a_distant_target_far_above_the_player_keeps_the_player_look_anchor() {
    // Head to look point farther than 300 and pointing down: the target is
    // high above, so the look point stays on the player's upper body.
    let (mut camera, step) = locked([0.; 3], [0., 0., 1.], [0., -1500., 100.]);
    camera.tick(&step, &|_, _| None);
    assert_eq!(camera.look_at_target, [0., -170., 0.]);
    // A target far below does not trigger the rule.
    let (mut camera, step) = locked([0.; 3], [0., 0., 1.], [0., 600., 100.]);
    camera.tick(&step, &|_, _| None);
    assert_ne!(camera.look_at_target, [0., -170., 0.]);
}

fn first_person_input(forward: Vec3) -> CameraInput {
    CameraInput {
        first_person_ok: true,
        head_lift: 150.,
        ..input([10., 0., 20.], forward)
    }
}

#[test]
fn the_hub_camera_rides_the_floor_and_select_shows_the_overview() {
    let step = CameraInput {
        first_person_ok: true,
        ..input([0., 0., 0.], [0., 0., 1.])
    };
    let mut camera = FollowCamera::new(ROWS[0], &step);
    camera.enter_area_kind(1);
    // A floor 50 below the player: the look point heads for 100 above
    // the player, min(d, 200) / 200 of the way.
    let floor = |a: Vec3, b: Vec3| {
        (a[1] < 50. && b[1] > 50.).then_some(RayHit {
            point: [a[0], 50., a[2]],
            normal: [0., -1., 0.],
            surface: 0,
        })
    };
    camera.look_at = [0., -100., 0.];
    camera.tick(&step, &floor);
    assert_eq!(camera.look_at, [0., -100., 0.]);
    assert_eq!(camera.eye, [600., -600., 0.]);
    assert_eq!(camera.mode.fov, HUB_FOV);
    camera.look_at = [0., 0., 0.];
    camera.tick(&step, &floor);
    // d = 100: half the way.
    assert_eq!(camera.look_at, [0., -50., 0.]);
    // Select: the overview, then 24 frames before Select works again.
    let select = CameraInput {
        select: true,
        ..step
    };
    camera.tick(&select, &floor);
    assert_eq!(
        (camera.look_at, camera.eye),
        (HUB_OVERVIEW[0], HUB_OVERVIEW[1])
    );
    assert_eq!(camera.mode.fov, HUB_OVERVIEW_FOV);
    assert_eq!(camera.hub_fade(), 1.);
    camera.tick(&select, &floor);
    assert_eq!(camera.look_at, HUB_OVERVIEW[0]);
    for _ in 0..22 {
        camera.tick(&step, &floor);
    }
    camera.tick(&select, &floor);
    assert_eq!(camera.mode.fov, HUB_FOV);
    // Lock-on ends mode 5 for the room.
    let lock = CameraInput {
        lock_target: Some([0., 0., 300.]),
        ..step
    };
    camera.tick(&lock, &floor);
    assert_eq!(camera.special, Special::None);
    assert_eq!(camera.mode, ROWS[0]);
}

#[test]
fn the_race_camera_stays_behind_and_keeps_its_mode_on_lock_on() {
    assert_eq!(area_row(3, false), Some(ROWS[3]));
    let mut step = CameraInput {
        first_person_ok: true,
        ..input([0., 0., 0.], [1., 0., 0.])
    };
    let mut camera = FollowCamera::new(ROWS[3], &step);
    camera.enter_area_kind(3);
    // The facing turns: the yaw follows at once, with no ease.
    step.player_forward = [0., 0., 1.];
    step.turn = 1.;
    step.lock_target = Some([0., 0., 500.]);
    step.zoom_locked = true;
    step.zoom = 1.;
    camera.tick(&step, &|_, _| None);
    assert_eq!(camera.special, Special::Behind);
    assert_eq!(camera.yaw, behind([0., 0., 1.]));
    // The zoom ignores the lock: 600 + 8.
    assert_eq!(camera.radius, 608.);
    assert_eq!(camera.look_at_target, [0., -170., 0.]);
    // R3 resets the radius.
    step.recenter = true;
    camera.tick(&step, &|_, _| None);
    assert_eq!(camera.radius, 600.);
}

#[test]
fn select_enters_first_person_only_where_the_player_may_look_around() {
    let mut step = first_person_input([0., 0., 1.]);
    let mut camera = FollowCamera::new(OUTDOOR, &step);
    step.select = true;
    step.first_person_ok = false;
    camera.tick(&step, &|_, _| None);
    assert!(!camera.first_person);
    step.first_person_ok = true;
    camera.tick(&step, &|_, _| None);
    assert!(camera.first_person);
    assert_eq!(camera.pitch, 0.);
}

#[test]
fn mode_nine_looks_from_above_the_player_and_keeps_the_aim_in_view() {
    let mut step = input([0.; 3], [0., 0., 1.]);
    let mut camera = FollowCamera::new(OUTDOOR, &step);
    // An aim point 300 ahead at the eye's height: straight ahead.
    step.aim = Some([0., -AIM_LIFT, 300.]);
    camera.tick(&step, &|_, _| None);
    assert!(camera.aiming);
    assert_eq!(camera.eye, [0., -AIM_LIFT, 0.]);
    assert!(camera.aim_yaw.abs() < 1e-6 && camera.pitch.abs() < 1e-6);
    assert!((camera.look_at[2] - AIM_REACH).abs() < 1e-3);
    // Turning right stops where the aim point is 10 degrees inside the
    // view's half width.
    step.turn = 1.;
    for _ in 0..200 {
        camera.tick(&step, &|_, _| None);
    }
    let edge = OUTDOOR.fov * 0.5 - AIM_MARGIN;
    assert!((camera.aim_yaw - edge).abs() < 1e-4, "{}", camera.aim_yaw);
    // R3 turns back to the aim point.
    step.turn = 0.;
    step.reset_pitch = true;
    camera.tick(&step, &|_, _| None);
    assert!(camera.aim_yaw.abs() < 1e-6);
    // Without an aim point the field camera returns behind the player.
    step.aim = None;
    step.reset_pitch = false;
    camera.tick(&step, &|_, _| None);
    assert!(!camera.aiming);
}

#[test]
fn first_person_puts_the_eye_target_at_the_head_and_looks_along_the_facing() {
    let mut step = first_person_input([0., 0., 1.]);
    let mut camera = FollowCamera::new(OUTDOOR, &step);
    step.select = true;
    camera.tick(&step, &|_, _| None);
    step.select = false;
    for _ in 0..400 {
        camera.tick(&step, &|_, _| None);
    }
    // The eye settles at the head (the spring rests one unit from its
    // target), the look point 350 ahead of it.
    assert!(camera.first_person);
    for (got, want) in camera.eye.into_iter().zip([10., -150., 20.]) {
        assert!((got - want).abs() < 1.5, "{:?}", camera.eye);
    }
    // The player faces +Z in the camera's space, so the look point is
    // 350 further along it.
    for (got, want) in camera.look_at.into_iter().zip([10., -150., 370.]) {
        assert!((got - want).abs() < 1.5, "{:?}", camera.look_at);
    }
}

#[test]
fn first_person_pitch_follows_the_stick_and_stops_at_seventy_degrees() {
    let mut step = first_person_input([1., 0., 0.]);
    let mut camera = FollowCamera::new(OUTDOOR, &step);
    step.select = true;
    camera.tick(&step, &|_, _| None);
    step.select = false;
    // Stick up (negative) tilts up: positive pitch, the look target rises
    // (negative Y).
    step.look = -1.;
    camera.tick(&step, &|_, _| None);
    assert!((camera.pitch - MANUAL_TURN).abs() < 1e-6);
    assert!(camera.look_at_target[1] < -150.);
    for _ in 0..100 {
        camera.tick(&step, &|_, _| None);
    }
    assert!((camera.pitch - FIRST_PERSON_PITCH_LIMIT).abs() < 1e-6);
    // R3 levels it again.
    step.look = 0.;
    step.reset_pitch = true;
    camera.tick(&step, &|_, _| None);
    assert_eq!(camera.pitch, 0.);
    assert!((camera.look_at_target[1] + 150.).abs() < 1e-3);
}

#[test]
fn first_person_look_point_stops_at_a_wall_and_select_leaves() {
    let mut step = first_person_input([0., 0., 1.]);
    let mut camera = FollowCamera::new(OUTDOOR, &step);
    step.select = true;
    camera.tick(&step, &|_, _| None);
    step.select = false;
    let wall = |_: Vec3, _: Vec3| {
        Some(RayHit {
            point: [10., -150., 100.],
            normal: [0., 0., -1.],
            surface: 0,
        })
    };
    camera.tick(&step, &wall);
    assert_eq!(camera.look_at, [10., -150., 100.]);
    // Select, or a state that forbids it, leaves and puts the follow
    // camera's yaw behind the player.
    step.select = true;
    camera.tick(&step, &|_, _| None);
    assert!(!camera.first_person);
    assert!(wrap(camera.yaw - behind([0., 0., 1.])).abs() < 1e-5);
    let mut camera = FollowCamera::new(OUTDOOR, &step);
    camera.first_person = true;
    step.select = false;
    step.first_person_ok = false;
    camera.tick(&step, &|_, _| None);
    assert!(!camera.first_person);
}

#[test]
fn projection_matches_the_virtual_screen() {
    let camera = FollowCamera::new(OUTDOOR, &input([0.; 3], [0., 0., 1.]));
    // The look-at point is on the optical axis: the layout centre.
    let [x, y, z] = camera.project(camera.look_at);
    assert!((x - 256.).abs() < 1e-2 && (y - 208.).abs() < 1e-2);
    assert!(z > 0.);
    // 1.5 radians span the 512-wide layout: the edge is at tan(0.75).
    let forward = normalize_or(sub(camera.look_at, camera.eye), [0., 0., 1.]);
    let down = normalize_or(
        sub([0., 1., 0.], forward.map(|c| c * forward[1])),
        [0., 1., 0.],
    );
    let right = cross(down, forward);
    let edge = camera.project(
        [0, 1, 2].map(|i| camera.eye[i] + forward[i] * 500. + right[i] * 500. * 0.931_596_3),
    );
    assert!((edge[0] - 512.).abs() < 0.1, "{edge:?}");
    assert!((edge[1] - 208.).abs() < 0.1, "{edge:?}");
    // The depth is clip-space Z: view depth 3 maps to about 1, so the
    // near flag trips below a view depth of about 3.
    let at = |depth: f32| camera.project([0, 1, 2].map(|i| camera.eye[i] + forward[i] * depth));
    assert!((at(3.)[2] - 1.).abs() < 1e-2);
    assert_eq!(
        camera.screen_flags([0, 1, 2].map(|i| camera.eye[i] + forward[i] * 2.5)) & OFF_NEAR,
        OFF_NEAR
    );
    assert_eq!(
        camera.screen_flags([0, 1, 2].map(|i| camera.eye[i] + forward[i] * 3.5)) & OFF_NEAR,
        0
    );
    assert_eq!(camera.screen_flags(camera.look_at), 0);
    assert_eq!(camera.screen_flags([5000., -170., 0.]), OFF_RIGHT);
    assert_eq!(camera.screen_flags([-5000., -170., 0.]), OFF_LEFT);
    assert_eq!(
        camera.screen_flags([0., -170., -2000.]) & OFF_NEAR,
        OFF_NEAR
    );
}

#[test]
fn a_target_beyond_a_side_edge_swings_the_yaw_target_with_a_bias() {
    let (mut camera, step) = locked([0.; 3], [0., 0., 1.], [3000., -100., 0.]);
    let flags = camera.screen_flags([3000., -100., 0.]);
    assert_eq!(flags, OFF_RIGHT);
    let look_before = camera.look_at_target;
    camera.tick(&step, &|_, _| None);
    // Bearing from the old look target to the player, 20 degrees off.
    let bearing = (0. - look_before[0]).atan2(0. - look_before[2]);
    assert!((camera.yaw_target - wrap(bearing - EDGE_YAW)).abs() < 1e-5);
    // The yaw follows by at most 0.1745 a frame.
    assert!((wrap(camera.yaw - camera.yaw_target)).abs() >= 0. && camera.yaw != camera.yaw_target);
}

#[test]
fn a_target_below_the_screen_zooms_in_two_units_a_frame_down_to_the_minimum() {
    // Straight below the optical axis, near the player: off the bottom.
    let (mut camera, step) = locked([0.; 3], [0., 0., 1.], [0., 3000., -300.]);
    assert_eq!(camera.screen_flags([0., 3000., -300.]) & 3, OFF_BOTTOM);
    camera.tick(&step, &|_, _| None);
    assert_eq!(camera.radius, 418.);
    for _ in 0..200 {
        camera.tick(&step, &|_, _| None);
        assert!((OUTDOOR.radius_min..=OUTDOOR.radius_max).contains(&camera.radius));
    }
}

#[test]
fn lock_accepts_manual_turn_zoom_and_recenter() {
    let (mut camera, mut step) = locked([0.; 3], [0., 0., 1.], [0., -50., 300.]);
    step.turn = 1.;
    let yaw = camera.yaw;
    camera.tick(&step, &|_, _| None);
    assert!((camera.yaw - wrap(yaw + MANUAL_TURN)).abs() < 1e-6);
    assert_eq!(camera.yaw_target, camera.yaw);
    step.turn = 0.;
    step.zoom = -1.;
    camera.radius = 420.;
    camera.tick(&step, &|_, _| None);
    assert_eq!(camera.radius, 420. - 1. - MANUAL_ZOOM);
    step.zoom = 0.;
    step.recenter = true;
    camera.tick(&step, &|_, _| None);
    assert_eq!(camera.radius, 380.);
}

#[test]
fn lock_clips_the_eye_from_the_players_upper_body_without_moving_its_target() {
    let wall = [[
        [-1000., -1000., -100.],
        [1000., -1000., -100.],
        [0., 1000., -100.],
    ]];
    let (mut camera, step) = locked([0.; 3], [0., 0., 1.], [0., -50., 400.]);
    camera.tick(&step, &|a, b| triangle_hit(&wall, a, b));
    assert!((camera.eye[2] - (-95.)).abs() < 1e-3);
    // The eye target was clipped from the same point, 5 units off the
    // wall; the post-spring clip never rewrites it.
    assert!((camera.eye_target[2] - (-95.)).abs() < 1e-3);
    camera.eye_target[2] = -300.;
    camera.tick(&step, &|_, _| None);
    assert!((camera.eye_target[2] + 419.).abs() < 1.5);
}

#[test]
fn a_shut_follow_gate_holds_the_lock_cameras_pad_but_not_its_placement() {
    // FUN_140176c70 skips the turn, zoom and recenter while the follow
    // object's gate is shut; the look and eye targets are still placed.
    let (mut camera, mut step) = locked([0.; 3], [0., 0., 1.], [0., -50., 300.]);
    step.follow_closed = true;
    step.turn = 1.;
    step.zoom = -1.;
    step.recenter = true;
    camera.radius = 420.;
    let yaw = camera.yaw;
    camera.tick(&step, &|_, _| None);
    assert!(wrap(camera.yaw - yaw).abs() < 1e-6);
    // Only the on-screen return toward the lock radius moved it.
    assert_eq!(camera.radius, 419.);
    for (got, want) in camera.look_at_target.into_iter().zip([0., -134., 90.]) {
        assert!((got - want).abs() < 1e-3);
    }
    // Open again, the same pad turns and zooms.
    step.follow_closed = false;
    step.recenter = false;
    camera.tick(&step, &|_, _| None);
    assert!(wrap(camera.yaw - (yaw + MANUAL_TURN)).abs() < 1e-6);
    assert_eq!(camera.radius, 419. - 1. - MANUAL_ZOOM);
}

/// A cast that hits half way along any segment not starting at `skip`.
fn hit_unless_from(skip: Vec3) -> impl Fn(Vec3, Vec3) -> Option<RayHit> {
    move |a: Vec3, b: Vec3| {
        let near = (0..3).all(|k| (a[k] - skip[k]).abs() < 1e-3);
        (!near).then(|| {
            let d = sub(a, b);
            let n = normalize_or(d, [0., 0., 1.]);
            RayHit {
                point: [0, 1, 2].map(|k| (a[k] + b[k]) * 0.5),
                normal: n,
                surface: 0,
            }
        })
    }
}

#[test]
fn a_watch_clips_like_the_field_camera_and_a_lock_from_the_upper_body() {
    // FUN_140165700: mode 2 (case 2) clips the eye from the player's upper
    // body (FUN_140176e40); mode 3 (case 3) is mode 0's, from the look point,
    // and the eye target takes the result.
    let feet_up = [0., -LOOK_AT_HEIGHT, 0.];
    let cast = hit_unless_from(feet_up);
    let (mut lock, step) = locked([0.; 3], [0., 0., 1.], [0., -50., 300.]);
    lock.tick(&step, &cast);
    // Every lock cast starts at the upper body: nothing is hit.
    let (mut free, _) = locked([0.; 3], [0., 0., 1.], [0., -50., 300.]);
    free.tick(&step, &|_, _| None);
    assert_eq!((lock.eye, lock.eye_target), (free.eye, free.eye_target));

    let mut watch_step = step;
    watch_step.lock_target = None;
    watch_step.watch_target = Some([0., -50., 300.]);
    let (mut watch, _) = locked([0.; 3], [0., 0., 1.], [0., -50., 300.]);
    let (mut open, _) = locked([0.; 3], [0., 0., 1.], [0., -50., 300.]);
    watch.tick(&watch_step, &cast);
    open.tick(&watch_step, &|_, _| None);
    // The look point to the sprung eye, cut half way and pushed 5 back
    // toward the look point.
    let mid = [0, 1, 2].map(|k| (open.look_at[k] + open.eye[k]) * 0.5);
    let n = normalize_or(sub(open.look_at, open.eye), [0., 0., 1.]);
    for k in 0..3 {
        assert!((watch.eye[k] - (mid[k] + n[k] * COLLISION_OFFSET)).abs() < 1e-3);
    }
    assert_eq!(watch.eye_target, watch.eye);
    assert_ne!(open.eye_target, open.eye);
}

#[test]
fn snapped_camera_sits_behind_and_above() {
    let camera = FollowCamera::new(OUTDOOR, &input([0., 0., 0.], [0., 0., 1.]));
    // Facing +Z puts the eye at -Z, 420 back; Y is down, so above is
    // negative: look-at 170 up, eye 20 + 170^2 * 0.008 up.
    assert!((camera.eye[2] + 420.).abs() < 1e-3);
    assert!(camera.eye[0].abs() < 1e-3);
    assert!((camera.look_at[1] + 170.).abs() < 1e-3);
    assert!((camera.eye[1] + (20. + 170. * 170. * 0.008)).abs() < 1e-2);
    assert!((camera.vertical_fov() - 1.2197).abs() < 1e-3);
}

#[test]
fn wrap_matches_the_executable_branches() {
    use std::f32::consts::PI;
    assert!((wrap(PI + 0.5) - (-PI + 0.5)).abs() < 1e-5);
    assert!((wrap(-PI - 0.5) - (PI - 0.5)).abs() < 1e-5);
    assert_eq!(wrap(0.25), 0.25);
    assert!((approach(3.0, -3.0, 0.1) - 3.1).abs() < 1e-5);
}

#[test]
fn spring_eases_toward_a_still_target() {
    let out = spring([100., 0., 0.], [0., 0., 0.], [0., 0., 0.], 0.035);
    // (1 - 100) * 2.5 * 0.035 = -8.6625 along the offset.
    assert!((out[0] - (100. - 8.6625)).abs() < 1e-3);
    assert_eq!(
        spring([1., 2., 3.], [1., 2., 3.], [0.; 3], 0.5),
        [1., 2., 3.]
    );
}

#[test]
fn a_surface_five_hit_is_recast_at_the_hit_height_toward_the_clipped_end() {
    let second = std::cell::Cell::new(None);
    let cast = |from: Vec3, to: Vec3| {
        if to[1] == -50. {
            Some(RayHit {
                point: [0., -100., -50.],
                normal: [0., 0., 1.],
                surface: 5,
            })
        } else {
            second.set(Some((from, to)));
            Some(RayHit {
                point: [3., -100., -80.],
                normal: [1., 0., 0.],
                surface: 0,
            })
        }
    };
    // Previous target (1, -40, 2) and new end (10, -50, -300).
    let end = clip([1., -40., 2.], [0., -170., 0.], [10., -50., -300.], &cast).unwrap();
    // The re-cast runs from the origin to the end's X and Z at the hit's Y.
    assert_eq!(second.get(), Some(([0., -170., 0.], [10., -100., -300.])));
    // The re-cast point replaces the hit; the first polygon's normal pushes it.
    assert_eq!(end, [3. + 0., -100., -80. + 5.]);
    // Other surfaces use the first hit directly.
    let plain = |_: Vec3, _: Vec3| {
        Some(RayHit {
            point: [0., -10., -50.],
            normal: [0., 0., 1.],
            surface: 3,
        })
    };
    assert_eq!(
        clip([0.; 3], [0.; 3], [0., 0., -300.], &plain),
        Some([0., -10., -45.])
    );
}

fn ball(z: f32, radius: f32) -> Sphere {
    Sphere {
        centre: [0., 0., z],
        radius,
    }
}

#[test]
fn a_segment_enters_a_sphere_at_its_near_surface() {
    let hit = sphere_hit(&[ball(-100., 20.)], [0.; 3], [0., 0., -300.]).unwrap();
    assert!((hit[2] + 80.).abs() < 1e-3 && hit[0].abs() < 1e-3);
    // Off the line by more than the radius, and beyond the end.
    let aside = Sphere {
        centre: [50., 0., -100.],
        radius: 20.,
    };
    assert_eq!(sphere_hit(&[aside], [0.; 3], [0., 0., -300.]), None);
    assert_eq!(
        sphere_hit(&[ball(-400., 20.)], [0.; 3], [0., 0., -300.]),
        None
    );
    // The segment ends inside the sphere: the closest point is past the
    // end, the end is within the radius, and the entry is still found.
    let ending = sphere_hit(&[ball(-310., 20.)], [0.; 3], [0., 0., -300.]).unwrap();
    assert!((ending[2] + 290.).abs() < 1e-3);
    // A zero-length segment never hits.
    assert_eq!(sphere_hit(&[ball(0., 20.)], [0.; 3], [0.; 3]), None);
}

#[test]
fn a_sphere_holding_the_start_stops_the_scan_and_the_nearest_entry_wins() {
    let start = [0.; 3];
    let end = [0., 0., -300.];
    // The first sphere contains the start: the executable never steps past
    // it, so the second sphere is not tested.
    assert_eq!(
        sphere_hit(&[ball(-10., 20.), ball(-100., 20.)], start, end),
        None
    );
    // Each accepted entry shortens the segment the later spheres are
    // tested against, so the nearer entry wins in either list order.
    for order in [
        [ball(-100., 20.), ball(-200., 20.)],
        [ball(-200., 20.), ball(-100., 20.)],
    ] {
        let hit = sphere_hit(&order, start, end).unwrap();
        assert!((hit[2] + 80.).abs() < 1e-3);
    }
    // At most 0x40 spheres are read.
    let mut many = vec![ball(-5000., 1.); MAX_SPHERES];
    many.push(ball(-100., 20.));
    assert_eq!(sphere_hit(&many, start, end), None);
}

#[test]
fn a_sphere_cut_ends_the_clip_with_or_without_a_polygon_behind() {
    let start = [0.; 3];
    let end = [0., 0., -300.];
    let sphere = [ball(-100., 20.)];
    // No polygon: the end sits exactly on the sphere.
    let none = |_: Vec3, _: Vec3| None;
    let cut = clip_with([0.; 3], start, end, &none, &sphere).unwrap();
    assert!((cut[2] + 80.).abs() < 1e-3);
    // A polygon behind the sphere is out of reach of the shortened segment.
    let behind = |from: Vec3, to: Vec3| {
        (to[2] <= -250.).then_some(RayHit {
            point: [from[0], from[1], -250.],
            normal: [0., 0., 1.],
            surface: 0,
        })
    };
    let cut = clip_with([0.; 3], start, end, &behind, &sphere).unwrap();
    assert!((cut[2] + 80.).abs() < 1e-3);
    // A polygon in front of the sphere wins and is pushed off by 5.
    let front = |_: Vec3, _: Vec3| {
        Some(RayHit {
            point: [0., 0., -40.],
            normal: [0., 0., 1.],
            surface: 0,
        })
    };
    let cut = clip_with([0.; 3], start, end, &front, &sphere).unwrap();
    assert_eq!(cut, [0., 0., -35.]);
    // Without spheres the plain clip is unchanged.
    assert_eq!(clip([0.; 3], start, end, &none), None);
}

#[test]
fn the_eye_stops_at_a_dynamic_sphere_behind_the_player() {
    let mut camera = FollowCamera::new(OUTDOOR, &input([0., 0., 0.], [0., 0., 1.]));
    // The follow camera sits behind +Z facing, so a sphere on the way
    // from the look point to the eye target cuts the eye target short.
    let eye_target = camera.eye_target;
    let look = camera.look_at_target;
    let toward = sub(eye_target, look);
    let centre = [0, 1, 2].map(|i| look[i] + toward[i] * 0.5);
    let sphere = [Sphere {
        centre,
        radius: 20.,
    }];
    camera.tick_with(&input([0., 0., 0.], [0., 0., 1.]), &|_, _| None, &sphere);
    let reach = length(sub(camera.eye_target, look));
    assert!(reach < length(toward) * 0.6, "eye target cut at the sphere");
}

#[test]
fn zoom_obeys_the_follow_targets_lock_unless_the_override_is_held() {
    // The radius after one frame; the lock camera also drifts toward its
    // own radius, so a gated zoom must equal no zoom at all.
    let radius = |zoom: f32, locked: bool, held: bool, lock: bool| {
        let mut step = input([0.; 3], [0., 0., 1.]);
        step.zoom = zoom;
        step.zoom_locked = locked;
        step.zoom_override = held;
        if lock {
            step.lock_target = Some([100., -50., 200.]);
        }
        let mut camera = FollowCamera::new(OUTDOOR, &step);
        camera.tick(&step, &|_, _| None);
        camera.radius
    };
    for lock in [false, true] {
        let rest = radius(0., false, false, lock);
        assert_eq!(radius(-1., true, false, lock), rest);
        assert!(radius(-1., true, true, lock) < rest);
        assert!(radius(-1., false, false, lock) < rest);
    }
}

#[test]
fn follow_needs_the_right_stick_idle_and_recenter_beats_a_manual_turn() {
    let mut moving = input([0., 0., 0.], [1., 0., 0.]);
    moving.moved = true;
    moving.magnitude = 1.;
    let yaw_after = |step: &CameraInput| {
        let mut camera = FollowCamera::new(OUTDOOR, &input([0., 0., 0.], [0., 0., 1.]));
        camera.tick(step, &|_, _| None);
        camera.yaw
    };
    let start = FollowCamera::new(OUTDOOR, &input([0., 0., 0.], [0., 0., 1.])).yaw;
    let idle = yaw_after(&moving);
    let mut deflected = moving;
    deflected.right_stick = 0.5;
    assert_ne!(
        idle,
        FollowCamera::new(OUTDOOR, &input([0., 0., 0.], [0., 0., 1.])).yaw
    );
    // Any right-stick deflection, even vertical zoom, stops the swing.
    assert!(wrap(yaw_after(&deflected) - start).abs() < 1e-5);
    let mut zooming = moving;
    zooming.zoom = 0.5;
    assert!(wrap(yaw_after(&zooming) - start).abs() < 1e-5);
    let mut held = moving;
    held.zoom_override = true;
    assert!(wrap(yaw_after(&held) - start).abs() < 1e-5);
    // Recenter and turn together: the recenter wins, so the yaw target is
    // behind the player and the manual turn is not applied.
    let mut both = input([0., 0., 0.], [1., 0., 0.]);
    both.recenter = true;
    both.turn = 1.;
    let mut camera = FollowCamera::new(OUTDOOR, &input([0., 0., 0.], [0., 0., 1.]));
    camera.tick(&both, &|_, _| None);
    assert!((camera.yaw_target - behind([1., 0., 0.])).abs() < 1e-5);
}

#[test]
fn wall_between_look_at_and_eye_pulls_the_eye_in() {
    // A wall at z = -100 across the path behind a player facing +Z.
    let wall = [[
        [-1000., -1000., -100.],
        [1000., -1000., -100.],
        [0., 1000., -100.],
    ]];
    let mut camera = FollowCamera::new(OUTDOOR, &input([0., 0., 0.], [0., 0., 1.]));
    camera.tick(&input([0., 0., 0.], [0., 0., 1.]), &|a, b| {
        triangle_hit(&wall, a, b)
    });
    assert!((camera.eye[2] - (-95.)).abs() < 1e-3);
    assert!(triangle_hit(&wall, [0., 0., 0.], [0., 0., -50.]).is_none());
}

#[test]
fn follow_swings_behind_a_moving_player_and_pauses_when_running_at_it() {
    let mut camera = FollowCamera::new(OUTDOOR, &input([0., 0., 0.], [0., 0., 1.]));
    let mut step = input([0., 0., 0.], [1., 0., 0.]);
    step.moved = true;
    step.magnitude = 1.;
    camera.tick(&step, &|_, _| None);
    // Behind +Z is -pi; behind +X is -pi/2. Full stick, no tilt turns
    // 2 * 1 * 1 * 1 * FOLLOW_SPEED per frame toward it.
    let expected = -std::f32::consts::PI + 2. * FOLLOW_SPEED;
    assert!((camera.yaw - expected).abs() < 1e-5);
    let before = camera.yaw;
    step.stick = [0., 1.];
    camera.tick(&step, &|_, _| None);
    assert_eq!(camera.yaw, before);
}
#[test]
fn the_hang_camera_finds_its_anchor_then_turns_and_zooms_from_it() {
    let mut step = input([0., 0., 0.], [0., 0., 1.]);
    let mut camera = FollowCamera::new(OUTDOOR, &step);
    camera.first_person = true;
    camera.yaw = 0.5;
    camera.radius = 300.;
    camera.enter_hang();
    assert!(!camera.first_person);
    // The first frame: the ray from the player to the hang point hits a
    // ceiling at y = -100; the targets do not move yet.
    step.hang_point = Some([0., -150., 40.]);
    let before = camera.look_at_target;
    let ceiling = |a: Vec3, b: Vec3| {
        (b[1] < -100.).then_some(RayHit {
            point: [a[0], -100., b[2] * 100. / 150.],
            normal: [0., 1., 0.],
            surface: 0,
        })
    };
    camera.tick(&step, &ceiling);
    let anchor = [0., -100., 40. * 100. / 150.];
    assert_eq!(
        camera.special,
        Special::Hang {
            first: false,
            anchor
        }
    );
    assert_eq!(camera.look_at_target, before);
    assert_eq!(camera.yaw_target, behind([0., 0., 1.]));
    assert_eq!((camera.yaw, camera.radius), (0.5, 300.));
    // Then: a turn sets the yaw and its target; the zoom lock holds the
    // zoom even with R2 held; the eye is 220 below the anchor less the
    // curve.
    step.hang_point = None;
    step.turn = 1.;
    step.zoom = 1.;
    step.zoom_locked = true;
    step.zoom_override = true;
    camera.tick(&step, &|_, _| None);
    assert_eq!(camera.yaw, wrap(0.5 + MANUAL_TURN));
    assert_eq!(camera.yaw_target, camera.yaw);
    assert_eq!(camera.radius, 300.);
    assert_eq!(camera.look_at_target, anchor);
    let (s, c) = camera.yaw.sin_cos();
    let target = [
        anchor[0] + 300. * s,
        anchor[1] + HANG_EYE_DROP - 50. * 50. * OUTDOOR.up_curve,
        anchor[2] + 300. * c,
    ];
    assert_eq!(camera.eye_target, target);
    // Unlocked, the zoom moves out by 8.
    step.turn = 0.;
    step.zoom_locked = false;
    camera.tick(&step, &|_, _| None);
    assert_eq!(camera.radius, 308.);
}

#[test]
fn a_hang_eye_that_hits_a_wall_is_pushed_off_30_and_keeps_the_frames_radius() {
    let step = input([0., 0., 0.], [0., 0., 1.]);
    let mut camera = FollowCamera::new(OUTDOOR, &step);
    camera.enter_hang();
    camera.tick(&step, &|_, _| None);
    let Special::Hang { anchor, .. } = camera.special else {
        panic!("{:?}", camera.special);
    };
    assert_eq!(anchor, [0., 0., 0.]);
    // A wall at z = -100 behind the player; zooming out pushes into it.
    let wall = [[
        [-1000., -1000., -100.],
        [1000., -1000., -100.],
        [0., 1000., -100.],
    ]];
    let cast = |a, b| triangle_hit(&wall, a, b);
    let zoom = CameraInput { zoom: 1., ..step };
    let radius = camera.radius;
    camera.tick(&zoom, &cast);
    // The zoom was undone by the hit. The eye target was clipped 30 off
    // the wall; the post-spring clip then puts the eye 5 off it (mode 0's
    // case of FUN_140165700) and the target with it.
    assert_eq!(camera.radius, radius);
    assert!((camera.eye[2] - (-95.)).abs() < 1e-3, "{:?}", camera.eye);
    assert_eq!(camera.eye_target, camera.eye);
    let direct = clip_push(
        [0.; 3],
        [0., 0., 0.],
        [0., 0., -400.],
        &cast,
        &[],
        HANG_PUSH,
    );
    assert_eq!(direct, Some([0., 0., -70.]));
}

#[test]
fn lock_on_keeps_the_hang_camera_and_a_watch_or_the_leave_ends_it() {
    let step = input([0., 0., 0.], [0., 0., 1.]);
    let mut camera = FollowCamera::new(OUTDOOR, &step);
    camera.enter_hang();
    let lock = CameraInput {
        lock_target: Some([0., 0., 300.]),
        ..step
    };
    camera.tick(&lock, &|_, _| None);
    camera.tick(&lock, &|_, _| None);
    assert!(matches!(camera.special, Special::Hang { first: false, .. }));
    camera.leave_hang();
    assert_eq!(camera.special, Special::None);
    camera.enter_hang();
    let watch = CameraInput {
        watch_target: Some([0., 0., 300.]),
        ..step
    };
    camera.tick(&watch, &|_, _| None);
    assert_eq!(camera.special, Special::None);
}

#[test]
fn area_kind_picks_the_table_row() {
    assert_eq!(area_row(0, false), Some(OUTDOOR));
    assert_eq!(area_row(0, true), Some(ROWS[1]));
    assert_eq!(area_row(2, false).map(|m| m.radius_max), Some(633.));
    assert_eq!(area_row(2, true), Some(ROWS[2]));
    assert_eq!(area_row(1, true), Some(OUTDOOR));
    // Mode 8's entry (FUN_140177c40) reloads row 3.
    assert_eq!(area_row(3, true), Some(ROWS[3]));
    assert_eq!(area_row(4, false), None);
    assert_eq!(ROWS[1].fov.to_bits(), 0x3f86_0a92);
}

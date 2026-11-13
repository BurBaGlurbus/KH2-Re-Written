#[test]
fn the_program_name_picks_the_family() {
    assert_eq!(
        super::Program::of(b"rtn_default\0\0"),
        super::Program::default()
    );
    assert_eq!(
        super::Program::of(b"n_ex690_skate_r\0"),
        super::Program::default()
    );
    let sit = super::Program::of(b"rtn_sit\0\0");
    assert!(sit.plain && sit.flags == 1 << 4);
    for name in [&b"rtn_lm\0"[..], b"n_ex740_skate_r\0"] {
        let lm = super::Program::of(name);
        assert!(lm.plain && lm.flags == 1 << 3 | 1 << 5);
    }
}

use super::*;

fn square(looped: bool) -> Route {
    let pts: Vec<[f32; 3]> = vec![
        [0., 0., 0.],
        [100., 0., 0.],
        [100., 0., 100.],
        [0., 0., 100.],
    ];
    let path = WalkPath {
        header: [0, 0, 4, 0, looped as u8, 0, 0, 0],
        points: pts,
    };
    let mut rng = Lcg(1);
    Route::new(&path, true, false, false, &mut rng, Vec3::ZERO).unwrap()
}

#[test]
fn hermite_passes_through_its_points() {
    let r = square(true);
    for (i, p) in r.points.iter().enumerate() {
        assert!(r.at(i as f32).distance(*p) < 1e-3);
    }
    // Closed loop: parameter n returns to point 0.
    assert!(r.at(4. - 1e-4).distance(r.points[0]) < 0.5);
}

#[test]
fn open_path_end_tangents_follow_the_parabola() {
    let r = square(false);
    assert!(r.tangents[0].is_finite() && r.tangents[3].is_finite());
    // The start tangent heads along the first chord's side.
    assert!(r.tangents[0].dot(r.points[1] - r.points[0]) > 0.);
}

#[test]
fn target_points_ahead_along_the_walking_direction() {
    let mut r = square(true);
    r.forward = true;
    r.t = 0.;
    let d = r.target(Vec3::new(0., 0., 0.), 5.).unwrap();
    assert!((d.length() - 1.).abs() < 1e-3, "{d:?}");
    assert!(d.x.abs() > 0.5 || d.z.abs() > 0.5, "{d:?}");
}

#[test]
fn walk_switches_to_turn_on_a_large_heading_error() {
    // A motion whose root travels `travel` per tick.
    let anim = |frames: usize, travel: f32| Anim {
        frames: vec![vec![Vec3::ZERO]; frames],
        bone_frames: Vec::new(),
        loop_start: 0,
        bones: vec![None; frames],
        source: None,
        root: (0..frames)
            .map(|t| Vec3::new(0., 0., t as f32 * travel))
            .collect(),
    };
    let kind = Anims {
        idle: anim(1, 0.),
        walk: Some(anim(4, 1.0)),
        turn: Some(anim(60, 0.)),
        extra: HashMap::new(),
        look_limit: 0.26,
    };
    let mut npc = FieldNpc {
        kind: 0,
        position: Vec3::ZERO,
        yaw: std::f32::consts::PI,
        ctl: Ctl::default(),
        route: Some(square(true)),
        talk: 0,
        reaction: 0,
        serial: 0,
        entity: 0,
        alive: true,
        fade: 1.,
        fade_rate: 0.,
        leaving: false,
        zones: Vec::new(),
        actions: Vec::new(),
        irq: Irq::NONE,
        prev_encounter: false,
        prev_meet: false,
        object: 0,
        partner: None,
        partner_position: Vec3::ZERO,
        partner_active: false,
        look_weight: 0.,
        look_yaw: 0.,
        look_pitch: 0.,
        last_look: None,
        look_frozen: None,
        look_positions: None,
        look_bones: None,
        shown: Shown::default(),
        blend_from: Shown::default(),
        blend_serial: 0,
        path_started: true,
        held: false,
        plain: false,
        keeps_facing: false,
        cooldown: 0.,
        current_zone: None,
        act: Act::Path,
        step: Vec3::ZERO,
        pushed: Vec3::ZERO,
        floor_normal: crate::area::FLOOR_NONE.0,
    };
    // Walking when the route doubles back: the walk's frame carries over
    // into the turn, with no blend.
    npc.ctl.start(MOTION_WALK, 0., true, &kind);
    npc.ctl.clock = 3.;
    npc.tick(&kind, Vec3::new(1e6, 0., 1e6), false, &mut Lcg(3));
    assert_eq!(npc.ctl.motion, MOTION_TURN);
    assert_eq!(npc.ctl.blend, 0.);
    assert_eq!(npc.ctl.clock, 4.);
}

/// R30A's shape: 160 ticks, returning to tick 40.
pub(super) fn gesture() -> Anims {
    let anim = |frames: usize, top: u32| Anim {
        frames: (0..frames)
            .map(|t| vec![Vec3::new(t as f32, 0., 0.)])
            .collect(),
        bone_frames: Vec::new(),
        loop_start: top,
        bones: vec![None; frames],
        source: None,
        root: vec![Vec3::ZERO; frames],
    };
    Anims {
        idle: anim(121, 0),
        walk: None,
        turn: None,
        extra: HashMap::from([(TALK_SLOT, anim(161, 40))]),
        look_limit: 0.26,
    }
}

#[test]
fn a_held_talk_plays_its_whole_motion_and_returns_to_the_return_frame() {
    let anims = gesture();
    let entity = ArdEntity {
        object: 1,
        position: [0.; 3],
        rotation: [0.; 3],
        spawn_type: 0,
        spawn_arg: 0,
        serial: 0,
        arg1: 0,
        arg2: 1,
        talk: 0,
        respawn_delay: 0,
        reaction: 0,
        radius: 0,
        required_count: 0,
        raw: [0; 0x40],
    };
    let mut npc = FieldNpc::spawn(0, &entity, 0, None, Program::default(), &mut Lcg(1));
    let far = Vec3::new(1e6, 0., 1e6);
    let mut seen = Vec::new();
    for _ in 0..170 {
        npc.tick(&anims, far, true, &mut Lcg(3));
        seen.push(npc.frame_positions(&anims)[0].x as u32);
    }
    // FUN_1403c6740: the first step from 0 lands on 2, one key per tick,
    // and at the length the clock wraps to the return frame.
    assert_eq!(&seen[..3], &[2, 3, 4]);
    assert_eq!(seen[157], 159);
    assert_eq!(seen[158], 40);
    assert_eq!(seen[159], 41);
    // Never the end frame's duplicate of the return frame.
    assert!(seen.iter().all(|&f| f < 160));
}

#[test]
fn a_motion_missing_from_the_set_leaves_the_one_playing() {
    let mut anims = gesture();
    anims.extra.clear();
    let mut ctl = Ctl::default();
    ctl.start(MOTION_IDLE, 0., true, &anims);
    ctl.start(TALK_SLOT, 0., true, &anims);
    assert_eq!(ctl.motion, MOTION_IDLE);
}

#[test]
fn root_motion_follows_the_clock_across_the_wrap() {
    let mut anims = gesture();
    let frames = 11;
    anims.walk = Some(Anim {
        frames: vec![vec![Vec3::ZERO]; frames],
        bone_frames: Vec::new(),
        loop_start: 4,
        bones: vec![None; frames],
        source: None,
        root: (0..frames)
            .map(|t| Vec3::new(0., 0., 3. * t as f32))
            .collect(),
    });
    let mut npc = FieldNpc::spawn(
        0,
        &ArdEntity {
            object: 1,
            position: [0.; 3],
            rotation: [0.; 3],
            spawn_type: 0,
            spawn_arg: 0,
            serial: 0,
            arg1: 0,
            arg2: 1,
            talk: 0,
            respawn_delay: 0,
            reaction: 0,
            radius: 0,
            required_count: 0,
            raw: [0; 0x40],
        },
        0,
        None,
        Program::default(),
        &mut Lcg(1),
    );
    npc.yaw = 0.;
    npc.ctl.start(MOTION_WALK, 0., true, &anims);
    // 0 to 2, then 8 single steps to 10, where it wraps to 4.
    for _ in 0..9 {
        npc.advance(&anims);
    }
    // The travel waits in the step for the move (FUN_1403b89a0).
    assert_eq!(npc.ctl.clock, 4.);
    assert!((npc.step.z - 30.).abs() < 1e-4, "{}", npc.step.z);
    npc.advance(&anims);
    assert!((npc.step.z - 33.).abs() < 1e-4, "{}", npc.step.z);
    assert_eq!(npc.position, Vec3::ZERO);
}

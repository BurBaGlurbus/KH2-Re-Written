use super::*;

struct Flat(f32);
impl Floor for Flat {
    fn floor(&self, from: [f32; 3], to: [f32; 3], _: u32) -> Option<[f32; 3]> {
        (from[1] <= self.0 && self.0 <= to[1]).then_some([from[0], self.0, from[2]])
    }
}

#[test]
fn an_m_ex660_spawn_makes_49_members_lifted_over_the_floor() {
    let mut rng = Lcg(1);
    let m = place_m_ex660(&mut rng, [0., 0., 0.], &Flat(0.));
    assert_eq!(m.len(), 49);
    for x in &m {
        assert!((-500.0..=500.0).contains(&x.base[0]), "{:?}", x.base);
        assert!((-464.0..=-364.0).contains(&x.base[1]), "{:?}", x.base);
        assert!(x.phase < 8);
    }
    // Four words a member.
    assert_eq!(
        rng.0,
        Lcg(1).0.wrapping_mul(0x10dcd_u32.wrapping_pow(4 * 49))
    );
}

#[test]
fn the_grid_has_five_by_five_cells_for_thirty() {
    let mut rng = Lcg(7);
    let g = grid(&mut rng, [0., 0., 0.], [1000., 0., 1000.], 30);
    assert_eq!(g.len(), 25);
    assert!(g.iter().all(|p| (-500.0..=500.0).contains(&p[0])));
    assert!(g[0][0] < -300. && g[24][0] > 300.);
}

#[test]
fn an_event_crowd_fills_its_box_and_follows_its_object() {
    let mut rng = Lcg(3);
    let at = [100., -100., 2000.];
    let ms = place_event(
        &mut rng,
        SUB_EVENT[2],
        at,
        [1600., 0., 1000.],
        100,
        &Flat(0.),
    );
    // cols = sqrt(100 / (1000 / 1600)) = 12, rows = 12 * 0.625 = 7.
    assert_eq!(ms.len(), 84);
    assert!(
        ms.iter()
            .all(|m| m.kind == EVENT_KIND && m.state == State::Follow)
    );
    assert!(ms.iter().all(|m| m.position[1] == at[1]));
    let mut m = ms[0];
    event_follow(&mut m, at, 0.);
    assert_eq!(m.position, m.base);
    // A half turn puts the offset on the other side of the object.
    event_follow(&mut m, at, std::f32::consts::PI);
    let o = m.velocity;
    assert!((m.position[0] - (at[0] - o[0])).abs() < 0.01);
    assert!((m.position[2] - (at[2] - o[2])).abs() < 0.01);
}

#[test]
fn the_wave_turns_each_townsperson_once() {
    let mut rng = Lcg(5);
    let mut ms = place_event(
        &mut rng,
        SUB_N_MU060,
        [0., 0., -9000.],
        [1000., 0., 1000.],
        40,
        &Flat(0.),
    );
    let mut z = WAVE_START_Z;
    let mut t = WAVE_FRAMES;
    while t > 0. {
        wave(&mut ms, z);
        z -= WAVE_STEP;
        t -= 1.;
    }
    assert!(ms.iter().all(|m| m.sprite == m.kind.group + 1));
    // Each starts its new group's flip-book at frame 0.
    assert!(ms.iter().all(|m| m.frame == 0));
}

#[test]
fn townspeople_stand_their_kinds_height_over_the_floor() {
    let mut rng = Lcg(11);
    let ms = place_event(
        &mut rng,
        SUB_N_MU060,
        [0., -500., 0.],
        [2000., 0., 2000.],
        60,
        &Flat(0.),
    );
    assert!(!ms.is_empty());
    for m in &ms {
        assert!(N_MU060_KINDS.contains(&m.kind));
        assert_eq!(m.position[1], -m.kind.height);
    }
    assert!(ms.iter().any(|m| m.kind.group == 3) && ms.iter().any(|m| m.kind.group == 0));
    assert_eq!(event_pool(SUB_N_MU060), 6000);
    assert!(is_event_crowd(14) && !is_event_crowd(SUB_M_EX760));
}

#[test]
fn m_ex760_members_keep_to_the_spawns_floor() {
    let mut rng = Lcg(3);
    let m = place_m_ex760(&mut rng, [0., 0., 0.], 2, &Flat(0.));
    assert_eq!(m.len(), 25);
    assert!(m.iter().all(|x| x.group == 2));
    let rare = m.iter().filter(|x| x.kind == M_EX760_RARE).count();
    assert!(rare <= 3);
    // No floor near the spawn's height: none are kept.
    let mut rng = Lcg(3);
    assert!(place_m_ex760(&mut rng, [0., 0., 0.], 0, &Flat(50.)).is_empty());
}

#[test]
fn the_sway_starts_each_phase_45_degrees_on() {
    let mut s = Sway::default();
    s.tick();
    // Phase 2 starts at 90 degrees: all side, up 50.
    assert!((s.offset[2][0] - 100.).abs() < 1e-3);
    assert!((s.offset[2][1] - 50.).abs() < 1e-3);
    assert!(s.offset[2][2].abs() < 1e-3);
    assert!((s.angle[0] - 0.104_719_76).abs() < 1e-6);
}

#[test]
fn an_m_ex660_member_hides_near_the_camera_and_rises_near_sora() {
    let s = Sway::default();
    let mut m = Member::new([0., 0., 0.], M_EX660_KIND);
    m_ex660_step(&mut m, &s, 100., [0.; 3]);
    assert_eq!(m.alpha, 0);
    m_ex660_step(&mut m, &s, 400., [200., 0., 0.]);
    assert_eq!(m.alpha, 0x80);
    assert!((m.position[1] + 500.).abs() < 1e-3);
}

struct Fake {
    visible: bool,
    made: Vec<(u32, [f32; 3], [i32; 2])>,
    allow: bool,
    live: u32,
    signals: Vec<i32>,
    culls: u32,
}
impl Floor for Fake {
    fn floor(&self, from: [f32; 3], _: [f32; 3], _: u32) -> Option<[f32; 3]> {
        Some([from[0], 0., from[2]])
    }
}
impl Host for Fake {
    fn in_view(&self, _: [f32; 3]) -> bool {
        self.visible
    }
    fn spawn(&mut self, enemy: u32, at: [f32; 3], _: f32, args: [i32; 2]) -> bool {
        if self.allow {
            self.made.push((enemy, at, args));
        }
        self.allow
    }
    fn cull_out_of_view(&mut self) {
        self.culls += 1;
    }
    fn live(&self, _: Option<u32>) -> u32 {
        self.live
    }
    fn in_event(&self) -> bool {
        false
    }
    fn sora_can_act(&self) -> bool {
        true
    }
    fn signal(&mut self, s: i32) {
        self.signals.push(s);
    }
}
fn fake(allow: bool) -> Fake {
    Fake {
        visible: false,
        made: Vec::new(),
        allow,
        live: 0,
        signals: Vec::new(),
        culls: 0,
    }
}
fn setup() -> (Vec<Group>, Counts, View, Sora) {
    let mut g = Group::new([0., 0., 0.]);
    g.members = 25;
    let counts = Counts {
        members: 25,
        ..Default::default()
    };
    let view = View::look([0., -200., -1500.], [0., 0., 0.]);
    let sora = Sora {
        at: [0., 0., -300.],
        facing: [0., 0., 1.],
    };
    (vec![g], counts, view, sora)
}

#[test]
fn a_near_member_makes_its_enemy_and_hides_two_frames_on() {
    let (mut groups, mut counts, view, sora) = setup();
    let mut host = fake(true);
    m_ex760_tick(&host, &mut groups, &mut counts, &view, &sora);
    let mut m = Member::new([0., -115.2, 0.], M_EX760_KIND);
    let mut rng = Lcg(1);
    m_ex760_step(
        &mut host,
        &mut m,
        &mut groups,
        &mut counts,
        &view,
        &sora,
        &mut rng,
    );
    assert_eq!(m.state, State::Chase);
    assert_eq!(host.made.len(), 1);
    assert!((host.made[0].1[1] - 0.).abs() < 1e-3, "on the floor");
    m_ex760_step(
        &mut host,
        &mut m,
        &mut groups,
        &mut counts,
        &view,
        &sora,
        &mut rng,
    );
    assert_eq!(m.alpha, 0x80);
    m_ex760_step(
        &mut host,
        &mut m,
        &mut groups,
        &mut counts,
        &view,
        &sora,
        &mut rng,
    );
    assert_eq!(m.alpha, 0);
}

#[test]
fn with_no_enemy_made_a_near_member_scatters_then_runs_back() {
    let (mut groups, mut counts, view, mut sora) = setup();
    let mut host = fake(false);
    m_ex760_tick(&host, &mut groups, &mut counts, &view, &sora);
    let mut m = Member::new([0., -115.2, 0.], M_EX760_KIND);
    let mut rng = Lcg(1);
    m_ex760_step(
        &mut host,
        &mut m,
        &mut groups,
        &mut counts,
        &view,
        &sora,
        &mut rng,
    );
    assert_eq!(m.state, State::Scatter);
    assert_eq!(host.culls, 1);
    for _ in 0..13 {
        m_ex760_step(
            &mut host,
            &mut m,
            &mut groups,
            &mut counts,
            &view,
            &sora,
            &mut rng,
        );
    }
    assert_eq!(m.state, State::Chase);
    // Away from Sora, past 860, it comes back at its place 360 out.
    sora.at = [0., 0., -5000.];
    for _ in 0..3 {
        m_ex760_step(
            &mut host,
            &mut m,
            &mut groups,
            &mut counts,
            &view,
            &sora,
            &mut rng,
        );
    }
    assert_eq!(m.alpha, 0x80);
    for _ in 0..12 {
        m_ex760_step(
            &mut host,
            &mut m,
            &mut groups,
            &mut counts,
            &view,
            &sora,
            &mut rng,
        );
    }
    assert_eq!(m.state, State::Idle);
    assert!(length(sub(m.position, m.base)) < 1.);
}

#[test]
fn the_crowd_gives_up_members_past_the_thousand() {
    let (mut groups, mut counts, view, sora) = setup();
    groups.push(Group {
        members: 25,
        ..Group::new([0., 0., 5000.])
    });
    counts.members = 50;
    counts.killed = 960;
    let host = fake(false);
    m_ex760_tick(&host, &mut groups, &mut counts, &view, &sora);
    // 40 remain: 10 are taken from the farther group.
    assert_eq!(counts.members, 40);
    assert_eq!((groups[1].take, groups[1].members), (10, 15));
    assert_eq!(groups[0].take, 0);
}

#[test]
fn the_last_fallen_raises_signal_0x9d() {
    let mut host = fake(false);
    let mut members = vec![Member::new([0., -400., 0.], M_EX660_KIND); 2];
    let mut counts = Counts {
        members: 2,
        charge: true,
        ..Default::default()
    };
    counts.near = vec![(1, false, 4.), (0, false, 9.)];
    m_ex660_fallen(&mut host, &mut members, &mut counts, [0.; 3]);
    assert_eq!(members[1].state, State::Dive);
    assert_eq!(members[1].count, 10);
    assert!(host.signals.is_empty());
    m_ex660_fallen(&mut host, &mut members, &mut counts, [0.; 3]);
    assert_eq!(members[0].state, State::Dive);
    assert_eq!(host.signals, vec![0x9d]);
}

#[test]
fn the_view_round_trips_its_points() {
    let v = View::look([100., -200., -1500.], [0., 0., 0.]);
    let p = [30., -40., 50.];
    let c = v.to_camera(p);
    let q = v.from_camera(c);
    assert!(length(sub(p, q)) < 1e-2);
    assert!(v.to_camera([0., 0., 0.])[2] > 0.);
}

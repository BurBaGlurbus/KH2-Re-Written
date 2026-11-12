use super::*;

struct Flat;
impl World for Flat {
    fn floor(&self, _: f32, _: f32, top: f32) -> Option<f32> {
        (top >= 0.).then_some(0.)
    }
    fn resolve_walls(&self, p: [f32; 2], _: f32, _: f32, _: f32) -> [f32; 2] {
        p
    }
}

fn sstm() -> Sstm {
    let mut record = [0u8; 0x48];
    let set =
        |r: &mut [u8; 0x48], at: usize, v: f32| r[at..at + 4].copy_from_slice(&v.to_le_bytes());
    set(&mut record, 0x14, 16.);
    set(&mut record, 0x18, 0.8);
    set(&mut record, 0x1c, 0.1);
    set(&mut record, 0x20, 0.8);
    set(&mut record, 0x24, 24.);
    set(&mut record, 0x28, 40.);
    set(&mut record, 0x2c, 8.);
    set(&mut record, 0x30, 200.);
    set(&mut record, 0x34, 200.);
    set(&mut record, 0x38, 0.048);
    Sstm::read(&record).unwrap()
}

fn hit(reaction: u8, dir: [f32; 2], high: bool) -> Hit {
    Hit {
        reaction,
        original: reaction,
        direction: dir,
        high,
        knockback: [0x7fff, 0],
    }
}

const ALL: fn(u16) -> bool = |_| true;

#[test]
fn a_flinch_picks_front_or_back_and_high_or_low() {
    let s = sstm();
    // The member faces +z; a hit travelling toward -z comes from the
    // front.
    let motions = |dir: [f32; 2], high: bool| {
        start(&hit(3, dir, high), &s, [0., 1.], 0., false, &ALL)
            .reaction
            .unwrap()
            .motion
    };
    assert_eq!(motions([0., -1.], true), 10);
    assert_eq!(motions([0., -1.], false), 11);
    assert_eq!(motions([0., 1.], true), 12);
    assert_eq!(motions([0., 1.], false), 13);
}

#[test]
fn a_missing_flinch_motion_falls_back_to_its_partner() {
    let s = sstm();
    let has = |m: u16| m != 10;
    let r = start(&hit(3, [0., -1.], true), &s, [0., 1.], 0., false, &has);
    assert_eq!(r.reaction.unwrap().motion, 11);
}

#[test]
fn class_two_flinches_without_a_slide_and_class_three_slides() {
    let s = sstm();
    let two = start(&hit(2, [0., -1.], true), &s, [0., 1.], 0., false, &ALL);
    assert!(two.reaction.unwrap().knock.is_none());
    let three = start(&hit(3, [0., -1.], true), &s, [0., 1.], 0., false, &ALL);
    assert!(three.reaction.unwrap().knock.is_some());
    let one = start(&hit(1, [0., -1.], true), &s, [0., 1.], 0., false, &ALL);
    assert!(one.reaction.is_none() && one.slide.is_some());
}

#[test]
fn a_blow_faces_the_attacker_and_flies_then_lands_on_the_next_motion() {
    let s = sstm();
    let h = Hit {
        reaction: 4,
        original: 4,
        direction: [0., -1.],
        high: true,
        knockback: [20, 2],
    };
    let started = start(&h, &s, [0., 1.], 0., false, &ALL);
    let mut r = started.reaction.unwrap();
    assert_eq!((r.phase, r.motion), (Phase::Blow, 16));
    // A front hit faces the negated hit direction: toward the attacker.
    assert!(started.yaw.unwrap().abs() < 1e-5);
    let env = Env {
        world: &Flat,
        body: Body {
            radius: 20.,
            height: 100.,
            step: 40.,
        },
        length: &|_| Some(60),
        actionable: &|_| Some(30),
    };
    let mut pos = [0., 0., 0.];
    let mut peak: f32 = 0.;
    for _ in 0..200 {
        let (p, _) = r.step(pos, &env);
        pos = p;
        peak = peak.max(pos[1]);
        if r.phase == Phase::Land {
            break;
        }
    }
    assert_eq!((r.phase, r.motion), (Phase::Land, 17));
    assert!(peak > 5.);
    assert!(pos[1].abs() < 1e-3);
    // The back blow lands on 19.
    let back = start(
        &Hit {
            direction: [0., 1.],
            ..h
        },
        &s,
        [0., 1.],
        0.,
        false,
        &ALL,
    );
    assert_eq!(back.reaction.unwrap().motion, 18);
}

#[test]
fn an_air_flinch_hops_falls_and_lands_on_the_land_motion() {
    let s = sstm();
    let started = start(&hit(3, [0., -1.], true), &s, [0., 1.], 100., true, &ALL);
    let mut r = started.reaction.unwrap();
    assert_eq!((r.phase, r.motion), (Phase::Air, 14));
    // Turned to the attacker.
    assert!(started.yaw.is_some());
    let env = Env {
        world: &Flat,
        body: Body {
            radius: 20.,
            height: 100.,
            step: 40.,
        },
        length: &|_| Some(40),
        actionable: &|_| Some(20),
    };
    let mut pos = [0., 100., 0.];
    for _ in 0..300 {
        pos = r.step(pos, &env).0;
        if r.phase == Phase::Land {
            break;
        }
    }
    assert_eq!((r.phase, r.motion), (Phase::Land, 5));
    assert!(pos[1].abs() < 1e-3);
    // Without a land motion the reaction simply ends.
    let mut r = start(&hit(3, [0., -1.], true), &s, [0., 1.], 100., true, &ALL)
        .reaction
        .unwrap();
    let env = Env {
        length: &|m| (m != 5).then_some(40),
        ..env
    };
    let mut pos = [0., 100., 0.];
    let mut done = false;
    for _ in 0..300 {
        let (p, d) = r.step(pos, &env);
        pos = p;
        if d {
            done = true;
            break;
        }
    }
    assert!(done);
}

#[test]
fn a_flinch_ends_at_the_actionable_tick() {
    let s = sstm();
    let mut r = start(&hit(3, [0., -1.], true), &s, [0., 1.], 0., false, &ALL)
        .reaction
        .unwrap();
    let env = Env {
        world: &Flat,
        body: Body {
            radius: 20.,
            height: 100.,
            step: 40.,
        },
        length: &|_| Some(70),
        actionable: &|_| Some(58),
    };
    let mut pos = [0.; 3];
    let mut done_at = None;
    for t in 1..=70 {
        let (p, done) = r.step(pos, &env);
        pos = p;
        if done && done_at.is_none() {
            done_at = Some(t);
        }
    }
    assert_eq!(done_at, Some(58));
    // The slide carries the member along the hit (toward -z).
    assert!(pos[2] < -30.);
}

#[test]
fn the_guard_recoil_slides_away_from_the_attacker() {
    let s = sstm();
    let r = guard_recoil([1., 0.], &s, &ALL).unwrap();
    assert_eq!((r.phase, r.motion), (Phase::Bounce, motion::GUARD_RECOIL));
    assert!(guard_recoil([1., 0.], &s, &|_| false).is_none());
}

#[test]
fn the_bounce_slides_back_along_the_members_own_facing() {
    let s = sstm();
    let r = bounce([0., 1.], false, &s, &ALL).unwrap();
    assert_eq!((r.phase, r.motion), (Phase::Bounce, 41));
    let mut r = r;
    let env = Env {
        world: &Flat,
        body: Body {
            radius: 20.,
            height: 100.,
            step: 40.,
        },
        length: &|_| Some(60),
        actionable: &|_| Some(40),
    };
    let mut pos = [0.; 3];
    for _ in 0..40 {
        pos = r.step(pos, &env).0;
    }
    // Strength 50 x 0.1: about 41 units.
    assert!((pos[2] + slide_distance(50.)).abs() < 1e-3);
    assert!((slide_distance(50.) - 41.).abs() < 1.5);
    // No bounce in the air.
    assert!(bounce([0., 1.], true, &s, &ALL).is_none());
}

#[test]
fn the_ko_timer_counts_down_eight_times_faster_outside_battle() {
    let rates = Rates {
        revive_keep: 0.5,
        revive_hp: 0.5,
        ko_speed: 8.,
    };
    let ticks = |battle: bool| (3600. / rates.countdown(battle)).ceil() as u32;
    assert_eq!(ticks(true), 3600);
    assert_eq!(ticks(false), 450);
}

#[test]
fn a_revive_keeps_a_quarter_of_the_maximum_hp_without_hyper_healing() {
    let rates = Rates {
        revive_keep: 0.5,
        revive_hp: 0.5,
        ko_speed: 8.,
    };
    let amount = rates.timer_heal(80);
    assert_eq!(amount, 40);
    assert_eq!(rates.revive_heal(amount, false), 20);
    assert_eq!(rates.revive_heal(amount, true), 40);
}

#[test]
fn rates_read_from_the_sstm_record() {
    let mut record = vec![0u8; 0x60];
    for (at, v) in [(0x54, 0.5f32), (0x58, 0.5), (0x5c, 8.)] {
        record[at..at + 4].copy_from_slice(&v.to_le_bytes());
    }
    let rates = Rates::read(&record).unwrap();
    assert_eq!(
        (rates.revive_keep, rates.revive_hp, rates.ko_speed),
        (0.5, 0.5, 8.)
    );
    assert!(Rates::read(&record[..0x58]).is_none());
}

#[test]
fn damage_motions_suspend_acts_and_others_do_not() {
    assert!(motion::suspends_acts(10) && motion::suspends_acts(39));
    assert!(motion::suspends_acts(140) && motion::suspends_acts(150));
    assert!(!motion::suspends_acts(40) && !motion::suspends_acts(54));
    assert!(!motion::suspends_acts(192));
}

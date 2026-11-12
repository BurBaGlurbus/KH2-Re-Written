use super::*;

fn run(
    spell: Spell,
    release: u32,
    ticks: u32,
    effect: &dyn Fn(u64) -> Option<FxLive>,
    target: Option<Vec3>,
) -> Vec<Output> {
    let ground = |p: Vec3, _: f32| Some([p[0], 0., p[2]]);
    let bg = |_: Vec3, _: f32| false;
    let ctx = Context {
        caster: [0.; 3],
        facing: [0., 1.],
        centre: [0., 85., 0.],
        target,
        effect,
        ground: &ground,
        bg_hit: &bg,
        over: false,
        same: true,
        suspended: false,
        reflected: false,
    };
    let mut c = Cast::new(spell, 1, 0, 0x100, release);
    (0..ticks).map(|_| c.tick(&ctx)).collect()
}

fn none(_: u64) -> Option<FxLive> {
    None
}

#[test]
fn fire_spends_ten_at_the_release_and_starts_the_ring_four_ticks_later() {
    let out = run(Spell::Fire, 26, 40, &none, None);
    let spent: Vec<usize> = (0..40).filter(|&i| out[i].spend.is_some()).collect();
    assert_eq!(spent, vec![26]);
    let rings: Vec<usize> = (0..40)
        .filter(|&i| {
            out[i]
                .fx
                .iter()
                .any(|f| matches!(f, Fx::Start { id: 1, .. }))
        })
        .collect();
    assert_eq!(rings, vec![30]);
    // The ring's volume starts with the ring and is the 220 x 70 one.
    let v = &out[30].volumes[0];
    assert_eq!((v.atkp, v.radius, v.height), (1163, 220., 70.));
}

#[test]
fn fires_volume_follows_the_ring_for_sixty_ticks() {
    let alive = |k: u64| {
        (k == 0x101).then_some(FxLive {
            alive: true,
            pos: [10., 20., 30.],
            tracked: true,
        })
    };
    let out = run(Spell::Fire, 26, 130, &alive, None);
    let n = out.iter().filter(|o| !o.volumes.is_empty()).count();
    assert_eq!(n, 60);
    assert_eq!(out[31].volumes[0].centre, [10., 20., 30.]);
}

#[test]
fn thunder_strikes_the_target_ten_ticks_after_the_release_for_twenty() {
    let out = run(Spell::Thunder, 26, 70, &none, Some([0., 40., 400.]));
    let strike: Vec<usize> = (0..70).filter(|&i| out[i].spend.is_some()).collect();
    assert_eq!(strike, vec![36]);
    let live: Vec<usize> = (0..70).filter(|&i| !out[i].volumes.is_empty()).collect();
    assert_eq!(live.first(), Some(&36));
    assert_eq!(live.len(), 20);
    // Floor within 160 below: the ground strike (element 8).
    assert!(
        out[36]
            .fx
            .iter()
            .any(|f| matches!(f, Fx::Start { id: 8, .. }))
    );
    assert_eq!(out[36].volumes.len(), 2);
    assert_eq!(out[36].volumes[1].centre, [0., 360., 400.]);
}

#[test]
fn thunder_in_the_air_uses_the_air_element() {
    let out = run(Spell::Thunder, 26, 40, &none, Some([0., 500., 400.]));
    assert!(
        out[36]
            .fx
            .iter()
            .any(|f| matches!(f, Fx::Start { id: 9, .. }))
    );
}

#[test]
fn thunder_without_a_target_falls_300_ahead() {
    let out = run(Spell::Thunder, 26, 40, &none, None);
    assert_eq!(out[36].volumes[0].centre, [0., 0., 300.]);
}

#[test]
fn blizzards_shot_flies_straight_at_sixty_a_tick_and_ends_after_thirty_eight() {
    let alive = |k: u64| match k {
        0x100 => Some(FxLive {
            alive: true,
            pos: [0., 90., 20.],
            tracked: true,
        }),
        0x101 => Some(FxLive {
            alive: true,
            pos: [0., 90., 20.],
            tracked: true,
        }),
        _ => None,
    };
    let out = run(Spell::Blizzard, 20, 80, &alive, None);
    let first = (0..80).find(|&i| !out[i].volumes.is_empty()).unwrap();
    assert_eq!(first, 21);
    let v0 = out[first].volumes[0];
    let v1 = out[first + 1].volumes[0];
    assert_eq!(v0.centre, [0., 90., 20.]);
    assert_eq!(v1.centre, [0., 90., 80.]);
    assert_eq!(v0.radius, 80.);
    // Fade begins at the thirtieth move, the attack goes eight ticks later.
    let last = (0..80).rev().find(|&i| !out[i].volumes.is_empty()).unwrap();
    assert_eq!(last - first, 30 + 8 - 1);
    assert!(out[first + 30].fx.iter().any(|f| matches!(f, Fx::Fade(..))));
}

#[test]
fn tornado_spends_ten_at_the_start_and_its_attack_lives_in_the_range() {
    let ground = |_: Vec3, _: f32| None;
    let bg = |_: Vec3, _: f32| false;
    let mut c = Cast::new(Spell::Tornado, 2, 0, 0x100, 0).with_range(Some((50, 380)));
    let mut spent = Vec::new();
    let mut live = Vec::new();
    for t in 0..420u32 {
        let ctx = Context {
            caster: [0., 40., 0.],
            facing: [0., 1.],
            centre: [0.; 3],
            target: None,
            effect: &none,
            ground: &ground,
            bg_hit: &bg,
            over: t >= 400,
            same: true,
            suspended: false,
            reflected: false,
        };
        let o = c.tick(&ctx);
        if o.spend.is_some() {
            spent.push(t);
        }
        if let Some(v) = o.volumes.first() {
            live.push((t, v.atkp, v.centre[1], v.radius));
        }
    }
    assert_eq!(spent, vec![0]);
    assert_eq!(live.first(), Some(&(50, 1188, 140., 200.)));
    assert_eq!(live.last().map(|l| l.0), Some(380));
    assert!(c.finished());
}

#[test]
fn cure_spends_everything_and_heals_the_chosen_member_at_the_release() {
    let mut c = Cast::new(Spell::Cure, 1, 2, 0x100, 26);
    let ground = |_: Vec3, _: f32| None;
    let bg = |_: Vec3, _: f32| false;
    let ctx = Context {
        caster: [0.; 3],
        facing: [0., 1.],
        centre: [0.; 3],
        target: None,
        effect: &none,
        ground: &ground,
        bg_hit: &bg,
        over: false,
        same: true,
        suspended: false,
        reflected: false,
    };
    let mut healed = Vec::new();
    for t in 0..30 {
        let o = c.tick(&ctx);
        if !o.strikes.is_empty() {
            healed.push((t, o.strikes[0], o.spend));
        }
    }
    assert_eq!(
        healed,
        vec![(
            26,
            Strike {
                atkp: 1525,
                sub: 0,
                party: 2
            },
            Some(255)
        )]
    );
    assert!(c.finished());
}

/// Runs a cast with per-tick control of the motion, the pause and the
/// reflect flags: `flags(t)` is (same, suspended, reflected).
fn run_flags(
    spell: Spell,
    release: u32,
    ticks: u32,
    effect: &dyn Fn(u64) -> Option<FxLive>,
    flags: &dyn Fn(u32) -> (bool, bool, bool),
) -> (Cast, Vec<Output>) {
    let ground = |p: Vec3, _: f32| Some([p[0], 0., p[2]]);
    let bg = |_: Vec3, _: f32| false;
    let mut c = Cast::new(spell, 1, 0, 0x100, release);
    let mut out = Vec::new();
    // The room stops ticking an act once it has finished.
    for t in 0..ticks {
        let (same, suspended, reflected) = flags(t);
        let ctx = Context {
            caster: [0.; 3],
            facing: [0., 1.],
            centre: [0., 85., 0.],
            target: Some([0., 40., 400.]),
            effect,
            ground: &ground,
            bg_hit: &bg,
            over: false,
            same,
            suspended,
            reflected,
        };
        out.push(c.tick(&ctx));
        if c.finished() {
            break;
        }
    }
    (c, out)
}

fn spent(out: &[Output]) -> Vec<usize> {
    (0..out.len()).filter(|&i| out[i].spend.is_some()).collect()
}

#[test]
fn a_hit_before_the_release_ends_the_act_with_nothing_spent_or_started() {
    for spell in [Spell::Fire, Spell::Thunder, Spell::Blizzard, Spell::Cure] {
        // The member is struck at tick 10 and no longer plays the cast.
        let (c, out) = run_flags(spell, 26, 60, &none, &|t| (t < 10, false, false));
        assert!(c.finished(), "{spell:?}");
        assert!(spent(&out).is_empty(), "{spell:?}");
        assert!(
            out.iter()
                .all(|o| o.fx.is_empty() && o.volumes.is_empty() && o.strikes.is_empty()),
            "{spell:?}"
        );
    }
}

#[test]
fn a_hit_in_the_four_tick_wait_after_fires_release_spends_the_mp_but_starts_no_ring() {
    let (c, out) = run_flags(Spell::Fire, 26, 60, &none, &|t| (t < 28, false, false));
    assert_eq!(spent(&out), vec![26]);
    assert!(c.finished());
    let rings = out
        .iter()
        .filter(|o| o.fx.iter().any(|f| matches!(f, Fx::Start { id: 1, .. })))
        .count();
    assert_eq!(rings, 0);
    assert!(out.iter().all(|o| o.volumes.is_empty()));
}

#[test]
fn a_hit_in_thunders_ten_tick_wait_spends_nothing_and_strikes_nowhere() {
    let (c, out) = run_flags(Spell::Thunder, 26, 60, &none, &|t| (t < 30, false, false));
    assert!(c.finished());
    assert!(spent(&out).is_empty());
    assert!(out.iter().all(|o| o.volumes.is_empty()));
    // The cast effect started at the release stays: it is the element's
    // own.
    assert!(
        out[26]
            .fx
            .iter()
            .any(|f| matches!(f, Fx::Start { id: 7, .. }))
    );
}

#[test]
fn a_hit_after_the_ring_started_only_pauses_the_act_and_keeps_its_attack_in_place() {
    let alive = |k: u64| {
        (k == 0x101).then_some(FxLive {
            alive: true,
            pos: [10., 20., 30.],
            tracked: true,
        })
    };
    // Struck at tick 40 for 50 ticks (the damage motion), then free.
    let flags = |t: u32| (t < 40, (40..90).contains(&t), false);
    let (_, out) = run_flags(Spell::Fire, 26, 200, &alive, &flags);
    // The volume is there on every tick of the pause, motionless.
    for o in &out[40..90] {
        assert_eq!(o.volumes.len(), 1);
        assert_eq!(o.volumes[0].centre, [10., 20., 30.]);
        assert_eq!(o.volumes[0].previous, Some([10., 20., 30.]));
    }
    // The 60-tick follow resumes afterwards: ticks of the ring that ran
    // before the pause plus those after make 60.
    let live = out.iter().filter(|o| !o.volumes.is_empty()).count();
    assert_eq!(live, 60 + 50);
}

#[test]
fn blizzards_shot_flies_on_while_the_act_is_paused() {
    let alive = |k: u64| match k {
        0x100 | 0x101 => Some(FxLive {
            alive: true,
            pos: [0., 90., 20.],
            tracked: true,
        }),
        _ => None,
    };
    let (_, steady) = run_flags(Spell::Blizzard, 20, 60, &alive, &|_| (true, false, false));
    // Struck right after the release: the act already ended, the shot
    // thread is untouched.
    let (_, hit) = run_flags(Spell::Blizzard, 20, 60, &alive, &|t| {
        (t < 23, t >= 23, false)
    });
    let positions = |o: &[Output]| {
        o.iter()
            .map(|o| o.volumes.first().map(|v| v.centre))
            .collect::<Vec<_>>()
    };
    assert_eq!(steady.len(), hit.len());
    assert_eq!(positions(&steady)[22..40], positions(&hit)[22..40]);
}

#[test]
fn a_reflected_shot_ends_and_no_second_shot_is_made() {
    let alive = |k: u64| match k {
        0x100 | 0x101 => Some(FxLive {
            alive: true,
            pos: [0., 90., 20.],
            tracked: true,
        }),
        _ => None,
    };
    let (c, out) = run_flags(Spell::Blizzard, 20, 80, &alive, &|t| (true, false, t >= 30));
    assert!(c.finished());
    // The shot is killed with its effect and flies no further.
    assert_eq!(out.len(), 31);
    assert!(out[30].volumes.is_empty());
    assert!(out[29].volumes.len() == 1);
    assert!(out[30].fx.iter().any(|f| matches!(f, Fx::Kill(0x101))));
    // Exactly one attack object ever existed.
    let keys: std::collections::BTreeSet<u64> = out
        .iter()
        .flat_map(|o| o.volumes.iter().map(|v| v.key))
        .collect();
    assert_eq!(keys.len(), 1);
}

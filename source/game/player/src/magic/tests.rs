use super::*;

fn rec(t: u8, level: u8) -> Record {
    Record {
        magic_type: t,
        level,
        world: 0,
        file: String::new(),
        item: 0x15 + t as u16,
        command: 0x31 + level as u16,
        ground: (56, 8),
        finisher: (57, 8),
        air: (58, 8),
        voice: 7,
        voice_finisher: 11,
        voice_self: -1,
    }
}

fn row(vals: &[(usize, f32)]) -> Row {
    let mut w = [0u32; 31];
    for &(i, v) in vals {
        w[i] = v.to_bits();
    }
    Row(w)
}

fn flat_ctx<'a>(
    party: &'a [Vec3],
    ground: &'a dyn Fn(Vec3, f32) -> Option<Vec3>,
    bg: &'a dyn Fn(Vec3, f32) -> bool,
) -> Context<'a> {
    Context {
        dt: 1.,
        caster: [0., 0., 0.],
        facing: [0., 1.],
        caster_centre: [0., 70., 0.],
        body_centre: [0., 85., 0.],
        airborne: false,
        casting: true,
        target: None,
        party,
        ground,
        bg_hit: bg,
        barrier: None,
        barrier_count: 0,
    }
}

fn floor(from: Vec3, max: f32) -> Option<Vec3> {
    (from[1] >= 0. && from[1] <= max + 1.).then_some([from[0], 0., from[2]])
}

#[test]
fn variant_index_and_start_follow_the_cast_rules() {
    let r = rec(FIRE, 2);
    assert_eq!(variant_index(2, false, 0), 2);
    assert_eq!(variant_index(2, true, 0), 3);
    assert_eq!(variant_index(1, true, 2), 11);
    assert_eq!(variant_index(3, false, 5), 34);
    let s = start(&r, true, false, 0, false);
    assert_eq!((s.motion, s.voice, s.row, s.finisher), (57, 11, 3, true));
    // Air casts never use the finisher motion or the odd row.
    let a = start(&r, true, true, 0, false);
    assert_eq!(
        (a.motion, a.row, a.finisher, a.airborne),
        (58, 2, false, true)
    );
    // A spell without a finisher motion falls back to the ground one.
    let mut cure = rec(CURE, 1);
    cure.finisher = (-1, 0);
    let c = start(&cure, true, false, 0, false);
    assert_eq!((c.motion, c.row), (56, 0));
}

#[test]
fn current_record_follows_the_owned_count() {
    let records: Vec<Record> = (1..=3).map(|l| rec(FIRE, l)).collect();
    assert_eq!(Record::current(&records, FIRE, 0, 0), None);
    assert_eq!(Record::current(&records, FIRE, 2, 0).unwrap().level, 2);
    assert_eq!(Record::current(&records, FIRE, 9, 0).unwrap().level, 3);
    assert!(Record::current(&records, THUNDER, 1, 0).is_none());
}

#[test]
fn mp_charge_starts_only_below_zero_and_ends_with_a_full_bar() {
    let mut mp = Mp::new(100);
    assert_eq!(mp.change(-12, CHARGE_LENGTH), 88);
    assert!(!mp.charging());
    mp.cur = 10;
    assert_eq!(mp.change(-12, CHARGE_LENGTH), 0);
    assert!(mp.charging());
    assert_eq!((mp.remaining, mp.total), (3000., 3000.));
    // Gains shorten the charge by 12 per point.
    mp.add(10);
    assert_eq!(mp.remaining, 3000. - 120.);
    // Haste doubles the run-down.
    mp.tick(1., 2.);
    assert_eq!(mp.remaining, 3000. - 120. - 2.);
    mp.tick(5000., 1.);
    assert!(!mp.charging());
    assert_eq!(mp.cur, 100);
}

#[test]
fn colour_marks_charging_and_orange_casts() {
    let mut mp = Mp::new(100);
    assert_eq!(colour(12, &mp, false, false), 0);
    mp.cur = 5;
    assert_eq!(colour(12, &mp, false, false), 2);
    assert_eq!(colour(12, &mp, true, false), 5);
    // Cure always starts a charge, whatever the toggle says.
    assert_eq!(colour(0xff, &mp, true, false), 2);
    mp.change(-12, CHARGE_LENGTH);
    assert_eq!(colour(12, &mp, false, false), 5);
    assert_eq!(colour(12, &Mp::new(100), false, true), 5);
}

#[test]
fn fire_ring_follows_the_caster_for_the_patched_duration() {
    let party = [[0., 0., 0.]];
    let r = row(&[(0, 200.), (1, 80.), (2, 44.)]);
    let ground = floor;
    let bg = |_: Vec3, _: f32| false;
    let mut ctx = flat_ctx(&party, &ground, &bg);
    let mut s = Spell::new(1, FIRE, 1, 0, r, 0, &ctx);
    let mut ticks = 0;
    let mut volumes = 0;
    while !s.finished() {
        ctx.caster = [ticks as f32, 0., 0.];
        let o = s.tick(&ctx, &Feedback::default());
        if let Some(v) = o.volumes.first() {
            volumes += 1;
            assert_eq!(v.atkp, 502);
            assert_eq!(v.centre, [ticks as f32, 92.88, 0.]);
            assert_eq!((v.radius, v.height), (200., 80.));
        }
        ticks += 1;
        assert!(ticks < 100);
    }
    // One `halt`, then 42 ticks of volume (the 60 fps patch).
    assert_eq!(volumes, 42);
    assert_eq!(ticks, 44);
}

#[test]
fn blizzard_shard_flies_straight_pierces_and_fades() {
    let party = [[0., 0., 0.]];
    let r = row(&[(4, 30.), (5, 40.), (6, 80.), (7, 50.)]);
    let ground = floor;
    let bg = |_: Vec3, _: f32| false;
    let ctx = flat_ctx(&party, &ground, &bg);
    let mut s = Spell::new(2, BLIZZARD, 1, 0, r, 0, &ctx);
    let mut fb = Feedback::default();
    let mut last = None;
    let mut n = 0;
    while !s.finished() {
        let o = s.tick(&ctx, &fb);
        if let Some(v) = o.volumes.first() {
            last = Some(*v);
            fb.hit = vec![v.key];
        }
        n += 1;
        assert!(n < 100);
    }
    let v = last.unwrap();
    // Pierces: still alive after hits; moved 40 per tick along +Z.
    assert_eq!(v.atkp, 248);
    assert!(v.centre[2] > 40. * 10.);
    assert_eq!(v.centre[1], 70.);
    // Life 30 − 12 then 12 of fade: 30 ticks in all.
    assert!((29..=31).contains(&n));
}

#[test]
fn thunder_strikes_the_ground_under_the_target_after_the_delay() {
    let party = [[0., 0., 0.]];
    let r = row(&[
        (8, 150.),
        (9, 170.),
        (10, 340.),
        (11, 30.),
        (12, 6.),
        (13, 10.),
    ]);
    let ground = floor;
    let bg = |_: Vec3, _: f32| false;
    let mut ctx = flat_ctx(&party, &ground, &bg);
    ctx.target = Some([100., 50., 200.]);
    let mut s = Spell::new(3, THUNDER, 1, 0, r, 0, &ctx);
    let fb = Feedback::default();
    let mut first_hit = None;
    let mut count = 0;
    for t in 0..40 {
        let o = s.tick(&ctx, &fb);
        if !o.volumes.is_empty() {
            first_hit.get_or_insert(t);
            count += 1;
            let strike = o.volumes.iter().find(|v| v.atkp == 250).unwrap();
            assert_eq!(strike.centre, [100., 0., 200.]);
            let col = o.volumes.iter().find(|v| v.atkp == 249).unwrap();
            assert_eq!((col.radius, col.height, col.centre[1]), (30., 340., 340.));
        }
        if s.finished() {
            break;
        }
    }
    assert_eq!(first_hit, Some(6));
    assert_eq!(count, 10);
    // Without a target: 300 ahead, raised 80, so the ground is within
    // 150 below and the strike is the ground one at y 0.
    let mut ctx2 = flat_ctx(&party, &ground, &bg);
    ctx2.target = None;
    let mut s = Spell::new(4, THUNDER, 1, 0, r, 0, &ctx2);
    let mut seen = None;
    for _ in 0..20 {
        let o = s.tick(&ctx2, &fb);
        if let Some(v) = o.volumes.first() {
            seen = Some(*v);
            break;
        }
    }
    let v = seen.unwrap();
    assert_eq!((v.atkp, v.centre), (250, [0., 0., 300.]));
}

#[test]
fn cure_heals_the_party_in_range_and_leaf_bracer_guards() {
    let party = [[0., 0., 0.], [100., 0., 0.], [900., 0., 0.]];
    let r = row(&[(14, 280.)]);
    let ground = floor;
    let bg = |_: Vec3, _: f32| false;
    let ctx = flat_ctx(&party, &ground, &bg);
    let mut s = Spell::new(5, CURE, 1, 0, r, 0, &ctx);
    let o = s.tick(&ctx, &Feedback::default());
    assert_eq!(
        o.strikes,
        vec![
            Strike {
                atkp: 708,
                sub: 0,
                party: 0
            },
            Strike {
                atkp: 709,
                sub: 0,
                party: 1
            },
        ]
    );
    assert!(o.volumes.is_empty() && s.finished());
    // Leaf Bracer is its own thread from the cast's start.
    let mut leaf = Spell::leaf_bracer(6, &ctx);
    let o = leaf.tick(&ctx, &Feedback::default());
    assert_eq!(o.invulnerable, Some(60.));
    assert_eq!((o.volumes[0].atkp, o.volumes[0].role), (1247, Role::Guard));
    let mut n = 1;
    while !leaf.finished() {
        leaf.tick(&ctx, &Feedback::default());
        n += 1;
    }
    assert_eq!(n, 60);
}

#[test]
fn magnet_sits_above_the_ground_and_lives_167_ticks() {
    let party = [[0., 0., 0.]];
    let r = row(&[(15, 180.), (16, 16.), (17, 135.), (19, 250.)]);
    let ground = floor;
    let bg = |_: Vec3, _: f32| false;
    let mut ctx = flat_ctx(&party, &ground, &bg);
    ctx.target = Some([40., 30., 60.]);
    let mut s = Spell::new(6, MAGNET, 1, 0, r, 0, &ctx);
    let first = s.tick(&ctx, &Feedback::default());
    assert_eq!(first.volumes[0].centre, [40., 180., 60.]);
    assert_eq!(first.volumes[0].radius, 250.);
    let mut n = 1;
    while !s.finished() {
        s.tick(&ctx, &Feedback::default());
        n += 1;
    }
    assert_eq!(n, 168);
}

#[test]
fn reflect_barrier_counts_clashes_and_counters_by_tier() {
    let party = [[0., 0., 0.]];
    let mut w = [0u32; 31];
    let set = |w: &mut [u32; 31], i: usize, v: f32| w[i] = v.to_bits();
    set(&mut w, 20, 110.);
    set(&mut w, 21, 28.);
    set(&mut w, 22, 6.);
    set(&mut w, 23, 240.);
    set(&mut w, 24, 150.);
    w[25] = 5;
    set(&mut w, 26, 300.);
    set(&mut w, 27, 180.);
    w[28] = 10;
    set(&mut w, 29, 380.);
    set(&mut w, 30, 220.);
    let r = Row(w);
    let ground = floor;
    let bg = |_: Vec3, _: f32| false;
    let ctx = flat_ctx(&party, &ground, &bg);
    let mut s = Spell::new(7, REFLECT, 1, 0, r, 0, &ctx);
    let key = 7u64 << 8;
    let mut fb = Feedback::default();
    let mut guard_seen = false;
    let mut counters = Vec::new();
    for t in 0..200 {
        if t == 10 {
            fb.reflected = vec![(key, 6)];
        }
        let o = s.tick(&ctx, &fb);
        for v in &o.volumes {
            if v.atkp == 573 {
                guard_seen = true;
                assert_eq!(v.role, Role::Guard);
                assert_eq!(v.centre, [-22. * 1. + 0., 85., -18.2]);
            } else {
                counters.push((v.atkp, v.radius));
            }
        }
        if s.finished() {
            break;
        }
    }
    assert!(guard_seen);
    // Six reflects: tier 2 (≥ 5): ATKP 576 for 28 ticks, then 668.
    assert_eq!(counters.iter().filter(|c| c.0 == 576).count(), 28);
    assert_eq!(counters.iter().filter(|c| c.0 == 668).count(), 6);
    assert_eq!(counters[0].1, 300.);
    assert!(s.finished());
}

fn starts(out: &Output) -> Vec<(u16, bool)> {
    out.fx
        .iter()
        .filter_map(|f| match f {
            Fx::Start { id, bound, .. } => Some((*id, bound.is_some())),
            _ => None,
        })
        .collect()
}

#[test]
fn the_cast_starts_the_elements_cast_effect_except_in_wisdom_and_final_fire() {
    let key = cast_key(9);
    let id = |t: u8, idx: usize| match cast_effects(t, idx, key).as_slice() {
        [
            Fx::Start {
                id, bound, key: k, ..
            },
        ] => {
            assert_eq!((*bound, *k), (Some(Anchor::Caster), key));
            Some(*id)
        }
        [] => None,
        other => panic!("{other:?}"),
    };
    assert_eq!(id(FIRE, 4), Some(0));
    assert_eq!(id(FIRE, 11), None);
    assert_eq!(id(FIRE, 34), None);
    assert_eq!(id(FIRE, 24), Some(0));
    for t in [BLIZZARD, THUNDER, CURE, MAGNET] {
        assert_eq!(id(t, 2), Some(0));
    }
    assert_eq!(id(REFLECT, 2), None);
}

#[test]
fn fire_releases_its_flash_and_ring_then_waits_a_tick() {
    let party = [[0., 0., 0.]];
    let ground = floor;
    let bg = |_: Vec3, _: f32| false;
    let mut ctx = flat_ctx(&party, &ground, &bg);
    let r = row(&[(0, 200.), (1, 80.), (2, 44.)]);
    let mut s = Spell::new(1, FIRE, 1, 0, r, 0, &ctx).with_cast(cast_key(1), 0);
    let first = s.tick(&ctx, &Feedback::default());
    // Standing: cast loop ends, flash (1), ring (2); no volume yet.
    assert!(first.fx.contains(&Fx::LoopEnd(cast_key(1))));
    assert_eq!(starts(&first), vec![(1, true), (2, true)]);
    assert!(first.volumes.is_empty());
    // In the air the ring is element 5.
    ctx.airborne = true;
    let mut a = Spell::new(2, FIRE, 1, 0, r, 0, &ctx);
    assert_eq!(
        starts(&a.tick(&ctx, &Feedback::default())),
        vec![(1, true), (5, true)]
    );
    // The Wisdom finisher (11) adds the extra ball, 6 standing.
    ctx.airborne = false;
    let mut w = Spell::new(3, FIRE, 1, 11, r, 2, &ctx);
    assert_eq!(
        starts(&w.tick(&ctx, &Feedback::default())),
        vec![(1, true), (2, true), (6, true)]
    );
    // Final has no release flash; its non-finisher adds 10, 8 and 9.
    let mut f = Spell::new(4, FIRE, 1, 30, r, 5, &ctx);
    assert_eq!(
        starts(&f.tick(&ctx, &Feedback::default())),
        vec![(2, true), (10, true), (8, true), (9, true)]
    );
}

#[test]
fn the_fire_ring_follows_its_effects_position() {
    let party = [[0., 0., 0.]];
    let ground = floor;
    let bg = |_: Vec3, _: f32| false;
    let ctx = flat_ctx(&party, &ground, &bg);
    let r = row(&[(0, 200.), (1, 80.), (2, 44.)]);
    let mut s = Spell::new(5, FIRE, 1, 0, r, 0, &ctx);
    s.tick(&ctx, &Feedback::default());
    let ring = fx_key(5, 2);
    let mut fb = Feedback::default();
    fb.fx.push((
        ring,
        FxLive {
            alive: true,
            pos: [3., 90., 4.],
            tracked: true,
        },
    ));
    assert_eq!(s.tick(&ctx, &fb).volumes[0].centre, [3., 90., 4.]);
}

#[test]
fn blizzard_shards_start_at_the_release_effect_and_end_with_their_effect() {
    let party = [[0., 0., 0.]];
    let ground = floor;
    let bg = |_: Vec3, _: f32| false;
    let ctx = flat_ctx(&party, &ground, &bg);
    let r = row(&[(4, 30.), (5, 40.), (6, 80.), (7, 50.)]);
    let mut s = Spell::new(6, BLIZZARD, 1, 0, r, 0, &ctx);
    let first = s.tick(&ctx, &Feedback::default());
    assert_eq!(starts(&first), vec![(1, true)]);
    // The release effect sits at the Keyblade's top.
    let mut fb = Feedback::default();
    fb.fx.push((
        fx_key(6, 1),
        FxLive {
            alive: true,
            pos: [5., 55., 20.],
            tracked: true,
        },
    ));
    let second = s.tick(&ctx, &fb);
    // Shard effect: element 2, unbound, at the release effect.
    let shard = second
        .fx
        .iter()
        .find_map(|f| match f {
            Fx::Start {
                id: 2,
                bound: None,
                at,
                key,
            } => Some((*key, *at)),
            _ => None,
        })
        .unwrap();
    assert_eq!(shard.1, Some([5., 55., 20.]));
    assert_eq!(second.volumes[0].centre, [5., 55., 20.]);
    // The shard lasts while its effect lives: it ends when it is dead.
    fb.fx.push((
        shard.0,
        FxLive {
            alive: false,
            pos: [5., 55., 60.],
            tracked: true,
        },
    ));
    let third = s.tick(&ctx, &fb);
    assert!(third.volumes.is_empty() && third.fx.contains(&Fx::Kill(shard.0)));
    assert!(s.finished());
}

#[test]
fn final_form_blizzard_alternates_its_release_effects_by_volley() {
    let party = [[0., 0., 0.]];
    let ground = floor;
    let bg = |_: Vec3, _: f32| false;
    let ctx = flat_ctx(&party, &ground, &bg);
    let r = row(&[(4, 30.), (5, 40.), (6, 80.), (7, 50.)]);
    let ids = |idx: usize, volley: u32| {
        let mut s = Spell::new(7, BLIZZARD, 1, idx, r, 5, &ctx).with_cast(cast_key(7), volley);
        starts(&s.tick(&ctx, &Feedback::default()))
            .into_iter()
            .map(|s| s.0)
            .collect::<Vec<_>>()
    };
    // Finisher (odd): volleys 1 and 3 use element 7, 4 both, others 1.
    assert_eq!(ids(31, 0), vec![1]);
    assert_eq!(ids(31, 1), vec![7]);
    assert_eq!(ids(31, 4), vec![1, 7]);
    // Not a finisher: both at once.
    assert_eq!(ids(30, 0), vec![1, 7]);
}

#[test]
fn thunder_starts_its_bolt_effect_at_the_strike_point() {
    let party = [[0., 0., 0.]];
    let r = row(&[
        (8, 150.),
        (9, 170.),
        (10, 340.),
        (11, 30.),
        (12, 6.),
        (13, 10.),
    ]);
    let ground = floor;
    let bg = |_: Vec3, _: f32| false;
    let mut ctx = flat_ctx(&party, &ground, &bg);
    ctx.target = Some([100., 50., 200.]);
    let mut s = Spell::new(8, THUNDER, 1, 0, r, 0, &ctx);
    let o = s.tick(&ctx, &Feedback::default());
    // Release effect (1), then the ground-strike element (2) at the
    // floor under the target.
    let bolt =
        o.fx.iter()
            .find_map(|f| match f {
                Fx::Start {
                    id,
                    bound: None,
                    at,
                    ..
                } => Some((*id, *at)),
                _ => None,
            })
            .unwrap();
    assert_eq!(bolt, (2, Some([100., 0., 200.])));
    assert!(starts(&o).contains(&(1, true)));
}

#[test]
fn a_new_reflect_replaces_the_barrier_and_carries_the_clashes_of_the_old() {
    let party = [[0., 0., 0.]];
    let mut w = [0u32; 31];
    let set = |w: &mut [u32; 31], i: usize, v: f32| w[i] = v.to_bits();
    set(&mut w, 20, 110.);
    set(&mut w, 21, 28.);
    set(&mut w, 22, 6.);
    set(&mut w, 23, 240.);
    set(&mut w, 24, 150.);
    w[25] = 5;
    set(&mut w, 26, 300.);
    set(&mut w, 27, 180.);
    w[28] = 10;
    let r = Row(w);
    let ground = floor;
    let bg = |_: Vec3, _: f32| false;
    let mut ctx = flat_ctx(&party, &ground, &bg);
    // A barrier is already up: the new cast kills it and registers its
    // own handle.
    ctx.barrier = Some(77);
    let mut s = Spell::new(9, REFLECT, 1, 0, r, 0, &ctx);
    let first = s.tick(&ctx, &Feedback::default());
    assert!(first.fx.contains(&Fx::Kill(77)));
    assert_eq!(starts(&first), vec![(0, true)]);
    assert_eq!(first.barrier, Some(Some(fx_key(9, 1))));
    // The barrier follows its effect and ends with it; the clashes are
    // carried on when a newer barrier replaced this one.
    ctx.barrier = Some(fx_key(10, 1));
    let key = fx_key(9, 1);
    let mut fb = Feedback {
        reflected: vec![(9 << 8, 2)],
        ..Default::default()
    };
    fb.fx.push((
        key,
        FxLive {
            alive: true,
            pos: [1., 2., 3.],
            tracked: true,
        },
    ));
    let o = s.tick(&ctx, &fb);
    assert_eq!(o.volumes[0].centre, [1., 2., 3.]);
    // The first clash starts the flash element (base + 1).
    assert_eq!(starts(&o), vec![(1, true)]);
    fb.fx[0].1.alive = false;
    let o = s.tick(&ctx, &fb);
    assert_eq!(o.barrier_count, Some(2));
    assert!(s.finished());
}

#[test]
fn random_air_positions_stay_in_the_ring_and_cover_the_sectors() {
    let mut rng = RandomAir::new(3);
    let c = [100., 50., -20.];
    let mut sectors = [false; 8];
    for _ in 0..8 {
        let p = rng.next(c, 100., 250., -25., 25.);
        let (dx, dz) = (p[0] - c[0], p[2] - c[2]);
        let d = dx.hypot(dz);
        assert!((100. ..=250.).contains(&d), "{d}");
        assert!((-25. ..=25.).contains(&(p[1] - c[1])));
        let a = dx.atan2(dz).rem_euclid(std::f32::consts::TAU);
        sectors[(a / std::f32::consts::FRAC_PI_4) as usize % 8] = true;
    }
    // Eight draws visit eight different sectors.
    assert!(sectors.iter().all(|&s| s));
}

#[test]
fn homing_turns_about_the_cross_axis_by_at_most_the_rate() {
    // A quarter turn wanted, 0.1 allowed: the heading turns 0.1 radians.
    let v = vector_homing([1., 0., 0.], [0., 0., 1.], 0.1);
    assert!((v[0] - 0.1f32.cos()).abs() < 1e-5 && (v[2] - 0.1f32.sin()).abs() < 1e-5);
    // Less than the rate left: it lands on the target direction.
    let v = vector_homing([1., 0., 0.], [0.99, 0., 0.01], 0.5);
    assert!((v[2] / v[0] - 0.01 / 0.99).abs() < 1e-4);
    // Nearly opposite: it still comes around.
    let mut v = [1., 0., 0.];
    for _ in 0..40 {
        v = vector_homing(v, [-1., 0., 0.01], 0.1745);
    }
    assert!(v[0] < -0.99);
}

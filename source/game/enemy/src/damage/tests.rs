use super::*;
use crate::env::{Env, NullEnv};
use crate::sysobj::Steer;

fn boss(hp: i32) -> (World, Object) {
    let mut o = Object::bare(1);
    o.sys.set_class(3);
    o.sys.entry_id = 2230;
    o.sys.stats = combat::TargetStats {
        max_hp: 3000,
        defense: 0,
        cap: 3000,
        min: 0,
        weakness: [100; 7],
    };
    o.sys.hp = hp;
    (World::default(), o)
}

fn hit<'a>(
    attack: &'a combat::AttackParams,
    attacker: &'a combat::AttackerStats,
    by_leader: bool,
) -> Hit<'a> {
    Hit {
        direction: [0., 0., 1.],
        high: true,
        attack,
        attacker,
        difficulty: combat::Difficulty::Standard,
        param_id: 7,
        revenge: 8,
        pool: 0,
        by_leader,
        by_party: !by_leader,
    }
}

fn strong(flags: u8, reaction: u8) -> combat::AttackParams {
    combat::AttackParams {
        power: 100,
        stat: 0,
        element: 0,
        reaction,
        knockback: [0x7fff, 0],
        attack_type: 0,
        combo_kind: 0,
        flags,
    }
}

const SORA: combat::AttackerStats = combat::AttackerStats {
    strength: 500,
    magic: 0,
    max: 99999,
    min: 1,
    mods: combat::AttackerMods {
        player_type: true,
        mp_charging: false,
        berserk_strength: 0,
        element_percent: [100; 3],
        combo_step: 0,
        ground_limit: 0,
        air_limit: 0,
        combo_boost: 0,
        air_combo_boost: 0,
        reaction_boost: 0,
        combo_boost_enabled: false,
        air_combo_boost_enabled: false,
        reaction_boost_enabled: false,
    },
};

/// Every motion exists and lasts 30 ticks.
struct AnyMotion;
impl crate::env::Clips for AnyMotion {
    fn length(&self, _: usize) -> u32 {
        30
    }
    fn loop_start(&self, _: usize) -> u32 {
        0
    }
    fn root_delta(&self, _: usize, _: u32) -> Vec3 {
        [0.; 3]
    }
    fn events(&self, _: usize) -> Option<&crate::motion::MotionEvents> {
        None
    }
}
impl Env for AnyMotion {
    fn floor(&self, _: f32, _: f32, _: f32) -> Option<f32> {
        Some(0.)
    }
    fn clips(&self, _: u32) -> &dyn crate::env::Clips {
        self
    }
    fn player_position(&self) -> Vec3 {
        [0.; 3]
    }
    fn target_position(&self, _: u32) -> Option<Vec3> {
        None
    }
}

fn struck_from(o: &mut Object, direction: Vec3) {
    o.sys.damage_direction = direction;
    o.sys.damage_high = true;
    o.sys.position = [0.; 3];
    o.sys.yaw = 0.;
}

#[test]
fn the_scripts_blow_plays_its_own_motion_and_lands_on_the_next() {
    // FUN_1403d3f50: the attack behind the object (direction along its
    // forward) takes the second motion and keeps the heading.
    let mut o = Object::bare(1);
    struck_from(&mut o, [0., 0., 1.]);
    o.sys.exec_damage_blow(30, 32, 20., 10., &AnyMotion);
    assert_eq!(o.sys.motion.slot, 32);
    assert_eq!(o.sys.reaction, Reaction::Blow { land: 33 });
    assert_eq!(o.sys.yaw, 0.);
    assert!(o.sys.damage_exec);
    assert_eq!(o.sys.blow.unwrap().velocity, [0., 20., 10.]);
    // From the front it takes the first and turns to face the attack.
    struck_from(&mut o, [0., 0., -1.]);
    o.sys.exec_damage_blow(30, 32, 20., 10., &AnyMotion);
    assert_eq!(o.sys.motion.slot, 30);
    assert_eq!(o.sys.yaw, 0.);
}

#[test]
fn a_flying_object_takes_the_flying_blow_and_flies_on() {
    // FUN_140409d30 mode 8: the velocity brakes until it is below its
    // stop speed, then the next motion, back to mode 5.
    let mut o = Object::bare(1);
    o.sys.sstm.fly_blow_brake = 0.5;
    o.sys.sstm.fly_blow_stop = 0.25;
    o.sys.sstm.fly_blow_up = 0.5;
    let steer = Steer {
        inertia: 0.9,
        hover: false,
    };
    o.sys.steer = Some(steer);
    struck_from(&mut o, [0., 0., 1.]);
    o.sys.exec_damage_blow(16, 18, 20., 0., &AnyMotion);
    assert_eq!(o.sys.reaction, Reaction::FlyBlow);
    assert_eq!(o.sys.mode_flags(), 0x142);
    assert_eq!(o.sys.fly_blow.unwrap().velocity, [0., 10., 0.]);
    for _ in 0..12 {
        o.sys.end_tick(&AnyMotion);
    }
    assert!(o.sys.fly_blow.is_none());
    assert_eq!(o.sys.steer, Some(steer));
    assert_eq!(o.sys.motion.slot, 19);
}

#[test]
fn a_small_hit_in_a_jump_flinches_in_the_air_and_hops() {
    // FUN_1403d4260 in the air: FUN_1403d3840 with motion 4 behind it,
    // and the mode's jump (FUN_1403d4800).
    let mut o = Object::bare(1);
    o.sys.sstm.hit_back_to_jump = 0.1;
    o.sys.start_jump([0., 0., 1.], 100., 0.);
    struck_from(&mut o, [0., 0., -1.]);
    o.sys.exec_damage_small(100., &AnyMotion);
    assert_eq!(o.sys.reaction, Reaction::Flinch);
    assert_eq!(o.sys.flinch_next, 4);
    assert!(o.sys.is_jump());
    assert!(o.sys.knock.is_none());
}

#[test]
fn obj_damage_reads_the_attacker_from_the_damage_record() {
    // M_EX350_10 / B_EX380: OBJ_DAMAGE takes the record and reads its
    // +0x10 (`push.d.sp.d 16`), the attacker's handle (FUN_1403ce740).
    const START: u32 = 18;
    let mut b = vec![0u8; 16];
    b[..4].copy_from_slice(b"test");
    for v in [64u32, 64, 64] {
        b.extend(v.to_le_bytes());
    }
    for v in [0u32, START, DAMAGE as u32, START + 1, 0, 0] {
        b.extend(v.to_le_bytes());
    }
    // OBJ_INIT: exit; OBJ_DAMAGE: pop.sp 0, push.d.sp.d 16, pop.wp W0,
    // push.d.sp.d 20, pop.wp W1, exit.
    for w in [
        0x0049u16, 0x0001, 0, 0x00b0, 16, 0x0041, 0, 0x00b0, 20, 0x0041, 4, 0x0049,
    ] {
        b.extend(w.to_le_bytes());
    }
    let (mut world, template) = boss(100);
    let mut o = Object::spawn(&mut world, &NullEnv, 0, &b, template.sys).unwrap();
    o.take_hit(&mut world, &NullEnv, &hit(&strong(0, 3), &SORA, true));
    let word =
        |i: usize| u32::from_le_bytes(o.script.instance.work[i * 4..i * 4 + 4].try_into().unwrap());
    assert_eq!(word(0), crate::world::PLAYER_HANDLE);
    assert_eq!(word(1), object_handle(o.id));
}
#[test]
fn only_a_can_kill_attack_takes_a_bosss_last_hp() {
    let (mut world, mut o) = boss(10);
    let plain = strong(0, 3);
    o.take_hit(&mut world, &NullEnv, &hit(&plain, &SORA, true));
    assert_eq!(o.sys.hp, 1, "the veto leaves floor + 1");
    assert_eq!(o.sys.revenge, 8.);
    let finisher = strong(0x20, 3);
    o.take_hit(&mut world, &NullEnv, &hit(&finisher, &SORA, true));
    assert_eq!(o.sys.hp, 0);
    assert!(o.sys.state_flags & state_flag::DEAD_MARKED != 0);
    assert!(world.events.contains(&Event::Signal {
        code: 4,
        argument: 2230
    }));
    // FUN_1403f8c60: element 0 bound to him, its handle kept as the
    // dead boss's effect (DAT_142ae7d38).
    let started = world.events.iter().find_map(|e| match e {
        Event::EffectStart {
            effect: 0,
            bound: true,
            handle,
            ..
        } => Some(*handle),
        _ => None,
    });
    assert!(started.is_some());
    assert_eq!(world.dead_boss_effect, started);
    // Dead: further hits only feed the gauge.
    assert_eq!(
        o.take_hit(&mut world, &NullEnv, &hit(&finisher, &SORA, true)),
        None
    );
}

#[test]
fn an_ordinary_enemys_death_posts_its_spawn_serial() {
    // FUN_140419d10: signal 0x4b with the spawn record's serial; the
    // boss's signal 4 is not posted.
    let (mut world, mut o) = boss(10);
    o.sys.class_flags = 0;
    o.sys.set_class(4);
    o.sys.spawn_serial = 7;
    o.take_hit(&mut world, &NullEnv, &hit(&strong(0x20, 3), &SORA, true));
    assert_eq!(o.sys.hp, 0);
    assert!(world.events.contains(&Event::Signal {
        code: 0x4b,
        argument: 7
    }));
    assert!(
        !world
            .events
            .iter()
            .any(|e| matches!(e, Event::Signal { code: 4, .. }))
    );
}

#[test]
fn a_party_members_normal_hit_does_one_damage_to_a_boss() {
    let (mut world, mut o) = boss(3000);
    let a = strong(0, 3);
    assert_eq!(
        o.take_hit(&mut world, &NullEnv, &hit(&a, &SORA, false)),
        Some(1)
    );
    assert_eq!(o.sys.hp, 2999);
    // A special reaction (2) is not one of the normal ones.
    let b = strong(0, 2);
    assert!(
        o.take_hit(&mut world, &NullEnv, &hit(&b, &SORA, false))
            .unwrap()
            > 1
    );
}

#[test]
fn patn_rows_rewrite_by_the_active_bits_and_the_last_row_wins() {
    let mut row2 = [0xffu8; 32];
    row2[0] = 2;
    row2[1 + 3] = 0;
    let mut row14 = [0xffu8; 32];
    row14[0] = 14;
    row14[1 + 5] = 3;
    let patn = [row2, row14];
    // Bit 2 only for party attackers.
    assert_eq!(patn_override(&patn, 1 << 2, 3, true, false, false), Some(0));
    assert_eq!(patn_override(&patn, 1 << 2, 3, false, false, false), None);
    assert_eq!(
        patn_override(&patn, 1 << 14, 5, false, false, false),
        Some(3)
    );
    assert_eq!(patn_override(&patn, 0, 5, false, false, false), None);
}

#[test]
fn the_revenge_gauge_drains_while_the_act_manager_is_active() {
    let (_, mut o) = boss(3000);
    o.sys.revenge = 5.;
    o.decay_revenge(1.);
    assert_eq!(o.sys.revenge, 5., "no act table: no decay");
    o.acts.init_table();
    o.decay_revenge(1.);
    assert_eq!(o.sys.revenge, 4.);
    o.decay_revenge(10.);
    assert_eq!(o.sys.revenge, 0.);
}

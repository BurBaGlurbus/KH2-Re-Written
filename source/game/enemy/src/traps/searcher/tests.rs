//! Synthetic objects only.
use super::*;
use crate::env::NullEnv;
use crate::traps::target::{OBJECT_TARGET, PLAYER_TARGET, record_of};
use crate::traps::test_support::{Frame, call, frame, vector, world_with};
use crate::world::{Object, World};

#[test]
fn the_searcher_picks_the_nearest_enemy_in_range_and_remembers_the_pick() {
    let mut world = world_with(&[100., 300., 5000.]);
    let mut me = Object::bare(0);
    me.sys.class_flags = 0;
    let mut f = frame();
    let searcher = f.inst.work_base() + 64;
    let record = crate::world::TARGET_DUP_HANDLES;
    world
        .target_dups
        .push(Some(crate::sysobj::Target::default()));
    let origin = vector(&mut f, 200, [0., 0., 0., 1.]);
    let facing = vector(&mut f, 216, [1., 0., 0., 1.]);
    let init = lookup(6, 3).unwrap();
    call(
        &mut world,
        &mut me,
        &mut f,
        init,
        &[Slot::address(searcher), Slot::int(4)],
    );
    let search = lookup(6, 5).unwrap();
    let args = [
        Slot::address(searcher),
        Slot::address(record),
        Slot::address(origin),
        Slot::address(facing),
        Slot::int(1), // the nearest
        Slot::int(0),
        Slot::int(1), // remember the pick
    ];
    let pick = |world: &mut World, me: &mut Object, f: &mut Frame| {
        call(world, me, f, search, &args);
        let mut ctx = Ctx {
            world,
            me,
            env: &NullEnv,
        };
        let memory = Memory::new(&mut f.inst, &mut f.th);
        record_of(&mut ctx, &memory, record).unwrap()
    };
    // Object 3 is past the searcher's range of 1000; object 1 is nearest.
    assert_eq!(pick(&mut world, &mut me, &mut f).id, OBJECT_TARGET | 1);
    // The pick is remembered, so the next search takes object 2.
    assert_eq!(pick(&mut world, &mut me, &mut f).id, OBJECT_TARGET | 2);
    // Nothing is left in range: the record is empty.
    assert_eq!(pick(&mut world, &mut me, &mut f).id, 0);
    // A reset forgets them.
    let reset = lookup(6, 4).unwrap();
    call(
        &mut world,
        &mut me,
        &mut f,
        reset,
        &[Slot::address(searcher)],
    );
    assert_eq!(pick(&mut world, &mut me, &mut f).id, OBJECT_TARGET | 1);
}

#[test]
fn the_farthest_pick_and_the_angle_limit() {
    let mut world = world_with(&[100., 300.]);
    let mut me = Object::bare(0);
    me.sys.class_flags = 0;
    let mut f = frame();
    let searcher = f.inst.work_base() + 64;
    let record = crate::world::TARGET_DUP_HANDLES;
    world
        .target_dups
        .push(Some(crate::sysobj::Target::default()));
    let origin = vector(&mut f, 200, [0., 0., 0., 1.]);
    // Facing +z, with both objects out along +x.
    let facing = vector(&mut f, 216, [0., 0., 1., 1.]);
    let init = lookup(6, 3).unwrap();
    call(
        &mut world,
        &mut me,
        &mut f,
        init,
        &[Slot::address(searcher), Slot::int(2)],
    );
    let search = lookup(6, 5).unwrap();
    let mut farthest = [
        Slot::address(searcher),
        Slot::address(record),
        Slot::address(origin),
        Slot::address(facing),
        Slot::int(0), // the farthest
        Slot::int(0),
        Slot::int(0),
    ];
    call(&mut world, &mut me, &mut f, search, &farthest);
    let mut ctx = Ctx {
        world: &mut world,
        me: &mut me,
        env: &NullEnv,
    };
    let memory = Memory::new(&mut f.inst, &mut f.th);
    assert_eq!(
        record_of(&mut ctx, &memory, record).unwrap().id,
        OBJECT_TARGET | 2
    );
    // A half angle under a quarter turn around +z excludes both objects.
    let angle_at = searcher + 24;
    let mut memory = Memory::new(&mut f.inst, &mut f.th);
    assert!(memory.write_f32(angle_at, 0.5));
    farthest[4] = Slot::int(1);
    call(&mut world, &mut me, &mut f, search, &farthest);
    let mut ctx = Ctx {
        world: &mut world,
        me: &mut me,
        env: &NullEnv,
    };
    let memory = Memory::new(&mut f.inst, &mut f.th);
    assert_eq!(record_of(&mut ctx, &memory, record).unwrap().id, 0);
}

/// One search (nearest, no history) of a searcher of `kind` with a range of
/// 0 to 1000 from (x, 0, 0); the record it fills.
fn search_from(world: &mut World, x: f32, kind: u32, check_hide: bool) -> crate::sysobj::Target {
    let mut me = Object::bare(0);
    me.sys.class_flags = 0;
    let mut f = frame();
    let searcher = f.inst.work_base() + 64;
    let record = crate::world::TARGET_DUP_HANDLES;
    world
        .target_dups
        .push(Some(crate::sysobj::Target::default()));
    let origin = vector(&mut f, 200, [x, 0., 0., 1.]);
    let facing = vector(&mut f, 216, [1., 0., 0., 1.]);
    call(
        world,
        &mut me,
        &mut f,
        lookup(6, 3).unwrap(),
        &[Slot::address(searcher), Slot::int(4)],
    );
    let mut memory = Memory::new(&mut f.inst, &mut f.th);
    assert!(memory.write_u32(searcher + KIND, kind));
    let w = memory.read_u32(searcher + CURSOR).unwrap();
    assert!(memory.write_u32(searcher + CURSOR, w | u32::from(check_hide) << 16));
    call(
        world,
        &mut me,
        &mut f,
        lookup(6, 5).unwrap(),
        &[
            Slot::address(searcher),
            Slot::address(record),
            Slot::address(origin),
            Slot::address(facing),
            Slot::int(1),
            Slot::int(0),
            Slot::int(0),
        ],
    );
    let mut ctx = Ctx {
        world,
        me: &mut me,
        env: &NullEnv,
    };
    let memory = Memory::new(&mut f.inst, &mut f.th);
    record_of(&mut ctx, &memory, record).unwrap()
}

fn search_once(world: &mut World, kind: u32, check_hide: bool) -> crate::sysobj::Target {
    search_from(world, 0., kind, check_hide)
}

fn shape(group: u8, x: f32, radius: f32) -> crate::sysobj::TargetShape {
    crate::sysobj::TargetShape {
        group,
        centre: [x, 0., 0.],
        radius,
    }
}

fn sys(world: &mut World, id: u32) -> &mut crate::sysobj::Sysobj {
    &mut world.objects[id as usize].as_mut().unwrap().sys
}

#[test]
fn the_search_takes_posed_target_shapes_and_their_groups() {
    let mut world = world_with(&[100., 200.]);
    // Object 1's nearer shape is its group 5 at 150; object 2 has shapes,
    // but no group of them is on, so it is no candidate (FUN_1403ba260).
    sys(&mut world, 1).targets = Some(vec![shape(3, 400., 10.), shape(5, 150., 0.)]);
    sys(&mut world, 2).targets = Some(Vec::new());
    sys(&mut world, 2).position = [50., 0., 0.];
    let pick = search_once(&mut world, 0, false);
    assert_eq!((pick.id, pick.group), (OBJECT_TARGET | 1, 5));
}

#[test]
fn enemies_hidden_by_flag_bit_5_are_no_candidates() {
    let mut world = world_with(&[100., 200.]);
    sys(&mut world, 1).flags |= 1 << 5;
    assert_eq!(search_once(&mut world, 0, false).id, OBJECT_TARGET | 2);
}

#[test]
fn party_searches_take_the_party_class_and_honour_the_hide_bit() {
    let mut world = world_with(&[100., 200., 300.]);
    // Kind 1 wants +0x6c8 bit 2 (the party class), not the enemy bit.
    sys(&mut world, 1).class_flags = class_flag::ENEMY;
    sys(&mut world, 2).class_flags = class_flag::PARTY_OBJECT;
    sys(&mut world, 3).class_flags = class_flag::PARTY_OBJECT;
    // From 190: the enemy at 100 is not of the kind, Sora (at 0) is farther.
    assert_eq!(
        search_from(&mut world, 190., 1, false).id,
        OBJECT_TARGET | 2
    );
    // With the searcher's "hide from friend" bit, +0x120 bit 15 hides one.
    sys(&mut world, 2).flags |= 1 << 15;
    assert_eq!(search_from(&mut world, 190., 1, true).id, OBJECT_TARGET | 3);
    assert_eq!(
        search_from(&mut world, 190., 1, false).id,
        OBJECT_TARGET | 2
    );
    // Sora is of every kind but 0.
    assert_eq!(search_once(&mut world, 1, false).id, PLAYER_TARGET);
}

#[test]
fn the_one_object_search_takes_the_distance_less_the_radius() {
    let mut world = world_with(&[100.]);
    // 100 away with no radius, against 180 away less a radius of 100.
    sys(&mut world, 1).targets = Some(vec![shape(7, 100., 0.), shape(9, 180., 100.)]);
    let mut me = Object::bare(0);
    let mut f = frame();
    let record = crate::world::TARGET_DUP_HANDLES;
    world
        .target_dups
        .push(Some(crate::sysobj::Target::default()));
    let target = crate::traps::test_support::ai_object(&mut f, 120, 1);
    let origin = vector(&mut f, 200, [0., 0., 0., 1.]);
    call(
        &mut world,
        &mut me,
        &mut f,
        lookup(6, 11).unwrap(),
        &[
            Slot::address(record),
            Slot::address(target),
            Slot::address(origin),
        ],
    );
    let mut ctx = Ctx {
        world: &mut world,
        me: &mut me,
        env: &NullEnv,
    };
    let memory = Memory::new(&mut f.inst, &mut f.th);
    let pick = record_of(&mut ctx, &memory, record).unwrap();
    assert_eq!((pick.id, pick.group), (OBJECT_TARGET | 1, 9));
}

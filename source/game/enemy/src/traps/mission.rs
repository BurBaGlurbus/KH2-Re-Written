//! The natives a mission's own script runs on (table 4 of `msn/<lang>/*.bar`
//! type 3), and the signal any script can post. What each mission call does
//! is the host's: it reads [`crate::world::MissionState::calls`].

use crate::script::{Fault, Memory, Slot};
use crate::world::{Ctx, Event, MissionCall, ReservedSignal, TrapFn};

type Args = [Slot; 16];

pub fn lookup(table: u16, index: u16) -> Option<TrapFn> {
    Some(match (table, index) {
        (1, 41) => signal_call,
        (4, 8) => set_gauge,
        (4, 9) => add_gauge,
        (4, 10) => set_gauge_ratio,
        (4, 12) => gauge_ratio,
        (4, 19) => define_gauge,
        (1, 142) => signal_reserve_min_hp,
        (1, 332) => is_battle_npc,
        (4, 3) => complete,
        (4, 11) => failed,
        (4, 16) => dead_boss,
        (4, 22) => exit,
        (4, 54) => lock,
        (4, 55) => is_lock,
        (4, 35) => score_type,
        (4, 36) => score_score,
        (4, 37) => score_update,
        (4, 38) => score_get,
        (4, 42) => struggle_increment,
        _ => return None,
    })
}

/// 1:41 FUN_14042ec90: FUN_1403aabe0 with the code and its argument.
fn signal_call(ctx: &mut Ctx<'_>, _: &mut Memory<'_>, args: &mut Args) -> Result<(), Fault> {
    ctx.world.events.push(Event::Signal {
        code: args[0].as_int(),
        argument: args[1].as_int(),
    });
    Ok(())
}

/// 1:142 FUN_14042fc80 -> FUN_1403ab150.
fn signal_reserve_min_hp(
    ctx: &mut Ctx<'_>,
    m: &mut Memory<'_>,
    args: &mut Args,
) -> Result<(), Fault> {
    let object = ctx.sys_of_ai(m, args[0].value)?;
    let reserved = ReservedSignal {
        object,
        code: args[1].as_int(),
        argument: args[2].as_int(),
    };
    if let Ok(mut team) = ctx.world.teamwork.lock() {
        team.reserved.push(reserved);
    }
    Ok(())
}

/// 1:332 FUN_14042b2e0: +0x6c8 bit 16.
fn is_battle_npc(ctx: &mut Ctx<'_>, _: &mut Memory<'_>, args: &mut Args) -> Result<(), Fault> {
    let id = ctx.sys_of(args[0].value)?;
    let flags = ctx.object(id)?.sys.class_flags;
    args[0] = Slot::int((flags >> 16 & 1) as i32);
    Ok(())
}

/// 4:3 FUN_1404334c0.
fn complete(ctx: &mut Ctx<'_>, _: &mut Memory<'_>, args: &mut Args) -> Result<(), Fault> {
    let call = MissionCall::Complete(args[0].as_int());
    ctx.world.mission.calls.push(call);
    Ok(())
}

/// 4:11 thunk_FUN_1403a3800.
fn failed(ctx: &mut Ctx<'_>, _: &mut Memory<'_>, _: &mut Args) -> Result<(), Fault> {
    ctx.world.mission.calls.push(MissionCall::Failed);
    Ok(())
}

/// 4:16 FUN_1404334d0.
fn dead_boss(ctx: &mut Ctx<'_>, _: &mut Memory<'_>, args: &mut Args) -> Result<(), Fault> {
    let call = MissionCall::DeadBoss(args[0].as_int());
    ctx.world.mission.calls.push(call);
    Ok(())
}

/// 4:22 FUN_1404334f0.
fn exit(ctx: &mut Ctx<'_>, _: &mut Memory<'_>, args: &mut Args) -> Result<(), Fault> {
    let call = MissionCall::Exit(args[0].as_int());
    ctx.world.mission.calls.push(call);
    Ok(())
}

/// 4:54 FUN_140433560: DAT_142a10500 bit 0.
fn lock(ctx: &mut Ctx<'_>, _: &mut Memory<'_>, _: &mut Args) -> Result<(), Fault> {
    ctx.world.mission.locked = true;
    Ok(())
}

/// 4:55 FUN_140433570.
fn is_lock(ctx: &mut Ctx<'_>, _: &mut Memory<'_>, args: &mut Args) -> Result<(), Fault> {
    args[0] = Slot::int(i32::from(ctx.world.mission.locked));
    Ok(())
}

/// A record's handle for the script: its index tagged (the exe hands out
/// the save's address, FUN_1403e6690).
const RECORD: u32 = 0x5c00_0000;

fn record<'a>(ctx: &'a mut Ctx<'_>, handle: Slot) -> Option<&'a mut (u8, u32)> {
    let i = handle.value.checked_sub(RECORD)? as usize;
    ctx.world.mission.records.get_mut(i)
}

/// 4:38 FUN_1404339a0: the record of index i.
fn score_get(ctx: &mut Ctx<'_>, _: &mut Memory<'_>, args: &mut Args) -> Result<(), Fault> {
    let i = args[0].as_int().max(0) as usize;
    let n = ctx.world.mission.records.len();
    args[0] = Slot::address(if i < n { RECORD + i as u32 } else { 0 });
    Ok(())
}

/// 4:35 FUN_1404338f0: the record's state (+0).
fn score_type(ctx: &mut Ctx<'_>, _: &mut Memory<'_>, args: &mut Args) -> Result<(), Fault> {
    let v = record(ctx, args[0]).map_or(0, |r| i32::from(r.0));
    args[0] = Slot::int(v);
    Ok(())
}

/// 4:36 FUN_140433920: the record's value (+4).
fn score_score(ctx: &mut Ctx<'_>, _: &mut Memory<'_>, args: &mut Args) -> Result<(), Fault> {
    let v = record(ctx, args[0]).map_or(0, |r| r.1 as i32);
    args[0] = Slot::int(v);
    Ok(())
}

/// FUN_140437c80: a record never goes back to a lower state, and its
/// value changes only for a better one (lower is better for states 4, 6).
pub fn update_record(r: &mut (u8, u32), state: u8, value: u32) -> bool {
    if state < r.0 {
        return false;
    }
    let lower = matches!(state, 4 | 6);
    let better = if lower { value < r.1 } else { value > r.1 };
    if state != r.0 || better {
        *r = (state, value);
        return true;
    }
    false
}

/// 4:37 FUN_140433950 -> FUN_140437c80.
fn score_update(ctx: &mut Ctx<'_>, _: &mut Memory<'_>, args: &mut Args) -> Result<(), Fault> {
    let (state, value) = (args[1].as_int() as u8, args[2].as_int() as u32);
    let changed = record(ctx, args[0]).is_some_and(|r| update_record(r, state, value));
    args[0] = Slot::int(i32::from(changed));
    Ok(())
}

/// 4:42 FUN_140406bf0: one more win (result 0) or loss (1) against an
/// opponent (0 Hayner, 1 Setzer, 2 Seifer), at most 99; the count back.
/// [Not built] its PC achievement call when the opponent ran out of orbs.
fn struggle_increment(ctx: &mut Ctx<'_>, _: &mut Memory<'_>, args: &mut Args) -> Result<(), Fault> {
    let at = (args[0].as_int() * 3 + args[1].as_int()).clamp(0, 8) as usize;
    let v = &mut ctx.world.mission.struggle[at];
    if *v < 99 {
        *v += 1;
    }
    args[0] = Slot::int(i32::from(*v));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::env::NullEnv;
    use crate::script::{Instance, Thread};
    use crate::world::{Object, World};

    fn run(world: &mut World, table: u16, index: u16, a: [i32; 2]) -> i32 {
        let mut header = vec![0u8; 44];
        header[..4].copy_from_slice(b"test");
        for at in [16, 20, 24] {
            header[at..at + 4].copy_from_slice(&64u32.to_le_bytes());
        }
        let mut inst = Instance::new(0, &header).unwrap();
        let mut th = Thread::new(&inst, 0, 0, &[]);
        let mut memory = Memory::new(&mut inst, &mut th);
        let mut args = [Slot::default(); 16];
        args[0] = Slot::int(a[0]);
        args[1] = Slot::int(a[1]);
        let mut me = Object::bare(0);
        let mut ctx = Ctx {
            world,
            me: &mut me,
            env: &NullEnv,
        };
        lookup(table, index).unwrap()(&mut ctx, &mut memory, &mut args).unwrap();
        args[0].as_int()
    }

    #[test]
    fn records_rise_and_keep_the_better_value() {
        let mut r = (2, 5);
        assert!(!update_record(&mut r, 1, 9));
        assert!(update_record(&mut r, 2, 6));
        assert!(!update_record(&mut r, 2, 4));
        assert!(update_record(&mut r, 3, 100));
        assert_eq!(r, (3, 100));
        // States 4 and 6 keep the lower value.
        let mut t = (4, 50);
        assert!(update_record(&mut t, 4, 40));
        assert!(!update_record(&mut t, 4, 45));
    }

    #[test]
    fn the_score_natives_read_and_write_the_records() {
        let mut world = World::default();
        world.mission.records = vec![(0, 0); 9];
        let rec = run(&mut world, 4, 38, [2, 0]);
        assert_eq!(rec as u32, RECORD + 2);
        assert_eq!(run(&mut world, 4, 35, [rec, 0]), 0);
        // A missing index hands out no record.
        assert_eq!(run(&mut world, 4, 38, [40, 0]), 0);
        world.mission.records[2] = (3, 77);
        assert_eq!(run(&mut world, 4, 36, [rec, 0]), 77);
    }

    #[test]
    fn struggle_counts_stop_at_99() {
        let mut world = World::default();
        assert_eq!(run(&mut world, 4, 42, [1, 0]), 1);
        world.mission.struggle[3] = 99;
        assert_eq!(run(&mut world, 4, 42, [1, 0]), 99);
        assert_eq!(run(&mut world, 4, 42, [2, 1]), 1);
        assert_eq!(world.mission.struggle[7], 1);
    }

    #[test]
    fn the_lock_answers_and_the_calls_wait_for_the_host() {
        let mut world = World::default();
        assert_eq!(run(&mut world, 4, 55, [0, 0]), 0);
        run(&mut world, 4, 54, [0, 0]);
        assert_eq!(run(&mut world, 4, 55, [0, 0]), 1);
        run(&mut world, 4, 16, [-1, 0]);
        run(&mut world, 4, 11, [0, 0]);
        assert_eq!(
            world.mission.calls,
            [MissionCall::DeadBoss(-1), MissionCall::Failed]
        );
    }

    #[test]
    fn a_reserved_signal_waits_in_the_shared_store() {
        let mut world = World::default();
        world.objects = vec![Some(Box::new(Object::bare(0)))];
        let mut header = vec![0u8; 44];
        header[..4].copy_from_slice(b"test");
        for at in [16, 20, 24] {
            header[at..at + 4].copy_from_slice(&64u32.to_le_bytes());
        }
        let mut inst = Instance::new(0, &header).unwrap();
        let mut th = Thread::new(&inst, 0, 0, &[]);
        let base = inst.work_base();
        let mut memory = Memory::new(&mut inst, &mut th);
        memory.write_u32(base + 4, crate::world::object_handle(0));
        let mut args = [Slot::default(); 16];
        args[0] = Slot::address(base);
        args[1] = Slot::int(20);
        args[2] = Slot::int(7);
        let mut me = Object::bare(9);
        let mut ctx = Ctx {
            world: &mut world,
            me: &mut me,
            env: &NullEnv,
        };
        lookup(1, 142).unwrap()(&mut ctx, &mut memory, &mut args).unwrap();
        assert_eq!(
            world.teamwork.lock().unwrap().reserved,
            [ReservedSignal {
                object: 0,
                code: 20,
                argument: 7
            }]
        );
    }

    #[test]
    fn a_script_posts_a_signal_with_its_argument() {
        let mut world = World::default();
        run(&mut world, 1, 41, [4, 1036]);
        assert!(matches!(
            world.events.as_slice(),
            [Event::Signal {
                code: 4,
                argument: 1036
            }]
        ));
    }
}

/// The mission's gauges are kept in the store every script shares.
fn with_gauges<T>(
    ctx: &mut Ctx<'_>,
    f: impl FnOnce(&mut crate::world::Teamwork) -> T,
) -> Option<T> {
    ctx.world.teamwork.lock().ok().map(|mut t| f(&mut t))
}

/// 4:8 FUN_140433740 -> FUN_1403fa310: gauge `args[1]` takes the value.
fn set_gauge(ctx: &mut Ctx<'_>, _: &mut Memory<'_>, args: &mut Args) -> Result<(), Fault> {
    let (value, index) = (args[0].as_float(), args[1].as_int());
    with_gauges(ctx, |t| t.set_gauge(index, value));
    Ok(())
}

/// 4:9 FUN_140433750 -> FUN_1403fbcb0: gauge `args[1]` moves by the value.
/// [I] Below a frame time threshold the executable scales the change for
/// PO01_MS501, TT12_WORK_BOX, HB32_FM_VEX, TR04_MS104/TR07_MS203 and
/// EH15_MS104; not carried over.
fn add_gauge(ctx: &mut Ctx<'_>, _: &mut Memory<'_>, args: &mut Args) -> Result<(), Fault> {
    let (delta, index) = (args[0].as_float(), args[1].as_int());
    with_gauges(ctx, |t| {
        if let Some(g) = t.gauge(index) {
            t.set_gauge(index, g.value + delta);
        }
    });
    Ok(())
}

/// 4:10 FUN_140433760: gauge `args[1]` takes its maximum times the ratio.
fn set_gauge_ratio(ctx: &mut Ctx<'_>, _: &mut Memory<'_>, args: &mut Args) -> Result<(), Fault> {
    let (ratio, index) = (args[0].as_float(), args[1].as_int());
    with_gauges(ctx, |t| {
        if let Some(g) = t.gauge(index) {
            t.set_gauge(index, g.max as f32 * ratio);
        }
    });
    Ok(())
}

/// 4:19 FUN_1404337a0: gauge `args[3]` takes a first value, a maximum and
/// a warning level (vtable +0x30, FUN_1403fa410).
fn define_gauge(ctx: &mut Ctx<'_>, _: &mut Memory<'_>, args: &mut Args) -> Result<(), Fault> {
    let (first, max, warning, index) = (
        args[0].as_int(),
        args[1].as_int() as u32,
        args[2].as_int(),
        args[3].as_int(),
    );
    with_gauges(ctx, |t| t.define_gauge(index, first, max, warning));
    Ok(())
}

/// 4:12 FUN_140433770 -> FUN_1403fb690: how full gauge `args[0]` is.
fn gauge_ratio(ctx: &mut Ctx<'_>, _: &mut Memory<'_>, args: &mut Args) -> Result<(), Fault> {
    let index = args[0].as_int();
    let ratio = with_gauges(ctx, |t| t.gauge_ratio(index)).unwrap_or(0.);
    args[0] = Slot::float(ratio);
    Ok(())
}

#[cfg(test)]
mod gauge_tests {
    use crate::world::{GAUGE_EMPTY, GAUGE_FULL, Gauge, Teamwork};

    #[test]
    fn a_gauge_holds_within_its_range_and_signals_its_ends() {
        let mut t = Teamwork {
            gauges: vec![Gauge {
                index: 1,
                value: 100.,
                max: 100,
                warning: 20,
                first: 100,
                warned: false,
            }],
            ..Default::default()
        };
        t.set_gauge(1, 40.);
        assert_eq!(t.gauge_ratio(1), 0.4);
        assert!(t.gauge_signals.is_empty());
        t.set_gauge(1, -5.);
        assert_eq!(t.gauge(1).unwrap().value, 0.);
        assert_eq!(t.gauge_signals, vec![(GAUGE_EMPTY, 1)]);
        // Empty again: no second signal.
        t.set_gauge(1, 0.);
        t.set_gauge(1, 150.);
        assert_eq!(t.gauge(1).unwrap().value, 100.);
        assert_eq!(t.gauge_signals, vec![(GAUGE_EMPTY, 1), (GAUGE_FULL, 1)]);
        // No such gauge: nothing.
        t.set_gauge(0, 10.);
        assert_eq!(t.gauge_ratio(0), 0.);
    }

    #[test]
    fn a_draining_gauge_warns_at_its_level_and_a_filling_one_above_it() {
        let gauge = |first, warning| Gauge {
            index: 0,
            value: first as f32,
            max: 100,
            warning,
            first,
            warned: false,
        };
        let mut t = Teamwork {
            gauges: vec![gauge(100, 20)],
            ..Default::default()
        };
        t.set_gauge(0, 21.);
        assert!(!t.gauge(0).unwrap().warned);
        t.set_gauge(0, 20.);
        assert!(t.gauge(0).unwrap().warned);
        t.set_gauge(0, 60.);
        assert!(!t.gauge(0).unwrap().warned);
        t.gauges = vec![gauge(0, 80)];
        t.set_gauge(0, 79.);
        assert!(!t.gauge(0).unwrap().warned);
        t.set_gauge(0, 80.);
        assert!(t.gauge(0).unwrap().warned);
        // 4:19 redefines the levels; the value stays.
        t.define_gauge(0, 100, 0x4000_0000 | 200, 10);
        let g = t.gauge(0).unwrap();
        assert_eq!((g.first, g.max, g.warning, g.value), (100, 200, 10, 80.));
    }
}

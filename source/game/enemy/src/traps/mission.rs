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
        (0, 19) => worldflag_set,
        (1, 196) => area_entrance,
        (1, 298) => worldwork_get,
        (1, 299) => set_next_entrance,
        (4, 5) => set_count,
        (4, 6) => increment_count,
        (4, 20) => decrement_count,
        (4, 41) => add_count,
        (4, 18) => set_count_param,
        (4, 29) => get_count,
        (4, 44) => disable_count,
        (4, 30) => get_max_combo,
        (4, 33) => add_combo,
        (4, 43) => set_max_combo,
        (4, 13) => pause_timer,
        (4, 24) => cancel_pause_timer,
        (4, 17) => set_timer_param,
        (4, 26) => get_timer,
        (4, 40) => get_timer_second,
        (4, 49) => disable_timer,
        (4, 39) => set_watch,
        (4, 45) => disable_watch,
        (4, 4) => information,
        (4, 7) => restart_timer,
        (4, 14) => activate_2d,
        (4, 15) => deactivate_2d,
        (4, 21) => is_activate_2d,
        (4, 23) => reset_pause_mode,
        (4, 25) => start_combo,
        (4, 27) => stop_combo,
        (4, 28) => gauge_warning_ratio,
        (4, 31) => get_combo,
        (4, 32) => mission_return,
        (4, 34) => is_gauge_warning,
        (4, 46) => set_count_warning_se,
        (4, 47) => warning_timer,
        (4, 48) => set_count_figure,
        (4, 50) => warning_count,
        (4, 51) => set_combo_param,
        (4, 52) => warning_combo,
        (4, 53) => set_combo_warning_se,
        (4, 57) => warning_gauge,
        (4, 58) => reset_warning_count,
        _ => return None,
    })
}

/// 0:19 FUN_14041dcc0: world event `args[0]` is marked and queued; the
/// host owns the bits.
fn worldflag_set(ctx: &mut Ctx<'_>, _: &mut Memory<'_>, args: &mut Args) -> Result<(), Fault> {
    let id = args[0].as_int();
    if let Ok(id) = u8::try_from(id) {
        ctx.world.mission.world_events.push(id);
    }
    Ok(())
}

/// 1:196 FUN_14042e3d0: the current place's door.
fn area_entrance(_: &mut Ctx<'_>, _: &mut Memory<'_>, args: &mut Args) -> Result<(), Fault> {
    args[0] = Slot::int(i32::from(crate::world::place().entrance));
    Ok(())
}

/// 1:298 FUN_1404317c0: the world work's address (FUN_1403f7d80).
fn worldwork_get(_: &mut Ctx<'_>, _: &mut Memory<'_>, args: &mut Args) -> Result<(), Fault> {
    args[0] = Slot::address(crate::world::WORLD_WORK);
    Ok(())
}

/// 1:299 FUN_14042e500: a jump of kind 3 goes on to the next door here.
fn set_next_entrance(_: &mut Ctx<'_>, _: &mut Memory<'_>, _: &mut Args) -> Result<(), Fault> {
    crate::world::set_next_entrance();
    Ok(())
}

/// The mission's counts are kept in the store every script shares.
fn with_counts<T>(
    ctx: &mut Ctx<'_>,
    f: impl FnOnce(&mut crate::world::Teamwork) -> T,
) -> Option<T> {
    ctx.world.teamwork.lock().ok().map(|mut t| f(&mut t))
}

/// A native that wants a mission (FUN_1403a3b50).
fn with_mission(ctx: &mut Ctx<'_>, f: impl FnOnce(&mut crate::world::Teamwork)) {
    with_counts(ctx, |t| {
        if t.life.exists {
            f(t)
        }
    });
}

/// A native that wants a mission not ended (FUN_1403a39f0).
fn with_running(ctx: &mut Ctx<'_>, f: impl FnOnce(&mut crate::world::Teamwork)) {
    with_counts(ctx, |t| {
        if t.life.running() {
            f(t)
        }
    });
}

/// A count's value, 0 when there is none (FUN_1403fb640).
fn count_value(t: &crate::world::Teamwork, index: i32) -> i32 {
    t.defined_count(index).map_or(0, |c| c.value)
}

/// A change of a count a record made, while the mission runs.
fn change_count(ctx: &mut Ctx<'_>, index: i32, f: impl FnOnce(i32) -> i32) {
    with_running(ctx, |t| {
        if t.defined_count(index).is_some() {
            let v = f(count_value(t, index));
            t.set_count(index, v);
        }
    });
}

/// A word of the combo counter a record made, 0 without one (FUN_1403fb600,
/// FUN_1403fb750).
fn combo_word(t: &crate::world::Teamwork, f: impl FnOnce(&crate::world::Combo) -> i32) -> i32 {
    if t.life.exists && t.combo.defined {
        f(&t.combo)
    } else {
        0
    }
}

/// 4:5 FUN_140433670: count `args[1]` takes the value.
fn set_count(ctx: &mut Ctx<'_>, _: &mut Memory<'_>, args: &mut Args) -> Result<(), Fault> {
    let (value, index) = (args[0].as_int(), args[1].as_int());
    change_count(ctx, index, |_| value);
    Ok(())
}

/// 4:6 FUN_140433680: count `args[0]` goes up by one.
fn increment_count(ctx: &mut Ctx<'_>, _: &mut Memory<'_>, args: &mut Args) -> Result<(), Fault> {
    let index = args[0].as_int();
    change_count(ctx, index, |v| v + 1);
    Ok(())
}

/// 4:20 FUN_140433690: count `args[0]` goes down by one.
fn decrement_count(ctx: &mut Ctx<'_>, _: &mut Memory<'_>, args: &mut Args) -> Result<(), Fault> {
    let index = args[0].as_int();
    change_count(ctx, index, |v| v - 1);
    Ok(())
}

/// 4:41 FUN_1404336e0: count `args[1]` moves by `args[0]`.
fn add_count(ctx: &mut Ctx<'_>, _: &mut Memory<'_>, args: &mut Args) -> Result<(), Fault> {
    let (n, index) = (args[0].as_int(), args[1].as_int());
    change_count(ctx, index, |v| v + n);
    Ok(())
}

/// 4:18 FUN_1404336a0: count `args[3]`'s first value, maximum and warning
/// level (vtable +0x30, FUN_1403fa440).
fn set_count_param(ctx: &mut Ctx<'_>, _: &mut Memory<'_>, args: &mut Args) -> Result<(), Fault> {
    let (first, max, warning, index) = (
        args[0].as_int(),
        args[1].as_int() as u32,
        args[2].as_int(),
        args[3].as_int(),
    );
    with_running(ctx, |t| {
        if t.defined_count(index).is_some() {
            t.define_count(index, first, max, warning);
        }
    });
    Ok(())
}

/// 4:29 FUN_1404336c0 -> FUN_1403fb640: count `args[0]`'s value.
fn get_count(ctx: &mut Ctx<'_>, _: &mut Memory<'_>, args: &mut Args) -> Result<(), Fault> {
    let index = args[0].as_int();
    let v = with_counts(ctx, |t| count_value(t, index)).unwrap_or(0);
    args[0] = Slot::int(v);
    Ok(())
}

/// 4:44 FUN_1404336f0 -> FUN_1403fa070: count `args[0]` is taken down
/// and stays down (+0x18 bit 4).
fn disable_count(ctx: &mut Ctx<'_>, _: &mut Memory<'_>, args: &mut Args) -> Result<(), Fault> {
    let index = args[0].as_int();
    with_mission(ctx, |t| {
        if let Some(c) = usize::try_from(index)
            .ok()
            .and_then(|i| t.counts.get_mut(i))
            .filter(|c| c.defined)
        {
            c.shown = false;
            c.disabled = true;
        }
    });
    Ok(())
}

/// 4:13 FUN_1404335d0: the clock's pause bit (DAT_140abb854 |= 2).
fn pause_timer(ctx: &mut Ctx<'_>, _: &mut Memory<'_>, _: &mut Args) -> Result<(), Fault> {
    with_counts(ctx, |t| t.timer.paused = true);
    Ok(())
}

/// 4:24 FUN_1404335e0 -> FUN_140157110(2).
fn cancel_pause_timer(ctx: &mut Ctx<'_>, _: &mut Memory<'_>, _: &mut Args) -> Result<(), Fault> {
    with_counts(ctx, |t| t.timer.paused = false);
    Ok(())
}

/// 4:17 FUN_1404335b0 -> vtable +0x30 (FUN_1403fa410): timer `args[3]`'s
/// first value, maximum (when not 0) and warning level; the clock is not
/// restarted.
fn set_timer_param(ctx: &mut Ctx<'_>, _: &mut Memory<'_>, args: &mut Args) -> Result<(), Fault> {
    let (first, max, warning, index) = (
        args[0].as_int(),
        args[1].as_int() as u32,
        args[2].as_int(),
        args[3].as_int(),
    );
    if index == 0 {
        with_running(ctx, |t| {
            let m = &mut t.timer;
            if !m.defined {
                return;
            }
            m.first = first;
            m.warning = warning;
            if max != 0 {
                m.max = (max & 0xbfff_ffff) as i32;
            }
        });
    }
    Ok(())
}

/// The readout's frames (FUN_1403fb790 -> FUN_1403fa0a0: DAT_140abb860),
/// 0 without a timer.
fn timer_frames(t: &crate::world::Teamwork, index: i32) -> i32 {
    if index == 0 && t.timer.defined {
        t.timer.shown_frames
    } else {
        0
    }
}

/// 4:26 FUN_1404335f0: the timer's frames.
fn get_timer(ctx: &mut Ctx<'_>, _: &mut Memory<'_>, args: &mut Args) -> Result<(), Fault> {
    let index = args[0].as_int();
    let v = with_counts(ctx, |t| timer_frames(t, index)).unwrap_or(0);
    args[0] = Slot::int(v);
    Ok(())
}

/// 4:40 FUN_140433610 -> FUN_1403fb7e0: its whole seconds, rounded up.
fn get_timer_second(ctx: &mut Ctx<'_>, _: &mut Memory<'_>, args: &mut Args) -> Result<(), Fault> {
    let index = args[0].as_int();
    let v = with_counts(ctx, |t| timer_frames(t, index)).unwrap_or(0);
    args[0] = Slot::int(((v as u32).wrapping_add(59) / 60) as i32);
    Ok(())
}

/// 4:49 FUN_140433640 -> FUN_1403fa070: the timer is taken down.
fn disable_timer(ctx: &mut Ctx<'_>, _: &mut Memory<'_>, args: &mut Args) -> Result<(), Fault> {
    if args[0].as_int() == 0 {
        with_mission(ctx, |t| {
            if t.timer.defined {
                t.timer.shown = false;
                t.timer.disabled = true;
            }
        });
    }
    Ok(())
}

/// 4:39 FUN_140433650: watch `args[1]`'s value (+0x40) becomes `args[0]`
/// when a record made it. A readout already shown keeps the value it was
/// shown with (FUN_1403fb100 copies it).
fn set_watch(ctx: &mut Ctx<'_>, _: &mut Memory<'_>, args: &mut Args) -> Result<(), Fault> {
    let (value, index) = (args[0].as_int(), args[1].as_int());
    if index == 0 {
        with_mission(ctx, |t| {
            if t.watch.defined {
                t.watch.value = value;
            }
        });
    }
    Ok(())
}

/// 4:45 FUN_140433660 -> FUN_1403fa070: watch `args[0]` is taken down
/// (hidden when shown) and not shown again.
fn disable_watch(ctx: &mut Ctx<'_>, _: &mut Memory<'_>, args: &mut Args) -> Result<(), Fault> {
    if args[0].as_int() == 0 {
        with_mission(ctx, |t| {
            if t.watch.defined {
                t.watch.shown = false;
                t.watch.disabled = true;
            }
        });
    }
    Ok(())
}

/// 4:30 FUN_140433850 -> FUN_1403fb750(0): the combo counter's best.
fn get_max_combo(ctx: &mut Ctx<'_>, _: &mut Memory<'_>, args: &mut Args) -> Result<(), Fault> {
    let v = with_counts(ctx, |t| combo_word(t, |c| c.best)).unwrap_or(0);
    args[0] = Slot::int(v);
    Ok(())
}

/// 4:33 FUN_140433890 -> FUN_1403fa790: the combo grows by `args[0]` and
/// holds for `args[1]` frames.
fn add_combo(ctx: &mut Ctx<'_>, _: &mut Memory<'_>, args: &mut Args) -> Result<(), Fault> {
    let (n, hold) = (args[0].as_int(), args[1].as_float());
    with_running(ctx, |t| {
        if t.combo.defined {
            t.add_combo(n, hold)
        }
    });
    Ok(())
}

/// 4:43 FUN_1404338a0 -> FUN_1403fa8b0: the combo counter's best is at
/// least `args[0]` (the counter `args[1]` names; there is one); a new best
/// checks the warning and raises its level.
fn set_max_combo(ctx: &mut Ctx<'_>, _: &mut Memory<'_>, args: &mut Args) -> Result<(), Fault> {
    let (v, index) = (args[0].as_int(), args[1].as_int());
    if index == 0 {
        with_mission(ctx, |t| {
            if t.combo.defined {
                t.set_max_combo(v)
            }
        });
    }
    Ok(())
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

/// 4:3 FUN_1404334c0. Each of the four ends (4:3, 4:11, 4:16, 4:22) runs
/// the end sequence at once (+4 bits 2 and 4, the clock stopped); what
/// follows is the host's.
fn complete(ctx: &mut Ctx<'_>, _: &mut Memory<'_>, args: &mut Args) -> Result<(), Fault> {
    with_counts(ctx, |t| t.end_mission());
    let call = MissionCall::Complete(args[0].as_int());
    ctx.world.mission.calls.push(call);
    Ok(())
}

/// 4:11 thunk_FUN_1403a3800.
fn failed(ctx: &mut Ctx<'_>, _: &mut Memory<'_>, _: &mut Args) -> Result<(), Fault> {
    with_counts(ctx, |t| t.end_mission());
    ctx.world.mission.calls.push(MissionCall::Failed);
    Ok(())
}

/// 4:16 FUN_1404334d0.
fn dead_boss(ctx: &mut Ctx<'_>, _: &mut Memory<'_>, args: &mut Args) -> Result<(), Fault> {
    with_counts(ctx, |t| t.end_mission());
    let call = MissionCall::DeadBoss(args[0].as_int());
    ctx.world.mission.calls.push(call);
    Ok(())
}

/// 4:22 FUN_1404334f0.
fn exit(ctx: &mut Ctx<'_>, _: &mut Memory<'_>, args: &mut Args) -> Result<(), Fault> {
    with_counts(ctx, |t| t.end_mission());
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

/// 4:4 FUN_1404334b0 -> FUN_1403a3f60 (`YS::MISSION::ShowInformation`): a
/// message for the information bar. 0 asks for the mission's own objective
/// and nothing without a mission; below 0 nothing. [I] Which id reaches
/// the message lookup (FUN_1403ad9a0) for 0 is not visible in the
/// decompiler; the host gives the objective.
fn information(ctx: &mut Ctx<'_>, _: &mut Memory<'_>, args: &mut Args) -> Result<(), Fault> {
    let id = args[0].as_int();
    let mission = ctx.world.teamwork.lock().is_ok_and(|t| t.life.exists);
    if id > 0 || (id == 0 && mission) {
        ctx.world.mission.calls.push(MissionCall::Information(id));
    }
    Ok(())
}

/// 4:7 FUN_1404335a0: timer `args[1]` starts again from `args[0]` seconds
/// (see [`crate::world::Timer::restart`]).
fn restart_timer(ctx: &mut Ctx<'_>, _: &mut Memory<'_>, args: &mut Args) -> Result<(), Fault> {
    let (first, index) = (args[0].as_int(), args[1].as_int());
    if index == 0 {
        with_running(ctx, |t| {
            if t.timer.defined {
                t.timer.restart(first);
            }
        });
    }
    Ok(())
}

/// 4:47 FUN_140433630: timer `args[0]`'s warning look.
fn warning_timer(ctx: &mut Ctx<'_>, _: &mut Memory<'_>, args: &mut Args) -> Result<(), Fault> {
    let index = args[0].as_int();
    with_mission(ctx, |t| t.warn_timer(index));
    Ok(())
}

/// 4:14 thunk_FUN_1403fb1c0: the mission's widgets up (again).
fn activate_2d(ctx: &mut Ctx<'_>, _: &mut Memory<'_>, _: &mut Args) -> Result<(), Fault> {
    with_counts(ctx, |t| t.activate_widgets());
    Ok(())
}

/// 4:15 thunk_FUN_1403fb4d0: the mission's widgets down.
fn deactivate_2d(ctx: &mut Ctx<'_>, _: &mut Memory<'_>, _: &mut Args) -> Result<(), Fault> {
    with_counts(ctx, |t| t.deactivate_widgets());
    Ok(())
}

/// 4:21 FUN_140433530 -> FUN_1403fb840: the widgets are up (+4 bit 0).
fn is_activate_2d(ctx: &mut Ctx<'_>, _: &mut Memory<'_>, args: &mut Args) -> Result<(), Fault> {
    let up = with_counts(ctx, |t| t.life.exists && t.life.widgets_up).unwrap_or(false);
    args[0] = Slot::int(i32::from(up));
    Ok(())
}

/// 4:23 thunk_FUN_1403a3e90: with a mission, the host clears its kind's
/// pause menu entry.
fn reset_pause_mode(ctx: &mut Ctx<'_>, _: &mut Memory<'_>, _: &mut Args) -> Result<(), Fault> {
    if ctx.world.teamwork.lock().is_ok_and(|t| t.life.exists) {
        ctx.world.mission.calls.push(MissionCall::ResetPauseMode);
    }
    Ok(())
}

/// 4:32 thunk_FUN_1403a3ec0: the failed state lifted. Here: +4 bit 4 and
/// the mission lock (DAT_142a10500 bit 0); the status bit, the battle
/// state and the pause entry are the host's. [O] +4 bit 2 stays set, so
/// the natives that want a running mission stay off.
fn mission_return(ctx: &mut Ctx<'_>, _: &mut Memory<'_>, _: &mut Args) -> Result<(), Fault> {
    with_counts(ctx, |t| t.life.ending = false);
    ctx.world.mission.locked = false;
    ctx.world.mission.calls.push(MissionCall::Return);
    Ok(())
}

/// 4:46 FUN_140433700: count `args[1]`'s warning sound becomes `args[0]`.
fn set_count_warning_se(
    ctx: &mut Ctx<'_>,
    _: &mut Memory<'_>,
    args: &mut Args,
) -> Result<(), Fault> {
    let (sound, index) = (args[0].as_int(), args[1].as_int());
    with_mission(ctx, |t| t.set_count_warning_se(index, sound));
    Ok(())
}

/// 4:48 FUN_140433710: digit `args[0]` (0 the ones) of count `args[2]`
/// becomes `args[1]`.
fn set_count_figure(ctx: &mut Ctx<'_>, _: &mut Memory<'_>, args: &mut Args) -> Result<(), Fault> {
    let (place, digit, index) = (args[0].as_int(), args[1].as_int(), args[2].as_int());
    with_mission(ctx, |t| t.set_count_digit(index, place, digit));
    Ok(())
}

/// 4:50 FUN_140433720: count `args[0]`'s warning on.
fn warning_count(ctx: &mut Ctx<'_>, _: &mut Memory<'_>, args: &mut Args) -> Result<(), Fault> {
    let index = args[0].as_int();
    with_mission(ctx, |t| t.warn_count(index, true));
    Ok(())
}

/// 4:58 FUN_140433730: count `args[0]`'s warning off.
fn reset_warning_count(
    ctx: &mut Ctx<'_>,
    _: &mut Memory<'_>,
    args: &mut Args,
) -> Result<(), Fault> {
    let index = args[0].as_int();
    with_mission(ctx, |t| t.warn_count(index, false));
    Ok(())
}

/// 4:25 FUN_140433830 -> FUN_1403fa790(1): the combo counter goes up by
/// one and holds for `args[0]` frames.
fn start_combo(ctx: &mut Ctx<'_>, _: &mut Memory<'_>, args: &mut Args) -> Result<(), Fault> {
    let hold = args[0].as_float();
    with_running(ctx, |t| {
        if t.combo.defined {
            t.add_combo(1, hold)
        }
    });
    Ok(())
}

/// 4:27 FUN_140433840 -> FUN_1403fa860: the combo counter drops back.
fn stop_combo(ctx: &mut Ctx<'_>, _: &mut Memory<'_>, _: &mut Args) -> Result<(), Fault> {
    with_running(ctx, |t| {
        if t.combo.defined {
            t.reset_combo()
        }
    });
    Ok(())
}

/// 4:31 FUN_140433870 -> FUN_1403fb600(0): the combo counter's hits.
fn get_combo(ctx: &mut Ctx<'_>, _: &mut Memory<'_>, args: &mut Args) -> Result<(), Fault> {
    let v = with_counts(ctx, |t| combo_word(t, |c| c.value)).unwrap_or(0);
    args[0] = Slot::int(v);
    Ok(())
}

/// 4:51 FUN_1404338b0: the combo counter (`args[3]`; there is one) takes a
/// first value, maximum and warning level (vtable +0x30).
fn set_combo_param(ctx: &mut Ctx<'_>, _: &mut Memory<'_>, args: &mut Args) -> Result<(), Fault> {
    let (first, max, warning, index) = (
        args[0].as_int(),
        args[1].as_int() as u32,
        args[2].as_int(),
        args[3].as_int(),
    );
    if index == 0 {
        with_running(ctx, |t| {
            if t.combo.defined {
                t.define_combo(first, max, warning)
            }
        });
    }
    Ok(())
}

/// 4:52 FUN_1404338d0: the combo counter's (`args[0]`) warning on.
fn warning_combo(ctx: &mut Ctx<'_>, _: &mut Memory<'_>, args: &mut Args) -> Result<(), Fault> {
    if args[0].as_int() == 0 {
        with_mission(ctx, |t| t.warn_combo());
    }
    Ok(())
}

/// 4:53 FUN_1404338e0: the combo counter's (`args[1]`) warning sound.
fn set_combo_warning_se(
    ctx: &mut Ctx<'_>,
    _: &mut Memory<'_>,
    args: &mut Args,
) -> Result<(), Fault> {
    let (sound, index) = (args[0].as_int(), args[1].as_int());
    if index == 0 {
        with_mission(ctx, |t| {
            if t.combo.defined {
                t.combo.warning_se = sound;
            }
        });
    }
    Ok(())
}

/// 4:28 FUN_1404337c0 -> FUN_1403fb6f0: gauge `args[0]`'s warning level
/// over its maximum.
fn gauge_warning_ratio(
    ctx: &mut Ctx<'_>,
    _: &mut Memory<'_>,
    args: &mut Args,
) -> Result<(), Fault> {
    let index = args[0].as_int();
    let ratio = with_counts(ctx, |t| {
        if t.life.exists {
            t.gauge_warning_ratio(index)
        } else {
            0.
        }
    })
    .unwrap_or(0.);
    args[0] = Slot::float(ratio);
    Ok(())
}

/// 4:34 FUN_1404337f0 -> FUN_1403fb8c0: gauge `args[0]`'s warning is on.
fn is_gauge_warning(ctx: &mut Ctx<'_>, _: &mut Memory<'_>, args: &mut Args) -> Result<(), Fault> {
    let index = args[0].as_int();
    let on = with_counts(ctx, |t| {
        t.life.exists && t.gauge(index).is_some_and(|g| g.warned)
    })
    .unwrap_or(false);
    args[0] = Slot::int(i32::from(on));
    Ok(())
}

/// 4:57 FUN_140433820: gauge `args[1]`'s warning on (`args[0]` not 0) or
/// off.
fn warning_gauge(ctx: &mut Ctx<'_>, _: &mut Memory<'_>, args: &mut Args) -> Result<(), Fault> {
    let (on, index) = (args[0].as_int() != 0, args[1].as_int());
    with_mission(ctx, |t| t.warn_gauge(index, on));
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
/// [U] The executable also wants mission +0x6a0 to be 0 here; what sets
/// it is not traced.
fn set_gauge(ctx: &mut Ctx<'_>, _: &mut Memory<'_>, args: &mut Args) -> Result<(), Fault> {
    let (value, index) = (args[0].as_float(), args[1].as_int());
    with_running(ctx, |t| t.set_gauge(index, value));
    Ok(())
}

/// 4:9 FUN_140433750 -> FUN_1403fbcb0: gauge `args[1]` moves by the value.
/// [I] Below a frame time threshold the executable scales the change for
/// PO01_MS501, TT12_WORK_BOX, HB32_FM_VEX, TR04_MS104/TR07_MS203 and
/// EH15_MS104; not carried over.
fn add_gauge(ctx: &mut Ctx<'_>, _: &mut Memory<'_>, args: &mut Args) -> Result<(), Fault> {
    let (delta, index) = (args[0].as_float(), args[1].as_int());
    with_running(ctx, |t| {
        if let Some(g) = t.gauge(index) {
            t.set_gauge(index, g.value + delta);
        }
    });
    Ok(())
}

/// 4:10 FUN_140433760: gauge `args[1]` takes its maximum times the ratio.
fn set_gauge_ratio(ctx: &mut Ctx<'_>, _: &mut Memory<'_>, args: &mut Args) -> Result<(), Fault> {
    let (ratio, index) = (args[0].as_float(), args[1].as_int());
    with_running(ctx, |t| {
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
    with_running(ctx, |t| t.define_gauge(index, first, max, warning));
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
                shown: true,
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
            shown: true,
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

#[cfg(test)]
mod count_tests {
    use super::*;
    use crate::env::NullEnv;
    use crate::script::{Instance, Thread};
    use crate::world::{COUNT_EMPTY, COUNT_FULL, Object, World};

    fn call(world: &mut World, table: u16, index: u16, a: &[Slot]) -> Slot {
        let mut header = vec![0u8; 44];
        header[..4].copy_from_slice(b"test");
        for at in [16, 20, 24] {
            header[at..at + 4].copy_from_slice(&64u32.to_le_bytes());
        }
        let mut inst = Instance::new(0, &header).unwrap();
        let mut th = Thread::new(&inst, 0, 0, &[]);
        let mut memory = Memory::new(&mut inst, &mut th);
        let mut args = [Slot::default(); 16];
        args[..a.len()].copy_from_slice(a);
        let mut me = Object::bare(0);
        let mut ctx = Ctx {
            world,
            me: &mut me,
            env: &NullEnv,
        };
        lookup(table, index).unwrap()(&mut ctx, &mut memory, &mut args).unwrap();
        args[0]
    }

    fn int(v: i32) -> Slot {
        Slot::int(v)
    }

    /// A world whose mission is loaded and running.
    fn mission_world() -> World {
        let world = World::default();
        world.teamwork.lock().unwrap().life.exists = true;
        world
    }

    #[test]
    fn a_count_holds_in_range_and_signals_its_ends_when_shown() {
        let mut world = mission_world();
        {
            let mut t = world.teamwork.lock().unwrap();
            t.counts[0].defined = true;
            t.define_count(0, 0, 99_999, 0);
            t.counts[0].shown = true;
        }
        call(&mut world, 4, 5, &[int(30), int(0)]);
        call(&mut world, 4, 41, &[int(12), int(0)]);
        call(&mut world, 4, 6, &[int(0)]);
        assert_eq!(call(&mut world, 4, 29, &[int(0)]).as_int(), 43);
        call(&mut world, 4, 5, &[int(-4), int(0)]);
        assert_eq!(call(&mut world, 4, 29, &[int(0)]).as_int(), 0);
        call(&mut world, 4, 5, &[int(200_000), int(0)]);
        assert_eq!(call(&mut world, 4, 29, &[int(0)]).as_int(), 99_999);
        let t = world.teamwork.lock().unwrap();
        assert_eq!(t.gauge_signals, vec![(COUNT_EMPTY, 0), (COUNT_FULL, 0)]);
    }

    #[test]
    fn a_count_param_keeps_the_maximum_when_zero_and_a_disabled_count_is_silent() {
        let mut world = mission_world();
        {
            let mut t = world.teamwork.lock().unwrap();
            t.counts[1].defined = true;
            t.define_count(1, 0, 99_999, 0);
            t.counts[1].shown = true;
        }
        // The Coliseum's high score row: first 0, maximum kept, warning at
        // the record + 1.
        call(&mut world, 4, 18, &[int(0), int(0), int(501), int(1)]);
        let c = world.teamwork.lock().unwrap().counts[1];
        assert_eq!((c.max, c.warning, c.value), (99_999, 501, 0));
        call(&mut world, 4, 5, &[int(600), int(1)]);
        assert!(world.teamwork.lock().unwrap().counts[1].warned);
        call(&mut world, 4, 44, &[int(1)]);
        call(&mut world, 4, 5, &[int(0), int(1)]);
        assert!(world.teamwork.lock().unwrap().gauge_signals.is_empty());
        // No such count: nothing, and 0 back.
        call(&mut world, 4, 5, &[int(3), int(7)]);
        assert_eq!(call(&mut world, 4, 29, &[int(7)]).as_int(), 0);
    }

    #[test]
    fn the_combo_keeps_its_best_and_drops_when_its_hold_runs_out() {
        let mut world = mission_world();
        {
            let mut t = world.teamwork.lock().unwrap();
            t.combo.defined = true;
            t.combo.max = 99;
        }
        for _ in 0..3 {
            call(&mut world, 4, 33, &[int(1), Slot::float(600.)]);
        }
        assert_eq!(call(&mut world, 4, 30, &[]).as_int(), 3);
        {
            let mut t = world.teamwork.lock().unwrap();
            t.combo_tick(599.);
            assert_eq!(t.combo.value, 3);
            t.combo_tick(1.);
            assert_eq!((t.combo.value, t.combo.best), (0, 3));
        }
        call(&mut world, 4, 43, &[int(10), int(0)]);
        assert_eq!(call(&mut world, 4, 30, &[]).as_int(), 10);
    }

    #[test]
    fn the_world_work_is_one_block_every_script_reads() {
        let mut world = World::default();
        let w = call(&mut world, 1, 298, &[]).value;
        assert_eq!(w, crate::world::WORLD_WORK);
        assert!(world.static_write(w + 4, 120));
        assert_eq!(world.static_read(w + 4), Some(120));
        assert_eq!(world.teamwork.lock().unwrap().world_work[1], 120);
        // Outside the block, or between its words: not the world work.
        assert_eq!(world.static_read(w + 2), None);
        assert_eq!(world.static_read(w + 0x40), None);
    }

    #[test]
    fn the_watch_takes_a_value_only_when_a_record_made_it_and_can_be_taken_down() {
        let mut world = mission_world();
        // No kind-9 record: neither native touches it.
        call(&mut world, 4, 39, &[int(3600), int(0)]);
        call(&mut world, 4, 45, &[int(0)]);
        assert_eq!(world.teamwork.lock().unwrap().watch, Default::default());
        // No mission: the same.
        world.teamwork.lock().unwrap().life.exists = false;
        world.teamwork.lock().unwrap().watch.defined = true;
        call(&mut world, 4, 39, &[int(3600), int(0)]);
        assert_eq!(world.teamwork.lock().unwrap().watch.value, 0);
        world.teamwork.lock().unwrap().life.exists = true;
        {
            let mut t = world.teamwork.lock().unwrap();
            t.watch.defined = true;
            t.watch.shown = true;
        }
        // The jobs' trigger 3: the best time (score type 4) goes on the
        // watch; another watch number is ignored.
        call(&mut world, 4, 39, &[int(2_345), int(0)]);
        call(&mut world, 4, 39, &[int(9), int(1)]);
        assert_eq!(world.teamwork.lock().unwrap().watch.value, 2_345);
        call(&mut world, 4, 45, &[int(0)]);
        let w = world.teamwork.lock().unwrap().watch;
        assert!(w.disabled && !w.shown);
    }

    /// A mission with a timer, two counts, a gauge and the combo counter,
    /// all defined and up, as a record would leave them.
    fn full_mission() -> World {
        let world = mission_world();
        {
            let mut t = world.teamwork.lock().unwrap();
            t.timer.defined = true;
            t.timer.first = 10;
            t.timer.max = 30;
            for i in 0..2 {
                t.counts[i].defined = true;
                t.define_count(i as i32, 0, 99_999, 0);
            }
            t.gauges = vec![crate::world::Gauge {
                index: 0,
                value: 50.,
                max: 100,
                first: 50,
                ..Default::default()
            }];
            t.combo.defined = true;
            t.define_combo(0, 99, 0);
            t.show_widgets();
        }
        world
    }

    #[test]
    fn the_widgets_come_down_and_go_back_up() {
        let mut world = full_mission();
        assert_eq!(call(&mut world, 4, 21, &[]).as_int(), 1);
        {
            let mut t = world.teamwork.lock().unwrap();
            assert!(t.timer.shown && t.timer.running && t.counts[1].shown && t.combo.shown);
            assert!(!t.counts[2].shown, "a count no record made stays down");
            t.set_gauge(0, 80.);
            for _ in 0..60 {
                t.timer.tick();
            }
        }
        call(&mut world, 4, 15, &[]);
        {
            let t = world.teamwork.lock().unwrap();
            assert!(!t.life.widgets_up && !t.life.widgets_held);
            assert!(
                !t.timer.shown && t.timer.paused,
                "the timer's hide pauses the clock"
            );
            assert!(!t.counts[0].shown && !t.gauges[0].shown && !t.combo.shown);
        }
        assert_eq!(call(&mut world, 4, 21, &[]).as_int(), 0);
        call(&mut world, 4, 14, &[]);
        let t = world.teamwork.lock().unwrap();
        assert!(t.life.widgets_up && t.counts[0].shown && t.combo.shown);
        // A gauge's show puts it back to its first value, the timer's starts
        // its clock again.
        assert_eq!(t.gauges[0].value, 50.);
        assert_eq!(t.timer.shown_frames, 600);
        assert!(!t.timer.paused);
    }

    #[test]
    fn widgets_taken_down_before_they_went_up_are_held() {
        let mut world = mission_world();
        call(&mut world, 4, 15, &[]);
        assert!(world.teamwork.lock().unwrap().life.widgets_held);
        // Without a mission neither native does anything.
        let mut none = World::default();
        call(&mut none, 4, 15, &[]);
        call(&mut none, 4, 14, &[]);
        assert_eq!(none.teamwork.lock().unwrap().life, Default::default());
    }

    #[test]
    fn a_count_warning_plays_its_sound_once_as_it_comes_on() {
        let mut world = full_mission();
        {
            let mut t = world.teamwork.lock().unwrap();
            t.define_count(0, 0, 99_999, 5);
        }
        call(&mut world, 4, 46, &[int(0x2a), int(0)]);
        call(&mut world, 4, 5, &[int(4), int(0)]);
        assert!(world.teamwork.lock().unwrap().sounds.is_empty());
        call(&mut world, 4, 5, &[int(5), int(0)]);
        call(&mut world, 4, 5, &[int(6), int(0)]);
        {
            let t = world.teamwork.lock().unwrap();
            assert!(t.counts[0].warned);
            assert_eq!(t.sounds, [0x2a]);
        }
        // 4:58 puts it off, 4:50 on again with the sound.
        call(&mut world, 4, 58, &[int(0)]);
        assert!(!world.teamwork.lock().unwrap().counts[0].warned);
        call(&mut world, 4, 50, &[int(0)]);
        call(&mut world, 4, 50, &[int(0)]);
        assert_eq!(world.teamwork.lock().unwrap().sounds, [0x2a, 0x2a]);
        // Falling back below the level puts it off.
        call(&mut world, 4, 5, &[int(1), int(0)]);
        assert!(!world.teamwork.lock().unwrap().counts[0].warned);
        // A count that is not shown warns silently.
        {
            let mut t = world.teamwork.lock().unwrap();
            t.counts[0].shown = false;
            t.sounds.clear();
        }
        call(&mut world, 4, 50, &[int(0)]);
        let t = world.teamwork.lock().unwrap();
        assert!(t.counts[0].warned && t.sounds.is_empty());
    }

    #[test]
    fn one_digit_of_a_count_is_replaced() {
        let mut world = full_mission();
        call(&mut world, 4, 5, &[int(1234), int(1)]);
        call(&mut world, 4, 48, &[int(1), int(7), int(1)]);
        assert_eq!(call(&mut world, 4, 29, &[int(1)]).as_int(), 1274);
        call(&mut world, 4, 48, &[int(0), int(0), int(1)]);
        assert_eq!(call(&mut world, 4, 29, &[int(1)]).as_int(), 1270);
        call(&mut world, 4, 48, &[int(4), int(3), int(1)]);
        assert_eq!(call(&mut world, 4, 29, &[int(1)]).as_int(), 31_270);
    }

    #[test]
    fn the_combo_counter_counts_holds_warns_on_a_new_record_and_stops() {
        let mut world = full_mission();
        // First 0, maximum 99, the record to beat 3, its sound.
        call(&mut world, 4, 51, &[int(0), int(99), int(3), int(0)]);
        call(&mut world, 4, 53, &[int(0x33), int(0)]);
        for _ in 0..2 {
            call(&mut world, 4, 25, &[Slot::float(30.)]);
        }
        assert_eq!(call(&mut world, 4, 31, &[]).as_int(), 2);
        assert!(!world.teamwork.lock().unwrap().combo.warned);
        call(&mut world, 4, 25, &[Slot::float(30.)]);
        call(&mut world, 4, 33, &[int(2), Slot::float(30.)]);
        {
            let t = world.teamwork.lock().unwrap();
            assert_eq!((t.combo.value, t.combo.best), (5, 5));
            assert!(t.combo.warned);
            // One sound, and the level follows the new best.
            assert_eq!(t.sounds, [0x33]);
            assert_eq!(t.combo.warning, 5);
        }
        call(&mut world, 4, 27, &[]);
        let t = world.teamwork.lock().unwrap();
        assert_eq!((t.combo.value, t.combo.best, t.combo.hold), (0, 5, 0.));
        assert!(!t.combo.warned);
    }

    #[test]
    fn a_combo_counter_no_record_made_answers_zero() {
        let mut world = mission_world();
        call(&mut world, 4, 25, &[Slot::float(30.)]);
        call(&mut world, 4, 43, &[int(9), int(0)]);
        assert_eq!(call(&mut world, 4, 31, &[]).as_int(), 0);
        assert_eq!(call(&mut world, 4, 30, &[]).as_int(), 0);
    }

    #[test]
    fn the_gauge_warning_natives_read_and_switch_it() {
        let mut world = full_mission();
        world.teamwork.lock().unwrap().define_gauge(0, 50, 0, 25);
        assert_eq!(call(&mut world, 4, 28, &[int(0)]).as_float(), 0.25);
        assert_eq!(call(&mut world, 4, 34, &[int(0)]).as_int(), 0);
        call(&mut world, 4, 57, &[int(1), int(0)]);
        assert_eq!(call(&mut world, 4, 34, &[int(0)]).as_int(), 1);
        call(&mut world, 4, 57, &[int(0), int(0)]);
        assert_eq!(call(&mut world, 4, 34, &[int(0)]).as_int(), 0);
        // No such gauge.
        assert_eq!(call(&mut world, 4, 28, &[int(3)]).as_float(), 0.);
    }

    #[test]
    fn the_timer_restarts_down_from_a_value_its_maximum_or_up() {
        let mut world = full_mission();
        call(&mut world, 4, 7, &[int(5), int(0)]);
        {
            let t = world.teamwork.lock().unwrap();
            assert!(t.timer.down && t.timer.running);
            assert_eq!(t.timer.shown_frames, 300);
        }
        call(&mut world, 4, 7, &[int(-1), int(0)]);
        assert_eq!(world.teamwork.lock().unwrap().timer.shown_frames, 1800);
        call(&mut world, 4, 13, &[]);
        call(&mut world, 4, 7, &[int(0), int(0)]);
        {
            let t = world.teamwork.lock().unwrap();
            assert!(!t.timer.down && !t.timer.paused);
            assert_eq!((t.timer.limit, t.timer.shown_frames), (1800, 0));
        }
        call(&mut world, 4, 47, &[int(0)]);
        let t = world.teamwork.lock().unwrap();
        assert!(t.timer.warned && t.sounds.is_empty());
    }

    #[test]
    fn an_ended_mission_ignores_changes_until_a_new_one_and_return_lifts_the_lock() {
        let mut world = full_mission();
        call(&mut world, 4, 5, &[int(3), int(0)]);
        world.mission.locked = true;
        call(&mut world, 4, 11, &[]);
        {
            let t = world.teamwork.lock().unwrap();
            assert!(t.life.ended && t.life.ending && !t.timer.running);
        }
        call(&mut world, 4, 5, &[int(9), int(0)]);
        call(&mut world, 4, 25, &[Slot::float(30.)]);
        call(&mut world, 4, 7, &[int(5), int(0)]);
        assert_eq!(call(&mut world, 4, 29, &[int(0)]).as_int(), 3);
        assert_eq!(call(&mut world, 4, 31, &[]).as_int(), 0);
        assert!(!world.teamwork.lock().unwrap().timer.running);
        call(&mut world, 4, 32, &[]);
        assert!(!world.mission.locked);
        assert!(!world.teamwork.lock().unwrap().life.ending);
        assert_eq!(
            world.mission.calls,
            [MissionCall::Failed, MissionCall::Return]
        );
        // Bit 2 stays: the counts still do not move.
        call(&mut world, 4, 5, &[int(9), int(0)]);
        assert_eq!(call(&mut world, 4, 29, &[int(0)]).as_int(), 3);
    }

    #[test]
    fn information_asks_for_a_message_or_the_objective() {
        let mut none = World::default();
        call(&mut none, 4, 4, &[int(0)]);
        call(&mut none, 4, 4, &[int(-1)]);
        call(&mut none, 4, 4, &[int(0x4ac0)]);
        assert_eq!(none.mission.calls, [MissionCall::Information(0x4ac0)]);
        let mut world = mission_world();
        call(&mut world, 4, 4, &[int(0)]);
        call(&mut world, 4, 23, &[]);
        assert_eq!(
            world.mission.calls,
            [MissionCall::Information(0), MissionCall::ResetPauseMode]
        );
    }
}

#[cfg(test)]
mod timer_tests {
    use crate::world::Timer;

    #[test]
    fn a_first_value_counts_down_and_runs_out_once() {
        let mut t = Timer {
            first: 2,
            max: 200,
            ..Default::default()
        };
        t.start();
        assert_eq!(t.shown_frames, 120);
        assert!(!t.tick());
        assert_eq!(t.shown_frames, 119);
        t.paused = true;
        assert!(!t.tick());
        assert_eq!(t.shown_frames, 119);
        t.paused = false;
        let ran_out = (0..200).filter(|_| t.tick()).count();
        assert_eq!(ran_out, 1);
        assert_eq!(t.shown_frames, 0);
    }

    #[test]
    fn no_first_value_counts_up_to_the_maximum() {
        let mut t = Timer {
            first: 0,
            max: 1,
            ..Default::default()
        };
        t.start();
        assert!(!t.down);
        assert!((0..59).all(|_| !t.tick()));
        assert_eq!(t.shown_frames, 59);
        assert!(t.tick());
        assert_eq!(t.shown_frames, 60);
        // No maximum: it runs to the cap and stays.
        let mut free = Timer::default();
        free.start();
        for _ in 0..10 {
            assert!(!free.tick());
        }
        assert_eq!(free.shown_frames, 10);
    }
}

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
        (1, 352) => set_return_tr,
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

/// 1:352 FUN_14042e560: a jump of kind 3 goes back to the place as it was
/// entered (DAT_140717038, FUN_1403aa470's copy), when its first program
/// is below 0x33. In Space Paranoids (world 0x11) it comes back at entrance
/// 0x32, or 0x37 from area 5 with program 0x15 or area 8 with 0x16.
fn set_return_tr(_: &mut Ctx<'_>, _: &mut Memory<'_>, _: &mut Args) -> Result<(), Fault> {
    if let Some(next) = crate::world::return_tr(crate::world::place()) {
        crate::world::set_next_place(next);
    }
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

/// The mission's gauges are kept in the store every script shares.
fn with_gauges<T>(
    ctx: &mut Ctx<'_>,
    f: impl FnOnce(&mut crate::world::Teamwork) -> T,
) -> Option<T> {
    ctx.world.teamwork.lock().ok().map(|mut t| f(&mut t))
}

/// 4:8 FUN_140433740 -> FUN_1403fa310: gauge `args[1]` takes the value.
/// [U] The executable also wants mission +0x6a0 to be 0 here. One setter
/// is traced: a summon's call sets its bit 0 (FUN_1403de460 ->
/// FUN_1403a3f20(1)) until the summon is out (FUN_1403de9b0 ->
/// FUN_1403a3e70(1)); not carried out, and its other setters are not
/// traced.
fn set_gauge(ctx: &mut Ctx<'_>, _: &mut Memory<'_>, args: &mut Args) -> Result<(), Fault> {
    let (value, index) = (args[0].as_float(), args[1].as_int());
    with_running(ctx, |t| t.set_gauge(index, value));
    Ok(())
}

/// 4:9 FUN_140433750 -> FUN_1403fbcb0: gauge `args[1]` moves by the value.
/// While the frame time (DAT_140717480) is below 2 (DAT_140623b18), that
/// is at 60 fps, some missions' gauges move by half (DAT_140623a4c, 0.5),
/// as the 60 fps patch keeps them at their 30 fps pace.
fn add_gauge(ctx: &mut Ctx<'_>, _: &mut Memory<'_>, args: &mut Args) -> Result<(), Fault> {
    let (delta, index) = (args[0].as_float(), args[1].as_int());
    let fast = ctx.world.frame_time < 2.0;
    with_running(ctx, |t| {
        let delta = if fast {
            gauge_pace(&t.mission_name, delta)
        } else {
            delta
        };
        if let Some(g) = t.gauge(index) {
            t.set_gauge(index, g.value + delta);
        }
    });
    Ok(())
}

/// FUN_140433750's halving at 60 fps: PO01_MS501, TT12_WORK_BOX and
/// HB32_FM_VEX always, TR04_MS104 a fall, TR07_MS203 a rise, and
/// EH15_MS104 a change of -5 (DAT_140623c80) or more. A name holds one of
/// these (`strstr`).
fn gauge_pace(mission: &str, delta: f32) -> f32 {
    let half = |d: f32| d * 0.5;
    let mut d = delta;
    if ["PO01_MS501", "TT12_WORK_BOX", "HB32_FM_VEX"]
        .iter()
        .any(|n| mission.contains(n))
    {
        d = half(d);
    }
    if mission.contains(if d < 0.0 { "TR04_MS104" } else { "TR07_MS203" }) {
        d = half(d);
    }
    if mission.contains("EH15_MS104") && -5.0 <= d {
        d = half(d);
    }
    d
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

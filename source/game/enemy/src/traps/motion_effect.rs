//! The motion's list of frame-trigger effects a script has switched off
//! (the motion controller obj+0x158, its 16 ids at +0x1b8). Translated from
//! the executable (Steam build 15194255).
//!
//! `obj_motion_disable_anmatr_effect` puts an effect id on the list and
//! `obj_motion_enable_anmatr_effect` takes it off; while an id is on it, the
//! motion's frame trigger 1 (FUN_14040dd70 case 1, FUN_14040e620) neither
//! starts that element nor tells the script (trigger 0x10). A new motion
//! leaves the list as it is (FUN_1403c7300 does not touch it).

use crate::script::{Fault, Memory, Slot};
use crate::world::{Ctx, TrapFn};

type Args = [Slot; 16];

/// The list's length (FUN_1403c7280's loop).
pub const SLOTS: usize = 16;

/// The list as the motion controller starts it: every slot free (-1).
pub const EMPTY: [i32; SLOTS] = [-1; SLOTS];

pub fn lookup(table: u16, index: u16) -> Option<TrapFn> {
    Some(match (table, index) {
        (1, 270) => disable,
        (1, 271) => enable,
        _ => return None,
    })
}

/// FUN_1403c7280: nothing when `id` is already listed; otherwise it takes
/// the last free (negative) slot. [I] With no free slot the executable
/// writes one word before the list; here the id is dropped.
pub fn add(list: &mut [i32; SLOTS], id: i32) {
    if list.contains(&id) {
        return;
    }
    if let Some(slot) = list.iter().rposition(|&v| v < 0) {
        list[slot] = id;
    }
}

/// FUN_1403c72c0: the first slot holding `id` is freed.
pub fn remove(list: &mut [i32; SLOTS], id: i32) {
    if let Some(slot) = list.iter().position(|&v| v == id) {
        list[slot] = -1;
    }
}

/// FUN_1403c7db0: `id` is on the list.
pub fn listed(list: &[i32; SLOTS], id: i32) -> bool {
    list.contains(&id)
}

/// 1:270 FUN_14042d3e0: `(obj, id)` switches the motion's effect `id` off.
fn disable(ctx: &mut Ctx<'_>, m: &mut Memory<'_>, args: &mut Args) -> Result<(), Fault> {
    let id = ctx.sys_of_ai(m, args[0].value)?;
    let effect = args[1].as_int();
    add(&mut ctx.object(id)?.sys.motion_effect_off, effect);
    Ok(())
}

/// 1:271 FUN_14042d410: `(obj, id)` switches it on again.
fn enable(ctx: &mut Ctx<'_>, m: &mut Memory<'_>, args: &mut Args) -> Result<(), Fault> {
    let id = ctx.sys_of_ai(m, args[0].value)?;
    let effect = args[1].as_int();
    remove(&mut ctx.object(id)?.sys.motion_effect_off, effect);
    Ok(())
}

#[cfg(test)]
mod tests;

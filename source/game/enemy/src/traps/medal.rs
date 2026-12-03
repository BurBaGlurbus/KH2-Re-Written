//! The Port Royal medals (the Grim Reaper's fight): prizes of their own kept
//! in the store the fighters share, and the medal counts of objects (+0xd1c)
//! and Sora. The host moves them ([`crate::world::Medals`]).

use crate::script::{Fault, Memory, Slot};
use crate::world::{Ctx, Medal, PLAYER_OBJECT, TrapFn};
use player::enemy_prizes::Orb;

type Args = [Slot; 16];

/// DAT_1405ce188's PRIZE group. [I] From the descriptor's third word, as the
/// ordinary prizes' table at DAT_1405c7390.
pub const MEDAL_KIND: u8 = 11;

pub fn lookup(table: u16, index: u16) -> Option<TrapFn> {
    Some(match (table, index) {
        (1, 265) => set_medal,
        (1, 266) => get_medal,
        (1, 267) => scatter,
        (1, 338) => give_back,
        (1, 339) => vacuum,
        (1, 340) => vacuum_range,
        (1, 341) => count,
        _ => return None,
    })
}

fn draw(ctx: &mut Ctx<'_>) -> f32 {
    ctx.world.rng.step() as f32 / 4_294_967_296.
}

fn medal_count(ctx: &mut Ctx<'_>, id: u32) -> Result<i32, Fault> {
    if id == PLAYER_OBJECT {
        return Ok(ctx.world.teamwork.lock().map_or(0, |t| t.medals.player));
    }
    Ok(ctx.object(id)?.sys.medal)
}

fn set_count(ctx: &mut Ctx<'_>, id: u32, n: i32) -> Result<(), Fault> {
    if id == PLAYER_OBJECT {
        if let Ok(mut t) = ctx.world.teamwork.lock() {
            t.medals.player = n;
        }
        return Ok(());
    }
    ctx.object(id)?.sys.medal = n;
    Ok(())
}

fn add_medal(ctx: &mut Ctx<'_>, medal: Medal) {
    if let Ok(mut t) = ctx.world.teamwork.lock() {
        t.medals.prizes.push(medal);
    }
}

/// 1:265 FUN_14042e110: +0xd1c.
fn set_medal(ctx: &mut Ctx<'_>, m: &mut Memory<'_>, args: &mut Args) -> Result<(), Fault> {
    let id = ctx.sys_of_ai(m, args[0].value)?;
    set_count(ctx, id, args[1].as_int())
}

/// 1:266 FUN_14042e140: +0xd1c.
fn get_medal(ctx: &mut Ctx<'_>, m: &mut Memory<'_>, args: &mut Args) -> Result<(), Fault> {
    let id = ctx.sys_of_ai(m, args[0].value)?;
    let v = medal_count(ctx, id)?;
    args[0] = Slot::int(v);
    Ok(())
}

/// 1:267 FUN_14042e190 -> FUN_14040b5a0: up to `n` of the object's medals fall
/// from it.
fn scatter(ctx: &mut Ctx<'_>, m: &mut Memory<'_>, args: &mut Args) -> Result<(), Fault> {
    let id = ctx.sys_of_ai(m, args[0].value)?;
    let have = medal_count(ctx, id)?;
    let n = args[1].as_int().min(have).max(0);
    let at = ctx.object(id)?.sys.position;
    for _ in 0..n {
        let r = [draw(ctx), draw(ctx), draw(ctx)];
        add_medal(
            ctx,
            Medal {
                orb: Orb::spawn(MEDAL_KIND, at, r),
                target: None,
                back: None,
            },
        );
    }
    set_count(ctx, id, have - n)
}

/// 1:339 FUN_1404314c0 -> FUN_14040bd40: up to `n` of `from`'s medals fly to
/// `to`; true when `from` ran out.
fn vacuum(ctx: &mut Ctx<'_>, m: &mut Memory<'_>, args: &mut Args) -> Result<(), Fault> {
    let to = ctx.sys_of_ai(m, args[0].value)?;
    let from = ctx.sys_of_ai(m, args[1].value)?;
    let n = args[2].as_int();
    let at = ctx.object(from)?.sys.position;
    let mut have = medal_count(ctx, from)?;
    let mut out = false;
    for _ in 0..n.max(0) {
        if have == 0 {
            out = true;
            break;
        }
        let r = [draw(ctx), draw(ctx), draw(ctx)];
        add_medal(
            ctx,
            Medal {
                orb: Orb::spawn(MEDAL_KIND, at, r),
                target: Some(to),
                back: None,
            },
        );
        have -= 1;
    }
    set_count(ctx, from, have)?;
    args[0] = Slot::int(i32::from(out));
    Ok(())
}

/// 1:338 FUN_140431450 -> FUN_14040bb00 (`prize_return_ca`): up to `n` of
/// `from`'s medals go to `to`, the counts moving at once. Each one taken
/// while `from`'s count is odd is also shown: a medal (prize flag 4, never
/// collected) leaves a point above `from` and lands around `to`
/// (`Medal::returning`). True when `from` ran out.
fn give_back(ctx: &mut Ctx<'_>, m: &mut Memory<'_>, args: &mut Args) -> Result<(), Fault> {
    let from = ctx.sys_of_ai(m, args[0].value)?;
    let to = ctx.sys_of_ai(m, args[1].value)?;
    let n = args[2].as_int();
    let (at, yaw) = {
        let s = &ctx.object(from)?.sys;
        (s.position, s.yaw)
    };
    let dest = ctx.object(to)?.sys.position;
    let mut have = medal_count(ctx, from)?;
    let mut out = false;
    for _ in 0..n.max(0) {
        if have == 0 {
            out = true;
            break;
        }
        if have & 1 != 0 {
            // Two draws: z (40 wide), then x (100 wide), about `to`; the
            // executable's z is the room's -z.
            let (rz, rx) = (draw(ctx), draw(ctx));
            let landing = [dest[0] + rx * 100. - 50., dest[2] - (rz * 40. - 20.)];
            add_medal(ctx, Medal::returning(return_start(at, yaw), landing));
        }
        have -= 1;
        let got = medal_count(ctx, to)?;
        set_count(ctx, to, got + 1)?;
    }
    set_count(ctx, from, have)?;
    args[0] = Slot::int(i32::from(out));
    Ok(())
}

/// FUN_14040bb00's start: (0, -100, -80) through the giver's matrix: 100
/// above it and 80 along its local -z. [I] Local +z taken as its facing.
fn return_start(at: [f32; 3], yaw: f32) -> [f32; 3] {
    let (s, c) = yaw.sin_cos();
    [at[0] - 80. * s, at[1] + 100., at[2] - 80. * c]
}

/// FUN_14040b930, a given-back medal's flight: each tick it covers
/// `RETURN_EASE` of what is left to its landing in x and z, rises by its
/// speed, which falls by `RETURN_FALL`, and it is gone once below the room's
/// zero height. Starting speed `RETURN_RISE` (the executable's -4, Y-down);
/// DAT_1405aaa3c, DAT_1405b1d8c (times DAT_140717480 = 1).
pub const RETURN_EASE: f32 = 0.2;
pub const RETURN_RISE: f32 = 4.;
pub const RETURN_FALL: f32 = 0.4;

impl Medal {
    pub fn returning(at: [f32; 3], landing: [f32; 2]) -> Medal {
        let mut orb = Orb::spawn(MEDAL_KIND, at, [0.5; 3]);
        orb.velocity = [0., RETURN_RISE, 0.];
        Medal {
            orb,
            target: None,
            back: Some(landing),
        }
    }

    /// One tick of a given-back medal's flight; false once it has landed.
    pub fn return_tick(&mut self, landing: [f32; 2]) -> bool {
        let o = &mut self.orb;
        o.age = o.age.saturating_add(1);
        o.position[0] += (landing[0] - o.position[0]) * RETURN_EASE;
        o.position[2] += (landing[1] - o.position[2]) * RETURN_EASE;
        o.position[1] += o.velocity[1];
        o.velocity[1] -= RETURN_FALL;
        o.position[1] > 0.
    }
}

/// 1:340 FUN_140431530 -> FUN_14040bde0: the free medals within `range` of `to`
/// horizontally fly to it.
fn vacuum_range(ctx: &mut Ctx<'_>, m: &mut Memory<'_>, args: &mut Args) -> Result<(), Fault> {
    let to = ctx.sys_of_ai(m, args[0].value)?;
    let range = args[1].as_float();
    let at = ctx.object(to)?.sys.position;
    if let Ok(mut t) = ctx.world.teamwork.lock() {
        for p in t.medals.prizes.iter_mut().filter(|p| p.target.is_none()) {
            let d = [p.orb.position[0] - at[0], p.orb.position[2] - at[2]];
            if d[0].hypot(d[1]) < range {
                p.target = Some(to);
            }
        }
    }
    Ok(())
}

/// 1:341 FUN_140431570 -> FUN_14040b6a0: the medals out in the room.
fn count(ctx: &mut Ctx<'_>, _: &mut Memory<'_>, args: &mut Args) -> Result<(), Fault> {
    let n = ctx
        .world
        .teamwork
        .lock()
        .map_or(0, |t| t.medals.prizes.len());
    args[0] = Slot::int(n as i32);
    Ok(())
}

/// FUN_14040b6c0's reach (DAT_140623bf8) and the lift above the floor it
/// leaves each medal at (DAT_1405ce6a8, -6.2 in the executable's Y-down).
pub const SCATTER_RADIUS: f32 = 300.;
pub const SCATTER_LIFT: f32 = 6.2;

/// FUN_14040b6c0: where `n` medals a Port Royal object that isn't a battle
/// object carries (its spawn record's byte +0x31, FUN_1403b4bd0) are left
/// around it, as offsets in the executable's (x, z). Each takes two draws of
/// the shared stream (DAT_140783ca0 ×0x10dcd): a distance up to 300 and a
/// direction, sin for x and cos for z; then FUN_1403dc950 makes the prize
/// with three more draws for a velocity the scatter zeroes.
pub fn scatter_offsets(n: u32, mut draw: impl FnMut() -> u32) -> Vec<[f32; 2]> {
    const UNIT: f32 = 1. / 4_294_967_296.;
    (0..n)
        .map(|_| {
            let distance = draw() as f32 * UNIT * SCATTER_RADIUS;
            let angle = draw() as f32 * UNIT * std::f32::consts::TAU;
            for _ in 0..3 {
                draw();
            }
            [angle.sin() * distance, angle.cos() * distance]
        })
        .collect()
}

/// A scattered medal (FUN_14040b6c0): still, never running out (prize flag
/// 4), and sitting where it was put (its update is FUN_140413a80 with 1:
/// no fall; every 30 frames it probes the floor again, FUN_140413590, and
/// falls only when that finds none, which is not modelled).
pub fn sitting_medal(at: [f32; 3]) -> Medal {
    let mut orb = Orb::spawn(MEDAL_KIND, at, [0.5; 3]);
    orb.velocity = [0.; 3];
    orb.landed = true;
    Medal {
        orb,
        target: None,
        back: None,
    }
}

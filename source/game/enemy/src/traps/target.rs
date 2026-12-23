//! Traps on the actor an object is aiming at (the record at sysobj+0xbf8), and
//! the small battle-record traps of table 2.
//!
//! The battle target table's selection (FUN_14040c870 over DAT_142a16370, with
//! the engine's generator) and search kinds 0 to 6 are translated. Kind 4
//! needs the host's lock-on range and kind 6 the object's own targeting
//! parameters; without them they answer Sora. The host's
//! [`Env::pick_target`](crate::env::Env::pick_target) fills in for objects
//! this crate does not hold.

use crate::script::{Fault, Memory, Slot};
use crate::sysobj::{Target, Vec3, class_flag, state_flag};
use crate::world::{
    Ctx, OBJECT_HANDLES, ObjId, PLAYER_HANDLE, TARGET_DUP_HANDLES, TARGET_RECORD_OFFSET, TrapFn,
    object_handle,
};

type Args = [Slot; 16];

/// Target id meaning Sora.
pub const PLAYER_TARGET: u32 = u32::MAX;
/// A target id with this bit names a script-driven object.
pub const OBJECT_TARGET: u32 = 0x4000_0000;

pub fn lookup(table: u16, index: u16) -> Option<TrapFn> {
    Some(match (table, index) {
        (1, 120) => target_pos,
        (1, 121) => target_search,
        (1, 131) => target_dup,
        (1, 162) => target_set_before_player,
        (1, 132) => target_free,
        (2, 5) => enemy_is_no_control,
        (2, 8) => damage_is_reaction,
        (2, 9) => set_sheet,
        (2, 23) => btlobj_target,
        (2, 88) => get_attacker,
        _ => return None,
    })
}

/// Where a record handle points.
enum Slot3 {
    Object(u32),
    Dup(usize),
    /// Sora's lock-on record; the host decides what it names.
    Lockon,
}

fn locate(handle: u32) -> Option<Slot3> {
    if handle == crate::world::LOCKON_RECORD {
        return Some(Slot3::Lockon);
    }
    if let Some(d) = handle.checked_sub(TARGET_DUP_HANDLES)
        && d < 0x0100_0000
    {
        return Some(Slot3::Dup((d / 16) as usize));
    }
    // Sora's own record (a limit scene asks for his battle target).
    if handle == PLAYER_HANDLE + TARGET_RECORD_OFFSET {
        return Some(Slot3::Object(crate::world::PLAYER_OBJECT));
    }
    let o = handle.checked_sub(OBJECT_HANDLES)?;
    (o % 0x1000 == TARGET_RECORD_OFFSET && o < 0x0100_0000).then_some(Slot3::Object(o / 0x1000))
}

/// A record a script keeps in its own memory (a thread's locals or a
/// `memory_alloc` block): +0 the target's engine handle, +4 the shape
/// group, +0xc the search kind.
fn memory_record(ctx: &Ctx<'_>, m: &Memory<'_>, handle: u32) -> Option<Target> {
    let w = |k: u32| ctx.read_u32(m, handle.checked_add(k)?);
    let object = w(0)?;
    let id = match object {
        0 => 0,
        crate::world::PLAYER_HANDLE => PLAYER_TARGET,
        h => OBJECT_TARGET | crate::world::object_from_handle(h)?,
    };
    Some(Target {
        id,
        kind: w(0xc)? as i32,
        group: w(4)? as i32,
    })
}

fn record(ctx: &mut Ctx<'_>, m: &Memory<'_>, handle: u32) -> Result<Target, Fault> {
    let Some(slot) = locate(handle) else {
        return memory_record(ctx, m, handle).ok_or(Fault::Memory(handle));
    };
    match slot {
        Slot3::Object(id) => Ok(ctx.object(id)?.sys.target),
        Slot3::Dup(i) => ctx
            .world
            .target_dups
            .get(i)
            .copied()
            .flatten()
            .ok_or(Fault::Memory(handle)),
        Slot3::Lockon => Ok(Target {
            id: ctx.env.lockon_target().unwrap_or(0),
            kind: -1,
            group: 0,
        }),
    }
}

/// The record target id naming an object: Sora, or the object.
pub(super) fn target_id_of(id: crate::world::ObjId) -> u32 {
    if id == crate::world::PLAYER_OBJECT {
        PLAYER_TARGET
    } else {
        OBJECT_TARGET | id
    }
}

/// The record at `handle`, for the other trap modules.
pub(super) fn record_of(ctx: &mut Ctx<'_>, m: &Memory<'_>, handle: u32) -> Result<Target, Fault> {
    record(ctx, m, handle)
}

pub(super) fn set_record(
    ctx: &mut Ctx<'_>,
    m: &mut Memory<'_>,
    handle: u32,
    t: Target,
) -> Result<(), Fault> {
    let Some(slot) = locate(handle) else {
        for k in [0u32, 4, 8, 0xc] {
            let word = crate::world::target_record_word(t, k);
            if !ctx.write_u32(m, handle.wrapping_add(k), word) {
                return Err(Fault::Memory(handle));
            }
        }
        return Ok(());
    };
    match slot {
        Slot3::Object(id) => ctx.object(id)?.sys.target = t,
        // The player's lock-on belongs to the player.
        Slot3::Lockon => {}
        Slot3::Dup(i) => {
            *ctx.world
                .target_dups
                .get_mut(i)
                .ok_or(Fault::Memory(handle))? = Some(t)
        }
    }
    Ok(())
}

/// Whether the record at `handle` names something that still exists
/// (FUN_1403bde30): Sora, or a target the host can still place.
pub(super) fn record_exists(ctx: &mut Ctx<'_>, m: &Memory<'_>, handle: u32) -> bool {
    let Ok(t) = record(ctx, m, handle) else {
        return false;
    };
    target_point(ctx, t).is_some()
}

/// Where a record's target is, if it still exists.
pub(super) fn target_point(ctx: &mut Ctx<'_>, t: Target) -> Option<Vec3> {
    if t.id == 0 {
        return None;
    }
    if t.id == PLAYER_TARGET {
        return Some(ctx.env.player_position());
    }
    if t.id & OBJECT_TARGET != 0 {
        let o = ctx.object(t.id & !OBJECT_TARGET).ok()?;
        return (!o.sys.gone).then_some(o.sys.position);
    }
    ctx.env.target_position(t.id)
}

/// The record handle's target position (`target_pos`), for other modules.
pub(super) fn record_point(ctx: &mut Ctx<'_>, m: &Memory<'_>, handle: u32) -> Option<Vec3> {
    let t = record(ctx, m, handle).ok()?;
    target_point(ctx, t)
}

/// 1:120 FUN_140430350 -> FUN_1403bdde0: the centre of the target's TARGET
/// shape, in the shared result vector.
fn target_pos(ctx: &mut Ctx<'_>, m: &mut Memory<'_>, args: &mut Args) -> Result<(), Fault> {
    let t = record(ctx, m, args[0].value)?;
    let p = target_point(ctx, t).unwrap_or([0.; 3]);
    let cell = ctx.world.static_cell(1, 0, 1);
    for (k, lane) in super::math::native([p[0], p[1], p[2], 1.0])
        .iter()
        .enumerate()
    {
        ctx.write_f32(m, cell + 4 * k as u32, *lane);
    }
    args[0] = Slot::address(cell);
    Ok(())
}

/// One entry of the battle target table (DAT_142a16370): who the enemies
/// pick among, and how soon (0 is first, otherwise the lower number wins).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct BattleTarget {
    pub priority: i32,
    pub object: Option<ObjId>,
}

/// How many objects the battle target table holds.
pub const BATTLE_TARGET_SLOTS: usize = 8;

/// FUN_1403ba720: the object exists and none of the hidden/removed flags
/// (`flags & 0x10080000`) is set.
fn usable(ctx: &mut Ctx<'_>, id: ObjId) -> bool {
    ctx.object(id)
        .is_ok_and(|o| !o.sys.gone && o.sys.flags & crate::world::SEARCH_SKIP_FLAGS == 0)
}

/// 1:162 FUN_1404304b0 -> FUN_1403bd410 -> FUN_14040c9d0: put the object in the
/// battle target table with a priority. Entries whose object has become
/// unusable are cleared first; the object keeps its slot if it has one, else
/// takes the last free (or unusable) slot. A null object (a search that found
/// nothing, FUN_1403b41e0) fails FUN_1403ba720 after the clearing.
fn target_set_before_player(
    ctx: &mut Ctx<'_>,
    m: &mut Memory<'_>,
    args: &mut Args,
) -> Result<(), Fault> {
    let ai = args[0].value;
    let handle = ctx.read_u32(m, ai + 4).ok_or(Fault::Memory(ai))?;
    let id = if handle == 0 {
        None
    } else {
        Some(ctx.sys_of(handle)?)
    };
    let priority = args[1].as_int();
    for k in 0..BATTLE_TARGET_SLOTS {
        if let Some(o) = ctx.world.battle_targets[k].object
            && !usable(ctx, o)
        {
            ctx.world.battle_targets[k].object = None;
        }
    }
    let Some(id) = id.filter(|&id| usable(ctx, id)) else {
        return Ok(());
    };
    let mut slot = None;
    for k in 0..BATTLE_TARGET_SLOTS {
        let held = ctx.world.battle_targets[k].object;
        match held {
            Some(o) if o == id => {
                slot = Some(k);
                break;
            }
            Some(o) if usable(ctx, o) => {}
            _ => slot = Some(k),
        }
    }
    if let Some(k) = slot {
        ctx.world.battle_targets[k] = BattleTarget {
            priority,
            object: Some(id),
        };
    }
    Ok(())
}

/// FUN_14040c870: the battle target table's choice. A usable entry of
/// priority 0 wins at once; else the lowest priority, and among equals one
/// drawn with the engine's generator.
pub(super) fn pick_battle_target(ctx: &mut Ctx<'_>) -> Option<ObjId> {
    let mut best: Option<i32> = None;
    let mut chosen: Vec<ObjId> = Vec::new();
    for k in 0..BATTLE_TARGET_SLOTS {
        let BattleTarget { priority, object } = ctx.world.battle_targets[k];
        let Some(o) = object else { continue };
        if !usable(ctx, o) {
            continue;
        }
        if priority == 0 {
            return Some(o);
        }
        match best {
            Some(b) if priority == b => chosen.push(o),
            Some(b) if priority > b => {}
            _ => {
                best = Some(priority);
                chosen = vec![o];
            }
        }
    }
    let n = chosen.len() as u64;
    if n == 0 {
        return None;
    }
    let draw = u64::from(ctx.world.engine_rng.step());
    Some(chosen[(draw / (1u64 << 32).div_ceil(n)) as usize])
}

/// FUN_1403be7f0: the nearest TARGET shape of the object list's enemy-class
/// objects that are alive, measured from the searching object (less `bias`
/// for the objects that are preferred targets).
fn nearest_target(
    ctx: &mut Ctx<'_>,
    from: ObjId,
    bias: f32,
) -> Result<Option<(ObjId, u32)>, Fault> {
    let own = ctx.object(from)?.sys.position;
    let mut ids: Vec<ObjId> = ctx.world.objects.iter().flatten().map(|o| o.id).collect();
    ids.push(ctx.me.id);
    ids.sort_unstable();
    ids.dedup();
    let mut best: Option<(ObjId, u32, f32)> = None;
    for id in ids {
        let o = ctx.object(id)?;
        let alive = !o.sys.gone
            && o.sys.hp > 0
            && o.sys.state_flags & state_flag::DEAD_MARKED == 0
            && o.sys.flags & crate::world::SEARCH_SKIP_FLAGS == 0;
        let class = o.sys.class_flags;
        if class & class_flag::ENEMY == 0 || !alive {
            continue;
        }
        for (shape, at) in super::searcher::shapes(ctx, id) {
            let mut distance = len3(sub3(at, own));
            if class & class_flag::PRIORITY_TARGET != 0 {
                distance -= bias;
            }
            if best.is_none_or(|(_, _, d)| distance < d) {
                best = Some((id, shape, distance));
            }
        }
    }
    Ok(best.map(|(id, shape, _)| (id, shape)))
}

fn sub3(a: Vec3, b: Vec3) -> Vec3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn len3(v: Vec3) -> f32 {
    (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt()
}

/// An object, a TARGET shape's group, centre and radius, and whether the
/// object is a preferred target.
type EnemyShape = (ObjId, u32, Vec3, f32, bool);

/// An enemy-class object's TARGET shapes for kinds 4 and 6 (FUN_1403ba260
/// over the object list, FUN_1403bf4f0; shapes whose byte 2 bit 0 is clear):
/// the object, the shape's group, centre and radius, and whether it is a
/// preferred target (+0x6c8 bit 10).
fn enemy_shapes(ctx: &mut Ctx<'_>) -> Result<Vec<EnemyShape>, Fault> {
    let mut ids: Vec<ObjId> = ctx.world.objects.iter().flatten().map(|o| o.id).collect();
    ids.push(ctx.me.id);
    ids.sort_unstable();
    ids.dedup();
    let mut out = Vec::new();
    for id in ids {
        let o = ctx.object(id)?;
        // [I] FUN_1403ba260's tests are stood in for by the ones kind 3
        // uses (alive, not withdrawn, enemy class).
        let alive = !o.sys.gone
            && o.sys.hp > 0
            && o.sys.state_flags & state_flag::DEAD_MARKED == 0
            && o.sys.flags & crate::world::SEARCH_SKIP_FLAGS == 0;
        let class = o.sys.class_flags;
        if class & class_flag::ENEMY == 0 || !alive {
            continue;
        }
        let preferred = class & class_flag::PRIORITY_TARGET != 0;
        for (shape, at, radius) in super::searcher::posed_shapes(ctx, id) {
            out.push((id, shape, at, radius, preferred));
        }
    }
    Ok(out)
}

/// FUN_1403bea30 (kind 4): the TARGET shape nearest the searching object,
/// measured to the shape's surface (distance less radius). A shape farther
/// than `range` x DAT_142a1141c (SSTM +0x4c, the lock-on range) is passed
/// over, unless its object is a preferred target and the scale is at least
/// one. [I] Both of the game's origins (the owner's vt+0x140 point for the
/// range, FUN_1403b5cb0's for the distance) are taken as the object's
/// position.
fn nearest_in_lock_range(
    ctx: &mut Ctx<'_>,
    from: ObjId,
    range: f32,
) -> Result<Option<(ObjId, u32)>, Fault> {
    use player::targeting::SCALE;
    let own = ctx.object(from)?.sys.position;
    let mut best: Option<(ObjId, u32, f32)> = None;
    for (id, shape, at, radius, preferred) in enemy_shapes(ctx)? {
        let distance = len3(sub3(at, own)) - radius;
        if (!preferred || SCALE < 1.) && SCALE * range < distance {
            continue;
        }
        if best.is_none_or(|(_, _, d)| distance < d) {
            best = Some((id, shape, distance));
        }
    }
    Ok(best.map(|(id, shape, _)| (id, shape)))
}

/// FUN_1403be4b0 (kind 6) with the object's own parameters: the shape
/// `player::targeting::choose` scores lowest from the object's position and
/// facing, in a range of +0x5c x DAT_142a1141c. [I] The shapes' heights
/// (TARGET +0x12) are not kept and count as 0.
fn automatic_target(
    ctx: &mut Ctx<'_>,
    from: ObjId,
    params: &player::targeting::Params,
) -> Result<Option<(ObjId, u32)>, Fault> {
    let (own, yaw) = {
        let o = ctx.object(from)?;
        (o.sys.position, o.sys.yaw)
    };
    let shapes = enemy_shapes(ctx)?;
    // The chooser is Y-up (the scripts' frame is Y-down) and faces (sin,
    // cos) of the heading in x / z.
    let up = |v: Vec3| [v[0], -v[1], v[2]];
    let targets: Vec<player::ptya::Target> = shapes
        .iter()
        .map(|&(_, _, at, radius, _)| player::ptya::Target {
            centre: up(at),
            radius,
            height: 0.,
        })
        .collect();
    let range = player::targeting::SCALE * params.range;
    let facing = [yaw.sin(), yaw.cos()];
    let pick = player::targeting::choose(params, up(own), facing, &targets, range);
    Ok(pick.map(|i| (shapes[i].0, shapes[i].1)))
}

/// The record `kind` search writes (FUN_1403be2b0): Sora (kind 2 and the
/// default), the battle target table's pick, the nearest enemy-class target
/// (kinds 3 and 5), the nearest in lock-on range (kind 4) or the automatic
/// target's choice (kind 6).
fn search(ctx: &mut Ctx<'_>, kind: i32, from: u32) -> Result<Target, Fault> {
    let obj = ctx.object(from)?;
    let (flags, position) = (obj.sys.flags, obj.sys.position);
    let id = match kind {
        0 => {
            let picked = if flags >> 11 & 1 != 0 {
                None
            } else {
                pick_battle_target(ctx)
                    .map(target_id_of)
                    .or_else(|| ctx.env.pick_target(0, position))
            };
            picked.unwrap_or(PLAYER_TARGET)
        }
        1 => {
            let picked = if flags & 0x1800 != 0 {
                None
            } else {
                pick_battle_target(ctx).map(target_id_of)
            };
            picked.unwrap_or_else(|| {
                let last = ctx.object(from).ok().and_then(|o| o.sys.last_attacker);
                match last {
                    Some(t) if t & OBJECT_TARGET != 0 && !usable(ctx, t & !OBJECT_TARGET) => {
                        PLAYER_TARGET
                    }
                    Some(t) => t,
                    None => PLAYER_TARGET,
                }
            })
        }
        3 | 5 => {
            let bias = if kind == 5 { 10_000.0 } else { 0.0 };
            if let Some((found, shape)) = nearest_target(ctx, from, bias)? {
                return Ok(Target {
                    id: target_id_of(found),
                    kind,
                    group: shape as i32,
                });
            }
            0
        }
        4 => match ctx.env.lock_range() {
            Some(range) => {
                if let Some((found, shape)) = nearest_in_lock_range(ctx, from, range)? {
                    return Ok(Target {
                        id: target_id_of(found),
                        kind,
                        group: shape as i32,
                    });
                }
                0
            }
            // [U] No range from the host: Sora, as before.
            None => PLAYER_TARGET,
        },
        6 => match ctx.env.target_params(from) {
            Some(params) => {
                if let Some((found, shape)) = automatic_target(ctx, from, &params)? {
                    return Ok(Target {
                        id: target_id_of(found),
                        kind,
                        group: shape as i32,
                    });
                }
                0
            }
            // [U] FUN_1403be2b0 leaves the record as it was when the object
            // has no +0x150 record. Whether an enemy has one was not traced:
            // without the host's parameters, Sora.
            None => PLAYER_TARGET,
        },
        _ => PLAYER_TARGET,
    };
    Ok(Target { id, kind, group: 0 })
}

/// 1:121 FUN_1404303a0 -> FUN_1403be2b0: search for a target of `kind`.
fn target_search(ctx: &mut Ctx<'_>, m: &mut Memory<'_>, args: &mut Args) -> Result<(), Fault> {
    let from = ctx.sys_of_ai(m, args[1].value)?;
    let t = search(ctx, args[2].as_int(), from)?;
    set_record(ctx, m, args[0].value, t)
}

/// 1:131 FUN_1404303f0 -> FUN_1403bda80: a copy of a record.
fn target_dup(ctx: &mut Ctx<'_>, m: &mut Memory<'_>, args: &mut Args) -> Result<(), Fault> {
    let t = record(ctx, m, args[0].value)?;
    let slot = ctx.world.target_dups.iter().position(Option::is_none);
    let i = match slot {
        Some(i) => i,
        None => {
            ctx.world.target_dups.push(None);
            ctx.world.target_dups.len() - 1
        }
    };
    ctx.world.target_dups[i] = Some(t);
    args[0] = Slot::address(TARGET_DUP_HANDLES + i as u32 * 16);
    Ok(())
}

/// 1:132 FUN_140430420 -> FUN_1403bdba0.
fn target_free(ctx: &mut Ctx<'_>, _: &mut Memory<'_>, args: &mut Args) -> Result<(), Fault> {
    if let Some(Slot3::Dup(i)) = locate(args[0].value)
        && let Some(slot) = ctx.world.target_dups.get_mut(i)
    {
        *slot = None;
    }
    Ok(())
}

/// 2:5 FUN_140431d10: +0x18c bit 9 of the AI object's engine object.
fn enemy_is_no_control(
    ctx: &mut Ctx<'_>,
    m: &mut Memory<'_>,
    args: &mut Args,
) -> Result<(), Fault> {
    let id = ctx.sys_of_ai(m, args[0].value)?;
    let blocked = ctx.object(id)?.sys.no_control();
    args[0] = Slot::int(blocked as i32);
    Ok(())
}

/// 2:8 FUN_140431f70: the damage record's reaction byte (+0x26) is above class 1.
fn damage_is_reaction(ctx: &mut Ctx<'_>, _: &mut Memory<'_>, args: &mut Args) -> Result<(), Fault> {
    let handle = args[0].value;
    let o = handle
        .checked_sub(OBJECT_HANDLES)
        .ok_or(Fault::Memory(handle))?;
    let reaction = ctx.object(o / 0x1000)?.sys.damage_reaction;
    args[0] = Slot::int((player::combat::reaction_class(reaction as u8) > 1) as i32);
    Ok(())
}

/// 2:9 FUN_140431a70 -> FUN_140411350: bind the battle parameter sheet of
/// ENMP row `args[1]` (FUN_1403c0280 -> FUN_1403c2240): the pools start
/// full, their floors at 0. Without a [`crate::world::SheetSource`] only
/// the number is kept.
fn set_sheet(ctx: &mut Ctx<'_>, m: &mut Memory<'_>, args: &mut Args) -> Result<(), Fault> {
    let id = ctx.sys_of_ai(m, args[0].value)?;
    let n = args[1].as_int();
    let sheet = ctx.world.sheets.as_ref().and_then(|s| s.sheet(n));
    let sys = &mut ctx.object(id)?.sys;
    sys.sheet = Some(n);
    if let Some(sheet) = sheet {
        sys.stats = sheet.stats;
        sys.hp = sheet.stats.max_hp;
        sys.min_hp = 0;
        sys.extra_pools = sheet.pools;
        sys.attacker = Some(sheet.attacker);
    }
    Ok(())
}

/// 2:23 FUN_1404319d0: the object's own target record (+0xbf8), searched
/// again (kind 2, Sora) when it has become invalid, for an enemy-class
/// object (+0x6c8 bit 4) whose record kind is not 3. A summon's record is
/// its friend's choice and is left as it is.
fn btlobj_target(ctx: &mut Ctx<'_>, m: &mut Memory<'_>, args: &mut Args) -> Result<(), Fault> {
    let id = ctx.sys_of_ai(m, args[0].value)?;
    let sys = &ctx.object(id)?.sys;
    let (t, bit4) = (sys.target, sys.class_flags & class_flag::ENEMY != 0);
    let valid = target_point(ctx, t).is_some();
    if !valid && bit4 && t.kind != 3 {
        let found = search(ctx, 2, id)?;
        ctx.object(id)?.sys.target = found;
    }
    args[0] = Slot::address(object_handle(id) + TARGET_RECORD_OFFSET);
    Ok(())
}

/// 2:88 FUN_140431e60: the last attacker, else Sora.
fn get_attacker(ctx: &mut Ctx<'_>, m: &mut Memory<'_>, args: &mut Args) -> Result<(), Fault> {
    let id = ctx.sys_of_ai(m, args[0].value)?;
    let attacker = ctx.object(id)?.sys.last_attacker;
    let handle = match attacker {
        Some(a) if a != PLAYER_TARGET && ctx.object(a).is_ok() => object_handle(a),
        _ => PLAYER_HANDLE,
    };
    args[0] = Slot::address(handle);
    Ok(())
}

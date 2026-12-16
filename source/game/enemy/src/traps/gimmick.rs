//! The natives only boss-class, field gimmick and a few party scripts call:
//! numbers, flags, status bits and small object questions. What needs a host
//! that is not here (missions, belt conveyors, the Pete curtain's drawing) is
//! in [`super::service`]; each answer here that stands in for one says so.

use crate::script::{Fault, Memory, Slot};
use crate::world::{Ctx, PARTRAM_HANDLES, SaveCall, TrapFn, status};

type Args = [Slot; 16];

pub fn lookup(table: u16, index: u16) -> Option<TrapFn> {
    Some(match (table, index) {
        (0, 22) => abs,
        (0, 57) => saveflag_set,
        (0, 59) => saveflag_check,
        (0, 69) => menuflag_set,
        (0, 70) => progress_is_second,
        (0, 73) => menuflag_reset,
        (0, 89) => menuflag_check,
        (0, 61) => saveram_get_partram,
        (0, 95) => partram_set_levelup_type,
        (0, 75) => saveram_set_weapon,
        (0, 92) => partram_add::<9>,
        (0, 93) => partram_add::<0xa>,
        (0, 94) => partram_add::<0xb>,
        (0, 96) => partram_add::<8>,
        (0, 97) => item_reduce,
        (0, 98) => saveram_set_form_ability,
        (0, 99) => partram_add_ability,
        (0, 84) => vector_angle,
        (1, 144) => obj_serial,
        (1, 154) => secure_mode_start,
        (1, 178) => path_movement,
        (1, 44) => history_clear_enemy,
        (1, 45) => area_activate_unit,
        (1, 325) => reaction_callback,
        (1, 189) => history_mark,
        (1, 291) => levelup_unit,
        (1, 190) => is_history_mark,
        (1, 208) => is_hover,
        (1, 239) => is_unit_active,
        (1, 245) => target_clear_before_player,
        (1, 264) => secure_mode_end,
        (1, 350) => close_pete_curtain,
        (1, 351) => open_pete_curtain,
        (2, 26) => attack_exec_reflect,
        (2, 31) => attack_dup,
        (2, 32) => damage_blow::<0>,
        (2, 33) => damage_blow::<1>,
        (2, 93) => damage_is_normal,
        (6, 61) => obj_is_hook,
        (10, 24) | (10, 38) | (10, 50) => answer_zero,
        (10, 55) => searcher_check_hide_from_friend,
        _ => return None,
    })
}

fn int(args: &mut Args, v: i32) {
    args[0] = Slot::int(v);
}

/// [U] The value comes from something the room does not keep: 10:24, 10:38
/// and 10:50 a friend's ability, its attack's finish and its sheet's MP
/// (+0x180), which only Riku's party script (P_EH000) calls; party members
/// are not run on their scripts here.
fn answer_zero(_: &mut Ctx<'_>, _: &mut Memory<'_>, args: &mut Args) -> Result<(), Fault> {
    int(args, 0);
    Ok(())
}

/// 2:32 FUN_140431fa0 / 2:33 FUN_140431fe0 (`damage_blow_up`,
/// `damage_blow_speed`): the damage record's attack row (+0x20) halfword at
/// +0xc or +0xe, as a float: the hit's knock-up and knock speed (ATKP +12,
/// +14). The Grandstander ball (F_TT020) hops by them.
fn damage_blow<const K: usize>(
    ctx: &mut Ctx<'_>,
    _: &mut Memory<'_>,
    args: &mut Args,
) -> Result<(), Fault> {
    let id = crate::world::object_field(args[0].value).map_or(0, |(id, _)| id);
    let v = ctx.object(id)?.sys.damage_knockback[K];
    args[0] = Slot::float(f32::from(v));
    Ok(())
}

/// 0:22 FUN_14041ca70.
fn abs(_: &mut Ctx<'_>, _: &mut Memory<'_>, args: &mut Args) -> Result<(), Fault> {
    let v = args[0].as_int();
    int(args, v.wrapping_abs());
    Ok(())
}

fn set_bit(words: &mut Vec<u32>, bit: u32, on: bool) {
    let w = (bit >> 5) as usize;
    if words.len() <= w {
        words.resize(w + 1, 0);
    }
    if on {
        words[w] |= 1 << (bit & 31);
    } else {
        words[w] &= !(1 << (bit & 31));
    }
}

/// 0:57 FUN_14041e6c0: a bit of DAT_1409abcb0.
fn saveflag_set(ctx: &mut Ctx<'_>, _: &mut Memory<'_>, args: &mut Args) -> Result<(), Fault> {
    set_bit(&mut ctx.world.save_flags, args[0].value, true);
    Ok(())
}

/// 0:59 FUN_14041e6e0 -> FUN_140433a00.
fn saveflag_check(ctx: &mut Ctx<'_>, _: &mut Memory<'_>, args: &mut Args) -> Result<(), Fault> {
    let bit = args[0].value;
    let word = ctx.world.save_flags.get((bit >> 5) as usize).copied();
    int(args, (word.unwrap_or(0) >> (bit & 31) & 1) as i32);
    Ok(())
}

/// 0:61 FUN_14041deb0: the save's party record of a character
/// (FUN_1403a14e0), as an address. The handle names the character; the
/// host finds the record when it carries out the edit.
fn saveram_get_partram(_: &mut Ctx<'_>, _: &mut Memory<'_>, args: &mut Args) -> Result<(), Fault> {
    let character = args[0].value & 0xff;
    args[0] = Slot::address(PARTRAM_HANDLES + character);
    Ok(())
}

/// The character a 0:61 handle names.
fn partram(handle: u32) -> Option<u8> {
    let c = handle.checked_sub(PARTRAM_HANDLES)?;
    u8::try_from(c).ok()
}

/// 0:95 FUN_14041e7a0: record +0xe = the argument's low byte.
fn partram_set_levelup_type(
    ctx: &mut Ctx<'_>,
    _: &mut Memory<'_>,
    args: &mut Args,
) -> Result<(), Fault> {
    if let Some(character) = partram(args[0].value) {
        let column = args[1].value as u8;
        let call = SaveCall::LevelUpType { character, column };
        ctx.world.mission.save_calls.push(call);
    }
    Ok(())
}

/// 0:92/0:93/0:94/0:96 (`partram_add_attack`, `_wisdom`, `_defence`,
/// `_ap`): the record's byte at `AT` += the argument's low byte.
fn partram_add<const AT: u8>(
    ctx: &mut Ctx<'_>,
    _: &mut Memory<'_>,
    args: &mut Args,
) -> Result<(), Fault> {
    if let Some(character) = partram(args[0].value) {
        let n = args[1].value as u8;
        let call = SaveCall::AddStat {
            character,
            at: AT,
            n,
        };
        ctx.world.mission.save_calls.push(call);
    }
    Ok(())
}

/// 0:75 FUN_14041def0: the character's weapon and second weapon (by
/// character id, not a record handle).
fn saveram_set_weapon(ctx: &mut Ctx<'_>, _: &mut Memory<'_>, args: &mut Args) -> Result<(), Fault> {
    let call = SaveCall::SetWeapon {
        character: args[0].value as u8,
        weapon: args[1].value as u16,
        second: args[2].value as u16,
    };
    ctx.world.mission.save_calls.push(call);
    Ok(())
}

/// 0:97 FUN_14041e8d0 (`item_reduce`).
fn item_reduce(ctx: &mut Ctx<'_>, _: &mut Memory<'_>, args: &mut Args) -> Result<(), Fault> {
    let call = SaveCall::ItemReduce {
        item: args[0].value as u16,
        from: args[1].value,
    };
    ctx.world.mission.save_calls.push(call);
    Ok(())
}

/// 0:98 FUN_14041df40 (`saveram_set_form_ability`).
fn saveram_set_form_ability(
    ctx: &mut Ctx<'_>,
    _: &mut Memory<'_>,
    args: &mut Args,
) -> Result<(), Fault> {
    let call = SaveCall::FormAbility {
        form: args[0].value as u8,
        ability: args[1].value as u16,
    };
    ctx.world.mission.save_calls.push(call);
    Ok(())
}

/// 0:99 FUN_14041e7e0 (`partram_add_ability`).
fn partram_add_ability(
    ctx: &mut Ctx<'_>,
    _: &mut Memory<'_>,
    args: &mut Args,
) -> Result<(), Fault> {
    if let Some(character) = partram(args[0].value) {
        let call = SaveCall::AddAbility {
            character,
            ability: args[1].value as u16,
            equip: args[2].value != 0,
        };
        ctx.world.mission.save_calls.push(call);
    }
    Ok(())
}

/// 0:69 FUN_14041e850: a bit of DAT_1409abc40. [I] FUN_1403f0ea0, the menu's
/// refresh, has nothing to do here.
fn menuflag_set(ctx: &mut Ctx<'_>, _: &mut Memory<'_>, args: &mut Args) -> Result<(), Fault> {
    set_bit(&mut ctx.world.menu_flags, args[0].value, true);
    Ok(())
}

/// 0:89 FUN_14041e870 -> FUN_1403e38f0: a bit of DAT_1409abc40.
fn menuflag_check(ctx: &mut Ctx<'_>, _: &mut Memory<'_>, args: &mut Args) -> Result<(), Fault> {
    let bit = args[0].value;
    let word = ctx.world.menu_flags.get((bit >> 5) as usize).copied();
    int(args, (word.unwrap_or(0) >> (bit & 31) & 1) as i32);
    Ok(())
}

/// 0:73 FUN_14041e860.
fn menuflag_reset(ctx: &mut Ctx<'_>, _: &mut Memory<'_>, args: &mut Args) -> Result<(), Fault> {
    set_bit(&mut ctx.world.menu_flags, args[0].value, false);
    Ok(())
}

/// 0:70 FUN_14041db90 -> FUN_14039ac80: `DAT_1409ab5c4 >> 11 & 0xffffff01`.
/// DAT_1409ab5c4 is word 0x21 of the progress flags at DAT_1409ab540
/// (FUN_14039a980's base), so its bit 11 is flag 0x102b, the second-visit
/// flag `area::progress` sets; the value is the host's handed-over word.
fn progress_is_second(_: &mut Ctx<'_>, _: &mut Memory<'_>, args: &mut Args) -> Result<(), Fault> {
    let word = crate::world::progress_word_value(0x21);
    int(args, (word >> 11 & 0xffff_ff01) as i32);
    Ok(())
}

/// 0:84 FUN_14041d740 -> FUN_1403b7510: the angle between two unit vectors,
/// their NaN lanes zeroed in place.
fn vector_angle(ctx: &mut Ctx<'_>, m: &mut Memory<'_>, args: &mut Args) -> Result<(), Fault> {
    let read = |at: u32| -> Result<[f32; 3], Fault> {
        let mut v = [0f32; 3];
        for (k, c) in v.iter_mut().enumerate() {
            let a = at + k as u32 * 4;
            let lane = ctx.read_f32(m, a).ok_or(Fault::Memory(a))?;
            *c = if lane.is_nan() { 0. } else { lane };
        }
        Ok(v)
    };
    let (a, b) = (read(args[0].value)?, read(args[1].value)?);
    let dot = a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    args[0] = Slot::float(if dot >= 1. {
        0.
    } else if dot <= -1. {
        std::f32::consts::PI
    } else {
        dot.acos()
    });
    Ok(())
}

/// 1:144 FUN_14042b6c0 -> FUN_1403b5bf0: the spawn record's serial (+0x9f0 ->
/// +0x1e), 0 without one.
fn obj_serial(ctx: &mut Ctx<'_>, m: &mut Memory<'_>, args: &mut Args) -> Result<(), Fault> {
    let id = ctx.sys_of_ai(m, args[0].value)?;
    let serial = ctx.object(id)?.sys.spawn_serial;
    int(args, i32::from(serial));
    Ok(())
}

/// 1:154 FUN_140430800.
fn secure_mode_start(ctx: &mut Ctx<'_>, _: &mut Memory<'_>, _: &mut Args) -> Result<(), Fault> {
    ctx.world.status |= status::SECURE_MODE;
    Ok(())
}

/// 1:264 FUN_140430810.
fn secure_mode_end(ctx: &mut Ctx<'_>, _: &mut Memory<'_>, _: &mut Args) -> Result<(), Fault> {
    ctx.world.status &= !status::SECURE_MODE;
    Ok(())
}

/// 1:350 FUN_140430930.
fn close_pete_curtain(ctx: &mut Ctx<'_>, _: &mut Memory<'_>, _: &mut Args) -> Result<(), Fault> {
    ctx.world.status |= status::PETE_CURTAIN;
    Ok(())
}

/// 1:351 FUN_140430940.
fn open_pete_curtain(ctx: &mut Ctx<'_>, _: &mut Memory<'_>, _: &mut Args) -> Result<(), Fault> {
    ctx.world.status &= !status::PETE_CURTAIN;
    Ok(())
}

/// 1:178 FUN_14042d930 -> FUN_1403b86a0: with no route (+0x630 null) a zero
/// vector of w 0, else the route's movement (FUN_14054f980) from the
/// object's position and facing (+0x680), in the trap's own cell.
fn path_movement(ctx: &mut Ctx<'_>, m: &mut Memory<'_>, args: &mut Args) -> Result<(), Fault> {
    let id = ctx.sys_of_ai(m, args[0].value)?;
    let v = super::route::movement(ctx, id)?;
    let cell = ctx.world.static_cell(1, 178, 0);
    for (k, lane) in v.iter().enumerate() {
        ctx.write_f32(m, cell + 4 * k as u32, *lane);
    }
    args[0] = Slot::address(cell);
    Ok(())
}

/// 1:189 FUN_14042cae0 -> FUN_1404196d0: the serial goes on the list at
/// DAT_142ae6690.
fn history_mark(ctx: &mut Ctx<'_>, m: &mut Memory<'_>, args: &mut Args) -> Result<(), Fault> {
    let id = ctx.sys_of_ai(m, args[0].value)?;
    let serial = ctx.object(id)?.sys.spawn_serial;
    ctx.world.history_marks.insert(serial);
    Ok(())
}

/// 1:44 FUN_14042eca0, a jump to FUN_1403fe290: every unit of the area
/// gets back its count of the enemies it made (+0x24 from +0x28), and the
/// room's made list (DAT_142ae5e60's current slot) is emptied. The host does
/// both on its area.
fn history_clear_enemy(ctx: &mut Ctx<'_>, _: &mut Memory<'_>, _: &mut Args) -> Result<(), Fault> {
    ctx.world.history_clears += 1;
    Ok(())
}

/// 1:45 FUN_14042ecb0 -> FUN_1403a4d90 `func_area_activate_unit`: the
/// string's first four characters (up to its end) packed into a word name
/// the registered spawn sets to activate; the host does it on its area
/// (`area::Area::activate_unit`).
fn area_activate_unit(_: &mut Ctx<'_>, m: &mut Memory<'_>, args: &mut Args) -> Result<(), Fault> {
    let text = m.string(args[0].value, 64).unwrap_or_default();
    let name = text
        .iter()
        .take(4)
        .take_while(|&&c| c != 0)
        .enumerate()
        .fold(0u32, |n, (k, &c)| n | u32::from(c) << (8 * k));
    crate::world::request_unit_activation(name);
    Ok(())
}

/// 1:325 FUN_14042c0d0 -> FUN_1403b5fa0 `obj_reaction_callback`:
/// `(object, other, value, target)`. When the object has a script (+0x5b0)
/// its trigger 11 runs (FUN_1403e1840) with the other object, the value, a
/// target record on `target` (FUN_1403bda50 then FUN_1403bee60, group 0)
/// and the word 0x4126. [I] The exe runs it at once on a stack record; here
/// it runs once the calling object's tick is over, the record a static cell
/// of the object.
fn reaction_callback(ctx: &mut Ctx<'_>, m: &mut Memory<'_>, args: &mut Args) -> Result<(), Fault> {
    use crate::world::{PLAYER_HANDLE, PLAYER_OBJECT, object_handle};
    let object = ctx.sys_of_ai(m, args[0].value)?;
    let other = ctx.sys_of_ai(m, args[1].value)?;
    let value = args[2].as_int();
    let target = ctx.sys_of_ai(m, args[3].value)?;
    if object == PLAYER_OBJECT {
        return Ok(());
    }
    // A host object's stand-in: the host runs its trigger-11 case.
    if let Some(&(part, _)) = ctx.world.host_proxies.iter().find(|&&(_, id)| id == object) {
        crate::world::request_host_reaction(part, value);
        return Ok(());
    }
    let record = ctx
        .world
        .static_cell(0xfffd, (object >> 16) as u16, object as u16);
    let id = if target == PLAYER_OBJECT {
        super::target::PLAYER_TARGET
    } else {
        super::target::OBJECT_TARGET | target
    };
    super::target::set_record(
        ctx,
        m,
        record,
        crate::sysobj::Target {
            id,
            kind: -1,
            group: 0,
        },
    )?;
    let other = if other == PLAYER_OBJECT {
        PLAYER_HANDLE
    } else {
        object_handle(other)
    };
    ctx.world.reaction_calls.push((
        object,
        [
            Slot::address(other),
            Slot::int(value),
            Slot::address(record),
            Slot::int(0x4126),
        ],
    ));
    Ok(())
}

/// 1:291 FUN_14042dc10: the object's unit (+0x9e8 of its sysobj), when it
/// has one, levels up (FUN_1403ffe40, then FUN_1403fe320 with no zone
/// object); the host does it on its area.
fn levelup_unit(ctx: &mut Ctx<'_>, m: &mut Memory<'_>, args: &mut Args) -> Result<(), Fault> {
    let id = ctx.sys_of_ai(m, args[0].value)?;
    if let Some(unit) = ctx.object(id)?.sys.unit {
        ctx.world.unit_level_ups.push(unit);
    }
    Ok(())
}

/// 1:190 FUN_14042cb00 -> FUN_1404196b0.
fn is_history_mark(ctx: &mut Ctx<'_>, m: &mut Memory<'_>, args: &mut Args) -> Result<(), Fault> {
    let id = ctx.sys_of_ai(m, args[0].value)?;
    let serial = ctx.object(id)?.sys.spawn_serial;
    let marked = ctx.world.history_marks.contains(&serial);
    int(args, marked as i32);
    Ok(())
}

/// 1:208 FUN_14042d0a0 -> FUN_1404229d0: physics mode 6.
fn is_hover(ctx: &mut Ctx<'_>, m: &mut Memory<'_>, args: &mut Args) -> Result<(), Fault> {
    let id = ctx.sys_of_ai(m, args[0].value)?;
    let hover = ctx.object(id)?.sys.steer.is_some_and(|s| s.hover);
    int(args, hover as i32);
    Ok(())
}

/// 1:239 FUN_14042dbb0: 0 only for an object of a unit (+0x9e8) without bit 3
/// of its word: Sora is in none of its point's zones this frame (or the
/// point is off). Space Paranoids' light walls (`tr_wall`, `tr_block`) leave
/// on 0. A host without units answers 1.
fn is_unit_active(ctx: &mut Ctx<'_>, m: &mut Memory<'_>, args: &mut Args) -> Result<(), Fault> {
    let id = ctx.sys_of_ai(m, args[0].value)?;
    let unit = ctx.object(id)?.sys.unit;
    let off = unit.and_then(|u| ctx.env.unit_zone_hit(u)) == Some(false);
    int(args, i32::from(!off));
    Ok(())
}

/// 1:245 FUN_1403bd290: the battle target table's objects go.
fn target_clear_before_player(
    ctx: &mut Ctx<'_>,
    _: &mut Memory<'_>,
    _: &mut Args,
) -> Result<(), Fault> {
    for t in &mut ctx.world.battle_targets {
        t.object = None;
    }
    Ok(())
}

/// The attack a handle names (`ATTACK_HANDLES + 0x100 * index`).
fn attack_slot(handle: u32) -> Option<usize> {
    let o = handle.checked_sub(crate::world::ATTACK_HANDLES)?;
    (o % 0x100 == 0 && o < 0x0100_0000).then_some((o / 0x100) as usize)
}

/// 2:26 FUN_140432b30: flag bit 6.
fn attack_exec_reflect(
    ctx: &mut Ctx<'_>,
    _: &mut Memory<'_>,
    args: &mut Args,
) -> Result<(), Fault> {
    if let Some(a) = attack_slot(args[0].value)
        .and_then(|k| ctx.world.attacks.get_mut(k))
        .and_then(Option::as_mut)
    {
        a.flags |= 0x40;
    }
    Ok(())
}

/// 2:31 FUN_1404324d0 -> FUN_1404372e0: a new attack with the old one's
/// parameters and another ATKP id. [I] The whole object is copied, where
/// FUN_1404372e0 constructs a fresh one from four of its fields.
fn attack_dup(ctx: &mut Ctx<'_>, _: &mut Memory<'_>, args: &mut Args) -> Result<(), Fault> {
    let old = attack_slot(args[0].value)
        .and_then(|k| ctx.world.attacks.get(k))
        .and_then(Option::as_ref)
        .cloned();
    let Some(mut new) = old else {
        args[0] = Slot::address(0);
        return Ok(());
    };
    new.param_id = args[1].as_int();
    let k = ctx.world.add_attack(new);
    args[0] = Slot::address(crate::world::ATTACK_HANDLES + 0x100 * k as u32);
    Ok(())
}

/// 2:93 FUN_140432220 -> FUN_1403cee00: the damage record's +0x27 is 0, 1, 3,
/// 4, 6, 7, 15 or 16. [I] Taken to be the attack type byte.
fn damage_is_normal(ctx: &mut Ctx<'_>, _: &mut Memory<'_>, args: &mut Args) -> Result<(), Fault> {
    let id = crate::world::object_field(args[0].value).map_or(0, |(id, _)| id);
    let kind = ctx.object(id)?.sys.damage_attack_type;
    int(args, matches!(kind, 0 | 1 | 3 | 4 | 6 | 7 | 15 | 16) as i32);
    Ok(())
}

/// 6:61 FUN_14053ede0: +0xd48, the magic thread `obj_hook` started.
fn obj_is_hook(ctx: &mut Ctx<'_>, m: &mut Memory<'_>, args: &mut Args) -> Result<(), Fault> {
    let id = ctx.sys_of_ai(m, args[0].value)?;
    let hooked = ctx.object(id)?.sys.hook.is_some();
    int(args, hooked as i32);
    Ok(())
}

/// 10:55 FUN_1405371c0 -> FUN_140540310: bit 0 of the searcher's flag halfword
/// (+6). [I] Taken, not yet read by the search.
fn searcher_check_hide_from_friend(
    ctx: &mut Ctx<'_>,
    m: &mut Memory<'_>,
    args: &mut Args,
) -> Result<(), Fault> {
    let at = args[0].value + 4;
    let word = ctx.read_u32(m, at).ok_or(Fault::Memory(at))?;
    let on = u32::from(args[1].value != 0);
    let word = word & !(1 << 16) | on << 16;
    ctx.write_u32(m, at, word)
        .then_some(())
        .ok_or(Fault::Memory(at))
}

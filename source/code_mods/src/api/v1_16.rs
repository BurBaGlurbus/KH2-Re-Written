//! Host API 1.16: Sora's own commands started from code, what he wears,
//! damage scaled and hits kept off for a time, his speed, jump and
//! abilities changed while a mod holds them, the field slowed or stopped,
//! and a mod's own rows in the command menu. Each records an ask the field
//! carries out on its tick (`frame`).

use super::*;
use crate::frame::{can, field};

/// The field runs, Sora takes commands and nothing holds him (a menu, an
/// event, a talk).
fn can_act(h: &Host) -> bool {
    h.snapshot.can & can::ACT != 0
        && h.snapshot.field & (field::RUNNING | field::MENU | field::EVENT | field::LOADING)
            == field::RUNNING
}

/// An ask of the kind a command is: recorded when Sora can take one.
fn act(c: &mut C<'_>, set: impl FnOnce(&mut frame::Acts)) -> i32 {
    let h = c.data_mut();
    if !can_act(h) {
        return ERR_NONE;
    }
    set(&mut h.req.acts);
    0
}

fn running(h: &Host) -> bool {
    h.snapshot.field & field::RUNNING != 0
}

pub(super) fn link(linker: &mut Linker<Host>, m: &str) -> Result<()> {
    linker.func_wrap(m, "player_attack", |mut c: C<'_>, record: i32| -> i32 {
        let Ok(record) = u16::try_from(record) else {
            return ERR_ARG;
        };
        act(&mut c, |a| a.attack = Some(record))
    })?;
    linker.func_wrap(
        m,
        "player_cast",
        |mut c: C<'_>, magic: i32, target: i32| -> i32 {
            if !(0..6).contains(&magic) || !(0..=PARTY_TARGETS).contains(&target) {
                return ERR_ARG;
            }
            let levels = c.data().snapshot.save.as_ref().and_then(|s| s.magic);
            match levels {
                None => return ERR_NONE,
                Some(l) if l[magic as usize] == 0 => return ERR_MISSING,
                Some(_) => {}
            }
            act(&mut c, |a| a.cast = Some((magic as u8, target as u8)))
        },
    )?;
    linker.func_wrap(m, "player_use_item", |mut c: C<'_>, item: i32| -> i32 {
        let Ok(item) = u16::try_from(item) else {
            return ERR_ARG;
        };
        if item == 0 {
            return ERR_ARG;
        }
        let carried = c
            .data()
            .snapshot
            .save
            .as_ref()
            .is_some_and(|s| s.equipment[3].contains(&item));
        if !carried {
            return ERR_MISSING;
        }
        act(&mut c, |a| a.item = Some(item))
    })?;
    linker.func_wrap(m, "drive_change", |mut c: C<'_>, form: i32| -> i32 {
        if !(0..=5).contains(&form) {
            return ERR_ARG;
        }
        act(&mut c, |a| a.drive = Some(form as u8))
    })?;
    linker.func_wrap(m, "deck_command_count", |c: C<'_>| -> i32 {
        c.data().snapshot.deck.len() as i32
    })?;
    linker.func_wrap(
        m,
        "deck_command_get",
        |mut c: C<'_>, index: i32, out: i32| -> Result<i32> {
            let Some(d) = usize::try_from(index)
                .ok()
                .and_then(|i| c.data().snapshot.deck.get(i).copied())
            else {
                return Ok(0);
            };
            let mut bytes = Vec::with_capacity(16);
            for v in [
                i32::from(d.command),
                i32::from(d.kind),
                i32::from(d.usable),
                i32::from(d.cost),
            ] {
                bytes.extend(v.to_le_bytes());
            }
            write_bytes(&mut c, out, &bytes, "deck_command_get")?;
            Ok(1)
        },
    )?;
    linker.func_wrap(m, "deck_command", |mut c: C<'_>, command: i32| -> i32 {
        let Ok(command) = u16::try_from(command) else {
            return ERR_ARG;
        };
        let listed = c
            .data()
            .snapshot
            .deck
            .iter()
            .find(|d| d.command == command)
            .copied();
        match listed {
            None => ERR_MISSING,
            Some(d) if !d.usable => ERR_NONE,
            Some(_) => act(&mut c, |a| a.deck = Some(command)),
        }
    })?;
    linker.func_wrap(m, "reaction_take", |mut c: C<'_>| -> i32 {
        let h = c.data_mut();
        let Some(command) = h.snapshot.reaction else {
            return ERR_NONE;
        };
        if !running(h) {
            return ERR_NONE;
        }
        h.req.acts.reaction = true;
        i32::from(command)
    })?;
    linker.func_wrap(
        m,
        "equip",
        |mut c: C<'_>, kind: i32, slot: i32, item: i32| -> i32 {
            let (Ok(slot), Ok(item)) = (u8::try_from(slot), u16::try_from(item)) else {
                return ERR_ARG;
            };
            if !(0..=2).contains(&kind) || (kind == 0 && (slot != 0 || item == 0)) {
                return ERR_ARG;
            }
            let h = c.data();
            let Some(save) = h.snapshot.save.as_ref() else {
                return ERR_NONE;
            };
            let worn = &save.equipment[kind as usize];
            if usize::from(slot) >= worn.len() {
                return ERR_ARG;
            }
            if worn[usize::from(slot)] == item {
                return 0;
            }
            if item != 0 {
                // An item of the slot's kind, and one in the stock.
                let names = &h.snapshot.item_names;
                if names.is_empty() {
                    return ERR_NONE;
                }
                match names.iter().find(|i| i.id == item) {
                    Some(i) if i.kind == EQUIP_KINDS[kind as usize] => {}
                    Some(_) => return ERR_ARG,
                    None => return ERR_MISSING,
                }
                if save.items.get(&item).copied().unwrap_or(0) == 0 {
                    return ERR_MISSING;
                }
            }
            save_op(&mut c, frame::SaveOp::Equip(kind as u8, slot, item))
        },
    )?;
    linker.func_wrap(
        m,
        "damage_scale",
        |mut c: C<'_>, side: i32, percent: i32| -> i32 {
            if !(0..3).contains(&side) || !(0..=DAMAGE_PERCENT).contains(&percent) {
                return ERR_ARG;
            }
            c.data_mut().req.damage[side as usize] = (percent != 100).then_some(percent as u16);
            0
        },
    )?;
    linker.func_wrap(
        m,
        "player_invulnerable",
        |mut c: C<'_>, ticks: i32| -> i32 {
            if !(1..=INVULNERABLE_TICKS).contains(&ticks) {
                return ERR_ARG;
            }
            let h = c.data_mut();
            if !running(h) || h.snapshot.player.is_none() {
                return ERR_NONE;
            }
            h.req.invulnerable = h.req.invulnerable.max(ticks as u16);
            0
        },
    )?;
    linker.func_wrap(
        m,
        "enemy_invulnerable",
        |mut c: C<'_>, id: i32, ticks: i32| -> i32 {
            if !(1..=INVULNERABLE_TICKS).contains(&ticks) {
                return ERR_ARG;
            }
            let h = c.data_mut();
            if !running(h) {
                return ERR_NONE;
            }
            if !h.snapshot.enemies.iter().any(|e| e.id == id as u32) {
                return ERR_MISSING;
            }
            if h.req.enemy_invulnerable.len() >= ENEMY_OPS {
                return ERR_LIMIT;
            }
            h.req.enemy_invulnerable.push((id as u32, ticks as u16));
            0
        },
    )?;
    linker.func_wrap(
        m,
        "player_tune",
        |mut c: C<'_>, what: i32, percent: i32| -> i32 {
            if !(0..3).contains(&what) || !(TUNE_PERCENT.0..=TUNE_PERCENT.1).contains(&percent) {
                return ERR_ARG;
            }
            c.data_mut().req.tune[what as usize] = if percent == 100 { 0 } else { percent as u16 };
            0
        },
    )?;
    linker.func_wrap(
        m,
        "ability_grant",
        |mut c: C<'_>, ability: i32, on: i32| -> i32 {
            if !(1..0x8000).contains(&ability) {
                return ERR_ARG;
            }
            let ability = ability as u16;
            let grants = &mut c.data_mut().req.grants;
            let had = grants.contains(&ability);
            if on == 0 {
                grants.retain(|a| *a != ability);
                return if had { 0 } else { ERR_NONE };
            }
            if had {
                return 0;
            }
            if grants.len() >= GRANTS {
                return ERR_LIMIT;
            }
            grants.push(ability);
            0
        },
    )?;
    linker.func_wrap(
        m,
        "field_speed",
        |mut c: C<'_>, percent: i32, ticks: i32| -> i32 {
            let most = match percent {
                0 => STOP_TICKS,
                10..=100 => SPEED_TICKS,
                _ => return ERR_ARG,
            };
            if !(1..=most).contains(&ticks) {
                return ERR_ARG;
            }
            let h = c.data_mut();
            if !running(h) || crate::duel::speed().is_some() {
                return ERR_NONE;
            }
            h.req.speed = Some((percent as u8, ticks as u16));
            0
        },
    )?;
    linker.func_wrap(
        m,
        "deck_rows",
        |mut c: C<'_>, list: i32, ptr: i32, len: i32| -> Result<i32> {
            if !(1..=2).contains(&list) {
                return Ok(ERR_ARG);
            }
            if len < 0 || len as usize > LIST_ROWS * (LIST_ROW + 1) {
                return Ok(ERR_LIMIT);
            }
            let text = read_str(&mut c, ptr, len, "deck_rows")?;
            let rows: Vec<String> = if text.is_empty() {
                Vec::new()
            } else {
                text.split('\n').map(str::to_owned).collect()
            };
            if rows.len() > LIST_ROWS || rows.iter().any(|r| r.len() > LIST_ROW) {
                return Ok(ERR_LIMIT);
            }
            if rows.iter().any(|r| r.trim().is_empty()) {
                return Ok(ERR_ARG);
            }
            c.data_mut().req.deck_rows[list as usize - 1] = rows;
            Ok(0)
        },
    )?;
    linker.func_wrap(
        m,
        "deck_attack",
        |mut c: C<'_>, ptr: i32, len: i32| -> Result<i32> {
            if len < 0 || len as usize > LIST_ROW {
                return Ok(ERR_LIMIT);
            }
            let label = read_str(&mut c, ptr, len, "deck_attack")?;
            if label.contains('\n') || (!label.is_empty() && label.trim().is_empty()) {
                return Ok(ERR_ARG);
            }
            c.data_mut().req.deck_attack = (!label.is_empty()).then_some(label);
            Ok(0)
        },
    )?;
    Ok(())
}

//! Host API 1.17: the room's mission, the shops, the world map's worlds,
//! the Journal's flags, chests, puzzle pieces, the workshop, EXP and
//! levels. Reads come from the snapshot; changes are asks the field
//! carries out after the mods' tick (`frame`).

use super::*;
use crate::frame::field;

fn running(h: &Host) -> bool {
    h.snapshot.field & field::RUNNING != 0
}

fn i32s(values: &[i32]) -> Vec<u8> {
    values.iter().flat_map(|v| v.to_le_bytes()).collect()
}

pub(super) fn link(linker: &mut Linker<Host>, m: &str) -> Result<()> {
    linker.func_wrap(
        m,
        "mission_state",
        |mut c: C<'_>, out: i32, cap: i32| -> Result<i32> {
            let h = c.data();
            if h.snapshot.area.is_none() {
                return Ok(ERR_NONE);
            }
            let mut v = [0, 0, -1, 0, -1, -1, -1, -1, -1, 0];
            if let Some(m) = h.snapshot.mission.as_deref() {
                v[0] = i32::from(m.state);
                v[1] = m.id as i32;
                if let Some((frames, down)) = m.timer {
                    v[2] = frames;
                    v[3] = i32::from(down);
                }
                for (k, c) in m.counts.iter().enumerate() {
                    v[4 + k] = c.unwrap_or(-1);
                }
                v[7] = m.combo.unwrap_or(-1);
                v[8] = m.watch.unwrap_or(-1);
                v[9] = m.end;
            }
            let n = usize::try_from(cap).unwrap_or(0).min(MISSION_VALUES);
            write_bytes(&mut c, out, &i32s(&v[..n]), "mission_state")?;
            Ok(n as i32)
        },
    )?;
    linker.func_wrap(
        m,
        "mission_name",
        |mut c: C<'_>, out: i32, cap: i32| -> Result<i32> {
            let name = match c.data().snapshot.mission.as_deref() {
                Some(m) => m.name.clone(),
                None => return Ok(0),
            };
            let n = usize::try_from(cap).unwrap_or(0).min(name.len());
            write_bytes(&mut c, out, &name.as_bytes()[..n], "mission_name")?;
            Ok(name.len() as i32)
        },
    )?;
    linker.func_wrap(
        m,
        "mission_start",
        |mut c: C<'_>, ptr: i32, len: i32| -> Result<i32> {
            if len <= 0 || len as usize > MISSION_NAME {
                return Ok(ERR_ARG);
            }
            let name = read_str(&mut c, ptr, len, "mission_start")?;
            if !name
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
            {
                return Ok(ERR_ARG);
            }
            let h = c.data_mut();
            if !running(h) || h.snapshot.area.is_none() || h.snapshot.mission.is_some() {
                return Ok(ERR_NONE);
            }
            if h.req.mission.is_some() {
                return Ok(ERR_LIMIT);
            }
            h.req.mission = Some(name);
            Ok(0)
        },
    )?;
    linker.func_wrap(m, "mission_stop", |mut c: C<'_>| -> i32 {
        let h = c.data_mut();
        // (Whose it is the field knows: it drops only the asking mod's.)
        let a_mods = h
            .snapshot
            .mission
            .as_deref()
            .is_some_and(|m| m.by_mod.is_some());
        if !a_mods || !running(h) {
            return ERR_NONE;
        }
        h.req.mission_stop = true;
        0
    })?;
    linker.func_wrap(m, "shop_count", |c: C<'_>| -> i32 {
        c.data().snapshot.shops.len() as i32
    })?;
    linker.func_wrap(m, "shop_signal", |c: C<'_>, index: i32| -> i32 {
        usize::try_from(index)
            .ok()
            .and_then(|i| c.data().snapshot.shops.get(i))
            .map_or(ERR_ARG, |s| i32::from(s.signal))
    })?;
    linker.func_wrap(
        m,
        "shop_goods",
        |mut c: C<'_>, signal: i32, out: i32, cap: i32| -> Result<i32> {
            let goods = match c
                .data()
                .snapshot
                .shops
                .iter()
                .find(|s| i32::from(s.signal) == signal)
            {
                Some(s) => s.goods.clone(),
                None => return Ok(ERR_MISSING),
            };
            let n = usize::try_from(cap).unwrap_or(0).min(goods.len());
            let values: Vec<i32> = goods[..n].iter().map(|&g| i32::from(g)).collect();
            write_bytes(&mut c, out, &i32s(&values), "shop_goods")?;
            Ok(goods.len() as i32)
        },
    )?;
    linker.func_wrap(m, "shop_open", |mut c: C<'_>, signal: i32| -> i32 {
        let h = c.data_mut();
        let Some(signal) = i16::try_from(signal)
            .ok()
            .filter(|s| h.snapshot.shops.iter().any(|shop| shop.signal == *s))
        else {
            return ERR_MISSING;
        };
        let held = field::MENU | field::EVENT | field::LOADING;
        if h.snapshot.field & (field::RUNNING | held) != field::RUNNING {
            return ERR_NONE;
        }
        h.req.shop_open = Some(signal);
        0
    })?;
    linker.func_wrap(
        m,
        "shop_stock",
        |mut c: C<'_>, signal: i32, item: i32, how: i32| -> i32 {
            let h = c.data_mut();
            if !(0..=2).contains(&how) {
                return ERR_ARG;
            }
            let (Ok(signal), Ok(item)) = (i16::try_from(signal), u16::try_from(item)) else {
                return ERR_ARG;
            };
            if h.snapshot.shops.is_empty() || h.snapshot.item_names.is_empty() {
                return ERR_NONE;
            }
            let kind = h.snapshot.item_names.iter().find(|i| i.id == item);
            let (true, Some(kind)) = (
                h.snapshot.shops.iter().any(|s| s.signal == signal),
                kind.map(|i| i.kind),
            ) else {
                return ERR_MISSING;
            };
            // The shop screen has pages for the kinds up to the materials'.
            if how == 1 && kind > 0x10 {
                return ERR_ARG;
            }
            let list = &mut h.req.shop_stock;
            list.retain(|&(s, i, _)| (s, i) != (signal, item));
            if how != 0 {
                if list.len() >= SHOP_CHANGES {
                    return ERR_LIMIT;
                }
                list.push((signal, item, how == 1));
            }
            0
        },
    )?;
    linker.func_wrap(m, "chest_bit", |c: C<'_>, index: i32| -> i32 {
        let Some(room) = c.data().snapshot.room.as_deref() else {
            return ERR_NONE;
        };
        usize::try_from(index)
            .ok()
            .and_then(|i| room.chests.get(i))
            .map_or(ERR_ARG, |chest| i32::from(chest.bit))
    })?;
    linker.func_wrap(m, "world_state", |c: C<'_>, world: i32| -> i32 {
        let Some(p) = c.data().snapshot.progress.as_deref() else {
            return ERR_NONE;
        };
        usize::try_from(world)
            .ok()
            .and_then(|w| p.worlds.get(w))
            .map_or(ERR_ARG, |&s| i32::from(s))
    })?;
    linker.func_wrap(
        m,
        "world_state_set",
        |mut c: C<'_>, world: i32, state: i32| -> i32 {
            let Some(p) = c.data().snapshot.progress.clone() else {
                return ERR_NONE;
            };
            let known = usize::try_from(world).is_ok_and(|w| w < p.worlds.len());
            if !known || !(0..=2).contains(&state) {
                return ERR_ARG;
            }
            save_op(&mut c, frame::SaveOp::World(world as u8, state as u8))
        },
    )?;
    linker.func_wrap(m, "menu_flag", |c: C<'_>, flag: i32| -> i32 {
        let Some(p) = c.data().snapshot.progress.as_deref() else {
            return ERR_NONE;
        };
        let Some(word) = usize::try_from(flag)
            .ok()
            .and_then(|f| p.menu_flags.get(f >> 5))
        else {
            return ERR_ARG;
        };
        (word >> (flag & 31) & 1) as i32
    })?;
    linker.func_wrap(
        m,
        "menu_flag_set",
        |mut c: C<'_>, flag: i32, on: i32| -> i32 {
            let Some(p) = c.data().snapshot.progress.clone() else {
                return ERR_NONE;
            };
            if !usize::try_from(flag).is_ok_and(|f| f >> 5 < p.menu_flags.len()) {
                return ERR_ARG;
            }
            save_op(&mut c, frame::SaveOp::MenuFlag(flag as u32, on != 0))
        },
    )?;
    linker.func_wrap(m, "chest_opened", |c: C<'_>, bit: i32| -> i32 {
        let Some(p) = c.data().snapshot.progress.as_deref() else {
            return ERR_NONE;
        };
        let Some(byte) = usize::try_from(bit)
            .ok()
            .filter(|&b| b != 0)
            .and_then(|b| p.chests.get(b >> 3))
        else {
            return ERR_ARG;
        };
        i32::from(byte >> (bit & 7) & 1)
    })?;
    linker.func_wrap(
        m,
        "chest_opened_set",
        |mut c: C<'_>, bit: i32, on: i32| -> i32 {
            let Some(p) = c.data().snapshot.progress.clone() else {
                return ERR_NONE;
            };
            if !usize::try_from(bit).is_ok_and(|b| b != 0 && b >> 3 < p.chests.len()) {
                return ERR_ARG;
            }
            save_op(&mut c, frame::SaveOp::Chest(bit as u16, on != 0))
        },
    )?;
    linker.func_wrap(
        m,
        "puzzle_piece",
        |c: C<'_>, puzzle: i32, piece: i32| -> i32 {
            let Some(p) = c.data().snapshot.progress.as_deref() else {
                return ERR_NONE;
            };
            // (No camp menu in the room: no pieces are kept.)
            if p.puzzles == 0 {
                return ERR_NONE;
            }
            if !(0..i32::from(p.puzzles)).contains(&puzzle) || !(0..64).contains(&piece) {
                return ERR_ARG;
            }
            i32::from(p.pieces.contains(&(puzzle as u8, piece as u8)))
        },
    )?;
    linker.func_wrap(
        m,
        "puzzle_piece_set",
        |mut c: C<'_>, puzzle: i32, piece: i32, on: i32| -> i32 {
            let Some(p) = c.data().snapshot.progress.clone() else {
                return ERR_NONE;
            };
            if p.puzzles == 0 {
                return ERR_NONE;
            }
            if !(0..i32::from(p.puzzles)).contains(&puzzle) || !(0..64).contains(&piece) {
                return ERR_ARG;
            }
            save_op(
                &mut c,
                frame::SaveOp::Piece(puzzle as u8, piece as u8, on != 0),
            )
        },
    )?;
    linker.func_wrap(
        m,
        "synthesis_state",
        |mut c: C<'_>, out: i32, cap: i32| -> Result<i32> {
            let Some(s) = c
                .data()
                .snapshot
                .progress
                .as_deref()
                .and_then(|p| p.synthesis.clone())
            else {
                return Ok(ERR_NONE);
            };
            let v = [
                i32::from(s.level),
                s.exp as i32,
                s.known as i32,
                s.made as i32,
            ];
            let n = usize::try_from(cap).unwrap_or(0).min(v.len());
            write_bytes(&mut c, out, &i32s(&v[..n]), "synthesis_state")?;
            Ok(n as i32)
        },
    )?;
    linker.func_wrap(m, "synthesis_stock", |c: C<'_>, item: i32| -> i32 {
        let Some(s) = c
            .data()
            .snapshot
            .progress
            .as_deref()
            .and_then(|p| p.synthesis.as_ref())
        else {
            return ERR_NONE;
        };
        s.store
            .iter()
            .find(|&&(id, _)| i32::from(id) == item)
            .map_or(ERR_MISSING, |&(_, n)| i32::from(n))
    })?;
    linker.func_wrap(
        m,
        "synthesis_stock_set",
        |mut c: C<'_>, item: i32, count: i32| -> i32 {
            let Some(p) = c.data().snapshot.progress.clone() else {
                return ERR_NONE;
            };
            let Some(s) = p.synthesis.as_ref() else {
                return ERR_NONE;
            };
            if !(0..=SYNTHESIS_STOCK).contains(&count) {
                return ERR_ARG;
            }
            if !s.store.iter().any(|&(id, _)| i32::from(id) == item) {
                return ERR_MISSING;
            }
            save_op(
                &mut c,
                frame::SaveOp::SynthesisStock(item as u16, count as u16),
            )
        },
    )?;
    linker.func_wrap(m, "player_exp_add", |mut c: C<'_>, exp: i32| -> i32 {
        if !(1..=EXP_ADD).contains(&exp) {
            return ERR_ARG;
        }
        let keeps = c
            .data()
            .snapshot
            .save
            .as_ref()
            .and_then(|s| s.stats)
            .is_some_and(|s| s.exp >= 0);
        if !keeps {
            return ERR_NONE;
        }
        save_op(&mut c, frame::SaveOp::Exp(exp as u32))
    })?;
    linker.func_wrap(
        m,
        "form_level_set",
        |mut c: C<'_>, form: i32, level: i32| -> i32 {
            if !(1..=5).contains(&form) || !(1..=FORM_LEVEL).contains(&level) {
                return ERR_ARG;
            }
            let Some(forms) = c.data().snapshot.save.as_ref().and_then(|s| s.forms) else {
                return ERR_NONE;
            };
            let (now, _, owned) = forms[form as usize - 1];
            if !owned {
                return ERR_MISSING;
            }
            if level < i32::from(now) {
                return ERR_ARG;
            }
            // The game's cap: 2 and one more for each form owned.
            let cap = 2 + forms[..5].iter().filter(|f| f.2).count() as i32;
            if level > cap {
                return ERR_LIMIT;
            }
            if level == i32::from(now) {
                return 0;
            }
            save_op(&mut c, frame::SaveOp::FormLevel(form as u8, level as u8))
        },
    )?;
    linker.func_wrap(m, "summon_level_set", |mut c: C<'_>, level: i32| -> i32 {
        if !(1..=FORM_LEVEL).contains(&level) {
            return ERR_ARG;
        }
        let Some((now, _)) = c.data().snapshot.save.as_ref().and_then(|s| s.summon) else {
            return ERR_NONE;
        };
        if level < i32::from(now) {
            return ERR_ARG;
        }
        if level == i32::from(now) {
            return 0;
        }
        save_op(&mut c, frame::SaveOp::SummonLevel(level as u8))
    })?;
    Ok(())
}

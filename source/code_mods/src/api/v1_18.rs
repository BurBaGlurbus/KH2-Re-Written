//! Host API 1.18: the room and its enemies. An enemy's acts read and
//! started, a motion played, an enemy frozen and turned on a party member;
//! the room's exits read and shut; solid boxes of a mod's own; the room's
//! fog, tint and light table; people and chests hidden. Reads come from
//! the snapshot; changes are asks the field carries out after the mods'
//! tick (`frame`). What is asked of a room ends when Sora leaves it.

use super::*;
use crate::frame::{can, field};

fn running(h: &Host) -> bool {
    h.snapshot.field & field::RUNNING != 0
}

/// The enemy `id` names, living.
fn enemy(h: &Host, id: i32) -> Option<&frame::Enemy> {
    h.snapshot
        .enemies
        .iter()
        .find(|e| e.id == id as u32 && e.alive)
}

/// `on` adds `value` to a mod's list and its absence takes it out: 0, or
/// -3 past `most`.
fn hold<T: PartialEq>(list: &mut Vec<T>, value: T, on: bool, most: usize) -> i32 {
    let at = list.iter().position(|v| *v == value);
    match (on, at) {
        (true, None) if list.len() >= most => return ERR_LIMIT,
        (true, None) => list.push(value),
        (false, Some(k)) => {
            list.remove(k);
        }
        _ => {}
    }
    0
}

pub(super) fn link(linker: &mut Linker<Host>, m: &str) -> Result<()> {
    linker.func_wrap(m, "enemy_act_count", |c: C<'_>, id: i32| -> i32 {
        enemy(c.data(), id).map_or(ERR_MISSING, |e| e.acts.len() as i32)
    })?;
    linker.func_wrap(
        m,
        "enemy_act_name",
        |mut c: C<'_>, id: i32, index: i32, out: i32, cap: i32| -> Result<i32> {
            let Some(e) = enemy(c.data(), id) else {
                return Ok(ERR_MISSING);
            };
            let Some(name) = usize::try_from(index).ok().and_then(|i| e.acts.get(i)) else {
                return Ok(ERR_ARG);
            };
            let name = name.clone();
            let n = usize::try_from(cap).unwrap_or(0).min(name.len());
            write_bytes(&mut c, out, &name.as_bytes()[..n], "enemy_act_name")?;
            Ok(name.len() as i32)
        },
    )?;
    // An act or a motion of a script's enemy, as one more change to the
    // room's enemies (`enemy_set_hp`'s list and limit).
    fn script_op(
        c: &mut C<'_>,
        id: i32,
        number: i32,
        act: bool,
        op: impl FnOnce(u32, u16) -> frame::EnemyOp,
    ) -> i32 {
        let h = c.data_mut();
        if !running(h) {
            return ERR_NONE;
        }
        let Some(e) = enemy(h, id) else {
            return ERR_MISSING;
        };
        // A hand-made enemy has no act table and takes no motion by slot.
        if e.acts.is_empty() {
            return ERR_NONE;
        }
        let most = if act { e.acts.len() as i32 } else { 256 };
        if !(0..most).contains(&number) {
            return ERR_ARG;
        }
        if h.req.enemy_ops.len() >= ENEMY_OPS {
            return ERR_LIMIT;
        }
        h.req.enemy_ops.push(op(id as u32, number as u16));
        0
    }
    linker.func_wrap(m, "enemy_act", |mut c: C<'_>, id: i32, index: i32| {
        script_op(&mut c, id, index, true, frame::EnemyOp::Act)
    })?;
    linker.func_wrap(m, "enemy_motion", |mut c: C<'_>, id: i32, slot: i32| {
        script_op(&mut c, id, slot, false, frame::EnemyOp::Motion)
    })?;
    linker.func_wrap(
        m,
        "enemy_freeze",
        |mut c: C<'_>, id: i32, ticks: i32| -> i32 {
            if !(0..=FREEZE_TICKS).contains(&ticks) {
                return ERR_ARG;
            }
            let h = c.data_mut();
            if !running(h) {
                return ERR_NONE;
            }
            if enemy(h, id).is_none() {
                return ERR_MISSING;
            }
            let list = &mut h.req.enemy_freeze;
            list.retain(|f| f.0 != id as u32);
            if list.len() >= FREEZES {
                return ERR_LIMIT;
            }
            list.push((id as u32, ticks as u16));
            0
        },
    )?;
    linker.func_wrap(
        m,
        "enemy_target",
        |mut c: C<'_>, id: i32, who: i32| -> i32 {
            if !(0..=3).contains(&who) {
                return ERR_ARG;
            }
            let h = c.data_mut();
            if !running(h) {
                return ERR_NONE;
            }
            if enemy(h, id).is_none() {
                return ERR_MISSING;
            }
            // A member who is not standing in the field cannot be aimed at.
            let away = frame::party_flag::OUT | frame::party_flag::HELD | frame::party_flag::DOWN;
            if who > 0
                && !h.snapshot.party.as_deref().is_some_and(|p| {
                    p.members
                        .get(who as usize - 1)
                        .is_some_and(|m| m.flags & away == 0)
                })
            {
                return ERR_MISSING;
            }
            let list = &mut h.req.enemy_targets;
            list.retain(|t| t.0 != id as u32);
            if who > 0 {
                if list.len() >= TARGETS {
                    return ERR_LIMIT;
                }
                list.push((id as u32, who as u8));
            }
            0
        },
    )?;
    linker.func_wrap(m, "exit_count", |c: C<'_>| -> i32 {
        let h = c.data();
        if h.snapshot.area.is_none() {
            return ERR_NONE;
        }
        h.snapshot.exits.len() as i32
    })?;
    linker.func_wrap(
        m,
        "exit_state",
        |mut c: C<'_>, index: i32, out: i32| -> Result<i32> {
            let Some(e) = usize::try_from(index)
                .ok()
                .and_then(|i| c.data().snapshot.exits.get(i))
                .copied()
            else {
                return Ok(0);
            };
            let mut b = Vec::with_capacity(EXIT_BYTES);
            for v in [
                e.point as i32,
                i32::from(e.world),
                i32::from(e.area),
                i32::from(e.entrance),
                e.flags as i32,
                i32::from(e.shape),
            ] {
                b.extend(v.to_le_bytes());
            }
            for v in e.centre.into_iter().chain(e.half).chain([e.yaw]) {
                b.extend(v.to_le_bytes());
            }
            write_bytes(&mut c, out, &b, "exit_state")?;
            Ok(1)
        },
    )?;
    linker.func_wrap(
        m,
        "exit_block",
        |mut c: C<'_>, index: i32, on: i32| -> i32 {
            let h = c.data_mut();
            let Some(e) = usize::try_from(index)
                .ok()
                .and_then(|i| h.snapshot.exits.get(i))
            else {
                return if h.snapshot.area.is_none() {
                    ERR_NONE
                } else {
                    ERR_ARG
                };
            };
            let to = (e.world, e.area);
            hold(&mut h.req.exits_shut, to, on != 0, EXITS_SHUT)
        },
    )?;
    linker.func_wrap(m, "room_fog_get", |mut c: C<'_>, out: i32| -> Result<i32> {
        let Some(look) = c.data().snapshot.look else {
            return Ok(ERR_NONE);
        };
        let f = look.fog.unwrap_or_default();
        let v = [
            if look.fog.is_some() { 1. } else { 0. },
            f32::from(f.colour[0]),
            f32::from(f.colour[1]),
            f32::from(f.colour[2]),
            f.near,
            f.far,
            f.min,
            f.max,
        ];
        write_f32s(&mut c, out, &v, "room_fog_get")?;
        Ok(1)
    })?;
    linker.func_wrap(
        m,
        "room_fog_set",
        |mut c: C<'_>, r: i32, g: i32, b: i32, near: f32, far: f32, min: f32, max: f32| -> i32 {
            let byte = |v: i32| u8::try_from(v).ok();
            let (Some(r), Some(g), Some(b)) = (byte(r), byte(g), byte(b)) else {
                return ERR_ARG;
            };
            let fine = near.is_finite()
                && far.is_finite()
                && near >= 0.
                && far > near
                && (0. ..=255.).contains(&min)
                && (min..=255.).contains(&max);
            // (Least 0, most 255 and the neutral grey are what the game
            // reads as "no fog": the room's surfaces would keep theirs.)
            if !fine || (min == 0. && max == 255. && [r, g, b] == [0x80; 3]) {
                return ERR_ARG;
            }
            let h = c.data_mut();
            // A room with no fog of its own has no fogged surfaces to
            // change.
            if !h.snapshot.look.is_some_and(|l| l.fog.is_some()) {
                return ERR_NONE;
            }
            h.req.fog = Some(frame::Fog {
                colour: [r, g, b],
                near,
                far,
                min,
                max,
            });
            0
        },
    )?;
    linker.func_wrap(m, "room_fog_reset", |mut c: C<'_>| {
        c.data_mut().req.fog = None;
    })?;
    linker.func_wrap(
        m,
        "room_tint",
        |mut c: C<'_>, r: i32, g: i32, b: i32| -> i32 {
            let byte = |v: i32| u8::try_from(v).ok();
            let (Some(r), Some(g), Some(b)) = (byte(r), byte(g), byte(b)) else {
                return ERR_ARG;
            };
            let h = c.data_mut();
            if h.snapshot.area.is_none() {
                return ERR_NONE;
            }
            h.req.tint = ([r, g, b] != [0x80; 3]).then_some([r, g, b]);
            0
        },
    )?;
    linker.func_wrap(
        m,
        "room_light_get",
        |mut c: C<'_>, index: i32, out: i32| -> Result<i32> {
            let Some(look) = c.data().snapshot.look else {
                return Ok(ERR_NONE);
            };
            let Some(row) = usize::try_from(index).ok().and_then(|i| look.lights.get(i)) else {
                return Ok(ERR_ARG);
            };
            write_bytes(&mut c, out, row, "room_light_get")?;
            Ok(1)
        },
    )?;
    linker.func_wrap(
        m,
        "room_light_set",
        |mut c: C<'_>, index: i32, rgba: i32, on: i32| -> i32 {
            if !(0..16).contains(&index) {
                return ERR_ARG;
            }
            let h = c.data_mut();
            if h.snapshot.look.is_none() {
                return ERR_NONE;
            }
            let list = &mut h.req.lights;
            list.retain(|l| i32::from(l.0) != index);
            if on != 0 {
                list.push((index as u8, (rgba as u32).to_le_bytes()));
            }
            0
        },
    )?;
    linker.func_wrap(
        m,
        "solid_box",
        |mut c: C<'_>,
         key: i32,
         x: f32,
         y: f32,
         z: f32,
         hx: f32,
         hy: f32,
         hz: f32,
         yaw: f32|
         -> i32 {
            let sized = [hx, hy, hz]
                .iter()
                .all(|h| (SOLID_HALF.0..=SOLID_HALF.1).contains(h));
            if !sized || ![x, y, z, yaw].iter().all(|v| v.is_finite()) {
                return ERR_ARG;
            }
            let h = c.data_mut();
            if h.snapshot.area.is_none() || h.snapshot.can & can::SOLIDS == 0 {
                return ERR_NONE;
            }
            let solid = frame::Solid {
                key: key as u32,
                centre: [x, y, z],
                half: [hx, hy, hz],
                yaw,
            };
            let list = &mut h.req.solids;
            match list.iter().position(|s| s.key == solid.key) {
                Some(k) => list[k] = solid,
                None if list.len() >= SOLIDS => return ERR_LIMIT,
                None => list.push(solid),
            }
            0
        },
    )?;
    linker.func_wrap(m, "solid_clear", |mut c: C<'_>, key: i32| -> i32 {
        let list = &mut c.data_mut().req.solids;
        let before = list.len();
        list.retain(|s| s.key != key as u32);
        if list.len() < before { 0 } else { ERR_NONE }
    })?;
    linker.func_wrap(m, "npc_hide", |mut c: C<'_>, index: i32, on: i32| -> i32 {
        let h = c.data_mut();
        let Some(room) = h.snapshot.room.as_deref() else {
            return ERR_NONE;
        };
        if !usize::try_from(index).is_ok_and(|i| i < room.npcs.len()) {
            return ERR_ARG;
        }
        hold(&mut h.req.npcs_hidden, index as u16, on != 0, HIDDEN)
    })?;
    linker.func_wrap(
        m,
        "chest_hide",
        |mut c: C<'_>, index: i32, on: i32| -> i32 {
            let h = c.data_mut();
            let Some(room) = h.snapshot.room.as_deref() else {
                return ERR_NONE;
            };
            if !usize::try_from(index).is_ok_and(|i| i < room.chests.len()) {
                return ERR_ARG;
            }
            hold(&mut h.req.chests_hidden, index as u16, on != 0, HIDDEN)
        },
    )?;
    Ok(())
}

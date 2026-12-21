//! Host API 1.15: the game's own talk window, information lines and
//! Triangle prompts with a mod's text, attack volumes on the enemies' side,
//! a mod's own data kept with the save, and cutscenes played from code.
//! Each records an ask the field carries out on its tick (`frame`); what
//! came of it reaches the mod as an event.

use super::*;
use crate::frame::{can, field};

/// The field runs and nothing holds it (a menu, an event, a talk).
fn field_free(h: &Host) -> bool {
    h.snapshot.field & (field::RUNNING | field::MENU | field::EVENT | field::LOADING)
        == field::RUNNING
}

/// A talk window asked for: its number, or why not.
fn talk(c: &mut C<'_>, text: (i32, i32), rows: Option<(i32, i32)>, what: &str) -> Result<i32> {
    let text = read_text(c, text.0, text.1, TALK_TEXT, what)?;
    let rows = match rows {
        Some((ptr, len)) => {
            let all = read_text(c, ptr, len, TALK_ROWS * (TALK_ROW + 1), what)?;
            let rows: Vec<String> = all.split('\n').map(str::to_owned).collect();
            if rows.len() > TALK_ROWS || rows.iter().any(|r| r.is_empty() || r.len() > TALK_ROW) {
                return Ok(ERR_ARG);
            }
            rows
        }
        None => Vec::new(),
    };
    if text.trim().is_empty() {
        return Ok(ERR_ARG);
    }
    let h = c.data_mut();
    if h.snapshot.can & can::TALK == 0 {
        return Ok(ERR_NONE);
    }
    if h.talk_open != 0 {
        return Ok(ERR_LIMIT);
    }
    let id = h.next_talk;
    h.next_talk = h.next_talk % 0x7fff_ffff + 1;
    h.talk_open = id;
    h.req.talk_close = false;
    h.req.talk = Some(frame::TalkAsk { id, text, rows });
    Ok(id as i32)
}

pub(super) fn link(linker: &mut Linker<Host>, m: &str) -> Result<()> {
    linker.func_wrap(
        m,
        "talk_show",
        |mut c: C<'_>, ptr: i32, len: i32| -> Result<i32> {
            talk(&mut c, (ptr, len), None, "talk_show")
        },
    )?;
    linker.func_wrap(
        m,
        "talk_choice",
        |mut c: C<'_>, ptr: i32, len: i32, rows: i32, rows_len: i32| -> Result<i32> {
            talk(&mut c, (ptr, len), Some((rows, rows_len)), "talk_choice")
        },
    )?;
    linker.func_wrap(m, "talk_close", |mut c: C<'_>| -> i32 {
        let h = c.data_mut();
        if h.talk_open == 0 {
            return ERR_NONE;
        }
        h.req.talk_close = true;
        0
    })?;
    linker.func_wrap(
        m,
        "info_show",
        |mut c: C<'_>, kind: i32, icon: i32, ptr: i32, len: i32| -> Result<i32> {
            let text = read_text(&mut c, ptr, len, INFO_TEXT, "info_show")?;
            if !(0..=1).contains(&kind) || !(0..=255).contains(&icon) || text.trim().is_empty() {
                return Ok(ERR_ARG);
            }
            let h = c.data_mut();
            if h.snapshot.can & can::INFO == 0 {
                return Ok(ERR_NONE);
            }
            if h.req.infos.len() >= INFOS {
                return Ok(ERR_LIMIT);
            }
            let id = h.next_info;
            h.next_info = h.next_info % 0x7fff_ffff + 1;
            h.req.infos.push(frame::InfoAsk {
                id,
                kind: kind as u8,
                icon: icon as u8,
                text,
            });
            Ok(id as i32)
        },
    )?;
    linker.func_wrap(
        m,
        "prompt_set",
        |mut c: C<'_>,
         key: i32,
         ptr: i32,
         len: i32,
         x: f32,
         y: f32,
         z: f32,
         radius: f32,
         height: f32|
         -> Result<i32> {
            let label = read_text(&mut c, ptr, len, PROMPT_LABEL, "prompt_set")?;
            let size = 0. ..=PROMPT_SIZE;
            if label.trim().is_empty()
                || label.contains('\n')
                || ![x, y, z].iter().all(|v| v.is_finite())
                || !(radius > 0. && size.contains(&radius))
                || !size.contains(&height)
            {
                return Ok(ERR_ARG);
            }
            let h = c.data_mut();
            if h.snapshot.can & can::PROMPT == 0 {
                return Ok(ERR_NONE);
            }
            let prompt = frame::Prompt {
                key: key as u32,
                label,
                centre: [x, y, z],
                radius,
                height,
            };
            let prompts = &mut h.req.prompts;
            match prompts.iter().position(|p| p.key == key as u32) {
                Some(k) => prompts[k] = prompt,
                None if prompts.len() >= PROMPTS => return Ok(ERR_LIMIT),
                None => prompts.push(prompt),
            }
            Ok(0)
        },
    )?;
    linker.func_wrap(m, "prompt_clear", |mut c: C<'_>, key: i32| -> i32 {
        let prompts = &mut c.data_mut().req.prompts;
        let before = prompts.len();
        prompts.retain(|p| p.key != key as u32);
        if prompts.len() < before { 0 } else { ERR_NONE }
    })?;
    linker.func_wrap(
        m,
        "enemy_attack_sphere",
        |mut c: C<'_>,
         key: i32,
         atkp: i32,
         x: f32,
         y: f32,
         z: f32,
         radius: f32,
         height: f32,
         power: i32|
         -> i32 {
            let size = 0. ..=ATTACK_SIZE;
            if !(0..=u16::MAX as i32).contains(&atkp)
                || !(0..=ENEMY_POWER).contains(&power)
                || ![x, y, z].iter().all(|v| v.is_finite())
                || !(radius > 0. && size.contains(&radius))
                || !size.contains(&height)
            {
                return ERR_ARG;
            }
            let h = c.data_mut();
            if h.snapshot.can & can::ENEMY_ATTACK == 0 {
                return ERR_NONE;
            }
            if h.req.enemy_attacks.len() >= ENEMY_ATTACKS {
                return ERR_LIMIT;
            }
            h.req.enemy_attacks.push(frame::EnemyAttack {
                key: key as u32,
                atkp: atkp as u16,
                centre: [x, y, z],
                radius,
                height,
                power: power as u16,
            });
            0
        },
    )?;
    // The mod's own data kept with the save.
    linker.func_wrap(m, "save_data_size", |c: C<'_>| -> i32 {
        crate::save_data::len(&c.data().id) as i32
    })?;
    linker.func_wrap(
        m,
        "save_data_read",
        |mut c: C<'_>, offset: i32, out: i32, cap: i32| -> Result<i32> {
            if offset < 0 || cap < 0 {
                return Ok(ERR_ARG);
            }
            let bytes = crate::save_data::read(&c.data().id, offset as usize, cap as usize);
            write_bytes(&mut c, out, &bytes, "save_data_read")?;
            Ok(bytes.len() as i32)
        },
    )?;
    linker.func_wrap(
        m,
        "save_data_write",
        |mut c: C<'_>, ptr: i32, len: i32| -> Result<i32> {
            if len < 0 {
                return Ok(ERR_ARG);
            }
            if len as usize > SAVE_DATA {
                return Ok(ERR_LIMIT);
            }
            let bytes = read_bytes(&mut c, ptr, len, "save_data_write")?;
            crate::save_data::write(&c.data().id, bytes);
            Ok(0)
        },
    )?;
    // Cutscenes.
    linker.func_wrap(
        m,
        "cutscene_play",
        |mut c: C<'_>, world: i32, area: i32, ptr: i32, len: i32| -> Result<i32> {
            if !(0..=255).contains(&world) || !(0..=255).contains(&area) || !(1..=4).contains(&len)
            {
                return Ok(ERR_ARG);
            }
            let event = read_str(&mut c, ptr, len, "cutscene_play")?;
            if !event.bytes().all(|b| b.is_ascii_alphanumeric()) {
                return Ok(ERR_ARG);
            }
            Ok(scene(c.data_mut(), |id| frame::CutsceneAsk::Game {
                id,
                world: world as u8,
                area: area as u8,
                event,
            }))
        },
    )?;
    linker.func_wrap(
        m,
        "cutscene_play_made",
        |mut c: C<'_>, ptr: i32, len: i32| -> Result<i32> {
            if len <= 0 || len as usize > SCENE_NAME {
                return Ok(ERR_ARG);
            }
            let name = read_str(&mut c, ptr, len, "cutscene_play_made")?;
            let plain = |b: u8| b.is_ascii_alphanumeric() || b == b'_' || b == b'-';
            if !name.bytes().all(plain) {
                return Ok(ERR_ARG);
            }
            Ok(scene(c.data_mut(), |id| frame::CutsceneAsk::Made {
                id,
                name,
            }))
        },
    )?;
    Ok(())
}

/// A cutscene asked for: its number, or why not.
fn scene(h: &mut Host, ask: impl FnOnce(u32) -> frame::CutsceneAsk) -> i32 {
    if h.snapshot.can & can::CUTSCENE == 0 || !field_free(h) {
        return ERR_NONE;
    }
    if h.req.cutscene.is_some() {
        return ERR_LIMIT;
    }
    let id = h.next_scene;
    h.next_scene = h.next_scene % 0x7fff_ffff + 1;
    h.req.cutscene = Some(ask(id));
    id as i32
}

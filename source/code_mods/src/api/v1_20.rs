//! Host API 1.20: the game's own actions read whichever device and
//! bindings the player uses; the wall clock; a binding's inputs as the
//! player has set them; and an entry of the mod's own in the camp menu,
//! with a page the mod draws; and another player's body left for the mod
//! to draw (a character other than Sora).
//! Reads come from the snapshot; changes are asks the game carries out
//! after the mods' tick (`frame`).

use super::*;

pub(super) fn link(linker: &mut Linker<Host>, m: &str) -> Result<()> {
    linker.func_wrap(m, "action_state", |mut c: C<'_>, out: i32| -> Result<i32> {
        let a = c.data().snapshot.actions;
        let bytes: Vec<u8> = [a.held, a.pressed, a.released]
            .iter()
            .flat_map(|n| n.to_le_bytes())
            .collect();
        write_bytes(&mut c, out, &bytes, "action_state")?;
        Ok(1)
    })?;
    linker.func_wrap(
        m,
        "action_sticks",
        |mut c: C<'_>, out: i32| -> Result<i32> {
            let s = c.data().snapshot.actions.sticks;
            write_f32s(&mut c, out, &s, "action_sticks")?;
            Ok(1)
        },
    )?;
    linker.func_wrap(
        m,
        "binding_inputs",
        |mut c: C<'_>, handle: i32, out: i32| -> Result<i32> {
            let Some(inputs) = usize::try_from(handle)
                .ok()
                .and_then(|h| bind_inputs(c.data(), h))
            else {
                return Ok(ERR_ARG);
            };
            let bytes: Vec<u8> = inputs.iter().flat_map(|n| n.to_le_bytes()).collect();
            write_bytes(&mut c, out, &bytes, "binding_inputs")?;
            Ok(1)
        },
    )?;
    linker.func_wrap(m, "clock_now", |mut c: C<'_>, out: i32| -> Result<i32> {
        // (Before the first tick, in `kh2_init`, there is no snapshot's
        // clock yet: the system's is read then.)
        let clock = match c.data().snapshot.clock {
            frame::Clock { unix_ms: 0, .. } => frame::Clock::now(),
            clock => clock,
        };
        let mut bytes = clock.unix_ms.to_le_bytes().to_vec();
        bytes.extend(clock.offset_minutes.unwrap_or(0).to_le_bytes());
        write_bytes(&mut c, out, &bytes, "clock_now")?;
        Ok(flag(clock.offset_minutes.is_some()))
    })?;
    linker.func_wrap(
        m,
        "camp_entry",
        |mut c: C<'_>, label: i32, label_len: i32, help: i32, help_len: i32| -> Result<i32> {
            let label = read_text(&mut c, label, label_len, CAMP_LABEL * 4, "camp_entry")?;
            let help = read_text(&mut c, help, help_len, CAMP_HELP * 4, "camp_entry")?;
            let plain = |s: &str, most: usize| {
                s.chars().count() <= most && !s.chars().any(|c| c.is_control())
            };
            if !plain(&label, CAMP_LABEL) || !plain(&help, CAMP_HELP) {
                return Ok(ERR_ARG);
            }
            let h = c.data_mut();
            h.req.camp_entry = (!label.is_empty()).then_some((label, help));
            Ok(0)
        },
    )?;
    linker.func_wrap(m, "camp_page_state", |c: C<'_>| -> i32 {
        let h = c.data();
        flag(h.snapshot.camp_page == Some(h.slot))
    })?;
    linker.func_wrap(m, "camp_page_close", |mut c: C<'_>| -> i32 {
        let h = c.data_mut();
        if h.snapshot.camp_page != Some(h.slot) {
            return ERR_NONE;
        }
        h.req.camp_close = true;
        0
    })?;
    // Another player's body is the mod's to draw: the game's is hidden.
    linker.func_wrap(m, "other_body", |c: C<'_>, slot: i32, shown: i32| -> i32 {
        let Some(slot) = u8::try_from(slot)
            .ok()
            .filter(|s| (1..crate::players::SLOTS as u8).contains(s))
        else {
            return ERR_ARG;
        };
        crate::players::touch(c.data().owner);
        crate::players::set_body_hidden(slot, shown == 0);
        0
    })?;
    Ok(())
}

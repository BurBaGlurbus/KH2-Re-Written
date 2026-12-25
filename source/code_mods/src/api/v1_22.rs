//! Host API 1.22: a mod's own text box takes the keyboard and the pads'
//! buttons from the game.

use super::*;

pub(super) fn link(linker: &mut Linker<Host>, m: &str) -> Result<()> {
    linker.func_wrap(m, "text_capture", |mut c: C<'_>, on: i32| {
        c.data_mut().req.capture_text = on != 0;
    })?;
    Ok(())
}

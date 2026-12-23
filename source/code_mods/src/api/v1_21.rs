//! Host API 1.21: a party's fallen player waits for the others in another
//! room.

use super::*;

pub(super) fn link(linker: &mut Linker<Host>, m: &str) -> Result<()> {
    linker.func_wrap(m, "players_fall_waits", |c: C<'_>, on: i32| -> i32 {
        crate::players::touch(c.data().owner);
        crate::players::set_fall_waits(on != 0);
        0
    })?;
    Ok(())
}

//! Host API 1.22: the player's Steam, whether it is on and the name there.

use super::*;
use crate::online::{self, Steam};

pub(super) fn link(linker: &mut Linker<Host>, m: &str) -> Result<()> {
    linker.func_wrap(m, "steam_state", |_c: C<'_>| -> i32 {
        match online::steam() {
            Steam::NotBuilt => ERR_MISSING,
            Steam::Off => 0,
            Steam::On { .. } => 1,
        }
    })?;
    linker.func_wrap(
        m,
        "steam_name",
        |mut c: C<'_>, out: i32, cap: i32| -> Result<i32> {
            let Steam::On { name } = online::steam() else {
                return Ok(ERR_NONE);
            };
            let n = name.len().min(cap.max(0) as usize);
            write_bytes(&mut c, out, &name.as_bytes()[..n], "steam_name")?;
            Ok(name.len() as i32)
        },
    )?;
    Ok(())
}

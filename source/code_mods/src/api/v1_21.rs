//! Host API 1.21: a party's fallen player waits for the others in another
//! room, this PC's address on a VPN, a room entered by the programs another
//! player's room runs, or a boss fight's, a travel taken back, and whether
//! the field plays the story.

use super::*;
use crate::session::{self, Travel};

pub(super) fn link(linker: &mut Linker<Host>, m: &str) -> Result<()> {
    linker.func_wrap(m, "players_fall_waits", |c: C<'_>, on: i32| -> i32 {
        crate::players::touch(c.data().owner);
        crate::players::set_fall_waits(on != 0);
        0
    })?;
    linker.func_wrap(m, "net_vpn_ip", |mut c: C<'_>, out: i32| -> Result<i32> {
        match c.data_mut().net.vpn_ip() {
            Some(ip) => {
                write_bytes(&mut c, out, &ip.octets(), "net_vpn_ip")?;
                Ok(0)
            }
            None => Ok(ERR_MISSING),
        }
    })?;
    linker.func_wrap(
        m,
        "travel_program",
        |_c: C<'_>, world: i32, area: i32, entrance: i32, map: i32, btl: i32, evt: i32| -> i32 {
            let program = |p: i32| i16::try_from(p).ok().filter(|&p| p >= -1);
            let (Some((world, area, entrance)), Some(map), Some(btl), Some(evt)) = (
                session::place(world, area, entrance),
                program(map),
                program(btl),
                program(evt),
            ) else {
                return ERR_ARG;
            };
            session::ask_travel(Travel::Area {
                world,
                area,
                entrance,
                programs: [map, btl, evt],
            });
            0
        },
    )?;
    linker.func_wrap(m, "travel_cancel", |_c: C<'_>| -> i32 {
        session::cancel_travel();
        0
    })?;
    linker.func_wrap(m, "story_on", |_c: C<'_>| -> i32 {
        i32::from(session::story())
    })?;
    linker.func_wrap(
        m,
        "area_programs",
        |mut c: C<'_>, out: i32| -> Result<i32> {
            let Some(programs) = session::here_programs() else {
                return Ok(ERR_NONE);
            };
            let bytes: Vec<u8> = programs
                .iter()
                .flat_map(|&p| i32::from(p).to_le_bytes())
                .collect();
            write_bytes(&mut c, out, &bytes, "area_programs")?;
            Ok(0)
        },
    )?;
    Ok(())
}

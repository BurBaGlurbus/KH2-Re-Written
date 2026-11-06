//! An object's own collision meshes: the BAR entry of type 0x26 in its
//! `obj/<model>.a.us` archive, which FUN_1403da940 hands to FUN_14040a2b0.
//!
//! Layout (offsets from the entry's start): +0x04 the mesh count; from +0x08
//! one 8-byte record per mesh, the bone code its matrix follows
//! (FUN_1403b50f0, so 0x4000 is the object's own frame) and the offset of its
//! COCT. Each COCT is read like a map's (`room_collision`).
use crate::room_collision::{self, RoomCollision};
use std::io;

/// The BAR entry type FUN_1403da940 looks up (FUN_1403a6420(.., 0x26, 0)).
pub const ENTRY_TYPE: u16 = 0x26;

/// One mesh: the bone code that places it and its collision.
#[derive(Debug)]
pub struct Mesh {
    pub bone: i32,
    pub collision: RoomCollision,
}

fn invalid(message: &'static str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message)
}

/// Reads the entry's meshes.
pub fn read(entry: &[u8]) -> io::Result<Vec<Mesh>> {
    let word = |at: usize| -> io::Result<i32> {
        entry
            .get(at..at + 4)
            .map(|b| i32::from_le_bytes(b.try_into().unwrap()))
            .ok_or_else(|| invalid("collision mesh table truncated"))
    };
    let count = word(4)?;
    if !(0..=256).contains(&count) {
        return Err(invalid("collision mesh count out of range"));
    }
    (0..count as usize)
        .map(|i| {
            let bone = word(8 + i * 8)?;
            let offset = usize::try_from(word(12 + i * 8)?)
                .map_err(|_| invalid("negative collision mesh offset"))?;
            let coct = entry
                .get(offset..)
                .ok_or_else(|| invalid("collision mesh offset outside the entry"))?;
            Ok(Mesh {
                bone,
                collision: room_collision::read(coct)?,
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_table_without_room_for_its_records_is_refused() {
        let mut e = vec![0u8; 12];
        e[4..8].copy_from_slice(&2i32.to_le_bytes());
        assert!(read(&e).is_err());
        let mut e = vec![0u8; 8];
        e[4..8].copy_from_slice(&0i32.to_le_bytes());
        assert!(read(&e).unwrap().is_empty());
    }
}

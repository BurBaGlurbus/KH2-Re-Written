//! Pause definitions: the `slct` rows of `14mission.bar` that `FUN_1402e4c20`
//! opens as the game's mode-8 menu (the cutscene pause, the game-over list,
//! the Retry list). A table is a version word, a row count and 0x40-byte
//! rows (reader `FUN_1403ad480`, list builder `FUN_14031f1f0`, backdrop
//! `FUN_14031d3c0`).
use std::io;

/// Most items a row lists (`+4`, four result/message pairs).
pub const MAX_ITEMS: usize = 4;
const ROW_SIZE: usize = 0x40;
const HEADER_SIZE: usize = 8;

/// One list item: the result id the menu reports and its `sys.bar` message
/// (`0x8000 | id`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Item {
    pub result: u16,
    pub message: u16,
}

/// One 0x40-byte row.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Definition {
    /// +0: the definition id the game asks for.
    pub id: u16,
    /// +4..: the items in list order (+2 is their count).
    pub items: Vec<Item>,
    /// +0x14: the `pause.2ld` backdrop group (-1: none), drawn at sprite
    /// priority 0x7531.
    pub backdrop: i16,
    /// +0x16: the panel group (-1: none).
    pub panel: i16,
    /// +0x24 / +0x25 / +0x26: flags. Bit 0 of +0x25 is the full-screen mode
    /// (the menu clears the screen fade and the pad's Cancel and Start do
    /// nothing).
    pub flags: [u8; 3],
}

impl Definition {
    /// Whether the menu owns the screen (`+0x25` bit 0): Cancel and Start
    /// are ignored.
    pub fn exclusive(&self) -> bool {
        self.flags[1] & 1 != 0
    }
}

fn invalid(message: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message.to_owned())
}

/// Reads every row of a `slct` entry.
pub fn read(bytes: &[u8]) -> io::Result<Vec<Definition>> {
    let word = |at: usize| -> io::Result<u16> {
        bytes
            .get(at..at + 2)
            .map(|w| u16::from_le_bytes([w[0], w[1]]))
            .ok_or_else(|| invalid("pause definition truncated"))
    };
    let count = u32::from_le_bytes(
        bytes
            .get(4..8)
            .ok_or_else(|| invalid("pause definition header truncated"))?
            .try_into()
            .unwrap(),
    ) as usize;
    if count > 256 || bytes.len() < HEADER_SIZE + count * ROW_SIZE {
        return Err(invalid("pause definition table exceeds its entry"));
    }
    (0..count)
        .map(|row| {
            let at = HEADER_SIZE + row * ROW_SIZE;
            let n = (word(at + 2)? as usize).min(MAX_ITEMS);
            let items = (0..n)
                .map(|i| {
                    Ok(Item {
                        result: word(at + 4 + 4 * i)?,
                        message: word(at + 6 + 4 * i)?,
                    })
                })
                .collect::<io::Result<Vec<_>>>()?;
            Ok(Definition {
                id: word(at)?,
                items,
                backdrop: word(at + 0x14)? as i16,
                panel: word(at + 0x16)? as i16,
                flags: [bytes[at + 0x24], bytes[at + 0x25], bytes[at + 0x26]],
            })
        })
        .collect()
}

/// The row for `id` (`FUN_1403ad480`'s binary search over the sorted ids).
pub fn find(definitions: &[Definition], id: u16) -> Option<&Definition> {
    definitions.iter().find(|d| d.id == id)
}

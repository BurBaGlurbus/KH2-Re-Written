//! 03system.bin `item` table as the menus read it (FUN_1403e3960 iterates
//! the records in file order, FUN_1403e39a0 finds one by id): u32 version,
//! u32 count, then 0x18-byte records.
use std::io;

fn invalid(m: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, m.to_owned())
}

pub const RECORD_SIZE: usize = 0x18;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Item {
    pub id: u16,
    /// +2: category (0 consumable, 1 boost/Tent/Drive Recovery, 2..13
    /// weapons, 14 armor, 15 accessory, 16 material, 17 key item, ...).
    pub kind: u8,
    /// +3: bit 0 = the count is one bit of the save's flag field.
    pub flags: u8,
    /// +4: consumable effect amount, or the armor/accessory stat entry.
    pub amount: u16,
    /// +6: the weapon stat entry.
    pub weapon_stats: u16,
    /// +8 / +0xa: name and description message ids.
    pub name: u16,
    pub description: u16,
    pub buy: u16,
    /// +0xe: non-zero when it can be thrown away.
    pub sell: u16,
    /// +0x10: the command a consumable runs (FUN_1403c41c0).
    pub command: u16,
    /// +0x12: the count byte / flag bit index.
    pub slot: u16,
    /// +0x14: `itempic/item-%03d.imd`.
    pub picture: u16,
    /// +0x16: which treasure box the item drops as (FUN_1403f8170 indexes
    /// the table at 0x1405c96c0: colour and size).
    pub box_style: u8,
    /// +0x17: the inline icon glyph before the name.
    pub icon: u8,
}

impl Item {
    /// FUN_1403e3ef0: weapons use +6; armor/accessories use +4.
    /// Other item categories have no equipment stat row.
    pub fn equipment_stats_id(&self) -> Option<u16> {
        match self.kind {
            2..=13 => Some(self.weapon_stats),
            14..=15 => Some(self.amount),
            _ => None,
        }
    }
}

pub fn read(bytes: &[u8]) -> io::Result<Vec<Item>> {
    let word = |at: usize| -> io::Result<u32> {
        bytes
            .get(at..at + 4)
            .map(|w| u32::from_le_bytes(w.try_into().unwrap()))
            .ok_or_else(|| invalid("item table truncated"))
    };
    let count = word(4)? as usize;
    let end = count
        .checked_mul(RECORD_SIZE)
        .and_then(|n| n.checked_add(8))
        .ok_or_else(|| invalid("item count overflows"))?;
    let records = bytes
        .get(8..end)
        .ok_or_else(|| invalid("item table truncated"))?;
    Ok(records
        .as_chunks::<RECORD_SIZE>()
        .0
        .iter()
        .map(|r| {
            let h = |at: usize| u16::from_le_bytes([r[at], r[at + 1]]);
            Item {
                id: h(0),
                kind: r[2],
                flags: r[3],
                amount: h(4),
                weapon_stats: h(6),
                name: h(8),
                description: h(0xa),
                buy: h(0xc),
                sell: h(0xe),
                command: h(0x10),
                slot: h(0x12),
                picture: h(0x14),
                box_style: r[0x16],
                icon: r[0x17],
            }
        })
        .collect())
}

/// An equipment stat record (the table after the items; FUN_14041e8f0
/// binary-searches it by id, 0x10 bytes each).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Stats {
    pub id: u16,
    /// +2: the ability the equipment gives (0 = none).
    pub ability: u16,
    pub strength: u8,
    pub magic: u8,
    pub defense: u8,
    pub ap: u8,
    /// +9..+0xc: Fire, Blizzard, Thunder, Dark (100 = no resistance).
    pub resists: [u8; 4],
    /// +8..+0xe: all seven resistance percents the battle record multiplies
    /// (FUN_1403c1190): physical, Fire, Blizzard, Thunder, Dark, neutral
    /// and general (100 = no resistance).
    pub resist: [u8; 7],
}

/// The stat table that follows the item records in the same subfile.
pub fn read_stats(bytes: &[u8]) -> io::Result<Vec<Stats>> {
    let word = |at: usize| -> io::Result<u32> {
        bytes
            .get(at..at + 4)
            .map(|w| u32::from_le_bytes(w.try_into().unwrap()))
            .ok_or_else(|| invalid("item table truncated"))
    };
    let start = 8 + word(4)? as usize * RECORD_SIZE;
    let count = word(start + 4)? as usize;
    let records = bytes
        .get(start + 8..start + 8 + count * 0x10)
        .ok_or_else(|| invalid("stat table truncated"))?;
    Ok(records
        .as_chunks::<0x10>()
        .0
        .iter()
        .map(|r| Stats {
            id: u16::from_le_bytes([r[0], r[1]]),
            ability: u16::from_le_bytes([r[2], r[3]]),
            strength: r[4],
            magic: r[5],
            defense: r[6],
            ap: r[7],
            resists: [r[9], r[10], r[11], r[12]],
            resist: [r[8], r[9], r[10], r[11], r[12], r[13], r[14]],
        })
        .collect())
}

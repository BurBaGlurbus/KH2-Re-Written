//! Footsteps: the sound id Sora's motion frame trigger 2 plays.
//!
//! A step plays `bank * 1000 + p0 + material * 16` (research footstep-01).
//! The bank is the Sora entry (+0x0E) of the room's 12soundinfo row (one
//! 24-byte row per room after a `u32` count, one sub-file per world); the
//! material is byte 0 of the floor polygon (`collision::FloorInfo::
//! ground`, 0 with no polygon). p0 0 and 4 (run and walk) pick one of four
//! variants and p0 13 one of two, by a counter that advances once per such
//! step; a step with no material (or no row) plays nothing and leaves the
//! counter alone.
//!
//! The exe forces material 0x12 in three physics modes, the magic
//! carpet's (10, 20, 21: ride, jump and blow, [`forced_material`]).

/// A row is 24 bytes: reverb, 3D rate, environment wave, ambient bank and
/// number, spot, one unread word, then the Sora, Donald, Goofy, friend and
/// other footstep banks (`i16` each).
const ROW: usize = 24;
const SORA_BANK: usize = 0x0e;
/// The room's ambient bed: its bank (+0x06) and sound number (+0x08, -1
/// for none).
const AMBIENT_BANK: usize = 0x06;
const AMBIENT_NUMBER: usize = 0x08;
/// The 3D rate (+0x02).
const RATE: usize = 0x02;

/// The carpet's physics modes (`player::player_class::action` CARPET,
/// CARPET_JUMP, CARPET_BLOW), whose steps play material 0x12 whatever the
/// floor.
const CARPET_MODES: [u8; 3] = [0xa, 0x14, 0x15];
const CARPET_MATERIAL: u8 = 0x12;

/// The material a step takes in physics mode `mode` instead of the floor
/// polygon's, if any.
pub fn forced_material(mode: Option<u8>) -> Option<u8> {
    mode.filter(|m| CARPET_MODES.contains(m))
        .map(|_| CARPET_MATERIAL)
}

/// One world's 12soundinfo rows.
pub struct WorldInfo {
    rows: Vec<[u8; ROW]>,
}

impl WorldInfo {
    /// Reads `u32 count` then `count` rows; None when the data is short.
    pub fn read(bytes: &[u8]) -> Option<Self> {
        let count = u32::from_le_bytes(bytes.get(..4)?.try_into().ok()?) as usize;
        let rows = bytes
            .get(4..)?
            .as_chunks::<ROW>()
            .0
            .iter()
            .take(count)
            .copied()
            .collect::<Vec<[u8; ROW]>>();
        (rows.len() == count).then_some(Self { rows })
    }

    /// Sora's footstep bank in `room`; None without a row (the exe's NULL
    /// row), and a negative value where the row names no bank.
    pub fn sora_bank(&self, room: u8) -> Option<i16> {
        let row = self.rows.get(room as usize)?;
        Some(i16::from_le_bytes([row[SORA_BANK], row[SORA_BANK + 1]]))
    }

    fn word(&self, room: u8, at: usize) -> Option<i16> {
        let row = self.rows.get(room as usize)?;
        Some(i16::from_le_bytes([row[at], row[at + 1]]))
    }

    /// The room's 3D rate (+0x02; −1, and a room without a row, for the
    /// default), which sets how far sounds carry (FUN_1401def80).
    pub fn rate(&self, room: u8) -> i16 {
        self.word(room, RATE).unwrap_or(-1)
    }

    /// The room's reverb level word (+0x00, FUN_140137c00; −1 without a
    /// row).
    pub fn reverb(&self, room: u8) -> i16 {
        self.word(room, 0).unwrap_or(-1)
    }

    /// The room's spot sound (+0x0A, FUN_140189b60): its number in the
    /// ambient bank, when the row names one.
    pub fn spot(&self, room: u8) -> Option<u32> {
        let bank = self.word(room, AMBIENT_BANK)?;
        let n = self.word(room, 0x0a)?;
        (bank > 0 && n > 0).then(|| bank as u32 * 1000 + n as u32 % 1000)
    }

    /// The ambient bed's request id (`bank * 1000 + number`) in `room`;
    /// None without a row or with no bed (number -1, or no bank).
    pub fn ambient(&self, room: u8) -> Option<u32> {
        let bank = self.word(room, AMBIENT_BANK)?;
        let number = self.word(room, AMBIENT_NUMBER)?;
        (bank > 0 && number >= 0).then(|| bank as u32 * 1000 + number as u32)
    }

    /// Every distinct bank of an ambient bed in the world.
    pub fn ambient_banks(&self) -> Vec<u16> {
        let mut banks: Vec<u16> = (0..self.rows.len())
            .filter_map(|r| self.word(r as u8, AMBIENT_BANK))
            .filter(|&b| b > 0)
            .map(|b| b as u16)
            .collect();
        banks.sort_unstable();
        banks.dedup();
        banks
    }

    /// Every distinct positive Sora bank in the world.
    pub fn sora_banks(&self) -> Vec<u16> {
        let mut banks: Vec<u16> = (0..self.rows.len())
            .filter_map(|r| self.sora_bank(r as u8))
            .filter(|&b| b > 0)
            .map(|b| b as u16)
            .collect();
        banks.sort_unstable();
        banks.dedup();
        banks
    }
}

/// The actor's step counter (`u8`, zero at spawn).
#[derive(Default)]
pub struct Steps {
    counter: u8,
}

impl Steps {
    /// The request id for a step with trigger parameter `p0` on a floor of
    /// `material` in a room whose Sora bank is `bank` (None: no row).
    pub fn id(&mut self, bank: Option<i16>, p0: i16, material: u8) -> Option<u32> {
        let bank = bank?;
        if material == 0 {
            return None;
        }
        let mut p = i32::from(p0);
        match p0 {
            0 | 4 => {
                p += i32::from(self.counter & 3);
                self.counter = self.counter.wrapping_add(1);
            }
            13 => {
                p = 13 + i32::from(self.counter & 1);
                self.counter = self.counter.wrapping_add(1);
            }
            _ => {}
        }
        let id = i32::from(bank) * 1000 + p + i32::from(material) * 16;
        u32::try_from(id).ok().filter(|&id| id > 0)
    }
}

//! The mission records: 54 of 0x40 bytes at save +0x100e0 (live
//! 0x1409b9990), nine routes of three levels, then the same for EX. The
//! flight's live result block (0x140af7140) has the same layout.

pub const RECORDS: usize = 0x100e0;
pub const RECORD_BYTES: usize = 0x40;
pub const RECORD_COUNT: usize = 54;

/// A record's index (FUN_1402c76f0): `route` 0..=8, `level` 1..=3.
pub fn record_index(route: u8, level: u8, ex: bool) -> usize {
    usize::from(ex) * 27 + route as usize * 3 + level as usize - 1
}

/// One mission record (FUN_140209750 writes it on the result screen).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Mission {
    /// +0x00, the best score.
    pub score: u32,
    /// +0x04..+0x17: u16 counters kept at their best. +0x06 (index 1) is
    /// ships destroyed, the level 2 rank value; +0x12 (index 7) counts
    /// medals picked up [I]; the others aren't traced.
    pub counters: [u16; 10],
    /// +0x18, the route 0..=8 (the result block's; FUN_1402098e0).
    pub route: u8,
    /// +0x19, the level 1..=3 (as +0x18).
    pub level: u8,
    /// +0x1a, the best medal value.
    pub medals: u8,
    /// +0x1b, the rank, 0..=16.
    pub rank: u8,
    /// +0x1c: the rank went up in a run (FUN_1402099a0).
    pub rank_up: bool,
    /// +0x1d.
    pub cleared: bool,
    /// +0x1e: the mission can be flown (FUN_140209b50). Level 1's and
    /// level 2's are set on level 1's first clear.
    pub unlocked: bool,
    /// +0x20, the share of the treasures taken, 0..=100.
    pub treasure: f32,
}

impl Mission {
    /// Ships destroyed (+0x06).
    pub fn destroyed(&self) -> u16 {
        self.counters[1]
    }

    pub fn read(record: &[u8]) -> Option<Self> {
        let r = record.get(..RECORD_BYTES)?;
        let mut counters = [0u16; 10];
        for (k, c) in counters.iter_mut().enumerate() {
            *c = u16::from_le_bytes([r[4 + k * 2], r[5 + k * 2]]);
        }
        Some(Self {
            score: u32::from_le_bytes(r[0..4].try_into().ok()?),
            counters,
            route: r[0x18],
            level: r[0x19],
            medals: r[0x1a],
            rank: r[0x1b],
            rank_up: r[0x1c] != 0,
            cleared: r[0x1d] != 0,
            unlocked: r[0x1e] != 0,
            treasure: f32::from_le_bytes(r[0x20..0x24].try_into().ok()?),
        })
    }

    /// The fields back into a record; bytes it doesn't name stay as they are.
    pub fn write(&self, record: &mut [u8]) {
        let Some(r) = record.get_mut(..RECORD_BYTES) else {
            return;
        };
        r[0..4].copy_from_slice(&self.score.to_le_bytes());
        for (k, c) in self.counters.iter().enumerate() {
            r[4 + k * 2..6 + k * 2].copy_from_slice(&c.to_le_bytes());
        }
        r[0x18] = self.route;
        r[0x19] = self.level;
        r[0x1a] = self.medals;
        r[0x1b] = self.rank;
        r[0x1c] = u8::from(self.rank_up);
        r[0x1d] = u8::from(self.cleared);
        r[0x1e] = u8::from(self.unlocked);
        r[0x20..0x24].copy_from_slice(&self.treasure.to_le_bytes());
    }
}

/// The obtained-treasure bits (save +0x10f60, u32 words; DAT_1409ba810).
pub const TREASURE_BITS: usize = 0x10f60;

/// Whether treasure `bit` is obtained in a save image.
pub fn obtained(save: &[u8], bit: u32) -> bool {
    let at = TREASURE_BITS + (bit as usize >> 5) * 4;
    save.get(at..at + 4)
        .map(|w| u32::from_le_bytes([w[0], w[1], w[2], w[3]]))
        .is_some_and(|w| w >> (bit & 31) & 1 != 0)
}

/// The Gummi settings word (save +0x10fb0; DAT_1409ba860): bits 0..2 are
/// the pause menu's Rapid Fire, Y Axis and Camera choices, copied into the
/// menu at its open and back at its close (FUN_1401e2080).
pub const SETTINGS: usize = 0x10fb0;

/// The pause menu's three setting bits of a save image.
pub fn settings(save: &[u8]) -> u8 {
    save.get(SETTINGS).map_or(0, |b| b & 7)
}

/// Sets the pause menu's three setting bits, keeping the word's others.
pub fn set_settings(save: &mut [u8], bits: u8) {
    if let Some(b) = save.get_mut(SETTINGS) {
        *b = *b & !7 | bits & 7;
    }
}

/// The Gummi item stock (save +0x10e60, one byte per item id;
/// DAT_1409ba710, read by FUN_140209410).
pub const ITEM_COUNTS: usize = 0x10e60;

/// The item a save gets once every treasure row's bit is set
/// (FUN_1402080f0), if it holds none yet.
pub const ALL_TREASURES_ITEM: u32 = 0x58;

/// The items finding a treasure row queues (FUN_1402081e0 through
/// FUN_140209290): its own, and for item 0x62 also 0x6a..=0x6d.
pub fn found_items(item: u32) -> impl Iterator<Item = u32> {
    let extra = if item == 0x62 { 0x6a..0x6e } else { 0..0 };
    std::iter::once(item).chain(extra)
}

/// The save write's treasure part (FUN_140210730 state 4): FUN_1402080f0
/// sets the bit of each row on the flight's found list, then, when every
/// row of treasure.bin (`rows`: bit and item) has its bit and the stock
/// holds no 0x58, queues 0x58; FUN_1402092a0 adds what was queued (each
/// found row's items, FUN_1402081e0) to the stock, a byte that wraps.
/// Returns the items added. [Not built] FUN_140205a40, run between the two
/// FUN_1402092a0 calls, which queues more items by a check of its own.
pub fn write_found(save: &mut [u8], rows: &[(u32, u32)], found: &[u32]) -> Vec<u32> {
    let mut queued: Vec<u32> = found
        .iter()
        .filter_map(|bit| rows.iter().find(|(b, _)| b == bit))
        .flat_map(|&(_, item)| found_items(item))
        .collect();
    for &bit in found {
        let at = TREASURE_BITS + (bit as usize >> 5) * 4;
        if let Some(w) = save.get_mut(at..at + 4) {
            let v = u32::from_le_bytes([w[0], w[1], w[2], w[3]]) | 1 << (bit & 31);
            w.copy_from_slice(&v.to_le_bytes());
        }
    }
    let all = rows.iter().all(|&(bit, _)| obtained(save, bit));
    let stock = |save: &[u8], item: u32| save.get(ITEM_COUNTS + item as usize).copied();
    if all && stock(save, ALL_TREASURES_ITEM).is_some_and(|n| n == 0) {
        queued.push(ALL_TREASURES_ITEM);
    }
    queued.retain(|&item| item < 0x100);
    for &item in &queued {
        if let Some(n) = save.get_mut(ITEM_COUNTS + item as usize) {
            *n = n.wrapping_add(1);
        }
    }
    queued
}

/// All 54 records of a save image.
pub fn read_records(save: &[u8]) -> Option<[Mission; RECORD_COUNT]> {
    let mut out = [Mission::default(); RECORD_COUNT];
    for (k, m) in out.iter_mut().enumerate() {
        *m = Mission::read(save.get(RECORDS + k * RECORD_BYTES..)?)?;
    }
    Some(out)
}

/// The 54 records back into a save image.
pub fn write_records(save: &mut [u8], records: &[Mission; RECORD_COUNT]) {
    for (k, m) in records.iter().enumerate() {
        if let Some(r) = save.get_mut(RECORDS + k * RECORD_BYTES..) {
            m.write(r);
        }
    }
}

/// A route's normal and EX records out of a save image, `route` 1..=9 as
/// the world map numbers them. Missing bytes read as unplayed.
pub fn route_missions(save: &[u8], route: u8) -> [[Mission; 3]; 2] {
    let mut out = [[Mission::default(); 3]; 2];
    if !(1..=9).contains(&route) {
        return out;
    }
    for (kind, row) in out.iter_mut().enumerate() {
        for (level, m) in row.iter_mut().enumerate() {
            let at = RECORDS + record_index(route - 1, level as u8 + 1, kind == 1) * RECORD_BYTES;
            if let Some(read) = save.get(at..).and_then(Mission::read) {
                *m = read;
            }
        }
    }
    out
}

//! A battler's equipment stat totals, translated from the PC executable's
//! status builder FUN_1403c1d90 (the stat part) and its per-item adder
//! FUN_1403c1190.
//!
//! Strength, Magic, Defense and AP start from the member's level row plus the
//! record's permanent bonuses (`status +0x188/+0x18a/+0x18c/+0x18e`). Every
//! equipped item then adds its stat row's four bytes (+4..+7) and scales the
//! seven resistance percents (`status +0x1a8..+0x1ae`, starting at 100) by its
//! bytes +8..+0xe, rounded up: `(row * current + 99) / 100` stored in a byte.

/// The stat row of one equipped item (03system stat table, FUN_14041e8f0).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Row {
    pub strength: u8,
    pub magic: u8,
    pub defense: u8,
    pub ap: u8,
    /// Physical, Fire, Blizzard, Thunder, Dark, neutral, general (100 = none).
    pub resist: [u8; 7],
}

impl Row {
    /// An item with no stat row adds nothing (FUN_1403c1190 returns when
    /// FUN_1403e3ef0 finds none).
    pub const NONE: Row = Row {
        strength: 0,
        magic: 0,
        defense: 0,
        ap: 0,
        resist: [100; 7],
    };
}

/// The totals a status record holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Totals {
    pub strength: u16,
    pub magic: u16,
    pub defense: u16,
    pub ap: u16,
    pub resist: [u8; 7],
}

impl Totals {
    /// FUN_1403c1d90's start: the level row's stats plus the record's
    /// bonuses (16-bit adds), resists at 100.
    pub fn start(strength: u16, magic: u16, defense: u16, ap: u16) -> Self {
        Totals {
            strength,
            magic,
            defense,
            ap,
            resist: [100; 7],
        }
    }

    /// FUN_1403c1190 for one equipped item.
    pub fn add(&mut self, row: &Row) {
        self.strength = self.strength.wrapping_add(row.strength as u16);
        self.magic = self.magic.wrapping_add(row.magic as u16);
        self.defense = self.defense.wrapping_add(row.defense as u16);
        self.ap = self.ap.wrapping_add(row.ap as u16);
        for (have, scale) in self.resist.iter_mut().zip(row.resist) {
            *have = (scale as u32 * *have as u32).div_ceil(100) as u8;
        }
    }
}

/// FUN_1403eda00: the level row's AP; Critical difficulty (3) gives Sora
/// (character 1) and his Final-Form-less twin (0xe) one and a half times it.
pub fn level_ap(row_ap: u8, difficulty: u8, character: u16) -> u16 {
    let ap = row_ap as u32;
    if difficulty == 3 && (character == 1 || character == 0xe) {
        ((ap + ap * 2) >> 1) as u16
    } else {
        ap as u16
    }
}

/// The totals for a member: `start` plus every item's row in order (member
/// weapons, linked form weapon, armor, accessories), each [`Row::NONE`] when
/// the item has no stat row.
pub fn totals(start: Totals, rows: impl IntoIterator<Item = Row>) -> Totals {
    let mut t = start;
    for row in rows {
        t.add(&row);
    }
    t
}

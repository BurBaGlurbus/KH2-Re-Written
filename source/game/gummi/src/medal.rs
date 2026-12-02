//! The flight's medal value (DAT_14072b2c0..DAT_14072b2cc): every tenth
//! medal picked up raises the value by one, up to 30; a hit on the ship
//! takes value off. The result keeps the best value reached (result +0x1a,
//! FUN_1402098e0 through FUN_140207c10), which the rank of a level-1 mission
//! is measured on (rank.bin kind 0) and the HUD's medal gauge shows.

/// The value's top (0x1e) and the tens a value needs (10).
pub const MAX_VALUE: i32 = 30;
const PER_VALUE: i32 = 10;

/// FUN_140207c30's rise sounds (se997, 0xf36b1..0xf36b7): the plain rise,
/// the rise to 5 / 10 / 15 / 20 / 25, and the rises to 26..30.
const RISE: u32 = 997_041;
const RISE_FIVE: u32 = 997_042;
const RISE_TOP: [u32; 5] = [997_043, 997_044, 997_045, 997_046, 997_047];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Medals {
    /// DAT_14072b2c0: medals toward the next value (0..9).
    pub tens: i32,
    /// DAT_14072b2c4: the value (0..30).
    pub value: i32,
    /// DAT_14072b2c8: the best value of the run.
    pub best: i32,
    /// DAT_14072b2cc bit 0: the value is at its top; bit 1: it rose since
    /// the last hit; bit 2: a hit took it down.
    pub flags: u32,
}

impl Medals {
    /// FUN_140207c30, a medal picked up (FUN_14020e260 case 4). The first
    /// medal of a run gives value 1; each tenth raises the value with a
    /// sound. Returns the sound, if any.
    pub fn collect(&mut self) -> Option<u32> {
        if self.flags & 1 != 0 {
            return None;
        }
        let mut sound = None;
        if self.value < 1 && self.tens < 1 {
            self.value = 1;
        }
        self.tens += 1;
        if PER_VALUE - 1 < self.tens {
            self.flags = (self.flags & !4) | 2;
            self.tens = 0;
            sound = Some(match self.value {
                4 | 9 | 14 | 19 | 24 => RISE_FIVE,
                25..=29 => RISE_TOP[(self.value - 25) as usize],
                _ => RISE,
            });
            self.value += 1;
        }
        if MAX_VALUE - 1 < self.value {
            self.flags |= 1;
            self.value = MAX_VALUE;
            self.tens = PER_VALUE - 1;
        }
        self.best = self.best.max(self.value);
        sound
    }

    /// FUN_140207db0, the update after a hit on the ship (FUN_1401fd1e0 /
    /// FUN_1401fdf90 on flag 1): one value off, or at the top 5 / 10 / 15
    /// by the mission's level (FUN_140151ae0); the tens start again.
    pub fn hit(&mut self, level: u8) {
        if self.flags & 1 == 0 {
            self.value -= 1;
        } else {
            self.value -= match level {
                1 => 5,
                2 => 10,
                3 => 15,
                _ => 0,
            };
        }
        self.tens = 0;
        self.value = self.value.max(0);
        self.flags = (self.flags & !3) | 4;
    }
}

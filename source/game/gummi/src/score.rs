//! The flight's score (DAT_14072b130, stopped by DAT_14072b134). Points come
//! through FUN_140207a50, which adds unless the score is stopped (the goal,
//! FUN_1401ffc00 -> FUN_140207ac0) and holds it under 99,999,990 plus its
//! last digit:
//! - an enemy destroyed with its reward (FUN_140214350 / FUN_1402144f0 ->
//!   FUN_140233920): its `enemyparam.bin` +8 points times the medal value's
//!   factor, rounded to tens;
//! - a medal picked up (FUN_1402339b0): 100 times the factor, rounded to
//!   tens;
//! - a hit on an enemy that does not destroy it (FUN_140214190 ->
//!   FUN_140233a10): 10, or 100 at the top medal value.
//!
//! A hit on the ship (FUN_140207a90) adds one to the last digit unless it is
//! 9, stopped or not: the last digit counts the hits taken.

use crate::medal::MAX_VALUE;

/// DAT_1405b6160: the factor for each medal value 0..30.
pub const FACTOR: [f32; 31] = [
    1.0, 1.0, 1.2, 1.4, 1.6, 1.8, 2.0, 2.2, 2.4, 2.6, 2.8, 3.0, 3.2, 3.4, 3.6, 3.8, 4.0, 4.2, 4.4,
    4.6, 4.8, 5.0, 5.2, 5.4, 5.6, 5.8, 6.0, 6.5, 7.0, 8.0, 10.0,
];
/// 0x5f5e0f6.
const TOP: i32 = 99_999_990;
/// DAT_140623be4: a medal's points before the factor.
const MEDAL_POINTS: f32 = 100.;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Score {
    pub value: i32,
    pub stopped: bool,
}

fn factor(value: i32) -> f32 {
    FACTOR[value.clamp(0, MAX_VALUE) as usize]
}

/// To the nearest ten, a 5 rounding up (non-negative values).
fn tens(v: i32) -> i32 {
    let down = v / 10 * 10;
    if v % 10 < 5 { down } else { down + 10 }
}

impl Score {
    /// FUN_140207a50.
    pub fn add(&mut self, points: i32) {
        if self.stopped {
            return;
        }
        self.value += points;
        if TOP < self.value {
            self.value = self.value % 10 + TOP;
        }
    }

    /// FUN_140233920: an enemy destroyed with its reward; `points` is its
    /// `enemyparam.bin` +8, `medal` the medal value.
    pub fn destroyed(&mut self, points: u32, medal: i32) {
        self.add(tens((points as f32 * factor(medal)) as i32));
    }

    /// FUN_1402339b0: a medal picked up (after the value's rise).
    pub fn medal(&mut self, medal: i32) {
        self.add(tens((factor(medal) * MEDAL_POINTS) as i32));
    }

    /// FUN_140233a10: an enemy hit and not destroyed.
    pub fn enemy_hit(&mut self, medal: i32) {
        self.add(if medal == MAX_VALUE { 100 } else { 10 });
    }

    /// FUN_140207a90: a hit on the ship.
    pub fn ship_hit(&mut self) {
        if self.value % 10 != 9 {
            self.value += 1;
        }
    }
}

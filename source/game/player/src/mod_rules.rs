//! [rewrite design: the original has no mods] What code mods change of the
//! battle's numbers (`damage_scale`, host API 1.16): the percent of the
//! damage Sora takes, the party members take and the enemies take. One
//! setting for the game, as the debug menu's rates are; 100 changes
//! nothing.

use std::sync::atomic::{AtomicU32, Ordering::Relaxed};

pub static SORA_TAKES: AtomicU32 = AtomicU32::new(100);
pub static PARTY_TAKES: AtomicU32 = AtomicU32::new(100);
pub static ENEMIES_TAKE: AtomicU32 = AtomicU32::new(100);

/// `value` at `setting` percent, to the nearest (unchanged at 100). A hit
/// that did something still does 1 at any percent but 0.
pub fn scale(value: i32, setting: &AtomicU32) -> i32 {
    match setting.load(Relaxed) {
        100 => value,
        0 => 0,
        p if value > 0 => {
            let scaled = (i64::from(value) * i64::from(p) + 50) / 100;
            scaled.clamp(1, i64::from(i32::MAX)) as i32
        }
        _ => 0,
    }
}

/// The three percents: Sora's, the party's, the enemies'.
pub fn set(percent: [u32; 3]) {
    SORA_TAKES.store(percent[0], Relaxed);
    PARTY_TAKES.store(percent[1], Relaxed);
    ENEMIES_TAKE.store(percent[2], Relaxed);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_weak_hit_still_does_something() {
        let at = |value, percent| scale(value, &AtomicU32::new(percent));
        assert_eq!(at(37, 100), 37);
        assert_eq!((at(37, 0), at(0, 50)), (0, 0));
        assert_eq!((at(1, 40), at(1, 67), at(2, 67)), (1, 1, 1));
        assert_eq!((at(10, 67), at(100, 67), at(3, 50)), (7, 67, 2));
        assert_eq!(at(i32::MAX, 300), i32::MAX);
    }
}

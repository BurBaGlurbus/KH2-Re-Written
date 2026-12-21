//! [rewrite design: the original has no mods] What code mods change of the
//! battle's numbers (`damage_scale`, host API 1.16): the percent of the
//! damage Sora takes, the party members take and the enemies take. One
//! setting for the game, as the debug menu's rates are; 100 changes
//! nothing.

use std::sync::atomic::{AtomicU32, Ordering::Relaxed};

pub static SORA_TAKES: AtomicU32 = AtomicU32::new(100);
pub static PARTY_TAKES: AtomicU32 = AtomicU32::new(100);
pub static ENEMIES_TAKE: AtomicU32 = AtomicU32::new(100);

/// `value` at `setting` percent, truncated (unchanged at 100).
pub fn scale(value: i32, setting: &AtomicU32) -> i32 {
    match setting.load(Relaxed) {
        100 => value,
        p => (i64::from(value) * i64::from(p) / 100).clamp(0, i64::from(i32::MAX)) as i32,
    }
}

/// The three percents: Sora's, the party's, the enemies'.
pub fn set(percent: [u32; 3]) {
    SORA_TAKES.store(percent[0], Relaxed);
    PARTY_TAKES.store(percent[1], Relaxed);
    ENEMIES_TAKE.store(percent[2], Relaxed);
}

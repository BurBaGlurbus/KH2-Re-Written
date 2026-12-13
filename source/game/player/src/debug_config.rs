//! [Rewrite debug] The debug menu's CONFIG settings, after the original
//! team's EDIT page: damage and EXP rates, move speed, Drive at any time,
//! endless items and button turbo. A development aid, not a game rule:
//! every value starts at the game's own behaviour (100 % and off), lives
//! for the process only and is never saved. Kept process-wide so the
//! damage formula's callers in every crate read the same setting.
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};

/// Damage dealt by the controlled leader, by party members and by
/// everything else to player-side targets, in percent.
pub static PLAYER_DAMAGE: AtomicU32 = AtomicU32::new(100);
pub static ALLY_DAMAGE: AtomicU32 = AtomicU32::new(100);
pub static ENEMY_DAMAGE: AtomicU32 = AtomicU32::new(100);
/// EXP from a defeat, in percent.
pub static EXP_RATE: AtomicU32 = AtomicU32::new(100);
/// The leader's walk and run speeds, in percent.
pub static MOVE_SPEED: AtomicU32 = AtomicU32::new(100);
/// The Drive gauge stays full outside a form and the party requirement
/// is waived.
pub static DRIVE_ANY_TIME: AtomicBool = AtomicBool::new(false);
/// A used item stays in its slot.
pub static INFINITE_ITEMS: AtomicBool = AtomicBool::new(false);
/// A held attack button presses again every few ticks.
pub static TURBO: AtomicBool = AtomicBool::new(false);
/// The original menu's FREE ABILITY: the growth abilities at their top
/// level in Sora's base form and every Drive form, taking no slot or AP.
pub static FREE_ABILITY: AtomicBool = AtomicBool::new(false);
/// The leader's hits bring any target to its floor at once (the debug
/// menu's One-hit kills; a script's kill veto still holds).
pub static ONE_HIT_KILLS: AtomicBool = AtomicBool::new(false);

/// Noclip: the leader flies through walls and floors on the stick, Jump
/// held rising and Guard held sinking, with no gravity or collision
/// (`Player::tick_noclip`).
pub static NOCLIP: AtomicBool = AtomicBool::new(false);
/// Noclip's speed, in percent of the run speed.
pub static FLY_SPEED: AtomicU32 = AtomicU32::new(200);
/// The enemies take no notice of the leader: their AI is given a place far
/// above itself for him, and their hits on him are not counted.
pub static ENEMIES_IGNORE: AtomicBool = AtomicBool::new(false);

/// A hit's damage with One-hit kills on: more than any HP pool holds.
const ONE_HIT_DAMAGE: i32 = 9_999_999;

pub fn percent(setting: &AtomicU32) -> u32 {
    setting.load(Relaxed)
}

pub fn set_percent(setting: &AtomicU32, value: u32) {
    setting.store(value, Relaxed);
}

pub fn on(setting: &AtomicBool) -> bool {
    setting.load(Relaxed)
}

pub fn set(setting: &AtomicBool, value: bool) {
    setting.store(value, Relaxed);
}

/// `value` × `setting` percent, truncated (unchanged at 100 %).
pub fn scale(value: i32, setting: &AtomicU32) -> i32 {
    match setting.load(Relaxed) {
        100 => value,
        p => (i64::from(value) * i64::from(p) / 100).clamp(0, i64::from(i32::MAX)) as i32,
    }
}

/// `scale` for an unsigned amount (EXP).
pub fn scale_u32(value: u32, setting: &AtomicU32) -> u32 {
    match setting.load(Relaxed) {
        100 => value,
        p => (u64::from(value) * u64::from(p) / 100).min(u64::from(u32::MAX)) as u32,
    }
}

/// Damage dealt by a hit: the leader's, a party member's, or an enemy's
/// to a player-side target.
pub fn damage(value: i32, by_leader: bool, by_party: bool) -> i32 {
    if by_leader && on(&ONE_HIT_KILLS) {
        ONE_HIT_DAMAGE
    } else if by_leader {
        scale(value, &PLAYER_DAMAGE)
    } else if by_party {
        scale(value, &ALLY_DAMAGE)
    } else {
        value
    }
}

/// Every setting back to the game's behaviour.
pub fn reset() {
    for p in [
        &PLAYER_DAMAGE,
        &ALLY_DAMAGE,
        &ENEMY_DAMAGE,
        &EXP_RATE,
        &MOVE_SPEED,
    ] {
        p.store(100, Relaxed);
    }
    FLY_SPEED.store(200, Relaxed);
    for b in [
        &DRIVE_ANY_TIME,
        &INFINITE_ITEMS,
        &TURBO,
        &FREE_ABILITY,
        &ONE_HIT_KILLS,
        &NOCLIP,
        &ENEMIES_IGNORE,
    ] {
        b.store(false, Relaxed);
    }
}

/// With [`FREE_ABILITY`] on, every growth family of `growth` (High Jump,
/// Quick Run, Aerial Dodge, Glide, Dodge Roll) is at its highest level
/// that has an ability bit, on top of what the slots give, in any form.
/// Dodge Roll is left as the slots have it: the original's list stops at
/// Glide.
pub fn free_ability(
    abilities: &mut crate::abilities::Abilities,
    growth: &crate::abilities::GrowthTable,
) {
    if !on(&FREE_ABILITY) {
        return;
    }
    for (family, bits) in growth.iter().enumerate().take(4) {
        if let Some(level) = (0..bits.len()).rev().find(|&l| bits[l] != 0) {
            abilities.set(u16::from(bits[level]));
            abilities.growth[family] = abilities.growth[family].max(level as u8 + 1);
        }
    }
}

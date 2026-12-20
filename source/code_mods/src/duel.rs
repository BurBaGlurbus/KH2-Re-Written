//! Host API 1.9 `duel` (in the `players` group): this game's Sora fights
//! the other players' Soras the field shows (host API 1.7), with Kingdom
//! Hearts: Connected's duel rules (`duel_rules.rs` `MatchRules::damage`,
//! the damage and magic multipliers and the per-hit cap). Each game finds
//! the blows its own Sora lands on the others and hands them to its mod as
//! bytes (`duel_hits`); the mod sends them to the struck player's game,
//! which takes them on its own Sora with its own numbers (`duel_take`), as
//! the host's enemies' blows on a guest are taken (host API 1.7). What the
//! mod asked is held here for the field; the field writes back what it
//! landed and took. [rewrite design: the original has no multiplayer]

use crate::players::SLOTS;
use std::sync::Mutex;

/// The most bytes of one player's hits (`duel_hits`, `duel_take`).
pub const HIT_BYTES: usize = 2048;

/// KHC's damage rule's defaults (`duel_rules::DEFAULT_DAMAGE`,
/// `DEFAULT_MAGIC`, `DEFAULT_HIT_CAP`) and the range its lobby allows.
pub const DEFAULT_DAMAGE: f32 = 3.;
pub const DEFAULT_MAGIC: f32 = 1.5;
pub const DEFAULT_HIT_CAP: u8 = 40;
pub const DAMAGE_RANGE: (f32, f32) = (0.5, 10.);

/// The duel's rules (KHC `MatchRules`' hit part).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rules {
    /// What a hit's damage is multiplied by after the game's own formula:
    /// hits on Strength (attacks) ...
    pub damage: f32,
    /// ... and hits on Magic (spells, Reflect's counter, form magic).
    pub magic: f32,
    /// No single hit takes more than this percent of the struck Sora's max
    /// HP (100: no cap).
    pub hit_cap: u8,
    /// KHC `DodgePolicy::DefenderWins`: a hit also misses when the struck
    /// Sora cannot be hit as his own game has him now (else the striker's
    /// view decides, `AttackersView`).
    pub defender_wins: bool,
}

pub const STANDARD: Rules = Rules {
    damage: DEFAULT_DAMAGE,
    magic: DEFAULT_MAGIC,
    hit_cap: DEFAULT_HIT_CAP,
    defender_wins: false,
};

impl Default for Rules {
    fn default() -> Self {
        STANDARD
    }
}

impl Rules {
    /// KHC `MatchRules::damage`: the formula's number times the attacks' or
    /// the magic multiplier, rounded, then no more than the cap's share of
    /// `max_hp`; a hit that did damage still does at least 1.
    pub fn damage(&self, formula: i32, magic: bool, max_hp: i32) -> i32 {
        if formula <= 0 {
            return formula;
        }
        let k = if magic { self.magic } else { self.damage };
        let d = ((formula as f32 * k).round() as i32).max(1);
        self.capped(d, max_hp)
    }

    /// KHC `MatchRules::capped`: no more than the cap's share of `max_hp`
    /// (at least 1; 100: no cap).
    pub fn capped(&self, damage: i32, max_hp: i32) -> i32 {
        if self.hit_cap >= 100 {
            return damage;
        }
        damage.min((max_hp * i32::from(self.hit_cap) / 100).max(1))
    }

    /// Rules from a mod's numbers (multipliers in hundredths), kept in the
    /// lobby's ranges; None for numbers no lobby allows.
    pub fn from_mod(damage: i32, magic: i32, hit_cap: i32, flags: i32) -> Option<Rules> {
        let k = |v: i32| {
            let k = v as f32 / 100.;
            (DAMAGE_RANGE.0..=DAMAGE_RANGE.1).contains(&k).then_some(k)
        };
        Some(Rules {
            damage: k(damage)?,
            magic: k(magic)?,
            hit_cap: u8::try_from(hit_cap)
                .ok()
                .filter(|c| (1..=100).contains(c))?,
            defender_wins: flags & 1 != 0,
        })
    }
}

/// What this game's Sora did against one other player since the duel began.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Tally {
    /// Blows his game found landing on that player (sent, not yet taken).
    pub landed: u32,
    /// That player's blows taken here, and the HP they took.
    pub taken: u32,
    pub damage: u32,
}

struct State {
    /// The duel: the other players it is against (bit n: slot n) and its
    /// rules. None: no duel.
    on: Option<(u8, Rules)>,
    /// The field's hits on each slot lately, for the mod to send.
    out: [Option<Vec<u8>>; SLOTS],
    /// Hits the mod handed over, by the slot of the player who struck.
    incoming: Vec<(u8, Vec<u8>)>,
    /// The mod asked for this Sora back to full.
    refill: bool,
    tally: [Tally; SLOTS],
    /// 1.11: the field's speed the mod asked for, in hundredths (0: the
    /// game's own).
    speed: u16,
    /// 1.11: system effects the mod asked for, by number and place.
    effects: Vec<(u16, [f32; 3])>,
}

static STATE: Mutex<State> = Mutex::new(State {
    on: None,
    out: [const { None }; SLOTS],
    incoming: Vec::new(),
    refill: false,
    tally: [Tally {
        landed: 0,
        taken: 0,
        damage: 0,
    }; SLOTS],
    speed: 0,
    effects: Vec::new(),
});

fn with<T>(f: impl FnOnce(&mut State) -> T) -> Option<T> {
    STATE.lock().ok().map(|mut g| f(&mut g))
}

/// A mod turns the duel on against the slots in `mask` (bit n: slot n,
/// 1 to 3) with `rules`, or off (None). Each start counts from 0 (a
/// rematch's too: 1.9 kept the counts of a duel already on).
pub fn set(on: Option<(u8, Rules)>) {
    with(|s| {
        if s.on.is_none() && on.is_some() {
            s.incoming.clear();
        }
        if on.is_some() {
            s.tally = [Tally::default(); SLOTS];
        }
        if on.is_none() {
            s.out = [const { None }; SLOTS];
            s.incoming.clear();
            s.speed = 0;
            s.effects.clear();
        }
        s.on = on;
    });
}

/// 1.11: the field's speed in a duel, in hundredths (KH: Connected's
/// K.O. slow motion; 0 or 100: the game's own).
pub fn set_speed(hundredths: u16) {
    with(|s| s.speed = hundredths);
}

/// The speed the mod asked for, while a duel is on.
pub fn speed() -> Option<f32> {
    with(|s| (s.on.is_some() && s.speed != 0 && s.speed != 100).then(|| f32::from(s.speed) / 100.))
        .flatten()
}

/// 1.11: a system effect at a place, in a duel (KH: Connected's flash at
/// GO and the winner's sparkle).
pub fn add_effect(id: u16, at: [f32; 3]) {
    with(|s| {
        if s.on.is_some() && s.effects.len() < 16 {
            s.effects.push((id, at));
        }
    });
}

pub fn effects() -> Vec<(u16, [f32; 3])> {
    with(|s| std::mem::take(&mut s.effects)).unwrap_or_default()
}

/// The duel now: its opponents' mask and rules.
pub fn settings() -> Option<(u8, Rules)> {
    with(|s| s.on).flatten()
}

/// The field: the hits on `slot` lately (None: none).
pub fn set_out(slot: u8, bytes: Option<Vec<u8>>) {
    with(|s| {
        if let Some(o) = s.out.get_mut(usize::from(slot)) {
            *o = bytes;
        }
    });
}

pub fn out(slot: u8) -> Option<Vec<u8>> {
    with(|s| s.out.get(usize::from(slot)).cloned().flatten()).flatten()
}

/// A mod hands over another game's hits on this Sora (`duel_hits`' bytes
/// from the game of the player in `slot`).
pub fn take_in(slot: u8, bytes: Vec<u8>) {
    with(|s| {
        // A long stay off the field must not pile them up.
        if s.incoming.len() >= 64 {
            s.incoming.drain(..32);
        }
        s.incoming.push((slot, bytes));
    });
}

/// The field takes what the mods handed over.
pub fn incoming() -> Vec<(u8, Vec<u8>)> {
    with(|s| std::mem::take(&mut s.incoming)).unwrap_or_default()
}

/// A mod asks for this Sora back to full (`duel_refill`).
pub fn ask_refill() {
    with(|s| s.refill = true);
}

pub fn take_refill() -> bool {
    with(|s| std::mem::take(&mut s.refill)).unwrap_or(false)
}

/// The field counts a blow landed on, or taken from, `slot`.
pub fn count(slot: u8, f: impl FnOnce(&mut Tally)) {
    with(|s| {
        if let Some(t) = s.tally.get_mut(usize::from(slot)) {
            f(t);
        }
    });
}

pub fn tally(slot: u8) -> Tally {
    with(|s| s.tally.get(usize::from(slot)).copied().unwrap_or_default()).unwrap_or_default()
}

/// The mods stopped (or were reloaded): no duel.
pub fn reset() {
    with(|s| {
        s.on = None;
        s.out = [const { None }; SLOTS];
        s.incoming.clear();
        s.refill = false;
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    /// KHC `duel_rules`' tests: the multipliers, rounding, the floor of 1
    /// and the cap.
    #[test]
    fn the_damage_rule_scales_rounds_and_caps() {
        let r = |damage| Rules {
            damage,
            hit_cap: 100,
            ..STANDARD
        };
        assert_eq!(r(2.5).damage(2, false, 170), 5);
        assert_eq!(r(2.5).damage(3, false, 170), 8);
        assert_eq!(r(2.5).damage(0, false, 170), 0);
        assert_eq!(r(0.5).damage(1, false, 170), 1, "a hit still does some");
        let s = STANDARD;
        assert_eq!(s.damage(8, false, 170), 24);
        assert_eq!(s.damage(8, true, 170), 12);
        assert_eq!(s.damage(30, true, 170), 45);
        assert_eq!(Rules { magic: 3., ..s }.damage(30, true, 170), 68, "40 %");
        assert_eq!(s.capped(80, 0), 1, "at least 1");
    }

    #[test]
    fn a_mod_s_numbers_stay_in_the_lobby_s_ranges() {
        assert_eq!(Rules::from_mod(300, 150, 40, 0), Some(STANDARD));
        assert!(Rules::from_mod(300, 150, 40, 1).unwrap().defender_wins);
        assert_eq!(Rules::from_mod(20, 150, 40, 0), None, "x0.2");
        assert_eq!(Rules::from_mod(300, 1100, 40, 0), None, "x11");
        assert_eq!(Rules::from_mod(300, 150, 0, 0), None, "no cap of 0");
        assert_eq!(Rules::from_mod(300, 150, 101, 0), None);
    }
}

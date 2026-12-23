//! What a party's game that ran a room's enemies left there, for the game that
//! runs them next (`area_enemies`): which of the room's own have fallen, and
//! where the standing ones stood and with how much of their HP, so the fight
//! goes on and does not start again. [rewrite design: the original has one
//! player]

use std::sync::Mutex;

/// One of the room's own enemies (by its spawn record's serial) that stood.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Standing {
    pub serial: u16,
    pub object: u32,
    pub at: [f32; 3],
    pub yaw: f32,
    pub hp: i32,
    pub max_hp: i32,
    /// Each part's share of its most HP ([`WHOLE`]: all of it, or there is no
    /// such part).
    pub parts: [u16; PARTS],
}

/// The pools of a sheet above its first (`data::battle_tables`): a boss's
/// parts.
pub const PARTS: usize = 31;
/// [`Standing::parts`] of a part nothing has struck.
pub const WHOLE: u16 = u16::MAX;

/// A part's share of its most HP.
pub fn part_share(hp: i32, max: i32) -> u16 {
    if max <= 0 || hp >= max {
        return WHOLE;
    }
    (i64::from(hp.max(0)) * i64::from(WHOLE - 1) / i64::from(max)) as u16
}

impl Standing {
    /// Its HP where its most is `max` (the games' battle levels may differ):
    /// the same share of it, and it stands.
    pub fn share(&self, max: i32) -> i32 {
        if max <= 0 || self.max_hp <= 0 {
            return max;
        }
        let hp = i64::from(self.hp) * i64::from(max) / i64::from(self.max_hp);
        (hp as i32).clamp(1, max)
    }

    /// The HP of its part `n` where the part's most is `max` (None: whole). A
    /// broken one has 1 left: what breaking does is its script's to do, when a
    /// blow takes the last of it.
    pub fn part(&self, n: usize, max: i32) -> Option<i32> {
        let share = self.parts.get(n).copied().filter(|&s| s != WHOLE)?;
        let hp = i64::from(share) * i64::from(max) / i64::from(WHOLE - 1);
        (max > 0).then_some((hp as i32).clamp(1, max.max(1)))
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Left {
    /// The spawn serials of those that have fallen.
    pub fallen: Vec<u16>,
    /// Those of them known to be beaten, not only gone: a boss that left for
    /// its next phase comes again, a beaten one does not.
    pub beaten: Vec<u16>,
    pub standing: Vec<Standing>,
}

static LEFT: Mutex<Option<((u8, u8), Left)>> = Mutex::new(None);

/// This game stops showing the enemies of `place`.
pub fn keep(place: (u8, u8), left: Left) {
    *LEFT.lock().unwrap_or_else(|e| e.into_inner()) = Some((place, left));
}

/// What was left in `place` (nothing, when the last was another place).
pub fn take(place: (u8, u8)) -> Left {
    LEFT.lock()
        .unwrap_or_else(|e| e.into_inner())
        .take()
        .filter(|(p, _)| *p == place)
        .map_or_else(Left::default, |(_, left)| left)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hp_goes_over_by_its_share() {
        let one = |hp: i32, max_hp: i32| Standing {
            serial: 4,
            object: 1,
            at: [0.; 3],
            yaw: 0.,
            hp,
            max_hp,
            parts: [WHOLE; PARTS],
        };
        assert_eq!(one(120, 300).share(300), 120);
        assert_eq!(one(120, 300).share(600), 240);
        assert_eq!(one(1, 300).share(100), 1);
        assert_eq!(one(300, 300).share(77), 77);
        // An object without HP keeps what it has here.
        assert_eq!(one(0, 0).share(50), 50);
    }

    #[test]
    fn a_part_goes_over_by_its_share_and_a_broken_one_stands_to_be_broken() {
        let mut s = Standing {
            serial: 4,
            object: 1,
            at: [0.; 3],
            yaw: 0.,
            hp: 1,
            max_hp: 1,
            parts: [WHOLE; PARTS],
        };
        (s.parts[0], s.parts[2]) = (part_share(60, 120), part_share(0, 80));
        assert_eq!(s.part(0, 120), Some(60));
        assert_eq!(s.part(0, 240), Some(120));
        assert_eq!(s.part(1, 100), None, "whole");
        assert_eq!(s.part(2, 80), Some(1), "broken");
        assert_eq!(s.part(0, 0), None, "no such part here");
        assert_eq!(s.part(PARTS, 80), None);
        assert_eq!((part_share(80, 80), part_share(5, 0)), (WHOLE, WHOLE));
    }
}

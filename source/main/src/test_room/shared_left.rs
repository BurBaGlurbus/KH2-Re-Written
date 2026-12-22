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
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Left {
    /// The spawn serials of those that have fallen.
    pub fallen: Vec<u16>,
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
        };
        assert_eq!(one(120, 300).share(300), 120);
        assert_eq!(one(120, 300).share(600), 240);
        assert_eq!(one(1, 300).share(100), 1);
        assert_eq!(one(300, 300).share(77), 77);
        // An object without HP keeps what it has here.
        assert_eq!(one(0, 0).share(50), 50);
    }
}

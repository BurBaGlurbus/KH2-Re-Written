//! What a blow does to one of a party's enemies, worked out in the striker's
//! own game while the game that runs the enemy has yet to hear of it
//! (`shared_fight`): the damage by the enemy's numbers, whether it stands
//! after it, and the motion it takes it with (`enemy::damage`'s rules without
//! the enemy's script). What the running game then says goes over it.
//! [rewrite design: the original has one player]

use super::duel_hits::{Reader, Writer};
use player::combat;

/// How an enemy takes a blow now, as the game that runs it knows.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Taking {
    pub defense: i16,
    pub cap: u16,
    pub min: u16,
    /// The HP its body cannot go below.
    pub floor: u16,
    pub weakness: [u16; 7],
    /// [`rule`]'s bits.
    pub rules: u8,
    /// The class each reaction (0 to 18) has on it ([`pack`]).
    pub classes: u64,
}

pub mod rule {
    /// No blow brings it to its floor; only one that can kill does; a party
    /// member's does only then.
    pub const SPARED: u8 = 1;
    pub const SPARED_BODY: u8 = 2;
    pub const SPARED_BY_MEMBERS: u8 = 4;
    /// It has no battle numbers: nothing hurts it.
    pub const NO_SHEET: u8 = 8;
    /// It is in the air (its flinch is the one there).
    pub const AIR: u8 = 16;
    /// A party member's plain hit takes one HP.
    pub const ONE_BY_MEMBERS: u8 = 32;
    /// Its script answers hits itself, or a stop holds it.
    pub const STILL: u8 = 64;
    /// (On the wire: its weaknesses follow.)
    pub const WEAK: u8 = 128;
}

/// The reactions a class is kept for.
pub const REACTIONS: u8 = 19;

/// The reaction classes a motion shows: none, the flinch, the small and the
/// large one and the blow (`combat::reaction_class`).
const SHOWN: [u8; 5] = [0, 2, 3, 4, 14];

/// Three bits for each reaction's class.
pub fn pack(class: impl Fn(u8) -> u8) -> u64 {
    (0..REACTIONS).fold(0, |bits, r| {
        let n = SHOWN.iter().position(|&c| c == class(r)).unwrap_or(0);
        bits | (n as u64) << (3 * r)
    })
}

/// A blow as [`Taking::answer`] reads it.
pub struct Struck<'a> {
    pub attack: &'a combat::AttackParams,
    pub attacker: &'a combat::AttackerStats,
    pub direction: [f32; 3],
    pub high: bool,
    /// The HP pool of the struck shape (0: the body's).
    pub pool: u8,
    /// A party member's, not his Sora's own.
    pub member: bool,
}

/// The motion slots an enemy takes a blow with, the second when it has no
/// first, and where it turns to.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Motion {
    pub slots: [usize; 2],
    pub yaw: f32,
}

impl Taking {
    pub(super) fn put(&self, w: &mut Writer) {
        let weak = self.weakness != [100; 7];
        w.u8(self.rules & !rule::WEAK | if weak { rule::WEAK } else { 0 });
        w.i16(self.defense);
        for v in [self.cap, self.min, self.floor] {
            w.u16(v);
        }
        if weak {
            self.weakness.iter().for_each(|&v| w.u16(v));
        }
        w.u32(self.classes as u32);
        w.u32((self.classes >> 32) as u32);
    }

    pub(super) fn get(r: &mut Reader) -> Option<Taking> {
        let rules = r.u8()?;
        let defense = r.i16()?;
        let (cap, min, floor) = (r.u16()?, r.u16()?, r.u16()?);
        let mut weakness = [100; 7];
        if rules & rule::WEAK != 0 {
            for v in &mut weakness {
                *v = r.u16()?;
            }
        }
        let low = u64::from(r.u32()?);
        Some(Taking {
            defense,
            cap,
            min,
            floor,
            weakness,
            rules: rules & !rule::WEAK,
            classes: low | u64::from(r.u32()?) << 32,
        })
    }

    fn is(&self, bit: u8) -> bool {
        self.rules & bit != 0
    }

    fn class(&self, reaction: u8) -> u8 {
        if reaction >= REACTIONS {
            return 0;
        }
        let n = self.classes >> (3 * reaction) & 7;
        SHOWN.get(n as usize).copied().unwrap_or(0)
    }

    /// The damage of a blow with the body at `hp` of `max_hp`
    /// (`enemy::damage`'s `apply_damage`, FUN_1403d3ba0).
    pub fn damage(
        &self,
        k: &Struck,
        (hp, max_hp): (i32, i32),
        difficulty: combat::Difficulty,
        battle_scale: i32,
    ) -> i32 {
        if self.is(rule::NO_SHEET) {
            return 0;
        }
        let stats = combat::TargetStats {
            max_hp,
            defense: self.defense.into(),
            cap: self.cap.into(),
            min: self.min.into(),
            weakness: self.weakness.map(i32::from),
        };
        let state = combat::TargetState {
            hp,
            difficulty,
            battle_scale,
            ..combat::TargetState::full(max_hp)
        };
        let mut d = combat::damage_with(k.attacker, k.attack, &stats, &state);
        if matches!(k.attack.attack_type, 5 | 6) {
            return d;
        }
        d = player::mod_rules::scale(d, &player::mod_rules::ENEMIES_TAKE);
        let can_kill = k.attack.flags & 0x20 != 0;
        let spared = self.is(rule::SPARED)
            || self.is(rule::SPARED_BODY) && !can_kill
            || self.is(rule::SPARED_BY_MEMBERS) && !can_kill && k.member;
        let floor = i32::from(self.floor);
        if k.pool == 0 && spared && hp - d <= floor {
            d = (hp - floor - 1).max(0);
        }
        let plain = matches!(k.attack.reaction, 0 | 1 | 3 | 4 | 6 | 7 | 15 | 16);
        if d > 1 && self.is(rule::ONE_BY_MEMBERS) && plain && k.member {
            d = 1;
        }
        d
    }

    /// The motion it takes a blow with, standing at `at` and facing `yaw`,
    /// the striker's Sora at `sora` (`enemy::damage`'s `react`,
    /// FUN_1403d2fe0); None when it shows none.
    pub fn motion(&self, k: &Struck, at: [f32; 3], yaw: f32, sora: [f32; 3]) -> Option<Motion> {
        if self.is(rule::STILL) {
            return None;
        }
        let reaction = k.attack.reaction;
        let mut d = [k.direction[0], k.direction[2]];
        if (15..=18).contains(&reaction) {
            d = [sora[0] - at[0], sora[2] - at[2]];
        }
        let back = yaw.sin() * d[0] + yaw.cos() * d[1] >= 0.;
        let turned = match if back { d } else { [-d[0], -d[1]] } {
            [0., 0.] => yaw,
            [x, z] => x.atan2(z),
        };
        let two = |back_slots, front_slots| if back { back_slots } else { front_slots };
        let ground = match (back, k.high) {
            (true, true) => [12, 13],
            (true, false) => [13, 12],
            (false, true) => [10, 11],
            (false, false) => [11, 10],
        };
        let (slots, yaw) = match self.class(reaction) {
            2 => (ground, yaw),
            3 if self.is(rule::AIR) => (two([15, 14], [14, 15]), turned),
            3 => (ground, yaw),
            4 => (two([18, 18], [16, 16]), turned),
            14 => (two([24, 24], [23, 23]), turned),
            _ => return None,
        };
        Some(Motion { slots, yaw })
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;

    pub fn taking() -> Taking {
        Taking {
            defense: 6,
            cap: 300,
            min: 1,
            floor: 0,
            weakness: [100, 100, 0, 150, 100, 100, 100],
            rules: 0,
            classes: pack(combat::reaction_class),
        }
    }

    fn attack(reaction: u8, flags: u8) -> combat::AttackParams {
        combat::AttackParams {
            power: 100,
            stat: 0,
            element: 0,
            reaction,
            knockback: [0; 2],
            attack_type: 0,
            combo_kind: 0,
            flags,
        }
    }

    fn attacker() -> combat::AttackerStats {
        combat::AttackerStats {
            strength: 26,
            magic: 10,
            max: 999,
            min: 1,
            ..Default::default()
        }
    }

    fn blow<'a>(a: &'a combat::AttackParams, by: &'a combat::AttackerStats) -> Struck<'a> {
        Struck {
            attack: a,
            attacker: by,
            direction: [0., 0., -1.],
            high: true,
            pool: 0,
            member: false,
        }
    }

    #[test]
    fn it_survives_its_bytes() {
        for t in [
            taking(),
            Taking {
                weakness: [100; 7],
                rules: rule::AIR | rule::SPARED_BODY,
                ..taking()
            },
        ] {
            let mut w = Writer::default();
            t.put(&mut w);
            let b = w.into_bytes();
            let mut r = Reader::new(&b);
            assert_eq!(Taking::get(&mut r), Some(t));
            assert!(r.done());
        }
    }

    #[test]
    fn only_a_blow_that_can_kill_brings_a_spared_enemy_down() {
        let by = attacker();
        let scale = combat::Difficulty::Standard;
        let t = taking();
        let (plain, last) = (attack(3, 0), attack(3, 0x20));
        assert_eq!(t.damage(&blow(&plain, &by), (12, 300), scale, 1), 20);
        let spared = Taking {
            rules: rule::SPARED_BODY,
            ..t
        };
        assert_eq!(spared.damage(&blow(&plain, &by), (12, 300), scale, 1), 11);
        assert_eq!(spared.damage(&blow(&last, &by), (12, 300), scale, 1), 20);
        let never = Taking {
            rules: rule::SPARED,
            ..t
        };
        assert_eq!(never.damage(&blow(&last, &by), (12, 300), scale, 1), 11);
        let none = Taking {
            rules: rule::NO_SHEET,
            ..t
        };
        assert_eq!(none.damage(&blow(&last, &by), (12, 300), scale, 1), 0);
    }

    #[test]
    fn it_flinches_on_the_side_it_is_struck() {
        let by = attacker();
        let t = taking();
        let at = [0.; 3];
        let shown = |t: Taking, a: &combat::AttackParams, yaw: f32| {
            t.motion(&blow(a, &by), at, yaw, [0., 0., 9.])
        };
        // It faces +z and the blow goes to -z: from the front.
        let small = attack(3, 0);
        let front = shown(t, &small, 0.).unwrap();
        assert_eq!((front.slots, front.yaw), ([10, 11], 0.));
        let behind = shown(t, &small, std::f32::consts::PI).unwrap();
        assert_eq!(behind.slots, [12, 13]);
        // Thrown, it turns to face what threw it.
        let thrown = shown(t, &attack(4, 0), 0.3).unwrap();
        assert_eq!((thrown.slots, thrown.yaw), ([16, 16], 0.));
        let air = Taking {
            rules: rule::AIR,
            ..t
        };
        assert_eq!(shown(air, &small, 0.).unwrap().slots, [14, 15]);
        // None for a push alone, or an enemy whose state takes no reaction.
        assert_eq!(shown(t, &attack(1, 0), 0.), None);
        let firm = Taking {
            classes: pack(|_| 0),
            ..t
        };
        assert_eq!(shown(firm, &small, 0.), None);
        let held = Taking {
            rules: rule::STILL,
            ..t
        };
        assert_eq!(shown(held, &small, 0.), None);
    }
}

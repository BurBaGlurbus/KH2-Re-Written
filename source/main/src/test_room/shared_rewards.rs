//! Party mode's prizes and EXP: what one of the host's enemies leaves is each
//! player's own, as if he fought alone. The host's game says what fell and
//! what a defeat is worth before any player's abilities count ([`Reward`],
//! with the enemies, `shared_enemies::Message`); each guest's game rolls and
//! drops his own prizes from it and gives him the EXP
//! (`enemy_battle_hits::take_reward`), so nobody takes another's.
//! [rewrite design: the original has one player]

use super::duel_hits::{Reader, Writer};
use super::shared_fight;
use data::battle_tables::Prize;
use std::collections::VecDeque;
use std::sync::Mutex;

/// Rewards one message carries at most, and the messages each goes in: a
/// second's, so a hitch of the network does not lose one. A guest takes each
/// once, by its serial. (Those sent least go first, so a crowd's are all out
/// in a few ticks, and their share stays small beside the enemies'.)
pub const MAX: usize = 6;
const SENDS: u8 = 60;
/// The most bytes of one: its head, and a prize row.
#[cfg(test)]
pub const ONE: usize = 21 + 21;

/// What fell.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum What {
    /// The enemy is defeated: its EXP (ENMP's and LVPM's part) and whose
    /// record it counts for.
    Defeat { exp: (u16, u16), character: u16 },
    /// It scatters a PRZT row.
    Prize(Prize),
    /// Its script makes so many prizes of one kind (`prize_appear_num`).
    Orbs { kind: u8, count: u8 },
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Reward {
    pub serial: u32,
    /// The host's actor id (low bits).
    pub actor: u32,
    pub at: [f32; 3],
    pub what: What,
}

impl Reward {
    pub(super) fn put(&self, w: &mut Writer) {
        w.u32(self.serial);
        w.u32(self.actor);
        for c in self.at {
            w.f32(c);
        }
        match &self.what {
            What::Defeat { exp, character } => {
                w.u8(0);
                for v in [exp.0, exp.1, *character] {
                    w.u16(v);
                }
            }
            What::Prize(p) => {
                w.u8(1);
                for c in p.counts {
                    w.u8(c);
                }
                for (item, chance) in p.items {
                    w.u16(item);
                    w.u16(chance);
                }
            }
            What::Orbs { kind, count } => {
                w.u8(2);
                w.u8(*kind);
                w.u8(*count);
            }
        }
    }

    pub(super) fn get(r: &mut Reader) -> Option<Reward> {
        Some(Reward {
            serial: r.u32()?,
            actor: r.u32()?,
            at: r.v3()?,
            what: match r.u8()? {
                0 => What::Defeat {
                    exp: (r.u16()?, r.u16()?),
                    character: r.u16()?,
                },
                1 => {
                    let mut p = Prize {
                        counts: [0; 9],
                        items: [(0, 0); 3],
                    };
                    for c in &mut p.counts {
                        *c = r.u8()?;
                    }
                    for i in &mut p.items {
                        *i = (r.u16()?, r.u16()?);
                    }
                    What::Prize(p)
                }
                2 => What::Orbs {
                    // (`enemy_prizes::kind`: nine of them.)
                    kind: Some(r.u8()?).filter(|&k| k < 9)?,
                    count: r.u8()?,
                },
                _ => return None,
            },
        })
    }
}

static FELL: Mutex<VecDeque<(u8, Reward)>> = Mutex::new(VecDeque::new());

/// The host's side: one of its enemies left this at `at`.
pub fn note(actor: u64, at: [f32; 3], what: What) {
    let mut q = FELL.lock().unwrap_or_else(|e| e.into_inner());
    q.push_back((
        0,
        Reward {
            serial: shared_fight::next_serial(),
            actor: actor as u32,
            at,
            what,
        },
    ));
}

/// This game shows another's enemies now: what its own left is not said
/// again when it next runs them.
pub fn forget() {
    FELL.lock().unwrap_or_else(|e| e.into_inner()).clear();
}

/// Those the next message carries.
pub fn due() -> Vec<Reward> {
    let mut q = FELL.lock().unwrap_or_else(|e| e.into_inner());
    shared_fight::due(&mut q, MAX, SENDS)
}

#[cfg(test)]
pub mod tests {
    use super::*;

    pub fn reward(serial: u32, what: What) -> Reward {
        Reward {
            serial,
            actor: 9,
            at: [4., 80.5, -3.],
            what,
        }
    }

    pub fn prize() -> What {
        What::Prize(Prize {
            counts: [1, 0, 2, 0, 0, 3, 0, 0, 1],
            items: [(280, 4), (0, 0), (12, 100)],
        })
    }

    #[test]
    fn a_reward_survives_its_bytes() {
        let defeat = What::Defeat {
            exp: (40, 300),
            character: 77,
        };
        for what in [defeat, prize(), What::Orbs { kind: 8, count: 5 }] {
            let one = reward(3, what);
            let mut w = Writer::default();
            one.put(&mut w);
            let b = w.into_bytes();
            assert!(b.len() <= ONE);
            let mut r = Reader::new(&b);
            assert_eq!(Reward::get(&mut r), Some(one));
            assert!(r.done());
            assert_eq!(Reward::get(&mut Reader::new(&b[..b.len() - 1])), None);
        }
        let mut w = Writer::default();
        reward(3, What::Orbs { kind: 9, count: 5 }).put(&mut w);
        assert_eq!(Reward::get(&mut Reader::new(&w.into_bytes())), None);
    }

    /// A crowd's worth goes a message's share at a time, all of it.
    #[test]
    fn every_reward_goes() {
        let mut q: VecDeque<(u8, Reward)> = (0..40).map(|n| (0, reward(n, prize()))).collect();
        let mut heard = std::collections::HashSet::new();
        for _ in 0..40usize.div_ceil(MAX) {
            let now = shared_fight::due(&mut q, MAX, SENDS);
            assert!(now.len() <= MAX);
            heard.extend(now.iter().map(|r| r.serial));
        }
        assert_eq!(heard.len(), 40);
    }
}

//! What one game of a party has to say to another once: a blow, a signal, a
//! reward, an ask of an enemy's script. Its messages are not answered and any
//! may be lost, some for a second on end, so it is said again for a while (at
//! once a few times, then now and then), and the other game takes each once,
//! by its serial. What it is worth when it comes late is each kind's own.
//! [rewrite design: the original has one player]

use std::collections::{BTreeSet, VecDeque};

/// Ticks a thing is said again for: a second's drop, and what follows it.
pub const SAID_FOR: u64 = 80;
/// It goes in so many messages running, then in one every so many ticks (an
/// odd number: a sender of every other tick does not miss them all).
const AT_ONCE: u8 = 6;
const AGAIN: u64 = 5;
/// Serials one window remembers: more than are said again at a time.
const REMEMBERED: usize = 1024;

/// Something to say until it is surely heard.
#[derive(Clone, Debug)]
pub struct Said<T> {
    /// The tick it is of, the one it went last on, and how often it went.
    at: u64,
    last: u64,
    pub sent: u8,
    pub what: T,
}

pub type Queue<T> = VecDeque<Said<T>>;

impl<T> Said<T> {
    pub fn new(at: u64, what: T) -> Self {
        Said {
            at,
            last: at,
            sent: 0,
            what,
        }
    }

    pub fn age(&self, tick: u64) -> u8 {
        tick.saturating_sub(self.at).min(255) as u8
    }

    /// It is still to be said at `tick`, one of `keep` ticks. (One noted after
    /// it: the game's ticks began again, in another room.)
    pub fn stands(&self, tick: u64, keep: u64) -> bool {
        self.at <= tick + 1 && self.at + keep > tick
    }

    /// It is its turn.
    pub fn turn(&self, tick: u64) -> bool {
        self.sent < AT_ONCE || self.last + AGAIN <= tick
    }

    pub fn went(&mut self, tick: u64) {
        self.sent = self.sent.saturating_add(1);
        self.last = tick;
    }

    /// How soon it goes: what never went first, then what went longest ago.
    pub fn rank(&self) -> (bool, u64) {
        (self.sent > 0, if self.sent > 0 { self.last } else { 0 })
    }
}

/// The things of a message sent on `tick`, `most` of them, each with its age:
/// those whose turn it is.
pub fn due<T: Clone>(q: &mut Queue<T>, tick: u64, most: usize, keep: u64) -> Vec<(u8, T)> {
    q.retain(|s| s.stands(tick, keep));
    let mut order: Vec<usize> = (0..q.len()).filter(|&i| q[i].turn(tick)).collect();
    order.sort_by_key(|&i| q[i].rank());
    order.truncate(most);
    order
        .into_iter()
        .map(|i| {
            q[i].went(tick);
            (q[i].age(tick), q[i].what.clone())
        })
        .collect()
}

/// Another room (or its ticks began again) at `tick`: what was said of the
/// last one is not for this one. What this tick noted stays.
pub fn leave_room<T>(q: &mut Queue<T>, tick: u64, keep: impl Fn(&T) -> bool) {
    q.retain(|s| s.at <= tick + 1 && (s.at + 1 >= tick || keep(&s.what)));
}

/// The serials heard lately, so that each is taken once.
pub struct Taken {
    serials: BTreeSet<u32>,
    order: VecDeque<u32>,
}

impl Default for Taken {
    fn default() -> Self {
        Self::new()
    }
}

impl Taken {
    pub const fn new() -> Self {
        Taken {
            serials: BTreeSet::new(),
            order: VecDeque::new(),
        }
    }

    /// First word of it: true once.
    pub fn first(&mut self, serial: u32) -> bool {
        if !self.serials.insert(serial) {
            return false;
        }
        self.order.push_back(serial);
        if self.order.len() > REMEMBERED
            && let Some(old) = self.order.pop_front()
        {
            self.serials.remove(&old);
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A second in which nothing arrives loses none of it, whatever tick it
    /// starts on; and it is over soon after.
    #[test]
    fn what_is_said_outlasts_a_second_s_drop() {
        for drop in 100..160u64 {
            let mut q: Queue<u32> = VecDeque::from([Said::new(100, 7)]);
            let heard: Vec<u64> = (100..300)
                .filter(|&t| !due(&mut q, t, 4, SAID_FOR).is_empty())
                .collect();
            assert!(heard.iter().any(|t| !(drop..drop + 60).contains(t)));
            assert!(heard.len() < 25 && *heard.last().unwrap() < 180);
            assert!(q.is_empty());
        }
    }

    /// More than a message holds: each has its turn early, and again after a
    /// drop.
    #[test]
    fn a_crowd_s_each_have_their_turn() {
        let mut q: Queue<u32> = (0..60).map(|n| Said::new(100, n)).collect();
        let mut first = vec![];
        let mut last = BTreeSet::new();
        for t in 100..180 {
            for (age, n) in due(&mut q, t, 4, SAID_FOR) {
                assert_eq!(u64::from(age), t - 100);
                if t < 115 {
                    first.push(n);
                }
                if t >= 160 {
                    last.insert(n);
                }
            }
        }
        assert_eq!(first, (0..60).collect::<Vec<_>>(), "in their order");
        assert_eq!(last.len(), 60);
    }

    #[test]
    fn another_room_hears_nothing_of_the_last_one_s() {
        let mut q: Queue<u32> = VecDeque::from([Said::new(98, 1), Said::new(99, 2)]);
        q.push_back(Said::new(100, 3));
        leave_room(&mut q, 100, |_| false);
        assert_eq!(due(&mut q, 100, 9, SAID_FOR), [(1, 2), (0, 3)]);
        // Its ticks began again.
        assert!(due(&mut q.clone(), 5, 9, SAID_FOR).is_empty());
        q.push_back(Said::new(1, 4));
        leave_room(&mut q, 1, |_| true);
        assert_eq!(due(&mut q, 1, 9, SAID_FOR), [(0, 4)]);
    }

    #[test]
    fn a_serial_is_taken_once() {
        let mut t = Taken::new();
        assert!(t.first(5) && !t.first(5));
        assert!((100..100 + REMEMBERED as u32 - 1).all(|n| t.first(n)));
        assert!(!t.first(5), "still known");
        assert!(t.first(9000) && t.first(5), "long gone");
    }
}

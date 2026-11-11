//! The made-object lists of the last rooms (`DAT_142ae5e60`, and its twin
//! `DAT_142ae6690`): four slots of `{area, stamp, serial[256]}` and a load
//! counter. Each area load (FUN_1403a2170) picks the slot of this area when
//! it was entered within the last `keep` loads (op 0x06, default 3; 0 for a
//! map program past 50), or else wipes the oldest (FUN_1403f5980). Objects
//! made in the room put their serial on the current slot (FUN_1403f5be0),
//! and an ordinary enemy whose serial is on it is not made again
//! (FUN_1403f5900 in FUN_1403ff550): the enemies Sora left stay gone when
//! he comes straight back. The key is the area byte alone (DAT_140717009).

/// One room's list.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Slot {
    /// The area byte, -1 unused.
    area: i32,
    /// The load that last made it current.
    stamp: i32,
    serials: [u16; 256],
}

impl Default for Slot {
    fn default() -> Self {
        Slot {
            area: -1,
            stamp: 0,
            serials: [0; 256],
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DefeatMemory {
    slots: [Slot; 4],
    /// `+0x828`: loads so far.
    counter: i32,
    /// `+0x820`: the current slot.
    current: usize,
}

impl DefeatMemory {
    /// FUN_1403f5980 at an area load.
    pub fn enter(&mut self, area: u8, keep: u32) {
        let area = i32::from(area);
        let since = self.counter.wrapping_sub(keep as i32);
        let mut found: Option<usize> = None;
        let mut victim = 0usize;
        for k in 0..4 {
            let s = &self.slots[k];
            if s.area == area
                && since <= s.stamp
                && found.is_none_or(|f| self.slots[f].stamp < s.stamp)
            {
                found = Some(k);
            }
            // The slot to reuse: an unused one, else the oldest.
            if k > 0 {
                let v = &self.slots[victim];
                if s.area < 0 || (v.area >= 0 && s.stamp < v.stamp) {
                    victim = k;
                }
            }
        }
        match found {
            None => {
                self.slots[victim] = Slot {
                    area,
                    ..Slot::default()
                };
                self.current = victim;
            }
            Some(f) => {
                // The other slots older than the found one age by a load.
                let stamp = self.slots[f].stamp;
                for k in 0..4 {
                    if self.slots[k].stamp < stamp {
                        self.slots[k].stamp += 1;
                    }
                }
                self.current = f;
            }
        }
        self.slots[self.current].stamp = self.counter;
        self.counter = self.counter.wrapping_add(1);
    }

    /// FUN_1403f5900: the serial is on the current room's list.
    pub fn contains(&self, serial: u16) -> bool {
        self.slots[self.current].serials.contains(&serial)
    }

    /// FUN_1403f5be0: put the serial in the first free place, once.
    pub fn add(&mut self, serial: u16) {
        let list = &mut self.slots[self.current].serials;
        if list.contains(&serial) {
            return;
        }
        if let Some(free) = list.iter_mut().find(|s| **s == 0) {
            *free = serial;
        }
    }

    /// FUN_1403ffd90 for every object of the room that goes: one that did
    /// not die (+0x9b8 bit 2 clear) is taken off the list, and so is a dead
    /// one whose spawn record's +0x30 is 100 or more. `kept` answers for the
    /// serials that stay (the dead below 100).
    pub fn keep_only(&mut self, kept: impl Fn(u16) -> bool) {
        for s in self.slots[self.current].serials.iter_mut() {
            if *s != 0 && !kept(*s) {
                *s = 0;
            }
        }
    }

    /// FUN_1403f5cd0: take the serial off the list.
    pub fn remove(&mut self, serial: u16) {
        for s in self.slots[self.current].serials.iter_mut() {
            if *s == serial {
                *s = 0;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_room_left_and_entered_again_soon_keeps_its_list() {
        let mut m = DefeatMemory::default();
        m.enter(8, 3);
        m.add(13);
        assert!(m.contains(13));
        // Two other rooms, then back within three loads.
        m.enter(6, 3);
        assert!(!m.contains(13));
        m.enter(7, 3);
        m.enter(8, 3);
        assert!(m.contains(13));
    }

    #[test]
    fn only_the_defeated_stay_on_the_list_of_a_room_left() {
        let mut m = DefeatMemory::default();
        m.enter(8, 3);
        m.add(13);
        m.add(14);
        // 13 fell; 14 was still standing when Sora left.
        m.keep_only(|s| s == 13);
        m.enter(6, 3);
        m.enter(8, 3);
        assert!(m.contains(13));
        assert!(!m.contains(14));
    }

    #[test]
    fn a_room_entered_after_its_keep_starts_empty() {
        let mut m = DefeatMemory::default();
        m.enter(8, 3);
        m.add(13);
        for a in [1, 2, 3] {
            m.enter(a, 3);
        }
        m.enter(8, 3);
        assert!(!m.contains(13));
        // Keep 0 (a map program past 50): even straight back it is empty.
        let mut m = DefeatMemory::default();
        m.enter(8, 0);
        m.add(13);
        m.enter(8, 0);
        assert!(!m.contains(13));
    }

    #[test]
    fn a_fifth_room_reuses_the_oldest_slot() {
        let mut m = DefeatMemory::default();
        for a in [1, 2, 3, 4] {
            m.enter(a, 3);
            m.add(u16::from(a));
        }
        m.enter(5, 3);
        assert!(!m.contains(1));
        // Room 1's slot went to 5; rooms 3 and 4 are still within reach.
        m.enter(4, 3);
        assert!(m.contains(4));
    }
}

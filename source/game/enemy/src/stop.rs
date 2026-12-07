//! An object's stop requests (object +0x64c) and the battle file's stop
//! table they read.
//!
//! The battle file's load (FUN_1403f4c30) keeps the `stop` table's address
//! (FUN_1403eed50). An object holds up to four requests, each an id and a
//! time. Every change ORs the table flags of the ids it holds into one word
//! (FUN_14040a9a0, the id found by FUN_1403eed10). Three readers test that
//! word: bit 0 stops the object (FUN_14040a910, from FUN_1403baad0), bit 1
//! skips the hit reaction (FUN_14040a8e0, from FUN_1403d2fe0) and bit 2 makes
//! it impossible to damage (FUN_14040a900, from FUN_1403d3570 /
//! FUN_1403d2b20). Nothing reads bit 3. A request with a time above 0 counts
//! it down by the frame time on each of the object's updates and drops
//! itself at 0 (FUN_14040a830, from FUN_1403bfd30); a time of 0 lasts until
//! the request is ended.
use std::sync::RwLock;

/// The flags of the stop table.
pub mod flag {
    /// The object is stopped (FUN_14040a910).
    pub const STOPPED: u16 = 1;
    /// The object does not react to hits (FUN_14040a8e0).
    pub const NO_REACTION: u16 = 2;
    /// The object cannot be damaged (FUN_14040a900).
    pub const NO_DAMAGE: u16 = 4;
}

/// The table's rows, `(id, flags)` sorted by id, as the battle file holds
/// them (the executable keeps one such table for the whole game).
static TABLE: RwLock<Vec<(u16, u16)>> = RwLock::new(Vec::new());

/// FUN_1403eed50: the battle file's stop table.
pub fn set_table(rows: Vec<(u16, u16)>) {
    *TABLE.write().unwrap_or_else(|e| e.into_inner()) = rows;
}

/// FUN_1403eed10: the flags of request `id` (bsearch on the row's id). An id
/// the table lacks gives none. [I] The executable reads past a null row then.
fn flags_of(id: u32) -> u16 {
    let table = TABLE.read().unwrap_or_else(|e| e.into_inner());
    table
        .binary_search_by(|(row, _)| i64::from(*row).cmp(&i64::from(id as i32)))
        .map_or(0, |at| table[at].1)
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Slot {
    /// 0 = free.
    id: u32,
    /// Ticks left; 0 lasts until the request is ended.
    time: f32,
}

/// Object +0x64c: the flags word, then four requests.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Requests {
    flags: u16,
    slots: [Slot; 4],
}

impl Requests {
    /// The flags of the requests held.
    pub fn flags(&self) -> u16 {
        self.flags
    }

    /// FUN_14040a910: bit 0.
    pub fn stopped(&self) -> bool {
        self.flags & flag::STOPPED != 0
    }

    /// FUN_14040a8e0 inverted: bit 1.
    pub fn no_reaction(&self) -> bool {
        self.flags & flag::NO_REACTION != 0
    }

    /// FUN_14040a900: bit 2.
    pub fn no_damage(&self) -> bool {
        self.flags & flag::NO_DAMAGE != 0
    }

    /// Whether request `id` is held.
    pub fn has(&self, id: u32) -> bool {
        id != 0 && self.slots.iter().any(|s| s.id == id)
    }

    /// Whether any request is held.
    pub fn any(&self) -> bool {
        self.slots.iter().any(|s| s.id != 0)
    }

    /// FUN_14040a920: request `id` for `time` ticks (0: until ended). The
    /// slot already holding `id` takes the new time; otherwise the last free
    /// slot is used. [I] With no free slot the executable writes through a
    /// null slot; nothing is kept here.
    pub fn start(&mut self, id: u32, time: f32) {
        let slot = match self.slots.iter().position(|s| s.id == id) {
            Some(at) => Some(at),
            None => self.slots.iter().rposition(|s| s.id == 0),
        };
        if let Some(at) = slot {
            self.slots[at] = Slot { id, time };
        }
        self.refresh();
    }

    /// FUN_14040a770: end request `id`, when held.
    pub fn end(&mut self, id: u32) {
        if let Some(s) = self.slots.iter_mut().find(|s| s.id == id) {
            s.id = 0;
            self.refresh();
        }
    }

    /// FUN_14040a7e0: end every request (an object's death, FUN_1403d2e80).
    pub fn clear(&mut self) {
        for s in &mut self.slots {
            s.id = 0;
        }
        self.refresh();
    }

    /// FUN_14040a830: a timed request counts down by `frame_time` and ends at
    /// 0 or below.
    pub fn tick(&mut self, frame_time: f32) {
        for at in 0..self.slots.len() {
            let s = &mut self.slots[at];
            if s.id != 0 && s.time > 0. {
                s.time -= frame_time;
                if s.time <= 0. {
                    s.id = 0;
                    self.refresh();
                }
            }
        }
    }

    /// FUN_14040a9a0: the flags word from the requests held.
    fn refresh(&mut self) {
        self.flags = self
            .slots
            .iter()
            .filter(|s| s.id != 0)
            .fold(0, |f, s| f | flags_of(s.id));
    }
}

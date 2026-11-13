//! King Mickey's messages (his object's ring at +0xe18), translated from
//! the executable (Steam build 15194255): FUN_14042af30 clears the ring and
//! queues a message, FUN_14042aec0 queues one more, and FUN_14042ae10 runs
//! once a frame at the end of his update (FUN_140414eb0), showing the next
//! queued message in the information bar (FUN_14017b710) or showing the
//! last one again when its time is up.
//!
//! His making (FUN_1404158c0) queues 0xbbc2; the first frame his light is
//! full (FUN_140414eb0, +0xe10 still 0) clears the ring for 0xbbc3, then
//! 0xbbc4. Each comes with 60 (DAT_1405d6700) times 60 (DAT_140623bd4)
//! frames. While an event is current (FUN_1403ac220) nothing shows and
//! nothing counts down.

/// FUN_1404158c0: the message queued when he is made.
pub const ARRIVAL: u32 = 0xbbc2;
/// FUN_140414eb0: the two queued when his light is full.
pub const LIGHT_FULL: [u32; 2] = [0xbbc3, 0xbbc4];
/// DAT_1405d6700 (60.0) times DAT_140623bd4 (60.0): each message's frames.
pub const FRAMES: f32 = 60. * 60.;
/// The ring's length (the index wraps modulo 3).
const SLOTS: usize = 3;

/// The ring at obj+0xe18: write (+0) and read (+4) indices, three
/// (message, frames) slots from +8, then the message shown (+0x38), its
/// frames (+0x40) and the frames left (+0x44).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Messages {
    write: usize,
    read: usize,
    slots: [(u32, f32); SLOTS],
    shown: Option<u32>,
    frames: f32,
    left: f32,
}

impl Messages {
    /// FUN_14042af30: the ring and the shown message are cleared, then
    /// `id` is queued.
    pub fn restart(&mut self, id: u32, frames: f32) {
        self.write = 0;
        self.read = 0;
        self.shown = None;
        self.frames = 0.;
        self.left = 0.;
        self.push(id, frames);
    }

    /// FUN_14042aec0: `id` is queued (a fourth overwrites the oldest).
    pub fn push(&mut self, id: u32, frames: f32) {
        let at = self.write;
        self.write = (at + 1) % SLOTS;
        self.slots[at] = (id, frames);
    }

    /// FUN_14042ae10, once a frame: the message to show in the information
    /// bar now, if any. With no event current, once the shown one's frames
    /// have run out (or none is shown) the next queued one shows; with none
    /// queued the shown one shows again for its frames.
    pub fn tick(&mut self, event_current: bool, frame_time: f32) -> Option<u32> {
        if event_current {
            return None;
        }
        if self.shown.is_some() {
            self.left -= frame_time;
            if 0. < self.left {
                return None;
            }
        }
        if self.read != self.write {
            let (id, frames) = self.slots[self.read];
            self.read = (self.read + 1) % SLOTS;
            self.frames = frames;
            self.left = frames;
            self.shown = Some(id);
            return Some(id);
        }
        let id = self.shown?;
        self.left = self.frames;
        Some(id)
    }

    /// The message shown last.
    pub fn shown(&self) -> Option<u32> {
        self.shown
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_arrival_message_waits_for_the_event_then_repeats() {
        let mut m = Messages::default();
        m.restart(ARRIVAL, 3.);
        assert_eq!(m.tick(true, 1.), None);
        assert_eq!(m.tick(false, 1.), Some(ARRIVAL));
        assert_eq!(m.tick(false, 1.), None);
        assert_eq!(m.tick(false, 1.), None);
        // Its frames are up: shown again, with nothing queued.
        assert_eq!(m.tick(false, 1.), Some(ARRIVAL));
        // An event holds the count.
        assert_eq!(m.tick(true, 1.), None);
        assert_eq!(m.tick(false, 1.), None);
    }

    #[test]
    fn a_full_light_clears_the_ring_and_shows_both_in_turn() {
        let mut m = Messages::default();
        m.restart(ARRIVAL, 2.);
        assert_eq!(m.tick(false, 1.), Some(ARRIVAL));
        m.restart(LIGHT_FULL[0], 2.);
        m.push(LIGHT_FULL[1], 2.);
        assert_eq!(m.tick(false, 1.), Some(LIGHT_FULL[0]));
        assert_eq!(m.tick(false, 1.), None);
        assert_eq!(m.tick(false, 1.), Some(LIGHT_FULL[1]));
        assert_eq!(m.tick(false, 1.), None);
        assert_eq!(m.tick(false, 1.), Some(LIGHT_FULL[1]));
        assert_eq!(m.shown(), Some(LIGHT_FULL[1]));
    }

    #[test]
    fn an_empty_ring_shows_nothing() {
        let mut m = Messages::default();
        assert_eq!(m.tick(false, 1.), None);
        assert_eq!(m.shown(), None);
    }
}

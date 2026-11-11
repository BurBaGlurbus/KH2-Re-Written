//! An object's motion-sound slots (FUN_1403c8280 / FUN_1403c73c0): the motion
//! controller (obj+0x158) keeps eight (request, id) slots at +0x16c. A frame
//! trigger 8 whose id (p0 × 1000 + p1, before any bank swap) is still live in
//! one of the object's slots is skipped: the playing sound is neither stopped
//! nor restarted. A new sound takes the last empty slot; with all eight busy it
//! still plays, unrecorded. Slots are freed only by the refresh at the end of
//! the object's update, once their request has ended, so a finished sound
//! blocks its id for one more frame; a motion change or loop wrap clears
//! nothing.
//!
//! [I] The rewrite's mixer keys a request by its sound id, so "live" here is
//! "some request with that id plays", not the slot's own request.

/// Slot count (the controller's array at +0x16c).
const SLOTS: usize = 8;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MotionSoundSlots {
    /// Recorded ids; 0 is an empty slot.
    slots: [u32; SLOTS],
}

impl MotionSoundSlots {
    /// FUN_1403c8280's test: false when `id` is still live in a slot (the
    /// trigger is skipped); otherwise the id is recorded in the last empty
    /// slot, if any, and true (play it).
    pub fn admit(&mut self, id: u32) -> bool {
        let mut free = None;
        for (i, &s) in self.slots.iter().enumerate() {
            if s == 0 {
                free = Some(i);
            } else if s == id {
                return false;
            }
        }
        if let Some(i) = free {
            self.slots[i] = id;
        }
        true
    }

    /// FUN_1403c73c0: slots whose request has ended are freed.
    pub fn refresh(&mut self, playing: impl Fn(u32) -> bool) {
        for s in &mut self.slots {
            if *s != 0 && !playing(*s) {
                *s = 0;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_live_id_is_not_restarted_and_frees_after_its_refresh() {
        let mut s = MotionSoundSlots::default();
        assert!(s.admit(5_001));
        // Still live: skipped.
        assert!(!s.admit(5_001));
        // Another id plays beside it.
        assert!(s.admit(5_002));
        // Ended, but not refreshed yet: still blocked this frame.
        assert!(!s.admit(5_001));
        s.refresh(|id| id == 5_002);
        assert!(s.admit(5_001));
        assert!(!s.admit(5_002));
    }

    #[test]
    fn with_every_slot_busy_a_new_id_plays_unrecorded() {
        let mut s = MotionSoundSlots::default();
        for id in 1..=8 {
            assert!(s.admit(id));
        }
        assert!(s.admit(9));
        // Unrecorded: it can play again at once.
        assert!(s.admit(9));
        // The last empty slot is taken first.
        let mut s = MotionSoundSlots::default();
        s.admit(1);
        assert_eq!(s.slots[SLOTS - 1], 1);
    }
}

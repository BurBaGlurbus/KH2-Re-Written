//! What an effect element started with an object reads of that object each
//! tick (the element record FUN_1402c6b30 makes: +0x50 the object, +0x70 its
//! state bits).
//!
//! - **The bind step** (FUN_1402c5f70, while the element is bound, flag 1,
//!   and not yet let go): an object that is gone or withdrawn (FUN_1403ba720:
//!   out of the object list, or +0x120 & 0x10080000) lets the element go
//!   (+0x70 bit 4): it stays where it was and no longer follows. Otherwise the
//!   element takes the object's hidden bit (+0x124 bit 7 -> element +0xc bit
//!   23, not drawn) and its stop (FUN_1403baad0 -> FUN_1402be1c0, +0xc bit 22).
//! - **The end** (FUN_1402c58f0's tail, any element with an object): an
//!   element that was let go and has flag 0x200 ends; otherwise it ends when
//!   the object's next motion started since it joined the motion list (flags
//!   0x21, FUN_1403c8000 / FUN_1403c7300's mark, +0xc bit 25), or with flag
//!   0x400 when the object is gone or withdrawn, its motion is in range 0x27
//!   (+0x18c bit 29) or +0x124 bit 10 is set. Ending is FUN_1402c7300, once
//!   (+0x70 bit 5): flag 0x80 ends its loop, 0x40 fades it, else it stays.
//! - **Its sound** (FUN_1402c58f0): a playing request follows the element
//!   while it is drawn and not stopped (FUN_1402be840 / FUN_1402be7b0); else
//!   it is muted for the frame (FUN_1401df020, request +0x28 bit 3).
//!
//! +0x124 bit 10 is set only by a weapon object's class (FUN_1403ef610, with
//! 0x300) and cleared by its pair (FUN_1403ef620); no object an effect here
//! is bound to has it.
use super::drive_fx::MotionEnd;

/// Which motion an object plays: a new value is a new motion start.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MotionKey {
    /// A start counter (a script object's or a member's controller).
    Serial(u64),
    /// Sora: the tick his action started, and the action.
    Sora(u64, player::Action),
}

/// The object as the element finds it this tick (FUN_1403ba720 true).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Held {
    pub motion: MotionKey,
    /// +0x124 bit 7.
    pub hidden: bool,
    /// FUN_1403baad0: the object is stopped.
    pub stopped: bool,
    /// +0x18c bit 29 (motion range 0x27) or +0x124 bit 10.
    pub cut: bool,
}

impl Held {
    /// An object that is only there and playing `motion`.
    pub fn plain(motion: MotionKey) -> Self {
        Held {
            motion,
            hidden: false,
            stopped: false,
            cut: false,
        }
    }
}

/// The element's side of it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Bound {
    /// On the object's motion list: the motion it joined at.
    pub motion: Option<MotionKey>,
    /// +0x70 bit 4: let go.
    pub let_go: bool,
    /// +0x70 bit 5: ended once.
    pub ended: bool,
    /// +0xc bit 23 (the object's hidden bit while bound).
    pub hidden: bool,
    /// +0xc bit 22 (the object's stop while bound).
    pub stopped: bool,
}

/// What one tick does to the element.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Tick {
    /// The element follows the object this tick.
    pub follow: bool,
    /// It was let go this tick.
    pub let_go: bool,
    /// It ends now, and how; and whether by its object's next motion.
    pub end: Option<(MotionEnd, bool)>,
    /// Its sound is muted this frame.
    pub muted: bool,
}

impl Bound {
    /// FUN_1402c6b30: the element of `flags` starts with its object; a bound
    /// element with flag 0x20 joins the object's motion list.
    pub fn new(flags: u32, held: Option<Held>) -> Self {
        Bound {
            motion: held.filter(|_| flags & 0x21 == 0x21).map(|h| h.motion),
            ..Default::default()
        }
    }

    /// One tick (FUN_1402c58f0). `binding` is false once a BindOnlyStart
    /// element has stopped following (FUN_1402c58f0 skips the bind step);
    /// `held` is None when the object is gone or withdrawn.
    pub fn step(&mut self, flags: u32, fade: f32, binding: bool, held: Option<Held>) -> Tick {
        let mut out = Tick::default();
        // BindOnlyStart can fix the transform during hit stop. Once the
        // owner resumes or leaves there is no further bind step to clear
        // that stop, so the instance's wait and fade would never advance.
        if !binding && self.stopped && held.is_none_or(|h| !h.stopped) {
            self.stopped = false;
        }
        if flags & 1 != 0 && binding && !self.let_go {
            match held {
                None => {
                    self.let_go = true;
                    self.stopped = false;
                    out.let_go = true;
                }
                Some(h) => {
                    self.stopped = h.stopped;
                    self.hidden = h.hidden;
                    out.follow = true;
                }
            }
        }
        // FUN_1403c7300 marks the listed elements when the object's next
        // motion starts; a gone object starts none.
        let marked = match (self.motion, held) {
            (Some(m), Some(h)) if m != h.motion => {
                self.motion = None;
                true
            }
            _ => false,
        };
        let end = if self.let_go && flags & 0x200 != 0 {
            true
        } else {
            marked || (flags & 0x400 != 0 && held.is_none_or(|h| h.cut))
        };
        if end && !self.ended {
            self.ended = true;
            out.end = Some((MotionEnd::of_flags(flags, fade), marked));
        }
        out.muted = self.hidden || self.stopped;
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fixed_effect_can_finish_after_hit_stop() {
        let playing = Held::plain(MotionKey::Serial(1));
        let stopped = Held {
            stopped: true,
            ..playing
        };
        for next in [Some(playing), None] {
            let mut bound = Bound::new(3, Some(stopped));
            assert!(bound.step(3, 0., true, Some(stopped)).muted);
            assert!(bound.step(3, 0., false, Some(stopped)).muted);
            let tick = bound.step(3, 0., false, next);
            assert!(!tick.muted && !bound.stopped);
            assert!(!tick.follow && tick.end.is_none());
        }
    }
}

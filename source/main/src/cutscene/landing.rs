//! The landing motion of an event object after a fall, as the PC executable
//! (Steam build 15194255) lands any object.
//!
//! - A fall starts with FUN_1403cbc30(obj, 0): the jump action's fall
//!   motion is none (+0x118 = −1) and its land motion is 5 (+0x11c).
//! - On landing (the jump action's FUN_1403cb940, the event class's
//!   FUN_1403b7890): when the object's motion set has motion 5
//!   (FUN_1403c7de0) it plays from its first frame with no blend
//!   (FUN_1403c86a0(ctl, 5, 0, 0)) and motion 0 is queued after it
//!   (FUN_1403c8310(ctl, 0, ...)); FUN_1403c6740 starts the queued motion at
//!   the end of the first. The set's motions replace the event motion until
//!   the script plays another (SeqPlayAnimation, FUN_1402d2160).
//!
//! Not ported: +0x194 bit 4, which keeps the motion (taken as clear [U]).
use data::motion::InterpolatedMotion;
use std::sync::Arc;

/// An object's set motions 5 (land) and 0 (what is queued after it).
pub struct Motions {
    pub land: Arc<InterpolatedMotion>,
    pub after: Option<Arc<InterpolatedMotion>>,
}

/// A landing: the event frame it happened at and the animation record the
/// object was playing then.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Landed {
    pub frame: f32,
    pub record: i32,
}

/// What the object plays at event frame `frame` after a landing under the
/// animation record `record`: the motion, its first frame (the clock's 0 is
/// the motion's FrameStart, as the field's motions run), the frames since it
/// started and a key that changes with each motion start; None while the
/// record's own motion plays.
pub fn playing(
    motions: &Motions,
    landed: Option<Landed>,
    record: i32,
    frame: f32,
) -> Option<(&InterpolatedMotion, f32, f32, i32)> {
    let landed = landed.filter(|l| l.record == record)?;
    let t = (frame - landed.frame).max(0.);
    // A key apart from the records' frames (which are not negative).
    let key = -2 - 2 * (landed.frame * 2.).round() as i32;
    let first = |m: &InterpolatedMotion| m.frame_window().map_or(0., |w| w.0.max(0.));
    let start = first(&motions.land);
    let length = motions.land.frame_window().map_or(0., |w| w.1) - start;
    match &motions.after {
        Some(after) if t > length => Some((after, first(after), t - length, key - 1)),
        _ => Some((&motions.land, start, t.min(length), key)),
    }
}

/// Whether the landed motion has been left: the script played another
/// record since.
pub fn left(landed: Landed, record: i32) -> bool {
    landed.record != record
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn landing_plays_its_motion_then_the_queued_one_until_a_new_record() {
        // A synthetic held pose: frame window 0..1.
        let m = Arc::new(data::motion::SelectedMotion::held(vec![[0; 16]]).motion);
        let motions = Motions {
            land: m.clone(),
            after: Some(m.clone()),
        };
        let at = Landed {
            frame: 100.,
            record: 40,
        };
        let landed = Some(at);
        assert!(playing(&motions, None, 40, 120.).is_none());
        // Another record: the record's own motion.
        assert!(playing(&motions, landed, 50, 120.).is_none());
        assert!(left(at, 50) && !left(at, 40));
        // Past the land motion's end (1 here): the queued motion, from its
        // first frame, with its own key.
        let (_, start, t, key) = playing(&motions, landed, 40, 110.).unwrap();
        assert_eq!((start, t), (0., 9.));
        let (_, _, t0, key0) = playing(&motions, landed, 40, 100.).unwrap();
        assert_eq!(t0, 0.);
        assert_ne!(key, key0);
        assert!(key < 0 && key0 < 0);
    }
}

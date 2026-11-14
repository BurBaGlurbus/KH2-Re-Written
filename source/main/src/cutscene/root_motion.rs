//! Root motion of event objects, as the PC executable (Steam build 15194255)
//! moves every object each tick.
//!
//! - The motion clock samples the motion's root-position curves and keeps
//!   their change since its last sample (FUN_1403c8520: the root (x, -y, -z)
//!   in the y-down world, delta into the controller's +0xfc, the sample into
//!   +0xec).
//! - A motion start (FUN_1403c8730 → FUN_1403c8a40 sets the controller's
//!   +0x34 bit 0) makes FUN_1403c73c0 zero the last sample before the first
//!   one, so the first tick moves the object by the whole root position at
//!   the motion's start frame. Past the motion's end the clock wraps to its
//!   return frame and the change is taken to the end and from the return
//!   frame (FUN_1403c6740).
//! - FUN_1403b89a0 adds that change, turned by the object's facing
//!   (FUN_1403b7ca0; none for an object with a parent), to the object's
//!   displacement every tick, map collision or not.
//! - The field draws a root-motion model with its root translation taken out
//!   (`npcs::build_anim`, the enemy and party poses), so the object carries
//!   the travel and the model does not.
//!
//! With no map collision and no new placement in mid-motion the object then
//! stands at the script's place plus the turned root, where the event player
//! draws the model with its root in the bones: the two agree. Map collision
//! acts on the object, so it needs the object where the model really is. The
//! event motions of Twilight Town's 508 carry the kids' run of 700 units
//! along the platform in their root.
//!
//! Not ported: the root's rotation (FUN_1403b4ce0 turns the object by the
//! root's yaw change); the blend before a motion starts (the clock holds the
//! root at zero while it runs).
use bevy::prelude::*;

/// Where a motion's clock stands: its frame (motion frames) and how often it
/// has wrapped to its return frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shown {
    pub frame: f32,
    pub wraps: u32,
    pub end: f32,
    pub ret: f32,
}

/// The motion frame the event player shows `elapsed` event frames after a
/// motion started at `motion_start`, as `cutscene::present` computes it:
/// free-running at 30 a second, past the end jumping to FrameReturn (equal
/// to the end holds the last pose, earlier loops).
pub fn shown(motion_start: f32, elapsed: f32, window: (f32, f32, f32, f32)) -> Shown {
    let (_, end, _, ret) = window;
    let unwrapped = motion_start + elapsed;
    if unwrapped > end && ret < end {
        let span = end - ret;
        Shown {
            frame: ret + (unwrapped - end) % span,
            wraps: ((unwrapped - end) / span).floor() as u32 + 1,
            end,
            ret,
        }
    } else {
        Shown {
            frame: unwrapped.min(end),
            wraps: 0,
            end,
            ret,
        }
    }
}

/// The controller's root sample of one motion.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Clock {
    /// The animation record's frame: a new record is a new motion start.
    pub start: i32,
    pub wraps: u32,
    /// +0xec: the root at the last sample (model space).
    pub last: Vec3,
}

/// One tick of FUN_1403c8520 for the motion of the record that started at
/// `start`: the root's change (model space) since the last tick. `root`
/// samples the root position at a motion frame.
pub fn advance(
    clock: &mut Option<Clock>,
    start: i32,
    at: Shown,
    root: impl Fn(f32) -> Vec3,
) -> Vec3 {
    let now = root(at.frame);
    let change = match clock {
        // FUN_1403c73c0 on a motion start: +0xec zeroed first.
        Some(c) if c.start == start => {
            if at.wraps > c.wraps {
                // FUN_1403c6740 at the end: to the end, then from the
                // return frame.
                (root(at.end) - c.last) + (now - root(at.ret))
            } else {
                now - c.last
            }
        }
        _ => now,
    };
    *clock = Some(Clock {
        start,
        wraps: at.wraps,
        last: now,
    });
    change
}

/// A model-space root vector turned into the y-down world by an event
/// object's turn (the scene rotation `cutscene::frame::scene_rotation` the
/// model is drawn with; the y-down world is `(x, -y, -z)` of the scene).
pub fn to_world(rotation: Quat, v: Vec3) -> [f32; 3] {
    let s = rotation * v;
    [s.x, -s.y, -s.z]
}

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

#[cfg(test)]
mod tests {
    use super::*;

    /// A run of 700 units along the model's +z over frames 0..70, held after.
    fn run(frame: f32) -> Vec3 {
        Vec3::new(0., 0., -700. + 10. * frame.min(70.))
    }

    #[test]
    fn the_first_tick_moves_by_the_whole_root_then_by_its_change() {
        let mut clock = None;
        let window = (0., 100., 30., 100.);
        let first = advance(&mut clock, 50, shown(0., 0., window), run);
        assert_eq!(first, Vec3::new(0., 0., -700.));
        let next = advance(&mut clock, 50, shown(0., 0.5, window), run);
        assert_eq!(next, Vec3::new(0., 0., 5.));
        // Summed over the run the object ends where the root's last frame
        // puts it.
        let mut sum = first + next;
        for i in 2..=200 {
            sum += advance(&mut clock, 50, shown(0., i as f32 * 0.5, window), run);
        }
        assert_eq!(sum, run(100.));
        // A new record starts again from the whole root.
        assert_eq!(
            advance(&mut clock, 150, shown(0., 0., window), run),
            Vec3::new(0., 0., -700.)
        );
    }

    #[test]
    fn a_wrap_takes_the_change_to_the_end_and_from_the_return_frame() {
        // A walk of 10 a frame, end 40 returning to 0: every loop adds 400.
        let walk = |f: f32| Vec3::new(0., 0., 10. * f);
        let window = (0., 40., 30., 0.);
        let mut clock = None;
        let mut sum = advance(&mut clock, 0, shown(0., 0., window), walk);
        for i in 1..=200 {
            sum += advance(&mut clock, 0, shown(0., i as f32 * 0.5, window), walk);
        }
        // 100 frames walked: 1000 units.
        assert!((sum.z - 1000.).abs() < 1e-3, "{sum}");
        assert_eq!(shown(0., 100., window).wraps, 2);
    }

    #[test]
    fn a_turned_object_carries_its_root_where_the_model_is_drawn() {
        // A yaw of 90 degrees (scene rot_y(-270°)): the model's +z, drawn in
        // the scene, and the y-down world agree.
        let r = crate::cutscene::frame::scene_rotation([0., 90., 0.]);
        let v = Vec3::new(0., 30., 100.);
        let w = to_world(r, v);
        let drawn = r * v;
        assert_eq!(crate::cutscene::frame::scene_point(w), drawn);
        // The exe's facing for a = 90° is (sin a, 0, cos a) = (1, 0, 0).
        assert!((w[0] - 100.).abs() < 1e-3 && w[2].abs() < 1e-3, "{w:?}");
        // Up in the model is up (negative y) in the y-down world.
        assert!((w[1] + 30.).abs() < 1e-3);
    }
}

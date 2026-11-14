//! Whether an event actor goes through the map collision, from the PC
//! executable (Steam build 15194255):
//!
//! - SeqPlayAnimation (0x2C, FUN_1402d2160) makes the actor's object only
//!   while it has none, through FUN_1403df930 with bit 30 of the id: the
//!   event object (FUN_140419230) starts with entity +0x120 |= 0x40000003,
//!   so without map collision and without foot IK.
//! - SeqActorLeave (0x1A) and a cache clear (0x40) end the object; the next
//!   animation makes a new one, which starts without map collision again.
//! - 0x0C SeqBgcol (FUN_1402d09a0) clears +0x120 bit 0 (on) or sets it.
//! - FUN_1403ba940: the object collides with the map while it has a body
//!   (+0x9b8 bit 0, its first object-collision entry of kind 0 or 4,
//!   FUN_1403b3200), bit 0 is clear and it rides no other object
//!   (FUN_1403da520: an AttachEffect parent).
use crate::Timeline;
use data::event_script::Command;

/// The frame actor `id`'s object was made, as seen at event `frame`: its
/// first animation, or the first animation after a leave or cache clear.
/// None while the actor has had no animation yet.
pub fn spawned_at(timeline: &Timeline, id: i16, frame: f32) -> Option<i32> {
    let track = timeline.actors.iter().find(|a| a.id == id)?;
    let mut spawn: Option<i32> = None;
    let mut previous: Option<i32> = None;
    for animation in &track.animations {
        if animation.start as f32 > frame {
            break;
        }
        let start = animation.start;
        spawn = match previous {
            None => Some(start),
            // The object went away between the two animations.
            Some(p)
                if track.leaves.iter().any(|&l| l > p && l <= start)
                    || timeline.motion.cleared(p, start as f32) =>
            {
                Some(start)
            }
            Some(_) => spawn,
        };
        previous = Some(start);
    }
    spawn
}

/// The latest 0x0C of actor `id` at `frame` since its object was made
/// (records of one frame in script order); off without one.
pub fn switched_on(commands: &[Command], timeline: &Timeline, id: i16, frame: f32) -> bool {
    let Some(spawn) = spawned_at(timeline, id, frame) else {
        return false;
    };
    let mut on = false;
    for command in commands {
        if let Command::MapCollision {
            frame: at,
            actor,
            on: o,
        } = *command
            && actor == id
            && i32::from(at) >= spawn
            && f32::from(at) <= frame
        {
            on = o;
        }
    }
    on
}

/// Whether the actor rides another at `frame` (AttachEffect type 1); such an
/// object never meets the map (FUN_1403da520 in FUN_1403ba940).
pub fn attached(timeline: &Timeline, id: i16, frame: f32) -> bool {
    timeline
        .attachments
        .iter()
        .any(|a| a.child == id && a.frame as f32 <= frame)
}

//! An event actor's shadow at an event frame, from the PC executable
//! (Steam build 15194255):
//!
//! - 0x0B SeqKage (FUN_1402d0f50): off sets entity +0x124 bit 9; on goes
//!   through FUN_1403cd820, which draws the shadow only for the object's
//!   shadow type (objentry +0x56, entity +0xb90) 1..=3 and leaves bit 9 set
//!   for 0 and 4..=6. The object's spawn (FUN_1403b3200) runs the same
//!   FUN_1403cd820, so an actor starts with its type's state.
//! - 0x37 ShadowAlpha (FUN_1402d15d0 / FUN_1402d18e0): entity +0xb8c ramps
//!   linearly from the record's first byte to its second over `frames × 2`
//!   ticks (FUN_14015ef30, 0 ticks taken as 1). It starts at 64.0
//!   (FUN_1403b3200).
//! - 0x0C SeqBgcol (FUN_1402d09a0): entity +0x120 bit 0, set by the event's
//!   spawn. With it clear the shadow fades with the actor's height over its
//!   ground (FUN_1403ba940 in FUN_1403cc3d0).

use data::event_script::Command;

/// Event frames (30 a second) to object ticks (DAT_1405b18ec).
const TICKS_PER_FRAME: f32 = 2.;
/// Entity +0xb8c at spawn (FUN_1403b3200).
pub const SPAWN_ALPHA: f32 = 64.;

/// Whether a shadow type draws the shadow (FUN_1403cd820).
pub fn type_draws(kind: u8) -> bool {
    (1..=3).contains(&kind)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ShadowState {
    /// Not hidden by +0x124 bit 9.
    pub on: bool,
    /// +0xb8c (the shadow's alpha byte before the fades; 0x80 = black).
    pub alpha: f32,
    /// The actor goes through map collision (+0x120 bit 0 clear).
    pub map_collision: bool,
}

/// Actor `actor`'s shadow at event frame `frame`, for its object's shadow
/// type `kind`, from the script's records in order.
pub fn state(commands: &[Command], actor: i16, kind: u8, frame: f32) -> ShadowState {
    let mut out = ShadowState {
        on: type_draws(kind),
        alpha: SPAWN_ALPHA,
        map_collision: false,
    };
    for command in commands {
        match *command {
            Command::Shadow {
                frame: at,
                actor: a,
                on,
            } if a == actor && f32::from(at) <= frame => out.on = on && type_draws(kind),
            Command::MapCollision {
                frame: at,
                actor: a,
                on,
            } if a == actor && f32::from(at) <= frame => out.map_collision = on,
            Command::ShadowAlpha {
                frame: at,
                actor: a,
                from,
                to,
                frames,
            } if a == actor && f32::from(at) <= frame => {
                let ticks = f32::from(frames) * TICKS_PER_FRAME;
                let ticks = if ticks == 0. { 1. } else { ticks };
                let (from, to) = (f32::from(from), f32::from(to));
                let done = (frame - f32::from(at)) * TICKS_PER_FRAME;
                out.alpha = if done >= ticks.abs() {
                    to
                } else {
                    from + (to - from) * done / ticks
                };
            }
            _ => {}
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_shadow_follows_seqkage_only_for_a_type_that_draws() {
        let script = [
            Command::Shadow {
                frame: 10,
                actor: 1,
                on: false,
            },
            Command::Shadow {
                frame: 20,
                actor: 1,
                on: true,
            },
            Command::Shadow {
                frame: 0,
                actor: 2,
                on: false,
            },
        ];
        assert!(state(&script, 1, 2, 5.).on);
        assert!(!state(&script, 1, 2, 10.).on);
        assert!(state(&script, 1, 2, 25.).on);
        // Type 0 and 4..=6 stay off even when switched on.
        assert!(!state(&script, 1, 0, 25.).on);
        assert!(!state(&script, 1, 5, 25.).on);
    }

    #[test]
    fn shadow_alpha_ramps_over_twice_its_frames_in_ticks() {
        let script = [Command::ShadowAlpha {
            frame: 100,
            actor: 3,
            from: 128,
            to: 5,
            frames: 20,
        }];
        assert_eq!(state(&script, 3, 1, 99.).alpha, SPAWN_ALPHA);
        assert_eq!(state(&script, 3, 1, 100.).alpha, 128.);
        assert!((state(&script, 3, 1, 110.).alpha - 66.5).abs() < 1e-4);
        assert_eq!(state(&script, 3, 1, 125.).alpha, 5.);
        let instant = [Command::ShadowAlpha {
            frame: 0,
            actor: 3,
            from: 0,
            to: 64,
            frames: 0,
        }];
        assert_eq!(state(&instant, 3, 1, 1.).alpha, 64.);
    }

    #[test]
    fn map_collision_starts_off_for_an_event_actor() {
        let script = [Command::MapCollision {
            frame: 30,
            actor: 1,
            on: true,
        }];
        assert!(!state(&script, 1, 1, 0.).map_collision);
        assert!(state(&script, 1, 1, 30.).map_collision);
    }
}

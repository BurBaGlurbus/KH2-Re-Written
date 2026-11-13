//! King Mickey's turn after Sora falls (YS::MICKEY, vtable 0x1407523b8).
//! Translated from the executable (Steam build 15194255).
//!
//! Sora's game-over task (FUN_1403fc7a0, mode 0) rolls for Mickey when the
//! running mission's record (DAT_142a0ff68 + 8, u16 +4) has bit 9 and no
//! friend can still act: the chance is `max(base ^ appearances, least)` with
//! SSTM +0xd8 and +0xdc (DAT_142ae5760) and the appearances counted at
//! save+0x3db0 (DAT_1409ad660, 999 at most). Mickey's object is member slot
//! 10 of `memt` (FUN_1403e2e40 + 0x24). FUN_1404158c0 makes him beside Sora,
//! who lies in Mickey's motion slot 0xfc, and hands him the controls
//! (FUN_1403bd2e0).
//!
//! He plays as any player object; what is his own (FUN_140414eb0,
//! FUN_140415500) is the light: his deck's record 1 offers command 0x1c7
//! while his light (record +0x1b0 points, +0x1b1 lights, +0x1b2 = 3 most)
//! is short of full, and 0x1c8 on Sora once it is full. 0x1c7 plays motion
//! 0xc1 for 120 frames, a point every SSTM +0xd4 frames of it; 0x1c8 plays
//! motion 0xc0 and revives Sora (FUN_1403dd510).

pub mod messages;

/// Bit 9 of the mission record's flags (FUN_1403a3bd0).
pub const MISSION_FLAG: u16 = 0x200;
/// The `memt` member slot of Mickey's object.
pub const MEMBER_SLOT: usize = 10;
/// The save's appearance counters (DAT_1409ad660 / DAT_1409ad662; the
/// second is the "MICKEY APPEAR" debug readout's).
pub const SAVE_APPEARANCES: usize = 0x3db0;
pub const SAVE_APPEAR_READOUT: usize = 0x3db2;
pub const APPEARANCES_MAX: u16 = 999;
/// Sora's motion in Mickey's set while Mickey plays (FUN_1403c6cc0).
pub const SORA_DOWN_SLOT: i32 = 0xfc;
/// FUN_1404158c0: Mickey stands round Sora, 200 out (DAT_140585efc).
pub const ARRIVE_RADIUS: f32 = 200.;
/// The commands FUN_140415500 takes before the player's own handler.
pub mod command {
    /// Plays motion 0xc2, then queues slot 4. The press stores the cost (18,
    /// obj+0xd58); the motion's frame-40 trigger spends it and fires the orb
    /// (`crate::pearl`).
    pub const PEARL: u16 = 0x1c4;
    /// Gathers light: motion 0xc1 for 120 frames.
    pub const LIGHT: u16 = 0x1c7;
    /// On Sora with a full light: motion 0xc0 and his revive.
    pub const REVIVE: u16 = 0x1c8;
    /// Its hold (chain 0x1c7): 30 more frames of light.
    pub const LIGHT_HOLD: u16 = 0x1c9;
    /// Mickey's own fall (FUN_1404150e0).
    pub const FALL: u16 = 0x22a;
}
/// Mickey's deck: FUN_1404060e0 mode 1 hands FUN_1403b19b0 the three rows
/// of DAT_1405cc458, (command, selector): 0x1c6 on selector 1 (taken, it
/// sets the deck's flag 2 in FUN_1403b1590, as logical bit 8, the jump,
/// does), Pearl on 3 (Square) and Attack on 4 (Cross).
pub const DECK: [(u16, u16); 3] = [(0x1c6, 1), (command::PEARL, 3), (1, 4)];
/// The face bit of selector 3 (Square) in the room's list-deck buttons.
pub const PEARL_FACE_BIT: u8 = 1 << 2;

/// The motions FUN_140415500 and FUN_140414eb0 start.
pub mod motion {
    pub const PEARL: i32 = 0xc2;
    pub const PEARL_NEXT: i32 = 4;
    pub const LIGHT: i32 = 0xc1;
    pub const REVIVE: i32 = 0xc0;
    /// What the light motion gives way to when its time runs out.
    pub const LIGHT_DONE: i32 = 5;
}
/// FUN_140415500: 0x1c7's light time (0x42f00000) and 0x1c9's (0x41f00000).
const LIGHT_FRAMES: f32 = 120.;
const HOLD_FRAMES: f32 = 30.;
/// FUN_140414eb0: once the light is full, effects 10..0x15 play on Mickey.
pub const FULL_EFFECTS: std::ops::Range<u16> = 10..0x16;

const UNIT: f32 = 1.0 / 4_294_967_296.0;

/// FUN_1403fc7a0 mode 0: whether Mickey comes for this fall. `roll` is one
/// step of the engine generator (DAT_140783ca0).
pub fn comes(
    mission_flags: Option<u16>,
    friend_standing: bool,
    appearances: u16,
    base: f32,
    least: f32,
    roll: u32,
) -> bool {
    if !mission_flags.is_some_and(|f| f & MISSION_FLAG != 0) || friend_standing {
        return false;
    }
    let p = base.powf(appearances as f32).max(least);
    (roll as f32 * UNIT) < p
}

/// FUN_140415670 / FUN_1404158c0: one more appearance (999 at most).
pub fn counted(appearances: u16) -> u16 {
    if appearances < APPEARANCES_MAX {
        appearances + 1
    } else {
        appearances
    }
}

/// Mickey's light (his record +0x1b0..+0x1b2; FUN_1403c0ad0 adds to it).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Light {
    pub points: u8,
    pub lights: u8,
    pub max: u8,
}

impl Default for Light {
    /// FUN_140415670: no light, three at most.
    fn default() -> Self {
        Light {
            points: 0,
            lights: 0,
            max: 3,
        }
    }
}

impl Light {
    /// FUN_1403c0ad0: `n` points; 100 make a light, held at 100 once full.
    pub fn add(&mut self, n: i32) {
        let mut v = i32::from(self.points) + n;
        if n < 0 {
            if v < 0 {
                if self.lights != 0 {
                    self.lights -= 1;
                    self.points = (v + 100) as u8;
                } else {
                    self.points = 0;
                }
                return;
            }
        } else if v > 99 {
            loop {
                if self.lights >= self.max {
                    self.points = 100;
                    return;
                }
                self.lights += 1;
                if self.lights >= self.max {
                    self.points = 100;
                    return;
                }
                v -= 100;
                if v <= 99 {
                    break;
                }
            }
        }
        self.points = v as u8;
    }

    pub fn full(&self) -> bool {
        self.lights >= self.max
    }
}

/// What a frame of Mickey's turn asks of the host.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Requests {
    /// A motion to start on Mickey (slot) and one to queue after it.
    pub motion: Option<i32>,
    pub then: Option<i32>,
    /// The light just became full: effects 10..0x15 and messages
    /// 0xbbc3 / 0xbbc4 (FUN_14042af30 / FUN_14042aec0).
    pub lit: bool,
    /// Sora is revived (FUN_1403dd510).
    pub revive: bool,
}

/// Mickey's own state (obj+0xe08, +0xe0c, +0xe10 and his light).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Turn {
    pub light: Light,
    /// +0xe08: light frames left.
    pub gathering: f32,
    /// +0xe0c: frames to the next point.
    pub next_point: f32,
    /// +0xe10: the full light's effects have played.
    pub lit: bool,
}

impl Turn {
    /// FUN_140414eb0's offer on his deck's record 1.
    pub fn command(&self) -> u16 {
        if self.light.full() {
            command::REVIVE
        } else {
            command::LIGHT
        }
    }

    /// FUN_140414eb0: one frame. `in_motion` is FUN_1403c7e70 (a motion of
    /// his runs), `point_frames` SSTM +0xd4.
    pub fn tick(&mut self, in_motion: bool, point_frames: f32) -> Requests {
        let mut out = Requests::default();
        if self.gathering > 0. {
            if in_motion {
                self.next_point -= 1.;
                if self.next_point <= 0. {
                    self.light.add(1);
                    self.next_point += point_frames;
                }
            }
            self.gathering -= 1.;
            if self.gathering <= 0. {
                self.gathering = 0.;
                out.motion = Some(motion::LIGHT_DONE);
            }
        }
        if self.light.full() && !self.lit {
            self.lit = true;
            out.lit = true;
        }
        out
    }

    /// FUN_140415500: a command Mickey takes; `None` for one his handler
    /// leaves to the player's (FUN_1403a8b10).
    pub fn press(&mut self, command: u16) -> Option<Requests> {
        let mut out = Requests::default();
        match command {
            command::PEARL => {
                out.motion = Some(motion::PEARL);
                out.then = Some(motion::PEARL_NEXT);
            }
            command::LIGHT => {
                // [I] The room's hold takes 0x1c7 again each frame Triangle
                // is held; the running light motion is not started over.
                if self.gathering <= 0. {
                    out.motion = Some(motion::LIGHT);
                }
                self.gathering = LIGHT_FRAMES;
            }
            command::REVIVE => {
                out.motion = Some(motion::REVIVE);
                out.revive = true;
            }
            command::LIGHT_HOLD => self.gathering = HOLD_FRAMES,
            _ => return None,
        }
        Some(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mickey_comes_only_where_the_mission_allows_and_no_friend_stands() {
        let half = u32::MAX / 2;
        assert!(comes(Some(0x200), false, 0, 1., 0.1, half));
        assert!(!comes(Some(0x002), false, 0, 1., 0.1, half));
        assert!(!comes(None, false, 0, 1., 0.1, 0));
        assert!(!comes(Some(0x200), true, 0, 1., 0.1, 0));
    }

    #[test]
    fn the_chance_falls_with_each_appearance_to_its_least() {
        // base 0.5: 1, 0.5, 0.25, then the least 0.2.
        let at = |n: u16, roll: f32| {
            comes(
                Some(0x200),
                false,
                n,
                0.5,
                0.2,
                (f64::from(roll) * 4_294_967_296.0) as u32,
            )
        };
        assert!(at(0, 0.9));
        assert!(at(1, 0.45) && !at(1, 0.55));
        assert!(!at(3, 0.21) && at(5, 0.19));
        assert_eq!(counted(998), 999);
        assert_eq!(counted(999), 999);
    }

    #[test]
    fn a_hundred_points_make_a_light_and_three_fill_it() {
        let mut l = Light::default();
        l.add(99);
        assert_eq!((l.lights, l.points), (0, 99));
        l.add(1);
        assert_eq!((l.lights, l.points), (1, 0));
        l.add(250);
        assert_eq!((l.lights, l.points), (3, 100));
        assert!(l.full());
        l.add(-150);
        assert_eq!((l.lights, l.points), (2, 50));
    }

    #[test]
    fn gathering_light_adds_a_point_a_frame_at_most_then_offers_the_revive() {
        let mut t = Turn::default();
        assert_eq!(t.command(), command::LIGHT);
        let r = t.press(command::LIGHT).unwrap();
        assert_eq!(r.motion, Some(motion::LIGHT));
        let mut done = None;
        for k in 0..120 {
            if t.tick(true, 1.).motion.is_some() {
                done = Some(k);
            }
        }
        assert_eq!((t.light.lights, t.light.points), (1, 20));
        assert_eq!(done, Some(119));
        // A point at most a frame, however short SSTM +0xd4 is.
        t.press(command::LIGHT);
        for _ in 0..120 {
            t.tick(true, 0.25);
        }
        assert_eq!((t.light.lights, t.light.points), (2, 40));
        t.press(command::LIGHT);
        let lit = (0..120).filter(|_| t.tick(true, 1.).lit).count();
        assert_eq!(lit, 1);
        assert_eq!(t.command(), command::REVIVE);
        let r = t.press(command::REVIVE).unwrap();
        assert!(r.revive);
        assert_eq!(r.motion, Some(motion::REVIVE));
    }
}

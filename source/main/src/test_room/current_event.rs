//! FUN_1403ac220: "an event is current" (DAT_142a11478 != 0), which the
//! scripts' `event_is_exec` (1:34, FUN_140430630), King Mickey's update and
//! his messages read.
//!
//! One slot holds the current event. FUN_1403ad2d0 (and FUN_1403ac350,
//! which does the same inline) ends the one there and puts the new one in;
//! FUN_1403ac0e0, FUN_1403abe70 and the event task's own end (FUN_1403ac000,
//! once FUN_1403ac750 says it has played) clear it. The makers, each a camera
//! event (FUN_1403abdc0) of its own kind:
//!
//! - FUN_1403db2f0, an object's event (kind 0xb): King Mickey's "00" and
//!   "10", a big chest's opening.
//! - FUN_1403fb000, a mission's overlay: its start event (FUN_1403a3fd0,
//!   mission +0x68), the dead boss's (FUN_1403a41e0, +0x98), the clear's
//!   (FUN_1403a35c0 state 3, +0xc8) and the failure's (FUN_1403a3800,
//!   +0xf8). It makes none when the mission has no such event.
//! - FUN_1403fc7a0, the game over (kind 0xf): the battle file's first
//!   camera (FUN_1403f4b10(0), `re_gameover-0a`) on the fallen object, when
//!   the game over is given one (Sora's fall, FUN_1403fcd20).
//! - FUN_1403d8cf0, a limit's camera (kind 0xb): trap 2:50
//!   (FUN_140432f00) names a type-22 entry of the limit's file.
//! - FUN_1403ac350, an area entry's event (FUN_1403f60d0 / FUN_1403f6280):
//!   the story events, which the room plays in the event player, not in the
//!   field.
//!
//! [Not built] A script's own object camera (1:157 / 1:164 / 1:219) counts
//! only in its own script world (`World::camera_event`), not for the other
//! scripts; the mission's failure overlay is not read.
use super::*;

/// The current events the room keeps apart from the objects that run them.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Holds {
    /// The game over's death event plays (`game_over::Rt::event_running`).
    pub game_over: bool,
    /// A limit's camera: the ticks left to its EndFrame.
    pub limit_camera: Option<f32>,
    /// What [`is_current`] said at the last tick (for the log).
    was: bool,
}

/// Once a tick (after Sora's): the limit camera's time runs, and a change
/// of the current event is logged with the makers that hold it.
pub fn tick(game: &mut Game) {
    game.current_event.tick();
    let now = is_current(game);
    if now != game.current_event.was {
        game.current_event.was = now;
        let tick = game.tick;
        let mission = game
            .mission
            .as_ref()
            .is_some_and(boss::Mission::overlay_running);
        let h = game.current_event;
        let mickey = game
            .mickey_event
            .as_ref()
            .is_some_and(|(o, _)| o.is_running());
        let chest = game.chest_camera.is_some();
        game.event(
            serde_json::json!({"event":"current_event","tick":tick,"on":now,
            "mickey":mickey,"chest":chest,"mission":mission,"game_over":h.game_over,
            "limit_camera":h.limit_camera}),
        );
    }
}

impl Holds {
    /// A limit camera of `ticks` starts; it takes the slot from any before.
    pub fn start_limit_camera(&mut self, ticks: f32) {
        self.limit_camera = (ticks > 0.).then_some(ticks);
    }

    /// One tick of the limit camera's time.
    pub fn tick(&mut self) {
        if let Some(left) = self.limit_camera.as_mut() {
            *left -= 1.;
            if *left <= 0. {
                self.limit_camera = None;
            }
        }
    }

    fn any(&self) -> bool {
        self.game_over || self.limit_camera.is_some()
    }
}

/// FUN_1403ac220 for the room.
pub fn is_current(game: &Game) -> bool {
    game.mickey_event
        .as_ref()
        .is_some_and(|(o, _)| o.is_running())
        || game.chest_camera.is_some()
        || game
            .mission
            .as_ref()
            .is_some_and(boss::Mission::overlay_running)
        || game.current_event.any()
}

/// The ticks a camera event runs: its EndFrame (event frames, 30 a second)
/// at the room's tick rate.
pub fn camera_ticks(script: &[u8]) -> Option<f32> {
    let commands = data::event_script::read(script).ok()?;
    let end = commands.iter().find_map(|c| match c {
        data::event_script::Command::EndFrame { frame, .. } => Some(*frame),
        _ => None,
    })?;
    (end > 0).then(|| f32::from(end) * crate::cutscene::TICK_HZ as f32 / crate::cutscene::EVENT_FPS)
}

/// Trap 2:50's camera (`limit_camera_start`: its name's four characters
/// packed in `word`) among the limit file's type-22 entries (FUN_1403d8cf0
/// -> FUN_1403a6480(file, 0x16, name)).
pub fn limit_camera(cameras: &[([u8; 4], Vec<u8>)], word: u32) -> Option<f32> {
    let name = word.to_le_bytes();
    let (_, script) = cameras.iter().find(|(n, _)| *n == name)?;
    camera_ticks(script)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_limit_camera_holds_for_its_ticks_and_a_new_one_takes_the_slot() {
        let mut h = Holds::default();
        assert!(!h.any());
        h.start_limit_camera(2.);
        assert!(h.any());
        h.tick();
        assert!(h.any());
        h.tick();
        assert!(!h.any());
        h.start_limit_camera(5.);
        h.start_limit_camera(1.);
        h.tick();
        assert_eq!(h.limit_camera, None);
        h.game_over = true;
        assert!(h.any());
    }

    #[test]
    fn an_unknown_limit_camera_makes_no_event() {
        assert_eq!(
            limit_camera(&[(*b"cm00", Vec::new())], u32::from_le_bytes(*b"cm01")),
            None
        );
        assert_eq!(
            limit_camera(&[(*b"cm00", Vec::new())], u32::from_le_bytes(*b"cm00")),
            None
        );
    }
}

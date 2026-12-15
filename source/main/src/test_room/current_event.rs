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
//!   (FUN_140432f00) names a type-22 entry of the limit's file. Its base is
//!   Sora's (FUN_1403ad270): the limits' events are camera type 0, so
//!   FUN_140406bc0 gets state 2 and FUN_140406a90 copies his +0x808 matrix
//!   once and stops (state 0): the base stays where the camera started and
//!   does not follow him. +0x808 (FUN_1403cca30) is his matrix (+0x40) less
//!   his motion's root (FUN_1403c7b20: the root's place, none while the
//!   motion blends in), the frame his model is drawn from.
//! - FUN_1403ac350, an area entry's event (FUN_1403f60d0 / FUN_1403f6280):
//!   the story events, which the room plays in the event player, not in the
//!   field.
//!
//! A summon's own object camera (1:157, object_camera.rs) is current for
//! the room while it plays. Any other script's object camera (1:157 /
//! 1:164 / 1:219, `World::camera_event`) counts for every script, gathered
//! once a tick ([`Holds::script_camera`]); a script that starts one sees it
//! at once, the others from the next tick.
use super::room_state::Game;
use super::{boss, summon};
use bevy::prelude::*;

/// The current events the room keeps apart from the objects that run them.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Holds {
    /// The game over's death event plays (`game_over::Rt::event_running`).
    pub game_over: bool,
    /// A limit's camera plays (`Game::limit_event`).
    pub limit_camera: bool,
    /// A script's object camera (1:157 / 1:164 / 1:219) is the current
    /// event: DAT_142a11478 is one slot for the whole game, so the other
    /// scripts see it too. Gathered from every script world each tick.
    pub script_camera: bool,
    /// What [`is_current`] said at the last tick (for the log).
    was: bool,
    /// Whether a talk ran at the last tick.
    was_talking: bool,
}

/// Once a tick (after Sora's): the limit camera's time runs, and a change
/// of the current event is logged with the makers that hold it.
pub fn tick(game: &mut Game) {
    limit_camera_tick(game);
    let now = is_current(game);
    // The engine's own control-off setters (DAT_142a171e8, FUN_1403bf2c0 /
    // FUN_1403bf2e0): an event's start (FUN_1403ad2d0) turns bits 0 and 1
    // off and its end (FUN_1403acde0) back on; a talk's start
    // (FUN_140401410) turns bit 0 off and its end (FUN_140400da0) back on
    // unless an event is current (FUN_1403ac220). The end skips it when a
    // script set the record's bit 5 (`event_continue_control_off`, 4:56;
    // Luxord turns bit 0 back on himself). [U] The record's +2 bit 3 is
    // taken as clear.
    if now != game.current_event.was {
        let keep = enemy::world::take_continue_control_off() && !now;
        if !keep {
            enemy::world::set_control_off(0, now);
            enemy::world::set_control_off(1, now);
        }
    }
    let talking = game.talking;
    if talking != game.current_event.was_talking {
        game.current_event.was_talking = talking;
        if talking || !now {
            enemy::world::set_control_off(0, talking);
        }
        let tick = game.tick;
        game.event(serde_json::json!({"event":"control_off","tick":tick,
            "cause":"talk","off":talking,"bit0":enemy::world::control_off_test(0)}));
    }
    if now != game.current_event.was {
        game.current_event.was = now;
        let tick = game.tick;
        let mission = game
            .mission
            .as_ref()
            .is_some_and(boss::Mission::overlay_running);
        let h = game.current_event;
        let mickey = game
            .mickey_state
            .mickey_event
            .as_ref()
            .is_some_and(|(o, _)| o.is_running());
        let chest = game.screen_state.chest_camera.is_some();
        game.event(
            serde_json::json!({"event":"current_event","tick":tick,"on":now,
            "mickey":mickey,"chest":chest,"mission":mission,"game_over":h.game_over,
            "limit_camera":h.limit_camera,"script_camera":h.script_camera}),
        );
    }
}

impl Holds {
    fn any(&self) -> bool {
        self.game_over || self.limit_camera || self.script_camera
    }
}

/// FUN_1403d8cf0's event: camera `name` of the limit's file becomes the
/// current event (FUN_1403ad2d0 ends the one running), based on `place`
/// turned by `yaw` (Sora's +0x808, taken once). Whether one started.
/// [I] +0x808's frame stands a half turn from the frame a type-2 event's
/// base (+0x40) gives the scene yaw, as the big chest's event was fitted
/// (chest.rs): Twin Howl's first shot then shows Sora's legs from the front,
/// as footage of the game does.
pub fn start_limit_camera(
    game: &mut Game,
    cameras: &[([u8; 4], Vec<u8>)],
    name: [u8; 4],
    yaw: f32,
    place: Vec3,
) -> bool {
    game.limits.limit_event = cameras
        .iter()
        .find(|(n, _)| *n == name)
        .and_then(|(_, script)| boss::Overlay::at(script, yaw + std::f32::consts::PI, place));
    game.screen_state.limit_camera = None;
    game.current_event.limit_camera = game.limits.limit_event.is_some();
    game.current_event.limit_camera
}

/// One frame of the limit's camera event: its frame advances at the event
/// rate (30 a second) times the game speed and its camera takes the view
/// (`camera_control`) until its EndFrame. Op 0x31's mode 0 (FUN_1402d26f0
/// sets DAT_140b64fa0; FUN_1402cc0b0 then ends the event with
/// FUN_140177f20(1)): on the tick it ends, `limit_camera` holds the
/// event's last view ([`boss::Overlay::hand_over`]) with no event left, and
/// the follow camera's update takes it as its current view
/// (`room_simulate::camera_tick`, FUN_140166100); without one the field
/// camera takes over where it is.
/// Op 0x3C (an effect sequence) does nothing here, as in the game: the
/// limit's camera request (FUN_1403d8cf0 -> FUN_1403abdc0) leaves the
/// record's effect container (+0x10) empty, and FUN_1402dac90 starts
/// nothing without one.
fn limit_camera_tick(game: &mut Game) {
    let step =
        crate::cutscene::EVENT_FPS / crate::cutscene::TICK_HZ as f32 * game.battle_rules.game_speed;
    let tick = game.tick;
    let Some(o) = game.limits.limit_event.as_mut() else {
        game.screen_state.limit_camera = None;
        game.current_event.limit_camera = false;
        return;
    };
    let view = o.step(step);
    let running = o.is_running();
    let focus = o.focus_depth();
    game.screen_state.limit_camera = view;
    if !running {
        game.screen_state.limit_camera = o.hand_over();
        game.limits.limit_event = None;
        game.current_event.limit_camera = false;
        game.event(serde_json::json!({"event":"limit_camera_end","tick":tick}));
    } else if tick.is_multiple_of(30)
        && let Some(v) = view
    {
        game.event(serde_json::json!({"event":"limit_camera","tick":tick,
            "eye":v.eye.to_array(),"target":v.target.to_array(),"fov":v.fov,"focus":focus,
            "collision":v.collision,"spheres":v.spheres}));
    }
}

/// FUN_1403ac220 for the room.
pub fn is_current(game: &Game) -> bool {
    game.mickey_state
        .mickey_event
        .as_ref()
        .is_some_and(|(o, _)| o.is_running())
        || game.screen_state.chest_camera.is_some()
        || game
            .mission
            .as_ref()
            .is_some_and(boss::Mission::overlay_running)
        || game.current_event.any()
        || summon::camera_running(game)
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

//! [Test] The world players' unattended run: `KH2RW_WORLD_PLAYER_TOUR=
//! <world>,<area>` with `--autoplay` warps to that place at [`WARP`] and from
//! [`START`] presses a fixed pad script for the body the place gives Sora
//! (lion Sora's dash in the Pride Lands), logging the controller every few
//! ticks as `world_player` events. Captures go by `--capture-at`.
use super::room_area::AreaRes;
use super::room_state::Game;
use super::{debug_menu, drive_room, rival};
use std::sync::OnceLock;

pub const WARP: u64 = 60;
/// The place's load and fade are over by then.
pub const START: u64 = 600;
const LOG_EVERY: u64 = 4;

fn place() -> Option<(u8, u8)> {
    static PLACE: OnceLock<Option<(u8, u8)>> = OnceLock::new();
    *PLACE.get_or_init(|| {
        let v = visual::env::var("KH2RW_WORLD_PLAYER_TOUR").map(str::to_owned)?;
        let mut it = v.split(',').map(|s| s.trim().parse::<u8>());
        Some((it.next()?.ok()?, it.next()?.ok()?))
    })
}

/// The pad of tick `t` after [`START`] for the lion: a dash with a sharp
/// turn, the release and stop, then a dash jump.
fn lion_pad(t: u64) -> rival::RivalPad {
    let forward = [0., 1.];
    let right = [1., 0.];
    let (direction, guard, held, jump) = match t {
        0 => (forward, true, true, false),
        1..=29 => (forward, false, true, false),
        30..=45 => (right, false, true, false),
        46..=59 => (right, false, true, false),
        60..=119 => (right, false, false, false),
        120..=199 => ([0.; 2], false, false, false),
        200 => (forward, true, true, false),
        201..=214 => (forward, false, true, false),
        215 => (forward, false, true, true),
        216..=299 => (forward, false, true, false),
        _ => ([0.; 2], false, false, false),
    };
    rival::RivalPad {
        direction,
        guard,
        guard_held: held,
        jump,
        jump_held: jump,
        ..Default::default()
    }
}

/// Atlantica's merman: forward, forward and up, straight down, still.
fn merman_pad(t: u64) -> (rival::RivalPad, f32) {
    let (direction, vertical) = match t {
        0..=59 => ([0., 1.], 0.),
        60..=119 => ([0., 1.], 1.),
        120..=179 => ([0.; 2], -1.),
        _ => ([0.; 2], 0.),
    };
    (
        rival::RivalPad {
            direction,
            ..Default::default()
        },
        vertical,
    )
}

/// The scripted pad this tick, through the room's drive hook.
pub fn script(game: &Game, tick: u64) -> Option<rival::RivalPad> {
    game.unattended.autoplay.as_ref()?;
    let (world, _) = place()?;
    // From the warp on the unattended run's own presses stay out.
    if tick < WARP {
        return None;
    }
    let Some(t) = tick.checked_sub(START) else {
        return Some(rival::RivalPad::default());
    };
    Some(match world {
        11 => merman_pad(t).0,
        // Space Paranoids' cycle: straight, left, straight, right.
        17 => rival::RivalPad {
            direction: match t {
                60..=89 => [-1., 0.],
                150..=179 => [1., 0.],
                _ => [0.; 2],
            },
            ..Default::default()
        },
        _ => lion_pad(t),
    })
}

/// The merman script's vertical part this tick (the room's pad bits 29/30
/// otherwise).
pub fn vertical(game: &Game) -> Option<f32> {
    game.unattended.autoplay.as_ref()?;
    let (world, _) = place()?;
    let t = game.tick.checked_sub(START)?;
    (world == 11).then(|| merman_pad(t).1)
}

/// The warp and the log, from the debug menu's unattended block.
pub fn tick(game: &mut Game, area: Option<&mut AreaRes>) {
    let Some((world, room)) = place() else {
        return;
    };
    let tick = game.tick;
    if tick == WARP
        && let Some(area) = area
    {
        game.event(serde_json::json!({"event":"world_player_warp","tick":tick,
            "world":world,"room":room}));
        debug_menu::warp_to(area, (world, room, 0));
    }
    // [Tour setup] Space Paranoids: the rider's body, as the Light Cycle
    // missions' spawn group would make it (the room's tr02 program may not be
    // one of theirs).
    if world == 17 && tick == START - 100 {
        drive_room::set_outfit(game, Some(player::player_class::object::LIGHT_CYCLE));
    }
    // [Tour setup] The race's start: the mission script ends the start
    // motion 0x2c (not decoded); the tour plays the ride's motion 0.
    if world == 17 && tick == START {
        let Game { sora, clips, .. } = &mut *game;
        sora.player.play_motion(0, 0., clips);
    }
    if tick >= START && tick.is_multiple_of(LOG_EVERY) {
        let p = &game.sora.player;
        let class = game.drive.as_ref().map(|d| d.player_class());
        let record = serde_json::json!({"event":"world_player","tick":tick,
            "action":format!("{:?}", p.action),"motion":p.motion_id(&game.clips),
            "frame":p.frame,"end":p.clip(&game.clips).end,
            "position":p.position,"yaw":p.yaw,
            "class":class.map(|c| format!("{:?}", c.0)),"kind":class.map(|c| c.1),
            "lion_tuning":p.lion_tuning.is_some(),
            "cycle":p.cycle_tuning.is_some().then(|| serde_json::json!({
                "speed":p.cycle.speed,"crashed":p.cycle.crashed})),
            "swim":p.merman_tuning.is_some().then(|| serde_json::json!({
                "velocity":p.swim.velocity,"vertical":p.swim.vertical})),
            "dash":p.lion.map(|d| serde_json::json!({"held":d.held,"stopping":d.stopping,
                "timer":d.timer,"air":d.air,"velocity":d.velocity})),
            "dash_ability":p.abilities.has(player::lion::DASH_ABILITY)});
        game.event(record);
    }
}

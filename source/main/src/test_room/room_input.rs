//! Input: reading the pad, the party list, and the unattended autoplay
//! script's inputs and capture ticks.

use super::camp_menu::CampRes;
use super::room_state::{Game, Hud};
use super::{debug_menu, enemy_target, game_over};
use bevy::prelude::*;
use visual::{controller, input};

/// The menus over the field that are not the camp's.
#[derive(bevy::ecs::system::SystemParam)]
pub struct Overlays<'w> {
    tutorial: Option<Res<'w, super::tutorial_pause::TutorialPause>>,
    mission: Option<Res<'w, super::mission_choice::MissionChoice>>,
    settings: Option<Res<'w, crate::game_settings::GameSettings>>,
}

impl Overlays<'_> {
    fn up(&self) -> bool {
        self.tutorial.as_ref().is_some_and(|p| p.up())
            || self.mission.as_ref().is_some_and(|p| p.up())
            || self.settings.as_ref().is_some_and(|g| g.up())
    }
}

/// The exe's pad pipeline for the room (bgm-input-01 Part B): PADDATA,
/// raw word, logical bits through pad mode 1 (field) or 7 (a menu). New
/// presses queue the field actions: jump 0x100 (back button), decide 0x4,
/// guard 0x200 (Square), reaction 0x400 (Triangle), talk advance 0x40c and
/// the command menu's up/down 0x4000/0x8000.
#[allow(clippy::too_many_arguments)]
pub fn read_pad(
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    pads: Query<(&Gamepad, Option<&Name>)>,
    camp: Option<Res<CampRes>>,
    debug: Res<debug_menu::DebugMenu>,
    game_over: Option<Res<game_over::GameOverRes>>,
    controls: Res<input::Controls>,
    mut game: ResMut<Game>,
    mut targeting: ResMut<enemy_target::Targeting>,
    hud: Option<Res<Hud>>,
    overlays: Overlays,
) {
    if game.unattended.autoplay.is_some() {
        return;
    }
    // The debug menu's window takes the mouse's presses while the mouse is
    // over it; while it (or its free camera) has the keys Sora stands.
    let no_buttons = ButtonInput::<MouseButton>::default();
    let mouse = if debug.takes_mouse() {
        &no_buttons
    } else {
        &*mouse
    };
    // [Rewrite debug] With Settings' Move while the menu is open, the game
    // reads the keys the menu does not use, and only the sticks.
    let moving = debug.sora_moves();
    let menu_free;
    let keys_read: &ButtonInput<KeyCode> = if moving {
        let mut free = ButtonInput::<KeyCode>::default();
        for &k in keys.get_pressed().filter(|&&k| !debug.takes_key(k)) {
            free.press(k);
        }
        menu_free = free;
        &menu_free
    } else {
        &keys
    };
    let (mut data, _, _) = input::read_devices(keys_read, mouse, 0., &pads, &controls);
    if moving {
        data.buttons = 0;
    } else if debug.holds_sora() {
        data = controller::PadData::default();
    }
    // The field goes on under a menu for another player: this Sora stands.
    let party = super::other_players::here(&game);
    let menu = camp.is_some_and(|c| c.menu_up())
        || party && overlays.up()
        || game_over.is_some_and(|g| g.menu_up())
        || game.menu_asks.menu_held
        // A big chest's window takes the press (`camp_tick`).
        || hud.is_some_and(|h| h.treasure.event_up());
    let mode = if menu {
        controller::MODE_TITLE
    } else {
        controller::MODE_FIELD
    };
    game.input_queues.pad_data = if menu && party {
        controller::PadData::default()
    } else {
        data
    };
    game.input_queues
        .pad
        .update_raw(controller::raw(&data), mode, 1.);
    if menu || debug.holds_sora() {
        return;
    }
    // [Rewrite debug] The debug menu's button turbo: a held attack button
    // presses again every fourth tick.
    if player::debug_config::on(&player::debug_config::TURBO) && game.tick.is_multiple_of(4) {
        let held = game.input_queues.pad.held & 0x4;
        game.input_queues.pad.pressed |= held;
    }
    let p = game.input_queues.pad.pressed;
    // L1 held (logical bit 23) shows the shortcut menu: the face buttons
    // (logical bits 24-27) then pick its four slots instead of acting
    // (FUN_1403b11e0). The first slot asked for decides, and an empty one
    // leaves the press to jump (bit 8) and guard (bit 9).
    if game.input_queues.pad.held & 0x80_0000 != 0 {
        match (0..4).find(|k| p & (1 << (24 + k)) != 0) {
            Some(k) if game.sora_record.shortcuts[k] != 0 => {
                game.input_queues.shortcut_queued |= 1 << k
            }
            _ => {
                game.input_queues.jump_queued |= p & 0x100 != 0;
                game.input_queues.guard_queued |= p & 0x200 != 0;
            }
        }
        return;
    }
    game.input_queues.back_queued |= p & 0x8 != 0;
    game.input_queues.jump_queued |= p & 0x100 != 0;
    game.input_queues.attack_queued |= p & 0x4 != 0;
    game.input_queues.guard_queued |= p & 0x200 != 0;
    game.input_queues.face_queued |= (p >> 24 & 0xf) as u8;
    game.input_queues.rc_queued |= p & 0x400 != 0;
    game.input_queues.flow_queued |= p & 0x400 != 0;
    game.input_queues.advance_queued |= p & 0x40c != 0;
    game.input_queues.menu_up_queued |= p & 0x4000 != 0;
    game.input_queues.menu_down_queued |= p & 0x8000 != 0;
    // Left swaps the command decks, right opens the row's submenu
    // (FUN_1403f2470, FUN_1403b11e0; MODE_FIELD: the D-pad, or the right
    // stick in its menu role).
    game.input_queues.deck_queued |= p & 0x1_0000 != 0;
    game.input_queues.open_queued |= p & 0x1000_0000 != 0;
    game.input_queues.lock_queued |= p & 0x800 != 0;
    game.input_queues.cycle_queued |= p & 0x30_0000_0000 != 0;
    targeting.queue_cycle(p);
}

/// The party's members by model name: `KH2RW_PARTY` (a comma list of
/// objentry models, e.g. `P_HE000,P_EX020`), Donald and Goofy by default.
pub fn party_names() -> Vec<&'static str> {
    // A field room's party is the place's (`AreaSource::members`).
    if !visual::env::is_set("KH2RW_PARTY")
        && let Some(names) = FIELD_PARTY
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    {
        return names;
    }
    match std::env::var("KH2RW_PARTY") {
        Ok(list) => list
            .split(',')
            .map(str::trim)
            .filter(|n| !n.is_empty())
            .take(2)
            .map(|n| &*Box::leak(n.to_string().into_boxed_str()))
            .collect(),
        Err(_) => vec!["P_EX020", "P_EX030"],
    }
}

/// The members of the place the room being loaded stands in; None for a room
/// that is no field place. Each room's load sets it: one process hosts every
/// room of a session, and the first one's members (none, on New Game's first
/// day) are not the next one's.
pub(super) static FIELD_PARTY: std::sync::Mutex<Option<Vec<&'static str>>> =
    std::sync::Mutex::new(None);

/// `KH2RW_TOUR_RC_SHAPE` [Tour aid]: the autoplay's own script (jumps,
/// attacks, spells, guards, debug blows, camp) stays off, so Sora stands
/// free for the command the aid takes; the opening walk stays (it brings him
/// out of the room's start stance).
pub fn autoplay_quiet() -> bool {
    visual::env::is_set("KH2RW_TOUR_RC_SHAPE") || super::story_drive::enabled()
}

/// Scripted input for unattended verification runs.
pub fn autoplay_input(tick: u64) -> (Vec2, bool, bool) {
    let stick = match tick {
        60..150 => Vec2::new(0., 1.),
        150..240 => Vec2::new(0., 0.35),
        240..270 => Vec2::new(1., 0.),
        _ => Vec2::ZERO,
    };
    // (1520: Aerial Recovery out of the blow struck at 1500.)
    let jump = matches!(tick, 300 | 560 | 1520);
    // (spell slots are scripted in `simulate`)
    let attack = matches!(tick, 400 | 410 | 440 | 470 | 500 | 575 | 590 | 610 | 630);
    // The story drive walks Sora itself (`story_drive`): the opening walk
    // would take him out by a door near his start.
    if super::story_drive::enabled() {
        return (Vec2::ZERO, false, false);
    }
    if autoplay_quiet() {
        return (stick, false, false);
    }
    (stick, jump, attack)
}

pub const AUTOPLAY_CAPTURES: &[u64] = &[
    90, 110, 200, 255, 312, 330, 352, 405, 450, 495, 585, 615, 760, 1010, 1100, 1198, 1300, 1500,
    1512, 1530, 1700, 1712, 1730, 1830, 1900, 1930, 1990, 2030, 2050, 2070, 2110, 2230, 2310, 2330,
    2390, 2420, 2450, 2520, 2690, 2715, 2760, 2780, 2840, 2880, 2915, 2920, 2950, 2970, 3000, 3080,
    3110, 3200, 3220, 3230, 3250, 3270, 3300, 3330, 3560, 3590, 3660, 3690, 3720, 3730, 3760, 3800,
    3830, 3860, 3900, 3930, 4060, 4090, 4150, 4180, 4420, 4450, 4480, 4800, 4830, 4880, 4910, 5000,
    5030, 5100, 5130, 5500, 5560, 5590, 5650, 5690, 5740, 5780, 5800, 5840, 5890, 5930, 5940, 6000,
    6030, 6090, 6210, 6270, 6300, 6330, 6390, 6430, 6460, 6475, 6530, 6560, 6600, 6670, 6705, 6725,
    6760, 6790, 6900, 7000, 7160, 7200, 7240, 7330, 7600, 7680, 7710, 7740, 7770, 7800, 7840, 7905,
    7930, 7960, 8000, 8040, 8105, 8150, 8180, 8200, 8230, 8265, 8300, 8330, 8360, 8390, 8650, 8900,
    9100, 9170,
];

/// The talk room: Talk at tick 60, one advance once the text is up, and
/// captures through the prompt, dissolve, window, close and return.
pub const AUTOPLAY_TALK: [u64; 1] = [60];

pub const AUTOPLAY_ADVANCE: [u64; 1] = [150];

pub const AUTOPLAY_TALK_CAPTURES: [u64; 10] = [40, 61, 68, 84, 100, 140, 156, 164, 172, 200];

pub const AUTOPLAY_TALK_END: u64 = 260;

/// Debug blow hits of the unattended run (see `Game::debug_blow`).
pub const AUTOPLAY_BLOWS: [u64; 2] = [1500, 1700];

/// Guard presses ahead of the Shadow's claws seen at ticks 1194 and 1361
/// in earlier unattended runs, and Square for Retaliating Slash out of the
/// blow struck at 1700.
pub const AUTOPLAY_GUARDS: [u64; 3] = [1170, 1340, 1720];

/// The last stretch leaves Sora standing so an enemy can attack him.
/// The index that holds the item pictures.
pub const PICTURE_INDEX: &str = "Image/dt/kh2_fifth.hed";

pub const AUTOPLAY_END: u64 = 9400;

/// A shown-pose change above this many units in one frame is logged.
pub const POSE_JUMP_LOG: f32 = 6.;

pub const AUTOPLAY_WARMUP_FRAMES: u64 = 30;

/// The devices this instance reads in its window's title, when they are
/// not all of them (two windows on one PC).
pub fn show_devices(
    controls: Res<input::Controls>,
    mut windows: Query<&mut Window, With<bevy::window::PrimaryWindow>>,
    mut base: Local<Option<String>>,
) {
    if !controls.is_changed() {
        return;
    }
    let Ok(mut w) = windows.single_mut() else {
        return;
    };
    let base = base.get_or_insert_with(|| w.title.clone());
    w.title = match controls.devices {
        input::Devices::Both => base.clone(),
        d => format!("[{}] {base}", d.label()),
    };
}

/// Unattended runs start with simulation time paused until rendering has
/// warmed up, so the first capture is not a blank frame.
pub fn pause_for_autoplay(game: Res<Game>, mut time: ResMut<Time<Virtual>>) {
    if game.unattended.autoplay.is_some() {
        time.pause();
    }
}

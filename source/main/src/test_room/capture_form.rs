//! The capture form and the Gambler's dice and card modes (Luxord B_EX150,
//! the Gambler Nobody M_EX950), from their script requests on Sora.
//!
//! - **Capture form** (1:242 FUN_14042fe80 → FUN_14040cd00): a form task of
//!   form 0xc (FUN_14040caa0) swaps Sora's object for the one the script
//!   names, an objentry id (Luxord's die 0x602 `M_EX950_DICE`, card 0x601
//!   `M_EX950_CARD`); 0 takes the place's own (FUN_140405190(0xc): memt
//!   member slot 15). A form task in play is ended first. 1:243 ends it:
//!   FUN_14040caa0 with the form before the capture (DAT_1409acdd4) and
//!   object 0, his own body.
//! - **`player_can_capture_form`** (1:355 FUN_14040ccd0): 1 when no form
//!   task runs (DAT_142ae9fa8) and the summon state (FUN_1403de250,
//!   DAT_142a24edc) is 0.
//! - **`dice_set_spec`** (6:28 FUN_14053dc70) and **`card_set_spec`** (6:30
//!   → FUN_14053b7a0) store the modes' numbers in globals, kept across
//!   captures.
//! - **`player_dice`** (6:27 FUN_14053dc30) and **`player_card`** (6:29
//!   FUN_14053dc50): Sora's mode becomes `Ts::ACTION_DICE` (0x2b) or
//!   `Ts::ACTION_CARD` (0x2e), the old mode's exit (slot +0x10) run first;
//!   the sampler timer (+0xba8) restarts.
//!   - DICE enter (FUN_14053b770): turn (+0x134) = spec 1, jump height
//!     (+0x130) = spec 2; exit (FUN_14053b580) puts both back from the
//!     object's movement record (+0x148). The move and the hop are
//!     `player::gambler`'s.
//!   - CARD enter (FUN_14053b8d0): walk (+0x128) = spec 0, run (+0x12c) =
//!     spec 1, turn (+0x134) = spec 2, velocity zeroed, +0xd10 bit 12 set;
//!     exit (FUN_14053b8a0) clears the bit and puts the record back. The
//!     eased move is `player::gambler`'s.
//!
//! - **Its time**: the body's constructor gives the Drive gauge two bars of
//!   form time (FUN_1403c2740(2, −1)), which drain each frame as a Drive
//!   Form's; at 0 Sora turns back on his own (`tick`). Luxord's opening die ends
//!   this way (his own end thread waits for his gauge to lose a quarter).
//!
//! [U] What +0xd10 bit 12 and +0x120 bit 27 gate is not traced; the card's
//! hover is not carried out (`player::gambler`). [I] The form task is
//! taken to run while the capture lasts or a Drive change is in flight.
use super::room_area::AreaRes;
use super::room_state::Game;
use std::sync::Mutex;

/// The script requests this module answers (`enemy_script` hands them on).
pub const NAMES: [&str; 6] = [
    "player_capture_form",
    "player_capture_form_end",
    "player_dice",
    "dice_set_spec",
    "player_card",
    "card_set_spec",
];

/// The `Ts::ACTION_*` mode the capture put Sora in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Mode {
    Dice,
    Card,
}

#[derive(Clone, Copy, Debug)]
struct Capture {
    /// The worn object.
    object: u32,
    /// The outfit worn before, put back at the end.
    before: Option<u32>,
    mode: Option<Mode>,
    /// The worn body's own speeds (its movement record), taken when its kit
    /// is first in.
    record: Option<[f32; 4]>,
}

struct State {
    capture: Option<Capture>,
    /// DAT_142b59378, DAT_140787ad8, DAT_140787a00, DAT_140787a04.
    dice: [f32; 4],
    /// +0xae0, +0xae4, +0xbc8, +0xae8, +0xaec, +0xaf0, +0xaf4.
    card: [f32; 7],
}

static STATE: Mutex<State> = Mutex::new(State {
    capture: None,
    dice: [0.; 4],
    card: [0.; 7],
});

fn float(word: u32) -> f32 {
    let v = f32::from_bits(word);
    if v.is_finite() { v } else { 0. }
}

/// 1:355: whether a script may start a capture now.
pub fn can_capture(game: &Game) -> bool {
    let task = STATE.lock().is_ok_and(|s| s.capture.is_some())
        || game.drive.as_ref().is_some_and(|d| d.change.is_some());
    !task && super::summon::state_of(game) == 0
}

/// 6:2: the player object's kind (+0xde0), which the form task's object
/// sets (`player::player_class::Class::kind`): 0xc for a capture, else the
/// Drive form.
pub fn player_form(game: &Game) -> i32 {
    if captured() {
        return 0xc;
    }
    game.drive.as_ref().map_or(0, |d| i32::from(d.form))
}

/// Whether Sora wears a captured body.
pub fn captured() -> bool {
    STATE.lock().is_ok_and(|s| s.capture.is_some())
}

/// One script request (`NAMES`) with its words.
pub fn request(game: &mut Game, area: Option<&AreaRes>, name: &str, words: [u32; 8]) {
    let tick = game.tick;
    let Ok(mut s) = STATE.lock() else { return };
    match name {
        "dice_set_spec" => {
            for (k, v) in s.dice.iter_mut().enumerate() {
                *v = float(words[k]);
            }
        }
        "card_set_spec" => {
            for (k, v) in s.card.iter_mut().enumerate() {
                *v = float(words[k]);
            }
        }
        "player_capture_form" => {
            let object = match words[0] {
                0 => area
                    .and_then(|a| a.current.members.objects.get(15).copied())
                    .map_or(0, u32::from),
                id => id,
            };
            let before = match s.capture {
                Some(c) => c.before,
                None => game.drive.as_ref().and_then(|d| d.outfit),
            };
            if object == 0 || game.drive.is_none() {
                drop(s);
                game.event(serde_json::json!({"event":"capture_form","tick":tick,
                    "object":object,"worn":false}));
                return;
            }
            s.capture = Some(Capture {
                object,
                before,
                mode: None,
                record: None,
            });
            drop(s);
            super::drive_room::set_outfit(game, Some(object));
            game.sora.player.drive.enter_capture();
            game.event(serde_json::json!({"event":"capture_form","tick":tick,
                "object":object,"worn":true}));
        }
        "player_capture_form_end" => {
            drop(s);
            end(game, "script");
        }
        "player_dice" | "player_card" => {
            let mode = if name == "player_dice" {
                Mode::Dice
            } else {
                Mode::Card
            };
            let (dice, card) = (s.dice, s.card);
            let Some(c) = s.capture.as_mut() else {
                drop(s);
                game.event(serde_json::json!({"event":"capture_mode","tick":tick,
                    "mode":name,"captured":false}));
                return;
            };
            // The old mode's exit puts the record back.
            if let Some(r) = c.record {
                restore(game, r);
            }
            c.mode = Some(mode);
            c.record = None;
            drop(s);
            game.sora.player.sampler.reset();
            game.sora.player.air_velocity = [0.; 2];
            game.sora.player.gambler = Some(match mode {
                Mode::Dice => player::gambler::Mode::Dice {
                    move_scale: dice[0],
                    blow_scale: dice[3],
                },
                Mode::Card => player::gambler::Mode::Card {
                    inertia: card[3],
                    drag: 1. - card[4],
                    height: card[5],
                    rate: card[6],
                },
            });
            game.event(serde_json::json!({"event":"capture_mode","tick":tick,
                "mode":name,"captured":true,"dice":dice,"card":card}));
        }
        _ => {}
    }
}

/// The capture's end (1:243, or its time run out): the record and the body
/// worn before come back, and the gauge is in Drive mode again (YS::SORA's
/// constructor for a body other than 0xc, FUN_140405030).
fn end(game: &mut Game, why: &str) {
    let Some(c) = STATE.lock().ok().and_then(|mut s| s.capture.take()) else {
        return;
    };
    if let Some(r) = c.record {
        restore(game, r);
    }
    game.sora.player.gambler = None;
    game.sora.player.drive.leave_form();
    super::drive_room::set_outfit(game, c.before);
    let tick = game.tick;
    game.event(serde_json::json!({"event":"capture_form_end","tick":tick,
        "object":c.object,"why":why}));
}

/// Each tick while a capture lasts: its form time drains as a Drive
/// Form's (FUN_1403a92c0: halved out of battle, × Form Boost), and at 0
/// Sora turns back once the Revert command could run (FUN_140404a40's
/// +0xde0 = 0xc branch → FUN_14040cd40), so a hop in the air holds it off.
/// [U] FUN_140401d60's check of the command's state is left out.
pub fn tick(game: &mut Game, battle: bool) {
    if !captured() {
        return;
    }
    let (boost, summon) = (
        game.sora.player.abilities.form_boost,
        game.sora.player.abilities.summon_boost,
    );
    game.sora.player.drive.drain_frame(battle, boost, summon);
    if game.sora.player.drive.time <= 0.
        && !game.sora.player.dead()
        && game.sora.player.can_command(&game.clips)
    {
        end(game, "time");
    }
}

fn restore(game: &mut Game, r: [f32; 4]) {
    let p = &mut game.params;
    [p.walk_speed, p.run_speed, p.jump_height, p.turn_speed] = r;
}

/// Each tick: once the worn body's kit is in, its record is taken and the
/// mode's numbers written over it (the kit swap brings the record back).
pub fn keep(game: &mut Game) {
    let Ok(mut s) = STATE.lock() else { return };
    let (dice, card) = (s.dice, s.card);
    let Some(c) = s.capture.as_mut() else { return };
    let Some(mode) = c.mode else { return };
    let worn = game
        .drive
        .as_ref()
        .is_some_and(|d| d.outfit == Some(c.object) && !d.outfit_pending);
    if !worn {
        return;
    }
    let p = &mut game.params;
    c.record
        .get_or_insert([p.walk_speed, p.run_speed, p.jump_height, p.turn_speed]);
    match mode {
        Mode::Dice => {
            p.turn_speed = dice[1];
            p.jump_height = dice[2];
        }
        Mode::Card => {
            p.walk_speed = card[0];
            p.run_speed = card[1];
            p.turn_speed = card[2];
        }
    }
}

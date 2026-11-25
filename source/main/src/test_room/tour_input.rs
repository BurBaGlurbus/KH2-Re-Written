//! What the unattended runs press in place of the pad. `simulate` asks
//! here once per tick and falls back to the pad when no tour drives that
//! part of the input; the order of the tours below is the order they win in.

use super::room_input::{AUTOPLAY_TALK_END, autoplay_input};
use super::room_state::Game;
use super::{
    deck_tour, drive_tour, enemy_battle_tour, limit_form_tour, limit_tour, magic_tour, outfit,
    party_anim_tour, sephiroth, summon_tour,
};
use bevy::prelude::*;
use player::Action;
use visual::field_command_menu::{Buttons, CommandMenu};

/// The test-room autoplay's command menu presses: up at 7690 (back to
/// Attack for the Drive forms' combos) and down at 980.
pub const AUTOPLAY_MENU_UP: u64 = 7690;
pub const AUTOPLAY_MENU_DOWN: u64 = 980;

/// The command deck's presses this tick, and whether a tour works the menu
/// (then the stick, jump and the menu's up and down are the tour's too).
pub struct DeckPress {
    pub buttons: Buttons,
    pub scripted: bool,
}

/// The Drive, deck, summon and limit tours' deck presses (`KH2RW_TOUR_DRIVE`
/// works the deck while it opens a form, takes a limit or reverts).
pub fn deck(game: &mut Game, menu: Option<&CommandMenu>, tick: u64) -> DeckPress {
    let drive_buttons = drive_tour::press(game, menu);
    let buttons = if let Some(b) = drive_buttons {
        b
    } else if game.tours.deck {
        deck_tour::press(tick)
    } else if game.tours.summon {
        summon_tour::press(tick)
    } else if game.tours.limit {
        // While a limit offers a row and no reaction command, the tour walks
        // the cursor onto it.
        // While reaction commands keep coming the tour only presses Triangle;
        // the rows' commands are taken once none has been offered for a while.
        let running = game.party_limit.as_ref().is_some_and(|r| {
            r.special_deck().is_some() || tick > r.last_reaction + limit_tour::REACTION_QUIET
        });
        if limit_tour::lock(tick) {
            game.lock_queued = true;
        }
        let seek = game
            .party_limit
            .as_ref()
            .is_some_and(|r| tick > r.last_reaction + limit_tour::REACTION_QUIET)
            && menu.is_some_and(|m| {
                let o = m.overridden;
                o.iter().any(|&b| b) && !o.get(m.cursor).copied().unwrap_or(false)
            });
        limit_tour::press(tick, running, seek)
    } else {
        Buttons::default()
    };
    let scripted =
        game.tours.deck || game.tours.limit || game.tours.summon || drive_buttons.is_some();
    DeckPress { buttons, scripted }
}

/// The command menu's up and down from a tour, or None for the pad's.
pub fn up_down(game: &Game, deck: &DeckPress, tick: u64) -> Option<(bool, bool)> {
    if deck.scripted {
        Some((deck.buttons.up, deck.buttons.down))
    } else if game.ability_tour.is_some()
        || game.tours.enemy
        || game.tours.enemy_battle
        || game.tours.sephiroth
        || game.tours.magic
    {
        Some((false, false))
    } else if game.autoplay.is_some() {
        Some((tick == AUTOPLAY_MENU_UP, tick == AUTOPLAY_MENU_DOWN))
    } else {
        None
    }
}

/// The stick, jump and decide from a tour, or None for the pad's.
pub fn field(game: &Game, deck: &DeckPress, tick: u64) -> Option<(Vec2, bool, bool)> {
    Some(if deck.scripted {
        (Vec2::ZERO, false, deck.buttons.decide)
    } else if game.tours.sephiroth {
        sephiroth::tour_input(game, tick)
    } else if game.tours.enemy_battle {
        // A ride tour stops the tour's attacks once it drops Sora, so only its
        // stick moves him.
        let attack =
            enemy_battle_tour::attack_pressed(tick) && !super::room_camera::ride_tour_holds(tick);
        (Vec2::ZERO, false, attack)
    } else if game.tours.enemy {
        (Vec2::ZERO, false, false)
    } else if game.tours.party_anim {
        (party_anim_tour::stick(tick), false, false)
    } else if game.tours.place {
        (Vec2::ZERO, false, false)
    } else if game.outfit_tour.is_some() {
        (outfit::tour_stick(tick), false, false)
    } else if game.tours.magic {
        (
            Vec2::from_array(magic_tour::stick(tick, game.magic_shift)),
            magic_tour::jump(tick, game.magic_shift),
            magic_tour::attack(tick, game.magic_shift)
                || game.tours.limit_form
                    && limit_form_tour::attack(
                        tick,
                        game.sora.player.action == Action::GuardRecoil,
                    ),
        )
    } else if let Some(tour) = &game.ability_tour {
        (
            Vec2::ZERO,
            tick == tour.close + 60,
            tour.attacks.contains(&tick),
        )
    } else if game.autoplay.is_some() {
        if game.autoplay_end == AUTOPLAY_TALK_END || game.tours.npc {
            // The talk room's and the townspeople's unattended runs stand still.
            (Vec2::ZERO, false, false)
        } else {
            autoplay_input(tick)
        }
    } else {
        return None;
    })
}

/// The tours' changes to the field before the command menu runs: the limit
/// tour's MP, stand-off and limit abilities, and the deck and summon tours'
/// summon charms.
pub fn setup(game: &mut Game, tick: u64) {
    // The limit tour: full MP before each limit, and Trinity Limit.
    if game.tours.limit {
        if limit_tour::refill(tick) {
            game.sora.player.mp.cur = game.sora.player.mp.max;
            game.sora.player.mp.remaining = 0.;
            game.sora.player.mp.total = 0.;
            game.sora.player.mp_charging = false;
            // [Tour setup] Sora stands STAND_OFF units in front of the
            // Shadow, facing it, as a player would walk up before a limit.
            if let Some(rt) = game.enemy.as_ref() {
                let e = rt.enemy.position;
                game.sora.player.position = [e[0], e[1], e[2] + limit_tour::STAND_OFF];
                game.sora.player.yaw = std::f32::consts::PI;
            }
        }
        if tick == 1
            && let Some(&bit) = game
                .second_deck
                .as_ref()
                .and_then(|d| d.ability_bits.get(&limit_tour::TRINITY_ABILITY))
        {
            game.sora.player.abilities.set(bit);
        }
        // [Tour setup] Donald and Goofy hold their limits' abilities: the
        // Limit list tests each row on its first participant's own block.
        if tick == 1
            && let Some(d) = game.second_deck.as_ref()
        {
            let held = d.limit_bits();
            for m in &mut game.party {
                for &(character, bit) in &held {
                    if character == m.kind.character {
                        m.abilities.set(bit);
                    }
                }
            }
        }
    }
    // The deck and summon tours own the summon charms.
    if (game.tours.deck || game.tours.summon)
        && tick == 1
        && let Some(it) = game.items.as_mut()
    {
        for c in deck_tour::CHARMS {
            it.stock.insert(c, 1);
        }
    }
}

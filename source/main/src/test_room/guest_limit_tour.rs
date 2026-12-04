//! `KH2RW_GUEST_LIMIT_TOUR=1` with `--frames` / `--autoplay`: an unattended
//! check of a world guest's limit in a world whose row can hold one.
//!
//! [Tour setup] The world's row takes its guest into slot 3 (the reserve
//! then loads from the area's member objects), Donald is changed for the
//! guest from the Party list (as an executed entry), Sora's MP is filled,
//! and the guest's limit is asked for as the Limit list's entry would. The
//! reaction button is pressed every 12 ticks while the limit runs
//! (`reaction_command.rs`), and the decide button on the limit's row every 8
//! once no reaction command has come for a while.
//! `KH2RW_GUEST_LIMIT_ROW=<command>` takes the limit's row command instead
//! whenever it offers that one, to reach a branch the reaction commands
//! would pass by.
use super::{Game, game_save};

/// Ticks of the steps.
const ROW: u64 = 30;
const CHANGE: u64 = 700;
pub const LIMIT: u64 = 1000;
const DONALD: u8 = 2;
/// Ticks without a reaction command before the row's command is taken.
const QUIET: u64 = 240;

pub fn on() -> bool {
    visual::env::is_set("KH2RW_GUEST_LIMIT_TOUR")
}

/// The reaction button while a limit runs.
pub fn reaction(game: &Game, tick: u64) -> bool {
    on() && tick.is_multiple_of(12) && !row_wanted(game)
}

/// The row offers the command `KH2RW_GUEST_LIMIT_ROW` asks for.
fn row_wanted(game: &Game) -> bool {
    let wanted = std::env::var("KH2RW_GUEST_LIMIT_ROW")
        .ok()
        .and_then(|v| v.trim().parse::<u16>().ok());
    wanted.is_some_and(|w| {
        game.limits
            .party_limit
            .as_ref()
            .is_some_and(|r| r.offers[0] == Some(w))
    })
}

/// One step of the check, before the limit's own work this tick.
pub fn step(game: &mut Game, world: u8, tick: u64) {
    match tick {
        ROW => {
            let mut row = game_save::world_party(&game.save.party_table, world);
            row[3] = 3;
            if let Some(to) = game.save.party_table.get_mut(world as usize) {
                *to = row;
            }
            game.event(
                serde_json::json!({"event":"guest_limit_tour_row","tick":tick,
                "world":world,"row":row}),
            );
        }
        CHANGE => game.party_state.party_change_request = Some(DONALD),
        LIMIT => {
            // The limit whose first participant is a guest in the field.
            let guest = game
                .party
                .iter()
                .filter(|m| !m.stored)
                .map(|m| m.kind.character)
                .find(|&c| c > 3);
            let command = guest.and_then(|c| {
                game.limits
                    .party_limits
                    .limits
                    .iter()
                    .find(|l| l.row.members[0] == c)
                    .map(|l| l.row.command)
            });
            let p = &mut game.sora.player;
            p.mp.cur = p.mp.max;
            p.mp_charging = false;
            game.limits.limit_request = command;
            let party: Vec<_> = game
                .party
                .iter()
                .map(|m| (m.kind.character, m.stored))
                .collect();
            game.event(
                serde_json::json!({"event":"guest_limit_tour_ask","tick":tick,
                "guest":guest,"command":command,"party":party}),
            );
        }
        _ => {}
    }
    // The row's command once the reaction commands have stopped coming.
    if tick > LIMIT
        && tick.is_multiple_of(8)
        && (row_wanted(game)
            || game
                .limits
                .party_limit
                .as_ref()
                .is_some_and(|r| tick > r.last_reaction + QUIET))
    {
        // The Attack row's record, or the Limit row's where the finisher is
        // offered there (Tron's).
        let offers = game.limits.party_limit.as_ref().map(|r| r.offers);
        let record = [0, 2]
            .into_iter()
            .find(|&k| offers.is_some_and(|o| o[k].is_some()));
        game.limits.limit_decide = Some(record.unwrap_or(0));
    }
}

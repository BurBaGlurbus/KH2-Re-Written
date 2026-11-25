//! `KH2RW_PARTY_CHANGE_TOUR=1` with `--frames` / `--autoplay`: an unattended
//! check of `party_change` in a world whose row can hold a reserve.
//!
//! [Tour setup] The world's row takes its guest into slot 3 (the reserve
//! then loads from the area's member objects), Donald's record equips item
//! 0x1a2, and Donald's HP drops to 0 (a KO): the change starts from his own
//! ability. Later Goofy is changed from the Party list (as an executed
//! entry). The second deck's Party and Limit lists are logged before each.
use super::{Game, game_save, party_room, second_deck};

/// Ticks of the steps.
const ROW: u64 = 30;
const EQUIP: u64 = 90;
const KO: u64 = 150;
const LIST: u64 = 560;
const PARTY: u64 = 600;
/// The ability item put in Donald's record ([I] Auto Change).
const AUTO_CHANGE_ITEM: u16 = 0x1a2;
const DONALD: u8 = 2;
const GOOFY: u8 = 3;

pub fn on() -> bool {
    std::env::var_os("KH2RW_PARTY_CHANGE_TOUR").is_some()
}

fn lists(game: &mut Game, world: u8, tick: u64) {
    let Some(sd) = game.limits.second_deck.as_ref() else {
        return;
    };
    let room = second_deck::room(game, Some(world));
    let party = sd.party_list(&room);
    let limits = sd.limit_list(&room);
    let reserve = game
        .party_state
        .reserve
        .as_ref()
        .map(|r| (r.character, r.hp));
    game.event(
        serde_json::json!({"event":"party_change_tour_lists","tick":tick,
        "party":party,"limits":limits,"held_bits":room.held_bits,
        "blocked":room.change_blocked,"locked":room.change_locked,"reserve":reserve}),
    );
}

/// One step of the check, before `party_change`'s own work this tick.
pub fn step(game: &mut Game, world: u8, tick: u64) {
    match tick {
        ROW => {
            let mut row = game_save::world_party(&game.save.party_table, world);
            row[3] = 3;
            if let Some(to) = game.save.party_table.get_mut(world as usize) {
                *to = row;
            }
            game.event(
                serde_json::json!({"event":"party_change_tour_row","tick":tick,
                "world":world,"row":row}),
            );
        }
        EQUIP => {
            if let Some(i) = game.party.iter().position(|m| m.kind.character == DONALD) {
                let m = &mut game.party[i];
                if let Some(s) = m.save.abilities.iter_mut().find(|s| **s == 0) {
                    *s = 0x8000 | AUTO_CHANGE_ITEM;
                }
                let abilities =
                    party_room::member_abilities(&game.sora_record.ability_source, &m.save);
                let bit = abilities.has(player::abilities::bit::AUTO_CHANGE);
                game.party[i].abilities = abilities;
                game.event(
                    serde_json::json!({"event":"party_change_tour_equip","tick":tick,
                    "item":AUTO_CHANGE_ITEM,"bit":bit}),
                );
            }
            lists(game, world, tick);
        }
        KO => {
            if let Some(m) = game.party.iter_mut().find(|m| m.kind.character == DONALD) {
                m.hp = 0;
                m.knock_out();
                let asked = m.auto_change;
                game.event(
                    serde_json::json!({"event":"party_change_tour_ko","tick":tick,
                    "asked":asked}),
                );
            }
        }
        LIST => lists(game, world, tick),
        PARTY => game.party_state.party_change_request = Some(GOOFY),
        _ => {}
    }
}

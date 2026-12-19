//! A script object's own list deck on the command menu (sheet mode 12).
//!
//! `obj_set_special_command` (10:6, FUN_140536540 -> FUN_1403db140(object,
//! mode)) hands the command menu sheet mode `mode` (FUN_1403b2a90) and the
//! `comd` image and sequence of the object's archive; FUN_1404060e0 case 12
//! builds the deck with the object as every row's target (FUN_1403bee60)
//! over the three rows of DAT_1405cc4d8 (FUN_1403b19b0). Only the final
//! Xemnas (B_EX170_LAST) calls it, on itself, once its dark hold frees Riku
//! ("riku detach"): its rows are Riku's commands, and its art the one his
//! archive carries. `obj_reset_special_command` (10:7, FUN_1403db100) takes
//! the deck off when Rescue is taken.
//!
//! A row taken (FUN_1403b1590): the one holding 0x1c6 sets the deck's flag 2
//! (the jump; the script reads the pad itself, `pad_is_trigger(8)`), the
//! others run when their mode is below 4 (FUN_1403b21d0) as Sora's request
//! (FUN_1403d6fc0 -> FUN_1403a8b10), whose default branch runs trigger 11 on
//! the target's script (FUN_1403b5fa0): the object's own command callback,
//! which starts Riku's Attack (652, motion 197) or Dark Aura (653, 198).
use super::room_state::Game;
use super::{party_limit, summon};

/// FUN_1404060e0's mode for the deck and FUN_1403db140's for the art.
pub const MODE: u8 = 12;
/// The room's records for its rows (beside `mickey_deck::RECORD`'s).
pub const RECORD: usize = 160;
/// DAT_1405cc4d8, (command, selector): Jump on selector 1, Dark Aura on 3,
/// Attack on 4.
pub const ROWS: [(u16, u16); 3] = [(JUMP_ROW, 1), (0x28d, 3), (0x28c, 4)];
/// FUN_1403b1590: the command whose row sets the deck's flag 2 (the jump).
const JUMP_ROW: u16 = 0x1c6;

/// The deck while a script holds it: the battle actor whose script set it
/// (every row's target) and its object entry (whose archive's `comd` the
/// menu wears).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Deck {
    pub actor: u64,
    pub object: u32,
}

/// The deck is up and no limit's or summon's deck holds the menu, nor King
/// Mickey's.
pub fn on(game: &Game) -> bool {
    game.object_deck.is_some()
        && game.limits.party_limit.is_none()
        && summon::special_deck(game).is_none()
        && !super::mickey_deck::on(game)
}

/// Its rows, (command, selector), while it is up.
pub fn rows(game: &Game) -> Option<Vec<(u16, u16)>> {
    on(game).then(|| ROWS.to_vec())
}

/// The record base of the special deck's rows, when this deck shows.
pub fn record_base(game: &Game) -> Option<usize> {
    on(game).then_some(RECORD)
}

pub fn is_record(record: usize) -> bool {
    (RECORD..RECORD + ROWS.len()).contains(&record)
}

/// The object whose `comd` art the menu wears while the deck is drawn.
pub fn skin(game: &Game, listed: bool) -> Option<u32> {
    game.object_deck
        .filter(|_| listed && on(game))
        .map(|d| d.object)
}

/// 10:6 (`Some(mode)`) or 10:7 (`None`) from `actor`'s script. [U] Modes
/// other than 12 build rows of the native callers (King Mickey's 1, the
/// summons' 4 / 5, ...); no script asks for them.
pub fn set(game: &mut Game, actor: u64, object: u32, mode: Option<u8>) {
    let tick = game.tick;
    match mode {
        Some(MODE) => game.object_deck = Some(Deck { actor, object }),
        Some(_) => {}
        None if game.object_deck.is_some_and(|d| d.actor == actor) => game.object_deck = None,
        None => {}
    }
    game.event(serde_json::json!({"event":"object_deck","tick":tick,
        "actor":actor,"object":object,"mode":mode,"on":game.object_deck.is_some()}));
}

/// The deck goes when its object does ([I] FUN_1403db100 on its
/// destruction: +0x124 bit 11 counts it on the menu).
pub fn keep(game: &mut Game, alive: impl Fn(u64) -> bool) {
    if game.object_deck.is_some_and(|d| !alive(d.actor)) {
        game.object_deck = None;
    }
}

/// A row taken: the command for the target's script, or `None` for the
/// jump row.
pub fn take(game: &mut Game, record: usize) -> Option<(u64, u16)> {
    let deck = game.object_deck?;
    let &(command, selector) = ROWS.get(record.checked_sub(RECORD)?)?;
    let tick = game.tick;
    game.event(serde_json::json!({"event":"object_deck_row","tick":tick,
        "command":command,"selector":selector,"actor":deck.actor}));
    (command != JUMP_ROW).then_some((deck.actor, command))
}

/// The special deck's record base in the room's numbering: this deck's,
/// King Mickey's, or the limits' (`party_limit::SPECIAL`).
pub fn base(game: &Game) -> usize {
    record_base(game).unwrap_or_else(|| {
        let b = super::mickey_deck::record_base(game);
        if b == super::mickey_deck::RECORD {
            b
        } else {
            party_limit::SPECIAL
        }
    })
}

/// A row's label when the deck's own names lack it: the command's name
/// message from 03system `cmd`, as the reaction search reads it.
pub fn name(game: &Game, command: u16) -> Option<Vec<u8>> {
    if !on(game) {
        return None;
    }
    game.reaction_commands
        .as_ref()?
        .names
        .get(&command)
        .cloned()
}

/// [Tour aid] With `KH2RW_TOUR_DECK_PICK=<command>[:<every>]` in an
/// unattended enemy run: the selector of that command's row while the deck
/// is up, and how many ticks apart it is pressed (20 unless given).
pub fn tour_selector(game: &Game) -> Option<(u16, u64)> {
    if !game.tours.enemy_battle || !on(game) {
        return None;
    }
    let v = std::env::var("KH2RW_TOUR_DECK_PICK").ok()?;
    let mut parts = v.split(':');
    let only = parts.next()?.trim().parse::<u16>().ok()?;
    let every = parts
        .next()
        .and_then(|e| e.trim().parse::<u64>().ok())
        .filter(|&e| e > 0)
        .unwrap_or(20);
    ROWS.iter()
        .find(|r| r.0 == only)
        .map(|r| r.1)
        .filter(|s| (1..=4).contains(s))
        .map(|s| (s, every))
}

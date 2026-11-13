//! King Mickey's command menu while he plays: his own list deck and its art.
//!
//! His update builds the deck in mode 1 (FUN_1404060e0 case 1 ->
//! FUN_1403b19b0 over DAT_1405cc458's three rows, as mode 3 builds Trinity
//! Limit's from DAT_142ae9ab0), and his init (FUN_140414e30) hangs his
//! archive's `comd` image and sequence on the command menu for that mode
//! (FUN_1403db140(obj, 1) -> FUN_1403b2a90), until his leaving takes it off
//! (FUN_1404151e0 -> FUN_1403db100). The menu then draws the list path
//! (`field_command_menu`, FUN_14015df90) on his sheet: the header and a row
//! per selector, no cursor, each row taken by its selector's button
//! (FUN_1403b1590).
//!
//! A row taken: the one holding 0x1c6 sets the deck's flag 2 (deck +0xc),
//! the flag logical bit 8 (0x100, the jump) sets with no row taken; the
//! others run their command (FUN_1403b21d0): Pearl through his handler
//! (FUN_140415500), Attack as Sora's. [I] Flag 2 is the jump request: the
//! same button raises the room's jump (0x100) itself, so the row adds
//! nothing here.
use super::*;
use player::mickey;

/// FUN_1404060e0's mode for his deck and FUN_1403db140's for his art: the
/// deck's sheet mode (PLAYER_COMMAND +0xab0).
pub const MODE: u8 = 1;
/// The room's records for his rows (beside `party_limit::SPECIAL`'s).
pub const RECORD: usize = 150;
/// FUN_1403b1590: the command whose row sets the deck's flag 2 (the jump).
const JUMP_ROW: u16 = 0x1c6;

/// His deck is up: his turn runs, his init has run (his kit is on), and he
/// has not fallen.
pub fn on(game: &Game) -> bool {
    game.mickey.as_ref().is_some_and(|m| m.started && !m.fell)
}

/// DAT_1405cc458's rows, (command, selector), while his deck is up.
pub fn rows(game: &Game) -> Option<Vec<(u16, u16)>> {
    on(game).then(|| mickey::DECK.to_vec())
}

/// The record base of the special deck's rows.
pub fn record_base(game: &Game) -> usize {
    if on(game) && game.party_limit.is_none() && summon::special_deck(game).is_none() {
        RECORD
    } else {
        party_limit::SPECIAL
    }
}

pub fn is_record(record: usize) -> bool {
    (RECORD..RECORD + mickey::DECK.len()).contains(&record)
}

/// The `comd` art the menu wears while his list deck is drawn this frame:
/// his object (memt slot 10) and the sheet read at his making.
pub fn skin(game: &Game, listed: bool) -> Option<(u32, Arc<Sheet>)> {
    let m = game.mickey.as_ref().filter(|_| listed && on(game))?;
    Some((u32::from(m.object), Arc::clone(m.comd.as_ref()?)))
}

/// FUN_1403b19b0's override of a row: a command whose byte +7 (the row
/// icon) is 1, the Attack kind, takes record 0 (FUN_1403b2660(deck, 0));
/// otherwise command 0x51 (Limit) takes record 2. A record that holds a
/// command puts it in the row (with the record's own target, +0xc, and its
/// +4 byte) and marks the row overridden (+0x14 |= 1).
pub fn override_record(command: u16, icon: u8) -> Option<usize> {
    if icon == 1 {
        Some(0)
    } else if command == 0x51 {
        Some(2)
    } else {
        None
    }
}

/// His rows the records override this frame: (row, record, its command).
/// `offers` are the records 0..8 as the main deck reads them (a party
/// limit's, a summon's, or an enemy script's records 0 and 2).
pub fn overrides(
    rows: &[(u16, u16)],
    icon: impl Fn(u16) -> Option<u8>,
    offers: Option<[Option<u16>; 8]>,
) -> Vec<(usize, usize, u16)> {
    let Some(offers) = offers else {
        return Vec::new();
    };
    rows.iter()
        .enumerate()
        .filter_map(|(k, &(cmd, _))| {
            let r = override_record(cmd, icon(cmd)?)?;
            Some((k, r, offers[r]?))
        })
        .collect()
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

/// FUN_1403db140: the `comd` image and sequence (types 0x18 and 0x19) of
/// his object's archive (+0x928, `obj/<model>.a.us`).
pub fn load_art(game: &Game, object: u16) -> Option<Arc<Sheet>> {
    let source = game.drive.as_ref()?.source();
    let objects = enemy_prepare::objects(&source).ok()?;
    let o = objects.iter().find(|o| o.object_id == u32::from(object))?;
    let model: Vec<u8> = o
        .model_name
        .iter()
        .copied()
        .take_while(|&b| b != 0)
        .collect();
    let model = String::from_utf8_lossy(&model).into_owned();
    let library = data::path_lookup::Library::open(&source).ok()?;
    let found = library.find(&format!("obj/{model}.a.us"))?;
    visual::hud::load(
        &source,
        found.index,
        found.ordinal,
        found.name_hash,
        b"comd",
    )
    .inspect_err(|e| eprintln!("comd art of {model}: {e}"))
    .ok()
    .map(Arc::new)
}

/// A row of his deck taken (FUN_1403b1590 / FUN_1403b21d0). True when it is
/// Attack, which the room's own attack runs.
pub fn take(game: &mut Game, record: usize) -> bool {
    let Some(&(command, selector)) = record.checked_sub(RECORD).and_then(|k| mickey::DECK.get(k))
    else {
        return false;
    };
    let tick = game.tick;
    game.event(serde_json::json!({"event":"mickey_deck_row","tick":tick,
        "command":command,"selector":selector}));
    match command {
        JUMP_ROW => false,
        mickey::command::PEARL => {
            super::mickey::press(game, command);
            false
        }
        _ => command == 1,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_attack_kind_row_takes_record_0_and_limit_record_2() {
        assert_eq!(override_record(1, 1), Some(0));
        assert_eq!(override_record(0x51, 9), Some(2));
        // The icon test comes first: 0x51 with icon 1 is record 0's.
        assert_eq!(override_record(0x51, 1), Some(0));
        assert_eq!(override_record(mickey::command::PEARL, 4), None);
    }

    #[test]
    fn his_rows_take_only_the_records_that_hold_a_command() {
        let icon = |c: u16| Some(if c == 1 { 1 } else { 7 });
        let rows = mickey::DECK.to_vec();
        assert!(overrides(&rows, icon, None).is_empty());
        let mut offers = [None; 8];
        assert!(overrides(&rows, icon, Some(offers)).is_empty());
        offers[0] = Some(0x2c3);
        offers[2] = Some(0x99);
        let attack = rows.iter().position(|r| r.0 == 1).unwrap();
        assert_eq!(
            overrides(&rows, icon, Some(offers)),
            vec![(attack, 0, 0x2c3)]
        );
        // A command the table lacks keeps its row.
        assert!(overrides(&rows, |_| None, Some(offers)).is_empty());
    }
}

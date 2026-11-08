//! Story mode: New Game's fresh save and the first jump (FUN_1402b3ef0 →
//! FUN_1401523a0 → FUN_1402b88c0 → FUN_1403e4260(2)), then the field with
//! its story events on (`test_room::story_events`).
//!
//! The start target (DAT_14074d238) is world 2, area 1 (tt01), entrance 0,
//! with map, battle and event programs 52: the area's arrival entry plays
//! event 100 (the opening movie `opn`) and the prologue follows from the
//! area programs. [Not traced: what sets world 2's landing set before the
//! target lookup; the target is taken as the trace found it.]
use save::{data::SaveData, slots::field, state};
use std::sync::atomic::{AtomicBool, Ordering};

static ON: AtomicBool = AtomicBool::new(false);

/// Story events run in this process (New Game was confirmed).
pub fn on() -> bool {
    ON.load(Ordering::Relaxed)
}

pub fn enable() {
    ON.store(true, Ordering::Relaxed);
}

/// The first area: tt01, entrance 0, programs 52 (DAT_14074d238).
pub const START: (u8, u8, u8, i16) = (2, 1, 0, 52);
/// Save +0x2498: difficulty (0 Beginner, 1 Standard, 2 Proud, 3 Critical).
pub const DIFFICULTY: usize = 0x2498;
/// Save +0x41a4: the config word (0x40b on a new game; bit 0 off =
/// vibration on).
pub const CONFIG: usize = 0x41a4;
const NEW_CONFIG: u32 = 0x40b;
/// Each world's party bytes on a new game ({0, 0x12, 0x12, 0x12}).
const MEMBER_ROWS: usize = 0x3534;
const WORLDS: usize = 19;

/// The New Game dialog's choice as the save stores it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Choice {
    pub difficulty: u8,
    pub vibration: bool,
}

/// FUN_1401523a0 / FUN_1402b88c0's new image, as far as the rewrite models
/// it: the header, the start place and its programs, difficulty, config
/// and the party rows. Member records, items and stats stay as the field
/// fills them on arrival [I: the 00battle plrp key 0 defaults are applied
/// by the field's own party setup].
pub fn new_game(choice: Choice) -> SaveData {
    let mut image = SaveData::blank();
    let (world, area, entrance, program) = START;
    image.set_u8(field::WORLD, world);
    image.set_u8(field::AREA, area);
    image.set_u8(field::ENTRANCE, entrance);
    let at = state::PROGRAMS + (usize::from(world) * 0x40 + usize::from(area)) * 6;
    for k in 0..3 {
        image.set_u16(at + 2 * k, program as u16);
    }
    image.set_u8(DIFFICULTY, choice.difficulty.min(3));
    let config = if choice.vibration {
        NEW_CONFIG & !1
    } else {
        NEW_CONFIG | 1
    };
    image.set_u32(CONFIG, config);
    for w in 0..WORLDS {
        image.set_slice(MEMBER_ROWS + 4 * w, &[0, 0x12, 0x12, 0x12]);
    }
    image.seal();
    image
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_game_starts_in_tt01_with_its_programs() {
        let image = new_game(Choice {
            difficulty: 2,
            vibration: true,
        });
        assert_eq!(image.u8_at(field::WORLD), 2);
        assert_eq!(image.u8_at(field::AREA), 1);
        let at = state::PROGRAMS + (2 * 0x40 + 1) * 6;
        assert_eq!(image.u16_at(at + 4), 52);
        assert_eq!(image.u8_at(DIFFICULTY), 2);
        assert_eq!(image.u32_at(CONFIG) & 1, 0);
        assert!(SaveData::from_bytes(image.bytes()).is_ok());
    }
}

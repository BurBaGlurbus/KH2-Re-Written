//! The Game Settings overlay's Key Configuration and Keyboard Layout
//! (SettingMenu::CKeyConfig, ctor FUN_14051f830, update FUN_140522410;
//! CKeyboardType, update FUN_14051f270), with the rules the PC exe keeps:
//!
//! - KH2 lists action table 4 (0x1407836f0): 25 rows of (message, function);
//!   function n is config slot n - 1 for 1..=21 and camera code n - 22 for
//!   22..=25.
//! - Each row has a Main and a Sub key. The camera rows (mouse motion) are
//!   locked in both columns, D-pad up and down in Sub (their wheel).
//! - Assigning a key takes it away from every other cell, which is left
//!   Unassigned (FUN_140521ab0). Delete clears a cell; Insert asks to
//!   restore the defaults.
//! - Only keys with a key-cap glyph are taken (FUN_140521440); numpad Enter
//!   counts as Enter, AltGr (Left Ctrl + Right Alt) as Right Alt.
//! - Leaving: a Main cell left unassigned means the settings cannot be
//!   saved (message 0x358104); otherwise unassigned cells ask "save?"
//!   (0x358103), any change asks "save?" (0x358102).
//! - Changing the keyboard layout resets every key to the defaults and the
//!   layout's movement keys (FUN_1405064b0: WASD, AZERTY ZQSD).
use crate::input::Bindings;

/// Rows as the menu lists them: label and function (table 4).
pub const ROWS: [(&str, u8); 25] = [
    ("Confirm", 2),
    ("Cancel / Jump / Let go", 3),
    ("Block / Evade", 5),
    ("Reaction Commands", 4),
    ("Hold to open shortcuts", 6),
    ("Toggle lock-on", 7),
    ("Toggle cursor controls (hold)", 8),
    ("Change lock-on target (hold)", 9),
    ("Move character: Forward", 18),
    ("Move character: Backward", 19),
    ("Move character: Left", 20),
    ("Move character: Right", 21),
    ("Move character: Walk (hold)", 1),
    ("Gummi Editor: Flip Gummi", 10),
    ("Move camera: Up", 22),
    ("Move camera: Down", 23),
    ("Move camera: Left", 24),
    ("Move camera: Right", 25),
    ("Reset camera", 11),
    ("Move cursor: Up", 14),
    ("Move cursor: Down", 13),
    ("Move cursor: Left", 15),
    ("Move cursor: Right", 12),
    ("Pause / Open Main Menu", 17),
    ("First-person view", 16),
];

/// Keyboard layouts (record +0x20; labels 0x348201..0x348203).
pub const LAYOUTS: [&str; 3] = ["QWERTY", "AZERTY", "QWERTZ"];

/// Per-row lock bits (+0x1bc): Main, Sub.
const LOCK_MAIN: u8 = 1;
const LOCK_SUB: u8 = 2;
/// Per-row state bits (+0x1bc, FUN_140521ab0): the Main cell is
/// Unassigned (taken by another cell or deleted); the Main / Sub cell had a
/// key when the page opened and another cell took it.
const MAIN_UNASSIGNED: u8 = 0x10;
const MAIN_TAKEN: u8 = 0x40;
const SUB_TAKEN: u8 = 0x80;

/// The locks of a row by its function: camera rows both, D-pad up and
/// down (functions 13, 14) their Sub.
pub fn locks(function: u8) -> u8 {
    match function {
        22..=25 => LOCK_MAIN | LOCK_SUB,
        13 | 14 => LOCK_SUB,
        _ => 0,
    }
}

/// What leaving the page asks (CKeyConfig's back handler, FUN_140522410
/// state 1).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Leave {
    /// Nothing changed: close (se7777 #4).
    Close,
    /// 0x358102 "Save settings?"
    Save,
    /// 0x358103 "One or more actions have become unassigned. Save settings?"
    SaveUnassigned,
    /// 0x358104 a Main cell is unassigned: leaving keeps nothing.
    CannotSave,
}

/// The working table of the page: every row's Main and Sub.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeyConfig {
    pub cells: [[u32; 2]; 25],
    /// The table when the page opened.
    opened: [[u32; 2]; 25],
    /// Each row's state bits (`MAIN_UNASSIGNED`, `MAIN_TAKEN`, `SUB_TAKEN`).
    flags: [u8; 25],
}

impl KeyConfig {
    /// The page's table from the live bindings (the ctor FUN_14051f830).
    pub fn from_bindings(b: &Bindings) -> Self {
        let cells = ROWS.map(|(_, f)| cell_of(b, f));
        Self {
            cells,
            opened: cells,
            flags: [0; 25],
        }
    }

    /// FUN_1405064b0: the defaults with `layout`'s movement keys.
    pub fn defaults(layout: u8) -> Self {
        let b = defaults_for(layout);
        Self::from_bindings(&b)
    }

    /// FUN_140521ab0: `key` into (row, col). A key is first taken from every
    /// cell that holds it (left Unassigned; a Main so taken, or a cell that
    /// had a key when the page opened, is marked). The target then gets the
    /// key unless its column is locked. True when a cell changed; the page
    /// sounds only then.
    pub fn assign(&mut self, row: usize, col: usize, key: u32) -> bool {
        let mut changed = false;
        if key != 0 {
            for r in 0..ROWS.len() {
                if self.cells[r][0] == key {
                    self.cells[r][0] = 0;
                    self.flags[r] |= MAIN_UNASSIGNED;
                    if self.opened[r][0] != 0 {
                        self.flags[r] |= MAIN_TAKEN;
                    }
                    changed = true;
                }
                if self.cells[r][1] == key {
                    self.cells[r][1] = 0;
                    if self.opened[r][1] != 0 {
                        self.flags[r] |= SUB_TAKEN;
                    }
                    changed = true;
                }
            }
        }
        let Some(&(_, function)) = ROWS.get(row) else {
            return changed;
        };
        if col > 1 || locks(function) & (1 << col) != 0 {
            return changed;
        }
        self.cells[row][col] = key;
        if col == 0 {
            if key != 0 {
                self.flags[row] &= !(MAIN_TAKEN | MAIN_UNASSIGNED);
            } else {
                self.flags[row] |= MAIN_UNASSIGNED;
            }
        } else if key != 0 {
            self.flags[row] &= !SUB_TAKEN;
        }
        true
    }

    /// Delete: the cell becomes Unassigned (FUN_140521ab0 with key 0). A
    /// deleted Main is marked Unassigned, a deleted Sub not at all; false on
    /// a locked cell (the page stays silent).
    pub fn clear(&mut self, row: usize, col: usize) -> bool {
        self.assign(row, col, 0)
    }

    pub fn changed(&self) -> bool {
        self.cells != self.opened
    }

    /// Row `row`'s bits as CKeyConfig keeps them (+0x1bc): its locks (1
    /// Main, 2 Sub), 0x10 Main unassigned, 0x40 / 0x80 a Main / Sub taken.
    pub fn row_bits(&self, row: usize) -> u8 {
        let lock = ROWS.get(row).map_or(0, |&(_, f)| locks(f));
        lock | self.flags.get(row).copied().unwrap_or(0)
    }

    /// The warning band (CKeyConfig +0xbc) fades in while a cell that had a
    /// key at the start has lost it to another cell.
    pub fn warning(&self) -> bool {
        self.flags.iter().any(|f| f & (MAIN_TAKEN | SUB_TAKEN) != 0)
    }

    /// What leaving asks: a Main left Unassigned before a taken key before
    /// any change.
    pub fn leave(&self) -> Leave {
        // The exe tests 0x30; nothing traced sets 0x20 [U].
        if self.flags.iter().any(|f| f & MAIN_UNASSIGNED != 0) {
            Leave::CannotSave
        } else if self.warning() {
            Leave::SaveUnassigned
        } else if self.changed() {
            Leave::Save
        } else {
            Leave::Close
        }
    }

    /// Insert asks "Restore settings to the defaults?" only when a cell
    /// differs from the layout's defaults.
    pub fn restore_asks(&self, layout: u8) -> bool {
        !self.is_default(layout)
    }

    /// The bindings with this table written into their slots (the save,
    /// state 9 choice 4).
    pub fn apply(&self, b: &mut Bindings) {
        for (row, &(_, function)) in ROWS.iter().enumerate() {
            let [main, sub] = self.cells[row];
            match function {
                1..=21 => b.slots[function as usize - 1] = [main, sub],
                22..=25 => b.camera[function as usize - 22] = main,
                _ => {}
            }
        }
    }

    /// Whether the table is the layout's defaults (record +0x22 = 0).
    pub fn is_default(&self, layout: u8) -> bool {
        self.cells == Self::defaults(layout).cells
    }
}

fn cell_of(b: &Bindings, function: u8) -> [u32; 2] {
    match function {
        1..=21 => b.slots[function as usize - 1],
        22..=25 => [b.camera[function as usize - 22], 0],
        _ => [0, 0],
    }
}

/// The exe's defaults with `layout`'s movement keys (QWERTY / QWERTZ W S A
/// D, AZERTY Z S Q D: FUN_1404e4550).
pub fn defaults_for(layout: u8) -> Bindings {
    let mut b = Bindings::default();
    let movement = if layout == 1 {
        [0x2c, 0x1f, 0x10, 0x20]
    } else {
        [0x11, 0x1f, 0x1e, 0x20]
    };
    for (k, key) in movement.into_iter().enumerate() {
        b.slots[17 + k] = [key, 0];
    }
    b
}

/// FUN_140521440: the key-cap glyph the page draws for `code` (a
/// DirectInput key, or 0x1000 + a mouse button / motion / wheel) on
/// keyboard `layout` (0 QWERTY, 1 AZERTY, 2 QWERTZ); None (the exe's 0x4d)
/// for a key the page refuses.
pub fn key_cap(code: u32, layout: u8) -> Option<u8> {
    let azerty = layout == 1;
    let qwertz = layout == 2;
    Some(match code {
        0x02..=0x0b => (code - 0x02 + 0x0c) as u8,
        0x0e => 0x16,
        0x10 if azerty => 0x22,
        0x10 => 0x17,
        0x11 if azerty => 0x2b,
        0x11 => 0x18,
        0x12..=0x14 => (code - 0x12 + 0x19) as u8,
        0x15 if qwertz => 0x2b,
        0x15 => 0x1c,
        0x16..=0x19 => (code - 0x16 + 0x1d) as u8,
        0x1c | 0x9c => 0x21,
        0x1d => 0x33,
        0x1e if azerty => 0x17,
        0x1e => 0x22,
        0x1f..=0x23 => (code - 0x1f + 0x23) as u8,
        0x24 => 0x4e,
        0x25 => 0x28,
        0x26 => 0x29,
        0x2a => 0x2a,
        0x2c if qwertz => 0x1c,
        0x2c if azerty => 0x18,
        0x2c => 0x2b,
        0x2d..=0x31 => (code - 0x2d + 0x2c) as u8,
        0x32 if azerty => 0x4b,
        0x32 => 0x31,
        0x36 => 0x32,
        0x37 => 0x3d,
        0x38 => 0x34,
        0x39 => 0x35,
        0x3b..=0x44 => (code - 0x3b) as u8,
        0x47..=0x49 => (code - 0x47 + 0x48) as u8,
        0x4a => 0x3e,
        0x4b..=0x4d => (code - 0x4b + 0x45) as u8,
        0x4e => 0x3f,
        0x4f..=0x51 => (code - 0x4f + 0x42) as u8,
        0x52 => 0x41,
        0x53 => 0x4c,
        0x57 => 10,
        0x58 => 11,
        0x9d => 0x37,
        0xb5 => 0x3c,
        0xb8 => 0x36,
        0xc8 => 0x38,
        0xcb => 0x3a,
        0xcd => 0x3b,
        0xd0 => 0x39,
        0x1000 => 100,
        0x1001 => 0x65,
        0x1002 | 0x1009 | 0x100a => 0x66,
        0x1003 => 0x68,
        0x1004 => 0x67,
        0x1005..=0x1008 => 0x69,
        _ => return None,
    })
}

/// Whether the page takes `code` as a binding (it has a key cap).
pub fn accepted(code: u32) -> bool {
    key_cap(code, 0).is_some()
}

/// One frame of the capture (FUN_140522410 state 3).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Capture {
    /// Nothing taken yet.
    Wait,
    /// Assign this code to the waiting cell.
    Take(u32),
    /// The cancel input: leave the cell as it was (se7777 #4).
    Cancel,
}

/// The capture from this frame's newly pressed codes (keys that went down
/// this frame, mouse buttons 0..=4 as 0x1000 + n) and the menu's cancel
/// input. Exactly one new code is taken (numpad Enter as Enter); two that
/// are Left Ctrl and Right Alt (AltGr) are Right Alt. A single refused key
/// keeps the capture waiting and skips the cancel test that frame; with no
/// single pick the cancel input ends it.
pub fn capture(new: &[u32], cancel: bool) -> Capture {
    let pick = match new {
        [one] => Some(if *one == 0x9c { 0x1c } else { *one }),
        [a, b] if [*a, *b].iter().all(|c| *c == 0x1d || *c == 0xb8) => Some(0xb8),
        _ => None,
    };
    match pick {
        Some(code) if accepted(code) => Capture::Take(code),
        Some(_) => Capture::Wait,
        None if cancel => Capture::Cancel,
        None => Capture::Wait,
    }
}

/// A key's name as the page shows it on `layout`: the key caps
/// FUN_140521440 swaps (AZERTY A/Q, Z/W; QWERTZ Y/Z). AZERTY's glyph 0x4b
/// for the M position is taken as "," [I].
pub fn key_name_in(code: u32, layout: u8) -> String {
    let swapped = match (layout, code) {
        (1, 0x10) => "A",
        (1, 0x11) => "Z",
        (1, 0x1e) => "Q",
        (1, 0x2c) => "W",
        (1, 0x32) => ",",
        (2, 0x15) => "Z",
        (2, 0x2c) => "Y",
        _ => return key_name(code),
    };
    swapped.into()
}

/// A key's name as the page shows it (QWERTY).
pub fn key_name(code: u32) -> String {
    let named = match code {
        0 => "Unassigned",
        0x01 => "Esc",
        0x0e => "Backspace",
        0x0f => "Tab",
        0x1a => "[",
        0x1b => "]",
        0x1c => "Enter",
        0x1d => "Left Ctrl",
        0x2a => "Left Shift",
        0x36 => "Right Shift",
        0x37 => "Num *",
        0x38 => "Left Alt",
        0x39 => "Space",
        0x4a => "Num -",
        0x4e => "Num +",
        0x53 => "Num .",
        0x9c => "Num Enter",
        0x9d => "Right Ctrl",
        0xb5 => "Num /",
        0xb8 => "Right Alt",
        0xc8 => "Up",
        0xcb => "Left",
        0xcd => "Right",
        0xd0 => "Down",
        0x1000 => "Left Click",
        0x1001 => "Right Click",
        0x1002 => "Middle Click",
        0x1003 => "Mouse Back",
        0x1004 => "Mouse Forward",
        0x1005..=0x1008 => "Mouse",
        0x1009 => "Wheel Up",
        0x100a => "Wheel Down",
        _ => "",
    };
    if !named.is_empty() {
        return named.into();
    }
    const ROW1: &str = "1234567890";
    const QWERTY: [(u32, &str); 3] = [(0x10, "QWERTYUIOP"), (0x1e, "ASDFGHJKL"), (0x2c, "ZXCVBNM")];
    match code {
        0x02..=0x0b => ROW1[(code - 2) as usize..][..1].into(),
        0x3b..=0x44 => format!("F{}", code - 0x3a),
        0x57 => "F11".into(),
        0x58 => "F12".into(),
        0x47..=0x49 => format!("Num {}", code - 0x47 + 7),
        0x4b..=0x4d => format!("Num {}", code - 0x4b + 4),
        0x4f..=0x51 => format!("Num {}", code - 0x4f + 1),
        0x52 => "Num 0".into(),
        _ => QWERTY
            .iter()
            .find_map(|&(at, keys)| {
                let i = code.checked_sub(at)? as usize;
                keys.get(i..i + 1).map(str::to_owned)
            })
            .unwrap_or_else(|| format!("Key {code:#04x}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(function: u8) -> usize {
        ROWS.iter().position(|r| r.1 == function).unwrap()
    }

    #[test]
    fn assigning_a_key_takes_it_from_every_other_cell() {
        let mut k = KeyConfig::from_bindings(&Bindings::default());
        // Space is Cancel's Main (slot 2); give it to Confirm's Sub.
        assert_eq!(k.cells[1][0], 0x39);
        assert!(k.assign(0, 1, 0x39));
        assert_eq!(k.cells[0][1], 0x39);
        assert_eq!(k.cells[1][0], 0);
        assert!(k.warning());
        assert_eq!(k.leave(), Leave::CannotSave);
        // Cancel gets Q (no other cell holds it): a Main set again drops
        // both its marks.
        assert!(k.assign(1, 0, 0x10));
        assert!(!k.warning());
        assert_eq!(k.leave(), Leave::Save);
        // Enter, Confirm's old Sub, was replaced in place: no taken mark.
        assert!(k.assign(1, 1, 0x1c) && k.cells[0][1] == 0x39);
    }

    #[test]
    fn a_rows_bits_hold_its_locks_and_marks() {
        let mut k = KeyConfig::from_bindings(&Bindings::default());
        assert_eq!(k.row_bits(row(22)), 3);
        assert_eq!(k.row_bits(row(13)), 2);
        assert_eq!(k.row_bits(0), 0);
        // Space taken from Cancel's Main: unassigned and taken.
        assert!(k.assign(0, 1, 0x39));
        assert_eq!(k.row_bits(1), MAIN_UNASSIGNED | MAIN_TAKEN);
    }

    #[test]
    fn a_main_set_again_clears_its_marks_but_a_taken_sub_keeps_one() {
        let mut k = KeyConfig::from_bindings(&Bindings::default());
        assert!(k.assign(0, 1, 0x39));
        // Space back to Cancel's Main: taken from Confirm's Sub, which had
        // Enter when the page opened.
        assert!(k.assign(1, 0, 0x39));
        assert_eq!(k.cells[0][1], 0);
        assert_eq!(k.flags[1], 0);
        assert_eq!(k.flags[0], SUB_TAKEN);
        assert_eq!(k.leave(), Leave::SaveUnassigned);
    }

    #[test]
    fn camera_rows_and_the_dpad_wheel_are_locked() {
        let mut k = KeyConfig::from_bindings(&Bindings::default());
        assert!(!k.assign(row(22), 0, 0x10));
        assert!(!k.assign(row(14), 1, 0x10));
        assert!(k.assign(row(14), 0, 0x10));
        assert!(!k.clear(row(25), 1));
    }

    #[test]
    fn delete_marks_a_main_but_not_a_sub() {
        let mut k = KeyConfig::from_bindings(&Bindings::default());
        assert_eq!(k.leave(), Leave::Close);
        assert!(k.clear(0, 1));
        // FUN_140521ab0 with key 0 leaves a Sub unmarked: only "Save?".
        assert_eq!(k.leave(), Leave::Save);
        let mut b = Bindings::default();
        k.apply(&mut b);
        assert_eq!(b.slots[1], [0x1000, 0]);
        assert!(k.clear(0, 0));
        assert_eq!(k.leave(), Leave::CannotSave);
    }

    #[test]
    fn insert_asks_only_off_the_defaults() {
        let mut k = KeyConfig::defaults(0);
        assert!(!k.restore_asks(0));
        assert!(k.restore_asks(1));
        k.assign(0, 1, 0x30);
        assert!(k.restore_asks(0));
    }

    #[test]
    fn layouts_move_the_walking_keys() {
        let azerty = defaults_for(1);
        assert_eq!(azerty.slots[17][0], 0x2c);
        assert_eq!(azerty.slots[19][0], 0x10);
        assert!(KeyConfig::defaults(0).is_default(0));
        assert!(!KeyConfig::defaults(1).is_default(0));
    }

    #[test]
    fn the_capture_takes_one_accepted_key() {
        use Capture::*;
        assert_eq!(capture(&[0x9c], false), Take(0x1c));
        assert_eq!(capture(&[0x1d, 0xb8], false), Take(0xb8));
        assert_eq!(capture(&[0x1001], false), Take(0x1001));
        // Esc, minus, [ and ] have no key cap: refused, and the cancel test
        // is skipped that frame.
        for refused in [0x01, 0x0c, 0x1a, 0x1b, 0x27, 0xd3] {
            assert_eq!(capture(&[refused], true), Wait, "{refused:#x}");
        }
        assert_eq!(capture(&[0x10, 0x11], false), Wait);
        assert_eq!(capture(&[0x10, 0x11], true), Cancel);
        assert_eq!(capture(&[], true), Cancel);
        assert_eq!(capture(&[], false), Wait);
    }

    #[test]
    fn key_caps_follow_the_layout() {
        assert_eq!(key_cap(0x10, 0), Some(0x17));
        assert_eq!(key_cap(0x10, 1), key_cap(0x1e, 0));
        assert_eq!(key_cap(0x2c, 2), key_cap(0x15, 0));
        assert_eq!(key_cap(0x24, 0), Some(0x4e));
        assert_eq!(key_cap(0x1005, 0), Some(0x69));
        assert_eq!(key_name_in(0x10, 1), "A");
        assert_eq!(key_name_in(0x2c, 2), "Y");
        assert_eq!(key_name_in(0x2c, 0), "Z");
        assert_eq!(key_name(0x0b), "0");
        assert_eq!(key_name(0x44), "F10");
    }
}

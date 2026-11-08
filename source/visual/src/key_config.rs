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

/// The locks of a row by its function: camera rows both, D-pad up and
/// down (functions 13, 14) their Sub.
pub fn locks(function: u8) -> u8 {
    match function {
        22..=25 => LOCK_MAIN | LOCK_SUB,
        13 | 14 => LOCK_SUB,
        _ => 0,
    }
}

/// What leaving the page asks (CKeyConfig's back handler).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Leave {
    /// Nothing changed: close.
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
}

impl KeyConfig {
    /// The page's table from the live bindings.
    pub fn from_bindings(b: &Bindings) -> Self {
        let cells = ROWS.map(|(_, f)| cell_of(b, f));
        Self {
            cells,
            opened: cells,
        }
    }

    /// FUN_1405064b0: the defaults with `layout`'s movement keys.
    pub fn defaults(layout: u8) -> Self {
        let b = defaults_for(layout);
        Self::from_bindings(&b)
    }

    /// FUN_140521ab0: `key` into (row, col) after leaving every other cell
    /// that held it Unassigned. False when the cell is locked.
    pub fn assign(&mut self, row: usize, col: usize, key: u32) -> bool {
        let Some(&(_, function)) = ROWS.get(row) else {
            return false;
        };
        if locks(function) & (1 << col) != 0 {
            return false;
        }
        if key != 0 {
            for c in self.cells.iter_mut().flatten() {
                if *c == key {
                    *c = 0;
                }
            }
        }
        self.cells[row][col] = key;
        true
    }

    /// Delete: the cell becomes Unassigned (a locked one stays).
    pub fn clear(&mut self, row: usize, col: usize) -> bool {
        self.assign(row, col, 0)
    }

    pub fn changed(&self) -> bool {
        self.cells != self.opened
    }

    /// What leaving asks.
    pub fn leave(&self) -> Leave {
        if self.cells.iter().any(|c| c[0] == 0) {
            Leave::CannotSave
        } else if self
            .cells
            .iter()
            .zip(&self.opened)
            .any(|(now, was)| (0..2).any(|k| now[k] == 0 && was[k] != 0))
        {
            Leave::SaveUnassigned
        } else if self.changed() {
            Leave::Save
        } else {
            Leave::Close
        }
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

/// FUN_140521440: whether the page takes `code` (a DirectInput key, or
/// 0x1000 + a mouse button / motion / wheel) as a binding.
pub fn accepted(code: u32) -> bool {
    matches!(code,
        0x02..=0x0b | 0x0e | 0x10..=0x1d | 0x1e..=0x26 | 0x2a | 0x2c..=0x32 | 0x36..=0x39
        | 0x3b..=0x44 | 0x47..=0x53 | 0x57 | 0x58 | 0x9c | 0x9d | 0xb5 | 0xb8
        | 0xc8 | 0xcb | 0xcd | 0xd0 | 0x1000..=0x100a)
}

/// The capture's pick from this frame's newly pressed codes: one key, or
/// AltGr's pair as Right Alt; numpad Enter as Enter. None: keep waiting.
pub fn captured(new: &[u32]) -> Option<u32> {
    let pick = match new {
        [one] => *one,
        [a, b] if (*a == 0x1d && *b == 0xb8) || (*a == 0xb8 && *b == 0x1d) => 0xb8,
        _ => return None,
    };
    let pick = if pick == 0x9c { 0x1c } else { pick };
    accepted(pick).then_some(pick)
}

/// A key's name as the page shows it.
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

    #[test]
    fn assigning_a_key_takes_it_from_every_other_cell() {
        let mut k = KeyConfig::from_bindings(&Bindings::default());
        // Space is Cancel's Main (slot 2); give it to Confirm's Sub.
        assert_eq!(k.cells[1][0], 0x39);
        assert!(k.assign(0, 1, 0x39));
        assert_eq!(k.cells[0][1], 0x39);
        assert_eq!(k.cells[1][0], 0);
        assert_eq!(k.leave(), Leave::CannotSave);
        // Cancel gets Q (the old Q holder, none, keeps nothing).
        assert!(k.assign(1, 0, 0x10));
        assert_eq!(k.leave(), Leave::Save);
    }

    #[test]
    fn camera_rows_and_the_dpad_wheel_are_locked() {
        let mut k = KeyConfig::from_bindings(&Bindings::default());
        let camera = ROWS.iter().position(|r| r.1 == 22).unwrap();
        assert!(!k.assign(camera, 0, 0x10));
        let up = ROWS.iter().position(|r| r.1 == 14).unwrap();
        assert!(!k.assign(up, 1, 0x10));
        assert!(k.assign(up, 0, 0x10));
    }

    #[test]
    fn clearing_a_sub_key_asks_before_saving() {
        let mut k = KeyConfig::from_bindings(&Bindings::default());
        assert_eq!(k.leave(), Leave::Close);
        assert!(k.clear(0, 1));
        assert_eq!(k.leave(), Leave::SaveUnassigned);
        let mut b = Bindings::default();
        k.apply(&mut b);
        assert_eq!(b.slots[1], [0x1000, 0]);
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
        assert_eq!(captured(&[0x9c]), Some(0x1c));
        assert_eq!(captured(&[0x1d, 0xb8]), Some(0xb8));
        assert_eq!(captured(&[0x01]), None);
        assert_eq!(captured(&[0x0c]), None);
        assert_eq!(captured(&[0x10, 0x11]), None);
        assert_eq!(captured(&[0x1001]), Some(0x1001));
        assert_eq!(key_name(0x10), "Q");
        assert_eq!(key_name(0x2c), "Z");
        assert_eq!(key_name(0x0b), "0");
        assert_eq!(key_name(0x44), "F10");
    }
}

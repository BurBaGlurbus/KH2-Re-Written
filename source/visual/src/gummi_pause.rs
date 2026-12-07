//! The Gummi flight's pause menu (mode 0x33, FUN_1402f0e20) on
//! `file/<lang>/gm_ps.2ld` SEQD 1: nine rows in the title's list framework
//! (FUN_1402f1740), each a sprite on its idle group (0x0e..0x16) or, under
//! the cursor, its selected one (0x02..0x0a) (table 0x1405baa08), with its
//! text (0x1405baa40) centred at the group's anchor. The four setting rows
//! carry two choices each on group 0x1b (not chosen) or 0x1c (chosen),
//! attached to the row at the group's (LightPositionX, TextPositionY) plus
//! k × TextPositionX (FUN_1402f1c50).
//!
//! Input (FUN_1402ef830 on FUN_1402f9440's result): up and down move, past
//! either end only on a fresh press; the Camera row is skipped below
//! mission level 3 (FUN_1402f8f00 mask 0x40); left or right on a setting
//! row flips it; decide on Continue, Retry, Gummi Menu or World Map closes
//! with that choice (0x1405baa68), and cancel closes as Continue.
use crate::field_command_menu::Font;
use crate::sprite_player::{self, Id, Sprites, Text};
use crate::world_map_menu::Sheet;
use data::sprite_sequence::{Quad, Sequence};
use gummi::menu::pad;

const SEQ: usize = 1;
const IMAGE: usize = 0;
const ROWS: usize = 9;
const IDLE: [usize; ROWS] = [0x0e, 0x0f, 0x10, 0x11, 0x12, 0x13, 0x14, 0x15, 0x16];
const SELECTED: [usize; ROWS] = [0x02, 0x03, 0x04, 0x05, 0x06, 0x07, 0x08, 0x09, 0x0a];
/// The rows' texts: Continue, Retry, Advice Log, Rapid Fire, Vibration,
/// Y Axis, Camera, Gummi Menu, World Map.
pub const TEXTS: [u32; ROWS] = [
    0x36fb, 0x36fc, 0x48fc, 0x36fd, 0x48fd, 0x3700, 0x3703, 0x3706, 0x3707,
];
/// The setting rows' two choices (0x1405baa58): Semi-Auto / Full Auto,
/// ON / OFF, Normal / Reverse, Normal / Reverse.
pub const CHOICE_TEXTS: [[u32; 2]; 4] = [
    [0x36fe, 0x36ff],
    [0x48fe, 0x48ff],
    [0x3701, 0x3702],
    [0x3704, 0x3705],
];
const FIRST_SETTING: usize = 3;
const ADVICE: usize = 2;
const CAMERA: usize = 6;
const NOT_CHOSEN: usize = 0x1b;
const CHOSEN: usize = 0x1c;

/// System sounds (FUN_1402eb740 through 0x1405ba694): requests in se000,
/// which registers as bank 0.
pub mod sound {
    pub const OPEN: u32 = 3;
    pub const MOVE: u32 = 1;
    pub const DECIDE: u32 = 2;
    pub const CANCEL: u32 = 4;
    pub const REFUSED: u32 = 5;
}

/// The flight's settings (DAT_1409ba860 bits 0..2, copied into the menu's
/// bytes 0..2 at the open and back at the close by FUN_1401e2080), and the
/// vibration (config +0x41a4 bit 0, FUN_1402e53f0 / FUN_1402e5290).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Settings {
    /// Bit 0, Full Auto: the guns read the held fire button, not its press.
    pub rapid: bool,
    /// Bit 1: the stick's y is reversed (FUN_1401ffe80).
    pub y_reverse: bool,
    /// Bit 2: the camera view switch's shoulder buttons swap.
    pub camera_reverse: bool,
    /// The vibration is off.
    pub vibration_off: bool,
}

impl Settings {
    /// Setting row `row` (3..=6): whether its second choice is chosen.
    fn second(&self, row: usize) -> bool {
        match row {
            3 => self.rapid,
            4 => self.vibration_off,
            5 => self.y_reverse,
            _ => self.camera_reverse,
        }
    }

    fn flip(&mut self, row: usize) {
        match row {
            3 => self.rapid ^= true,
            4 => self.vibration_off ^= true,
            5 => self.y_reverse ^= true,
            _ => self.camera_reverse ^= true,
        }
    }
}

/// How the menu closed (the menu's byte 3, 0x1405baa68).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Choice {
    Continue,
    Retry,
    GummiMenu,
    WorldMap,
}

pub struct PauseMenu {
    sprites: Sprites,
    rows: [Id; ROWS],
    choices: [[Id; 2]; 4],
    pub cursor: usize,
    pub settings: Settings,
    /// Mission level 3 (FUN_140151ae0): the Camera row can be chosen.
    camera_open: bool,
    pub result: Option<Choice>,
    opened: bool,
}

impl PauseMenu {
    /// `texts` are the rows' messages, `choice_texts` the settings'.
    pub fn new(
        seqs: &[Sequence],
        texts: [Vec<u8>; ROWS],
        choice_texts: [[Vec<u8>; 2]; 4],
        settings: Settings,
        level: u8,
    ) -> Self {
        let seq = &seqs[SEQ];
        let mut sprites = Sprites::default();
        let size = |group: usize| {
            seq.groups
                .get(group)
                .map(|g| g.text_scale as f32)
                .filter(|s| *s > 0.)
                .unwrap_or(15.)
        };
        // FUN_1403006f0(·, 0x7533, 1, 0): the backdrop.
        sprites.create(seq, 0x7533, IMAGE, 0, None, None);
        let rows: [Id; ROWS] = std::array::from_fn(|k| {
            let group = if k == 0 { SELECTED[k] } else { IDLE[k] };
            let mut t = Text::new(texts[k].clone(), size(group));
            t.align = 2;
            t.group_position = false;
            t.keep_rgb = false;
            sprites.create(seq, 0x7534, IMAGE, group, None, Some(t))
        });
        let choices = std::array::from_fn(|s| {
            let row = FIRST_SETTING + s;
            let g = &seq.groups[IDLE[row].min(seq.groups.len() - 1)];
            let (x, y, step) = (
                g.light_position_x as f32,
                g.text_position_y as f32,
                g.text_position_x as f32,
            );
            std::array::from_fn(|k| {
                let mut t = Text::new(choice_texts[s][k].clone(), size(NOT_CHOSEN));
                t.align = 2;
                // Its colour is the group's: grey on 0x1b, yellow on 0x1c.
                t.keep_rgb = false;
                let id = sprites.create(seq, 0x7535, IMAGE, NOT_CHOSEN, None, Some(t));
                sprites.attach(id, rows[row]);
                sprites.get_mut(id).offset = [x + k as f32 * step, y];
                id
            })
        });
        let mut menu = Self {
            sprites,
            rows,
            choices,
            cursor: 0,
            settings,
            camera_open: level == 3,
            result: None,
            opened: false,
        };
        menu.show_settings(seq);
        menu
    }

    /// FUN_1402f1c50: each setting's chosen choice on 0x1c; the Camera
    /// row's both on 0x1b below level 3.
    fn show_settings(&mut self, seq: &Sequence) {
        for s in 0..4 {
            let row = FIRST_SETTING + s;
            let second = self.settings.second(row);
            let groups = if row == CAMERA && !self.camera_open {
                [NOT_CHOSEN; 2]
            } else if second {
                [NOT_CHOSEN, CHOSEN]
            } else {
                [CHOSEN, NOT_CHOSEN]
            };
            for (id, group) in self.choices[s].into_iter().zip(groups) {
                if self.sprites.get(id).player.group != group {
                    self.sprites.set(seq, id, group, None);
                }
            }
        }
    }

    fn skipped(&self, row: usize) -> bool {
        row == CAMERA && !self.camera_open
    }

    /// Up or down: repeats while held, past either end only on a fresh
    /// press; a skipped row is passed over.
    fn step(&mut self, pressed: u64, repeat: u64) -> bool {
        let down = repeat & pad::DOWN != 0;
        if !down && repeat & pad::UP == 0 {
            return false;
        }
        let wrap = pressed & if down { pad::DOWN } else { pad::UP } != 0;
        let mut at = self.cursor;
        loop {
            at = match (down, at) {
                (true, a) if a + 1 < ROWS => a + 1,
                (true, _) if wrap => 0,
                (false, 0) if wrap => ROWS - 1,
                (false, a) if a > 0 => a - 1,
                _ => return false,
            };
            if !self.skipped(at) {
                break;
            }
        }
        self.cursor = at;
        true
    }

    /// One frame; returns the sound requests.
    pub fn tick(&mut self, seqs: &[Sequence], pressed: u64, repeat: u64) -> Vec<u32> {
        let seq = &seqs[SEQ];
        let mut out = Vec::new();
        if !self.opened {
            self.opened = true;
            out.push(sound::OPEN);
        } else if self.result.is_none() {
            let setting = (FIRST_SETTING..FIRST_SETTING + 4).contains(&self.cursor);
            let before = self.cursor;
            if pressed & pad::DECIDE != 0 {
                let choice = match self.cursor {
                    0 => Some(Choice::Continue),
                    1 => Some(Choice::Retry),
                    7 => Some(Choice::GummiMenu),
                    8 => Some(Choice::WorldMap),
                    _ => None,
                };
                match choice {
                    Some(c) => {
                        out.push(sound::DECIDE);
                        self.result = Some(c);
                    }
                    // [Not built] The Advice Log's page (FUN_1402ef430,
                    // sprites 0x755d / 0x755e, message 0x4903).
                    None if self.cursor == ADVICE => {}
                    None => out.push(sound::REFUSED),
                }
            } else if pressed & pad::CANCEL != 0 {
                out.push(sound::CANCEL);
                self.result = Some(Choice::Continue);
            } else if setting && pressed & (pad::LEFT | pad::RIGHT) != 0 {
                out.push(sound::MOVE);
                self.settings.flip(self.cursor);
                self.show_settings(seq);
            } else if self.step(pressed, repeat) {
                out.push(sound::MOVE);
                self.sprites.set(seq, self.rows[before], IDLE[before], None);
                self.sprites
                    .set(seq, self.rows[self.cursor], SELECTED[self.cursor], None);
            }
        }
        self.sprites.update(seq);
        out
    }

    pub fn draw(&self, seqs: &[Sequence], font: &Font) -> Vec<(Sheet, Vec<Quad>)> {
        self.sprites
            .draw(&seqs[SEQ], font)
            .into_iter()
            .map(|(sheet, quads)| {
                (
                    match sheet {
                        sprite_player::Sheet::Art(i) => Sheet::Image(i),
                        sprite_player::Sheet::Font => Sheet::Font,
                        sprite_player::Sheet::Icon => Sheet::Icon,
                    },
                    quads,
                )
            })
            .collect()
    }
}

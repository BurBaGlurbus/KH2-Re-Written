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
//!
//! Decide on Advice Log opens its page (FUN_1402ef430) on SEQD 0: the
//! title window (0x755d, groups 7 -> 8, message 0x4903), the page window
//! (0x755e, groups 10 -> 11, message 0x4906 and the page's number as
//! "%02d") and the page's picture (0x755f, groups 1 -> 2, its texture
//! `gumibattle/advice/<lang>/advice_%03d.imz`). The pages are
//! `gumibattle/advice.bin`'s ([`advice_pages`]).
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
/// The Advice Log's SEQD and groups: (open, idle, close).
const ADVICE_SEQ: usize = 0;
const ADVICE_TITLE: [usize; 3] = [7, 8, 9];
const ADVICE_PAGE: [usize; 3] = [10, 11, 0xc];
const ADVICE_PICTURE: [usize; 3] = [1, 2, 3];
/// The sheet number the page's picture draws on ([`Sheet::Image`]); the
/// caller binds it to the loaded picture.
pub const PICTURE_SHEET: usize = 0x755f;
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

    /// From DAT_1409ba860's bits 0..2; the vibration is the config's.
    pub fn from_bits(bits: u8, vibration_off: bool) -> Self {
        Self {
            rapid: bits & 1 != 0,
            y_reverse: bits & 2 != 0,
            camera_reverse: bits & 4 != 0,
            vibration_off,
        }
    }

    /// DAT_1409ba860's bits 0..2.
    pub fn bits(&self) -> u8 {
        u8::from(self.rapid) | u8::from(self.y_reverse) << 1 | u8::from(self.camera_reverse) << 2
    }
}

/// One page of the Advice Log: its picture's number (`advice_%03d.imz`)
/// and the number its page window shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AdvicePage {
    pub id: u8,
    pub key: i8,
}

/// FUN_1402f0e20's page list from `gumibattle/advice.bin` (a count at +4,
/// 0x40-byte records from +8: +0 id, +4 kind, +0x14 page number): the
/// records of kind 0, or whose id's bit is set in DAT_1409ba868
/// (`unlocked`), one per page number, in rising page order.
pub fn advice_pages(bytes: &[u8], unlocked: impl Fn(u32) -> bool) -> Vec<AdvicePage> {
    let word = |at: usize| {
        bytes
            .get(at..at + 4)
            .map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    };
    let count = word(4).unwrap_or(0) as usize;
    let mut pages: Vec<AdvicePage> = Vec::new();
    for k in 0..count {
        let at = 8 + k * 0x40;
        let (Some(id), Some(kind), Some(key)) = (word(at), word(at + 4), word(at + 0x14)) else {
            break;
        };
        if kind != 0 && !unlocked(id) {
            continue;
        }
        let page = AdvicePage {
            id: id as u8,
            key: key as u8 as i8,
        };
        if pages.iter().all(|p| p.key != page.key) {
            pages.push(page);
        }
    }
    // The exe's exchange sort, rising by the signed page number.
    pages.sort_by_key(|p| p.key);
    pages
}

/// The Advice Log page while it is up.
struct Advice {
    sprites: Sprites,
    title: Id,
    page: Id,
    picture: Option<Id>,
    index: usize,
    /// The page whose picture is wanted next (DAT_140bee490 +10).
    want: Option<usize>,
    closing: bool,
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
    /// The Advice Log's pages, title (0x4903) and page label (0x4906).
    pages: Vec<AdvicePage>,
    advice_texts: [Vec<u8>; 2],
    advice: Option<Advice>,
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
            pages: Vec::new(),
            advice_texts: [Vec::new(), Vec::new()],
            advice: None,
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

    /// The Advice Log's pages and its two texts (title 0x4903, page label
    /// 0x4906).
    pub fn set_advice(&mut self, pages: Vec<AdvicePage>, title: Vec<u8>, label: Vec<u8>) {
        self.pages = pages;
        self.advice_texts = [title, label];
    }

    /// The Advice Log page's picture to load now (`advice_%03d.imz`): a
    /// page is wanted and the last picture has faded out.
    pub fn picture_wanted(&self) -> Option<u8> {
        let a = self.advice.as_ref()?;
        if a.closing || a.picture.is_some_and(|p| a.sprites.alive(p)) {
            return None;
        }
        Some(self.pages.get(a.want?)?.id)
    }

    /// The wanted picture is loaded (FUN_1402ef1d0): it opens on group 1.
    pub fn picture_loaded(&mut self, seqs: &[Sequence]) {
        let seq = &seqs[ADVICE_SEQ];
        if let Some(a) = self.advice.as_mut() {
            a.want = None;
            a.picture = Some(a.sprites.create(
                seq,
                0x755f,
                PICTURE_SHEET,
                ADVICE_PICTURE[0],
                Some(ADVICE_PICTURE[1]),
                None,
            ));
        }
    }

    /// The page window's text: 0x4906 and the page number as "%02d"
    /// (FUN_1402f1af0).
    fn page_text(&self, index: usize) -> Vec<u8> {
        let mut t = self.advice_texts[1].clone();
        let key = self.pages.get(index).map_or(0, |p| p.key);
        t.extend(crate::pause_menu::encode_number(&format!("{key:02}")));
        t
    }

    /// Decide on Advice Log (FUN_1402ef830, row 2): the title and page
    /// windows open and the first page is wanted.
    fn open_advice(&mut self, seqs: &[Sequence]) {
        if self.pages.is_empty() {
            return;
        }
        let seq = &seqs[ADVICE_SEQ];
        let mut sprites = Sprites::default();
        let text = |bytes: Vec<u8>| {
            let mut t = Text::new(bytes, 15.);
            t.align = 2;
            t.group_position = false;
            t
        };
        let title = sprites.create(
            seq,
            0x755d,
            IMAGE,
            ADVICE_TITLE[0],
            Some(ADVICE_TITLE[1]),
            Some(text(self.advice_texts[0].clone())),
        );
        let page = sprites.create(
            seq,
            0x755e,
            IMAGE,
            ADVICE_PAGE[0],
            Some(ADVICE_PAGE[1]),
            Some(text(self.page_text(0))),
        );
        self.advice = Some(Advice {
            sprites,
            title,
            page,
            picture: None,
            index: 0,
            want: Some(0),
            closing: false,
        });
    }

    /// FUN_1402ef430 for one frame: up / down five pages, left / right one
    /// (past the first or last to the other end, or to the end first),
    /// cancel closes the windows and the picture back to the list.
    fn advice_tick(&mut self, seqs: &[Sequence], pressed: u64, repeat: u64, out: &mut Vec<u32>) {
        let seq = &seqs[ADVICE_SEQ];
        let count = self.pages.len();
        let Some(a) = self.advice.as_mut() else {
            return;
        };
        if a.closing {
            a.sprites.update(seq);
            let gone = [Some(a.title), Some(a.page), a.picture]
                .into_iter()
                .flatten()
                .all(|id| !a.sprites.alive(id));
            if gone {
                self.advice = None;
            }
            return;
        }
        // State 0: a press skips the windows' opening.
        if repeat & 0xf8 != 0 {
            for (id, groups) in [(a.title, ADVICE_TITLE), (a.page, ADVICE_PAGE)] {
                if a.sprites.get(id).player.group == groups[0] {
                    a.sprites.set(seq, id, groups[1], None);
                }
            }
        }
        let step: i64 = if pressed & pad::UP != 0 {
            -5
        } else if pressed & pad::DOWN != 0 {
            5
        } else if pressed & pad::LEFT != 0 {
            -1
        } else if pressed & pad::RIGHT != 0 {
            1
        } else {
            0
        };
        if step != 0 {
            out.push(sound::MOVE);
            let (cur, n) = (a.index as i64, count as i64);
            let to = cur + step;
            a.index = if to < 0 {
                if cur == 0 { n - 1 } else { 0 }
            } else if to < n {
                to
            } else if cur < n - 1 {
                n - 1
            } else {
                0
            } as usize;
            a.want = Some(a.index);
            if let Some(p) = a.picture {
                a.sprites.close(seq, p, ADVICE_PICTURE[2]);
            }
            let index = a.index;
            let text = self.page_text(index);
            if let Some(a) = self.advice.as_mut()
                && let Some(t) = a.sprites.get_mut(a.page).text.as_mut()
            {
                t.bytes = text;
            }
        } else if pressed & pad::CANCEL != 0 {
            out.push(sound::CANCEL);
            a.closing = true;
            a.sprites.close(seq, a.title, ADVICE_TITLE[2]);
            a.sprites.close(seq, a.page, ADVICE_PAGE[2]);
            if let Some(p) = a.picture {
                a.sprites.close(seq, p, ADVICE_PICTURE[2]);
            }
        }
        if let Some(a) = self.advice.as_mut() {
            a.sprites.update(seq);
        }
    }

    /// The Advice Log is up.
    pub fn advice_open(&self) -> bool {
        self.advice.is_some()
    }

    /// The page shown (its place in the list), while the Advice Log is up.
    pub fn advice_index(&self) -> Option<usize> {
        self.advice.as_ref().map(|a| a.index)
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
        } else if self.advice.is_some() {
            self.advice_tick(seqs, pressed, repeat, &mut out);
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
                    None if self.cursor == ADVICE => {
                        out.push(sound::DECIDE);
                        self.open_advice(seqs);
                    }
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
        let advice = self
            .advice
            .as_ref()
            .map(|a| a.sprites.draw(&seqs[ADVICE_SEQ], font))
            .unwrap_or_default();
        self.sprites
            .draw(&seqs[SEQ], font)
            .into_iter()
            .chain(advice)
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

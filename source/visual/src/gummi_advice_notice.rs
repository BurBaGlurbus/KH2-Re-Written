//! The Gummi advice notice (DAT_14072c8b8, update FUN_14023c980): the
//! picture of an advice page the flight's opening shows once
//! (`gummi::advice::pick`). FUN_14023ccc0 loads
//! `gumibattle/advice/<lang>/advice.lad` (one SEQD, its sprites on image 0)
//! with the page's `advice_%03d.imz` as that image; FUN_14023cee0 shows it:
//! group 4 appears with sound 0xf3729, group 5 holds, and a close request
//! (FUN_14023c8d0) taken once group 5 runs plays group 6 with sound
//! 0xf3730, then the window is freed.
//!
//! [Not built] The button glyph part (groups 13 to 15) and its labels
//! (FUN_14023c680) come from a help-text table by the picture's name
//! (FUN_1402f02e0, DAT_140bee3e8) that was not found among the installed
//! files; the opening's records carry no message (+0x10), so no text is
//! drawn either.
use crate::field_command_menu::Font;
use crate::sprite_player::{self, Id, Sprites};
use crate::world_map_menu::Sheet;
use data::sprite_sequence::{Quad, Sequence};

const SEQ: usize = 0;
const APPEAR: usize = 4;
const SHOWN: usize = 5;
const CLOSE: usize = 6;

#[derive(Default)]
pub struct AdviceNotice {
    sprites: Sprites,
    /// +0x18: 0 none, 2 to show, 3 shown, 4 to close, 5 closing.
    state: u8,
    panel: Option<Id>,
    /// +0x2c: a close was asked for.
    closing: bool,
    in_loop: bool,
}

impl AdviceNotice {
    /// Showing, or closing (FUN_14023cc60 answers false).
    pub fn is_open(&self) -> bool {
        self.state != 0
    }

    /// FUN_14023cee0 once the files are in (its state 1 to 2).
    pub fn show(&mut self) {
        self.state = 2;
    }

    /// FUN_14023c8d0.
    pub fn close(&mut self) {
        self.closing = true;
    }

    /// One frame of FUN_14023c980; the sounds it plays.
    pub fn tick(&mut self, seqs: &[Sequence]) -> Vec<u32> {
        let Some(seq) = seqs.get(SEQ) else {
            return Vec::new();
        };
        let mut sounds = Vec::new();
        match self.state {
            2 => {
                self.panel = Some(self.sprites.create(seq, 1, 0, APPEAR, None, None));
                sounds.push(gummi::advice::NOTICE_SOUND);
                self.state = 3;
            }
            3 => {
                if let Some(p) = self.panel
                    && !self.in_loop
                    && self.sprites.done(p)
                {
                    self.sprites.set(seq, p, SHOWN, None);
                    self.in_loop = true;
                }
                if self.in_loop && self.closing {
                    self.closing = false;
                    self.state = 4;
                }
            }
            4 => {
                if let Some(p) = self.panel {
                    self.sprites.close(seq, p, CLOSE);
                }
                sounds.push(gummi::advice::NOTICE_CLOSE_SOUND);
                self.state = 5;
            }
            5 if self.panel.is_none_or(|p| !self.sprites.alive(p)) => {
                *self = Self::default();
            }
            _ => {}
        }
        self.sprites.update(seq);
        sounds
    }

    /// The picture's quads, on [`Sheet::Image`] 0.
    pub fn draw(&self, seqs: &[Sequence], font: &Font) -> Vec<(Sheet, Vec<Quad>)> {
        let Some(seq) = seqs.get(SEQ) else {
            return Vec::new();
        };
        self.sprites
            .draw(seq, font)
            .into_iter()
            .map(|(s, q)| {
                let sheet = match s {
                    sprite_player::Sheet::Art(i) => Sheet::Image(i),
                    sprite_player::Sheet::Font => Sheet::Font,
                    sprite_player::Sheet::Icon => Sheet::Icon,
                };
                (sheet, q)
            })
            .collect()
    }
}

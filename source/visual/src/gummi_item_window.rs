//! The Gummi flight's item window (HUD +0x2a8, update FUN_140233580) on
//! SEQD 8 of `gumibattle/sprite/<lang>/sprite.bar`: a treasure picked up in
//! flight (FUN_140233820), a rank prize or the first clear's prize the
//! result hands out (FUN_1402337d0 / FUN_140233870). It shows the item's
//! kind icon and, 0x12 right of it, its name (FUN_140211690) at the panel's
//! text place for 120 frames, then plays its close.
//!
//! Opening one while another is up frees the old panel and starts anew
//! (FUN_140233820).
use crate::field_command_menu::Font;
use crate::sprite_player::{self, Id, Sprites};
use crate::world_map_menu::Sheet;
use data::sprite_sequence::{Quad, Sequence};
use gummi::treasure::Notice;

const SEQ: usize = 8;
/// FUN_140211690: the name sits this far right of the kind's icon.
const NAME_X: f32 = 18.;

#[derive(Default)]
pub struct ItemWindow {
    sprites: Sprites,
    /// +0x18: 0 closed, 1 to open, 2 shown, 3 to close, 4 closing.
    state: u8,
    panel: Option<Id>,
    notice: Option<Notice>,
    /// +0x14: the frames left shown.
    timer: f32,
    /// The item's kind icon (FUN_140209340) and name.
    icon: Vec<u8>,
    name: Vec<u8>,
}

impl ItemWindow {
    /// Up (or opening, or closing).
    pub fn is_open(&self) -> bool {
        self.state != 0
    }

    /// Shown and not yet closing (FUN_140233720 answers 1).
    pub fn showing(&self) -> bool {
        matches!(self.state, 1 | 2)
    }

    /// FUN_140233820 (and the prize openers): a window still up is freed,
    /// and this one starts with 120 frames to show.
    pub fn open(&mut self, notice: Notice, icon: Vec<u8>, name: Vec<u8>) {
        if let Some(p) = self.panel.take() {
            self.sprites.kill(p);
        }
        self.notice = Some(notice);
        self.icon = icon;
        self.name = name;
        self.timer = gummi::treasure::NOTICE_FRAMES;
        self.state = 1;
    }

    /// One frame of FUN_140233580, `dt` frames long.
    pub fn tick(&mut self, seqs: &[Sequence], dt: f32) {
        let (Some(seq), Some(notice)) = (seqs.get(SEQ), self.notice) else {
            return;
        };
        let [appear, shown, close] = notice.groups().map(|g| g as usize);
        match self.state {
            1 => {
                self.panel = Some(self.sprites.create(seq, 1, SEQ, appear, None, None));
                self.state = 2;
            }
            2 => {
                if let Some(p) = self.panel
                    && self.sprites.done(p)
                {
                    self.sprites.set(seq, p, shown, None);
                }
                self.timer -= dt;
                if self.timer <= 0. {
                    self.state = 3;
                }
            }
            3 => {
                if let Some(p) = self.panel {
                    self.sprites.close(seq, p, close);
                }
                self.state = 4;
            }
            4 if self.panel.is_none_or(|p| !self.sprites.alive(p)) => {
                self.panel = None;
                self.state = 0;
            }
            _ => {}
        }
        self.sprites.update(seq);
    }

    /// The panel and, while it is shown, the item at its text place
    /// (FUN_1401f39c0's place, FUN_1401f3a40's size, FUN_1401f3920's
    /// colour).
    pub fn draw(&self, seqs: &[Sequence], font: &Font) -> Vec<(Sheet, Vec<Quad>)> {
        let Some(seq) = seqs.get(SEQ) else {
            return Vec::new();
        };
        let mut out: Vec<(Sheet, Vec<Quad>)> = self
            .sprites
            .draw(seq, font)
            .into_iter()
            .map(|(s, q)| (sheet(s), q))
            .collect();
        let Some(panel) = self.panel.filter(|_| self.state == 2) else {
            return out;
        };
        let s = self.sprites.get(panel);
        let g = &seq.groups[s.player.group];
        let base = self.sprites.context(panel);
        let at = [
            base[0] + g.light_position_x as f32,
            base[1] + g.text_position_y as f32,
        ];
        let size = g.text_scale as f32;
        let size = if size > 0. { size } else { 15. };
        for (bytes, x) in [(&self.icon, at[0]), (&self.name, at[0] + NAME_X)] {
            let q =
                sprite_player::text_quads(bytes, [x, at[1]], size, 0, 0., s.ctx_color, true, font);
            out.push((Sheet::Font, q.glyphs));
            if !q.icons.is_empty() {
                out.push((Sheet::Icon, q.icons));
            }
        }
        out
    }
}

fn sheet(s: sprite_player::Sheet) -> Sheet {
    match s {
        sprite_player::Sheet::Art(i) => Sheet::Image(i),
        sprite_player::Sheet::Font => Sheet::Font,
        sprite_player::Sheet::Icon => Sheet::Icon,
    }
}

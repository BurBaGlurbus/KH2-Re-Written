//! The Gummi advice notice (DAT_14072c8b8, update FUN_14023c980): the
//! picture of an advice page the flight's opening shows once
//! (`gummi::advice::pick`). FUN_14023ccc0 loads
//! `gumibattle/advice/<lang>/advice.lad` (one SEQD, its sprites on image 0)
//! with the page's `advice_%03d.imz` as that image; FUN_14023cee0 shows it:
//! group 4 appears with sound 0xf3729, group 5 holds, and a close request
//! (FUN_14023c8d0) taken once group 5 runs plays group 6 with sound
//! 0xf3730, then the window is freed.
//!
//! While shown, a record's message (+0x10) is drawn at the panel's context,
//! centred (FUN_14023c680), half a line lower when it has one line.
//!
//! [Not built] The button glyph part (groups 13 to 15) and its labels
//! (FUN_14023c680) come from a help-text table by the picture's name
//! (FUN_1402f02e0, DAT_140bee3e8) that was not found among the installed
//! files.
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
    /// The record's message, or none.
    text: Vec<u8>,
}

/// An advice page's picture (`gumibattle/advice/<lang>/advice_%03d.imz`,
/// FUN_1402ef430's and FUN_14023ccc0's name) as stored: the remaster's
/// picture (bytes, declared length) and the original IMGD's width, or the
/// original IMGD when there is no remaster one.
pub enum StoredPicture {
    Hd(Vec<u8>, usize, u16),
    Original(Vec<u8>),
}

/// A decoded picture: RGBA, size, HD texels per original texel.
pub struct Picture {
    pub rgba: Vec<u8>,
    pub size: [u32; 2],
    pub scale: f32,
}

/// Advice `id`'s picture, kept encoded until shown.
pub fn stored_picture(library: &mut data::path_lookup::Library, id: u32) -> Option<StoredPicture> {
    let name = format!("gumibattle/advice/us/advice_{id:03}.imz");
    let bytes = library.read(&name).ok()?;
    let imgd = data::menu_layout::read_imgz(&bytes)
        .ok()?
        .into_iter()
        .next()?;
    let width = data::image_structure::read_imgd_header(imgd).ok()?.width;
    match library
        .read_replacements(&name)
        .ok()
        .and_then(|mut r| r.pop())
    {
        Some(r) => Some(StoredPicture::Hd(
            r.bytes,
            r.metadata.declared_decompressed_length as usize,
            width,
        )),
        None => Some(StoredPicture::Original(imgd.to_vec())),
    }
}

impl StoredPicture {
    pub fn decode(&self) -> Option<Picture> {
        match self {
            Self::Hd(bytes, length, width) => {
                let d = data::hd_image::decode_hd_image(bytes, *length).ok()?;
                Some(Picture {
                    scale: (d.width as f32 / f32::from((*width).max(1))).max(1.),
                    size: [d.width, d.height],
                    rgba: d.pixels_rgba,
                })
            }
            Self::Original(imgd) => {
                let (w, h, rgba) = data::imgd_write::rgba(imgd).ok()?;
                Some(Picture {
                    rgba,
                    size: [w, h],
                    scale: 1.,
                })
            }
        }
    }
}

impl AdviceNotice {
    /// Showing, or closing (FUN_14023cc60 answers false).
    pub fn is_open(&self) -> bool {
        self.state != 0
    }

    /// FUN_14023cee0 once the files are in (its state 1 to 2), with the
    /// record's message (empty for none).
    pub fn show(&mut self, text: Vec<u8>) {
        self.text = text;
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

    /// The picture's quads, on [`Sheet::Image`] 0, and while shown the
    /// message.
    pub fn draw(&self, seqs: &[Sequence], font: &Font) -> Vec<(Sheet, Vec<Quad>)> {
        let Some(seq) = seqs.get(SEQ) else {
            return Vec::new();
        };
        let mut out: Vec<(Sheet, Vec<Quad>)> = self
            .sprites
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
            .collect();
        let Some(panel) = self
            .panel
            .filter(|_| self.state == 3 && !self.text.is_empty())
        else {
            return out;
        };
        // FUN_1401f39c0's place is the panel's context (the layout's
        // context part, which slides up and fades in with the panel), its
        // size the group's (FUN_140192e20) and its colour the context's
        // (FUN_140192b00).
        let s = self.sprites.get(panel);
        let g = &seq.groups[s.player.group];
        let base = self.sprites.context(panel);
        let size = g.text_scale as f32;
        let size = if size > 0. { size } else { 15. };
        // [I] FUN_1403ae670's measured height of one line taken as the
        // size.
        let lines = self.text.iter().filter(|&&b| b == 0x02).count() + 1;
        let down = if lines < 2 {
            (size as i32 >> 1) as f32
        } else {
            0.
        };
        let at = [base[0], base[1] + down];
        let q = sprite_player::text_quads(&self.text, at, size, 2, 0., s.ctx_color, true, font);
        out.push((Sheet::Font, q.glyphs));
        if !q.icons.is_empty() {
            out.push((Sheet::Icon, q.icons));
        }
        out
    }
}

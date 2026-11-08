//! dk::INFORMATION_WINDOW (vtable 0x1405b2430): the information bar, HUD
//! slot 1 (sub-slot 0), priority 8000, raised by FUN_14017b710 — the
//! mission objective when a mission starts (FUN_1403a3fd0), a re-show
//! (FUN_1403a3f60) and one object class's message ring.
//!
//! Open (FUN_14018dcd0): the `gaug` sheet, x origin −85; the bar plays
//! group 0 then its queued loop 1, a second sprite group 0 then 2; the bar
//! registers group 0's ui_padding (45) in slot 1. Every text set
//! (FUN_14018dde0) plays se000 #34, measures the text at scale 1 and starts
//! the scroll at the group's light_position_x with a 180-tick hold.
//!
//! Per tick (FUN_14018df70): the y eases to the stack; the text shows once
//! the bar has switched to its loop; the hold counts down, then the text
//! scrolls left 0.5 a tick until it has moved its own width, then the bar
//! closes on group 3 (the second sprite hides) and its end removes it. A new
//! text while open replaces the old at once (FUN_14018deb0) and re-opens a
//! closing bar.
//!
//! Draw (FUN_14017b040 / FUN_14016ae30): bar, then the text clipped to
//! the scissor x 0..189 of the 16:9 canvas (layout −85..104) and y
//! +0x2c..+0x2c+63, font 0 size 15, RGB 229 with the bar's alpha, at
//! scroll + context x + light_position_x − 85 and y + context y +
//! text_position_y.
use crate::field_command_menu::Font;
use crate::gauge::Draw;
use crate::hud_slots::{self, HudSlots};
use crate::sprite_player::{text_quads, text_width};
use data::sprite_sequence::{Modifiers, Player, Quad, Sequence};

const SLOT: usize = 1;
const ORIGIN: f32 = -85.;
const OPEN: usize = 0;
const LOOP: usize = 1;
const SECOND_LOOP: usize = 2;
const CLOSE: usize = 3;
/// se000 #34 (FUN_1401dd170(0x22)).
pub const SE_TEXT: u32 = 34;
/// +0x4a0's start (0x43340000) and the scroll per tick (DAT_140623a4c).
const HOLD: f32 = 180.;
const SCROLL: f32 = 0.5;
/// FUN_14016aa50: the group's text_scale, or 15 when it has none.
const TEXT_SIZE: f32 = 15.;
const TEXT_RGB: f32 = 229. / 128.;
/// FUN_140160bd0(x, y, 360 − 170, 0x40): canvas x 0..189, 64 rows.
const CLIP_X: [f32; 2] = [ORIGIN, ORIGIN + 190.];
const CLIP_H: f32 = 64.;
/// The text is measured at scale 1 (FUN_1403aed80).
const MEASURE_SIZE: f32 = 18.;

/// A sprite with one queued group (dk::Sprite +0x1d8) and the "switched"
/// byte (+0x1f0) its step sets on taking the queued group.
struct Sprite {
    player: Player,
    queued: Option<usize>,
    switched: bool,
    alive: bool,
    shown: bool,
}

impl Sprite {
    fn new(seq: &Sequence, group: usize, queued: Option<usize>) -> Self {
        Self {
            player: Player::new(seq, group),
            queued,
            switched: false,
            alive: true,
            shown: true,
        }
    }

    /// FUN_14016b270.
    fn set(&mut self, seq: &Sequence, group: usize, queued: Option<usize>) {
        self.player = Player::new(seq, group);
        self.queued = queued;
        self.switched = false;
        self.alive = true;
    }

    /// FUN_14016b3c0: a finished one-shot takes the queued group or dies.
    fn step(&mut self, seq: &Sequence) {
        if !self.alive {
            return;
        }
        self.player.update(seq, 1.);
        if self.player.finished() {
            match self.queued.take() {
                Some(g) => {
                    self.player = Player::new(seq, g);
                    self.switched = true;
                }
                None => self.alive = false,
            }
        }
    }
}

struct Open {
    text: Vec<u8>,
    bar: Sprite,
    second: Sprite,
    /// +0x49c bit 0 / bit 1.
    closing: bool,
    shown: bool,
    hold: f32,
    /// +0x240 and +0x498.
    scroll: f32,
    end: f32,
    y: f32,
    whole: i32,
}

#[derive(Default)]
pub struct InfoBar {
    open: Option<Open>,
}

impl InfoBar {
    pub fn is_open(&self) -> bool {
        self.open.is_some()
    }

    pub fn text(&self) -> Option<&[u8]> {
        self.open
            .as_ref()
            .filter(|o| !o.closing)
            .map(|o| o.text.as_slice())
    }

    /// FUN_14018dde0: returns the sound to play.
    fn set_text(o: &mut Open, seq: &Sequence, font: &Font) -> u32 {
        o.shown = false;
        o.second.shown = true;
        let lx = seq.groups[OPEN].light_position_x as f32;
        let w = text_width(&o.text, MEASURE_SIZE, font);
        o.end = lx - w;
        o.scroll = lx;
        o.hold = HOLD;
        SE_TEXT
    }

    /// FUN_14017b710: open the bar, or replace its text (FUN_14018deb0).
    /// Returns the se000 sound to play.
    pub fn show(
        &mut self,
        seq: &Sequence,
        slots: &mut HudSlots,
        font: &Font,
        text: Vec<u8>,
    ) -> Option<u32> {
        if seq.groups.len() <= CLOSE {
            return None;
        }
        if let Some(o) = self.open.as_mut().filter(|o| o.bar.alive) {
            o.text = text;
            if !o.closing {
                o.bar.set(seq, LOOP, None);
                o.second.set(seq, SECOND_LOOP, None);
                let se = Self::set_text(o, seq, font);
                o.shown = true;
                return Some(se);
            }
            let se = Self::set_text(o, seq, font);
            o.bar.set(seq, OPEN, Some(LOOP));
            o.second.set(seq, OPEN, Some(SECOND_LOOP));
            o.closing = false;
            return Some(se);
        }
        slots.register(SLOT, 0, seq.groups[OPEN].ui_padding as i16);
        let y = slots.stack(SLOT, 0);
        let mut o = Open {
            text,
            bar: Sprite::new(seq, OPEN, Some(LOOP)),
            second: Sprite::new(seq, OPEN, Some(SECOND_LOOP)),
            closing: false,
            shown: false,
            hold: 0.,
            scroll: 0.,
            end: 0.,
            y: y as f32,
            whole: y,
        };
        let se = Self::set_text(&mut o, seq, font);
        self.open = Some(o);
        Some(se)
    }

    /// FUN_14017af80 with the bar's text: start the close.
    pub fn close(&mut self, seq: &Sequence) {
        if let Some(o) = self.open.as_mut().filter(|o| !o.closing) {
            Self::start_close(o, seq);
        }
    }

    fn start_close(o: &mut Open, seq: &Sequence) {
        o.closing = true;
        o.text.clear();
        o.bar.set(seq, CLOSE, None);
        o.second.shown = false;
    }

    /// The two sprites' steps, then FUN_14018df70.
    pub fn update(&mut self, seq: &Sequence, slots: &mut HudSlots) {
        let Some(o) = self.open.as_mut() else { return };
        o.bar.step(seq);
        o.second.step(seq);
        hud_slots::ease(&mut o.y, &mut o.whole, slots.stack(SLOT, 0));
        if !o.bar.alive {
            self.open = None;
            slots.release(SLOT, 0);
            return;
        }
        if o.closing {
            return;
        }
        if o.bar.switched && !o.shown {
            o.shown = true;
        }
        if o.shown {
            if o.hold > 0. {
                o.hold -= 1.;
            } else {
                o.scroll -= SCROLL;
                if o.scroll < o.end {
                    Self::start_close(o, seq);
                }
            }
        }
    }

    pub fn draw(&self, seq: &Sequence, font: &Font, sheet: usize, font_sheet: usize) -> Vec<Draw> {
        let Some(o) = self.open.as_ref() else {
            return Vec::new();
        };
        let m = Modifiers::default();
        let y = o.whole as f32;
        let mut out = vec![Draw::Quads {
            quads: seq.quads(&o.bar.player, [ORIGIN, y], &m),
            z: 0,
            sheet,
        }];
        // [I] The second sprite draws under the text: it is made after the
        // bar at the same priority, and its black pieces would otherwise
        // hide the text.
        if o.second.alive && o.second.shown {
            out.push(Draw::Quads {
                quads: seq.quads(&o.second.player, [ORIGIN, y], &m),
                z: 0,
                sheet,
            });
        }
        if !o.shown || o.closing {
            return out;
        }
        let g = &seq.groups[o.bar.player.group];
        let ctx = seq.child_context(&o.bar.player, &m).unwrap_or([0.; 2]);
        let alpha = seq
            .context_color(&o.bar.player, &m)
            .map_or(1., |c| c[3].min(1.));
        let lx = seq.groups[OPEN].light_position_x as f32;
        let at = [
            o.scroll + ctx[0] + lx + ORIGIN,
            y + ctx[1] + g.text_position_y as f32,
        ];
        let rgba = [TEXT_RGB, TEXT_RGB, TEXT_RGB, alpha];
        let q = text_quads(&o.text, at, TEXT_SIZE, 0, 0., rgba, false, font);
        let clip = [CLIP_X[0], y, CLIP_X[1], y + CLIP_H];
        out.push(Draw::Quads {
            quads: q.glyphs.iter().filter_map(|q| clip_quad(q, clip)).collect(),
            z: 0,
            sheet: font_sheet,
        });
        out
    }
}

/// An upright quad cut to `[left, top, right, bottom]`, its texture
/// coordinates cut in proportion (the scissor rect).
pub fn clip_quad(q: &Quad, clip: [f32; 4]) -> Option<Quad> {
    let [l, t] = q.corners[0];
    let [r, b] = q.corners[3];
    let (cl, ct, cr, cb) = (
        l.max(clip[0]),
        t.max(clip[1]),
        r.min(clip[2]),
        b.min(clip[3]),
    );
    if cl >= cr || ct >= cb {
        return None;
    }
    if (cl, ct, cr, cb) == (l, t, r, b) {
        return Some(*q);
    }
    let [u0, v0, u1, v1] = q.uv.map(|v| v as f32);
    let u = |x: f32| (u0 + (u1 - u0) * (x - l) / (r - l)).round() as i32;
    let v = |y: f32| (v0 + (v1 - v0) * (y - t) / (b - t)).round() as i32;
    let mut out = *q;
    out.corners = [[cl, ct], [cr, ct], [cl, cb], [cr, cb]];
    out.uv = [u(cl), v(ct), u(cr), v(cb)];
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_glyph_is_cut_at_the_scissor_with_its_texture() {
        let q = Quad {
            corners: [[-90., 10.], [-72., 10.], [-90., 34.], [-72., 34.]],
            uv: [0, 0, 18, 24],
            colors: [[1.; 4]; 4],
            blend: 0,
        };
        let c = clip_quad(&q, [-85., 0., 105., 64.]).unwrap();
        assert_eq!(c.corners[0], [-85., 10.]);
        assert_eq!(c.uv, [5, 0, 18, 24]);
        assert!(clip_quad(&q, [-60., 0., 105., 64.]).is_none());
        assert_eq!(clip_quad(&q, [-100., 0., 0., 64.]).unwrap().uv, q.uv);
    }
}

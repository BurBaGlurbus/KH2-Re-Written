//! The Gummi flight's HUD on `gumibattle/sprite/<lang>/sprite.bar` (the
//! sprite set the result panel uses; gb::SPRITE players, FUN_1401f3460(sys,
//! seq, group)), from the HUD task FUN_140211970:
//! - gb::MENU_MEDAL (DAT_14072c288, set-up FUN_140233eb0, frame
//!   FUN_1402341c0): the medal gauge. A frame (SEQD 8, group 0x32 then its
//!   loop 0x33) with nine pips turned 40° apart (lit 0xb for each medal
//!   toward the next value, else 0xc), the value's picture (SEQD 0), the
//!   value's two digits (0x19 + digit) and the ships destroyed (four digits,
//!   groups 0..9, the result's +6).
//! - gb::MENU_SCORE (DAT_14072c328, FUN_140234e50 / FUN_140235030): the
//!   score. A frame (SEQD 8, 0x4a then 0x4b) and seven digits (an eighth
//!   past 9,999,999); the last digit has glyphs of its own.
//!
//! Both frames start 85 units left of the 4:3 layout (FUN_1401f33d0(-0x55)),
//! read their place from the frame's animated context each frame and lay
//! their parts from the frame group's anchor (+0x10 / +0x14) and pitch
//! (+0x20), each digit advancing by its own group's +0x1c. Both fade to 0.3
//! at 0.05 a tick while the ship is in the top-left corner (field x < −20,
//! y < −70) and back to 1 when it leaves.
//!
//! [Not built] gb::MENU_GAUGE (the HP), MENU_RANK, MENU_ITEM, MENU_SWORDCOMBO,
//! MENU_ITEMLIST and MENU_ADVICE; the goal task's HUD (FUN_140231aa0) and the
//! HUD's close (state 3: FUN_1401f38f0 over 20 ticks).
use crate::field_command_menu::Font;
use crate::sprite_player::{Id, Sprites};
use data::sprite_sequence::{Quad, Sequence};

/// FUN_1401f33d0(frame, -0x55): the frames' shift left.
const SHIFT: f32 = -85.;
/// DAT_1405b61f0: the pips' turn apart (−40°).
const PIP_TURN: f32 = -0.698_131_7;
/// DAT_1406239e4 a tick, between DAT_140623a28 and 1.
const FADE_STEP: f32 = 0.05;
const FADE_LOW: f32 = 0.3;
/// DAT_1405b541c / DAT_1405b61f4: the ship's corner under the HUD.
const CORNER: [f32; 2] = [-20., -70.];
/// SEQD 8 holds the HUD's parts; SEQD 0 the medal value's pictures.
const HUD: usize = 8;
const PICTURES: usize = 0;

/// What the HUD shows this frame.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Numbers {
    /// The medal value (0..30), its tens toward the next (0..9) and whether
    /// it rose since the last hit (DAT_14072b2cc bit 1).
    pub medal_value: i32,
    pub medal_tens: i32,
    pub medal_risen: bool,
    /// The result's +6: ships destroyed.
    pub destroyed: u32,
    pub score: i32,
}

struct Medal {
    frame: Id,
    pips: [Id; 9],
    picture: Id,
    /// Units, tens.
    value: [Id; 2],
    /// Least significant first.
    destroyed: [Id; 4],
    alpha: f32,
}

struct Score {
    frame: Id,
    /// Least significant first.
    digits: [Id; 7],
    eighth: Option<Id>,
    alpha: f32,
}

#[derive(Default)]
pub struct FlightHud {
    /// One sprite list per SEQD.
    sprites: Vec<Sprites>,
    medal: Option<Medal>,
    score: Option<Score>,
}

fn g(seq: &Sequence, group: usize) -> Option<&data::sprite_sequence::AnimationGroup> {
    seq.groups.get(group)
}

/// FUN_1402341c0's picture for a value: 2 + 3·(value − 1), or 3 + … once it
/// rose since the last hit; none at value 0 with no tens, nor at 30 not
/// risen (its table stops at 29).
fn picture_group(n: &Numbers) -> usize {
    if n.medal_value == 0 && n.medal_tens == 0 {
        return 0;
    }
    let v = n.medal_value;
    let top = if n.medal_risen { 30 } else { 29 };
    if (1..=top).contains(&v) {
        (2 + 3 * (v - 1) + i32::from(n.medal_risen)) as usize
    } else {
        0
    }
}

/// FUN_140235030's glyph for a score digit: the last digit's own set.
fn score_group(digit: u32, last: bool) -> usize {
    match (digit, last) {
        (0, _) => 0x34,
        (d, true) => 0x35 + 2 * d as usize,
        (d, false) => 0x34 + 2 * d as usize,
    }
}

impl FlightHud {
    fn list(&mut self, seq: usize) -> &mut Sprites {
        if self.sprites.len() <= seq {
            self.sprites.resize_with(seq + 1, Sprites::default);
        }
        &mut self.sprites[seq]
    }

    fn make(&mut self, seqs: &[Sequence], seq: usize, group: usize, lp: Option<usize>) -> Id {
        self.list(seq).create(&seqs[seq], 1, seq, group, lp, None)
    }

    /// FUN_140233eb0 / FUN_140234e50 state 1: the parts.
    fn build(&mut self, seqs: &[Sequence]) {
        if seqs.len() <= HUD {
            return;
        }
        let frame = self.make(seqs, HUD, 0x32, Some(0x33));
        self.list(HUD).get_mut(frame).base = [SHIFT, 0.];
        let pips = std::array::from_fn(|_| self.make(seqs, HUD, 0xc, None));
        let picture = self.make(seqs, PICTURES, 0, None);
        let value = [
            self.make(seqs, HUD, 0x19, None),
            self.make(seqs, HUD, 0x23, None),
        ];
        let destroyed =
            std::array::from_fn(|k| self.make(seqs, HUD, if k == 0 { 0x19 } else { 10 }, None));
        self.medal = Some(Medal {
            frame,
            pips,
            picture,
            value,
            destroyed,
            alpha: 1.,
        });
        let frame = self.make(seqs, HUD, 0x4a, Some(0x4b));
        self.list(HUD).get_mut(frame).base = [SHIFT, 0.];
        let digits =
            std::array::from_fn(|k| self.make(seqs, HUD, if k == 0 { 0x34 } else { 0x48 }, None));
        self.score = Some(Score {
            frame,
            digits,
            eighth: None,
            alpha: 1.,
        });
    }

    /// Sets a part's group unless it already plays it (FUN_1401f3dd0).
    fn show(&mut self, seqs: &[Sequence], seq: usize, id: Id, group: usize) {
        if group >= seqs[seq].groups.len() {
            return;
        }
        let s = self.list(seq);
        if s.get(id).player.group != group {
            s.set(&seqs[seq], id, group, None);
        }
    }

    /// One HUD frame (FUN_1402341c0, FUN_140235030), with the ship's field
    /// offset for the fade.
    pub fn tick(&mut self, seqs: &[Sequence], n: &Numbers, ship: [f32; 2], dt: f32) {
        if self.medal.is_none() {
            self.build(seqs);
        }
        if seqs.len() <= HUD {
            return;
        }
        for (k, s) in self.sprites.iter_mut().enumerate() {
            s.update(&seqs[k]);
        }
        let under = ship[0] < CORNER[0] && ship[1] < CORNER[1];
        let fade = |a: f32| {
            let a = if under {
                a - dt * FADE_STEP
            } else {
                a + dt * FADE_STEP
            };
            a.clamp(FADE_LOW, 1.)
        };
        if let Some(m) = self.medal.take() {
            let m = self.medal_frame(seqs, m, n, fade);
            self.medal = Some(m);
        }
        if let Some(s) = self.score.take() {
            let s = self.score_frame(seqs, s, n, fade);
            self.score = Some(s);
        }
    }

    fn medal_frame(
        &mut self,
        seqs: &[Sequence],
        mut m: Medal,
        n: &Numbers,
        fade: impl Fn(f32) -> f32,
    ) -> Medal {
        for (i, &pip) in m.pips.iter().enumerate() {
            let group = if (i as i32) < n.medal_tens { 0xb } else { 0xc };
            self.show(seqs, HUD, pip, group);
        }
        self.show(seqs, PICTURES, m.picture, picture_group(n));
        let mut v = n.medal_value.max(0) as u32;
        for &d in &m.value {
            self.show(seqs, HUD, d, 0x19 + (v % 10) as usize);
            v /= 10;
        }
        let mut d = n.destroyed;
        for &part in &m.destroyed {
            self.show(seqs, HUD, part, (d % 10) as usize);
            d /= 10;
            if d == 0 {
                break;
            }
        }
        // The frame's place and its group's anchor and pitch.
        let hud = &seqs[HUD];
        let at = self.list(HUD).context(m.frame);
        let fg = g(hud, self.list(HUD).get(m.frame).player.group);
        let (ax, ay, pitch) = fg.map_or((0., 0., 0.), |k| {
            (
                k.light_position_x as f32,
                k.text_position_y as f32,
                k.text_position_x as f32,
            )
        });
        for (i, &pip) in m.pips.iter().enumerate() {
            let s = self.list(HUD).get_mut(pip);
            s.base = at;
            s.rotation = i as f32 * PIP_TURN;
        }
        self.list(PICTURES).get_mut(m.picture).base = at;
        let advance = |list: &Sprites, id: Id| {
            g(hud, list.get(id).player.group).map_or(0., |k| k.ui_padding as f32)
        };
        let mut x = at[0] + ax;
        for &d in m.value.iter().rev() {
            let list = self.list(HUD);
            list.get_mut(d).base = [x, at[1] + ay];
            x += advance(list, d);
        }
        let mut x = at[0] + ax + pitch;
        for &d in m.destroyed.iter().rev() {
            let list = self.list(HUD);
            list.get_mut(d).base = [x, at[1] + ay];
            x += advance(list, d);
        }
        m.alpha = fade(m.alpha);
        let a = m.alpha;
        let hud_parts = [m.frame]
            .into_iter()
            .chain(m.pips)
            .chain(m.value)
            .chain(m.destroyed);
        for id in hud_parts.collect::<Vec<_>>() {
            self.list(HUD).get_mut(id).multiplier[3] = a;
        }
        self.list(PICTURES).get_mut(m.picture).multiplier[3] = a;
        m
    }

    fn score_frame(
        &mut self,
        seqs: &[Sequence],
        mut s: Score,
        n: &Numbers,
        fade: impl Fn(f32) -> f32,
    ) -> Score {
        let mut v = n.score.max(0) as u32;
        let mut more = false;
        for (k, &d) in s.digits.iter().enumerate() {
            self.show(seqs, HUD, d, score_group(v % 10, k == 0));
            v /= 10;
            if v == 0 {
                break;
            }
            more = k == s.digits.len() - 1;
        }
        if more {
            match s.eighth {
                None => s.eighth = Some(self.make(seqs, HUD, 0x34, None)),
                Some(e) => self.show(seqs, HUD, e, score_group(v % 10, false)),
            }
        }
        let hud = &seqs[HUD];
        let at = self.list(HUD).context(s.frame);
        let fg = g(hud, self.list(HUD).get(s.frame).player.group);
        let (ax, ay) = fg.map_or((0., 0.), |k| {
            (k.light_position_x as f32, k.text_position_y as f32)
        });
        let pad = |list: &Sprites, id: Id| {
            g(hud, list.get(id).player.group).map_or(0., |k| k.ui_padding as f32)
        };
        let mut x = at[0] + ax;
        let mut tighten = 0.;
        if let Some(e) = s.eighth {
            let list = self.list(HUD);
            list.get_mut(e).base = [x, at[1] + ay];
            tighten = 2.;
            x += pad(list, e) - 2.;
        }
        for &d in s.digits.iter().rev() {
            let list = self.list(HUD);
            list.get_mut(d).base = [x, at[1] + ay];
            x += pad(list, d) - tighten;
        }
        s.alpha = fade(s.alpha);
        let a = s.alpha;
        let parts: Vec<Id> = [s.frame]
            .into_iter()
            .chain(s.digits)
            .chain(s.eighth)
            .collect();
        for id in parts {
            self.list(HUD).get_mut(id).multiplier[3] = a;
        }
        s
    }

    /// The draw list by SEQD (each SEQD draws from the image of its number).
    pub fn draw(&self, seqs: &[Sequence]) -> Vec<(usize, Vec<Quad>)> {
        let font = Font {
            widths: &[],
            pad: 0,
        };
        let mut out = Vec::new();
        for (k, s) in self.sprites.iter().enumerate() {
            let Some(seq) = seqs.get(k) else { continue };
            for (_, quads) in s.draw(seq, &font) {
                out.push((k, quads));
            }
        }
        out
    }
}

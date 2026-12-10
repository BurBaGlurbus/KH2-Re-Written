//! The Gummi flight's Treasure List (DAT_14072c7c0: open FUN_14023c500,
//! close FUN_14023b780, update FUN_14023b940) on SEQD 7 of
//! `gumibattle/sprite/<lang>/sprite.bar`. Triangle on the mission window's
//! "Treasure List" box (FUN_140238500, message 0x184b) opens or closes it.
//!
//! The treasure panel (+8, "TREASURES"; called `left` here after its place
//! in the exe's object, it sits on the right) lists (FUN_14023c290) the first
//! clear's prize (FUN_1402082e0(0), prize slot 6) and then the treasures by
//! their place in the stage (FUN_140208240(1..=254)), six rows at a time,
//! scrolled by up and down (FUN_14023bf00). A treasure obtained shows its
//! mark (0x74), its kind's icon message and its name; one not obtained shows
//! as many "?" as its name has letters (FUN_140211740). Past a first flight
//! the bonus panel (+0x20, "COMPLETION BONUS", `right` here) (FUN_14023c080)
//! lists the rank prizes from the bottom up
//! (FUN_1402082e0(1..=6), slots 5..0), each named; obtained ones carry the
//! mark, and the lowest one not obtained the next-prize marker (0x7b).
//!
//! A row on the flight's found list (DAT_140af5330, FUN_1402087e0) counts
//! as obtained too, and carries the found mark (0x79) at its text: the
//! result's list (gb::MENU_RESULT state 8) shows them; before a flight the
//! list is empty.
use crate::field_command_menu::Font;
use crate::sprite_player::{self, Id, Sprites};
use crate::world_map_menu::Sheet;
use data::sprite_sequence::{Quad, Sequence};

const SEQ: usize = 7;
const ROWS: usize = 6;
/// Appear, loop and close groups.
const LEFT: [usize; 3] = [0x6c, 0x6d, 0x6b];
const LEFT_FIRST: [usize; 3] = [0x72, 0x73, 0x71];
const RIGHT: [usize; 3] = [0x6f, 0x70, 0x6e];
const RIGHT_EX: [usize; 3] = [0xab, 0xac, 0xaa];
/// The scroll bar's track (0x76, or 0x77 on a first flight) and thumb.
const TRACK: usize = 0x76;
const THUMB: usize = 0x78;
const OBTAINED: usize = 0x74;
const NEXT_PRIZE: usize = 0x7b;
const FOUND: usize = 0x79;
/// DAT_1405b6310: how far the thumb travels over the whole list.
const THUMB_TRAVEL: f32 = 155.;
/// FUN_140211690: the name sits this far right of the kind's icon.
const NAME_X: f32 = 18.;

/// Sounds (FUN_140212650).
pub mod sound {
    pub const OPEN: u32 = 0xf372a;
    pub const CLOSE: u32 = 0xf372b;
    pub const SCROLL: u32 = 0xf3689;
}

/// The flight pad's logical bits the list reads (pad mode 2): Triangle
/// toggles it (FUN_140238500, bit 0x1b), up and down scroll it (bits 0x1c,
/// 0x1d of the ship's pad).
pub mod pad {
    pub const TOGGLE: u64 = 0x800_0000;
    pub const UP: u64 = 0x1000_0000;
    pub const DOWN: u64 = 0x2000_0000;
}

/// One treasure or prize: its name, its kind's icon message
/// (FUN_140209340), whether its bit is set in the save (FUN_1402087c0) and
/// whether it is on the flight's found list (FUN_1402087e0).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Entry {
    pub name: Vec<u8>,
    pub icon: Vec<u8>,
    pub obtained: bool,
    pub found: bool,
}

impl Entry {
    /// Shown as obtained: in the save or found in this flight.
    fn had(&self) -> bool {
        self.obtained || self.found
    }
}

/// FUN_1403ae620: a message's letters (an icon counts as one), up to a
/// newline or the end.
pub fn letters(bytes: &[u8]) -> usize {
    let mut n = 0;
    let mut i = 0;
    while let Some(&b) = bytes.get(i) {
        match b {
            0x00 | 0x02 | 0x10 => break,
            0x09 | 0x19.. => n += 1,
            _ => {}
        }
        i += if b < 0x20 {
            crate::dialogue::code_length(b).max(1)
        } else {
            1
        };
    }
    n
}

#[derive(Default)]
pub struct TreasureList {
    sprites: Sprites,
    /// +0xe8: 0 closed, 1 opening, 2 shown, 3 closing.
    state: u8,
    /// +0xf3: the record is a level-1 one never cleared (FUN_140209980).
    first: bool,
    ex: bool,
    /// The left panel's list and the rank prizes by FUN_1402082e0's
    /// argument less one (bottom row first).
    entries: Vec<Entry>,
    prizes: [Option<Entry>; ROWS],
    left: Option<Id>,
    right: Option<Id>,
    track: Option<Id>,
    thumb: Option<Id>,
    /// +0xf0 / +0xf1: the panels' appear has ended.
    left_shown: bool,
    right_shown: bool,
    /// +0xf2: the close has started.
    closing: bool,
    /// +0xec: the first row shown.
    scroll: i32,
    left_marks: [Option<Id>; ROWS],
    left_found: [Option<Id>; ROWS],
    right_marks: [Option<Id>; ROWS],
    right_next: [Option<Id>; ROWS],
}

impl TreasureList {
    pub fn new(first: bool, ex: bool, entries: Vec<Entry>, prizes: [Option<Entry>; ROWS]) -> Self {
        Self {
            first,
            ex,
            entries,
            prizes,
            ..Self::default()
        }
    }

    /// Up (or opening).
    pub fn is_open(&self) -> bool {
        self.state != 0
    }

    /// FUN_14023c500: opens anew (a list still up is reset first).
    pub fn open(&mut self) {
        let (first, ex) = (self.first, self.ex);
        let entries = std::mem::take(&mut self.entries);
        let prizes = std::mem::take(&mut self.prizes);
        *self = Self::new(first, ex, entries, prizes);
        self.state = 1;
    }

    /// FUN_14023b780.
    pub fn close(&mut self) -> Vec<u32> {
        if self.state == 0 {
            return Vec::new();
        }
        self.state = 3;
        vec![sound::CLOSE]
    }

    fn groups(&self) -> ([usize; 3], [usize; 3]) {
        (
            if self.first { LEFT_FIRST } else { LEFT },
            if self.ex { RIGHT_EX } else { RIGHT },
        )
    }

    fn spawn(&mut self, seq: &Sequence, group: usize, at: Option<[f32; 2]>) -> Id {
        let id = self.sprites.create(seq, 1, SEQ, group, None, None);
        if let Some(at) = at {
            self.sprites.get_mut(id).base = at;
        }
        id
    }

    fn free(&mut self, id: &mut Option<Id>) {
        if let Some(i) = id.take() {
            self.sprites.kill(i);
        }
    }

    /// One frame of FUN_14023b940; `pressed` is the flight pad's.
    pub fn tick(&mut self, seqs: &[Sequence], pressed: u64) -> Vec<u32> {
        let Some(seq) = seqs.get(SEQ) else {
            return Vec::new();
        };
        let mut out = Vec::new();
        let (left, right) = self.groups();
        match self.state {
            1 => {
                self.left = Some(self.spawn(seq, left[0], None));
                if !self.first {
                    self.right = Some(self.spawn(seq, right[0], None));
                }
                out.push(sound::OPEN);
                self.state = 2;
            }
            2 => {
                if let Some(l) = self.left
                    && !self.left_shown
                    && self.sprites.done(l)
                {
                    self.sprites.set(seq, l, left[1], None);
                    let track = TRACK + usize::from(self.first);
                    self.track = Some(self.spawn(seq, track, None));
                    self.thumb = Some(self.spawn(seq, THUMB, None));
                    self.left_shown = true;
                }
                if let Some(r) = self.right
                    && !self.right_shown
                    && self.sprites.done(r)
                {
                    self.sprites.set(seq, r, right[1], None);
                    self.right_shown = true;
                }
                if self.left_shown {
                    out.extend(self.scroll_tick(pressed));
                    self.lay_left(seq);
                }
                if self.right_shown {
                    self.lay_right(seq);
                }
            }
            3 => self.close_tick(seq),
            _ => {}
        }
        self.sprites.update(seq);
        self.place_thumb();
        out
    }

    /// FUN_14023bf00's input: up and down move the first row shown, with a
    /// sound while the move stays within the list.
    fn scroll_tick(&mut self, pressed: u64) -> Vec<u32> {
        let mut out = Vec::new();
        let most = (self.entries.len() as i32 - ROWS as i32).max(0);
        let (up, down) = (pressed & pad::UP != 0, pressed & pad::DOWN != 0);
        if up {
            self.scroll -= 1;
        }
        if down {
            self.scroll += 1;
        }
        if (up || down) && (0..=most).contains(&self.scroll) {
            out.push(sound::SCROLL);
        }
        self.scroll = self.scroll.clamp(0, most);
        out
    }

    /// FUN_14023bf00's thumb: its height 6 / the list's length (at most 1),
    /// moved down the track by its share of the scroll. With six rows or
    /// fewer the exe's 0 / 0 places it out of sight.
    fn place_thumb(&mut self) {
        let (Some(track), Some(thumb)) = (self.track, self.thumb) else {
            return;
        };
        let n = self.entries.len() as f32;
        let most = (self.entries.len() as i32 - ROWS as i32).max(0);
        let h = (ROWS as f32 / n).min(1.);
        let at = self.sprites.context(track);
        let s = self.sprites.get_mut(thumb);
        s.scale = [1., h];
        s.hidden = most == 0;
        if most > 0 {
            let travel = (1. - h) * THUMB_TRAVEL;
            s.base = [
                at[0],
                at[1] + (self.scroll as f32 / most as f32 * travel).trunc(),
            ];
        }
    }

    fn origin(&self, panel: Id, seq: &Sequence) -> ([f32; 2], [f32; 2], f32) {
        let at = self.sprites.context(panel);
        let g = &seq.groups[self.sprites.get(panel).player.group];
        let text = [
            at[0] + g.light_position_x as f32,
            at[1] + g.text_position_y as f32,
        ];
        (at, text, g.ui_padding as f32)
    }

    /// FUN_14023c290's marks: one per shown row whose entry is obtained,
    /// and the found mark at the text of one found in this flight.
    fn lay_left(&mut self, seq: &Sequence) {
        let Some(panel) = self.left else { return };
        let (at, text, pitch) = self.origin(panel, seq);
        for k in 0..ROWS {
            let entry = self.entries.get(self.scroll as usize + k).cloned();
            let (mut mark, mut found) = (self.left_marks[k], self.left_found[k]);
            let y = k as f32 * pitch;
            match entry {
                Some(e) if e.had() => {
                    let id = *mark.get_or_insert_with(|| self.spawn(seq, OBTAINED, None));
                    self.sprites.get_mut(id).base = [at[0], at[1] + y];
                    if e.found {
                        let id = *found.get_or_insert_with(|| self.spawn(seq, FOUND, None));
                        self.sprites.get_mut(id).base = [text[0], text[1] + y];
                    } else {
                        self.free(&mut found);
                    }
                }
                _ => {
                    self.free(&mut mark);
                    self.free(&mut found);
                }
            }
            self.left_marks[k] = mark;
            self.left_found[k] = found;
        }
    }

    /// FUN_14023c080's marks, bottom row first.
    fn lay_right(&mut self, seq: &Sequence) {
        let Some(panel) = self.right else { return };
        let (at, text, pitch) = self.origin(panel, seq);
        let mut next = true;
        for n in 0..ROWS {
            let row = ROWS - 1 - n;
            let Some(e) = &self.prizes[n] else { continue };
            let y = row as f32 * pitch;
            let found = e.found;
            if e.had() {
                if self.right_marks[row].is_none() {
                    let id = self.spawn(seq, OBTAINED, Some([at[0], at[1] + y]));
                    self.right_marks[row] = Some(id);
                }
                // The found mark takes the NEXT marker's slot.
                if found && self.right_next[row].is_none() {
                    let id = self.spawn(seq, FOUND, Some([text[0], text[1] + y]));
                    self.right_next[row] = Some(id);
                }
            } else if next {
                if self.right_next[row].is_none() {
                    let id = self.spawn(seq, NEXT_PRIZE, Some([text[0], text[1] + y]));
                    self.right_next[row] = Some(id);
                }
                next = false;
            }
        }
    }

    /// FUN_14023baf0: the panels play their close and everything else goes;
    /// the list is closed once both panels are.
    fn close_tick(&mut self, seq: &Sequence) {
        let (left, right) = self.groups();
        if !self.closing {
            if let Some(l) = self.left {
                self.sprites.close(seq, l, left[2]);
                let (mut t, mut h) = (self.track.take(), self.thumb.take());
                self.free(&mut t);
                self.free(&mut h);
                for k in 0..ROWS {
                    let (mut m, mut f) = (self.left_marks[k].take(), self.left_found[k].take());
                    self.free(&mut m);
                    self.free(&mut f);
                }
            }
            if let Some(r) = self.right {
                self.sprites.close(seq, r, right[2]);
                for k in 0..ROWS {
                    let (mut m, mut x) = (self.right_marks[k].take(), self.right_next[k].take());
                    self.free(&mut m);
                    self.free(&mut x);
                }
            }
            self.closing = true;
        }
        for panel in [&mut self.left, &mut self.right] {
            if panel.is_some_and(|p| !self.sprites.alive(p)) {
                *panel = None;
            }
        }
        if self.left.is_none() && self.right.is_none() {
            let (first, ex) = (self.first, self.ex);
            let entries = std::mem::take(&mut self.entries);
            let prizes = std::mem::take(&mut self.prizes);
            *self = Self::new(first, ex, entries, prizes);
        }
    }

    /// The panels, their marks and the rows' text (FUN_140211690 /
    /// FUN_140211740 at the panel's text place, a row its UiPadding apart,
    /// in the panel's TextScale and context colour).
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
        let mut text = |bytes: &[u8], at: [f32; 2], size: f32, rgba: [f32; 4]| {
            let q = sprite_player::text_quads(bytes, at, size, 0, 0., rgba, true, font);
            out.push((Sheet::Font, q.glyphs));
            if !q.icons.is_empty() {
                out.push((Sheet::Icon, q.icons));
            }
        };
        let style = |panel: Id| {
            let s = self.sprites.get(panel);
            let size = seq.groups[s.player.group].text_scale as f32;
            (if size > 0. { size } else { 15. }, s.ctx_color)
        };
        if self.left_shown
            && let Some(panel) = self.left
        {
            let (_, at, pitch) = self.origin(panel, seq);
            let (size, rgba) = style(panel);
            for k in 0..ROWS {
                let Some(e) = self.entries.get(self.scroll as usize + k) else {
                    break;
                };
                let y = at[1] + k as f32 * pitch;
                if e.had() {
                    text(&e.icon, [at[0], y], size, rgba);
                    text(&e.name, [at[0] + NAME_X, y], size, rgba);
                } else {
                    let hidden = vec![0x49; letters(&e.name)];
                    text(&hidden, [at[0], y], size, rgba);
                }
            }
        }
        if self.right_shown
            && let Some(panel) = self.right
        {
            let (_, at, pitch) = self.origin(panel, seq);
            let (size, rgba) = style(panel);
            for (n, e) in self.prizes.iter().enumerate() {
                let Some(e) = e else { continue };
                let y = at[1] + (ROWS - 1 - n) as f32 * pitch;
                text(&e.icon, [at[0], y], size, rgba);
                text(&e.name, [at[0] + NAME_X, y], size, rgba);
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

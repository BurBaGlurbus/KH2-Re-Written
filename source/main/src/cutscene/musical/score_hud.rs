//! The song's score HUD on `mg_lm_mu.2ld`: what FUN_1402d9d50 builds once
//! the event's head program has run, by the song's number (FUN_1402d9ae0;
//! event 900 has none).
//!
//! - Song 1: `sa::MUSICAL_SCORE1` (FUN_1402dc5b0): a frame and five bubbles
//!   that follow the counter (FUN_1402dc700).
//! - Song 2: three `sa::MUSICAL_SCORE` counters (FUN_1402dc9e0): the max
//!   combo, the combo and the fixed goal 5.
//! - Song 3: `sa::MUSICAL_GAUGE3` (FUN_1402dcf20): a needle that rises with
//!   the score and a mark past 6000 (FUN_1402dcbd0).
//! - Song 4: `sa::MUSICAL_GAUGE4` (FUN_1402dd360): Ursula's bar, which
//!   narrows as the score nears 10000 (FUN_1402dd560).
//! - Song 5: two counters (FUN_1402dd5d0): the score and the goal 30000.
//!
//! Every piece is a dk::Sprite at priority 0xaf0 (FUN_14016a900). The last
//! argument, 0x55 or -0x55, is the X origin: 85 units right or left of the
//! 4:3 layout.
use event::musical::Song;
use visual::sprite_player::{Id, Sprites};

use data::sprite_sequence::Sequence;

const PRIO: u32 = 0xaf0;
const IMAGE: usize = 0;
const RIGHT: f32 = 85.;
const LEFT: f32 = -85.;

/// A `sa::MUSICAL_SCORE` digit table (13 words): the digits 0..9, the blank
/// a leading zero takes, the frame's group and the group it goes on to.
struct Digits {
    digits: [usize; 10],
    blank: usize,
    frame: usize,
    next: usize,
}

const fn table(first: usize, frame: usize) -> Digits {
    let mut digits = [0; 10];
    let mut i = 0;
    while i < 10 {
        digits[i] = first + i;
        i += 1;
    }
    Digits {
        digits,
        blank: first + 10,
        frame,
        next: frame + 1,
    }
}

/// DAT_140742110, 0x140742148, 0x140742180, 0x1407423c8, 0x140742400.
const MAX_COMBO: Digits = table(64, 62);
const COMBO: Digits = table(79, 76);
const COMBO_GOAL: Digits = table(50, 48);
const SCORE: Digits = table(150, 148);
const SCORE_GOAL: Digits = table(162, 145);

/// What a counter shows (DAT_140b65d74 / d78 / d7c, or a fixed word).
#[derive(Clone, Copy)]
enum Value {
    Score,
    Combo,
    MaxCombo,
    Fixed(i32),
}

impl Value {
    fn read(self, song: &Song) -> i32 {
        match self {
            Value::Score => song.score,
            Value::Combo => song.combo as i32,
            Value::MaxCombo => song.max_combo as i32,
            Value::Fixed(v) => v,
        }
    }
}

/// `sa::MUSICAL_SCORE` (FUN_1402e0540, its update FUN_1402e0820).
pub(super) struct Counter {
    value: Value,
    table: &'static Digits,
    /// Sprites 1..=n: sprite k sits (n − k) digit pitches right of the
    /// frame, so sprite n is the leftmost.
    digits: Vec<Id>,
    last: Option<i32>,
}

impl Counter {
    fn new(
        sprites: &mut Sprites,
        seq: &Sequence,
        count: usize,
        value: Value,
        table: &'static Digits,
        x: f32,
    ) -> Self {
        let frame = sprites.create(seq, PRIO, IMAGE, table.frame, Some(table.next), None);
        sprites.get_mut(frame).base = [x, 0.];
        // FUN_140192e00 of the first digit: its group's pitch (+0x20).
        let pitch = seq
            .groups
            .get(table.digits[0])
            .map_or(0, |g| g.text_position_x) as f32;
        let digits = (1..=count)
            .map(|k| {
                let d = sprites.create(seq, PRIO, IMAGE, table.digits[0], None, None);
                // Hung on the frame with flags 0x800, 0x200 and 0x400.
                sprites.attach(d, frame);
                sprites.get_mut(d).offset = [pitch * (count - k) as f32, 0.];
                d
            })
            .collect();
        Self {
            value,
            table,
            digits,
            last: None,
        }
    }

    fn update(&mut self, sprites: &mut Sprites, seq: &Sequence, song: &Song) {
        let v = self.value.read(song);
        if self.last == Some(v) {
            return;
        }
        self.last = Some(v);
        let groups = digit_groups(self.table, v, self.digits.len());
        for (k, &d) in self.digits.iter().enumerate() {
            sprites.set(seq, d, groups[k], None);
        }
    }
}

/// FUN_14018c410 then FUN_1402e0820's blanking: the groups of `v`'s
/// `count` digits, ones first, each leading zero but the ones' blank.
fn digit_groups(t: &Digits, v: i32, count: usize) -> Vec<usize> {
    let mut n = v.unsigned_abs();
    let mut out: Vec<usize> = (0..count)
        .map(|_| {
            let g = t.digits[(n % 10) as usize];
            n /= 10;
            g
        })
        .collect();
    for g in out.iter_mut().skip(1).rev() {
        if *g != t.digits[0] {
            break;
        }
        *g = t.blank;
    }
    out
}

/// Song 1's bubbles (DAT_140742068, 0x140742080, 0x140742098): each
/// bubble's appear group, the loop it goes on to and the group it pops
/// with.
const BUBBLE_IN: [usize; 5] = [1, 5, 9, 13, 17];
const BUBBLE_LOOP: [usize; 5] = [2, 6, 10, 14, 18];
const BUBBLE_OUT: [usize; 5] = [3, 7, 11, 15, 19];

/// Song 3's needle groups and its mark (FUN_1402dcbd0).
const NEEDLE: usize = 0x17;
const NEEDLE_UP: usize = 0x1a;
const NEEDLE_DOWN: usize = 0x18;
const NEEDLE_MARK: usize = 0x19;
/// The score the mark needs (song 3's clear).
const MARK_SCORE: i32 = 6000;
/// FUN_140165bd0's gain, spring, damping and rest (DAT_1405b1d8c,
/// 0x1405b19f8, 0x140623a4c, 0x1406239f8).
const EASE: [f32; 4] = [0.4, 1.2, 0.5, 0.1];
/// Song 4's gauge is full at this score (DAT_1405b22e4).
const GAUGE4_FULL: f32 = 10000.;

pub(super) enum ScoreHud {
    Bubbles {
        bubbles: [Option<Id>; 5],
        last: u8,
    },
    Counters(Vec<Counter>),
    Gauge3 {
        needle: Id,
        mark: Option<Id>,
        /// +0x608: the needle's eased height.
        y: f32,
        /// +0x610: the score last seen.
        last: i32,
    },
    Gauge4 {
        /// Group 0x1e on the frame: the bar that narrows.
        cover: Id,
    },
}

impl ScoreHud {
    /// FUN_1402d9d50: the song's pieces, or none.
    pub(super) fn new(sprites: &mut Sprites, seq: &Sequence, song: &Song) -> Option<Self> {
        let make = |sprites: &mut Sprites, group: usize, next: Option<usize>, x: f32| {
            let id = sprites.create(seq, PRIO, IMAGE, group, next, None);
            sprites.get_mut(id).base = [x, 0.];
            id
        };
        Some(match song.mode {
            1 => {
                make(sprites, 0x15, Some(0x16), LEFT);
                ScoreHud::Bubbles {
                    bubbles: [None; 5],
                    last: song.counter,
                }
            }
            2 => ScoreHud::Counters(vec![
                Counter::new(sprites, seq, 3, Value::MaxCombo, &MAX_COMBO, RIGHT),
                Counter::new(sprites, seq, 3, Value::Combo, &COMBO, LEFT),
                Counter::new(sprites, seq, 3, Value::Fixed(5), &COMBO_GOAL, LEFT),
            ]),
            3 => {
                let frame = make(sprites, 0x1c, Some(0x1d), RIGHT);
                let needle = sprites.create(seq, PRIO, IMAGE, NEEDLE, None, None);
                // FUN_140159650: hung on the frame for its place only.
                sprites.get_mut(needle).parent = Some(frame);
                ScoreHud::Gauge3 {
                    needle,
                    mark: None,
                    y: 0.,
                    last: song.score,
                }
            }
            4 => {
                let frame = make(sprites, 0x20, Some(0x21), 0.);
                let cover = sprites.create(seq, PRIO, IMAGE, 0x1e, None, None);
                sprites.get_mut(cover).parent = Some(frame);
                make(sprites, 0x23, Some(0x24), 0.);
                ScoreHud::Gauge4 { cover }
            }
            5 => ScoreHud::Counters(vec![
                Counter::new(sprites, seq, 6, Value::Score, &SCORE, LEFT),
                Counter::new(sprites, seq, 6, Value::Fixed(30000), &SCORE_GOAL, LEFT),
            ]),
            _ => return None,
        })
    }

    /// Each piece's update (vtable +8) after its sprites stepped.
    pub(super) fn update(&mut self, sprites: &mut Sprites, seq: &Sequence, song: &Song) {
        match self {
            ScoreHud::Bubbles { bubbles, last } => {
                let c = song.counter;
                if *last == c {
                    return;
                }
                // FUN_1402dc700: 5 − c bubbles stand; a popped one comes
                // back.
                for i in 0..usize::from(5u8.saturating_sub(c)) {
                    match bubbles[i] {
                        None => {
                            let id = sprites.create(
                                seq,
                                PRIO,
                                IMAGE,
                                BUBBLE_IN[i],
                                Some(BUBBLE_LOOP[i]),
                                None,
                            );
                            sprites.get_mut(id).base = [LEFT, 0.];
                            bubbles[i] = Some(id);
                        }
                        Some(id) if sprites.get(id).player.group == BUBBLE_OUT[i] => {
                            sprites.set(seq, id, BUBBLE_IN[i], Some(BUBBLE_LOOP[i]));
                        }
                        Some(_) => {}
                    }
                }
                // A miss pops the top bubble: bubble 5 − k for each step
                // k the counter rose (FUN_14016b270 keeps the queued loop).
                for k in *last..c.min(5) {
                    let i = usize::from(4 - k);
                    if let Some(id) = bubbles[i] {
                        let queued = sprites.get(id).queued;
                        sprites.set(seq, id, BUBBLE_OUT[i], queued);
                    }
                }
                *last = c;
            }
            ScoreHud::Counters(counters) => {
                for c in counters {
                    c.update(sprites, seq, song);
                }
            }
            ScoreHud::Gauge3 {
                needle,
                mark,
                y,
                last,
            } => {
                let score = song.score.clamp(-10000, 10000);
                let target = -((song.score / 100).clamp(-100, 100) as f32);
                *y = ease(*y, target);
                sprites.get_mut(*needle).offset = [0., (*y as i32) as f32];
                if *last != score {
                    let g = if score <= *last {
                        NEEDLE_DOWN
                    } else {
                        NEEDLE_UP
                    };
                    sprites.set(seq, *needle, g, Some(NEEDLE));
                    match *mark {
                        Some(m) if score < MARK_SCORE => sprites.get_mut(m).hidden = true,
                        Some(m) => {
                            sprites.set(seq, m, NEEDLE_MARK, None);
                            sprites.get_mut(m).hidden = false;
                        }
                        None if score >= MARK_SCORE => {
                            let m = sprites.create(seq, PRIO, IMAGE, NEEDLE_MARK, None, None);
                            sprites.get_mut(m).parent = Some(*needle);
                            *mark = Some(m);
                        }
                        None => {}
                    }
                }
                *last = score;
            }
            ScoreHud::Gauge4 { cover } => {
                let full = (song.score as f32 / GAUGE4_FULL).clamp(0., 1.);
                // FUN_140193370 writes the player's +0x17c, the second of
                // its three scales (whole, X, Y), as the animations' own.
                sprites.get_mut(*cover).scale[0] = (1. - full).clamp(0., 1.);
            }
        }
    }
}

/// One step of FUN_140165bd0 with the needle's constants, its last place
/// standing for its velocity.
fn ease(y: f32, target: f32) -> f32 {
    let [gain, spring, damping, rest] = EASE;
    let d = y - target;
    let len = d.abs();
    if len == 0. {
        return y;
    }
    let step = ((gain * d * d / len) * damping + (rest - len) * spring) * gain;
    let out = y + d.signum() * step;
    if out.is_nan() { 0. } else { out }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counter_blanks_leading_zeros() {
        assert_eq!(
            digit_groups(&SCORE, 30000, 6),
            vec![150, 150, 150, 150, 153, 160]
        );
        assert_eq!(digit_groups(&COMBO, 0, 3), vec![79, 89, 89]);
        assert_eq!(digit_groups(&COMBO, 105, 3), vec![84, 79, 80]);
    }
}

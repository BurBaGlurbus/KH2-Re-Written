//! A mission's start banner, translated from the executable: event op 0x50
//! (FUN_1402db9f0) makes an `sa::COUNTDOWN` playing group `mode` (1 to 5) of
//! the running overlay's own layout (FUN_1402db620, FUN_1403ac160), and, with
//! a round to show, an `sa::ROUND_NUMBER` (FUN_1402db6b0): three digit
//! sprites (digit d is group 7 + d, the table at 0x140741cf0), the leading
//! zeros hidden (group 0x11), centred on the banner's place.
//!
//! Stateless like `mission_timer`: every sprite's player is worked out from
//! its age in frames.
use data::sprite_sequence::{Modifiers, Player, Quad, Sequence};

/// Digit d's group (0x140741cf0) and the hidden digit's.
const DIGIT: usize = 7;
const HIDDEN: usize = 0x11;

/// Frames a player is stepped at most (past it a looping banner holds).
const MAX_AGE: u32 = 600;

fn player(seq: &Sequence, group: usize, age: u32) -> Player {
    let mut p = Player::new(seq, group);
    for _ in 0..=age.min(MAX_AGE) {
        p.update(seq, 1.);
    }
    p
}

/// FUN_14018c410(table, n, 3): the groups of `n`'s three digits, the ones
/// first; the leading zeros of the upper two hidden.
pub fn digit_groups(n: u32) -> [usize; 3] {
    let mut out = [0; 3];
    let mut v = n;
    for g in &mut out {
        *g = DIGIT + (v % 10) as usize;
        v /= 10;
    }
    for k in (1..3).rev() {
        if out[k] != DIGIT {
            break;
        }
        out[k] = HIDDEN;
    }
    out
}

/// The banner `age` frames after op 0x50 ran: group `mode` placing itself,
/// and the round's digits right to left from its place plus half their
/// width (each digit's pitch, FUN_140192e00) [I: the place is the banner's
/// child position].
pub fn quads(seq: &Sequence, mode: usize, round: Option<u32>, age: u32) -> Vec<Quad> {
    if mode >= seq.groups.len() {
        return Vec::new();
    }
    let m = Modifiers::default();
    let banner = player(seq, mode, age);
    // The COUNTDOWN's update (vtable +8, FUN_1402dbb60) steps its sprite
    // (FUN_14016b3c0) and, once the sprite has played out (FUN_140166e90),
    // has its owner delete it: a group that ends leaves the screen (one that
    // loops stays).
    if banner.finished() {
        return Vec::new();
    }
    let mut out = seq.quads(&banner, [0., 0.], &m);
    let Some(round) = round else {
        return out;
    };
    if HIDDEN >= seq.groups.len() {
        return out;
    }
    let [x0, y] = seq.child_context(&banner, &m).unwrap_or([0.; 2]);
    let digits = digit_groups(round);
    let width = |g: usize| seq.groups[g].text_position_x as f32;
    let total: f32 = digits
        .iter()
        .filter(|&&g| g != HIDDEN)
        .map(|&g| width(g))
        .sum();
    let mut x = x0 + (total / 2.).trunc();
    for &g in &digits {
        if g == HIDDEN {
            continue;
        }
        x -= width(g);
        out.extend(seq.quads(&player(seq, g, age), [x, y], &m));
    }
    out
}

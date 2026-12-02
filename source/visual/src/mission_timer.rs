//! dk::TIMER, the field's time-limit readout, translated from the
//! executable: shown by FUN_14018d1b0, laid out by FUN_14018d5c0, stepped
//! each frame by FUN_14018d830 (the time split FUN_1401575d0, each digit a
//! group through the table at 0x14071bc38). It draws from a mission's own
//! timer sheet (a `ti_?` entry of msn/<lang>/<mission>.bar, which the
//! mission's timer widget hands it, FUN_1403f9ec0 -> FUN_14017b8a0).
//!
//! The functions are stateless: each sprite's player is worked out from
//! its age in frames, so two screens drawing one clock agree.
use data::sprite_sequence::{Modifiers, Player, Quad, Sequence};

/// The frame ("TIME") and the stopwatch label.
pub const FRAME: usize = 3;
pub const LABEL: usize = 9;
/// The same two in the warning look: FUN_14018d0e0 (the clock's warning,
/// reached from the mission timer's warning slot FUN_1403fa560 through
/// FUN_14017aef0) sets the frame's player to group 0 and the label's to
/// group 6. Nothing sets them back but the next show (FUN_14018d1b0: 3
/// and 9); the warning's off slot (FUN_1403a4620) only clears its bit.
pub const WARN_FRAME: usize = 0;
pub const WARN_LABEL: usize = 6;
/// Digits 0-9 are groups 0xc-0x15 (the table at 0x14071bc38).
pub const DIGIT: usize = 0xc;
/// The marks after the minutes (') and the seconds (").
pub const MINUTE_MARK: usize = 0x17;
pub const SECOND_MARK: usize = 0x18;
/// The groups whose position anchors each side: left, right, centre
/// (FUN_14018d1b0: 0x1a, 0x1b, 0x19); the sides move 0x55 out.
const ANCHOR: [usize; 3] = [0x1a, 0x1b, 0x19];
const SIDE_SHIFT: f32 = 85.;
/// The last seconds' numerals 0, 1, 2, 3 (FUN_14018d830 plays 0x1f, 0x1e,
/// 0x1d as 2, 1, 0 whole seconds are left, then 0x1c at zero).
pub const NUMERAL: [usize; 4] = [0x1c, 0x1d, 0x1e, 0x1f];
/// se000 0x2b with each of 3, 2 and 1.
pub const NUMERAL_SOUND: u32 = 0x2b;
/// Frames a sprite's player is stepped at most (the readout's groups are
/// still after their entrance).
const MAX_AGE: u32 = 240;

/// FUN_1401575d0: hours, minutes, seconds and hundredths of `ticks` (60 a
/// second; the hundredths are the frame times 1.6666666, 0x1405b19c0).
pub fn split(ticks: u32) -> [u32; 4] {
    let hours = ticks / 216_000;
    let minutes = ticks % 216_000 / 3600;
    let rest = ticks % 216_000 % 3600;
    [
        hours,
        minutes,
        rest / 60,
        ((rest % 60) as f32 * 1.666_666_6) as u32,
    ]
}

/// The numeral a counting-down timer shows with `ticks` left (an index
/// into NUMERAL) and the tick it came up at, for its age; None outside the
/// last three seconds.
pub fn numeral(ticks: u32) -> Option<(usize, u32)> {
    let [h, m, s, _] = split(ticks);
    if h != 0 || m != 0 {
        return None;
    }
    match (ticks, s) {
        (0, _) => Some((0, 0)),
        (_, 0..=2) => Some((s as usize + 1, (s + 1) * 60 - 1)),
        _ => None,
    }
}

/// A group made `age` frames ago has played to its end (FUN_140166e20 then
/// reports its sprite gone).
pub fn group_done(seq: &Sequence, group: usize, age: u32) -> bool {
    group >= seq.groups.len() || age > MAX_AGE || player(seq, group, age).finished()
}

fn player(seq: &Sequence, group: usize, age: u32) -> Player {
    let mut p = Player::new(seq, group);
    for _ in 0..=age.min(MAX_AGE) {
        p.update(seq, 1.);
    }
    p
}

/// A group of a sheet `age` frames after it was set, drawn at `origin`
/// (a mission's start and end sheets place themselves: origin (0, 0)).
pub fn group_quads(seq: &Sequence, group: usize, age: u32, origin: [f32; 2]) -> Vec<Quad> {
    if group >= seq.groups.len() {
        return Vec::new();
    }
    seq.quads(&player(seq, group, age), origin, &Modifiers::default())
}

/// Which edge the readout sits on (the widget's +0x2c, FUN_14018d1b0's
/// fourth argument; +0x1ea0 is the stopwatch's fixed time, -1 for the clock).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Left = 0,
    Right = 1,
    Centre = 2,
}

/// The readout showing `ticks` (counting down), `age` frames after it was
/// shown, at the top of its side.
pub fn quads(seq: &Sequence, side: Side, ticks: u32, age: u32) -> Vec<Quad> {
    quads_at(seq, side, ticks, age, 0., None)
}

/// FUN_14018d1b0 -> FUN_140182b10: the readout's height in the HUD slot
/// table, its frame group's UiPadding (FUN_140192de0).
pub fn height(seq: &Sequence) -> i32 {
    seq.groups.get(FRAME).map_or(0, |g| g.ui_padding)
}

/// As `quads`, the frame `y` down: the stacking position its slot gives it
/// (FUN_14018d830 -> FUN_140182c60, then FUN_14016b330 places the frame at
/// (+0x28, +0x2c)). `warned`: frames since the warning look was set
/// ([`WARN_FRAME`], [`WARN_LABEL`]); a sheet without those groups keeps
/// its usual look.
pub fn quads_at(
    seq: &Sequence,
    side: Side,
    ticks: u32,
    age: u32,
    y: f32,
    warned: Option<u32>,
) -> Vec<Quad> {
    let needed = [
        FRAME,
        LABEL,
        DIGIT + 9,
        MINUTE_MARK,
        SECOND_MARK,
        ANCHOR[0],
        ANCHOR[1],
        ANCHOR[2],
    ];
    if needed.iter().any(|&g| g >= seq.groups.len()) {
        return Vec::new();
    }
    let m = Modifiers::default();
    let anchor = player(seq, ANCHOR[side as usize], 0);
    let x = seq.child_context(&anchor, &m).unwrap_or([0.; 2])[0]
        + match side {
            Side::Left => -SIDE_SHIFT,
            Side::Right => SIDE_SHIFT,
            Side::Centre => 0.,
        };
    // FUN_14016b270 starts the new group's player from its first frame.
    let (frame_group, label_group, look_age) = match warned {
        Some(a) if WARN_LABEL < seq.groups.len() => (WARN_FRAME, WARN_LABEL, a),
        _ => (FRAME, LABEL, age),
    };
    let frame = player(seq, frame_group, look_age);
    let mut out = seq.quads(&frame, [x, y], &m);
    let context = seq.child_context(&frame, &m).unwrap_or([0.; 2]);
    let base = [x + context[0], y + context[1]];
    // FUN_14018d830: a label whose pitch is 1 shows a running second up
    // (the label's player as it is now, FUN_140192e00).
    let shown = if seq.groups[label_group].text_position_x == 1 && ticks != 0 {
        ticks + 60
    } else {
        ticks
    };
    let [_, minutes, seconds, hundredths] = split(shown);
    let pair = |v: u32| [DIGIT + (v / 10 % 10) as usize, DIGIT + (v % 10) as usize];
    let [m0, m1] = pair(minutes);
    let [s0, s1] = pair(seconds);
    let [c0, c1] = pair(hundredths);
    // FUN_14018d5c0: each sprite after the last by its group's pitch (the
    // digits as laid out on 0, then the marks), all from the frame.
    let pitch = |g: usize| seq.groups[g].text_position_x as f32;
    let row = [
        (m0, DIGIT),
        (m1, DIGIT),
        (MINUTE_MARK, MINUTE_MARK),
        (s0, DIGIT),
        (s1, DIGIT),
        (SECOND_MARK, SECOND_MARK),
        (c0, DIGIT),
        (c1, DIGIT),
    ];
    out.extend(seq.quads(&player(seq, label_group, look_age), base, &m));
    let mut at = 0.;
    for (group, laid) in row {
        out.extend(seq.quads(&player(seq, group, age), [base[0] + at, base[1]], &m));
        at += pitch(laid);
    }
    out
}

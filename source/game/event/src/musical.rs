//! Atlantica's musicals: the rules of the note prompts an event script makes.
//!
//! A musical is an ordinary event (901..905, and 900) whose head op 0x32
//! (FUN_1402d9e50) sets the beat length P and resets the score; each op 0x33
//! (FUN_1402da0b0) makes a note at its spawn frame. A note's target is
//! `N × P + A` frames after it spawns. Kinds 0–5 are judged once by
//! FUN_1402deb20 from the frame of a new press; kind 6 is a mash
//! (FUN_1402dfa80). Op 0x51 signal 100 judges the song (FUN_1402d9ee0) by its
//! mode (the song's number). The HUD (`mg_lm_mu.2ld`) and the event player's
//! side are elsewhere.

/// An op 0x33 note record (its words after the op header).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Note {
    /// +4: the event frame it spawns at.
    pub spawn: u16,
    /// +6: the kind (0, 1, 3 Square; 2 Decide; 5 Triangle; 6 mash Decide).
    pub kind: u16,
    /// +8: beats to the target.
    pub beats: u16,
    /// +0xa: the lead-in before the beats count.
    pub lead: u16,
    /// +0xc: the half window.
    pub half: u16,
    /// +0xe: the value (stored negated for kind 1).
    pub value: i16,
    /// +0x10: the frame op 0x34 jumps to once this note was hit.
    pub jump: u16,
}

/// The button a kind waits for (FUN_1402deb20, FUN_1402ddd10).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Button {
    /// Raw PADDATA 0x8000.
    Square,
    /// Raw 0x1000.
    Triangle,
    /// Logical 0x4, the decide button.
    Decide,
}

impl Note {
    /// The target frame after the spawn: `N × P + A`.
    pub fn target(&self, beat: u16) -> i32 {
        i32::from(self.beats) * i32::from(beat) + i32::from(self.lead)
    }

    pub fn button(&self) -> Button {
        match self.kind {
            5 => Button::Triangle,
            2 | 6 => Button::Decide,
            _ => Button::Square,
        }
    }

    /// V as the rules use it: kind 1's is negated.
    pub fn signed_value(&self) -> i32 {
        if self.kind == 1 {
            -i32::from(self.value)
        } else {
            i32::from(self.value)
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Judge {
    Bad,
    Good,
    Perfect,
}

/// FUN_1402deb20's zone for a press at note time `t` (frames since spawn):
/// before `T − P` nothing; then Bad, Good from `T − W − 1` to `T − 3`, Perfect
/// for the three frames `T − 2..=T`, Bad after `T`; from `T + W` the note
/// has expired.
pub fn zone(t: i32, target: i32, beat: i32, half: i32) -> Option<Judge> {
    if t < target - beat || t >= target + half {
        None
    } else if t < target - half - 1 {
        Some(Judge::Bad)
    } else if t <= target - 3 {
        Some(Judge::Good)
    } else if t <= target {
        Some(Judge::Perfect)
    } else {
        Some(Judge::Bad)
    }
}

/// The song's scoring state (globals DAT_140b65d70..d90).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Song {
    /// The mode (d70): the song's number 1..5, or 0.
    pub mode: u8,
    /// The beat length P (d80).
    pub beat: u16,
    pub score: i32,
    pub combo: u32,
    pub max_combo: u32,
    /// Song 1's counter (d84): Perfects lower it, misses raise it, 0..=5.
    pub counter: u8,
    /// The last frame the counter moved (d88): once per event frame.
    counter_frame: Option<u32>,
    /// A hit since the last op 0x34, and its jump frame (d8c / d90).
    pub hit: Option<u16>,
}

/// Song 3's GAUGE3 clamps the score each frame (FUN_1402dcbd0).
pub const GAUGE3_LIMIT: i32 = 10000;
/// Sounds of the judgements and the result (id / 1000 is the bank).
pub mod sound {
    pub const PERFECT: u32 = 12101;
    pub const GOOD: u32 = 12102;
    pub const BAD: u32 = 12103;
    pub const CLEAR: u32 = 12020;
    pub const FAILED: u32 = 12021;
}
/// `mg_lm_mu.2ld` groups of the popups and the result.
pub mod group {
    pub const BAD: u16 = 0x8c;
    pub const GOOD: u16 = 0x8d;
    pub const PERFECT: u16 = 0x8e;
    pub const CLEAR: u16 = 0x8f;
    pub const FAILED: u16 = 0x90;
}

impl Song {
    /// Op 0x32: a new song with beat `beat` (mode from the event, 901 → 1).
    pub fn new(mode: u8, beat: u16) -> Self {
        Self {
            mode,
            beat,
            score: 0,
            combo: 0,
            max_combo: 0,
            counter: 5,
            counter_frame: None,
            hit: None,
        }
    }

    fn gain(&self, g: i32) -> i32 {
        if self.mode == 5 && g < 1 { 0 } else { g }
    }

    /// FUN_1402d9c70 / FUN_1402da010: a Perfect. Returns the popup group.
    pub fn perfect(&mut self, value: i32, jump: u16, frame: u32) -> u16 {
        self.combo += 1;
        self.max_combo = self.max_combo.max(self.combo);
        if self.counter > 0 && self.counter_frame != Some(frame) {
            self.counter -= 1;
            self.counter_frame = Some(frame);
        }
        let gain = self.gain((value as f32 * 1.5) as i32);
        self.score += gain;
        self.hit = Some(jump);
        if gain < 1 { group::BAD } else { group::PERFECT }
    }

    /// FUN_1402d9bc0 / FUN_1402ddb10: a Good, which breaks the combo.
    pub fn good(&mut self, value: i32, jump: u16) -> u16 {
        self.combo = 0;
        let gain = self.gain(value);
        self.score += gain;
        self.hit = Some(jump);
        if gain < 1 { group::BAD } else { group::GOOD }
    }

    /// FUN_1402dd9b0: a Bad or a Miss. Only songs 3 and 5 score it.
    pub fn bad(&mut self, value: i32, frame: u32) -> u16 {
        self.combo = 0;
        if self.counter < 5 && self.counter_frame != Some(frame) {
            self.counter += 1;
            self.counter_frame = Some(frame);
        }
        let back = -value;
        match self.mode {
            3 => {
                self.score += back;
                if back > 0 { group::PERFECT } else { group::BAD }
            }
            5 if back > 0 => {
                self.score += back;
                group::PERFECT
            }
            _ => group::BAD,
        }
    }

    /// One frame of song 3's gauge.
    pub fn frame(&mut self) {
        if self.mode == 3 {
            self.score = self.score.clamp(-GAUGE3_LIMIT, GAUGE3_LIMIT);
        }
    }

    /// Op 0x34: the frame to jump to (the last hit's, else the default),
    /// clearing the hit.
    pub fn seek(&mut self, default: u16) -> u16 {
        self.hit.take().unwrap_or(default)
    }

    /// FUN_1402d9ee0 (signal 100): cleared or not.
    pub fn cleared(&self) -> bool {
        match self.mode {
            1 => self.counter != 5,
            2 => self.max_combo >= 5,
            3 => self.score >= 6000,
            4 => self.score >= 8000,
            5 => self.score >= 30000,
            _ => self.score != 0,
        }
    }
}

/// A live note of kinds 0–5: its time and whether a press was judged.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Live {
    pub note: Note,
    pub t: i32,
    pub judged: bool,
    /// A mash's presses (kind 6).
    pub presses: u32,
}

/// What a note did this frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    Waiting,
    /// Judged by a press, with the popup group.
    Judged(Judge, u16),
    /// Expired; `missed` when never pressed (the miss's popup group).
    Expired(Option<u16>),
}

impl Live {
    pub fn new(note: Note) -> Self {
        Self {
            note,
            t: 0,
            judged: false,
            presses: 0,
        }
    }

    /// One frame with a new press of the note's button or not (`frame` is
    /// the event frame, for the counter's once-per-frame rule).
    pub fn tick(&mut self, song: &mut Song, pressed: bool, frame: u32) -> Outcome {
        let n = self.note;
        let target = n.target(song.beat);
        let half = i32::from(n.half);
        let v = n.signed_value();
        let t = self.t;
        self.t += 1;
        if t >= target + half {
            return Outcome::Expired(if self.judged || self.presses > 0 {
                None
            } else if n.kind == 6 {
                // FUN_1402dd960: no combo reset.
                let c = song.combo;
                let g = song.bad(v, frame);
                song.combo = c;
                Some(g)
            } else {
                Some(song.bad(v, frame))
            });
        }
        if n.kind == 6 {
            // FUN_1402dfa80: every press from A to T scores; the first 3
            // (5 when N > 3) as Good, the rest as Perfect; the combo stays.
            if pressed && t >= i32::from(n.lead) && t <= target {
                self.presses += 1;
                let limit = if n.beats < 4 { 3 } else { 5 };
                let c = song.combo;
                let (j, g) = if self.presses <= limit {
                    (Judge::Good, song.good(v, n.jump))
                } else {
                    (Judge::Perfect, song.perfect(v, n.jump, frame))
                };
                song.combo = c;
                song.max_combo = song.max_combo.max(c);
                return Outcome::Judged(j, g);
            }
            return Outcome::Waiting;
        }
        if self.judged || !pressed {
            return Outcome::Waiting;
        }
        match zone(t, target, i32::from(song.beat), half) {
            Some(j) => {
                self.judged = true;
                let g = match j {
                    Judge::Perfect => song.perfect(v, n.jump, frame),
                    Judge::Good => song.good(v, n.jump),
                    Judge::Bad => song.bad(v, frame),
                };
                Outcome::Judged(j, g)
            }
            None => Outcome::Waiting,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 902's first note: F 243, kind 2, N 2, A 10, W 6, V 100, P 26 → T 62.
    fn first() -> Note {
        Note {
            spawn: 243,
            kind: 2,
            beats: 2,
            lead: 10,
            half: 6,
            value: 100,
            jump: 300,
        }
    }

    #[test]
    fn the_zones_of_a_note() {
        assert_eq!(first().target(26), 62);
        let z = |t| zone(t, 62, 26, 6);
        assert_eq!(z(35), None);
        assert_eq!(z(36), Some(Judge::Bad));
        assert_eq!(z(54), Some(Judge::Bad));
        assert_eq!(z(55), Some(Judge::Good));
        assert_eq!(z(59), Some(Judge::Good));
        assert_eq!(z(60), Some(Judge::Perfect));
        assert_eq!(z(62), Some(Judge::Perfect));
        assert_eq!(z(63), Some(Judge::Bad));
        assert_eq!(z(67), Some(Judge::Bad));
        assert_eq!(z(68), None);
    }

    #[test]
    fn a_perfect_press_scores_one_and_a_half_and_counts_the_combo() {
        let mut song = Song::new(2, 26);
        let mut n = Live::new(first());
        for t in 0..61 {
            assert_eq!(n.tick(&mut song, false, t), Outcome::Waiting);
        }
        assert_eq!(
            n.tick(&mut song, true, 61),
            Outcome::Judged(Judge::Perfect, group::PERFECT)
        );
        assert_eq!((song.score, song.combo, song.hit), (150, 1, Some(300)));
        // One press per note.
        assert_eq!(n.tick(&mut song, true, 62), Outcome::Waiting);
        assert_eq!(song.seek(9), 300);
        assert_eq!(song.seek(9), 9);
    }

    #[test]
    fn a_missed_note_breaks_the_combo_and_only_song_3_pays_for_it() {
        let mut song = Song::new(2, 26);
        song.combo = 4;
        let mut n = Live::new(first());
        let mut out = Outcome::Waiting;
        for t in 0..=68 {
            out = n.tick(&mut song, false, t);
        }
        assert_eq!(out, Outcome::Expired(Some(group::BAD)));
        assert_eq!((song.combo, song.score), (0, 0));
        let mut three = Song::new(3, 26);
        three.bad(100, 0);
        assert_eq!(three.score, -100);
        // A hold-off note (kind 1) left alone pays in songs 3 and 5.
        let mut five = Song::new(5, 26);
        assert_eq!(five.bad(-100, 0), group::PERFECT);
        assert_eq!(five.score, 100);
    }

    #[test]
    fn a_mash_scores_good_then_perfect_without_touching_the_combo() {
        let mut song = Song::new(4, 12);
        song.combo = 2;
        let note = Note {
            kind: 6,
            beats: 2,
            lead: 4,
            ..first()
        };
        let mut n = Live::new(note);
        let mut judged = Vec::new();
        for t in 0..40 {
            if let Outcome::Judged(j, _) = n.tick(&mut song, t % 2 == 0, t) {
                judged.push(j);
            }
        }
        assert_eq!(&judged[..3], &[Judge::Good; 3]);
        assert!(judged[3..].iter().all(|&j| j == Judge::Perfect));
        assert_eq!(song.combo, 2);
    }

    #[test]
    fn each_song_has_its_clear_rule() {
        let mut one = Song::new(1, 18);
        assert!(!one.cleared());
        one.perfect(100, 0, 1);
        assert!(one.cleared());
        let mut two = Song::new(2, 26);
        for f in 0..5 {
            two.perfect(100, 0, f);
        }
        assert!(two.cleared());
        let mut three = Song::new(3, 18);
        three.score = 20000;
        three.frame();
        assert_eq!(three.score, GAUGE3_LIMIT);
        assert!(three.cleared());
        assert!(!Song::new(5, 13).cleared());
        let mut zero = Song::new(0, 18);
        zero.good(10, 0);
        assert!(zero.cleared());
    }
}

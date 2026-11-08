//! The mission machinery the three minigames end through: the frame timer, the
//! counters, the per-mission script (trigger 10 of `msn/us/PO0x_MS?01[_FREE].bar`) and
//! the save record rule.

use crate::pooh::formats::{CounterDef, MissionRecord};
use crate::pooh::{Event, Game, Mode};

/// FUN_1403aabe0 signals the minigames use.
pub const SIGNAL_CLEAR: i32 = 0x15;
/// FUN_1401571b0: the countdown reached 0.
pub const SIGNAL_TIME_UP: i32 = 0x4a;
/// FUN_1403fa230: a counter fell to 0 / reached its maximum.
pub const SIGNAL_COUNTER_EMPTY: i32 = 0x0e;
pub const SIGNAL_COUNTER_FULL: i32 = 0x7b;

/// Frames per timer second (FUN_140157140: `IMUL EAX,ECX,0x3c`).
pub const FRAMES_PER_SECOND: i32 = 0x3c;

/// The mission countdown (FUN_140157140 start, FUN_1401571b0 per frame).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Timer {
    pub remaining: i32,
    pub paused: bool,
    running: bool,
}

impl Timer {
    // FUN_140157140: seconds * 0x3c frames, counting down.
    pub fn new(seconds: i32) -> Self {
        Timer {
            remaining: seconds * FRAMES_PER_SECOND,
            paused: false,
            running: true,
        }
    }

    // FUN_1401571b0 (countdown branch): remaining = start + total - now; at <= 0 it
    // stops at 0 and raises 0x4a once.
    pub fn tick(&mut self, frames: i32) -> Option<i32> {
        if !self.running || self.paused {
            return None;
        }
        self.remaining -= frames;
        if self.remaining > 0 {
            return None;
        }
        self.remaining = 0;
        self.running = false;
        Some(SIGNAL_TIME_UP)
    }
}

/// A mission counter (FUN_1403fa230).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Counter {
    pub number: u8,
    pub value: i32,
    pub max: i32,
    pub first: i32,
    pub warning: i32,
    pub warned: bool,
    pub hidden: bool,
}

impl Counter {
    pub fn from_def(d: &CounterDef) -> Self {
        Counter {
            number: d.number,
            value: d.first,
            max: d.max,
            first: d.first,
            warning: d.warning,
            warned: false,
            hidden: false,
        }
    }

    // FUN_1403fa230: clamp to 0..max; leaving the range from inside raises 0x7b at the
    // top or 0x0e at the bottom; then the warning test of FUN_1403fa230's end.
    pub fn set(&mut self, v: i32, out: &mut Vec<Event>) {
        let mut v = v;
        if v >= self.max {
            if self.value < self.max {
                out.push(Event::Signal {
                    signal: SIGNAL_COUNTER_FULL,
                    arg: self.number as i32,
                });
            }
            v = self.max;
        } else if v < 1 {
            if self.value > 0 {
                out.push(Event::Signal {
                    signal: SIGNAL_COUNTER_EMPTY,
                    arg: self.number as i32,
                });
            }
            v = 0;
        }
        if self.warning > 0 {
            let on = if self.warning < self.first {
                v <= self.warning
            } else {
                self.warning <= v
            };
            if on != self.warned {
                self.warned = on;
                out.push(Event::CounterWarning {
                    number: self.number,
                    on,
                });
            }
        }
        self.value = v;
        out.push(Event::Counter {
            number: self.number,
            value: v,
        });
    }
}

/// A minigame record: save + 0x3db4 + 8 * index, `{u8 state, pad, u32 value}`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ScoreRecord {
    pub state: u8,
    pub value: u32,
}

/// Save offset of the minigame records (FUN_1403e6690: DAT_1409ad664 - DAT_1409a98b0).
pub const SAVE_RECORDS: usize = 0x3db4;

pub fn record_offset(index: u16) -> usize {
    SAVE_RECORDS + 8 * index as usize
}

impl ScoreRecord {
    /// State 1: the FREE run started; 5: points.
    pub const PLAYED: u8 = 1;
    pub const POINTS: u8 = 5;

    pub fn read(save: &[u8], index: u16) -> Option<Self> {
        let o = record_offset(index);
        let b = save.get(o..o + 8)?;
        Some(ScoreRecord {
            state: b[0],
            value: u32::from_le_bytes([b[4], b[5], b[6], b[7]]),
        })
    }

    pub fn write(&self, save: &mut [u8], index: u16) -> bool {
        let o = record_offset(index);
        let Some(b) = save.get_mut(o..o + 8) else {
            return false;
        };
        b[0] = self.state;
        b[4..8].copy_from_slice(&self.value.to_le_bytes());
        true
    }

    // FUN_140437c80 (trap 4:37 score_update via FUN_140433950): a kind at or above the
    // stored one replaces it; the same kind replaces it only when better (types 4 and 6
    // are lower-is-better times, the rest higher-is-better).
    pub fn update(&mut self, kind: u8, value: u32) -> bool {
        if self.state > kind {
            return false;
        }
        let lower_better = kind.wrapping_sub(4) & !2 == 0;
        let better = if lower_better {
            value < self.value
        } else {
            self.value < value
        };
        if kind != self.state || better {
            self.state = kind;
            self.value = value;
            return true;
        }
        false
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    Complete,
    Failed,
}

/// The mission a minigame runs inside: its timer, counters and script rules.
#[derive(Clone, Debug, PartialEq)]
pub struct Mission {
    pub game: Game,
    pub mode: Mode,
    pub timer: Option<Timer>,
    pub counters: Vec<Counter>,
    /// The FREE script's record (score_get) and its best-counter number.
    pub record: Option<ScoreRecord>,
    best_counter: u8,
    pub outcome: Option<Outcome>,
}

impl Mission {
    pub fn new(game: Game, mode: Mode, rec: &MissionRecord) -> Self {
        Mission {
            game,
            mode,
            timer: rec.timers().first().map(|t| Timer::new(t.first)),
            counters: rec.counters().iter().map(Counter::from_def).collect(),
            record: None,
            best_counter: 0,
            outcome: None,
        }
    }

    pub fn counter(&self, number: u8) -> Option<&Counter> {
        self.counters.iter().find(|c| c.number == number)
    }

    // FUN_1403fb2b0(delta, counter): only a counter the mission made moves.
    pub fn add(&mut self, number: u8, delta: i32, out: &mut Vec<Event>) {
        let start = out.len();
        if let Some(c) = self.counters.iter_mut().find(|c| c.number == number) {
            let v = c.value + delta;
            c.set(v, out);
        }
        self.drain_from(out, start);
    }

    // FREE scripts, trigger 3 (word 108/108/119): score_get, mark played, show the
    // best counter (#1, or #2 for Balloon Bounce) or hide it, and arm the "new best"
    // warning on counter #0 at best + 1 (set_count_param by analogy with 4:19).
    pub fn begin(&mut self, saved: ScoreRecord, out: &mut Vec<Event>) {
        if self.mode != Mode::Free {
            return;
        }
        self.best_counter = if self.game == Game::BalloonBounce {
            2
        } else {
            1
        };
        let mut rec = saved;
        if rec.update(ScoreRecord::PLAYED, 0) {
            out.push(Event::RecordWritten {
                record: self.game.record(),
                state: rec.state,
                value: rec.value,
            });
        }
        self.record = Some(rec);
        let best = self.best_counter;
        if rec.state <= 2 {
            if let Some(c) = self.counters.iter_mut().find(|c| c.number == best) {
                c.hidden = true;
            }
            out.push(Event::CounterHidden(best));
            return;
        }
        if rec.state != 6
            && let Some(c) = self.counters.iter_mut().find(|c| c.number == 0)
        {
            c.first = 0;
            c.warning = rec.value as i32 + 1;
        }
        if let Some(c) = self.counters.iter_mut().find(|c| c.number == best) {
            c.set(rec.value as i32, out);
        }
    }

    /// Per frame: the countdown.
    pub fn tick(&mut self, frames: i32, out: &mut Vec<Event>) {
        if self.outcome.is_some() {
            return;
        }
        let start = out.len();
        if let Some(t) = self.timer.as_mut()
            && let Some(s) = t.tick(frames)
        {
            out.push(Event::Signal { signal: s, arg: 0 });
        }
        self.drain_from(out, start);
    }

    /// Runs the mission script on every signal in `out`.
    pub fn drain(&mut self, out: &mut Vec<Event>) {
        self.drain_from(out, 0);
    }

    /// Runs the mission script on the signals from `out[start..]`.
    pub fn drain_from(&mut self, out: &mut Vec<Event>, start: usize) {
        let mut i = start;
        while i < out.len() {
            if let Event::Signal { signal, arg } = out[i] {
                let mut more = Vec::new();
                self.signal(signal, arg, &mut more);
                out.splice(i + 1..i + 1, more);
            }
            i += 1;
        }
    }

    // Trigger 10 of the six scripts (their bdx disassembly). The first signal
    // that matches locks the mission (trap 4:54); later ones are ignored (4:55).
    fn signal(&mut self, signal: i32, arg: i32, out: &mut Vec<Event>) {
        if self.outcome.is_some() {
            return;
        }
        let (clear, fail) = match (self.game, self.mode) {
            (Game::BlusteryRescue, Mode::Story) => (SIGNAL_CLEAR, Some(SIGNAL_TIME_UP)),
            (Game::HunnySlider, Mode::Story) => (SIGNAL_CLEAR, Some(SIGNAL_COUNTER_EMPTY)),
            (Game::BalloonBounce, Mode::Story) => (SIGNAL_COUNTER_FULL, Some(SIGNAL_TIME_UP)),
            (Game::BalloonBounce, Mode::Free) => (SIGNAL_COUNTER_EMPTY, None),
            (_, Mode::Free) => (SIGNAL_CLEAR, None),
            // MS?00 has no installed script.
            (_, Mode::First) => return,
        };
        if Some(signal) == fail {
            self.outcome = Some(Outcome::Failed);
            out.push(Event::MissionFailed);
            return;
        }
        if signal != clear {
            return;
        }
        if self.mode == Mode::Free {
            // PO08's script also asks for counter 1 (the lives).
            if self.game == Game::BalloonBounce && arg != 1 {
                return;
            }
            let points = self.counter(0).map_or(0, |c| c.value.max(0) as u32);
            if let Some(rec) = self.record.as_mut()
                && rec.update(ScoreRecord::POINTS, points)
            {
                out.push(Event::RecordWritten {
                    record: self.game.record(),
                    state: rec.state,
                    value: rec.value,
                });
                out.push(Event::CounterWarning {
                    number: 0,
                    on: true,
                });
            }
        }
        self.outcome = Some(Outcome::Complete);
        out.push(Event::MissionComplete);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn def(first: i32, max: i32, warning: i32, number: u8) -> CounterDef {
        CounterDef {
            first,
            max,
            max_flag: false,
            warning,
            layout: 0,
            side: 0,
            number,
        }
    }

    #[test]
    fn record_rule_keeps_the_best() {
        let mut r = ScoreRecord::default();
        assert!(r.update(1, 0));
        assert!(!r.update(1, 0));
        assert!(r.update(5, 30));
        assert!(!r.update(5, 20));
        assert!(r.update(5, 31));
        assert!(!r.update(1, 0));
        let mut t = ScoreRecord {
            state: 4,
            value: 500,
        };
        assert!(t.update(4, 400));
        assert!(!t.update(4, 450));
        let mut save = vec![0u8; 0x5000];
        assert!(
            ScoreRecord {
                state: 5,
                value: 77
            }
            .write(&mut save, 18)
        );
        assert_eq!(save[0x3e44], 5);
        assert_eq!(ScoreRecord::read(&save, 18).unwrap().value, 77);
    }

    #[test]
    fn counter_edges_signal_once() {
        let mut c = Counter::from_def(&def(10, 10, 0, 0));
        let mut out = Vec::new();
        c.set(9, &mut out);
        c.set(0, &mut out);
        c.set(-3, &mut out);
        let sig: Vec<_> = out
            .iter()
            .filter(|e| matches!(e, Event::Signal { .. }))
            .collect();
        assert_eq!(
            sig,
            [&Event::Signal {
                signal: SIGNAL_COUNTER_EMPTY,
                arg: 0
            }]
        );
        assert_eq!(c.value, 0);
    }

    #[test]
    fn timer_counts_frames() {
        let mut t = Timer::new(1);
        assert_eq!(t.tick(59), None);
        assert_eq!(t.tick(1), Some(SIGNAL_TIME_UP));
        assert_eq!(t.tick(1), None);
    }

    fn free_record(game: Game) -> MissionRecord {
        let mut subs = Vec::new();
        let c = |first: u32, max: u32, number: u32| crate::pooh::formats::SubRecord {
            kind: 5,
            words: vec![first, max, 0, 10 | number << 24],
        };
        subs.push(c(0, 99999, 0));
        if game == Game::BalloonBounce {
            subs.push(c(3, 3, 1));
            subs.push(c(0, 99999, 2));
        } else {
            subs.push(c(0, 99999, 1));
        }
        MissionRecord {
            number: 0xff,
            flags: 0x140,
            class: 2,
            done_bit: 0x20,
            subs,
        }
    }

    #[test]
    fn free_run_writes_points_on_clear() {
        let rec = free_record(Game::BlusteryRescue);
        let mut m = Mission::new(Game::BlusteryRescue, Mode::Free, &rec);
        let mut out = Vec::new();
        m.begin(
            ScoreRecord {
                state: 5,
                value: 40,
            },
            &mut out,
        );
        assert_eq!(m.counter(1).unwrap().value, 40);
        assert_eq!(m.counter(0).unwrap().warning, 41);
        m.add(0, 50, &mut out);
        assert!(out.contains(&Event::CounterWarning {
            number: 0,
            on: true
        }));
        out.clear();
        out.push(Event::Signal {
            signal: SIGNAL_CLEAR,
            arg: 0,
        });
        m.drain(&mut out);
        assert!(out.contains(&Event::RecordWritten {
            record: 17,
            state: 5,
            value: 50
        }));
        assert_eq!(m.outcome, Some(Outcome::Complete));
    }

    #[test]
    fn story_fail_paths() {
        let rec = MissionRecord {
            number: 3,
            flags: 0,
            class: 0x1f,
            done_bit: 0xe,
            subs: vec![crate::pooh::formats::SubRecord {
                kind: 4,
                words: vec![1, 1, 0, 13],
            }],
        };
        let mut m = Mission::new(Game::BlusteryRescue, Mode::Story, &rec);
        let mut out = Vec::new();
        m.tick(60, &mut out);
        assert!(out.contains(&Event::MissionFailed));
        assert_eq!(m.outcome, Some(Outcome::Failed));
    }
}

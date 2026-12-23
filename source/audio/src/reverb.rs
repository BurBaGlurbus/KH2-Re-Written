//! The room reverb (Sd ReverbXA2, FUN_1400a9710; sound-placement research
//! §4). The exe builds one XAudio2 reverb in code (the engine config's
//! ROUT/EFCT chunks are empty): sending voices reach the master dry at
//! presetDry (1.0) and, summed to mono, through the reverb at
//! presetWet × level on left and right (FUN_1400aa320). Sound init selects
//! preset 4 (FUN_1401437b0 → SetPreset(4): decay 2.2 s, HF decay ratio
//! 0.05, delays 5 ms, diffusion 5, density 20); the room sets the level
//! from its 12soundinfo row (+0x00 × 0.01, -1 → 0.2, FUN_140137c00).
//!
//! XAudio2's reverb algorithm is not reproduced: this is a Schroeder
//! reverb (four damped combs, two all-passes) tuned to preset 4's decay
//! time and HF damping [inference].

/// presetWet of preset 4 (DAT_140609450[3]).
pub const PRESET_WET: f32 = 0.3;
/// Preset 4's decay time in seconds.
const DECAY: f32 = 2.2;
/// Comb and all-pass lengths at 44.1 kHz (Freeverb's), scaled to the rate.
const COMBS: [usize; 4] = [1116, 1188, 1277, 1356];
const ALLPASSES: [usize; 2] = [556, 441];
/// Preset 4's high frequencies die 20 times faster (DecayHFRatio 0.05):
/// a strong one-pole damping in the combs [inference].
const DAMPING: f32 = 0.6;
/// A tail smaller than this is silence (`Reverb::add`).
const STILL: f32 = 1e-20;

/// FUN_140137c00: a row's reverb word as the level (−1 → 20).
pub fn level(row: i16) -> f32 {
    let row = if row < 0 { 20 } else { row };
    row as f32 * 0.01
}

struct Comb {
    buffer: Vec<f32>,
    at: usize,
    feedback: f32,
    store: f32,
}

impl Comb {
    fn process(&mut self, x: f32) -> f32 {
        let y = self.buffer[self.at];
        self.store = y * (1. - DAMPING) + self.store * DAMPING;
        self.buffer[self.at] = x + self.store * self.feedback;
        // (The same index as `(at + 1) % len`, without a division per sample.)
        self.at += 1;
        if self.at == self.buffer.len() {
            self.at = 0;
        }
        y
    }
}

struct Allpass {
    buffer: Vec<f32>,
    at: usize,
}

impl Allpass {
    fn process(&mut self, x: f32) -> f32 {
        let b = self.buffer[self.at];
        let y = b - x;
        self.buffer[self.at] = x + b * 0.5;
        // (The same index as `(at + 1) % len`, without a division per sample.)
        self.at += 1;
        if self.at == self.buffer.len() {
            self.at = 0;
        }
        y
    }
}

pub struct Reverb {
    combs: Vec<Comb>,
    allpasses: Vec<Allpass>,
    /// Nothing is left ringing: every cell is zero, so silence in gives
    /// silence out and `add` has nothing to do.
    still: bool,
    /// The wet return on left and right: presetWet × level.
    pub wet: f32,
}

impl Reverb {
    pub fn new(rate: u32) -> Self {
        let scale = rate as f32 / 44_100.;
        let combs = COMBS
            .iter()
            .map(|&n| {
                let len = ((n as f32 * scale) as usize).max(1);
                // T60: the loop loses 60 dB over DECAY seconds.
                let feedback = 10f32.powf(-3. * len as f32 / (rate as f32 * DECAY));
                Comb {
                    buffer: vec![0.; len],
                    at: 0,
                    feedback,
                    store: 0.,
                }
            })
            .collect();
        let allpasses = ALLPASSES
            .iter()
            .map(|&n| Allpass {
                buffer: vec![0.; ((n as f32 * scale) as usize).max(1)],
                at: 0,
            })
            .collect();
        Self {
            combs,
            allpasses,
            still: true,
            wet: PRESET_WET * level(-1),
        }
    }

    /// Adds the wet return of the mono `send` to the stereo `sum`.
    ///
    /// Once the last sending sound has died away the tail falls to the
    /// smallest floats there are and stays there for good (rounding cancels
    /// the decay), where every multiplication is many times slower. A tail
    /// below `STILL` is let go instead: samples are whole numbers up to
    /// 32767, which it is far too small to change.
    pub fn add(&mut self, send: &[f32], sum: &mut [f32]) {
        let silent = send.iter().all(|&x| x == 0.);
        if silent && self.still {
            return;
        }
        for (pair, &x) in sum.as_chunks_mut::<2>().0.iter_mut().zip(send) {
            let y = self.process(x) * self.wet;
            pair[0] += y;
            pair[1] += y;
        }
        self.still = silent && self.settle();
    }

    /// Whether nothing above `STILL` is left; what is left is then cleared.
    fn settle(&mut self) -> bool {
        let quiet = |cells: &[f32]| cells.iter().all(|x| x.abs() < STILL);
        if !self
            .combs
            .iter()
            .all(|c| c.store.abs() < STILL && quiet(&c.buffer))
            || !self.allpasses.iter().all(|a| quiet(&a.buffer))
        {
            return false;
        }
        for c in &mut self.combs {
            c.store = 0.;
            c.buffer.fill(0.);
        }
        for a in &mut self.allpasses {
            a.buffer.fill(0.);
        }
        true
    }

    /// One mono input sample to the wet output.
    fn process(&mut self, x: f32) -> f32 {
        let mut y = self.combs.iter_mut().map(|c| c.process(x)).sum::<f32>() * 0.25;
        for a in &mut self.allpasses {
            y = a.process(y);
        }
        y
    }
}

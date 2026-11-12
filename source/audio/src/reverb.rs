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
            wet: PRESET_WET * level(-1),
        }
    }

    /// One mono input sample to the wet output.
    pub fn process(&mut self, x: f32) -> f32 {
        let mut y = self.combs.iter_mut().map(|c| c.process(x)).sum::<f32>() * 0.25;
        for a in &mut self.allpasses {
            y = a.process(y);
        }
        y
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_rooms_level_scales_preset_fours_wet_return() {
        assert!((level(-1) - 0.2).abs() < 1e-6);
        assert!((level(50) - 0.5).abs() < 1e-6);
        assert!((PRESET_WET * level(20) - 0.06).abs() < 1e-6);
    }

    #[test]
    fn an_impulse_rings_and_decays() {
        let mut r = Reverb::new(48_000);
        let energy = |from: usize, to: usize, r: &mut Reverb, first: bool| {
            (from..to)
                .map(|i| r.process(if first && i == 0 { 1. } else { 0. }).powi(2))
                .sum::<f32>()
        };
        let early = energy(0, 24_000, &mut r, true);
        let late = energy(24_000, 48_000, &mut r, false);
        assert!(early > 0. && late > 0. && late < early);
        // Two seconds on, the tail is down by far more than 30 dB.
        let tail = energy(48_000, 120_000, &mut r, false);
        assert!(tail < early * 1e-3);
    }
}

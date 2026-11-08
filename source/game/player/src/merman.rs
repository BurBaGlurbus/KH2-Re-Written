//! Merman Sora's swimming in Atlantica: `YS::LMPLAYER` (FUN_140405fa0, kind 8)
//! in `YS::ACTION_LM` (action 0x1d, flags 0x18a).
//!
//! Action flag 0x8 turns the shared move request (FUN_1403a8fa0, `YS::PLAYER`
//! slot 37) into a 3D one: the camera-relative stick, flat, at the walk or
//! run speed by the run threshold, plus a vertical part from the logical pad
//! bits 29 (down) and 30 (up), which bit 32 cancels. The velocity
//! (ACTION_LM slot 8, FUN_140424530 → FUN_1403b7ad0) eases toward the request
//! keeping PRTY +0x28 of itself, or decays by PRTY +0x2c; there is no gravity.

/// The merman's kind at obj+0xde0.
pub const KIND: u32 = 8;

/// P_LM100's motions (field variant 2).
pub mod motion {
    pub const IDLE: u16 = 0;
    pub const SWIM: u16 = 1;
    pub const FAST: u16 = 2;
    /// ACTION_LM_SWIM's dash (FUN_140422200).
    pub const DASH: u16 = 0x97;
    /// The dolphin ride's catch and release (message 0x1a5, FUN_140424830).
    pub const DOLPHIN_CATCH: u16 = 0x98;
    pub const DOLPHIN_RELEASE: u16 = 0x99;
    /// A request straight down or straight up.
    pub const SINK: u16 = 0x9a;
    pub const RISE: u16 = 0x9b;
}

/// The motions FUN_140424570 changes to blend over 20 (`DAT_140623bc8`).
pub const BLEND: f32 = 20.;

/// Logical pad bits FUN_1403a8fa0 reads for the vertical part (mode 1's
/// table: raw 0x4080000 → bit 29, raw 0x4020000 → bit 30, raw 0x200 → bit
/// 32). With the default stick role these are the right stick up, the right
/// stick down and R2 [I: names read from the table, not checked in game].
pub mod pad {
    pub const SINK: u64 = 1 << 29;
    pub const RISE: u64 = 1 << 30;
    pub const LEVEL: u64 = 1 << 32;
}

/// The vertical part's sign from the logical pad bits.
pub fn vertical(held: u64) -> f32 {
    if held & pad::LEVEL != 0 {
        0.
    } else if held & pad::SINK != 0 {
        -1.
    } else if held & pad::RISE != 0 {
        1.
    } else {
        0.
    }
}

/// The numbers the swim reads beyond the movement block: PRTY word 8
/// (obj+0x13c, the vertical speed) and the swim dash's SSTM fields.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tuning {
    /// obj+0x13c from PRTY word 8 (FUN_14040a480): 8 for the merman.
    pub vertical_speed: f32,
    /// SSTM +0xe0: the swim dash's burst (18).
    pub dash_speed: f32,
    /// SSTM +0xe4: the request while the dash motion plays (6).
    pub dash_hold: f32,
    /// SSTM +0xe8: its inertia and drag (0.96).
    pub dash_keep: f32,
}

impl Tuning {
    pub fn read(prty: &[u32; 13], sstm: &[u8]) -> Option<Self> {
        let f = |at: usize| {
            sstm.get(at..at + 4)
                .map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]]))
        };
        Some(Self {
            vertical_speed: f32::from_bits(prty[8]),
            dash_speed: f(0xe0)?,
            dash_hold: f(0xe4)?,
            dash_keep: f(0xe8)?,
        })
    }
}

/// The swim's state: the 3D velocity (obj+0x20) and the room's vertical
/// input this tick.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Swim {
    pub velocity: [f32; 3],
    /// -1 down, +1 up, 0 none ([`vertical`]); the room writes it each tick.
    pub vertical: f32,
    /// In ACTION_LM_SWIM's dash (motion 0x97).
    pub dash: bool,
}

/// FUN_1403a8fa0's flag-0x8 branch: the request's unit direction (x, y up,
/// z) and its length. `stick` is the camera-relative stick direction (unit)
/// and `magnitude` its length; `walk`/`run` are obj+0x128/+0x12c.
pub fn request(
    stick: [f32; 2],
    magnitude: f32,
    vertical: f32,
    walk: f32,
    run: f32,
    run_threshold: f32,
    t: &Tuning,
) -> ([f32; 3], f32) {
    let mut d = [0f32; 3];
    if magnitude > 0. {
        let speed = if magnitude >= run_threshold {
            run
        } else {
            walk
        };
        d[0] = stick[0] * speed;
        d[2] = stick[1] * speed;
    }
    d[1] = vertical * t.vertical_speed;
    let len = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
    if len > 0. {
        ([d[0] / len, d[1] / len, d[2] / len], len)
    } else {
        ([0.; 3], 0.)
    }
}

/// FUN_140424570: the motion for a request.
pub fn motion_for(dir: [f32; 3], len: f32, walk: f32, run: f32) -> u16 {
    if len <= 0. {
        motion::IDLE
    } else if dir[0] == 0. && dir[2] == 0. {
        if dir[1] >= 0. {
            motion::RISE
        } else {
            motion::SINK
        }
    } else if len >= (walk + run) * 0.5 {
        motion::FAST
    } else {
        motion::SWIM
    }
}

impl Swim {
    /// FUN_1403b7ad0 in 3D: toward `dir × len` keeping `keep` of the
    /// velocity, or the velocity × `decay` with no request. Returns the
    /// displacement over `dt` ticks.
    pub fn step(&mut self, dir: [f32; 3], len: f32, keep: f32, decay: f32, dt: f32) -> [f32; 3] {
        for (v, d) in self.velocity.iter_mut().zip(dir) {
            *v = if len > 0. {
                d * len * (1. - keep) + *v * keep
            } else {
                *v * decay
            };
        }
        self.velocity.map(|v| v * dt)
    }

    /// FUN_140422200 (message 0x1a6): the swim dash along `dir` (flat,
    /// unit), at the burst speed.
    pub fn start_dash(&mut self, dir: [f32; 2], t: &Tuning) {
        self.velocity = [dir[0] * t.dash_speed, 0., dir[1] * t.dash_speed];
        self.dash = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tuning() -> Tuning {
        Tuning {
            vertical_speed: 8.,
            dash_speed: 18.,
            dash_hold: 6.,
            dash_keep: 0.96,
        }
    }

    #[test]
    fn the_request_mixes_the_stick_and_the_vertical_bits() {
        let t = tuning();
        let (d, len) = request([0., 1.], 1., 0., 2., 7., 0.8, &t);
        assert_eq!((d, len), ([0., 0., 1.], 7.));
        let (d, len) = request([0., 1.], 0.5, 1., 2., 7., 0.8, &t);
        assert!((len - (4. + 64f32).sqrt()).abs() < 1e-4);
        assert!(d[1] > 0.9);
        assert_eq!(request([0.; 2], 0., 0., 2., 7., 0.8, &t).1, 0.);
        assert_eq!(vertical(pad::RISE), 1.);
        assert_eq!(vertical(pad::SINK | pad::RISE), -1.);
        assert_eq!(vertical(pad::LEVEL | pad::RISE), 0.);
    }

    #[test]
    fn the_motion_follows_the_request() {
        assert_eq!(motion_for([0.; 3], 0., 2., 7.), motion::IDLE);
        assert_eq!(motion_for([0., 1., 0.], 8., 2., 7.), motion::RISE);
        assert_eq!(motion_for([0., -1., 0.], 8., 2., 7.), motion::SINK);
        assert_eq!(motion_for([0., 0., 1.], 2., 2., 7.), motion::SWIM);
        assert_eq!(motion_for([0., 0., 1.], 7., 2., 7.), motion::FAST);
    }

    #[test]
    fn the_velocity_eases_in_and_coasts_out() {
        let mut s = Swim::default();
        let d = s.step([0., 0., 1.], 7., 0.85, 0.92, 2.);
        assert!((s.velocity[2] - 1.05).abs() < 1e-4);
        assert!((d[2] - 2.1).abs() < 1e-4);
        s.step([0.; 3], 0., 0.85, 0.92, 2.);
        assert!((s.velocity[2] - 1.05 * 0.92).abs() < 1e-4);
    }

    #[test]
    fn the_tuning_reads_word_8_and_the_dash_fields() {
        let mut prty = [0u32; 13];
        prty[8] = 8f32.to_bits();
        let mut sstm = vec![0u8; 0xf0];
        for (at, v) in [(0xe0, 18f32), (0xe4, 6.), (0xe8, 0.96)] {
            sstm[at..at + 4].copy_from_slice(&v.to_le_bytes());
        }
        assert_eq!(Tuning::read(&prty, &sstm), Some(tuning()));
    }
}

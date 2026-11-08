//! Where a sound is heard from, as the PC executable's Sd engine places a
//! voice (sound-engine research §2): the listener is the camera
//! (FUN_14019cba0 → FUN_140137e20), every sound on a 3D bus is a PointSound
//! (FUN_140036b40) and the stereo output takes its gains from the speaker
//! panner (FUN_140073a50 → FUN_1400740b0).
//!
//! Positions are the game's world space (+Y down), as the camera's eye and
//! look-at are.

/// FUN_1401437b0 → DAT_1408bbdb8: full volume out to 560 units
/// (0x440C0000), the range the game writes over every sound's "MaxRange"
/// (FUN_140046910).
pub const FULL_RANGE: f32 = 560.;
/// LayoutManager +0x60 (0x3E3851EC): a sound behind the listener loses up
/// to this much volume (FUN_14003fc70).
const REAR_CUT: f32 = 0.18;

/// FUN_1401def80: the silence range from a room's 12soundinfo 3D rate
/// (+0x02, −1 for 100): √rate × 142 × 2.5.
pub fn silence_range(rate: i16) -> f32 {
    let rate = if rate == -1 { 100. } else { rate as f32 };
    rate.max(0.).sqrt() * 142. * 2.5
}

/// FUN_14007aab0 with the game's curve type 6 (FUN_1401437b0 →
/// FUN_14007ac10(6)): a track's volume v plays at 2v − v², music
/// (attribute bit 5) at v.
pub fn curve(v: f32, music: bool) -> f32 {
    if music {
        v
    } else {
        let v = v.clamp(0., 1.);
        2. * v - v * v
    }
}

/// The stereo panner's gains for `pan` in −1..1 (speakers left π, right 0,
/// angle = pan·π/2 − π/2, front/back term 0): cos and sin of (pan + 1)·π/4.
pub fn stereo(pan: f32) -> [f32; 2] {
    let a = (pan.clamp(-1., 1.) + 1.) * std::f32::consts::FRAC_PI_4;
    [a.cos(), a.sin()]
}

/// A request with no position sits on the listener (FUN_1401deb50 copies
/// the camera eye): full volume, centred.
pub fn centred() -> [f32; 2] {
    stereo(0.)
}

/// The camera as the listener: its eye and the axes FUN_140166a20's
/// projection uses (forward to the look-at, down orthogonal to it, right =
/// down × forward).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Listener {
    pub eye: [f32; 3],
    right: [f32; 3],
    down: [f32; 3],
    forward: [f32; 3],
}

fn sub(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn normalize(v: [f32; 3], fallback: [f32; 3]) -> [f32; 3] {
    let l = dot(v, v).sqrt();
    if l > 1e-6 { v.map(|c| c / l) } else { fallback }
}

impl Listener {
    pub fn looking(eye: [f32; 3], look_at: [f32; 3]) -> Self {
        let forward = normalize(sub(look_at, eye), [0., 0., 1.]);
        let down = normalize(
            sub([0., 1., 0.], forward.map(|c| c * forward[1])),
            [0., 1., 0.],
        );
        let right = [
            down[1] * forward[2] - down[2] * forward[1],
            down[2] * forward[0] - down[0] * forward[2],
            down[0] * forward[1] - down[1] * forward[0],
        ];
        Self {
            eye,
            right,
            down,
            forward,
        }
    }

    /// `at` in listener space: +X right, +Y up, −Z forward (§2.2).
    fn relative(&self, at: [f32; 3]) -> [f32; 3] {
        let o = sub(at, self.eye);
        [
            dot(o, self.right),
            -dot(o, self.down),
            -dot(o, self.forward),
        ]
    }

    /// A PointSound's volume and stereo gains for an emitter at `at`
    /// silent from `silence` on (FUN_140046930, FUN_1400459b0,
    /// FUN_14003fc70, FUN_14003e830):
    /// - full volume within [`FULL_RANGE`], then linear down to 0 at
    ///   `silence` (the layout's range volume is 1);
    /// - behind the listener, up to 18% less (the elevation halves it near
    ///   straight above or below);
    /// - pan = the normalized direction's x.
    pub fn place(&self, at: [f32; 3], silence: f32) -> (f32, [f32; 2]) {
        let rel = self.relative(at);
        let d = dot(rel, rel).sqrt();
        if d >= silence {
            return (0., centred());
        }
        let mut v = if d >= FULL_RANGE {
            1. - (d - FULL_RANGE) / (silence - FULL_RANGE)
        } else {
            1.
        };
        use std::f32::consts::{FRAC_PI_2, PI};
        let mut a = rel[2].atan2(rel[0]) + FRAC_PI_2;
        if a >= PI {
            a -= 2. * PI;
        }
        let mut s = (a.abs() - FRAC_PI_2).sin();
        if s >= 0. {
            let e = rel[1].atan2(rel[2]);
            let f = 2. * (1. - e / FRAC_PI_2);
            if f <= 1. {
                s *= f;
            }
            v *= (1. - REAR_CUT * s).max(0.);
        }
        let pan = if d > 1e-6 { rel[0] / d } else { 0. };
        (v, stereo(pan))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f32, b: f32) -> bool {
        (a - b).abs() < 1e-4
    }

    #[test]
    fn the_rate_sets_the_silence_range() {
        assert!(close(silence_range(-1), 3550.));
        assert!(close(silence_range(100), 3550.));
        assert!(close(silence_range(200), 5020.458));
    }

    #[test]
    fn effects_take_the_curve_and_music_does_not() {
        assert!(close(curve(0.5, false), 0.75));
        assert!(close(curve(1., false), 1.));
        assert!(close(curve(0.5, true), 0.5));
    }

    #[test]
    fn the_stereo_law_is_constant_power() {
        let [l, r] = centred();
        assert!(close(l, std::f32::consts::FRAC_1_SQRT_2) && close(l, r));
        assert_eq!(stereo(-1.), [1., 0.]);
        let [l, r] = stereo(1.);
        assert!(close(l, 0.) && close(r, 1.));
    }

    #[test]
    fn distance_side_and_rear_shape_a_point_sound() {
        // Camera at the origin looking down +Z (game space, +Y down).
        let l = Listener::looking([0.; 3], [0., 0., 100.]);
        let silence = silence_range(100);
        // In front, near: full volume, centred.
        let (v, pan) = l.place([0., 0., 300.], silence);
        assert!(close(v, 1.) && close(pan[0], pan[1]));
        // Halfway between the full range and silence.
        let (v, _) = l.place([0., 0., (560. + silence) / 2.], silence);
        assert!(close(v, 0.5));
        assert_eq!(l.place([0., 0., silence + 1.], silence).0, 0.);
        // To the right (screen right is the projection's +x).
        let right = l.right;
        let (_, pan) = l.place(right.map(|c| c * 300.), silence);
        assert!(pan[1] > 0.99 && pan[0] < 0.01);
        // Straight behind: 18% less.
        let (v, _) = l.place([0., 0., -300.], silence);
        assert!(close(v, 0.82));
    }
}

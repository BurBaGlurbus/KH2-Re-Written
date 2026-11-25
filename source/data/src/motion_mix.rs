//! A move's own mix of animations (Mythril Studio's Ability Builder): game
//! motions of the character's skeleton placed on a timeline, each from a
//! point of its own and at a speed of its own, after or on top of each
//! other, faded in and out. The mix is sampled at 60 frames a second into
//! model-space matrices, the frames a type-one (raw) motion holds
//! (`clip_import::raw_motion`), so the game plays it as one motion.
//!
//! A layer blends over what is under it by its weight (0 to 1 across its
//! fades): bone by bone, the parent-relative transforms are mixed
//! (translation and scale in a line, rotation along the shorter arc). Where
//! no layer plays, the last pose holds. A raw motion carries no root
//! motion of its own: what an animation moves Sora by is lost in a mix.
//! [rewrite design: the original has no such mix]
use crate::clip_import::{IDENTITY, Matrix, inverse, mul};
use crate::model_pose::Skinning;
use std::io;

/// Frames a mix holds at most (a minute at 60 a second).
pub const MOST_FRAMES: usize = 3600;

/// One animation of a mix.
#[derive(Clone, Debug, PartialEq)]
pub struct Layer {
    /// The motion set it is from (none: the character's own body set).
    pub set: Option<String>,
    pub number: u16,
    /// Where it plays in the move, first and last frame (60ths).
    pub frames: [f32; 2],
    /// Where in the animation it starts (60ths of its own time).
    pub from: f32,
    /// How many times as fast as the game's.
    pub speed: f32,
    /// Frames it takes to fade in over what is under it, and out.
    pub fade_in: f32,
    pub fade_out: f32,
}

impl Layer {
    /// How much of it shows at move frame `t` (0 to 1; none: not playing).
    pub fn weight(&self, t: f32) -> Option<f32> {
        let [a, b] = self.frames;
        if t < a || t > b {
            return None;
        }
        let mut w: f32 = 1.;
        if self.fade_in > 0. {
            w = w.min((t - a) / self.fade_in);
        }
        if self.fade_out > 0. {
            w = w.min((b - t) / self.fade_out);
        }
        Some(w.clamp(0., 1.))
    }

    /// The animation's own time at move frame `t` (60ths).
    pub fn source_time(&self, t: f32) -> f32 {
        self.from + (t - self.frames[0]).max(0.) * self.speed.max(0.01)
    }
}

/// A motion of a set read for sampling: the motion, its first and last
/// frame and its frames a second.
pub struct Source {
    pub motion: crate::motion::InterpolatedMotion,
    pub first: f32,
    pub last: f32,
    pub fps: f32,
}

impl Source {
    /// Motion `number` of a motion set's bytes (the battle slot with the
    /// weapon out, else the first one the set has).
    pub fn read(set: &[u8], number: u16) -> io::Result<Self> {
        let table = crate::bar::read_bar(set)?;
        let present = |slot: usize| {
            table
                .entries
                .get(slot)
                .is_some_and(|e| e.offset > 0 && e.size > 0)
        };
        let slot = crate::motion::motion_set_index(present, number, true, true)
            .ok_or_else(|| io::Error::other(format!("the motion set has no motion {number}")))?;
        let e = &table.entries[slot];
        let anb = set
            .get(e.offset as usize..e.offset as usize + e.size as usize)
            .ok_or_else(|| io::Error::other("the motion runs past its set"))?;
        let selected =
            crate::motion::read_anb(anb, slot).map_err(|e| io::Error::other(e.to_string()))?;
        let (first, last, fps, _) = selected.motion.frame_window()?;
        let fps = if (1. ..=240.).contains(&fps) {
            fps
        } else {
            60.
        };
        Ok(Self {
            motion: selected.motion,
            first,
            last,
            fps,
        })
    }

    /// Its length in 60ths.
    pub fn length(&self) -> f32 {
        ((self.last - self.first).max(0.) * 60. / self.fps).max(1.)
    }

    /// Every bone's model-space matrix at its own time `t` (60ths, held at
    /// the end). A motion's keys run at 60 a second whatever frame rate it
    /// declares (Sora's sets declare 30: attack 151's window is 0..24, its
    /// keys 0..48), as the test room samples them (`clip_for`: the first
    /// key is the first frame times 60 / fps, then one key a tick).
    fn pose(&self, skin: &Skinning, t: f32) -> io::Result<Vec<Matrix>> {
        let scale = 60. / self.fps;
        let frame = (self.first * scale + t.max(0.)).min(self.last * scale);
        let (matrices, _) = skin.evaluated_matrices(&self.motion, frame)?;
        Ok(matrices
            .iter()
            .map(|m| std::array::from_fn(|i| m[i / 4][i % 4]))
            .collect())
    }
}

/// The mix of `layers` (each with its read motion) on `skin`'s skeleton:
/// every frame's model-space matrices, 60 a second, as long as the last
/// layer's end.
pub fn mix(skin: &Skinning, layers: &[(Layer, &Source)]) -> io::Result<Vec<Vec<Matrix>>> {
    if layers.is_empty() {
        return Err(io::Error::other("a mix needs an animation"));
    }
    let parents: Vec<i32> = skin.bones.iter().map(|b| b.header_i32[1]).collect();
    let end = layers
        .iter()
        .map(|(l, _)| l.frames[1])
        .fold(0f32, f32::max)
        .ceil() as usize;
    let total = (end + 1).clamp(2, MOST_FRAMES);
    // Before anything plays: the first layer's first pose.
    let (first, source) = layers
        .iter()
        .min_by(|a, b| a.0.frames[0].total_cmp(&b.0.frames[0]))
        .expect("a layer");
    let mut held = locals(&parents, &source.pose(skin, first.from)?);
    let mut out = Vec::with_capacity(total);
    for t in 0..total {
        let t = t as f32;
        let mut now = held.clone();
        for (layer, source) in layers {
            let Some(w) = layer.weight(t) else { continue };
            if w <= 0. {
                continue;
            }
            let pose = locals(&parents, &source.pose(skin, layer.source_time(t))?);
            for (a, b) in now.iter_mut().zip(&pose) {
                *a = blend(a, b, w);
            }
        }
        held = now.clone();
        out.push(worlds(&parents, &now));
    }
    Ok(out)
}

/// Model-space matrices to parent-relative ones.
fn locals(parents: &[i32], world: &[Matrix]) -> Vec<Matrix> {
    (0..world.len())
        .map(|i| {
            match parents
                .get(i)
                .and_then(|&p| usize::try_from(p).ok())
                .filter(|&p| p < i)
            {
                Some(p) => inverse(&world[p]).map_or(world[i], |inv| mul(&inv, &world[i])),
                None => world[i],
            }
        })
        .collect()
}

/// Parent-relative matrices back to model space.
fn worlds(parents: &[i32], local: &[Matrix]) -> Vec<Matrix> {
    let mut out: Vec<Matrix> = vec![IDENTITY; local.len()];
    for i in 0..local.len() {
        out[i] = match parents
            .get(i)
            .and_then(|&p| usize::try_from(p).ok())
            .filter(|&p| p < i)
        {
            Some(p) => mul(&out[p], &local[i]),
            None => local[i],
        };
    }
    out
}

type Quat = [f32; 4];

/// A matrix's translation, rotation (x, y, z, w) and scale.
fn decompose(m: &Matrix) -> ([f32; 3], Quat, [f32; 3]) {
    let column = |c: usize| [m[c * 4], m[c * 4 + 1], m[c * 4 + 2]];
    let len = |v: [f32; 3]| (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt().max(1e-8);
    let (x, y, z) = (column(0), column(1), column(2));
    let s = [len(x), len(y), len(z)];
    // R(r, c): row r of column c, without the scale.
    let cols = [x, y, z];
    let r = |row: usize, col: usize| cols[col][row] / s[col];
    let trace = r(0, 0) + r(1, 1) + r(2, 2);
    let q = if trace > 0. {
        let k = (trace + 1.).sqrt() * 2.;
        [
            (r(2, 1) - r(1, 2)) / k,
            (r(0, 2) - r(2, 0)) / k,
            (r(1, 0) - r(0, 1)) / k,
            0.25 * k,
        ]
    } else if r(0, 0) > r(1, 1) && r(0, 0) > r(2, 2) {
        let k = (1. + r(0, 0) - r(1, 1) - r(2, 2)).max(1e-8).sqrt() * 2.;
        [
            0.25 * k,
            (r(0, 1) + r(1, 0)) / k,
            (r(0, 2) + r(2, 0)) / k,
            (r(2, 1) - r(1, 2)) / k,
        ]
    } else if r(1, 1) > r(2, 2) {
        let k = (1. + r(1, 1) - r(0, 0) - r(2, 2)).max(1e-8).sqrt() * 2.;
        [
            (r(0, 1) + r(1, 0)) / k,
            0.25 * k,
            (r(1, 2) + r(2, 1)) / k,
            (r(0, 2) - r(2, 0)) / k,
        ]
    } else {
        let k = (1. + r(2, 2) - r(0, 0) - r(1, 1)).max(1e-8).sqrt() * 2.;
        [
            (r(0, 2) + r(2, 0)) / k,
            (r(1, 2) + r(2, 1)) / k,
            0.25 * k,
            (r(1, 0) - r(0, 1)) / k,
        ]
    };
    ([m[12], m[13], m[14]], normalized(q), s)
}

fn normalized(q: Quat) -> Quat {
    let l = (q[0] * q[0] + q[1] * q[1] + q[2] * q[2] + q[3] * q[3])
        .sqrt()
        .max(1e-8);
    q.map(|v| v / l)
}

fn compose(t: [f32; 3], q: Quat, s: [f32; 3]) -> Matrix {
    let [x, y, z, w] = q;
    // Columns of the rotation, each scaled.
    let c0 = [
        1. - 2. * (y * y + z * z),
        2. * (x * y + z * w),
        2. * (x * z - y * w),
    ];
    let c1 = [
        2. * (x * y - z * w),
        1. - 2. * (x * x + z * z),
        2. * (y * z + x * w),
    ];
    let c2 = [
        2. * (x * z + y * w),
        2. * (y * z - x * w),
        1. - 2. * (x * x + y * y),
    ];
    [
        c0[0] * s[0],
        c0[1] * s[0],
        c0[2] * s[0],
        0.,
        c1[0] * s[1],
        c1[1] * s[1],
        c1[2] * s[1],
        0.,
        c2[0] * s[2],
        c2[1] * s[2],
        c2[2] * s[2],
        0.,
        t[0],
        t[1],
        t[2],
        1.,
    ]
}

/// `a` toward `b` by `w`: translation and scale in a line, the rotation
/// along the shorter arc.
fn blend(a: &Matrix, b: &Matrix, w: f32) -> Matrix {
    if w >= 1. {
        return *b;
    }
    let (ta, qa, sa) = decompose(a);
    let (tb, mut qb, sb) = decompose(b);
    let dot: f32 = (0..4).map(|i| qa[i] * qb[i]).sum();
    if dot < 0. {
        qb = qb.map(|v| -v);
    }
    let line = |x: f32, y: f32| x + (y - x) * w;
    let t = std::array::from_fn(|i| line(ta[i], tb[i]));
    let s = std::array::from_fn(|i| line(sa[i], sb[i]));
    let q = normalized(std::array::from_fn(|i| line(qa[i], qb[i])));
    compose(t, q, s)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A turn about y by `angle` with a translation.
    fn turned(angle: f32, t: [f32; 3]) -> Matrix {
        let half = angle / 2.;
        compose(t, [0., half.sin(), 0., half.cos()], [1.; 3])
    }

    /// Weights follow the fades; a matrix comes back from its parts; a
    /// blend halfway turns halfway and moves halfway; locals and worlds
    /// undo each other.
    #[test]
    fn layers_fade_and_poses_blend() {
        let l = Layer {
            set: None,
            number: 0,
            frames: [10., 30.],
            from: 4.,
            speed: 2.,
            fade_in: 10.,
            fade_out: 5.,
        };
        assert_eq!(l.weight(9.), None);
        assert_eq!(l.weight(10.), Some(0.));
        assert_eq!(l.weight(15.), Some(0.5));
        assert_eq!(l.weight(22.), Some(1.));
        assert_eq!(l.weight(28.), Some(0.4));
        assert_eq!(l.source_time(15.), 14.);

        let m = turned(1.1, [3., -2., 5.]);
        let (t, q, s) = decompose(&m);
        let back = compose(t, q, s);
        assert!(m.iter().zip(&back).all(|(a, b)| (a - b).abs() < 1e-4));

        let half = blend(&turned(0., [0.; 3]), &turned(1., [10., 0., 0.]), 0.5);
        let want = turned(0.5, [5., 0., 0.]);
        assert!(half.iter().zip(&want).all(|(a, b)| (a - b).abs() < 1e-4));

        let parents = [-1, 0, 1];
        let world = [
            turned(0.3, [0., 1., 0.]),
            turned(0.7, [1., 2., 0.]),
            turned(-0.2, [2., 2., 1.]),
        ];
        let again = worlds(&parents, &locals(&parents, &world));
        for (a, b) in world.iter().zip(&again) {
            assert!(a.iter().zip(b).all(|(x, y)| (x - y).abs() < 1e-4));
        }
    }
}

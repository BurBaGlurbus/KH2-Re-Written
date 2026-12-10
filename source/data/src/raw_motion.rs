//! Type-one skeletal motion records. Layout follows pinned OpenKH Motion.cs;
//! playback is an explicit stored-matrix inspection profile, not native timing.
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::io;
pub type Matrix = [[f32; 4]; 4];
pub type Sample = (Vec<Matrix>, [f32; 3]);
pub const PROFILE: &str = "raw_stored_matrix_floor_inspection_v2";

#[derive(Clone, Debug, Serialize)]
pub struct RawMotion {
    pub header_words: [u32; 4],
    pub raw_header_words: [u32; 20],
    pub bone_count: usize,
    pub frame_count: usize,
    pub total_frame_count: usize,
    /// Frame-major, then bone-major, sixteen row-vector matrix words.
    pub animation_matrix_bits: Vec<[u32; 16]>,
    pub position_matrix_bits: Vec<[u32; 16]>,
    pub extra_sha256: String,
    pub extra_size: usize,
}

fn invalid(message: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message)
}
fn range(body: &[u8], offset: u32, length: usize) -> io::Result<&[u8]> {
    if offset > i32::MAX as u32 {
        return Err(invalid("negative raw motion offset"));
    }
    body.get(
        offset as usize
            ..(offset as usize)
                .checked_add(length)
                .ok_or_else(|| invalid("raw range overflow"))?,
    )
    .ok_or_else(|| invalid("raw motion range outside payload"))
}
fn words<const N: usize>(bytes: &[u8]) -> [u32; N] {
    std::array::from_fn(|i| u32::from_le_bytes(bytes[i * 4..i * 4 + 4].try_into().unwrap()))
}
pub fn read(bytes: &[u8]) -> io::Result<RawMotion> {
    if bytes.len() > 32 * 1024 * 1024 {
        return Err(invalid("raw motion exceeds 32 MiB"));
    }
    let body = bytes
        .get(0x90..)
        .ok_or_else(|| invalid("raw motion reserved area absent"))?;
    let header = words::<4>(range(body, 0, 16)?);
    if header[0] != 1 {
        return Err(invalid("not a type-one raw motion"));
    }
    let raw = words::<20>(range(body, 16, 80)?);
    let (bones, frames, total) = (raw[0] as usize, raw[4] as usize, raw[5] as usize);
    if bones == 0 || bones > 2048 || frames > 262144 || total == 0 || total > 262144 {
        return Err(invalid("raw motion counts outside inspection bounds"));
    }
    let matrix_count = bones
        .checked_mul(total)
        .ok_or_else(|| invalid("raw matrix count overflow"))?;
    let animation_length = matrix_count
        .checked_mul(64)
        .filter(|&n| n <= 32 * 1024 * 1024)
        .ok_or_else(|| invalid("raw matrix table exceeds bound"))?;
    if raw[6] < 96 {
        return Err(invalid("raw matrix table overlaps header"));
    }
    let animation_end = (raw[6] as usize)
        .checked_add(animation_length)
        .ok_or_else(|| invalid("raw matrix extent overflow"))?;
    if animation_end > header[2] as usize {
        return Err(invalid("raw matrix table overlaps extra"));
    }
    let animation = range(body, raw[6], animation_length)?;
    let positions = if raw[7] == 0 {
        &[][..]
    } else {
        if (raw[7] as usize) < animation_end {
            return Err(invalid("raw position table overlaps animation"));
        }
        let length = header[2]
            .checked_sub(raw[7])
            .ok_or_else(|| invalid("raw position table order invalid"))?
            as usize;
        if !length.is_multiple_of(64) {
            return Err(invalid("raw position table matrix stride invalid"));
        }
        range(body, raw[7], length)?
    };
    let extra = range(body, header[2], header[3] as usize)?;
    Ok(RawMotion {
        header_words: header,
        raw_header_words: raw,
        bone_count: bones,
        frame_count: frames,
        total_frame_count: total,
        animation_matrix_bits: animation
            .as_chunks::<64>()
            .0
            .iter()
            .map(|b| words::<16>(b))
            .collect(),
        position_matrix_bits: positions
            .as_chunks::<64>()
            .0
            .iter()
            .map(|b| words::<16>(b))
            .collect(),
        extra_sha256: format!("{:x}", Sha256::digest(extra)),
        extra_size: extra.len(),
    })
}
impl RawMotion {
    /// A one-frame table of the given model-space matrices (row-vector words).
    /// It is no source record: it holds the bind pose of an object whose
    /// objentry row names no motion set.
    pub fn held(matrices: Vec<[u32; 16]>) -> Self {
        let mut raw_header_words = [0; 20];
        raw_header_words[4] = 1;
        raw_header_words[17] = 1f32.to_bits();
        raw_header_words[18] = 60f32.to_bits();
        RawMotion {
            header_words: [0; 4],
            raw_header_words,
            bone_count: matrices.len(),
            frame_count: 1,
            total_frame_count: 1,
            animation_matrix_bits: matrices,
            position_matrix_bits: Vec::new(),
            extra_sha256: String::new(),
            extra_size: 0,
        }
    }

    pub fn frame_window(&self) -> io::Result<(f32, f32, f32, f32)> {
        let values: [f32; 4] =
            std::array::from_fn(|i| f32::from_bits(self.raw_header_words[16 + i]));
        if values.iter().any(|v| !v.is_finite()) {
            return Err(invalid("nonfinite raw frame window"));
        }
        Ok((values[0], values[1], values[2], values[3]))
    }
    /// The pose at `frame`. A whole frame is its stored pose exactly; between
    /// two stored poses each bone's turn, size and place go from the earlier
    /// one to the later, so a motion stored at 30 poses a second moves at the
    /// rate it is drawn. A cut is not blended (`cut`): the earlier pose holds
    /// until the later one's frame. Clamped at the table's ends; no installed
    /// clock or root semantics are inferred.
    pub fn sample(&self, frame: f32) -> io::Result<Sample> {
        if !frame.is_finite() {
            return Err(invalid("nonfinite raw sample index"));
        }
        let (start, end, _, _) = self.frame_window()?;
        let last = self
            .total_frame_count
            .checked_sub(1)
            .ok_or_else(|| invalid("raw sample table empty"))?;
        // Source tables use both inclusive and one-past-the-last endpoints.
        // Keep the declared window; this inspection profile holds the final
        // stored pose at an exclusive end instead of inventing an extra pose.
        if end - start != last as f32 && end - start != self.total_frame_count as f32 {
            return Err(invalid("raw timeline does not span stored matrix frames"));
        }
        let at = (frame - start).clamp(0., last as f32);
        let index = at.floor() as usize;
        let held = self.stored(index)?;
        let part = at - index as f32;
        if part < 1e-3 || index >= last {
            return Ok(held);
        }
        let next = self.stored(index + 1)?;
        Ok(between(held, &next, part))
    }

    /// The pose stored at `index`, as it is stored.
    fn stored(&self, index: usize) -> io::Result<Sample> {
        let from = index
            .checked_mul(self.bone_count)
            .ok_or_else(|| invalid("raw sample extent overflow"))?;
        let to = from
            .checked_add(self.bone_count)
            .ok_or_else(|| invalid("raw sample extent overflow"))?;
        let matrices: Vec<_> = self
            .animation_matrix_bits
            .get(from..to)
            .ok_or_else(|| invalid("raw animation sample absent"))?
            .iter()
            .map(|m| {
                std::array::from_fn(|row| {
                    std::array::from_fn(|col| f32::from_bits(m[row * 4 + col]))
                })
            })
            .collect();
        let root = if self.position_matrix_bits.is_empty() {
            [0.; 3]
        } else {
            let m = self
                .position_matrix_bits
                .get(index)
                .ok_or_else(|| invalid("raw position sample absent"))?;
            [
                f32::from_bits(m[12]),
                f32::from_bits(m[13]),
                f32::from_bits(m[14]),
            ]
        };
        if matrices
            .iter()
            .flatten()
            .flatten()
            .chain(root.iter())
            .any(|v| !v.is_finite())
        {
            return Err(invalid("nonfinite raw matrix sample"));
        }
        Ok((matrices, root))
    }
}

/// How far the root may go between two stored poses and still be a move.
const CUT_FAR: f32 = 60.;
/// Two turns closer than this (their quaternions' dot: an eighth of a turn
/// apart) are a move; a quarter of the bones past it at once are a cut.
const CUT_TURN: f32 = 0.9239;

/// A matrix's axes: their lengths and their turn as a unit quaternion
/// (x, y, z, w). None when an axis has no length or the axes are mirrored.
fn turn_of(m: &Matrix) -> Option<([f32; 3], [f32; 4])> {
    let size: [f32; 3] =
        std::array::from_fn(|i| (m[i][0] * m[i][0] + m[i][1] * m[i][1] + m[i][2] * m[i][2]).sqrt());
    if size.iter().any(|s| *s < 1e-6) {
        return None;
    }
    let r: [[f32; 3]; 3] = std::array::from_fn(|i| std::array::from_fn(|j| m[i][j] / size[i]));
    let det = r[0][0] * (r[1][1] * r[2][2] - r[1][2] * r[2][1])
        - r[0][1] * (r[1][0] * r[2][2] - r[1][2] * r[2][0])
        + r[0][2] * (r[1][0] * r[2][1] - r[1][1] * r[2][0]);
    if det < 0.5 {
        return None;
    }
    let trace = r[0][0] + r[1][1] + r[2][2];
    let q = if trace > 0. {
        let s = (trace + 1.).sqrt() * 2.;
        [
            (r[2][1] - r[1][2]) / s,
            (r[0][2] - r[2][0]) / s,
            (r[1][0] - r[0][1]) / s,
            s / 4.,
        ]
    } else if r[0][0] > r[1][1] && r[0][0] > r[2][2] {
        let s = (1. + r[0][0] - r[1][1] - r[2][2]).max(0.).sqrt() * 2.;
        [
            s / 4.,
            (r[0][1] + r[1][0]) / s,
            (r[0][2] + r[2][0]) / s,
            (r[2][1] - r[1][2]) / s,
        ]
    } else if r[1][1] > r[2][2] {
        let s = (1. + r[1][1] - r[0][0] - r[2][2]).max(0.).sqrt() * 2.;
        [
            (r[0][1] + r[1][0]) / s,
            s / 4.,
            (r[1][2] + r[2][1]) / s,
            (r[0][2] - r[2][0]) / s,
        ]
    } else {
        let s = (1. + r[2][2] - r[0][0] - r[1][1]).max(0.).sqrt() * 2.;
        [
            (r[0][2] + r[2][0]) / s,
            (r[1][2] + r[2][1]) / s,
            s / 4.,
            (r[1][0] - r[0][1]) / s,
        ]
    };
    q.iter().all(|v| v.is_finite()).then_some((size, q))
}

/// The pose `part` of the way from `held` to `next`. Each bone's turn goes
/// the short way, its axes' lengths and its place in a line; a bone whose
/// axes cannot be read as a turn has its numbers go in a line. A cut gives
/// `held` as it is: the root goes further than `CUT_FAR`, or a quarter of
/// the bones turn past `CUT_TURN` at once (an actor put elsewhere, or in
/// another pose, between two shots).
fn between((mut matrices, mut root): Sample, (next, next_root): &Sample, part: f32) -> Sample {
    let far = |a: [f32; 3], b: [f32; 3]| {
        (0..3).map(|j| (b[j] - a[j]) * (b[j] - a[j])).sum::<f32>() > CUT_FAR * CUT_FAR
    };
    let place = |m: &Matrix| [m[3][0], m[3][1], m[3][2]];
    if far(root, *next_root)
        || matrices
            .first()
            .zip(next.first())
            .is_some_and(|(a, b)| far(place(a), place(b)))
    {
        return (matrices, root);
    }
    let turns: Vec<_> = matrices
        .iter()
        .zip(next)
        .map(|(a, b)| turn_of(a).zip(turn_of(b)))
        .collect();
    let dot = |a: &[f32; 4], b: &[f32; 4]| (0..4).map(|i| a[i] * b[i]).sum::<f32>();
    let turned = turns
        .iter()
        .flatten()
        .filter(|((_, a), (_, b))| dot(a, b).abs() < CUT_TURN)
        .count();
    if turned * 4 > matrices.len() {
        return (matrices, root);
    }
    for ((m, b), turn) in matrices.iter_mut().zip(next).zip(&turns) {
        match turn {
            Some(((sa, qa), (sb, qb))) => {
                let way = if dot(qa, qb) < 0. { -1. } else { 1. };
                let q: [f32; 4] = std::array::from_fn(|i| qa[i] + (way * qb[i] - qa[i]) * part);
                let long = dot(&q, &q).sqrt().max(1e-6);
                let [x, y, z, w] = q.map(|v| v / long);
                let r = [
                    [
                        1. - 2. * (y * y + z * z),
                        2. * (x * y - z * w),
                        2. * (x * z + y * w),
                    ],
                    [
                        2. * (x * y + z * w),
                        1. - 2. * (x * x + z * z),
                        2. * (y * z - x * w),
                    ],
                    [
                        2. * (x * z - y * w),
                        2. * (y * z + x * w),
                        1. - 2. * (x * x + y * y),
                    ],
                ];
                for i in 0..3 {
                    let size = sa[i] + (sb[i] - sa[i]) * part;
                    for j in 0..3 {
                        m[i][j] = r[i][j] * size;
                    }
                }
            }
            None => {
                for i in 0..3 {
                    for j in 0..3 {
                        m[i][j] += (b[i][j] - m[i][j]) * part;
                    }
                }
            }
        }
        for j in 0..3 {
            m[3][j] += (b[3][j] - m[3][j]) * part;
        }
    }
    for j in 0..3 {
        root[j] += (next_root[j] - root[j]) * part;
    }
    (matrices, root)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A motion of one bone with the given poses: a turn about the up axis
    /// in degrees and a place along x.
    fn motion(poses: &[(f32, f32)]) -> RawMotion {
        let mut raw_header_words = [0; 20];
        raw_header_words[17] = ((poses.len() - 1) as f32).to_bits();
        raw_header_words[18] = 60f32.to_bits();
        RawMotion {
            header_words: [0; 4],
            raw_header_words,
            bone_count: 1,
            frame_count: poses.len(),
            total_frame_count: poses.len(),
            animation_matrix_bits: poses
                .iter()
                .map(|(turn, x)| {
                    let (s, c) = turn.to_radians().sin_cos();
                    [c, 0., -s, 0., 0., 1., 0., 0., s, 0., c, 0., *x, 0., 0., 1.].map(f32::to_bits)
                })
                .collect(),
            position_matrix_bits: Vec::new(),
            extra_sha256: String::new(),
            extra_size: 0,
        }
    }

    #[test]
    fn a_frame_between_two_stored_poses_is_between_them() {
        let m = motion(&[(0., 0.), (40., 10.)]);
        let (whole, _) = m.sample(1.).unwrap();
        assert_eq!(whole[0][3][0], 10.);
        let (half, _) = m.sample(0.5).unwrap();
        let (s, c) = 20f32.to_radians().sin_cos();
        assert!((half[0][0][0] - c).abs() < 1e-3 && (half[0][0][2] + s).abs() < 1e-3);
        assert!((half[0][3][0] - 5.).abs() < 1e-4);
        // Its axes keep their length.
        let long = half[0][0].iter().map(|v| v * v).sum::<f32>().sqrt();
        assert!((long - 1.).abs() < 1e-4);
    }

    #[test]
    fn a_cut_is_not_blended() {
        // The root put far away between two poses, then turned around.
        let m = motion(&[(0., 0.), (0., 500.), (170., 500.)]);
        assert_eq!(m.sample(0.5).unwrap().0[0][3][0], 0.);
        assert_eq!(m.sample(1.5).unwrap().0[0][0][0], 1.);
        assert_eq!(m.sample(1.).unwrap().0[0][3][0], 500.);
    }
}

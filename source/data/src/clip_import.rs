//! An animation made in a 3D program, as the game plays it: a clip's
//! per-frame local joint matrices put on a character's skeleton and written
//! as a type-one ("raw") motion, which stores every bone's model-space
//! matrix for every frame (`raw_motion`, OpenKH Motion.cs's layout) and
//! which the rewrite's posing already plays (`Skinning::sample_evaluated`).
//! [rewrite design: the original has no importer]
//!
//! A clip's joint is put on the skeleton's bone of the same number when it
//! is named `bone_NNN` (the names Mythril Studio gives the rig it exports
//! for 3D programs) or `NNN`, or on the bone a mapping gives it; a bone no
//! joint drives keeps its rest pose. A driven bone takes the joint's change
//! from the joint's own rest pose (rest⁻¹ · frame) on top of the bone's
//! rest pose, so a clip made on the exported rig plays exactly and a clip
//! made on another skeleton plays where the bones point the same way.
//! Matrices are column-major (translation in words 12..15), the layout of
//! a model pose's `matrix_bits`.
use std::io;

pub type Matrix = [f32; 16];

/// A clip: its joints (name, parent among them, local rest matrix) and,
/// for each frame at 60 a second, each joint's local matrix, all in the
/// game's units.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Clip {
    pub name: String,
    pub joints: Vec<(String, Option<usize>)>,
    pub rest: Vec<Matrix>,
    pub frames: Vec<Vec<Matrix>>,
    /// Joints put on bones by hand (name, bone), ahead of the names.
    pub map: Vec<(String, usize)>,
}

pub const IDENTITY: Matrix = [
    1., 0., 0., 0., 0., 1., 0., 0., 0., 0., 1., 0., 0., 0., 0., 1.,
];

/// `a * b`, column-major.
pub fn mul(a: &Matrix, b: &Matrix) -> Matrix {
    let mut out = [0.; 16];
    for c in 0..4 {
        for r in 0..4 {
            out[c * 4 + r] = (0..4).map(|k| a[k * 4 + r] * b[c * 4 + k]).sum();
        }
    }
    out
}

/// The inverse of an affine matrix (a rotation-scale block and a
/// translation); None when it is singular.
pub fn inverse(m: &Matrix) -> Option<Matrix> {
    let a = |r: usize, c: usize| m[c * 4 + r];
    let det = a(0, 0) * (a(1, 1) * a(2, 2) - a(2, 1) * a(1, 2))
        - a(0, 1) * (a(1, 0) * a(2, 2) - a(1, 2) * a(2, 0))
        + a(0, 2) * (a(1, 0) * a(2, 1) - a(1, 1) * a(2, 0));
    if det.abs() < 1e-12 {
        return None;
    }
    let inv = 1. / det;
    let mut o = [0.; 16];
    let mut set = |r: usize, c: usize, v: f32| o[c * 4 + r] = v;
    set(0, 0, (a(1, 1) * a(2, 2) - a(2, 1) * a(1, 2)) * inv);
    set(0, 1, (a(0, 2) * a(2, 1) - a(0, 1) * a(2, 2)) * inv);
    set(0, 2, (a(0, 1) * a(1, 2) - a(0, 2) * a(1, 1)) * inv);
    set(1, 0, (a(1, 2) * a(2, 0) - a(1, 0) * a(2, 2)) * inv);
    set(1, 1, (a(0, 0) * a(2, 2) - a(0, 2) * a(2, 0)) * inv);
    set(1, 2, (a(1, 0) * a(0, 2) - a(0, 0) * a(1, 2)) * inv);
    set(2, 0, (a(1, 0) * a(2, 1) - a(2, 0) * a(1, 1)) * inv);
    set(2, 1, (a(2, 0) * a(0, 1) - a(0, 0) * a(2, 1)) * inv);
    set(2, 2, (a(0, 0) * a(1, 1) - a(1, 0) * a(0, 1)) * inv);
    for r in 0..3 {
        let t = -(0..3).map(|k| o[k * 4 + r] * m[12 + k]).sum::<f32>();
        o[12 + r] = t;
    }
    o[15] = 1.;
    Some(o)
}

/// The skeleton bone a clip joint's name stands for.
pub fn bone_of(name: &str) -> Option<usize> {
    let digits = name.strip_prefix("bone_").unwrap_or(name);
    digits.parse().ok()
}

/// A skeleton's parents (-1 for none) and rest model-space matrices: a
/// model's (an MDLX's type-4 entry), as the rewrite poses it.
pub fn skeleton(model: &[u8]) -> io::Result<(Vec<i32>, Vec<Matrix>)> {
    let skin = crate::model_pose::Skinning::read(model)?;
    let parents = skin.bones.iter().map(|b| b.header_i32[1]).collect();
    let pose = skin.bind_pose(crate::model_pose::PoseProfile::Legacy)?;
    let rest = pose
        .matrix_bits
        .iter()
        .map(|m| m.map(f32::from_bits))
        .collect();
    Ok((parents, rest))
}

/// The skeleton of the model file (an MDLX BAR) at `bytes`.
pub fn skeleton_of_file(bytes: &[u8]) -> io::Result<(Vec<i32>, Vec<Matrix>)> {
    let archive = crate::bar::parse_bar(bytes)?;
    let model = archive
        .items
        .iter()
        .find_map(|item| match &item.data {
            crate::bar::BarData::Bytes(b) if item.entry_type == 4 => Some(b),
            _ => None,
        })
        .ok_or_else(|| io::Error::other("the model file holds no model"))?;
    skeleton(model)
}

/// The skinning of the model file (an MDLX BAR) at `bytes`.
pub fn skinning_of_file(bytes: &[u8]) -> io::Result<crate::model_pose::Skinning> {
    let archive = crate::bar::parse_bar(bytes)?;
    let model = archive
        .items
        .iter()
        .find_map(|item| match &item.data {
            crate::bar::BarData::Bytes(b) if item.entry_type == 4 => Some(b),
            _ => None,
        })
        .ok_or_else(|| io::Error::other("the model file holds no model"))?;
    crate::model_pose::Skinning::read(model)
}

/// Each bone's local rest matrix (its parent's inverse times its own).
pub fn rest_locals(parents: &[i32], rest: &[Matrix]) -> Vec<Matrix> {
    (0..rest.len())
        .map(|i| {
            match parents
                .get(i)
                .and_then(|&p| usize::try_from(p).ok())
                .filter(|&p| p < rest.len())
            {
                Some(p) => inverse(&rest[p]).map_or(rest[i], |inv| mul(&inv, &rest[i])),
                None => rest[i],
            }
        })
        .collect()
}

/// Which joint of the clip drives each bone of a skeleton of `bones`.
pub fn drivers(clip: &Clip, bones: usize) -> Vec<Option<usize>> {
    let mut driver = vec![None; bones];
    for (j, (name, _)) in clip.joints.iter().enumerate() {
        let by_hand = clip.map.iter().find(|(n, _)| n == name).map(|(_, b)| *b);
        if let Some(b) = by_hand.or_else(|| bone_of(name)).filter(|&b| b < bones) {
            driver[b] = Some(j);
        }
    }
    driver
}

/// The clip on a skeleton (each bone's parent, -1 for none, and its rest
/// model-space matrix): each frame's model-space matrices.
pub fn on_skeleton(clip: &Clip, parents: &[i32], rest: &[Matrix]) -> io::Result<Vec<Vec<Matrix>>> {
    let bones = parents.len();
    if rest.len() != bones || bones == 0 {
        return Err(io::Error::other("the skeleton's rest pose does not fit it"));
    }
    let rest_local = rest_locals(parents, rest);
    let driver = drivers(clip, bones);
    // A joint's rest inverse, to take its change from rest.
    let joint_rest_inv: Vec<Matrix> = clip
        .rest
        .iter()
        .map(|m| inverse(m).unwrap_or(IDENTITY))
        .collect();
    if driver.iter().all(Option::is_none) {
        return Err(io::Error::other(
            "no joint of the clip is named for a bone of the skeleton (bone_000, bone_001, ...)",
        ));
    }
    let mut out = Vec::with_capacity(clip.frames.len());
    for frame in &clip.frames {
        let mut world: Vec<Matrix> = vec![IDENTITY; bones];
        for i in 0..bones {
            let local = driver[i]
                .and_then(|j| {
                    let now = frame.get(j)?;
                    let change = mul(joint_rest_inv.get(j).unwrap_or(&IDENTITY), now);
                    Some(mul(&rest_local[i], &change))
                })
                .unwrap_or(rest_local[i]);
            world[i] = match usize::try_from(parents[i]).ok().filter(|&p| p < i) {
                Some(p) => mul(&world[p], &local),
                None => local,
            };
        }
        out.push(world);
    }
    Ok(out)
}

/// A type-one motion of `frames` (each every bone's model-space matrix) at
/// 60 frames a second: the payload a motion slot's type-9 entry holds.
pub fn raw_motion(frames: &[Vec<Matrix>]) -> io::Result<Vec<u8>> {
    let total = frames.len();
    let bones = frames.first().map_or(0, Vec::len);
    if total == 0 || bones == 0 || frames.iter().any(|f| f.len() != bones) {
        return Err(io::Error::other("a motion needs frames of every bone"));
    }
    const HEADER: usize = 16 + 80;
    let animation = HEADER;
    let extra = animation + total * bones * 64;
    let mut body = vec![0u8; extra];
    let put = |body: &mut Vec<u8>, at: usize, v: u32| {
        body[at..at + 4].copy_from_slice(&v.to_le_bytes());
    };
    put(&mut body, 0, 1);
    put(&mut body, 8, extra as u32);
    put(&mut body, 12, 0);
    let raw = 16;
    put(&mut body, raw, bones as u32);
    put(&mut body, raw + 16, total as u32);
    put(&mut body, raw + 20, total as u32);
    put(&mut body, raw + 24, animation as u32);
    put(&mut body, raw + 28, 0);
    put(&mut body, raw + 64, 0f32.to_bits());
    put(&mut body, raw + 68, ((total - 1) as f32).to_bits());
    put(&mut body, raw + 72, 60f32.to_bits());
    put(&mut body, raw + 76, 0f32.to_bits());
    let mut at = animation;
    for frame in frames {
        for m in frame {
            for v in m {
                put(&mut body, at, v.to_bits());
                at += 4;
            }
        }
    }
    let mut out = vec![0u8; 0x90];
    out.extend(body);
    Ok(out)
}

/// A motion slot (an ANB BAR) with its type-9 motion replaced by `payload`
/// and its other entries kept.
pub fn with_motion(slot: &[u8], payload: &[u8]) -> io::Result<Vec<u8>> {
    let mut archive = crate::bar::parse_bar(slot)?;
    let mut found = false;
    for item in &mut archive.items {
        if item.entry_type == 9 {
            item.data = crate::bar::BarData::Bytes(payload.to_vec());
            found = true;
        }
    }
    if !found {
        return Err(io::Error::other("the motion slot holds no motion"));
    }
    archive.layout = None;
    Ok(crate::bar::write_bar(&archive))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A two-bone skeleton and a two-frame clip turning the child: written
    /// as a raw motion, read back, each frame gives the composed matrices.
    #[test]
    fn a_clip_becomes_a_raw_motion_that_reads_back() {
        let translate = |x: f32, y: f32, z: f32| {
            let mut m = IDENTITY;
            m[12] = x;
            m[13] = y;
            m[14] = z;
            m
        };
        let rest = vec![translate(0., 0., 0.), translate(0., 10., 0.)];
        let turn = |a: f32| {
            let (s, c) = a.sin_cos();
            let mut m = translate(0., 10., 0.);
            m[0] = c;
            m[1] = s;
            m[4] = -s;
            m[5] = c;
            m
        };
        let clip = Clip {
            name: "swing".into(),
            joints: vec![("bone_001".into(), None)],
            rest: vec![translate(0., 10., 0.)],
            frames: vec![vec![turn(0.)], vec![turn(1.)]],
            map: Vec::new(),
        };
        let frames = on_skeleton(&clip, &[-1, 0], &rest).unwrap();
        let near = |a: &Matrix, b: &Matrix| a.iter().zip(b).all(|(x, y)| (x - y).abs() < 1e-5);
        assert!(near(&frames[1][1], &turn(1.)));
        assert_eq!(frames[0][0], IDENTITY);
        let payload = raw_motion(&frames).unwrap();
        let read = crate::raw_motion::read(&payload).unwrap();
        assert_eq!((read.bone_count, read.total_frame_count), (2, 2));
        let (matrices, _) = read.sample(1.).unwrap();
        let back: Matrix = std::array::from_fn(|i| matrices[1][i / 4][i % 4]);
        assert!(near(&back, &frames[1][1]));
    }
}

//! Interpolated-motion evaluation with the motion's own IK skeleton: IK
//! helper joints animated by the inverse curves, the joint processing order,
//! constraints (position, orientation, direction, position/rotation limits),
//! two-joint IK chains, expressions and the root-position curves.
//!
//! Table layouts follow OpenKH docs/kh2/file/anb/motion.md (pin in NOTICE)
//! and kenjiuno's msetDoc. The public sources leave the solver itself
//! undocumented, so the evaluation rules here are this project's reading of
//! the data and are recorded as such in T057; they are not an observed
//! installed-runtime equivalence. The older basic public FK consumer in
//! `motion.rs`/`model_pose.rs` is kept unchanged for its T053 evidence.
use crate::{
    model_skeleton::BoneRecord,
    motion::{Curve, InterpolatedMotion},
};
use std::io;

type Quat = [f32; 4];
type Vec3 = [f32; 3];
const IDENTITY: Quat = [0., 0., 0., 1.];

fn invalid(message: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message)
}

// Hamilton quaternions (x, y, z, w), matching model_pose's product and the
// standard rotation that its row-vector matrices encode.
fn qmul(a: Quat, b: Quat) -> Quat {
    [
        a[3] * b[0] + a[0] * b[3] + a[1] * b[2] - a[2] * b[1],
        a[3] * b[1] - a[0] * b[2] + a[1] * b[3] + a[2] * b[0],
        a[3] * b[2] + a[0] * b[1] - a[1] * b[0] + a[2] * b[3],
        a[3] * b[3] - a[0] * b[0] - a[1] * b[1] - a[2] * b[2],
    ]
}
fn qconj(q: Quat) -> Quat {
    [-q[0], -q[1], -q[2], q[3]]
}
fn qnorm(q: Quat) -> Quat {
    let n = (q[0] * q[0] + q[1] * q[1] + q[2] * q[2] + q[3] * q[3]).sqrt();
    if n > 0. && n.is_finite() {
        q.map(|c| c / n)
    } else {
        IDENTITY
    }
}
fn rotate(q: Quat, v: Vec3) -> Vec3 {
    let p = qmul(qmul(q, [v[0], v[1], v[2], 0.]), qconj(q));
    [p[0], p[1], p[2]]
}
fn axis_angle(axis: Vec3, angle: f32) -> Quat {
    let (s, c) = (angle * 0.5).sin_cos();
    [axis[0] * s, axis[1] * s, axis[2] * s, c]
}
fn add(a: Vec3, b: Vec3) -> Vec3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
fn sub(a: Vec3, b: Vec3) -> Vec3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn dot(a: Vec3, b: Vec3) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn cross(a: Vec3, b: Vec3) -> Vec3 {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}
fn length(a: Vec3) -> f32 {
    dot(a, a).sqrt()
}
fn normalize(a: Vec3) -> Option<Vec3> {
    let n = length(a);
    (n > 1e-6 && n.is_finite()).then(|| a.map(|c| c / n))
}
/// Local rotation composed as model_pose does: Rz * Ry * Rx.
fn from_euler(r: Vec3) -> Quat {
    let q = qmul(
        axis_angle([0., 0., 1.], r[2]),
        axis_angle([0., 1., 0.], r[1]),
    );
    qmul(q, axis_angle([1., 0., 0.], r[0]))
}
fn to_euler(q: Quat) -> Vec3 {
    let [x, y, z, w] = qnorm(q);
    // Column-vector rotation matrix entries of R = Rz * Ry * Rx.
    let r20 = 2. * (x * z - w * y);
    let r21 = 2. * (y * z + w * x);
    let r22 = 1. - 2. * (x * x + y * y);
    let r10 = 2. * (x * y + w * z);
    let r00 = 1. - 2. * (y * y + z * z);
    [r21.atan2(r22), (-r20).clamp(-1., 1.).asin(), r10.atan2(r00)]
}

/// Wraps an angle into [-pi, pi] (FUN_1401a90c0).
fn wrap_angle(mut x: f32) -> f32 {
    let tau = std::f32::consts::TAU;
    if x <= 0. {
        while x < -std::f32::consts::PI {
            x += tau;
        }
    } else {
        while x > std::f32::consts::PI {
            x -= tau;
        }
    }
    x
}

/// The Euler angles (R = Rz * Ry * Rx) of `q` nearest the previous angles
/// `prev`, the way the reference rewrites a joint's rotation channels from
/// its solved matrix (FUN_1401ab290): the principal solution or its
/// alternate (x + pi, pi - y, z + pi), whichever turns less from `prev`,
/// accumulated onto `prev` so angles continue past +-pi.
fn euler_near(q: Quat, prev: Vec3) -> Vec3 {
    let [x, y, z, w] = qnorm(q);
    let r00 = 1. - 2. * (y * y + z * z);
    let r10 = 2. * (x * y + w * z);
    let r20 = 2. * (x * z - w * y);
    let r21 = 2. * (y * z + w * x);
    let r22 = 1. - 2. * (x * x + y * y);
    let r01 = 2. * (x * y - w * z);
    let r11 = 1. - 2. * (x * x + z * z);
    let s = r20.clamp(-1., 1.);
    let asin_neg = (-s).clamp(-1., 1.).asin();
    let e = if (r00 * r00 + r10 * r10).abs().sqrt() > 1.907_348_6e-6 {
        [r21.atan2(r22), asin_neg, r10.atan2(r00)]
    } else if s <= 0. {
        let a = r01.atan2(r11) * 0.5;
        [a, asin_neg, -a]
    } else {
        let a = (-r01).atan2(r11) * 0.5;
        [a, asin_neg, a]
    };
    let pi = std::f32::consts::PI;
    let alt = [e[0] + pi, pi - e[1], e[2] + pi];
    let d1: Vec3 = std::array::from_fn(|k| wrap_angle(e[k] - prev[k]));
    let d2: Vec3 = std::array::from_fn(|k| wrap_angle(alt[k] - prev[k]));
    let d = if dot(d2, d2) < dot(d1, d1) { d2 } else { d1 };
    std::array::from_fn(|k| prev[k] + d[k])
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Local {
    pub scale: Vec3,
    pub rotation: Vec3,
    pub translation: Vec3,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct World {
    pub rotation: Quat,
    pub translation: Vec3,
    /// The joint's own scale; matched against the reference, children do
    /// not inherit it.
    pub scale: Vec3,
}
impl World {
    /// World scale accumulates (tmpb[j] = tmpb[p] * S[j], 0x129cf8) and the
    /// local translation goes through the parent's scaled matrix
    /// ((T, 1) * tmp4[p]).
    fn compose(parent: &World, local: &Local) -> World {
        let scaled: Vec3 = std::array::from_fn(|k| local.translation[k] * parent.scale[k]);
        World {
            rotation: qnorm(qmul(parent.rotation, from_euler(local.rotation))),
            translation: add(parent.translation, rotate(parent.rotation, scaled)),
            scale: std::array::from_fn(|k| parent.scale[k] * local.scale[k]),
        }
    }
    /// Row-vector matrix words in the layout model_pose's skinning expects.
    pub fn matrix(&self) -> [[f32; 4]; 4] {
        let [x, y, z, w] = self.rotation;
        let [tx, ty, tz] = self.translation;
        let [sx, sy, sz] = self.scale;
        let m = [
            [
                1. - 2. * (y * y + z * z),
                2. * (x * y + w * z),
                2. * (x * z - w * y),
                0.,
            ],
            [
                2. * (x * y - w * z),
                1. - 2. * (z * z + x * x),
                2. * (y * z + w * x),
                0.,
            ],
            [
                2. * (x * z + w * y),
                2. * (y * z - w * x),
                1. - 2. * (y * y + x * x),
                0.,
            ],
            [tx, ty, tz, 1.],
        ];
        [
            m[0].map(|v| v * sx),
            m[1].map(|v| v * sy),
            m[2].map(|v| v * sz),
            m[3],
        ]
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EvaluationStats {
    pub constraints_applied: usize,
    pub ik_chains_solved: usize,
    pub expressions_applied: usize,
    pub unsupported_constraints: usize,
}

pub struct Evaluated {
    /// World (character space) transforms of every model bone and IK helper.
    pub joints: Vec<World>,
    /// Root position (translation) from the root fcurves, model space.
    pub root_translation: Vec3,
    pub stats: EvaluationStats,
    /// The motion's IK chains as a motion switch's blend reads them
    /// ([`chain_tops`]); empty for a raw-matrix motion.
    pub chains: Vec<ChainTop>,
}

/// One IK chain of an evaluated pose, as the reference's pose snapshot keeps
/// it for a motion switch (FUN_1401c5d00): the chain list comes from the
/// motion (FUN_1401d2810, interpolated-motion vtable 0x1405b4958 slot 0x18)
/// and the middle joint's X rotation channel rides in the snapshot's scale
/// word 3 (FUN_1401c5d00 copies object +0x38 x there). The blend
/// ([`blend_poses_with_chains`]) derives the rest from the pose's joints.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ChainTop {
    /// The chain's top joint; the middle joint is the next index.
    pub joint: usize,
    /// The IK level: 2 (legs) or 3 (arms, which bend the other way).
    pub level: u8,
    /// The middle joint's X rotation channel (radians) at the snapshot.
    pub mid_roll: f32,
}

/// The chains [`blend_poses_with_chains`] reads for one pose: FUN_1401d2810
/// takes every joint-order entry of IK level 2 or 3 on a model bone (at most
/// 32), sorted by joint index. `locals` are the evaluated local channels;
/// the middle joint's X rotation is the one the snapshot keeps.
fn chain_tops(order: &[(usize, u8)], bone_count: usize, locals: &[Local]) -> Vec<ChainTop> {
    let mut chains: Vec<ChainTop> = order
        .iter()
        .filter(|&&(j, f)| f & 3 > 1 && j < bone_count)
        .take(32)
        .map(|&(joint, f)| ChainTop {
            joint,
            level: f & 3,
            mid_roll: locals.get(joint + 1).map_or(0., |l| l.rotation[0]),
        })
        .collect();
    chains.sort_by_key(|c| c.joint);
    chains
}

/// Each bone's length (bone record scale word 3, +0x1c), which a chain's
/// re-solve during a blend reads.
pub fn bone_lengths(bones: &[BoneRecord]) -> Vec<f32> {
    bones
        .iter()
        .map(|b| f32::from_bits(b.transform_bits[3]))
        .collect()
}

/// The reference curve sampler (FUN_1401d30c0). Outside the keys the pre
/// (`channel >> 4`) or post (`channel >> 6`) cycle type decides: 0 holds the
/// first/last value, 1 extrapolates linearly along the first key's in-tangent
/// or the last key's out-tangent, 2 repeats the key span, 3 gives zero.
/// Between keys the left key's type picks constant, linear or cubic Hermite
/// (tangents are slopes per key-time unit). The PC routine also holds the left
/// value on a rotation channel whose keys are at most 2 units apart and turn
/// by 3.14 or more; the PS2 reference does not (P_EX100_HTLF 732 at 104,
/// P_EX330 231 at 168), so that rule is left out here.
pub fn sample_curve(m: &InterpolatedMotion, curve: &Curve, frame: f32) -> io::Result<Option<f32>> {
    let start = usize::from(curve.key_start);
    let end = start + curve.key_count as usize;
    if curve.key_count == 0 {
        return Ok(None);
    }
    if end > m.keys.len() {
        return Err(invalid("curve key range outside table"));
    }
    let key = |i: usize| m.key_record(i);
    let first = key(start)?;
    let last = key(end - 1)?;
    let span = last[0] - first[0];
    let mut t = frame;
    if frame > last[0] {
        match (curve.channel >> 6) & 3 {
            0 => return Ok(Some(last[1])),
            1 => return Ok(Some(last[1] + (frame - last[0]) * last[3])),
            2 if span > 0. => {
                while t > last[0] {
                    t -= span;
                }
            }
            2 => return Ok(Some(last[1])),
            _ => return Ok(Some(0.)),
        }
    } else if frame < first[0] {
        match (curve.channel >> 4) & 3 {
            0 => return Ok(Some(first[1])),
            1 => return Ok(Some(first[1] - (first[0] - frame) * first[2])),
            2 if span > 0. => {
                while t < first[0] {
                    t += span;
                }
            }
            2 => return Ok(Some(first[1])),
            _ => return Ok(Some(0.)),
        }
    }
    let mut i = start;
    while i + 1 < end && key(i + 1)?[0] <= t {
        i += 1;
    }
    let left = key(i)?;
    if i + 1 >= end || left[0] == t {
        return Ok(Some(left[1]));
    }
    let right = key(i + 1)?;
    let dt = right[0] - left[0];
    if dt <= 0. {
        return Ok(Some(right[1]));
    }
    let kind = m.keys[i][0] & 3;
    if kind == 0 {
        return Ok(Some(left[1]));
    }
    let n = (t - left[0]) / dt;
    let value = match kind {
        1 => left[1] + (right[1] - left[1]) * n,
        2 => {
            let (n2, n3) = (n * n, n * n * n);
            (2. * n3 - 3. * n2 + 1.) * left[1]
                + (n3 - 2. * n2 + n) * left[3] * dt
                + (-2. * n3 + 3. * n2) * right[1]
                + (n3 - n2) * right[2] * dt
        }
        _ => 0.,
    };
    if !value.is_finite() {
        return Err(invalid("nonfinite curve sample"));
    }
    Ok(Some(value))
}

fn set_channel(local: &mut Local, channel: u8, value: f32) {
    match channel {
        0..=2 => local.scale[channel as usize] = value,
        3..=5 => local.rotation[(channel - 3) as usize] = value,
        6..=8 => local.translation[(channel - 6) as usize] = value,
        _ => {}
    }
}

struct Constraint {
    kind: u8,
    constrained: usize,
    source: usize,
    limiter: Option<usize>,
    /// On at this evaluation's time (see [`constraint_active`]).
    active: bool,
}

/// FUN_1401d2c80's pass before the evaluator: a constraint with no
/// activation entries keeps its record's flag (+1); otherwise the flag of
/// the entry the motion time falls in, found by halving between the first
/// and the last entry, the last entry's from its time on, and before the
/// first entry the opposite of the first entry's. The evaluator
/// (FUN_1401d3b80) then reads these flags. Guard (P_EX100 motion 173)
/// switches Sora's left-hand target off its Keyblade grip this way.
fn constraint_active(record_flag: bool, entries: &[(f32, bool)], time: f32) -> bool {
    let (Some(first), Some(last)) = (entries.first(), entries.last()) else {
        return record_flag;
    };
    if time < first.0 {
        return !first.1;
    }
    if time >= last.0 {
        return last.1;
    }
    let (mut lo, mut hi) = (0, entries.len() - 1);
    while hi - lo > 1 {
        let mid = (lo + hi) / 2;
        if entries[mid].0 <= time {
            lo = mid;
            if time <= entries[mid].0 {
                break;
            }
        } else {
            hi = mid;
        }
    }
    entries[lo].1
}
struct Limiter {
    kind: u32,
    global: bool,
    enabled: [bool; 6],
    min: Vec3,
    max: Vec3,
    width: f32,
    strength: f32,
}
impl Limiter {
    /// The reference limiter: clamps `value` relative to `center` (zero for
    /// type 0 or global limiters). Type 1 limits the distance to min.x;
    /// other types limit each enabled axis. A non-zero strength softens the
    /// last `width` units with an exponential falloff.
    fn apply(&self, center: Vec3, value: Vec3) -> Vec3 {
        let center = if self.kind == 0 || self.global {
            [0.; 3]
        } else {
            center
        };
        let d = sub(value, center);
        let (w, s) = (self.width, self.strength);
        if self.kind == 1 {
            let dist = length(d);
            let radius = self.min[0];
            let len = if s == 0. {
                if radius < dist { dist } else { return value }
            } else {
                let excess = dist - (radius - w);
                if excess <= 0. {
                    return value;
                }
                let fall = ((s - 1.) * (excess / w)).exp();
                (radius - w) + w * (1. - fall)
            };
            return match normalize(d) {
                Some(n) => add(center, n.map(|c| c * len)),
                None => value,
            };
        }
        let mut out = value;
        for axis in 0..3 {
            let (lo, hi) = (self.min[axis], self.max[axis]);
            if s == 0. {
                if self.enabled[axis * 2] && d[axis] < lo {
                    out[axis] = center[axis] + lo;
                } else if self.enabled[axis * 2 + 1] && hi < d[axis] {
                    out[axis] = center[axis] + hi;
                }
                continue;
            }
            if self.enabled[axis * 2] {
                let pen = (lo + w) - d[axis];
                if pen > 0. {
                    let fall = ((s - 1.) * (pen / w)).exp();
                    out[axis] = center[axis] + (lo + w) + w * (1. - fall);
                    continue;
                }
            }
            if self.enabled[axis * 2 + 1] {
                let pen = d[axis] - (hi - w);
                if pen > 0. {
                    let fall = ((s - 1.) * (pen / w)).exp();
                    out[axis] = center[axis] + (hi - w) + w * (1. - fall);
                }
            }
        }
        out
    }
}

fn half(b: &[u8], at: usize) -> i16 {
    i16::from_le_bytes([b[at], b[at + 1]])
}
fn word(b: &[u8], at: usize) -> u32 {
    u32::from_le_bytes(b[at..at + 4].try_into().unwrap())
}
fn float(b: &[u8], at: usize) -> f32 {
    f32::from_bits(word(b, at))
}

struct Node {
    kind: i8,
    global: bool,
    element: i16,
    value: f32,
    car: i16,
    cdr: i16,
}

/// `evaluate` for a model that shares only its first `shared` bones with `m`'s
/// skeleton (a cutscene body: the same body, then other hair and face bones):
/// those follow the motion, and the others stay in their bind pose under their
/// parents, ahead of the IK helpers as `evaluate` orders them.
pub fn evaluate_shared(
    bones: &[BoneRecord],
    m: &InterpolatedMotion,
    frame: f32,
    shared: usize,
) -> io::Result<Evaluated> {
    if shared >= bones.len() {
        return evaluate(bones, m, frame);
    }
    let own = bones
        .get(..m.bone_count)
        .ok_or_else(|| invalid("evaluation skeleton/frame mismatch"))?;
    let mut evaluated = evaluate(own, m, frame)?;
    let helpers = evaluated.joints.split_off(m.bone_count);
    evaluated.joints.truncate(shared);
    // A chain past the shared bones would name the model's other bones.
    evaluated.chains.retain(|c| c.joint + 1 < shared);
    for bone in &bones[shared..] {
        let t = bone.transform_bits.map(f32::from_bits);
        let local = Local {
            scale: [t[0], t[1], t[2]],
            rotation: [t[4], t[5], t[6]],
            translation: [t[8], t[9], t[10]],
        };
        let parent = usize::try_from(bone.header_i32[1])
            .ok()
            .and_then(|p| evaluated.joints.get(p).copied())
            .unwrap_or(World {
                rotation: [0., 0., 0., 1.],
                translation: [0.; 3],
                scale: [1.; 3],
            });
        evaluated.joints.push(World::compose(&parent, &local));
    }
    evaluated.joints.extend(helpers);
    Ok(evaluated)
}

/// Evaluates every joint of `m` at `frame` (key-time units).
pub fn evaluate(bones: &[BoneRecord], m: &InterpolatedMotion, frame: f32) -> io::Result<Evaluated> {
    evaluate_with_clock(bones, m, frame, frame, true)
}

/// [`evaluate`] with the expression time node (kind 30) reading `clock`
/// instead of `frame`. The exe passes its motion clock there (FUN_1401d2c80,
/// context +0x30); the local PS2 reference adapter never sets that clock, so
/// comparisons with it pass 0. `timed_activations` false keeps every
/// constraint's record flag, as that adapter hands the evaluator alone
/// (the activation pass belongs to its caller, FUN_1401d2c80).
pub fn evaluate_with_clock(
    bones: &[BoneRecord],
    m: &InterpolatedMotion,
    frame: f32,
    clock: f32,
    timed_activations: bool,
) -> io::Result<Evaluated> {
    if m.raw.is_some() {
        return Err(invalid(
            "raw matrices require stored-matrix inspection sampling",
        ));
    }
    let (bone_count, total) = (m.bone_count, m.total_bone_count);
    if bones.len() != bone_count || !frame.is_finite() {
        return Err(invalid("evaluation skeleton/frame mismatch"));
    }
    // Locals and parents for model bones and IK helpers.
    let mut locals = Vec::with_capacity(total);
    let mut parents = Vec::with_capacity(total);
    let mut lengths = Vec::with_capacity(total);
    for bone in bones {
        let t = bone.transform_bits.map(f32::from_bits);
        lengths.push(t[3]);
        locals.push(Local {
            scale: [t[0], t[1], t[2]],
            rotation: [t[4], t[5], t[6]],
            translation: [t[8], t[9], t[10]],
        });
        parents.push(bone.header_i32[1]);
    }
    for b in m.helpers.bytes.as_chunks::<64>().0 {
        lengths.push(float(b, 28));
        locals.push(Local {
            scale: [float(b, 16), float(b, 20), float(b, 24)],
            rotation: [float(b, 32), float(b, 36), float(b, 40)],
            translation: [float(b, 48), float(b, 52), float(b, 56)],
        });
        parents.push(i32::from(half(b, 4)));
    }
    if locals.len() != total {
        return Err(invalid("IK helper count mismatch"));
    }
    if parents.iter().any(|&p| p >= 0 && p as usize >= total) {
        return Err(invalid("joint parent outside skeleton"));
    }
    for pose in &m.initial_poses {
        if let Ok(j) = usize::try_from(pose.bone_id)
            && j < total
            && (0..=8).contains(&pose.channel)
        {
            set_channel(
                &mut locals[j],
                pose.channel as u8,
                f32::from_bits(pose.value_bits),
            );
        }
    }
    for curve in &m.forward_curves {
        let j = usize::try_from(curve.joint_id).map_err(|_| invalid("negative curve joint"))?;
        if j >= bone_count {
            return Err(invalid("forward curve joint outside skeleton"));
        }
        if let Some(v) = sample_curve(m, curve, frame)? {
            set_channel(&mut locals[j], curve.channel & 15, v);
        }
    }
    // Root fcurves index the combined forward+inverse curve list.
    let root_indices: Vec<i32> = m
        .root
        .bytes
        .get(48..84)
        .map(|b| (0..9).map(|i| word(b, i * 4) as i32).collect())
        .unwrap_or_default();
    let mut root = Local {
        scale: [1.; 3],
        rotation: [0.; 3],
        translation: m
            .root
            .bytes
            .get(32..44)
            .map(|b| [float(b, 0), float(b, 4), float(b, 8)])
            .unwrap_or([0.; 3]),
    };
    let curve_at = |index: usize| -> Option<&Curve> {
        if index < m.forward_curves.len() {
            m.forward_curves.get(index)
        } else {
            m.inverse_curves.get(index - m.forward_curves.len())
        }
    };
    for (channel, &index) in root_indices.iter().enumerate() {
        if let Ok(index) = usize::try_from(index)
            && let Some(curve) = curve_at(index)
            && let Some(v) = sample_curve(m, curve, frame)?
        {
            set_channel(&mut root, channel as u8, v);
        }
    }
    for curve in &m.inverse_curves {
        let j = usize::try_from(curve.joint_id)
            .ok()
            .map(|j| j + bone_count)
            .filter(|&j| j < total)
            .ok_or_else(|| invalid("inverse curve joint outside IK skeleton"))?;
        if let Some(v) = sample_curve(m, curve, frame)? {
            set_channel(&mut locals[j], curve.channel & 15, v);
        }
    }

    // Constraints, activations and limiters.
    let activation_bytes = &m.activations.bytes;
    let mut constraints = Vec::new();
    for b in m.constraints.bytes.as_chunks::<12>().0 {
        let index = |v: i16| usize::try_from(v).ok().filter(|&j| j < total);
        let (Some(constrained), Some(source)) = (index(half(b, 2)), index(half(b, 4))) else {
            return Err(invalid("constraint joint outside skeleton"));
        };
        let count = usize::try_from(half(b, 8)).unwrap_or(0);
        let first = usize::try_from(half(b, 10)).unwrap_or(0);
        let mut activations = Vec::new();
        for k in first..first + count {
            let at = k * 8;
            let record = activation_bytes
                .get(at..at + 8)
                .ok_or_else(|| invalid("constraint activation outside table"))?;
            activations.push((float(record, 0), word(record, 4) != 0));
        }
        constraints.push(Constraint {
            kind: b[0],
            constrained,
            source,
            limiter: usize::try_from(half(b, 6)).ok(),
            active: if timed_activations {
                constraint_active(b[1] != 0, &activations, frame)
            } else {
                b[1] != 0
            },
        });
    }
    let limiters: Vec<Limiter> = m
        .limiters
        .bytes
        .as_chunks::<48>()
        .0
        .iter()
        .map(|b| {
            let bits = word(b, 0);
            Limiter {
                kind: bits & 7,
                global: bits & 8 != 0,
                enabled: std::array::from_fn(|i| bits & (16 << i) != 0),
                min: [float(b, 16), float(b, 20), float(b, 24)],
                max: [float(b, 32), float(b, 36), float(b, 40)],
                width: float(b, 8),
                strength: float(b, 12),
            }
        })
        .collect();
    let nodes: Vec<Node> = m
        .expression_nodes
        .bytes
        .as_chunks::<12>()
        .0
        .iter()
        .map(|b| Node {
            kind: b[0] as i8,
            global: b[1] & 1 != 0,
            element: half(b, 2),
            value: float(b, 4),
            car: half(b, 8),
            cdr: half(b, 10),
        })
        .collect();
    let expressions: Vec<(usize, u8, usize)> = m
        .expressions
        .bytes
        .as_chunks::<8>()
        .0
        .iter()
        .filter_map(|b| {
            Some((
                usize::try_from(half(b, 0)).ok().filter(|&j| j < total)?,
                u8::try_from(half(b, 2)).ok()?,
                usize::try_from(half(b, 6))
                    .ok()
                    .filter(|&n| n < nodes.len())?,
            ))
        })
        .collect();
    let joint_flags: Vec<(usize, u8)> = m
        .joints
        .bytes
        .as_chunks::<4>()
        .0
        .iter()
        .map(|b| {
            usize::try_from(half(b, 0))
                .ok()
                .filter(|&j| j < total)
                .map(|j| (j, b[2]))
                .ok_or_else(|| invalid("joint order entry outside skeleton"))
        })
        .collect::<io::Result<_>>()?;
    let mut flags = vec![0u8; total];
    for &(j, f) in &joint_flags {
        flags[j] = f;
    }

    // Provisional plain hierarchy pass, so a constraint source that the
    // processing order has not reached yet still has a defined transform.
    let root_world = World {
        rotation: IDENTITY,
        translation: [0.; 3],
        scale: [1.; 3],
    };
    let mut world = vec![root_world; total];
    let mut ready = vec![false; total];
    for _ in 0..total {
        let mut progressed = false;
        for j in 0..total {
            if ready[j] {
                continue;
            }
            let parent = parents[j];
            if parent < 0 {
                world[j] = World::compose(&root_world, &locals[j]);
            } else if ready[parent as usize] {
                world[j] = World::compose(&world[parent as usize], &locals[j]);
            } else {
                continue;
            }
            ready[j] = true;
            progressed = true;
        }
        if !progressed {
            break;
        }
    }
    if ready.iter().any(|r| !r) {
        return Err(invalid("joint hierarchy has a cycle"));
    }

    let mut stats = EvaluationStats::default();
    // Chains solved when their top joint's turn came (the reference solves a
    // chain there, so a joint ordered between top and end already reads the
    // solved limb). `solved_end[j]` marks the end joint, `solved_mid[j]` the
    // middle joint, whose pose must not be rebuilt from its channels.
    let mut solved_end = vec![false; total];
    let mut solved_mid = vec![false; total];
    let order: Vec<usize> = if joint_flags.len() == total {
        joint_flags.iter().map(|&(j, _)| j).collect()
    } else {
        (0..total).collect()
    };
    let mut order_pos = vec![usize::MAX; total];
    for (at, &j) in order.iter().enumerate() {
        order_pos[j] = at;
    }
    // Flag 128: an aim chain's target joint comes from the motion's external
    // effector list, taken in joint order, instead of the next joint index.
    let effectors: Vec<usize> = m
        .external_effectors
        .bytes
        .as_chunks::<2>()
        .0
        .iter()
        .filter_map(|b| usize::try_from(i16::from_le_bytes(*b)).ok())
        .collect();
    let mut aim_target = vec![None::<usize>; total];
    let mut taken = 0;
    for &j in &order {
        if flags[j] & 3 == 1 {
            aim_target[j] = if flags[j] & 128 != 0 {
                let t = effectors.get(taken).copied();
                taken += 1;
                t
            } else {
                Some(j + 1)
            };
        } else if flags[j] & 128 != 0 && flags[j] & 3 != 0 {
            // Chains of levels 2 and 3 take an effector entry too; joints
            // without an IK level do not (FUN_1401d3b80 reads the list only
            // under an IK level).
            taken += 1;
        }
    }
    let mut aimed_by = vec![false; total];
    for t in aim_target.iter().flatten() {
        if *t < total {
            aimed_by[*t] = true;
        }
    }
    for &j in &order {
        // Expressions override this joint's local channels first.
        for &(joint, channel, node) in &expressions {
            if joint == j {
                let ctx = ExprContext {
                    nodes: &nodes,
                    locals: &locals,
                    world: &world,
                    clock,
                    motion: m,
                };
                if let Some(v) = ctx.eval(node, 0).filter(|v| v.is_finite()) {
                    // Expression rotations are degrees (reference converts).
                    let v = if (3..=5).contains(&channel) {
                        v * 0.017_453_3
                    } else {
                        v
                    };
                    set_channel(&mut locals[j], channel, v);
                    stats.expressions_applied += 1;
                }
            }
        }
        let parent = parents[j];
        if !solved_mid[j] {
            world[j] = if parent < 0 {
                World::compose(&root_world, &locals[j])
            } else {
                World::compose(&world[parent as usize], &locals[j])
            };
        }
        let mut first_position: Option<Vec3> = None;
        // IK level 1: the joint turns its +X toward the position target of
        // the next joint (index + 1), facing the pole of an up-vector
        // constraint on itself, rolled by its own animated X rotation. Its
        // position stays forward kinematics; its own position constraint
        // is the previous joint's target (FUN_1401d3b80, ik branch 0x10000).
        let aims = aim_target[j].is_some();
        let aimed_at = aimed_by[j];
        // A rotation-flag joint with no translation flag keeps its own
        // rotation in character space.
        if flags[j] & 12 == 8 {
            world[j].rotation = from_euler(locals[j].rotation);
        }
        if aimed_at && flags[j] & 8 != 0 {
            // The end of an aim chain with the rotation flag keeps its own
            // rotation in character space.
            world[j].rotation = from_euler(locals[j].rotation);
        }
        if aims
            && let Some(target) = constraints
                .iter()
                .find(|c| Some(c.constrained) == aim_target[j] && c.active && c.kind == 0)
                .map(|c| world[c.source].translation)
        {
            let (pr, pt, ps) = if parent < 0 {
                (IDENTITY, [0.; 3], [1.; 3])
            } else {
                let w = world[parent as usize];
                (w.rotation, w.translation, w.scale)
            };
            let inv = qconj(pr);
            let origin: Vec3 = std::array::from_fn(|k| locals[j].translation[k] * ps[k]);
            let to = sub(rotate(inv, sub(target, pt)), origin);
            let pole = constraints
                .iter()
                .find(|c| c.kind == 4 && c.constrained == j && c.active)
                .map(|c| sub(rotate(inv, sub(world[c.source].translation, pt)), origin));
            if let Some(x) = normalize(to) {
                let (y, z) = aim_axes(x, pole);
                let aim = qmul(
                    from_basis(x, y, z),
                    axis_angle([1., 0., 0.], locals[j].rotation[0]),
                );
                world[j].rotation = qnorm(qmul(pr, aim));
                stats.constraints_applied += 1;
            }
        }
        // An up-vector constraint on a chain's top joint names the pole the
        // chain's bend plane faces.
        let pole_of = |joint: usize| -> Option<usize> {
            constraints
                .iter()
                .find(|c| c.kind == 4 && c.constrained == joint && c.active)
                .map(|c| c.source)
        };
        // IK chain top (levels 2 and 3): the chain is solved here, with the
        // position constraint of the joint two indices on as its target
        // (FUN_1401d3b80: end = top + 2, mid = top + 1).
        if flags[j] & 3 >= 2 && j + 2 < total {
            let (mid, end) = (j + 1, j + 2);
            let targets: Vec<usize> = constraints
                .iter()
                .filter(|c| c.constrained == end && c.active && c.kind == 0)
                .map(|c| c.source)
                .collect();
            // The end joint's turn solves the chain only when the end has
            // the chain-end flag (4); an end without it (an aim joint ending
            // a chain, B_EX420) is solved here whatever the order.
            let end_turn = flags[end] & 4 != 0 && flags[mid] & 32 != 0;
            if parents[end] == mid as i32
                && parents[mid] == j as i32
                && !targets.is_empty()
                // A target the order has not reached yet is read when the
                // end joint's turn comes instead.
                && targets.iter().all(|&t| order_pos[t] < order_pos[j])
                // Only when other joints are ordered between top and end
                // (they may read the limb); chains processed in a row are
                // solved at the end joint's turn, which matched the
                // reference in every such case checked.
                && (!end_turn || order_pos[end] > order_pos[j] + 2)
            {
                // The first position source is the target, as at the end
                // joint's turn below.
                let target = world[targets[0]].translation;
                // The chain's own expressions (roll channels) take effect
                // before the solve reads them.
                for &(joint, channel, node) in &expressions {
                    if joint == mid || joint == end {
                        let ctx = ExprContext {
                            nodes: &nodes,
                            locals: &locals,
                            world: &world,
                            clock,
                            motion: m,
                        };
                        if let Some(v) = ctx.eval(node, 0).filter(|v| v.is_finite()) {
                            let v = if (3..=5).contains(&channel) {
                                v * 0.017_453_3
                            } else {
                                v
                            };
                            set_channel(&mut locals[joint], channel, v);
                        }
                    }
                }
                let parent_frame = if parent >= 0 {
                    world[parent as usize]
                } else {
                    root_world
                };
                let pole = pole_of(j).map(|p| world[p].translation);
                let reach = [
                    lengths[j] * world[j].scale[0],
                    lengths[mid] * world[mid].scale[0],
                ];
                solve_two_joint(
                    &mut world,
                    &locals,
                    reach,
                    parent_frame,
                    flags[j] & 3 == 3,
                    [j, mid, end],
                    target,
                    pole,
                );
                stats.ik_chains_solved += 1;
                write_back(&mut locals, &world, &parents, &flags, [j, mid]);
                solved_end[end] = true;
                solved_mid[mid] = true;
            }
        }
        // The reference collects a joint's constraints first and then applies
        // them in a fixed order: the scale source, position sources, the
        // position limit, the rotation limit, then rotation constraints
        // (opt1_fk_translation 0x12bb34 runs the limit after the position
        // source).
        let mut own: Vec<&Constraint> = constraints.iter().filter(|c| c.constrained == j).collect();
        let mut chain_done = false;
        own.sort_by_key(|c| match c.kind {
            6 => 0,
            0 => 1,
            12 => 2,
            13 => 3,
            _ => 4,
        });
        for c in own {
            // The evaluator gates on the flag the activation pass set.
            if !c.active {
                continue;
            }
            let source = world[c.source];
            match c.kind {
                // The position constraint of an aiming joint, and of the
                // joint an aiming joint points at, is that aim's target.
                0 if (aims && flags[j] & 128 == 0) || aimed_at => {}
                0 if solved_end[j] => {
                    if flags[j] & 8 != 0 {
                        // The end joint keeps its own rotation in character
                        // space.
                        world[j].rotation = from_euler(locals[j].rotation);
                    }
                }
                0 => {
                    let chain_end = flags[j] & 4 != 0;
                    let mid = parents[j];
                    let top = if mid >= 0 { parents[mid as usize] } else { -1 };
                    if chain_end
                        && mid >= 0
                        && top >= 0
                        && flags[mid as usize] & 32 != 0
                        && flags[top as usize] & 3 != 0
                    {
                        if chain_done {
                            continue;
                        }
                        // The chain reaches for the end joint's first
                        // position source only; a second one is ignored
                        // (FUN_1401d3b80 stops its target search at the
                        // first match; P_EX100 784).
                        chain_done = true;
                        let target = source.translation;
                        let above = parents[top as usize];
                        let parent_frame = if above >= 0 {
                            world[above as usize]
                        } else {
                            root_world
                        };
                        let pole = pole_of(top as usize).map(|p| world[p].translation);
                        let reach = [
                            lengths[top as usize] * world[top as usize].scale[0],
                            lengths[mid as usize] * world[mid as usize].scale[0],
                        ];
                        solve_two_joint(
                            &mut world,
                            &locals,
                            reach,
                            parent_frame,
                            flags[top as usize] & 3 == 3,
                            [top as usize, mid as usize, j],
                            target,
                            pole,
                        );
                        stats.ik_chains_solved += 1;
                        write_back(
                            &mut locals,
                            &world,
                            &parents,
                            &flags,
                            [top as usize, mid as usize],
                        );
                        if flags[j] & 8 != 0 {
                            // Reference evaluation: the end joint's rotation is
                            // its own local rotation in character space.
                            world[j].rotation = from_euler(locals[j].rotation);
                        }
                    } else if let Some(first) = first_position {
                        // Two Position sources: the midpoint.
                        world[j].translation = add(first, source.translation).map(|v| v * 0.5);
                    } else {
                        first_position = Some(source.translation);
                        world[j].translation = source.translation;
                    }
                }
                2 => world[j].rotation = source.rotation,
                // Scale: the joint takes the source's world scale and its
                // scale channels become that over the parent's (FUN_1401d3b80
                // sets the scale before the joint's other constraints).
                6 => {
                    world[j].scale = source.scale;
                    if parent >= 0 {
                        let ps = world[parent as usize].scale;
                        locals[j].scale = std::array::from_fn(|k| {
                            if ps[k].abs() > 1e-6 {
                                source.scale[k] / ps[k]
                            } else {
                                source.scale[k]
                            }
                        });
                    } else {
                        locals[j].scale = source.scale;
                    }
                }
                3 => {
                    // Reference aim: in the parent frame, local +X points from
                    // the joint's local translation to the source, the up
                    // reference is the parent's +Y, and the joint's own
                    // animated X rotation is applied as roll about the aim.
                    // The frame is the parent's scaled matrix (FUN_1401d3b80
                    // inverts the scaled world matrix), so a non-uniform
                    // parent scale skews the local direction.
                    let (pr, pt, ps) = if parent < 0 {
                        (IDENTITY, [0.; 3], [1.; 3])
                    } else {
                        let w = world[parent as usize];
                        (w.rotation, w.translation, w.scale)
                    };
                    let target = rotate(qconj(pr), sub(source.translation, pt));
                    let here = rotate(qconj(pr), sub(world[j].translation, pt));
                    let to: Vec3 = std::array::from_fn(|k| {
                        let d = target[k] - here[k];
                        if ps[k].abs() > 1e-6 { d / ps[k] } else { d }
                    });
                    if let Some(x) = normalize(to) {
                        let side = cross(to, [0., 1., 0.]);
                        if let Some(y) = normalize(cross(side, to)) {
                            let z = normalize(cross(x, y)).unwrap_or([0., 0., 1.]);
                            let aim = from_basis(x, y, z);
                            let local = qmul(aim, axis_angle([1., 0., 0.], locals[j].rotation[0]));
                            world[j].rotation = qnorm(qmul(pr, local));
                        }
                    }
                }
                // A chain end keeps its solved position: the reference reads
                // the position limit only for joints that are not chain ends
                // (FUN_1401d3b80, chain-end branch; N_BB080_RTN 0).
                12 if chain_done || solved_end[j] => continue,
                12 => {
                    // Limited in the parent frame around the source position,
                    // in local translation units: the exe limits the joint's
                    // translation channels against the source taken through
                    // the inverse of the parent's scaled matrix.
                    if let Some(l) = c.limiter.and_then(|i| limiters.get(i)) {
                        let (pr, pt, ps) = if parent < 0 {
                            (IDENTITY, [0.; 3], [1.; 3])
                        } else {
                            let w = world[parent as usize];
                            (w.rotation, w.translation, w.scale)
                        };
                        let unscale = |v: Vec3| -> Vec3 {
                            std::array::from_fn(|k| {
                                if ps[k].abs() > 1e-6 {
                                    v[k] / ps[k]
                                } else {
                                    v[k]
                                }
                            })
                        };
                        let local = unscale(rotate(qconj(pr), sub(world[j].translation, pt)));
                        let center = unscale(rotate(qconj(pr), sub(source.translation, pt)));
                        let limited = l.apply(center, local);
                        let scaled: Vec3 = std::array::from_fn(|k| limited[k] * ps[k]);
                        world[j].translation = add(pt, rotate(pr, scaled));
                    }
                }
                13 => {
                    // Limits the joint's local rotation channels.
                    if let Some(l) = c.limiter.and_then(|i| limiters.get(i)) {
                        let parent_rotation = if parent < 0 {
                            IDENTITY
                        } else {
                            world[parent as usize].rotation
                        };
                        let e = l.apply(locals[j].rotation, locals[j].rotation);
                        locals[j].rotation = e;
                        world[j].rotation = qnorm(qmul(parent_rotation, from_euler(e)));
                    }
                }
                // Up vector: read by the chain solve of its joint.
                4 => {}
                _ => {
                    stats.unsupported_constraints += 1;
                    continue;
                }
            }
            stats.constraints_applied += 1;
        }
        // A position constraint moves the joint; its translation channels
        // then read as the solved local offset (an expression reading them
        // sees the constrained position).
        if constraints
            .iter()
            .any(|c| c.constrained == j && c.active && c.kind == 0)
            && !aims
            && !aimed_at
            && !solved_end[j]
        {
            let (pr, pt, ps) = match parents[j] {
                p if p < 0 => (IDENTITY, [0.; 3], [1.; 3]),
                p => {
                    let w = world[p as usize];
                    (w.rotation, w.translation, w.scale)
                }
            };
            let t = rotate(qconj(pr), sub(world[j].translation, pt));
            locals[j].translation = std::array::from_fn(|k| {
                if ps[k].abs() > 1e-6 {
                    t[k] / ps[k]
                } else {
                    t[k]
                }
            });
        }
        // Flag 64: a joint whose rotation a constraint set rewrites its
        // rotation channels from the solved matrix (FUN_1401d3b80, bit 0x16
        // after the orientation branch), so later expressions read them.
        if flags[j] & 64 != 0
            && constraints
                .iter()
                .any(|c| c.constrained == j && c.active && matches!(c.kind, 2 | 3 | 5))
        {
            let (pr, _) = match parents[j] {
                p if p < 0 => (IDENTITY, [0.; 3]),
                p => (world[p as usize].rotation, world[p as usize].translation),
            };
            locals[j].rotation = euler_near(qmul(qconj(pr), world[j].rotation), locals[j].rotation);
        }
    }
    if world.iter().any(|w| {
        w.rotation
            .iter()
            .chain(&w.translation)
            .any(|v| !v.is_finite())
    }) {
        return Err(invalid("nonfinite evaluated joint"));
    }
    Ok(Evaluated {
        chains: chain_tops(&joint_flags, bone_count, &locals),
        joints: world,
        root_translation: root.translation,
        stats,
    })
}

/// Flag 64 on a solved chain joint: its rotation channels are rewritten from
/// the solved matrix (FUN_1401ab290), so later expressions read them.
fn write_back(
    locals: &mut [Local],
    world: &[World],
    parents: &[i32],
    flags: &[u8],
    joints: [usize; 2],
) {
    for j in joints {
        if flags[j] & 64 == 0 {
            continue;
        }
        let pr = match parents[j] {
            p if p < 0 => IDENTITY,
            p => world[p as usize].rotation,
        };
        locals[j].rotation = euler_near(qmul(qconj(pr), world[j].rotation), locals[j].rotation);
    }
}

/// Rotation whose images of the unit X/Y/Z axes are `x`, `y`, `z`.
fn from_basis(x: Vec3, y: Vec3, z: Vec3) -> Quat {
    // Column-vector matrix R = [x y z]; standard trace-based conversion.
    let (m00, m11, m22) = (x[0], y[1], z[2]);
    let trace = m00 + m11 + m22;
    let q = if trace > 0. {
        let s = (trace + 1.).sqrt() * 2.;
        [
            (y[2] - z[1]) / s,
            (z[0] - x[2]) / s,
            (x[1] - y[0]) / s,
            0.25 * s,
        ]
    } else if m00 > m11 && m00 > m22 {
        let s = (1. + m00 - m11 - m22).sqrt() * 2.;
        [
            0.25 * s,
            (y[0] + x[1]) / s,
            (z[0] + x[2]) / s,
            (y[2] - z[1]) / s,
        ]
    } else if m11 > m22 {
        let s = (1. + m11 - m00 - m22).sqrt() * 2.;
        [
            (y[0] + x[1]) / s,
            0.25 * s,
            (z[1] + y[2]) / s,
            (z[0] - x[2]) / s,
        ]
    } else {
        let s = (1. + m22 - m00 - m11).sqrt() * 2.;
        [
            (z[0] + x[2]) / s,
            (z[1] + y[2]) / s,
            0.25 * s,
            (x[1] - y[0]) / s,
        ]
    };
    qnorm(q)
}

/// Two-joint IK following the reference solver: it works in the chain
/// parent's frame, builds an aim frame (X toward the target, Y = Z x X with
/// world-up Z in that frame), rolls it by the top joint's animated X
/// rotation, bends the middle joint about Z by the law-of-cosines angle
/// (negated for arm chains, ik=3) rolled by the middle joint's own X
/// rotation, and swings the top joint so the end reaches the target.
/// Segment lengths come from the bone records (scale.w).
#[allow(clippy::too_many_arguments)]
fn solve_two_joint(
    world: &mut [World],
    locals: &[Local],
    lengths: [f32; 2],
    parent: World,
    arm: bool,
    [a, b, c]: [usize; 3],
    target: Vec3,
    pole: Option<Vec3>,
) {
    let inv = qconj(parent.rotation);
    let p0 = rotate(inv, sub(world[a].translation, parent.translation));
    let pt = rotate(inv, sub(target, parent.translation));
    let Some((upper, mid)) = two_joint_turns(
        sub(pt, p0),
        pole.map(|p| sub(rotate(inv, sub(p, parent.translation)), p0)),
        lengths,
        arm,
        [locals[a].rotation[0], locals[b].rotation[0]],
    ) else {
        return;
    };
    world[a].rotation = qnorm(qmul(parent.rotation, upper));
    let mid_local = Local {
        scale: locals[b].scale,
        rotation: [0.; 3],
        translation: locals[b].translation,
    };
    let mut mid_world = World::compose(&world[a], &mid_local);
    mid_world.rotation = qnorm(qmul(world[a].rotation, mid));
    world[b] = mid_world;
    world[c] = World::compose(&world[b], &locals[c]);
}

/// FUN_1401c57b0, the two-joint solve, in the chain parent's frame: `delta`
/// runs from the top joint to the target and `pole` from the top joint to
/// the pole (none: the default up). The aim frame (X toward the target, Y
/// facing the pole) is rolled about X by `rolls[0]`; the middle joint bends
/// about Z by the law-of-cosines angle (the other way for arm chains), after
/// its own roll `rolls[1]`; the top swings about Z so the end reaches the
/// target. Returns the top's and the middle joint's local rotations, or
/// none for a target on the top joint.
fn two_joint_turns(
    delta: Vec3,
    pole: Option<Vec3>,
    [l1, l2]: [f32; 2],
    arm: bool,
    rolls: [f32; 2],
) -> Option<(Quat, Quat)> {
    let dist = length(delta);
    let dir = normalize(delta)?;
    let (y, z) = aim_axes(dir, pole);
    let frame = qmul(from_basis(dir, y, z), axis_angle([1., 0., 0.], rolls[0]));
    // Segment lengths carry the joints' scale, so they may be zero or
    // negative; the reference only guards the zero product (FUN_1401c57b0).
    let product = 2. * l1 * l2;
    let cosine = if product != 0. {
        ((dist * dist - l1 * l1 - l2 * l2) / product).clamp(-1., 1.)
    } else {
        1.
    };
    let mut sine = (1. - cosine * cosine).max(0.).sqrt();
    if arm {
        sine = -sine;
    }
    let mid = qmul(
        axis_angle([0., 0., 1.], sine.atan2(cosine)),
        axis_angle([1., 0., 0.], rolls[1]),
    );
    let u = (l1 + l2 * cosine) * dist;
    let v = -(l2 * sine) * dist;
    let upper = qmul(frame, axis_angle([0., 0., 1.], v.atan2(u)));
    Some((upper, mid))
}

/// The aim frame the reference builds from the direction to the target and,
/// when a pole exists, the direction to it: X toward the target; with a pole
/// Z = X x pole and Y = Z x X (Y faces the pole), without one Y = (-X.y,
/// X.x, 0) and Z = X x Y.
fn aim_axes(dir: Vec3, pole: Option<Vec3>) -> (Vec3, Vec3) {
    pole.and_then(|p| {
        let z = normalize(cross(dir, normalize(p)?))?;
        Some((normalize(cross(z, dir))?, z))
    })
    .unwrap_or_else(|| {
        let y = normalize([-dir[1], dir[0], 0.]).unwrap_or([0., 1., 0.]);
        (y, normalize(cross(dir, y)).unwrap_or([0., 0., 1.]))
    })
}

/// Cross-fades two evaluated skeletons joint by joint, the way the
/// reference blends a motion switch (FUN_1401c3a30 with FUN_1401c3970):
/// each joint's local matrix is the parent-relative transform of each pose;
/// the blended translation is the linear mix, the blended axes are the
/// linear mix of the X and Y axes (re-normalised), Z = X x Y and Y = Z x X
/// again. `weight` 0 gives `from` (the motion being left) and 1 gives `to`.
/// `parents` is each joint's parent index (negative for roots), parents
/// first. Every joint is blended as a plain local matrix
/// ([`blend_poses_with_helpers`] with no helper joints).
pub fn blend_poses(parents: &[i32], from: &[World], to: &[World], weight: f32) -> Vec<World> {
    blend_poses_with_helpers(parents, &[], from, to, weight)
}

/// [`blend_poses`] with the reference's helper joints (bone record +0xc bit
/// 0): FUN_1401c55e0 re-expresses every other joint relative to its nearest
/// ancestor that is not a helper (FUN_1401a7a80), so that joint blends there
/// with FUN_1401c3970 and a helper's turn does not reach it; a helper blends
/// relative to its own parent with FUN_1401c6150, which mixes the two axes
/// that agree most between the poses and rebuilds the third and then the
/// second by cross products. `helpers[j]` marks the helpers (missing entries
/// are not). No IK chain is re-solved ([`blend_poses_with_chains`] with no
/// chains).
pub fn blend_poses_with_helpers(
    parents: &[i32],
    helpers: &[bool],
    from: &[World],
    to: &[World],
    weight: f32,
) -> Vec<World> {
    let none = ChainBlend {
        lengths: &[],
        from: &[],
        to: &[],
    };
    blend_poses_with_chains(parents, helpers, &none, from, to, weight)
}

/// What [`blend_poses_with_chains`] needs for the IK chains: each joint's
/// bone length ([`bone_lengths`]) and the chains each pose's snapshot holds
/// (an evaluated pose's [`Evaluated::chains`]; none for a pose that was
/// itself a blend, whose snapshot has no motion: FUN_1401a4cd0 clears the
/// object's motion, so FUN_1401c5d00 records no chains for it).
pub struct ChainBlend<'a> {
    pub lengths: &'a [f32],
    pub from: &'a [ChainTop],
    pub to: &'a [ChainTop],
}

/// The record FUN_1401d2810 keeps for a chain, in the frame of the top
/// joint's nearest non-helper ancestor (that joint's scaled matrix inverted,
/// FUN_1401a9890): the top joint's position, the point one middle-joint
/// length along the middle joint's X axis, and the top joint's Y and Z rows
/// (directions carrying the joint's scale).
struct ChainRecord {
    start: Vec3,
    reach: Vec3,
    y: Vec3,
    z: Vec3,
}

/// [`blend_poses_with_helpers`] with the IK chains' own blend, as
/// FUN_1401c3a30 does it (0x1401c3e6a..0x1401c4bb6). The blend walks the
/// joints in index order with a cursor into each pose's chain list (sorted
/// by joint); a chain top that both poses list with the same level takes the
/// chain branch for itself and the next joint (its middle joint), and the
/// walk resumes after the middle joint; every other joint blends as before.
///
/// In the chain branch the two poses' chain records are mixed linearly. The
/// top position and the reach point go into the world through the blended
/// matrix of the chain parent's nearest non-helper ancestor (FUN_1401a7a80
/// of the parent; the record's own frame is the top's nearest non-helper
/// ancestor, the same joint whenever the parent is a helper, as on every
/// chain checked), then into the chain parent's unscaled frame. The pole is
/// the mixed Y row when the poses' Y rows agree at least as much as their Z
/// rows (dot products) and it is not within 0.96 (DAT_1405b3fb8) of the aim;
/// otherwise the normalised mixed Z row crossed with the aim. FUN_1401c57b0
/// then solves the two joints with the bone lengths times the joints' X
/// scale, the arm bend for level 3, no roll on the top joint (the pole
/// carries it) and, as the middle joint's roll, its X rotation channels
/// mixed the short way round (the snapshot's scale word 3; FUN_1401a90c0
/// wrapping). The top keeps the mixed position; the middle joint sits one
/// top bone length along the top's X axis. The end joint and everything
/// below blend as plain joints against the solved middle joint.
///
/// Left out: the ground placement the caller's foot table asks for (the
/// table's +0x1c joint, FUN_1401712b0 casts; the rewrite has no foot table)
/// and the attachment list pass (snapshot +0x20, FUN_1401c5190).
pub fn blend_poses_with_chains(
    parents: &[i32],
    helpers: &[bool],
    chains: &ChainBlend,
    from: &[World],
    to: &[World],
    weight: f32,
) -> Vec<World> {
    let n = from.len().min(to.len()).min(parents.len());
    let root = World {
        rotation: IDENTITY,
        translation: [0.; 3],
        scale: [1.; 3],
    };
    let helper = |j: usize| helpers.get(j).copied().unwrap_or(false);
    let parent_of = |j: usize| parents.get(j).copied().unwrap_or(-1);
    // The nearest ancestor of `j` that is not a helper (FUN_1401a7a80).
    let solid_ancestor = |j: usize| -> i32 {
        let mut p = parent_of(j);
        while p >= 0 && (p as usize) < n && helper(p as usize) {
            p = parents[p as usize];
        }
        p
    };
    // The joint a joint blends against: its parent for a helper, else the
    // nearest ancestor that is not one.
    let anchor = |j: usize| -> i32 {
        if helper(j) {
            parent_of(j)
        } else {
            solid_ancestor(j)
        }
    };
    let frame = |pose: &[World], j: i32| -> World {
        if j < 0 || j as usize >= n {
            root
        } else {
            pose[j as usize]
        }
    };
    let unscale = |v: Vec3, s: Vec3| -> Vec3 {
        std::array::from_fn(|k| if s[k].abs() > 1e-6 { v[k] / s[k] } else { v[k] })
    };
    let lerp =
        |a: Vec3, b: Vec3| -> Vec3 { std::array::from_fn(|k| a[k] + (b[k] - a[k]) * weight) };
    // A pose's anchor-relative rotation and translation of joint `j`.
    let local = |pose: &[World], j: usize| -> (Quat, Vec3) {
        let p = frame(pose, anchor(j));
        let inv = qconj(p.rotation);
        let t = rotate(inv, sub(pose[j].translation, p.translation));
        (qnorm(qmul(inv, pose[j].rotation)), unscale(t, p.scale))
    };
    let length_of = |j: usize| chains.lengths.get(j).copied().unwrap_or(0.);
    // An ancestor search that finds no non-helper joint falls back to the
    // joint's parent (both FUN_1401d2810 and FUN_1401c3a30).
    let solid_or_parent = |j: usize| match solid_ancestor(j) {
        a if a < 0 => parent_of(j),
        a => a,
    };
    // FUN_1401d2810's record of the chain at `top` in `pose`.
    let record = |pose: &[World], top: usize| -> ChainRecord {
        let f = frame(pose, solid_or_parent(top));
        let inv = qconj(f.rotation);
        let point = |q: Vec3| unscale(rotate(inv, sub(q, f.translation)), f.scale);
        let dir = |d: Vec3| unscale(rotate(inv, d), f.scale);
        let (t, m) = (pose[top], pose[top + 1]);
        ChainRecord {
            start: point(t.translation),
            reach: point(add(
                m.translation,
                rotate(m.rotation, [length_of(top + 1) * m.scale[0], 0., 0.]),
            )),
            y: dir(rotate(t.rotation, [0., t.scale[1], 0.])),
            z: dir(rotate(t.rotation, [0., 0., t.scale[2]])),
        }
    };
    // The walk over both chain lists (0x1401c3e6a): a list's cursor moves on
    // when its chain's top is the joint the walk is at.
    let mut chain_at = vec![None::<(u8, f32, f32)>; n];
    let mut in_chain = vec![false; n];
    let (mut a, mut b, mut j) = (0, 0, 0);
    while j < n {
        let take = |list: &[ChainTop], cursor: &mut usize| match list.get(*cursor) {
            Some(c) if c.joint == j => {
                *cursor += 1;
                (c.level, c.mid_roll)
            }
            _ => (0, 0.),
        };
        let (la, ra) = take(chains.from, &mut a);
        let (lb, rb) = take(chains.to, &mut b);
        let parent = parent_of(j);
        if la == lb && la >= 2 && j + 1 < n && parent >= 0 && (parent as usize) < n {
            chain_at[j] = Some((la, ra, rb));
            in_chain[j + 1] = true;
            j += 2;
        } else {
            j += 1;
        }
    }
    let mut out = vec![root; n];
    let mut done = vec![false; n];
    let mut remaining = n;
    while remaining > 0 {
        let before = remaining;
        for j in 0..n {
            let parent = parents[j];
            if done[j]
                || in_chain[j]
                || (parent >= 0 && !done.get(parent as usize).copied().unwrap_or(true))
            {
                continue;
            }
            if let Some((level, roll_a, roll_b)) = chain_at[j] {
                let mid = j + 1;
                let (ra, rb) = (record(from, j), record(to, j));
                let f = frame(&out, solid_or_parent(parent as usize));
                let world_point = |q: Vec3| -> Vec3 {
                    let scaled: Vec3 = std::array::from_fn(|k| q[k] * f.scale[k]);
                    add(f.translation, rotate(f.rotation, scaled))
                };
                let world_dir = |d: Vec3| -> Vec3 {
                    rotate(f.rotation, std::array::from_fn(|k| d[k] * f.scale[k]))
                };
                let p = out[parent as usize];
                let inv = qconj(p.rotation);
                let start_world = world_point(lerp(ra.start, rb.start));
                let start = rotate(inv, sub(start_world, p.translation));
                let reach = world_point(lerp(ra.reach, rb.reach));
                let target = rotate(inv, sub(reach, p.translation));
                let aim = sub(target, start);
                let z_up = || {
                    let z = lerp(ra.z, rb.z);
                    let z = normalize(z).unwrap_or(z);
                    cross(rotate(inv, world_dir(z)), aim)
                };
                let up = if dot(ra.z, rb.z) <= dot(ra.y, rb.y) {
                    let up = rotate(inv, world_dir(lerp(ra.y, rb.y)));
                    let along = normalize(aim).unwrap_or(aim);
                    if 0.96 < dot(along, up).abs() {
                        z_up()
                    } else {
                        up
                    }
                } else {
                    z_up()
                };
                let pole = add(start, up);
                let (sa, sm) = (
                    lerp(from[j].scale, to[j].scale),
                    lerp(from[mid].scale, to[mid].scale),
                );
                let roll = mix_angle(roll_a, roll_b, weight);
                if let Some((upper, bend)) = two_joint_turns(
                    aim,
                    Some(sub(pole, start)),
                    [sa[0] * length_of(j), length_of(mid) * sm[0]],
                    level == 3,
                    [0., roll],
                ) {
                    let top_rotation = qnorm(qmul(p.rotation, upper));
                    out[j] = World {
                        rotation: top_rotation,
                        translation: start_world,
                        scale: sa,
                    };
                    out[mid] = World {
                        rotation: qnorm(qmul(top_rotation, bend)),
                        translation: add(
                            start_world,
                            rotate(top_rotation, [length_of(j) * sa[0], 0., 0.]),
                        ),
                        scale: sm,
                    };
                    for k in [j, mid] {
                        done[k] = true;
                        remaining -= 1;
                    }
                    continue;
                }
                // A target on the top joint: both blend as plain joints.
                chain_at[j] = None;
                in_chain[mid] = false;
            }
            let (ra, ta) = local(from, j);
            let (rb, tb) = local(to, j);
            let rotation = if helper(j) {
                blend_axes_aligned(ra, rb, weight)
            } else {
                let x = normalize(lerp(rotate(ra, [1., 0., 0.]), rotate(rb, [1., 0., 0.])));
                let y = normalize(lerp(rotate(ra, [0., 1., 0.]), rotate(rb, [0., 1., 0.])));
                match (x, y) {
                    (Some(x), Some(y)) => match normalize(cross(x, y)) {
                        Some(z) => normalize(cross(z, x)).map_or(rb, |y| from_basis(x, y, z)),
                        None => rb,
                    },
                    _ => rb,
                }
            };
            let translation = lerp(ta, tb);
            let p = frame(&out, anchor(j));
            let scaled: Vec3 = std::array::from_fn(|k| translation[k] * p.scale[k]);
            out[j] = World {
                rotation: qnorm(qmul(p.rotation, rotation)),
                translation: add(p.translation, rotate(p.rotation, scaled)),
                scale: lerp(from[j].scale, to[j].scale),
            };
            done[j] = true;
            remaining -= 1;
        }
        if remaining == before {
            break;
        }
    }
    out
}

/// Two angles mixed the short way round, as FUN_1401c3a30 mixes a chain's
/// middle-joint roll (0x1401c486b): the difference and the result are both
/// wrapped into [-pi, pi] (FUN_1401a90c0's loops).
fn mix_angle(a: f32, b: f32, weight: f32) -> f32 {
    wrap_angle(a + wrap_angle(b - a) * weight)
}

/// FUN_1401c6150: the blend of a helper joint's axes. The axis pair that
/// agrees most between the two rotations (largest dot product) is mixed
/// first and the next one second; the third axis is the cross product of
/// those two in the cyclic order (X × Y = Z, Y × Z = X, Z × X = Y), then the
/// second is rebuilt from the third and the first the same way.
fn blend_axes_aligned(a: Quat, b: Quat, weight: f32) -> Quat {
    let unit = [[1., 0., 0.], [0., 1., 0.], [0., 0., 1.]];
    let from: [Vec3; 3] = unit.map(|u| rotate(a, u));
    let to: [Vec3; 3] = unit.map(|u| rotate(b, u));
    let d = [
        dot(from[0], to[0]),
        dot(from[1], to[1]),
        dot(from[2], to[2]),
    ];
    // The reference's comparisons: X first unless Y or Z agrees more, then Y
    // over Z on ties.
    let first = if !(d[0] < d[1] || d[0] < d[2]) {
        0
    } else if d[2] <= d[1] && d[0] <= d[1] {
        1
    } else {
        2
    };
    let second = match first {
        0 => {
            if d[1] < d[2] {
                2
            } else {
                1
            }
        }
        1 => {
            if d[2] <= d[0] {
                0
            } else {
                2
            }
        }
        _ => {
            if d[1] <= d[0] {
                0
            } else {
                1
            }
        }
    };
    let third = 3 - first - second;
    let mix = |i: usize| -> Option<Vec3> {
        normalize(std::array::from_fn(|k| {
            from[i][k] + (to[i][k] - from[i][k]) * weight
        }))
    };
    let (Some(p), Some(q)) = (mix(first), mix(second)) else {
        return b;
    };
    let mut axes = [[0.; 3]; 3];
    axes[first] = p;
    axes[second] = q;
    let cyclic = |axes: &[Vec3; 3], i: usize| cross(axes[(i + 1) % 3], axes[(i + 2) % 3]);
    let Some(r) = normalize(cyclic(&axes, third)) else {
        return b;
    };
    axes[third] = r;
    let Some(q) = normalize(cyclic(&axes, second)) else {
        return b;
    };
    axes[second] = q;
    from_basis(axes[0], axes[1], axes[2])
}

/// Degree/radian factors used by the reference (0x1405b15b4, 0x1405b4a18).
const DEG_TO_RAD: f32 = 0.017_453_3;
const RAD_TO_DEG: f32 = 57.295_776;

struct ExprContext<'a> {
    nodes: &'a [Node],
    locals: &'a [Local],
    world: &'a [World],
    /// The value the time node (kind 30) reads.
    clock: f32,
    motion: &'a InterpolatedMotion,
}
impl ExprContext<'_> {
    /// Current local channels of `j`: the stored channel values, as the
    /// reference reads them. Constraints do not rewrite them, except a
    /// rotation limit (in place) and the flag-64 write-back.
    fn local(&self, j: usize) -> Local {
        self.locals[j]
    }
    fn child(&self, index: i16, depth: usize) -> Option<f32> {
        usize::try_from(index)
            .ok()
            .and_then(|i| self.eval(i, depth + 1))
    }
    /// List cell `index`: (car, cdr).
    fn cell(&self, index: i16) -> Option<&Node> {
        usize::try_from(index).ok().and_then(|i| self.nodes.get(i))
    }
    fn eval(&self, index: usize, depth: usize) -> Option<f32> {
        if depth > 64 {
            return None;
        }
        let n = self.nodes.get(index)?;
        let a = || self.child(n.car, depth);
        let b = || self.child(n.cdr, depth);
        let channel = |kind: i8| -> Option<f32> {
            let j = usize::try_from(n.element)
                .ok()
                .filter(|&j| j < self.locals.len())?;
            let (rotation, translation, scale) = if n.global {
                let w = &self.world[j];
                (to_euler(w.rotation), w.translation, w.scale)
            } else {
                let l = self.local(j);
                (l.rotation, l.translation, l.scale)
            };
            // FCURVE_ETRN*, FCURVE_ROT* (degrees) and FCURVE_SCAL*.
            Some(match kind {
                32..=34 => translation[(kind - 32) as usize],
                35..=37 => rotation[(kind - 35) as usize].to_degrees(),
                _ => scale[(kind - 38) as usize],
            })
        };
        Some(match n.kind {
            // Operators follow the PC evaluator FUN_1401d9950: trigonometry
            // takes and returns degrees.
            0 => (a()? * DEG_TO_RAD).sin(),
            1 => (a()? * DEG_TO_RAD).cos(),
            2 => (a()? * DEG_TO_RAD).tan(),
            3 => {
                let x = a()?;
                if x > 1. {
                    std::f32::consts::FRAC_PI_2 * RAD_TO_DEG
                } else if x < -1. {
                    -std::f32::consts::FRAC_PI_2 * RAD_TO_DEG
                } else {
                    x.asin() * RAD_TO_DEG
                }
            }
            4 => {
                let x = a()?;
                if x > 1. {
                    0.
                } else if x < -1. {
                    std::f32::consts::PI * RAD_TO_DEG
                } else {
                    x.acos() * RAD_TO_DEG
                }
            }
            5 => a()?.atan() * RAD_TO_DEG,
            6 => a()?.ln(),
            7 => a()?.exp(),
            8 => a()?.abs(),
            9 => a()?.powf(b()?),
            10 => a()?.abs().sqrt(),
            11 => a()?.min(b()?),
            12 => a()?.max(b()?),
            13 => {
                // AV: mean of the list's values.
                let (mut sum, mut count) = (0f32, 0u32);
                let mut cell = self.cell(n.car);
                while let Some(c) = cell {
                    if usize::try_from(c.car)
                        .ok()
                        .is_none_or(|i| i >= self.nodes.len())
                    {
                        break;
                    }
                    sum += self.child(c.car, depth)?;
                    count += 1;
                    cell = self.cell(c.cdr);
                }
                sum / count as f32
            }
            16 => {
                // CTR_DIST: distance between two joints' world positions.
                let at = |e: i16| {
                    usize::try_from(e)
                        .ok()
                        .and_then(|j| self.world.get(j))
                        .map(|w| w.translation)
                };
                length(sub(at(n.car)?, at(n.cdr)?))
            }
            14 => {
                // (cond . (then . (else . nil)))
                let list = self.cell(n.car)?;
                let cond = self.child(list.car, depth)?;
                let rest = self.cell(list.cdr)?;
                if cond != 0. {
                    self.child(rest.car, depth)?
                } else {
                    let tail = self.cell(rest.cdr)?;
                    self.child(tail.car, depth)?
                }
            }
            17 => a()? % b()?,
            18 => a()? + b()?,
            19 => a()? - b()?,
            20 => a()? * b()?,
            21 => a()? / b()?,
            22 => {
                let d = b()? as i32;
                let v = a()? as i32;
                if d == 0 {
                    return None;
                }
                (v % d) as f32
            }
            23 => f32::from(a()? == b()?),
            24 => f32::from(a()? > b()?),
            25 => f32::from(a()? >= b()?),
            26 => f32::from(a()? < b()?),
            27 => f32::from(a()? <= b()?),
            28 => f32::from(a()? != 0. && b()? != 0.),
            29 => f32::from(a()? != 0. || b()? != 0.),
            30 => self.clock,
            31 => n.value,
            // FCURVE: the curve `cdr` of the combined forward + inverse list
            // sampled at the time `car` evaluates to, scaled by 60 / fps;
            // kind 43 returns the sample in degrees (FUN_1401d9950).
            15 | 43 => {
                let m = self.motion;
                let index = usize::try_from(n.cdr).ok()?;
                let curve = if index < m.forward_curves.len() {
                    m.forward_curves.get(index)
                } else {
                    m.inverse_curves.get(index - m.forward_curves.len())
                }?;
                let fps = m.frame_window().map_or(0., |w| w.2);
                let time = if fps > 0. { a()? * 60. / fps } else { a()? };
                let v = sample_curve(m, curve, time).ok()??;
                if n.kind == 43 { v * RAD_TO_DEG } else { v }
            }
            32..=40 => channel(n.kind)?,
            41 | 42 => 0.,
            _ => return None,
        })
    }
}

/// The root-position curves alone at `frame` (the root [`evaluate`] reads):
/// the motion's root translation and rotation in model space, without
/// evaluating the joints. A raw motion has a root translation only. The exe
/// samples this for root motion (FUN_1403c8520, motion vtable +0x28).
pub fn root_at(m: &InterpolatedMotion, frame: f32) -> io::Result<Local> {
    if let Some(raw) = &m.raw {
        let (_, translation) = raw.sample(frame)?;
        return Ok(Local {
            scale: [1.; 3],
            rotation: [0.; 3],
            translation,
        });
    }
    let mut root = Local {
        scale: [1.; 3],
        rotation: [0.; 3],
        translation: m
            .root
            .bytes
            .get(32..44)
            .map(|b| [float(b, 0), float(b, 4), float(b, 8)])
            .unwrap_or([0.; 3]),
    };
    let Some(indices) = m.root.bytes.get(48..84) else {
        return Ok(root);
    };
    for channel in 0..9 {
        let Ok(index) = usize::try_from(word(indices, channel * 4) as i32) else {
            continue;
        };
        let curve = if index < m.forward_curves.len() {
            m.forward_curves.get(index)
        } else {
            m.inverse_curves.get(index - m.forward_curves.len())
        };
        if let Some(curve) = curve
            && let Some(v) = sample_curve(m, curve, frame)?
        {
            set_channel(&mut root, channel as u8, v);
        }
    }
    Ok(root)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn euler_round_trip_and_composition_order() {
        let e = [0.3, -0.4, 1.1];
        let back = to_euler(from_euler(e));
        for i in 0..3 {
            assert!((back[i] - e[i]).abs() < 1e-5, "{back:?}");
        }
        // Rz*Ry*Rx applies X first: rotate +Y by X 90deg -> +Z, then Z 90deg keeps +Z.
        let v = rotate(
            from_euler([std::f32::consts::FRAC_PI_2, 0., std::f32::consts::FRAC_PI_2]),
            [0., 1., 0.],
        );
        assert!((v[2] - 1.).abs() < 1e-5, "{v:?}");
    }

    #[test]
    fn two_joint_ik_reaches_reachable_target() {
        let locals = [
            Local {
                scale: [1.; 3],
                rotation: [0.; 3],
                translation: [0.; 3],
            },
            Local {
                scale: [1.; 3],
                rotation: [0., 0., 0.15],
                translation: [30., 0., 0.],
            },
            Local {
                scale: [1.; 3],
                rotation: [0.; 3],
                translation: [40., 0., 0.],
            },
        ];
        let root = World {
            rotation: IDENTITY,
            translation: [0., 100., 0.],
            scale: [1.; 3],
        };
        let mut world = vec![World::compose(&root, &locals[0])];
        world.push(World::compose(&world[0], &locals[1]));
        world.push(World::compose(&world[1], &locals[2]));
        let target = [10., 50., 20.];
        solve_two_joint(
            &mut world,
            &locals,
            [30., 40.],
            root,
            false,
            [0, 1, 2],
            target,
            None,
        );
        let d = length(sub(world[2].translation, target));
        assert!(d < 1e-3, "end misses target by {d}");
        // Segment lengths are preserved.
        assert!((length(sub(world[1].translation, world[0].translation)) - 30.).abs() < 1e-3);
        // Unreachable targets stretch to full extension toward the target.
        solve_two_joint(
            &mut world,
            &locals,
            [30., 40.],
            root,
            false,
            [0, 1, 2],
            [0., -100., 0.],
            None,
        );
        assert!((length(sub(world[2].translation, world[0].translation)) - 70.).abs() < 0.01);
    }

    #[test]
    fn blend_poses_ends_and_keeps_bone_lengths() {
        // A two-joint chain; the pose swings its second joint a quarter turn.
        let parents = [-1, 0];
        let pose = |angle: f32| {
            let root = World {
                rotation: IDENTITY,
                translation: [0., 100., 0.],
                scale: [1.; 3],
            };
            let child = World::compose(
                &root,
                &Local {
                    scale: [1.; 3],
                    rotation: [0., 0., angle],
                    translation: [40., 0., 0.],
                },
            );
            [root, child]
        };
        let (a, b) = (pose(0.), pose(std::f32::consts::FRAC_PI_2));
        let at0 = blend_poses(&parents, &a, &b, 0.);
        let at1 = blend_poses(&parents, &a, &b, 1.);
        for k in 0..3 {
            assert!((at0[1].translation[k] - a[1].translation[k]).abs() < 1e-4);
            assert!((at1[1].translation[k] - b[1].translation[k]).abs() < 1e-4);
        }
        let dot = |p: Quat, q: Quat| p.iter().zip(&q).map(|(x, y)| x * y).sum::<f32>().abs();
        assert!(dot(at1[1].rotation, b[1].rotation) > 0.9999);
        // Halfway the rotation is a half-way turn (nlerp of two axes) and
        // the root offset still holds: a plain mix of the joints would
        // shorten the bone.
        let mid = blend_poses(&parents, &a, &b, 0.5);
        let reach = length(sub(mid[1].translation, mid[0].translation));
        assert!((reach - 40.).abs() < 1e-3, "{reach}");
        let turn = (std::f32::consts::FRAC_PI_4 / 2.).sin();
        assert!(
            (mid[1].rotation[2] - turn).abs() < 5e-3,
            "{:?}",
            mid[1].rotation
        );
    }

    #[test]
    fn a_helper_that_turns_over_does_not_carry_its_children_with_it() {
        // Root, a helper under it that turns 172 degrees between the poses,
        // and a joint under the helper whose own place stays put.
        let parents = [-1, 0, 1];
        let helpers = [false, true, false];
        let root = World {
            rotation: IDENTITY,
            translation: [0., 60., 0.],
            scale: [1.; 3],
        };
        let child = World {
            rotation: axis_angle([1., 0., 0.], 0.3),
            translation: [10., 90., 5.],
            scale: [1.; 3],
        };
        let pose = |turn: f32| {
            let helper = World {
                rotation: axis_angle([0., 1., 0.], turn),
                translation: [0., 70., 0.],
                scale: [1.; 3],
            };
            [root, helper, child]
        };
        let (a, b) = (pose(0.), pose(172f32.to_radians()));
        for w in [0.25, 0.5, 0.75] {
            let mid = blend_poses_with_helpers(&parents, &helpers, &a, &b, w);
            for k in 0..3 {
                assert!((mid[2].translation[k] - child.translation[k]).abs() < 1e-3);
            }
            let q = mid[1].rotation;
            let norm = q.iter().map(|c| c * c).sum::<f32>().sqrt();
            assert!((norm - 1.).abs() < 1e-3, "{q:?}");
        }
        // Without the helper mark the child swings with the helper's turn.
        let plain = blend_poses(&parents, &a, &b, 0.5);
        assert!(length(sub(plain[2].translation, child.translation)) > 1.);
    }

    #[test]
    fn the_aligned_axes_blend_keeps_the_axis_a_turn_is_about() {
        // A 172 degree turn about Y keeps Y: halfway the Y axis is still Y.
        let a = IDENTITY;
        let b = axis_angle([0., 1., 0.], 172f32.to_radians());
        let mid = blend_axes_aligned(a, b, 0.5);
        let y = rotate(mid, [0., 1., 0.]);
        assert!((y[1] - 1.).abs() < 1e-4, "{y:?}");
        let x0 = blend_axes_aligned(a, b, 0.);
        assert!(dot(rotate(x0, [1., 0., 0.]), [1., 0., 0.]) > 0.9999);
    }

    /// A generated leg: root 0, a helper 1 the chain hangs from, the chain
    /// top 2 (a helper, as on the installed players), middle 3, end 4 (a
    /// helper) and a toe 5. The middle joint sits one top length along the
    /// top's X and bends about Z after its roll; the end sits one middle
    /// length along the middle joint's X.
    fn leg(
        top: Vec3,
        bend: f32,
        roll: f32,
        hip: f32,
    ) -> (Vec<i32>, Vec<bool>, Vec<f32>, Vec<World>) {
        let parents = vec![-1, 0, 1, 2, 3, 4];
        let helpers = vec![false, true, true, false, true, false];
        let lengths = vec![0., 0., 30., 28., 6., 3.];
        let locals = [
            ([0., 0.2, 0.], [5., 90., -3.]),
            ([0., 0., hip], [8., -4., 2.]),
            (top, [3., -2., 1.]),
            ([roll, 0., bend], [30., 0., 0.]),
            ([0.1, -0.2, 0.3], [28., 0., 0.]),
            ([0., 0.4, 0.], [6., 0., 0.]),
        ];
        let root = World {
            rotation: IDENTITY,
            translation: [0.; 3],
            scale: [1.; 3],
        };
        let mut world: Vec<World> = Vec::new();
        for (j, (rotation, translation)) in locals.into_iter().enumerate() {
            let p = if parents[j] < 0 {
                root
            } else {
                world[parents[j] as usize]
            };
            world.push(World::compose(
                &p,
                &Local {
                    scale: [1.; 3],
                    rotation,
                    translation,
                },
            ));
        }
        (parents, helpers, lengths, world)
    }

    fn leg_chain(roll: f32) -> Vec<ChainTop> {
        vec![ChainTop {
            joint: 2,
            level: 2,
            mid_roll: roll,
        }]
    }

    fn same_world(a: &World, b: &World, tolerance: f32) -> bool {
        let (ma, mb) = (a.matrix(), b.matrix());
        (0..4).all(|r| (0..3).all(|k| (ma[r][k] - mb[r][k]).abs() <= tolerance))
    }

    #[test]
    fn a_chain_blend_ends_on_each_pose() {
        let (parents, helpers, lengths, a) = leg([0.3, -0.5, -1.2], 0.9, 0.4, 0.2);
        let (_, _, _, b) = leg([-0.6, 0.4, -0.7], 1.4, -0.7, -0.5);
        let chains = ChainBlend {
            lengths: &lengths,
            from: &leg_chain(0.4),
            to: &leg_chain(-0.7),
        };
        for (w, pose) in [(0., &a), (1., &b)] {
            let out = blend_poses_with_chains(&parents, &helpers, &chains, &a, &b, w);
            for j in 0..6 {
                assert!(
                    same_world(&out[j], &pose[j], 2e-4),
                    "weight {w} joint {j}: {:?} vs {:?}",
                    out[j],
                    pose[j]
                );
            }
        }
    }

    #[test]
    fn a_blended_chain_keeps_its_bones_and_reaches_the_mixed_target() {
        let (parents, helpers, lengths, a) = leg([0.3, -0.5, -1.2], 0.9, 0.4, 0.2);
        let (_, _, _, b) = leg([-0.6, 0.4, -0.7], 1.4, -0.7, -0.5);
        let chains = ChainBlend {
            lengths: &lengths,
            from: &leg_chain(0.4),
            to: &leg_chain(-0.7),
        };
        let reach = |pose: &[World]| {
            add(
                pose[3].translation,
                rotate(pose[3].rotation, [lengths[3], 0., 0.]),
            )
        };
        for w in [0.25, 0.5, 0.75] {
            let out = blend_poses_with_chains(&parents, &helpers, &chains, &a, &b, w);
            // The hip and its helper are the same in both poses' frames, so
            // the mixed records are the mixed world points.
            let start: Vec3 = std::array::from_fn(|k| {
                a[2].translation[k] + (b[2].translation[k] - a[2].translation[k]) * w
            });
            let target: Vec3 = std::array::from_fn(|k| {
                let (ra, rb) = (reach(&a), reach(&b));
                ra[k] + (rb[k] - ra[k]) * w
            });
            assert!(length(sub(out[2].translation, start)) < 1e-3);
            let thigh = length(sub(out[3].translation, out[2].translation));
            assert!((thigh - 30.).abs() < 1e-3, "{thigh}");
            assert!(length(sub(out[4].translation, target)) < 1e-3);
            assert!((length(sub(out[4].translation, out[3].translation)) - 28.).abs() < 1e-3);
            // The axis mix alone neither keeps the target nor the knee.
            let plain = blend_poses_with_helpers(&parents, &helpers, &a, &b, w);
            assert!(length(sub(plain[4].translation, target)) > 0.5);
            // Joints outside the chain blend as before.
            for j in [0, 1] {
                assert!(same_world(&out[j], &plain[j], 1e-6));
            }
        }
    }

    #[test]
    fn chains_the_poses_do_not_share_blend_as_plain_joints() {
        let (parents, helpers, lengths, a) = leg([0.3, -0.5, -1.2], 0.9, 0.4, 0.2);
        let (_, _, _, b) = leg([-0.6, 0.4, -0.7], 1.4, -0.7, -0.5);
        let plain = blend_poses_with_helpers(&parents, &helpers, &a, &b, 0.5);
        let arm = [ChainTop {
            joint: 2,
            level: 3,
            mid_roll: 0.,
        }];
        // Only one pose lists the chain, or the levels differ.
        for (from, to) in [
            (&leg_chain(0.4)[..], &[][..]),
            (&[][..], &leg_chain(0.4)[..]),
            (&leg_chain(0.4)[..], &arm[..]),
        ] {
            let chains = ChainBlend {
                lengths: &lengths,
                from,
                to,
            };
            let out = blend_poses_with_chains(&parents, &helpers, &chains, &a, &b, 0.5);
            for j in 0..6 {
                assert!(same_world(&out[j], &plain[j], 0.));
            }
        }
    }

    #[test]
    fn a_chain_on_a_middle_joint_stops_the_walk() {
        // Two legs on one hip: chains at 2 and 6. A listed chain at 3 (the
        // first chain's middle joint) is never reached, and its cursor then
        // holds back the chain at 6 too (0x1401c3e6a).
        let (mut parents, mut helpers, mut lengths, a) = leg([0.3, -0.5, -1.2], 0.9, 0.4, 0.2);
        let (_, _, _, b) = leg([-0.6, 0.4, -0.7], 1.4, -0.7, -0.5);
        let (_, _, _, a2) = leg([0.1, 0.2, -1.0], 0.5, 0.1, 0.2);
        let (_, _, _, b2) = leg([-0.4, 0.1, -0.9], 1.1, 0.3, -0.5);
        let mut a = a;
        let mut b = b;
        parents.extend([1, 6, 7, 8]);
        helpers.extend([true, false, true, false]);
        lengths.extend([30., 28., 6., 3.]);
        a.extend_from_slice(&a2[2..]);
        b.extend_from_slice(&b2[2..]);
        let top = |joint: usize| ChainTop {
            joint,
            level: 2,
            mid_roll: 0.,
        };
        let solve = |list: &[ChainTop]| {
            let chains = ChainBlend {
                lengths: &lengths,
                from: list,
                to: list,
            };
            blend_poses_with_chains(&parents, &helpers, &chains, &a, &b, 0.5)
        };
        let both = solve(&[top(2), top(6)]);
        let stuck = solve(&[top(2), top(3), top(6)]);
        let plain = blend_poses_with_helpers(&parents, &helpers, &a, &b, 0.5);
        assert!(!same_world(&both[7], &plain[7], 1e-3));
        for j in 0..10 {
            assert!(same_world(&stuck[j], &both[j], 0.) || j >= 6, "joint {j}");
        }
        for j in 6..10 {
            assert!(same_world(&stuck[j], &plain[j], 0.), "joint {j}");
        }
    }

    #[test]
    fn a_middle_roll_mixes_the_short_way_round() {
        let pi = std::f32::consts::PI;
        // 3 and -3 are 0.28 apart across pi, not 6 apart through zero.
        assert!((mix_angle(3.0, -3.0, 0.5).abs() - pi).abs() < 1e-3);
        assert!((mix_angle(3.0, -3.0, 0.25) - (3. + (2. * pi - 6.) / 4.)).abs() < 1e-5);
        assert!((mix_angle(0.5, 1.5, 0.25) - 0.75).abs() < 1e-6);
        assert!((mix_angle(-3.0, 3.0, 1.) - 3.0).abs() < 1e-5);
    }

    #[test]
    fn chain_tops_take_ik_levels_two_and_three_sorted() {
        let locals: Vec<Local> = (0..40)
            .map(|j| Local {
                scale: [1.; 3],
                rotation: [j as f32 * 0.01, 0., 0.],
                translation: [0.; 3],
            })
            .collect();
        // Joint order entries (joint, flags): levels 0..3, one past the
        // model bones, unsorted.
        let order = [(9, 2), (4, 1), (2, 3 | 64), (30, 2), (6, 0), (5, 2 | 128)];
        let chains = chain_tops(&order, 20, &locals);
        let got: Vec<(usize, u8)> = chains.iter().map(|c| (c.joint, c.level)).collect();
        assert_eq!(got, [(2, 3), (5, 2), (9, 2)]);
        assert!((chains[0].mid_roll - 0.03).abs() < 1e-6);
        // At most 32, taken in table order before the sort.
        let many: Vec<(usize, u8)> = (0..40).rev().map(|j| (j, 2)).collect();
        let chains = chain_tops(&many, 40, &locals);
        assert_eq!(chains.len(), 32);
        assert_eq!(chains[0].joint, 8);
    }

    #[test]
    fn aim_axes_default_and_pole() {
        // Aiming along +X with no pole: Y = (-0, 1, 0), Z = X x Y.
        let (y, z) = aim_axes([1., 0., 0.], None);
        assert!(
            (y[1] - 1.).abs() < 1e-6 && (z[2] - 1.).abs() < 1e-6,
            "{y:?} {z:?}"
        );
        // A pole off to +Z (perpendicular to the aim) becomes Y; Z = X x Y.
        let (y, z) = aim_axes([1., 0., 0.], Some([0., 0., 5.]));
        assert!((y[2] - 1.).abs() < 1e-6, "{y:?}");
        assert!((z[1] + 1.).abs() < 1e-6, "{z:?}");
        // Only the pole's part perpendicular to the aim counts.
        let (y, _) = aim_axes([1., 0., 0.], Some([3., 4., 0.]));
        assert!((y[1] - 1.).abs() < 1e-6, "{y:?}");
    }

    #[test]
    fn euler_near_keeps_the_previous_branch() {
        // A solved rotation is written back as the angles nearest the old
        // ones, so a channel that sat past a half turn keeps counting.
        let q = from_euler([0.3, -0.2, 0.4]);
        let e = euler_near(q, [0.3 + std::f32::consts::TAU, -0.2, 0.4]);
        assert!((e[0] - (0.3 + std::f32::consts::TAU)).abs() < 1e-4, "{e:?}");
        // The alternate solution (x + pi, pi - y, z + pi) is taken when it
        // is the shorter turn from the previous angles.
        let pi = std::f32::consts::PI;
        let e = euler_near(q, [0.3 + pi, pi + 0.2, 0.4 + pi]);
        assert!((e[0] - (0.3 + pi)).abs() < 1e-4, "{e:?}");
        assert!((e[1] - (pi + 0.2)).abs() < 1e-4, "{e:?}");
        assert!((e[2] - (0.4 + pi)).abs() < 1e-4, "{e:?}");
        // Gimbal lock (y = +-90 degrees): the angles still rebuild the
        // rotation.
        let q = from_euler([0.5, std::f32::consts::FRAC_PI_2, 0.2]);
        let e = euler_near(q, [0.; 3]);
        let again = from_euler(e);
        let dot = q.iter().zip(&again).map(|(a, b)| a * b).sum::<f32>().abs();
        assert!(dot > 0.9999, "{e:?} {dot}");
    }

    /// Two linear keys: (0, 1) with tangents in 0.5 / out 2, and (10, 3) with
    /// in 0.25 / out 0.75, at 30 fps. Synthetic bytes only.
    fn two_key_motion() -> (InterpolatedMotion, Curve) {
        let table = || crate::motion::Table {
            offset: 0,
            stride: 0,
            bytes: Vec::new(),
        };
        let mut header = vec![0u32; 36];
        header[34] = 30f32.to_bits();
        let m = InterpolatedMotion {
            raw: None,
            header_words: [0; 4],
            interpolated_header_words: header,
            bone_count: 1,
            total_bone_count: 1,
            initial_poses: Vec::new(),
            forward_curves: Vec::new(),
            inverse_curves: Vec::new(),
            keys: vec![[1, 0, 0, 1], [(1 << 2) | 1, 1, 2, 3]],
            key_tail_bytes: Vec::new(),
            time_bits: vec![0f32.to_bits(), 10f32.to_bits()],
            value_bits: vec![1f32.to_bits(), 3f32.to_bits()],
            tangent_bits: [0.5f32, 2., 0.25, 0.75].map(f32::to_bits).to_vec(),
            constraints: table(),
            activations: table(),
            limiters: table(),
            expressions: table(),
            expression_nodes: table(),
            helpers: table(),
            joints: table(),
            root: table(),
            external_effectors: table(),
            extra_sha256: String::new(),
            extra_size: 0,
        };
        let curve = Curve {
            joint_id: 0,
            channel: 3,
            key_count: 2,
            key_start: 0,
        };
        (m, curve)
    }

    #[test]
    fn timed_activations_switch_a_constraint() {
        // No entries: the record's flag.
        assert!(constraint_active(true, &[], 10.));
        assert!(!constraint_active(false, &[], 10.));
        // Guard's shape: on, off from 4, on again from 74.
        let entries = [(-6e7, true), (4., false), (74., true)];
        assert!(constraint_active(false, &entries, 0.));
        assert!(!constraint_active(true, &entries, 4.));
        assert!(!constraint_active(true, &entries, 60.));
        assert!(constraint_active(false, &entries, 74.));
        assert!(constraint_active(false, &entries, 200.));
        // Before the first entry: the opposite of its flag.
        assert!(constraint_active(false, &[(10., false), (20., true)], 5.));
        assert!(!constraint_active(true, &[(10., true), (20., false)], 5.));
        // Halving across many entries lands on the one the time falls in.
        let many: Vec<(f32, bool)> = (0..9).map(|k| (k as f32 * 10., k % 2 == 0)).collect();
        for k in 0..8 {
            let t = k as f32 * 10. + 5.;
            assert_eq!(constraint_active(false, &many, t), k % 2 == 0, "at {t}");
        }
        assert!(!constraint_active(false, &many, 30.));
    }

    #[test]
    fn curve_cycles_past_the_keys() {
        let (m, mut curve) = two_key_motion();
        let at = |curve: &Curve, t: f32| sample_curve(&m, curve, t).unwrap().unwrap();
        assert_eq!(at(&curve, 5.), 2.);
        // Type 0 holds the end keys.
        assert_eq!(at(&curve, 12.), 3.);
        assert_eq!(at(&curve, -2.), 1.);
        // Type 1 extends along the last key's out-tangent and the first
        // key's in-tangent.
        curve.channel = 3 | (1 << 4) | (1 << 6);
        assert_eq!(at(&curve, 12.), 3. + 2. * 0.75);
        assert_eq!(at(&curve, -2.), 1. - 2. * 0.5);
        // Type 2 repeats the key span, type 3 gives zero.
        curve.channel = 3 | (2 << 4) | (2 << 6);
        assert_eq!(at(&curve, 15.), 2.);
        assert_eq!(at(&curve, -5.), 2.);
        curve.channel = 3 | (3 << 4) | (3 << 6);
        assert_eq!(at(&curve, 12.), 0.);
        assert_eq!(at(&curve, -2.), 0.);
    }

    #[test]
    fn expression_curve_nodes_scale_time_and_convert_degrees() {
        let (mut m, curve) = two_key_motion();
        m.forward_curves = vec![curve];
        let node = |kind: i8, value: f32, car: i16, cdr: i16| Node {
            kind,
            global: false,
            element: -1,
            value,
            car,
            cdr,
        };
        // Curve 0 at 2.5 * 60 / 30 = 5 gives 2; kind 43 returns degrees.
        let nodes = [
            node(43, 0., 2, 0),
            node(15, 0., 2, 0),
            node(31, 2.5, -1, -1),
        ];
        let ctx = ExprContext {
            nodes: &nodes,
            locals: &[],
            world: &[],
            clock: 0.,
            motion: &m,
        };
        assert_eq!(ctx.eval(1, 0), Some(2.));
        assert_eq!(ctx.eval(0, 0), Some(2. * RAD_TO_DEG));
    }

    #[test]
    fn reference_limiter_rules() {
        let base = Limiter {
            kind: 1,
            global: false,
            enabled: [false; 6],
            min: [75.; 3],
            max: [75.; 3],
            width: 10.,
            strength: 0.,
        };
        // Hard sphere limits leave the value unchanged (reference behaviour).
        assert_eq!(base.apply([0.; 3], [0., 150., 0.]), [0., 150., 0.]);
        // Soft sphere limits approach the radius.
        let soft = Limiter {
            strength: 0.2,
            ..base
        };
        let p = soft.apply([0.; 3], [0., 150., 0.]);
        assert!(p[1] > 65. && p[1] < 75., "{p:?}");
        // Axis limits clamp relative to the centre.
        let floor = Limiter {
            kind: 2,
            enabled: [false, false, true, false, false, false],
            min: [-999., 15., -999.],
            max: [999.; 3],
            ..base
        };
        assert_eq!(floor.apply([1., 1., 1.], [3., 2., 1.]), [3., 16., 1.]);
        // Type 0 limiters ignore the centre.
        let rotation = Limiter { kind: 0, ..floor };
        assert_eq!(rotation.apply([1., 1., 1.], [3., 2., 1.]), [3., 15., 1.]);
    }
}

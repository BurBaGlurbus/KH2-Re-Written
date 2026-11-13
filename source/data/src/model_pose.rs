//! Explicit research bind routes; no installed transform convention selected.
//! OpenKH route formulas and .NET 10 FMA ordering are attributed in NOTICE.
use crate::model_skeleton::BoneRecord;
use serde::{Deserialize, Serialize};
use std::io;

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
pub enum PoseProfile {
    #[serde(rename = "openkh_legacy_bind_fma_v1")]
    Legacy,
    #[serde(rename = "openkh_modern_bind_fma_v1")]
    Modern,
}
#[derive(Serialize)]
pub struct ModelPose {
    pub profile: PoseProfile,
    pub arithmetic_profile: &'static str,
    pub matrix_bits: Vec<[u32; 16]>,
    pub position_bits: Vec<[u32; 3]>,
    pub runtime_verified: bool,
}
type Matrix = [[f32; 4]; 4];
const IDENTITY: Matrix = [
    [1., 0., 0., 0.],
    [0., 1., 0., 0.],
    [0., 0., 1., 0.],
    [0., 0., 0., 1.],
];
const MAX_ITEMS: usize = 262_144;
fn invalid(message: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message)
}
fn finite<const N: usize>(values: [f32; N]) -> io::Result<[f32; N]> {
    if values.iter().all(|n| n.is_finite()) {
        Ok(values)
    } else {
        Err(invalid("nonfinite pose input/output"))
    }
}
fn transform4(v: [f32; 4], m: &Matrix) -> [f32; 4] {
    std::array::from_fn(|i| {
        let a = m[0][i] * v[0];
        let b = m[1][i].mul_add(v[1], a);
        let c = m[2][i].mul_add(v[2], b);
        m[3][i].mul_add(v[3], c)
    })
}
fn transform3(v: [f32; 3], m: &Matrix) -> [f32; 3] {
    std::array::from_fn(|i| {
        let a = m[0][i] * v[0];
        let b = m[1][i].mul_add(v[1], a);
        m[2][i].mul_add(v[2], b) + m[3][i]
    })
}
fn multiply(a: &Matrix, b: &Matrix) -> Matrix {
    a.map(|row| transform4(row, b))
}
fn translation(t: [f32; 3]) -> Matrix {
    let mut result = IDENTITY;
    result[3][..3].copy_from_slice(&t);
    result
}
fn axis_rotation(axis: usize, angle: f32) -> Matrix {
    let (s, c) = angle.sin_cos();
    match axis {
        0 => [
            [1., 0., 0., 0.],
            [0., c, s, 0.],
            [0., -s, c, 0.],
            [0., 0., 0., 1.],
        ],
        1 => [
            [c, 0., -s, 0.],
            [0., 1., 0., 0.],
            [s, 0., c, 0.],
            [0., 0., 0., 1.],
        ],
        _ => [
            [c, s, 0., 0.],
            [-s, c, 0., 0.],
            [0., 0., 1., 0.],
            [0., 0., 0., 1.],
        ],
    }
}
fn axis_quaternion(axis: usize, angle: f32) -> [f32; 4] {
    let (s, c) = (angle * 0.5).sin_cos();
    // Multiplication retains the signs of zero axis components.
    std::array::from_fn(|i| if i == 3 { c } else { f32::from(i == axis) * s })
}
fn quaternion_product(a: [f32; 4], b: [f32; 4]) -> [f32; 4] {
    let permutations = [[3, 2, 1, 0], [2, 3, 0, 1], [1, 0, 3, 2]];
    let signs = [[1., -1., 1., -1.], [1., 1., -1., -1.], [-1., 1., 1., -1.]];
    let mut result = b.map(|n| n * a[3]);
    for axis in 0..3 {
        for i in 0..4 {
            result[i] = (b[permutations[axis][i]] * a[axis]).mul_add(signs[axis][i], result[i]);
        }
    }
    result
}
fn quaternion_matrix([x, y, z, w]: [f32; 4]) -> Matrix {
    let (xx, yy, zz, xy, xz, wz, wy, yz, wx) = (
        x * x,
        y * y,
        z * z,
        x * y,
        x * z,
        z * w,
        y * w,
        y * z,
        x * w,
    );
    [
        [1. - 2. * (yy + zz), 2. * (xy + wz), 2. * (xz - wy), 0.],
        [2. * (xy - wz), 1. - 2. * (zz + xx), 2. * (yz + wx), 0.],
        [2. * (xz + wy), 2. * (yz - wx), 1. - 2. * (yy + xx), 0.],
        [0., 0., 0., 1.],
    ]
}
fn bind_matrices(bones: &[BoneRecord], profile: PoseProfile) -> io::Result<Vec<Matrix>> {
    if bones.len() > 2048 {
        return Err(invalid("too many pose bones"));
    }
    let mut result: Vec<Matrix> = Vec::new();
    let mut rotations = Vec::new();
    let mut translations: Vec<[f32; 3]> = Vec::new();
    for (ordinal, bone) in bones.iter().enumerate() {
        let t = finite(bone.transform_bits.map(f32::from_bits))?;
        let parent = match profile {
            PoseProfile::Legacy => bone.header_i32[1],
            PoseProfile::Modern => i32::from(bone.header_i16[2]),
        };
        if parent >= 0 && parent as usize >= ordinal {
            return Err(invalid("pose parent must precede child"));
        }
        let position = [t[8], t[9], t[10]];
        let matrix = match profile {
            PoseProfile::Legacy => {
                let (parent_rotation, parent_translation) = if parent < 0 {
                    ([0., 0., 0., 1.], [0.; 3])
                } else {
                    (rotations[parent as usize], translations[parent as usize])
                };
                let rotated = transform3(position, &quaternion_matrix(parent_rotation));
                let absolute_translation =
                    std::array::from_fn(|i| parent_translation[i] + rotated[i]);
                let mut local_rotation = [0., 0., 0., 1.];
                for axis in [2, 1, 0] {
                    if t[4 + axis] != 0. {
                        local_rotation =
                            quaternion_product(local_rotation, axis_quaternion(axis, t[4 + axis]));
                    }
                }
                let absolute_rotation =
                    finite(quaternion_product(parent_rotation, local_rotation))?;
                rotations.push(absolute_rotation);
                translations.push(finite(absolute_translation)?);
                multiply(
                    &multiply(&IDENTITY, &quaternion_matrix(absolute_rotation)),
                    &translation(absolute_translation),
                )
            }
            PoseProfile::Modern => {
                let mut matrix = IDENTITY;
                for axis in 0..3 {
                    matrix[axis][axis] = t[axis];
                }
                for axis in 0..3 {
                    matrix = multiply(&matrix, &axis_rotation(axis, t[4 + axis]));
                }
                matrix = multiply(&matrix, &translation(position));
                if parent >= 0 {
                    matrix = multiply(&matrix, &result[parent as usize]);
                }
                matrix
            }
        };
        for row in matrix {
            finite(row)?;
        }
        result.push(matrix);
    }
    Ok(result)
}
#[derive(Clone, Serialize)]
struct Influence {
    matrix: usize,
    vertex_bits: [u32; 4],
}
/// Checked, retained coordinates and assignments; packet decoding happens once.
/// One flat list of influences, each vertex's ending at its `ends` entry.
#[derive(Clone, Default)]
pub struct Skinning {
    pub bones: Vec<BoneRecord>,
    influences: Vec<Influence>,
    ends: Vec<u32>,
    /// The linked shadow model (`model_shadow`), following these bones;
    /// set by the loaders that read one.
    pub shadow: Option<std::sync::Arc<crate::model_shadow::ShadowModel>>,
}
impl Serialize for Skinning {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        use serde::ser::SerializeStruct;
        let assignments: Vec<&[Influence]> = self.assignments().collect();
        let mut s = serializer.serialize_struct("Skinning", 2)?;
        s.serialize_field("bones", &self.bones)?;
        s.serialize_field("assignments", &assignments)?;
        s.end()
    }
}
impl Skinning {
    pub fn read(bytes: &[u8]) -> io::Result<Self> {
        let structure = crate::model_skeleton::read_model_structure(bytes)?;
        let geometry = crate::model_geometry::read_geometry(bytes)?;
        let groups = crate::model_packets::read_packet_groups(bytes)?;
        // A shadow model that does not read leaves the body without one.
        let shadow = crate::model_shadow::from_parsed(&structure, &groups, None)
            .ok()
            .flatten()
            .filter(|s| {
                s.vertices
                    .iter()
                    .all(|v| usize::from(v.0) < structure.blocks[0].bones.len())
            })
            .map(std::sync::Arc::new);
        let bones = structure
            .blocks
            .into_iter()
            .next()
            .ok_or_else(|| invalid("skin skeleton absent"))?
            .bones;
        let mut influences = Vec::new();
        let mut ends = Vec::new();
        for part in &geometry.parts {
            let group = groups
                .iter()
                .find(|g| {
                    g.block_offset == geometry.block_offset && g.group_ordinal == part.group_ordinal
                })
                .ok_or_else(|| invalid("pose group missing"))?;
            let data = group
                .packets
                .get(part.packet_ordinal)
                .and_then(|p| p.vpu_data.as_ref())
                .ok_or_else(|| invalid("pose type-1 packet missing"))?;
            for assignment in &part.assignments {
                if assignment.is_empty()
                    || assignment.len() > 32
                    || influences.len() + assignment.len() > MAX_ITEMS
                    || ends.len() == MAX_ITEMS
                {
                    return Err(invalid("pose assignments exceed bounded profile"));
                }
                for binding in assignment {
                    let matrix = usize::try_from(binding.matrix_index)
                        .ok()
                        .filter(|&i| i < bones.len())
                        .ok_or_else(|| invalid("pose matrix index out of range"))?;
                    let vertex = finite(
                        data.vertex_bits
                            .get(binding.vertex_index)
                            .ok_or_else(|| invalid("pose coordinate index out of range"))?
                            .map(f32::from_bits),
                    )?;
                    influences.push(Influence {
                        matrix,
                        vertex_bits: vertex.map(f32::to_bits),
                    });
                }
                ends.push(influences.len() as u32);
            }
        }
        Ok(Self {
            bones,
            influences,
            ends,
            shadow,
        })
    }
    /// Each vertex's influences.
    fn assignments(&self) -> impl Iterator<Item = &[Influence]> {
        let mut start = 0;
        self.ends.iter().map(move |&end| {
            let assignment = &self.influences[start..end as usize];
            start = end as usize;
            assignment
        })
    }
    /// The vertices under `matrices` (one per bone), in assignment order.
    fn skin(&self, matrices: &[Matrix]) -> io::Result<Vec<[f32; 3]>> {
        if matrices.len() != self.bones.len() {
            return Err(invalid("skin matrix count mismatch"));
        }
        let mut positions = Vec::with_capacity(self.ends.len());
        let mut all_finite = true;
        for assignment in self.assignments() {
            let mut position = [0.; 3];
            if let [only] = assignment {
                let v = only.vertex_bits.map(f32::from_bits);
                position = transform3([v[0], v[1], v[2]], &matrices[only.matrix]);
            } else {
                for influence in assignment {
                    let m = &matrices[influence.matrix];
                    let v = influence.vertex_bits.map(f32::from_bits);
                    for (i, sum) in position.iter_mut().enumerate() {
                        let a = m[0][i] * v[0];
                        let b = m[1][i].mul_add(v[1], a);
                        let c = m[2][i].mul_add(v[2], b);
                        *sum += m[3][i].mul_add(v[3], c);
                    }
                }
            }
            all_finite &= position.iter().all(|n| n.is_finite());
            positions.push(position);
        }
        if all_finite {
            Ok(positions)
        } else {
            Err(invalid("nonfinite pose input/output"))
        }
    }
    fn pose(
        &self,
        matrices: Vec<Matrix>,
        profile: PoseProfile,
        arithmetic_profile: &'static str,
    ) -> io::Result<ModelPose> {
        let positions = self
            .skin(&matrices)?
            .into_iter()
            .map(|p| p.map(f32::to_bits))
            .collect();
        Ok(ModelPose {
            profile,
            arithmetic_profile,
            matrix_bits: matrices
                .iter()
                .map(|m| std::array::from_fn(|i| m[i / 4][i % 4].to_bits()))
                .collect(),
            position_bits: positions,
            runtime_verified: false,
        })
    }
    /// Each vertex's one bone and its coordinates in that bone's space, in
    /// assignment order, when every vertex follows a single bone (the case
    /// `skin` takes as a plain point transform, its w unused); `None` when
    /// any vertex has more than one influence.
    pub fn rigid(&self) -> Option<Vec<(u16, [f32; 3])>> {
        self.assignments()
            .map(|assignment| match assignment {
                [only] => {
                    let v = only.vertex_bits.map(f32::from_bits);
                    Some((u16::try_from(only.matrix).ok()?, [v[0], v[1], v[2]]))
                }
                _ => None,
            })
            .collect()
    }
    /// `pose_from_worlds`'s bone matrices, without skinning the vertices.
    pub fn matrices_from_worlds(&self, worlds: &[crate::motion_eval::World]) -> Vec<Matrix> {
        worlds
            .iter()
            .take(self.bones.len())
            .map(|w| w.matrix())
            .collect()
    }
    /// `sample_evaluated`'s bone matrices and evaluation, without skinning
    /// the vertices.
    pub fn evaluated_matrices(
        &self,
        motion: &crate::motion::InterpolatedMotion,
        frame: f32,
    ) -> io::Result<(Vec<Matrix>, crate::motion_eval::Evaluated)> {
        if let Some(raw) = &motion.raw {
            let (matrices, root_translation) = raw.sample(frame)?;
            return Ok((
                matrices,
                crate::motion_eval::Evaluated {
                    joints: Vec::new(),
                    root_translation,
                    stats: Default::default(),
                    chains: Vec::new(),
                },
            ));
        }
        let evaluated = crate::motion_eval::evaluate(&self.bones, motion, frame)?;
        let matrices = evaluated.joints[..self.bones.len()]
            .iter()
            .map(|w| w.matrix())
            .collect();
        Ok((matrices, evaluated))
    }
    /// Vertex positions skinned with caller-supplied model-space bone
    /// matrices (row-vector layout, one per bone), in assignment order.
    pub fn positions_with(&self, matrices: &[[[f32; 4]; 4]]) -> io::Result<Vec<[f32; 3]>> {
        self.skin(matrices)
    }
    /// Only the vertices of `pose_from_worlds`.
    pub fn positions_from_worlds(
        &self,
        worlds: &[crate::motion_eval::World],
    ) -> io::Result<Vec<[f32; 3]>> {
        let matrices: Vec<Matrix> = worlds
            .iter()
            .take(self.bones.len())
            .map(|w| w.matrix())
            .collect();
        self.skin(&matrices)
    }
    pub fn bind_pose(&self, profile: PoseProfile) -> io::Result<ModelPose> {
        self.pose(
            bind_matrices(&self.bones, profile)?,
            profile,
            "dotnet10_fma_order_std_sincos_candidate_v1",
        )
    }
    /// Explicit basic public FK profile. Scale, IK, root and events are not applied.
    pub fn sample_fk(
        &self,
        motion: &crate::motion::InterpolatedMotion,
        frame: u32,
    ) -> io::Result<ModelPose> {
        if let Some(raw) = &motion.raw {
            let (matrices, _) = raw.sample(frame as f32)?;
            return self.pose(matrices, PoseProfile::Modern, crate::raw_motion::PROFILE);
        }
        let locals = motion.sample_fk(&self.bones, frame)?;
        let mut rotations = Vec::new();
        let mut translations: Vec<[f32; 3]> = Vec::new();
        let mut matrices = Vec::new();
        for (i, (bone, local)) in self.bones.iter().zip(locals).enumerate() {
            let parent = bone.header_i32[1];
            if parent >= 0 && parent as usize >= i {
                return Err(invalid("motion parent must precede child"));
            }
            let (parent_rotation, parent_translation) = if parent < 0 {
                ([0., 0., 0., 1.], [0.; 3])
            } else {
                (rotations[parent as usize], translations[parent as usize])
            };
            let rotated = transform3(local.translation, &quaternion_matrix(parent_rotation));
            let absolute_translation = finite(std::array::from_fn(|axis| {
                parent_translation[axis] + rotated[axis]
            }))?;
            let mut local_rotation = [0., 0., 0., 1.];
            for axis in [2, 1, 0] {
                local_rotation =
                    quaternion_product(local_rotation, axis_quaternion(axis, local.rotation[axis]));
            }
            let absolute_rotation = finite(quaternion_product(parent_rotation, local_rotation))?;
            let matrix = multiply(
                &multiply(&IDENTITY, &quaternion_matrix(absolute_rotation)),
                &translation(absolute_translation),
            );
            for row in matrix {
                finite(row)?;
            }
            rotations.push(absolute_rotation);
            translations.push(absolute_translation);
            matrices.push(matrix);
        }
        self.pose(
            matrices,
            PoseProfile::Legacy,
            "openkh_basic_fk_dotnet10_fma_std_sincos_candidate_v1",
        )
    }
}
impl Skinning {
    /// Skins evaluated joints (one per model bone, e.g. a blend of two
    /// evaluations) the way `sample_evaluated` skins its own.
    pub fn pose_from_worlds(&self, worlds: &[crate::motion_eval::World]) -> io::Result<ModelPose> {
        let matrices = worlds
            .iter()
            .take(self.bones.len())
            .map(|w| w.matrix())
            .collect();
        self.pose(matrices, PoseProfile::Legacy, "motion_eval_blend_v1")
    }

    /// `pose_from_worlds` with the exe's head look-at (look-02 section 1):
    /// `look(origin)` receives the look bone's world origin and returns the
    /// world point to face and the blend weight.
    pub fn pose_from_worlds_look(
        &self,
        worlds: &[crate::motion_eval::World],
        bone: usize,
        look: impl FnOnce([f32; 3]) -> Option<([f32; 3], f32)>,
    ) -> io::Result<ModelPose> {
        let matrices = self.matrices_from_worlds_look(worlds, bone, look);
        self.pose_from_look_matrices(matrices)
    }

    /// The vertices of `matrices_from_worlds_look`'s matrices, skinned as
    /// `pose_from_worlds_look` skins them.
    pub fn pose_from_look_matrices(&self, matrices: Vec<Matrix>) -> io::Result<ModelPose> {
        self.pose(
            matrices,
            PoseProfile::Legacy,
            "motion_eval_ik_constraints_look_v1",
        )
    }

    /// `pose_from_worlds_look`'s bone matrices, without skinning the
    /// vertices.
    pub fn matrices_from_worlds_look(
        &self,
        worlds: &[crate::motion_eval::World],
        bone: usize,
        look: impl FnOnce([f32; 3]) -> Option<([f32; 3], f32)>,
    ) -> Vec<Matrix> {
        let mut matrices: Vec<Matrix> = worlds
            .iter()
            .take(self.bones.len())
            .map(|w| w.matrix())
            .collect();
        if bone < matrices.len() {
            let m = &matrices[bone];
            if let Some((point, weight)) = look([m[3][0], m[3][1], m[3][2]]) {
                let parents: Vec<i32> = self.bones.iter().map(|b| b.header_i32[1]).collect();
                apply_look(&mut matrices, &parents, bone, point, weight);
            }
        }
        matrices
    }

    /// Full motion evaluation (IK helpers, constraints, IK chains and
    /// expressions; see motion_eval). Returns the skinned pose and the
    /// evaluation, whose root translation drives root motion.
    pub fn sample_evaluated(
        &self,
        motion: &crate::motion::InterpolatedMotion,
        frame: f32,
    ) -> io::Result<(ModelPose, crate::motion_eval::Evaluated)> {
        self.sample_evaluated_with(motion, frame, |_, _| {})
    }

    /// `sample_evaluated` with `edit` given the evaluated model-space
    /// matrices and the bones' parents before skinning (the look branch).
    /// A MotionRAW sample is not edited: kn::MotionRAW (FUN_1401db040)
    /// ignores the look.
    pub fn sample_evaluated_with(
        &self,
        motion: &crate::motion::InterpolatedMotion,
        frame: f32,
        edit: impl FnOnce(&mut Vec<Matrix>, &[i32]),
    ) -> io::Result<(ModelPose, crate::motion_eval::Evaluated)> {
        let (mut matrices, evaluated) = self.evaluated_matrices(motion, frame)?;
        if motion.raw.is_none() {
            let parents: Vec<i32> = self.bones.iter().map(|b| b.header_i32[1]).collect();
            edit(&mut matrices, &parents);
        }
        // Raw matrices are already supplied in ModelPose. Local quaternion
        // joints/IK stats are absent, rather than approximate decompositions.
        let pose = if motion.raw.is_some() {
            self.pose(matrices, PoseProfile::Modern, crate::raw_motion::PROFILE)?
        } else {
            self.pose(
                matrices,
                PoseProfile::Legacy,
                "motion_eval_ik_constraints_v1",
            )?
        };
        Ok((pose, evaluated))
    }
}
fn sub3(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn len3(a: [f32; 3]) -> f32 {
    (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt()
}
fn norm3(a: [f32; 3]) -> [f32; 3] {
    let l = len3(a);
    if l > 1e-12 {
        [a[0] / l, a[1] / l, a[2] / l]
    } else {
        a
    }
}
fn cross3(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}
fn scale3(a: [f32; 3], s: f32) -> [f32; 3] {
    [a[0] * s, a[1] * s, a[2] * s]
}
/// General 4x4 inverse (Gauss-Jordan); `None` when singular.
fn inverse(m: &Matrix) -> Option<Matrix> {
    let mut a = *m;
    let mut r = IDENTITY;
    for c in 0..4 {
        let pivot = (c..4).max_by(|&i, &j| a[i][c].abs().total_cmp(&a[j][c].abs()))?;
        if a[pivot][c].abs() < 1e-12 {
            return None;
        }
        a.swap(c, pivot);
        r.swap(c, pivot);
        let d = 1. / a[c][c];
        for k in 0..4 {
            a[c][k] *= d;
            r[c][k] *= d;
        }
        for i in 0..4 {
            if i != c {
                let f = a[i][c];
                for k in 0..4 {
                    a[i][k] -= f * a[c][k];
                    r[i][k] -= f * r[c][k];
                }
            }
        }
    }
    Some(r)
}

/// The anb evaluator's look branch (look-02 section 1): the look bone's
/// local forward axis (row 1) turns toward `point` by `weight`, the basis
/// is re-orthonormalised keeping the bone origin, and the change carries
/// to the bone's whole subtree (row-vector matrices, world space).
pub fn apply_look(matrices: &mut [Matrix], parents: &[i32], bone: usize, point: [f32; 3], w: f32) {
    let parent = parents.get(bone).copied().unwrap_or(-1);
    let wp = if parent >= 0 {
        matrices[parent as usize]
    } else {
        IDENTITY
    };
    let Some(inv_wp) = inverse(&wp) else {
        return;
    };
    let l = multiply(&matrices[bone], &inv_wp);
    let t = [l[3][0], l[3][1], l[3][2]];
    let pp = transform3(point, &inv_wp);
    let aim = norm3(sub3(pp, t));
    turn_bone(matrices, parents, bone, aim, w);
}

/// FUN_1401d26a0: the parent frame levelled for an event look. When the
/// frame's X row is within about 49° of vertical (|X.y| >= 0.65), X becomes
/// exactly model up (or down), Z the side axis from X and the Y row, and Y
/// the heading flattened to horizontal; row lengths and the origin stay.
pub fn fix_frame(m: &Matrix) -> Matrix {
    let row = |i: usize| [m[i][0], m[i][1], m[i][2]];
    let (r0, r1, r2) = (row(0), row(1), row(2));
    let (l0, l1, l2) = (len3(r0), len3(r1), len3(r2));
    let n0 = norm3(r0);
    if n0[1] < 0.65 && n0[1] > -0.65 {
        return *m;
    }
    let x = if n0[1] < 0. {
        [0., -1., 0.]
    } else {
        [0., 1., 0.]
    };
    let z = norm3(cross3(x, norm3(r1)));
    let y = norm3(cross3(z, x));
    let [x, y, z] = [scale3(x, l0), scale3(y, l1), scale3(z, l2)];
    [
        [x[0], x[1], x[2], 0.],
        [y[0], y[1], y[2], 0.],
        [z[0], z[1], z[2], 0.],
        m[3],
    ]
}

/// The look branch's event path (mode 3, FUN_1401d3b80 / FUN_1401d60f0):
/// the look bone's local Y turns toward `dir` given in its parent's levelled
/// frame (`fix_frame`), `dir · F · inverse(parent)` (w = 0, not
/// normalised); for a root bone `dir` is taken in model space as it is.
/// `matrices` are model-space rows, as the evaluator gives them.
pub fn apply_look_direction(
    matrices: &mut [Matrix],
    parents: &[i32],
    bone: usize,
    dir: [f32; 3],
    w: f32,
) {
    if bone >= matrices.len() {
        return;
    }
    let parent = parents.get(bone).copied().unwrap_or(-1);
    let aim = if parent >= 0 && (parent as usize) < matrices.len() {
        let wp = matrices[parent as usize];
        let Some(inv_wp) = inverse(&wp) else {
            return;
        };
        let f = fix_frame(&wp);
        let v = transform4([dir[0], dir[1], dir[2], 0.], &f);
        let v = transform4(v, &inv_wp);
        [v[0], v[1], v[2]]
    } else {
        dir
    };
    turn_bone(matrices, parents, bone, aim, w);
}

/// The look branch's shared tail: the bone's local Y (row 1) lerps toward
/// `aim` (in the parent's frame) by `w`, the basis is rebuilt with three
/// cross products keeping the local X as the reference and the bone's
/// origin, and the change carries to the bone's subtree.
fn turn_bone(matrices: &mut [Matrix], parents: &[i32], bone: usize, aim: [f32; 3], w: f32) {
    let parent = parents.get(bone).copied().unwrap_or(-1);
    let wp = if parent >= 0 {
        matrices[parent as usize]
    } else {
        IDENTITY
    };
    let (Some(inv_wp), Some(inv_wb)) = (inverse(&wp), inverse(&matrices[bone])) else {
        return;
    };
    let wb = matrices[bone];
    let l = multiply(&wb, &inv_wp);
    let t = [l[3][0], l[3][1], l[3][2]];
    let row = |i: usize| [l[i][0], l[i][1], l[i][2]];
    let (lx, ly, lz) = (row(0), row(1), row(2));
    let (sx, sy, sz) = (len3(lx), len3(ly), len3(lz));
    if sx < 1e-6 || sy < 1e-6 || sz < 1e-6 {
        return;
    }
    let y = norm3([
        ly[0] / sy * (1. - w) + aim[0] * w,
        ly[1] / sy * (1. - w) + aim[1] * w,
        ly[2] / sy * (1. - w) + aim[2] * w,
    ]);
    let z = norm3(cross3(norm3(lx), y));
    let x = norm3(cross3(y, z));
    let z = norm3(cross3(x, y));
    let [x, y, z] = [scale3(x, sx), scale3(y, sy), scale3(z, sz)];
    let l2: Matrix = [
        [x[0], x[1], x[2], 0.],
        [y[0], y[1], y[2], 0.],
        [z[0], z[1], z[2], 0.],
        [t[0], t[1], t[2], 1.],
    ];
    let wb2 = multiply(&l2, &wp);
    let c = multiply(&inv_wb, &wb2);
    let mut subtree = vec![false; matrices.len()];
    subtree[bone] = true;
    for i in bone + 1..matrices.len() {
        let p = parents.get(i).copied().unwrap_or(-1);
        if p >= 0 && subtree[p as usize] {
            subtree[i] = true;
            matrices[i] = multiply(&matrices[i], &c);
        }
    }
    matrices[bone] = wb2;
}

#[cfg(test)]
mod look_tests {
    use super::*;

    fn at(x: f32, y: f32, z: f32) -> Matrix {
        let mut m = IDENTITY;
        m[3] = [x, y, z, 1.];
        m
    }

    #[test]
    fn weight_zero_changes_nothing_and_weight_one_aims_the_forward_axis() {
        let parents = [-1, 0, 1];
        let base = vec![at(0., 0., 0.), at(0., 10., 0.), at(0., 5., 0.)];
        let mut m = base.clone();
        apply_look(&mut m, &parents, 1, [0., 10., 100.], 0.);
        for (a, b) in m.iter().zip(&base) {
            for r in 0..4 {
                for c in 0..4 {
                    assert!((a[r][c] - b[r][c]).abs() < 1e-4);
                }
            }
        }
        let mut m = base.clone();
        apply_look(&mut m, &parents, 1, [0., 10., 100.], 1.);
        // Row 1 (forward) now points along +z; the bone origin stays.
        assert!((m[1][1][2] - 1.).abs() < 1e-4, "{:?}", m[1][1]);
        assert!(m[1][3][1] - 10. < 1e-4);
        // The child's origin was carried by the same rotation.
        assert!(m[2][3][0].abs() > 1e-3 || m[2][3][2].abs() > 1e-3);
    }

    /// A neck whose local X is model up and Y model forward, as the main
    /// cast's head bones' parents are.
    fn neck() -> Matrix {
        [
            [0., 1., 0., 0.],
            [0., 0., 1., 0.],
            [1., 0., 0., 0.],
            [0., 150., 0., 1.],
        ]
    }

    #[test]
    fn an_event_look_aims_in_the_levelled_neck_frame() {
        let parents = [-1, 0];
        let head = multiply(&at(0., 0., 0.), &neck());
        let base = vec![neck(), multiply(&at(0., 10., 0.), &head)];
        // yaw = pitch = 0: dir (0, 1, 0) is the neck's forward, model +z.
        let mut m = base.clone();
        apply_look_direction(&mut m, &parents, 1, [0., 1., 0.], 1.);
        assert!((m[1][1][2] - 1.).abs() < 1e-4, "{:?}", m[1][1]);
        // Pitch -60° looks up: (-sin -60°, cos -60°, 0) = 0.866 of the
        // neck's up (model +y) and 0.5 of its forward (model +z).
        let p = -60f32.to_radians();
        let mut m = base.clone();
        apply_look_direction(&mut m, &parents, 1, [-p.sin(), p.cos(), 0.], 1.);
        assert!((m[1][1][1] - 0.866_025).abs() < 1e-4, "{:?}", m[1][1]);
        assert!((m[1][1][2] - 0.5).abs() < 1e-4, "{:?}", m[1][1]);
        // The bone's origin stays.
        assert_eq!(m[1][3], base[1][3]);
    }

    #[test]
    fn fix_levels_a_tilted_neck_and_keeps_row_lengths() {
        let t = 0.3f32;
        let mut n = neck();
        // Tilt the neck forward by t about the side axis.
        n[0] = [0., t.cos(), t.sin(), 0.];
        n[1] = [0., -t.sin(), t.cos(), 0.];
        n[0] = n[0].map(|v| v * 2.);
        let f = fix_frame(&n);
        assert!((f[0][1] - 2.).abs() < 1e-5);
        assert!((f[1][2] - 1.).abs() < 1e-5 && f[1][1].abs() < 1e-5);
        assert_eq!(f[3], n[3]);
        // A neck lying flat is left as it is.
        let flat = IDENTITY;
        assert_eq!(fix_frame(&flat), flat);
    }
}

pub fn read_pose(bytes: &[u8], profile: PoseProfile) -> io::Result<ModelPose> {
    Skinning::read(bytes)?.bind_pose(profile)
}

#[cfg(test)]
mod tests;

//! GPU skinning (#37) for models whose every vertex follows one bone. A part
//! mesh holds each vertex in its bone's space with that bone as its one
//! joint, and the bones' matrices reach the GPU as Bevy's skin joints: the
//! vertex shader does what `Skinning::skin` does on the CPU for such a
//! vertex, one point transform.
//!
//! The joints are entities with no parent and an unchanged `Transform`, so
//! propagation leaves them alone; their `GlobalTransform` is written here
//! after propagation as `root * bone`, whole, so no bone matrix is taken
//! apart into scale, rotation and translation.
use bevy::{
    camera::visibility::NoFrustumCulling,
    ecs::{lifecycle::HookContext, world::DeferredWorld},
    math::Affine3A,
    mesh::{
        Indices, VertexAttributeValues,
        skinning::{SkinnedMesh, SkinnedMeshInverseBindposes},
    },
    prelude::*,
};

/// On a model's root: each bone's matrix in the root's space (glam column
/// layout, the row-vector matrix's rows as columns) and the joints that
/// carry them, spawned here with the first skinned part.
#[derive(Component)]
#[component(on_discard = release_joints)]
pub struct SkinPose {
    joints: Vec<Entity>,
    pub matrices: Vec<Mat4>,
    /// The caller's pose revision these matrices hold.
    pub revision: u64,
}

impl SkinPose {
    pub fn new(matrices: Vec<Mat4>) -> Self {
        SkinPose {
            joints: Vec::new(),
            matrices,
            revision: 0,
        }
    }
}

/// A part mesh skinned by its root's `SkinPose` (the root entity).
#[derive(Component)]
pub struct SkinnedPart(pub Entity);

/// One bone of a `SkinPose`.
#[derive(Component)]
pub struct Joint;

/// The joints leave with their model, or with the pose a new one replaces.
fn release_joints(mut world: DeferredWorld, context: HookContext) {
    let joints = world
        .get::<SkinPose>(context.entity)
        .map(|pose| pose.joints.clone())
        .unwrap_or_default();
    let mut commands = world.commands();
    for joint in joints {
        commands.entity(joint).try_despawn();
    }
}

/// Gives new skinned parts their skin: the root's joints (spawned with its
/// first part, one per bone) and identity inverse binds, as the vertices are
/// already in their bones' space. A skinned part's bounds are not its
/// vertices', so it is never culled.
fn attach(
    mut commands: Commands,
    parts: Query<(Entity, &SkinnedPart), Added<SkinnedPart>>,
    mut roots: Query<&mut SkinPose>,
    mut binds: ResMut<Assets<SkinnedMeshInverseBindposes>>,
    mut shared: Local<Vec<(usize, Handle<SkinnedMeshInverseBindposes>)>>,
) {
    for (part, root) in &parts {
        let Ok(mut pose) = roots.get_mut(root.0) else {
            continue;
        };
        if pose.joints.len() != pose.matrices.len() {
            let count = pose.matrices.len();
            pose.joints = (0..count)
                .map(|_| commands.spawn((Joint, Transform::default())).id())
                .collect();
        }
        let count = pose.joints.len();
        let handle = match shared.iter().find(|(n, _)| *n == count) {
            Some((_, h)) => h.clone(),
            None => {
                let h = binds.add(vec![Mat4::IDENTITY; count]);
                shared.push((count, h.clone()));
                h
            }
        };
        commands.entity(part).try_insert((
            SkinnedMesh {
                inverse_bindposes: handle,
                joints: pose.joints.clone(),
            },
            NoFrustumCulling,
        ));
    }
}

/// `room::part_mesh` for a skinned part: each corner's model vertex given as
/// (bone, coordinates in that bone's space).
pub fn part_mesh(
    corners: &[u32],
    rigid: &[(u16, [f32; 3])],
    uvs: Vec<[f32; 2]>,
    colors: Vec<[f32; 4]>,
) -> Mesh {
    let positions = corners.iter().map(|&v| rigid[v as usize].1).collect();
    let mut mesh = crate::room::part_mesh(corners, positions, uvs, colors);
    let count = mesh.count_vertices();
    let mut bones = vec![[0u16; 4]; count];
    if let Some(Indices::U32(indices)) = mesh.indices() {
        for (&index, &vertex) in indices.iter().zip(corners) {
            bones[index as usize][0] = rigid[vertex as usize].0;
        }
    }
    mesh.insert_attribute(
        Mesh::ATTRIBUTE_JOINT_INDEX,
        VertexAttributeValues::Uint16x4(bones),
    );
    mesh.insert_attribute(
        Mesh::ATTRIBUTE_JOINT_WEIGHT,
        vec![[1f32, 0., 0., 0.]; count],
    );
    mesh
}

/// The posed model-space centre of a skinned part's bounds, as the CPU
/// path's mesh would have it (for the transparent sort).
pub fn posed_centre(corners: &[u32], rigid: &[(u16, [f32; 3])], matrices: &[Mat4]) -> Vec3 {
    let mut min = Vec3::splat(f32::INFINITY);
    let mut max = Vec3::splat(f32::NEG_INFINITY);
    for &v in corners {
        let (bone, p) = rigid[v as usize];
        let Some(m) = matrices.get(bone as usize) else {
            continue;
        };
        let p = m.transform_point3(Vec3::from_array(p));
        min = min.min(p);
        max = max.max(p);
    }
    if min.x <= max.x {
        (min + max) / 2.
    } else {
        Vec3::ZERO
    }
}

/// Writes each joint's world matrix from its root and bone.
fn place_joints(
    roots: Query<(Ref<GlobalTransform>, Ref<SkinPose>)>,
    mut joints: Query<&mut GlobalTransform, (With<Joint>, Without<SkinPose>)>,
) {
    for (root, pose) in &roots {
        if !root.is_changed() && !pose.is_changed() {
            continue;
        }
        let root = root.affine();
        for (&joint, m) in pose.joints.iter().zip(&pose.matrices) {
            if let Ok(mut world) = joints.get_mut(joint) {
                world.set_if_neq(GlobalTransform::from(root * Affine3A::from_mat4(*m)));
            }
        }
    }
}

/// Whether models are skinned on the GPU: on unless `KH2RW_CPU_SKIN` is set
/// (the CPU path, for comparison runs).
pub fn enabled() -> bool {
    std::env::var_os("KH2RW_CPU_SKIN").is_none()
}

pub struct SkinPlugin;

impl Plugin for SkinPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            PostUpdate,
            (attach, place_joints.after(TransformSystems::Propagate)).chain(),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_skinned_part_names_each_vertex_bone() {
        // Two triangles sharing an edge; vertex 3 follows bone 2.
        let rigid = [
            (0, [0., 0., 0.]),
            (1, [1., 0., 0.]),
            (1, [0., 1., 0.]),
            (2, [1., 1., 0.]),
        ];
        let corners = [0, 1, 2, 1, 3, 2];
        let mesh = part_mesh(&corners, &rigid, vec![[0.; 2]; 6], vec![[1.; 4]; 6]);
        let Some(VertexAttributeValues::Uint16x4(bones)) =
            mesh.attribute(Mesh::ATTRIBUTE_JOINT_INDEX)
        else {
            panic!("joint indices absent");
        };
        assert_eq!(bones.len(), 4);
        assert_eq!(
            bones.iter().map(|b| b[0]).collect::<Vec<_>>(),
            vec![0, 1, 1, 2]
        );
    }

    #[test]
    fn the_posed_centre_follows_the_bones() {
        let rigid = [(0, [0., 0., 0.]), (1, [0., 0., 0.])];
        let matrices = [
            Mat4::IDENTITY,
            Mat4::from_translation(Vec3::new(4., 2., 0.)),
        ];
        assert_eq!(
            posed_centre(&[0, 1], &rigid, &matrices),
            Vec3::new(2., 1., 0.)
        );
    }
}

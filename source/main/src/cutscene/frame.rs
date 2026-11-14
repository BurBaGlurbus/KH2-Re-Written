//! The event player's scene frame, the field's: the exe's y-down world
//! turned half a turn about x, `scene = (x, -y, -z)`, drawn without a mirror.
//!
//! - The map's vertices are already in the scene frame (the field's room
//!   renderer draws them as stored).
//! - An event object's position is the script's, written straight into the
//!   object (SeqActorPosition FUN_1402d0bd0 -> FUN_1403b6100, +0x670), in
//!   the y-down world the map collision also uses.
//! - The camera's keys are negated in y and z into that world
//!   (FUN_1402d3d40), so in the scene they are the keys as stored.
//! - The object's matrix (FUN_1403ccb90) goes to the model through
//!   FUN_1401a5180, which negates its y and z rows.
use bevy::prelude::*;

/// A point of the exe's y-down world (script positions, map collision) in
/// the scene.
pub fn scene_point(p: [f32; 3]) -> Vec3 {
    Vec3::new(p[0], -p[1], -p[2])
}

/// The scene rotation of an event object turned by a SeqActorPosition's
/// degrees. A yaw alone (FUN_1403b6560) stores the facing (sin a, 0, cos a)
/// (FUN_1403b7470), whose matrix rows are (f x up, -f x (f x up), -f)
/// (FUN_1403ccb90); a full turn (FUN_1403b65f0) stores the angles
/// (x, y + 180, -z) for FUN_1401aae60. Through the row negation both come
/// to the scene as rot_z(z) rot_y(-(y + 180)) rot_x(x).
pub fn scene_rotation(degrees: [f32; 3]) -> Quat {
    Quat::from_rotation_z(degrees[2].to_radians())
        * Quat::from_rotation_y(-(degrees[1] + 180.).to_radians())
        * Quat::from_rotation_x(degrees[0].to_radians())
}

/// An event object's root in the scene: its y-down position, its turn and
/// its scale (applied in model space, FUN_1401aa7d0 on the matrix rows).
pub fn actor_transform(position: [f32; 3], degrees: [f32; 3], scale: Vec3) -> Transform {
    Transform {
        translation: scene_point(position),
        rotation: scene_rotation(degrees),
        scale,
    }
}

/// The event camera in the scene from its keys' eye, target and roll.
/// The roll keeps the sense the event player drew before this frame
/// (whose picture was mirrored); FUN_1401aadc0's own sense is not traced.
pub fn camera(eye: [f32; 3], target: [f32; 3], roll_degrees: f32) -> Transform {
    let mut transform = Transform::from_translation(Vec3::from_array(eye))
        .looking_at(Vec3::from_array(target), Vec3::Y);
    transform.rotate_local_z(-roll_degrees.to_radians());
    transform
}

/// The scene matrix in the exe's y-down world (the effect VM's game space).
pub fn to_world(m: Mat4) -> Mat4 {
    let flip = Mat4::from_diagonal(Vec4::new(1., -1., -1., 1.));
    flip * m * flip
}

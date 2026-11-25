//! What the effect players share: the field's (`test_room::drive_fx`,
//! `test_room::spell_fx`), the cutscenes' (`cutscene::fx`) and the world
//! map's (`world_map::effects`). Each was written with its own copy of these.

use ::effect::math::Mat;
use bevy::math::{Mat4, Vec3, Vec4};

/// The exe's draw order key (FUN_1402c2720 / FUN_1402c27a0, as the event
/// presenter ranks them): odd layers behind everything, even layers in
/// front, 0 by depth.
pub fn layer_rank(layer: u8) -> i8 {
    match layer {
        0 => 0,
        v if v % 2 == 1 => -((v as i8 + 1) / 2),
        v => (v / 2) as i8,
    }
}

/// A scene matrix in the effects' y-down game space (scene = (x, -y, -z)).
pub fn scene_to_effect(m: Mat4) -> Mat {
    let flip = Mat4::from_diagonal(Vec4::new(1., -1., -1., 1.));
    (flip * m * flip).to_cols_array_2d()
}

/// The matrix's axes without their scale.
pub fn unit_axes(m: &Mat) -> Mat {
    let mut out = *m;
    for axis in out.iter_mut().take(3) {
        let v = Vec3::new(axis[0], axis[1], axis[2]).normalize_or_zero();
        *axis = [v.x, v.y, v.z, axis[3]];
    }
    out
}

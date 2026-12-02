//! The room's camera planes and sky scale, set by FUN_140157bb0 at map load
//! and read by FUN_14019dc50 when the projection is built: the near plane is
//! the camera's own unless the room's floor is greater (Twilight Town 4,
//! tt04 / tt05 / tt14 8), the far plane 4,000,000 unless the room sets a
//! nearer one, and the sky models (flag 0x20) are scaled about the origin by
//! the room's `DAT_14071c6cc` (FUN_1401a1610, FUN_1401a0d10; tt14 0.01).
use super::room_area::AreaRes;
use super::room_state::CameraOnly;
use bevy::prelude::*;

/// A map chunk of a sky model (SK0 / SK1), scaled by the room's sky scale.
#[derive(Component)]
pub struct SkyChunk;

/// Keeps the scene camera's planes and the sky chunks' scale on the current
/// room's values. Outside a field area (the test arenas) nothing changes.
pub fn apply(
    area: Option<Res<AreaRes>>,
    mut camera: Query<&mut Projection, CameraOnly>,
    mut skies: Query<&mut Transform, With<SkyChunk>>,
) {
    let Some(area) = area else {
        return;
    };
    let (world, place) = (area.current.world, area.current.area);
    let near = crate::area::near_plane(world, place);
    let far = crate::area::far_plane(world, place);
    for mut projection in &mut camera {
        if let Projection::Perspective(p) = projection.as_mut()
            && (p.near != near || p.far != far)
        {
            p.near = near;
            p.far = far;
        }
    }
    let scale = Vec3::splat(crate::area::sky_scale(world, place));
    for mut t in &mut skies {
        if t.scale != scale {
            t.scale = scale;
        }
    }
}

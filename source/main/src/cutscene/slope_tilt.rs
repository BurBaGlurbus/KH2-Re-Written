//! The slope tilt of an event object with a second and third map body (the
//! Pride Lands lions), as the PC executable (Steam build 15194255) builds
//! the object's matrix.
//!
//! - FUN_1403ccb90: when the object meets the map (FUN_1403ba940: a body,
//!   SeqBgcol 0x0C on, no parent), has a second body entry (+0x798) and is
//!   in the ground action, FUN_1403cd220 replaces the matrix's turn.
//! - FUN_1403b3200 keeps the second and third object-collision entries of
//!   kind 0 or 4 (FUN_1403c9bc0(collision, 0x11)) in +0x798 / +0x7a0.
//! - FUN_1403cd220: for each, FUN_1403c9c00 the entry's point through its
//!   bone's world matrix (FUN_1403b50f0; 0x4000 is the object's own matrix
//!   at its position), its y raised by the entry's height offset (+0xe); the
//!   point needs the bones posed once (+0x9b8 bit 10, set by FUN_1403bfab0
//!   after every pose and never cleared). FUN_1403f3dd0 drops it onto the map
//!   along the segment from its height above to its height below
//!   (FUN_14040c2b0 → FUN_140171350, class (+0x740 >> 3) & 15), else keeps
//!   it.
//! - The forward is the second's floor point minus the third's, normalised;
//!   the rows are those of a facing (FUN_1403ccb90's own): forward × up,
//!   then the row the negation turns into forward × (forward × up), and
//!   −forward; FUN_1401a5180 negates rows 1 and 2 for the model. So the model
//!   faces along the line between the two floor points, pitched and rolled
//!   with the slope, whatever the script's turn was. The scale stays
//!   (FUN_1401aa7d0) and so does the position.
//!
//! The exe reads the bones' world matrices of the last pose (with the last
//! tilt); the event player poses the bones first and places them with the
//! object's untilted turn [I: the difference is the tilt's own cosine]. A
//! bone number with bit 15 (remapped through +0xa88) leaves the object
//! untilted [U].
use bevy::prelude::*;
use data::object_collision::Entry;

/// The second and third entries of kind 0 or 4, for an object made on the
/// event class (types 7, 0x16 and 0x18 are not, `collide::event_body`).
pub fn entries(collision: &[Entry], object_type: u8) -> Option<[Entry; 2]> {
    if matches!(object_type, 7 | 0x16 | 0x18) {
        return None;
    }
    let mut bodies = collision.iter().filter(|e| e.kind == 0 || e.kind == 4);
    bodies.next()?;
    Some([*bodies.next()?, *bodies.next()?])
}

/// FUN_1403c9c00's point of `entry` in the y-down world: through its
/// bone's matrix (model space, as posed) and the object's scene placement,
/// raised by the entry's height offset. `bone` gives a bone's model matrix;
/// `root` is the motion's root in model space, where the object itself
/// stands (`root_motion`).
pub fn point(
    entry: &Entry,
    placement: &Transform,
    root: Vec3,
    bone: impl Fn(usize) -> Option<Mat4>,
) -> Option<[f32; 3]> {
    let local = Vec3::new(
        f32::from(entry.position[0]),
        f32::from(entry.position[1]),
        f32::from(entry.position[2]),
    );
    let flags = entry.bone as u16;
    let scene = if flags & 0x4000 != 0 {
        // FUN_1403b50f0 0x4000: the object's own matrix (+0x40) at its
        // position. That is the matrix before FUN_1401a5180 negates rows 1
        // and 2 for the model, so its local y and z run opposite to the
        // model's: an entry at z −30 sits 30 in front.
        placement
            .to_matrix()
            .transform_point3(root + Vec3::new(local.x, -local.y, -local.z))
    } else if flags & 0x8000 != 0 {
        return None;
    } else {
        let m = bone(usize::from(flags))?;
        placement
            .to_matrix()
            .transform_point3(m.transform_point3(local))
    };
    // y-down world; the height offset is subtracted there (raised).
    Some([
        scene.x,
        -scene.y - f32::from(entry.position_height),
        -scene.z,
    ])
}

/// FUN_1403f3dd0(point, out, 0, height): the floor met on the segment from
/// `height` above the point to `height` below it, else the point.
pub fn floor(
    point: [f32; 3],
    height: f32,
    segment: impl Fn([f32; 3], [f32; 3]) -> Option<[f32; 3]>,
) -> [f32; 3] {
    let above = [point[0], point[1] - height, point[2]];
    let below = [point[0], point[1] + height, point[2]];
    segment(above, below).unwrap_or(point)
}

/// The scene turn of a model whose facing is `forward` (y-down world),
/// built as FUN_1403cd220 / FUN_1403ccb90 build the rows and FUN_1401a5180
/// negates them: model +x → norm(f × up), +y → f × that, +z → f. None for
/// a forward of no length or straight up or down.
pub fn rotation(forward: Vec3) -> Option<Quat> {
    let f = forward.try_normalize()?;
    let x = f.cross(Vec3::Y).try_normalize()?;
    let y = f.cross(x);
    let flip = |v: Vec3| Vec3::new(v.x, -v.y, -v.z);
    Some(Quat::from_mat3(&Mat3::from_cols(flip(x), flip(y), flip(f))).normalize())
}

/// The tilted turn from the second and third entries' floor points.
pub fn tilt(
    entries: &[Entry; 2],
    placement: &Transform,
    root: Vec3,
    bone: impl Fn(usize) -> Option<Mat4>,
    segment: impl Fn([f32; 3], [f32; 3]) -> Option<[f32; 3]>,
) -> Option<Quat> {
    let mut floors = [[0.; 3]; 2];
    for (k, e) in entries.iter().enumerate() {
        let p = point(e, placement, root, &bone)?;
        floors[k] = floor(p, f32::from(e.height), &segment);
    }
    rotation(Vec3::from_array(floors[0]) - Vec3::from_array(floors[1]))
}

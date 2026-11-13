//! The attack ray against the objects' own meshes as well as the map
//! (FUN_140171090), translated from the executable (Steam build 15194255).
//!
//! FUN_140163fc0 first walks the list of object meshes (DAT_140abccc0):
//! every mesh that is switched on (+0x10 bit 1 clear) and whose matrix is
//! not collapsed (FUN_140173ef0: each of its first three rows has a squared
//! length of at least 0.01) is tried with the polygon filter cleared
//! (FUN_1401745c0(W, 0, 0, 0, 0)); a hit shortens the segment to its point
//! and names the mesh. The map (DAT_140abd448) is tried last on what is left
//! of the segment; when it crosses it, it wins and the collider is 0. The
//! hit's normal and surface then come from the polygon of whichever mesh it
//! names (FUN_1403d1960 for an attack volume, FUN_14040c3c0 / FUN_14040c380
//! for a script's map hit record, both through FUN_140173500 /
//! FUN_140173300 on a mesh's own matrix).
use super::*;

/// FUN_140173ef0's least squared row length (DAT_1406239d8).
const COLLAPSED: f32 = 0.01;

/// FUN_140173ef0: the mesh's matrix has a row too short to test against.
fn collapsed(world: &collision::World) -> bool {
    let m = world.matrix();
    (0..3).any(|r| {
        let row = &m[r * 4..r * 4 + 3];
        row.iter().map(|v| v * v).sum::<f32>() < COLLAPSED
    })
}

/// A mesh's token in a hit: its owner's collider id and its index (+1, so
/// that no mesh is 0, the map).
fn token(id: u32, mesh: usize) -> u32 {
    (id << 8) | (mesh as u32 + 1)
}

impl MapWorld {
    /// FUN_140171090 in scene coordinates for collision `class`: the hit
    /// (point in scene coordinates; normal in the engine's frame, as
    /// [`MapWorld::attack_hit`] gives it) and the mesh it names (0 for the
    /// map).
    pub fn attack_line(
        &self,
        from: [f32; 3],
        to: [f32; 3],
        class: u32,
    ) -> Option<(collision::AttackHit, u32)> {
        let start = engine(from);
        let mut end = engine(to);
        let mut hit = None;
        {
            let list = self.colliders.lock().expect("colliders");
            for c in list.iter() {
                for (i, m) in c.meshes.iter().enumerate() {
                    if m.off || collapsed(&m.world) {
                        continue;
                    }
                    if let Some(h) = m.world.attack_ray_class(start, end, class) {
                        end = h.point;
                        hit = Some((h, token(c.id, i)));
                    }
                }
            }
        }
        if let Some(h) = self.world.attack_ray_class(start, end, class) {
            hit = Some((h, 0));
        }
        hit.map(|(h, t)| {
            (
                collision::AttackHit {
                    point: engine(h.point),
                    ..h
                },
                t,
            )
        })
    }

    /// The mesh a hit's token names, as it is placed now.
    fn with_token<R>(&self, token: u32, f: impl FnOnce(&collision::World) -> R) -> Option<R> {
        let (id, mesh) = (token >> 8, (token & 0xff).checked_sub(1)? as usize);
        let list = self.colliders.lock().expect("colliders");
        let c = list.iter().find(|c| c.id == id)?;
        Some(f(&c.meshes.get(mesh)?.world))
    }

    /// FUN_140173500 on a mesh's polygon: its unit normal through the mesh's
    /// matrix, in scene coordinates.
    pub fn collider_normal(&self, token: u32, poly: u16) -> Option<[f32; 3]> {
        self.with_token(token, |w| w.polygon_normal(poly).map(engine))
            .flatten()
    }

    /// FUN_140173300 on a mesh's polygon: its surface nibble.
    pub fn collider_surface(&self, token: u32, poly: u16) -> Option<u32> {
        self.with_token(token, |w| w.polygon_surface(poly))
            .flatten()
    }
}

#[cfg(test)]
mod tests;

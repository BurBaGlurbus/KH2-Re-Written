//! The area's crowds (see `enemy::crowd`): one sprite pool per crowd objentry,
//! its members placed when the area is read (on the loading thread, so a
//! crowd costs the field no frame), stepped each tick and drawn as the
//! points of the crowd object's own effect (the PAX in `obj/<name>.mdlx`, its
//! program 203 sprite groups, the draw FUN_1404d7ed0 that the prizes and Trinity
//! Limit's shots use).
use bevy::prelude::*;
use data::object_effect::Dpd;
use enemy::crowd::{self, Floor, Member};
use std::sync::Arc;

/// One crowd objentry's pool (FUN_14041f660 / FUN_14041f7c0).
pub struct Crowd {
    pub object: u32,
    pub sub: u8,
    /// The effect whose sprite groups draw the members.
    pub dpd: Option<Arc<Dpd>>,
    pub sprites: Option<Arc<::effect::prize::Prize>>,
    pub members: Vec<Member>,
    /// M_EX760: each group's spawn (DAT_142af8410 + 0x20 g), engine frame.
    pub groups: Vec<[f32; 3]>,
    /// M_EX660: the eight sway offsets (DAT_140754eb0).
    pub sway: crowd::Sway,
    /// Spawns whose members did not fit the pool.
    pub refused: u32,
    /// The time the placement took (the loading thread's, not a frame's).
    pub placed_micros: u64,
}

impl Crowd {
    pub fn new(object: u32, sub: u8, dpd: Option<Arc<Dpd>>) -> Self {
        let sprites = dpd
            .as_deref()
            .and_then(::effect::prize::Prize::new)
            .map(Arc::new);
        Crowd {
            object,
            sub,
            dpd,
            sprites,
            members: Vec::new(),
            groups: Vec::new(),
            sway: crowd::Sway::default(),
            refused: 0,
            placed_micros: 0,
        }
    }

    fn capacity(&self) -> usize {
        if self.sub == crowd::SUB_M_EX760 {
            crowd::POOL_M_EX760
        } else {
            crowd::POOL_M_EX660
        }
    }

    /// FUN_140425990 / FUN_140427570 for one spawn (engine frame).
    pub fn add_spawn(&mut self, rng: &mut enemy::world::Lcg, at: [f32; 3], floor: &impl Floor) {
        let started = std::time::Instant::now();
        let made = if self.sub == crowd::SUB_M_EX760 {
            let group = self.groups.len() as u8;
            self.groups.push(at);
            crowd::place_m_ex760(rng, at, group, floor)
        } else {
            crowd::place_m_ex660(rng, at, floor)
        };
        // The pool's allocator gives no record once its count is used up.
        let room = self.capacity().saturating_sub(self.members.len());
        self.refused += made.len().saturating_sub(room) as u32;
        self.members.extend(made.into_iter().take(room));
        self.placed_micros += started.elapsed().as_micros() as u64;
    }

    /// FUN_140425ed0 / FUN_140427d30 and each member's callback for a tick:
    /// `eye` and `forward` are the camera (engine frame), `sora` Sora's place.
    pub fn tick(&mut self, eye: Vec3, forward: Vec3, sora: [f32; 3]) {
        if self.sub == crowd::SUB_M_EX760 {
            let reach = crowd::groups_in_reach(&self.groups, sora);
            let camera_to_sora = (Vec3::from_array(sora) - eye).length();
            for m in &mut self.members {
                if !reach.get(m.group as usize).copied().unwrap_or(false) {
                    continue;
                }
                let d = Vec2::new(sora[0] - m.position[0], sora[2] - m.position[2]);
                // [Not built] under 700 the member chases or becomes an enemy.
                if d.length() >= 700. {
                    let view = view_of(eye, forward, m.position);
                    crowd::m_ex760_far(m, view, camera_to_sora);
                }
            }
        } else {
            self.sway.tick();
            for m in &mut self.members {
                let ahead = (Vec3::from_array(m.base) - eye).dot(forward);
                crowd::m_ex660_step(m, &self.sway, ahead, sora);
            }
        }
    }
}

/// A point in the camera's frame: x and y across, z ahead.
fn view_of(eye: Vec3, forward: Vec3, p: [f32; 3]) -> [f32; 3] {
    let d = Vec3::from_array(p) - eye;
    let right = forward.cross(Vec3::Y).normalize_or_zero();
    let up = right.cross(forward).normalize_or_zero();
    [d.dot(right), d.dot(up), d.dot(forward)]
}

/// The map's floor for the crowds' placement (FUN_14040c2b0's segment).
pub struct MapFloor<'a>(pub &'a collision::World);

impl Floor for MapFloor<'_> {
    fn floor(&self, from: [f32; 3], to: [f32; 3], mask: u32) -> Option<[f32; 3]> {
        self.0.segment(from, to, mask).map(|(p, _)| p)
    }
}

/// The effect DPD of a crowd object: the type-18 entry of its own model
/// archive (`obj/<name>.mdlx`; a crowd object has no `.a.us`).
pub fn crowd_dpd(
    library: &mut data::path_lookup::Library,
    object: &data::objentry::ObjectEntry,
) -> Option<Arc<Dpd>> {
    let name = String::from_utf8_lossy(&object.model_name).into_owned();
    let pax = data::object_effect::read_file_pax(library, &format!("obj/{name}.mdlx"))?;
    pax.dpds.first().cloned()
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Flat;
    impl Floor for Flat {
        fn floor(&self, from: [f32; 3], _: [f32; 3], _: u32) -> Option<[f32; 3]> {
            Some([from[0], 0., from[2]])
        }
    }

    #[test]
    fn a_pool_takes_no_more_members_than_its_records() {
        let mut c = Crowd::new(1367, crowd::SUB_M_EX660, None);
        let mut rng = enemy::world::Lcg(5);
        for _ in 0..31 {
            c.add_spawn(&mut rng, [0., 0., 0.], &Flat);
        }
        assert_eq!(c.members.len(), crowd::POOL_M_EX660);
        assert_eq!(c.refused, 31 * 49 - 1500);
    }

    #[test]
    fn the_view_frame_puts_ahead_on_z() {
        let v = view_of(Vec3::ZERO, Vec3::Z, [0., 0., 500.]);
        assert!((v[2] - 500.).abs() < 1e-3 && v[0].abs() < 1e-3);
    }
}

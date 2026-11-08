//! The area's crowds (see `enemy::crowd`): one sprite pool per crowd objentry,
//! its members placed when the area is read (on the loading thread, so a
//! crowd costs the field no frame), stepped each tick and drawn as the
//! points of the crowd object's own effect (the PAX in `obj/<name>.mdlx`, its
//! program 203 sprite groups, the draw FUN_1404d7ed0 that the prizes and Trinity
//! Limit's shots use).
use data::object_effect::Dpd;
use enemy::crowd::{self, Counts, Floor, Group, Host, Member, Sora, State, View};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

/// The real enemies each crowd objentry of the loaded area makes, for the
/// enemy read-ahead (`enemy_prepare`), so none is read as it appears.
static ENEMIES: Mutex<Option<HashMap<u32, Vec<u32>>>> = Mutex::new(None);

/// The real enemies `object`'s crowd makes, if it is a crowd of the area.
pub fn enemies_of(object: u32) -> Vec<u32> {
    ENEMIES
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .as_ref()
        .and_then(|m| m.get(&object).cloned())
        .unwrap_or_default()
}

/// One crowd objentry's pool (FUN_14041f660 / FUN_14041f7c0).
pub struct Crowd {
    pub object: u32,
    pub sub: u8,
    /// The effect whose sprite groups draw the members.
    pub dpd: Option<Arc<Dpd>>,
    pub sprites: Option<Arc<::effect::prize::Prize>>,
    pub members: Vec<Member>,
    /// M_EX760: each spawn's group (DAT_142af8410 + 0x20 g), engine frame.
    pub groups: Vec<Group>,
    /// The class's globals.
    pub counts: Counts,
    /// M_EX660: the eight sway offsets (DAT_140754eb0).
    pub sway: crowd::Sway,
    /// The engine generator (DAT_140783ca0) for the crowd's draws.
    pub rng: enemy::world::Lcg,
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
            counts: Counts::default(),
            sway: crowd::Sway::default(),
            rng: enemy::world::Lcg::default(),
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

    /// The real enemies the crowd's members turn into.
    pub fn enemies(&self) -> Vec<u32> {
        if self.sub == crowd::SUB_M_EX760 {
            vec![crowd::M_EX760_KIND.enemy, crowd::M_EX760_RARE.enemy]
        } else {
            vec![crowd::M_EX660_KIND.enemy]
        }
    }

    /// FUN_140425990 / FUN_140427570 for one spawn (engine frame) and its
    /// init (FUN_140425370 / FUN_140426620: argument 1 is the made enemies'
    /// argument; for M_EX660 an argument 2 of 100 starts the charge).
    pub fn add_spawn(
        &mut self,
        rng: &mut enemy::world::Lcg,
        at: [f32; 3],
        args: [i32; 2],
        floor: &impl Floor,
    ) {
        let started = std::time::Instant::now();
        let made = if self.sub == crowd::SUB_M_EX760 {
            let group = self.groups.len() as u8;
            crowd::place_m_ex760(rng, at, group, floor)
        } else {
            if args[1] == 100 {
                self.counts.charge = true;
            }
            crowd::place_m_ex660(rng, at, floor)
        };
        if args[0] != 0 {
            self.counts.arg1 = args[0];
        }
        // The pool's allocator gives no record once its count is used up.
        let room = self.capacity().saturating_sub(self.members.len());
        let taken = made.len().min(room);
        self.refused += (made.len() - taken) as u32;
        if self.sub == crowd::SUB_M_EX760 {
            let mut g = Group::new(at);
            g.members = taken as i32;
            self.groups.push(g);
        }
        self.counts.members += taken as i32;
        self.members.extend(made.into_iter().take(room));
        ENEMIES
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .get_or_insert_with(HashMap::new)
            .insert(self.object, self.enemies());
        self.placed_micros += started.elapsed().as_micros() as u64;
    }

    /// FUN_140425ed0 / FUN_140427d30 and each member's callback for a tick.
    pub fn tick(&mut self, host: &mut impl Host, view: &View, sora: &Sora) {
        // The records whose callback ended are freed (FUN_140411b90).
        self.members.retain(|m| m.state != State::Gone);
        if self.sub == crowd::SUB_M_EX760 {
            crowd::m_ex760_tick(host, &mut self.groups, &mut self.counts, view, sora);
            for m in &mut self.members {
                crowd::m_ex760_step(
                    host,
                    m,
                    &mut self.groups,
                    &mut self.counts,
                    view,
                    sora,
                    &mut self.rng,
                );
            }
        } else {
            self.sway.tick();
            self.counts.near.clear();
            for (k, m) in self.members.iter_mut().enumerate() {
                crowd::m_ex660_member(m, k, &self.sway, view, sora.at, &mut self.counts);
            }
            crowd::m_ex660_spawn(host, &self.counts, view, sora.at, &mut self.rng);
        }
    }

    /// Message 0x4b: one of the crowd's enemies fell (FUN_140425200 /
    /// FUN_140426600).
    pub fn fallen(&mut self, host: &mut impl Host, sora: [f32; 3]) {
        if self.sub == crowd::SUB_M_EX760 {
            self.counts.killed += 1;
        } else {
            crowd::m_ex660_fallen(host, &mut self.members, &mut self.counts, sora);
        }
    }
}

/// Forgets the last area's crowds (a new area's load starts this).
pub fn forget() {
    *ENEMIES.lock().unwrap_or_else(|e| e.into_inner()) = None;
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
            c.add_spawn(&mut rng, [0., 0., 0.], [0, 0], &Flat);
        }
        assert_eq!(c.members.len(), crowd::POOL_M_EX660);
        assert_eq!(c.refused, 31 * 49 - 1500);
        assert_eq!(c.counts.members, 1500);
        assert_eq!(enemies_of(1367), vec![crowd::M_EX660_KIND.enemy]);
    }

    #[test]
    fn an_m_ex760_spawn_makes_a_group_of_its_members() {
        let mut c = Crowd::new(1366, crowd::SUB_M_EX760, None);
        let mut rng = enemy::world::Lcg(5);
        c.add_spawn(&mut rng, [0., 0., 0.], [0, 0], &Flat);
        assert_eq!(c.groups.len(), 1);
        assert_eq!(c.groups[0].members, c.members.len() as i32);
        assert_eq!(c.counts.members, c.members.len() as i32);
    }

    #[test]
    fn argument_2_of_100_starts_the_charge() {
        let mut c = Crowd::new(1367, crowd::SUB_M_EX660, None);
        let mut rng = enemy::world::Lcg(5);
        c.add_spawn(&mut rng, [0., 0., 0.], [3, 100], &Flat);
        assert!(c.counts.charge);
        assert_eq!(c.counts.arg1, 3);
    }
}

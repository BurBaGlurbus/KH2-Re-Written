//! The area's units as the enemy scripts see them: each spawn point's walk
//! paths, and the unit each placed object came from.
//!
//! The executable keeps one unit (0x58 bytes, DAT_142ae8130, DAT_142ae9738
//! of them) per spawn point of a registered set (FUN_1403a4e80); an object
//! made from a point keeps its unit at +0x9e8 (FUN_1403b3080). The route
//! traps read a unit's walk paths through it: by id (FUN_1403ff460: the
//! path's u16 at +0, or the first path for an id below zero) or by group
//! (FUN_1403ff4a0: its byte +5), and a unit by the point's id (FUN_1403fe2d0:
//! the header's u16 at +2). The area-wide searches (FUN_1403a5160,
//! FUN_1403a51c0) ask each unit of DAT_142a10018 in turn. [U] That list's
//! writer is not traced; it is taken to hold every unit, in order.

use enemy::route::{PathKey, WalkPath};
use std::collections::HashMap;
use std::sync::{Arc, RwLock};

/// One unit: its spawn point's id and walk paths (point +0x40, their count
/// at header +8).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Unit {
    pub id: u16,
    pub paths: Vec<WalkPath>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct AreaUnits {
    pub units: Vec<Unit>,
    /// The unit an object with this spawn serial came from.
    pub of_serial: HashMap<u16, u32>,
}

/// A walk path as the route builder reads it: the id (+0), the flags (+4)
/// and the group (+5) of its 8-byte header, and the points as stored.
pub fn walk_path(raw: &data::ard::WalkPath) -> WalkPath {
    WalkPath {
        id: u16::from_le_bytes([raw.header[0], raw.header[1]]),
        flags: raw.header[4],
        group: raw.header[5],
        points: raw.points.clone(),
    }
}

impl AreaUnits {
    /// The units of an area's registered spawn points, in their order.
    pub fn of_area(objects: &[::area::SpawnObject]) -> Self {
        let mut of_serial = HashMap::new();
        let units = objects
            .iter()
            .enumerate()
            .map(|(k, o)| {
                for e in &o.point.entities {
                    if e.serial != 0 {
                        of_serial.entry(e.serial).or_insert(k as u32);
                    }
                }
                Unit {
                    id: o.point.id,
                    paths: o.point.walk_paths.iter().map(walk_path).collect(),
                }
            })
            .collect();
        Self { units, of_serial }
    }

    /// FUN_1403ff460 / FUN_1403ff4a0 on one unit.
    fn find(unit: &Unit, key: PathKey) -> Option<&WalkPath> {
        match key {
            // The id test is inside the walk: a unit with no paths answers
            // nothing even for "the first".
            PathKey::Id(id) => unit
                .paths
                .iter()
                .find(|p| id < 0 || u32::from(p.id) == id as u32),
            PathKey::Group(group) => unit.paths.iter().find(|p| p.group == group),
        }
    }

    /// The walk path of `unit`, or of the first unit of the area that has
    /// one for `None`.
    pub fn path(&self, unit: Option<u32>, key: PathKey) -> Option<WalkPath> {
        match unit {
            Some(u) => Self::find(self.units.get(u as usize)?, key).cloned(),
            None => self.units.iter().find_map(|u| Self::find(u, key)).cloned(),
        }
    }

    /// FUN_1403fe2d0: the unit whose point id is `id`.
    pub fn unit_of_point(&self, id: u32) -> Option<u32> {
        self.units
            .iter()
            .position(|u| u32::from(u.id) == id)
            .map(|k| k as u32)
    }
}

/// Bit 3 of each unit's word (FUN_1403ff000 sets it while Sora stands in
/// one of the point's zones), in the units' order, as the area's last tick
/// left it.
fn zone_hits() -> &'static RwLock<Vec<bool>> {
    static HITS: RwLock<Vec<bool>> = RwLock::new(Vec::new());
    &HITS
}

/// After the area's tick: each unit's zone-hit bit.
pub fn set_zone_hits(objects: &[::area::SpawnObject]) {
    if let Ok(mut h) = zone_hits().write() {
        h.clear();
        h.extend(objects.iter().map(|o| o.flags & 8 != 0));
    }
}

/// Unit `unit`'s zone-hit bit, `None` before the area's first tick.
pub fn zone_hit(unit: u32) -> Option<bool> {
    zone_hits().read().ok()?.get(unit as usize).copied()
}

fn store() -> &'static RwLock<Option<Arc<AreaUnits>>> {
    static STORE: RwLock<Option<Arc<AreaUnits>>> = RwLock::new(None);
    &STORE
}

/// The units of the area the room placed last (set as its spawns are
/// placed, `None` outside an area).
pub fn current() -> Option<Arc<AreaUnits>> {
    store().read().ok()?.clone()
}

pub fn set_current(units: Option<AreaUnits>) {
    if let Ok(mut s) = store().write() {
        *s = units.map(Arc::new);
    }
    // The last room's bits until the new area's first tick.
    if let Ok(mut h) = zone_hits().write() {
        h.clear();
    }
}

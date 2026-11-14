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
}

#[cfg(test)]
mod tests {
    use super::*;

    fn path(id: u16, group: u8, x: f32) -> WalkPath {
        WalkPath {
            id,
            flags: 0,
            group,
            points: vec![[x, 0., 0.], [x + 1., 0., 0.]],
        }
    }

    fn units() -> AreaUnits {
        AreaUnits {
            units: vec![
                Unit {
                    id: 7,
                    paths: vec![],
                },
                Unit {
                    id: 9,
                    paths: vec![path(3, 1, 10.), path(5, 2, 20.)],
                },
                Unit {
                    id: 11,
                    paths: vec![path(5, 4, 30.)],
                },
            ],
            of_serial: HashMap::from([(0x70, 1)]),
        }
    }

    #[test]
    fn a_units_paths_are_found_by_id_group_or_first() {
        let u = units();
        assert_eq!(u.path(Some(1), PathKey::Id(5)).unwrap().points[0][0], 20.);
        assert_eq!(u.path(Some(1), PathKey::Id(-1)).unwrap().points[0][0], 10.);
        assert_eq!(u.path(Some(1), PathKey::Group(1)).unwrap().id, 3);
        assert_eq!(u.path(Some(1), PathKey::Id(4)), None);
        // A unit with no paths has no "first" either.
        assert_eq!(u.path(Some(0), PathKey::Id(-1)), None);
        assert_eq!(u.path(Some(3), PathKey::Id(-1)), None);
    }

    #[test]
    fn the_area_search_takes_the_first_unit_that_answers() {
        let u = units();
        assert_eq!(u.path(None, PathKey::Id(5)).unwrap().points[0][0], 20.);
        assert_eq!(u.path(None, PathKey::Group(4)).unwrap().points[0][0], 30.);
        assert_eq!(u.path(None, PathKey::Group(9)), None);
    }

    #[test]
    fn units_are_found_by_their_points_id() {
        let u = units();
        assert_eq!(u.unit_of_point(11), Some(2));
        assert_eq!(u.unit_of_point(8), None);
        assert_eq!(u.of_serial.get(&0x70), Some(&1));
    }

    #[test]
    fn a_raw_header_gives_id_flags_and_group() {
        let raw = data::ard::WalkPath {
            header: [0x34, 0x12, 2, 0, 3, 6, 0, 0],
            points: vec![[1., 2., 3.], [4., 5., 6.]],
        };
        let p = walk_path(&raw);
        assert_eq!((p.id, p.flags, p.group), (0x1234, 3, 6));
        assert_eq!(p.points, raw.points);
    }
}

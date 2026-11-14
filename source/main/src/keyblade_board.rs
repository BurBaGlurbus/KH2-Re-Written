//! The skateboard is Sora's equipped Keyblade. The model follows the game's
//! own chain from the equipped item to its weapon object: the item record's
//! +4 is the weapon's position in a WENT set of 03system (counting the set's
//! size word as 0), the set is the one Sora's
//! object entry names by its neo-moveset index, and the set entry is the
//! weapon's object id, whose model name is `obj/<name>.mdlx` (layouts per
//! OpenKH's 03system and 00objentry documentation; checked on the install by
//! the Kingdom Key resolving to the room's own weapon model).
use bevy::prelude::*;
use data::{item_table, objentry::ObjectEntry, weapon_entry};
use std::collections::HashMap;

/// The ground below the board frame (scene units): Skate 3's deck frame
/// rides 8.7 units above the floor (measured on the test room's floor).
const GROUND: f32 = -8.7;
/// Clearance kept between the board's lowest point and the ground.
const CLEARANCE: f32 = 0.5;

/// Board length in scene units (test-room choice: 1.15 m, about the
/// Kingdom Key's own 116-unit length; the owner found 1.4 m a little big).
const BOARD_LENGTH: f32 = 115.;

/// Item category of a Keyblade.
const KEYBLADE: u8 = 2;

/// Keyblade item id -> its weapon object's model name.
#[derive(Default)]
pub struct Keyblades {
    by_item: HashMap<u16, String>,
    /// Model name -> its object entry's motion set name.
    animations: HashMap<String, String>,
}

impl Keyblades {
    /// Reads 03system's WENT and ITEM entries (`went`, `items`) for the
    /// player object `player` among `objects`.
    pub fn read(
        went: &[u8],
        items: &[u8],
        objects: &[ObjectEntry],
        player: &str,
    ) -> Result<Self, Box<dyn std::error::Error>> {
        let player = objects
            .iter()
            .find(|o| o.model_name == player.as_bytes())
            .ok_or("player object entry absent")?;
        let set = weapon_entry::set(went, player.neo_moveset as usize)?;
        let mut by_item = HashMap::new();
        for item in item_table::read(items)?
            .iter()
            .filter(|i| i.kind == KEYBLADE)
        {
            // The id counts words from the set's start, the size word being
            // 0 (on the install the Kingdom Key then resolves to W_EX010,
            // the room's own weapon model).
            let Some(object_id) = weapon_entry::object_id(&set, item.amount) else {
                continue;
            };
            if let Some(o) = objects.iter().find(|o| o.object_id == object_id) {
                by_item.insert(item.id, String::from_utf8_lossy(&o.model_name).into_owned());
            }
        }
        let animations = by_item
            .values()
            .filter_map(|name| {
                let o = objects.iter().find(|o| o.model_name == name.as_bytes())?;
                (!o.animation_name.is_empty()).then(|| {
                    (
                        name.clone(),
                        String::from_utf8_lossy(&o.animation_name).into_owned(),
                    )
                })
            })
            .collect();
        Ok(Self {
            by_item,
            animations,
        })
    }

    /// The motion set named by the object entry of model `model`.
    pub fn animation(&self, model: &str) -> Option<&str> {
        self.animations.get(model).map(String::as_str)
    }

    /// The model name of the Keyblade item `item`.
    pub fn model(&self, item: u16) -> Option<&str> {
        self.by_item.get(&item).map(String::as_str)
    }
}

/// The principal axes of `points` (largest spread first), by power
/// iteration on their covariance.
fn principal_axes(points: &[Vec3]) -> [Vec3; 3] {
    let n = points.len().max(1) as f32;
    let mean = points.iter().copied().sum::<Vec3>() / n;
    let mut c = Mat3::ZERO;
    for &p in points {
        let d = p - mean;
        c += Mat3::from_cols(d * d.x, d * d.y, d * d.z);
    }
    let dominant = |m: Mat3, seed: Vec3| {
        let mut v = seed;
        for _ in 0..64 {
            let next = m * v;
            if next.length_squared() < 1e-20 {
                break;
            }
            v = next.normalize();
        }
        v
    };
    let first = dominant(c, Vec3::new(0.577, 0.577, 0.577));
    // Deflate, then take the strongest direction left, kept orthogonal.
    let spread = (c * first).dot(first);
    let rest = c - Mat3::from_cols(first * first.x, first * first.y, first * first.z) * spread;
    let second = dominant(rest, first.any_orthonormal_vector());
    let second = (second - first * second.dot(first)).normalize_or(first.any_orthonormal_vector());
    [first, second, first.cross(second)]
}

/// The Keyblade laid flat as a deck, from its pose `points` in its grip
/// joint's space: its long (principal) axis along the board with the key
/// end (the end farthest from the grip) forward, its next axis across it,
/// scaled to `BOARD_LENGTH`, and its top over the middle of the board
/// (where the feet stand) at the deck's top, so the feet rest on it. Where
/// the Keyblade then reaches below the ground (a guard, the keychain), the
/// board is raised clear and the returned lift says how far the rider must
/// rise with it.
pub fn deck_transform(points: &[Vec3]) -> (Transform, f32) {
    if points.is_empty() {
        return (Transform::IDENTITY, 0.);
    }
    let [mut along, across, _] = principal_axes(points);
    // The key end: the point farthest from the grip lies on the forward side.
    let tip = points
        .iter()
        .copied()
        .max_by(|a, b| a.length_squared().total_cmp(&b.length_squared()))
        .unwrap_or(Vec3::ZERO);
    if tip.dot(along) < 0. {
        along = -along;
    }
    // Columns: where the board's X (across), Y (up) and Z (along) come from.
    let up = along.cross(across);
    let rotation = Quat::from_mat3(&Mat3::from_cols(across, up, along).transpose());
    let local: Vec<Vec3> = points.iter().map(|&p| rotation * p).collect();
    let (low, high) = local.iter().fold(
        (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)),
        |(l, h), &p| (l.min(p), h.max(p)),
    );
    let long = high.z - low.z;
    let scale = if long > 0. { BOARD_LENGTH / long } else { 1. };
    let centre = (low + high) / 2.;
    // The board's top across its middle 60 %.
    let half = long * 0.3;
    let top = local
        .iter()
        .filter(|p| (p.z - centre.z).abs() <= half)
        .map(|p| p.y)
        .fold(f32::MIN, f32::max);
    let top = if top.is_finite() { top } else { centre.y };
    let lowest = (low.y - top) * scale + crate::skate::DECK_TOP;
    let lift = (GROUND + CLEARANCE - lowest).max(0.);
    let transform = Transform {
        translation: Vec3::new(-centre.x, -top, -centre.z) * scale
            + Vec3::Y * (crate::skate::DECK_TOP + lift),
        rotation,
        scale: Vec3::splat(scale),
    };
    (transform, lift)
}

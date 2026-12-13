//! OBJENTRY: every 00objentry record by its type, labelled from OpenKH's
//! object list (`data/src/openkh_objects.tsv`, Apache-2.0), and spawned in
//! front of Sora through the enemy gallery, as the original debug menu's
//! object spawner placed them.
use super::super::enemy_catalog::{self, Category};
use super::super::enemy_gallery::{EnemyGallery, MAX_ACTORS};
use bevy::prelude::*;
use data::objentry::ObjectEntry;
use data::path_lookup::Library;
use data::probe_source::ProbeSource;
use std::sync::OnceLock;

/// The objentry type byte's names, after OpenKH's Objentry.cs.
pub const TYPES: [&str; 25] = [
    "PLAYER",
    "FRIEND",
    "NPC",
    "BOSS",
    "ZAKO",
    "WEAPON",
    "E_WEAPON",
    "SP",
    "F_OBJ",
    "BTLNPC",
    "TREASURE",
    "SUBMENU",
    "L_BOSS",
    "G_OBJ",
    "MEMO",
    "RTN",
    "MINIGAME",
    "WORLDMAP",
    "PRIZEBOX",
    "SUMMON",
    "SHOP",
    "L_ZAKO",
    "MASSEFFECT",
    "E_OBJ",
    "JIGSAW",
];

/// The page for every type at once.
pub const ALL: u8 = 255;

/// How many objects one spawn places.
pub const COUNTS: [u8; 7] = [1, 3, 5, 10, 20, 30, 50];

/// Each type's plain name, in `TYPES`' order (OpenKH's names stay in
/// `TYPES` and show as the row's detail).
pub const TYPE_NAMES: [&str; 25] = [
    "Player bodies",
    "Party bodies",
    "Townspeople",
    "Bosses",
    "Enemies",
    "Weapons",
    "Enemy weapons",
    "Special objects",
    "Field objects",
    "Battle townspeople",
    "Treasure chests",
    "Menu models",
    "Large bosses",
    "Gimmicks",
    "Notes",
    "Reaction objects",
    "Minigame objects",
    "World map",
    "Prize boxes",
    "Summons",
    "Shops",
    "Large enemies",
    "Crowd effects",
    "Effect objects",
    "Puzzle pieces",
];

pub fn type_name(t: u8) -> &'static str {
    match t {
        ALL => "All Objects",
        t => TYPE_NAMES
            .get(usize::from(t))
            .copied()
            .unwrap_or("Other objects"),
    }
}

/// OpenKH's name for a type (`ZAKO`, `F_OBJ`), shown small.
pub fn type_code(t: u8) -> &'static str {
    TYPES.get(usize::from(t)).copied().unwrap_or("")
}

/// The install's objentry records, read the first time OBJENTRY opens.
pub fn records(source: &ProbeSource) -> &'static [ObjectEntry] {
    static RECORDS: OnceLock<Vec<ObjectEntry>> = OnceLock::new();
    RECORDS.get_or_init(|| {
        Library::open(source)
            .ok()
            .and_then(|mut l| l.read("00objentry.bin").ok())
            .and_then(|b| data::objentry::read(&b).ok())
            .unwrap_or_default()
    })
}

/// A record's model name.
pub fn model(record: &ObjectEntry) -> String {
    String::from_utf8_lossy(&record.model_name).into_owned()
}

/// A record's label: OpenKH's description of the record (its own row, so
/// `_RTN` / `_BTL` variants keep theirs), else of its model, else the model.
pub fn label(record: &ObjectEntry) -> String {
    let model = model(record);
    match crate::dev_names::object_entry_label(record.object_id, &model) {
        Some(label) => label,
        None if model.is_empty() => format!("Object {}", record.object_id),
        None => model,
    }
}

/// The gallery entry of record `record`, added the first time.
pub fn entry_index(gallery: &mut EnemyGallery, record: &ObjectEntry) -> Result<usize, String> {
    if let Some(i) = gallery
        .catalog
        .entries
        .iter()
        .position(|e| e.object_id == record.object_id && !e.model_name.is_empty())
    {
        return Ok(i);
    }
    let mut entry =
        enemy_catalog::plain_entry(&gallery.source, record).map_err(|e| e.to_string())?;
    entry.category = Category::Object;
    entry.name = label(record);
    gallery.catalog.entries.push(entry);
    Ok(gallery.catalog.entries.len() - 1)
}

/// Queues `count` of gallery entry `entry` in a ring in front of Sora,
/// facing him; as many as the gallery still has room for.
pub fn spawn(gallery: &mut EnemyGallery, entry: usize, count: u8, from: Vec3, yaw: f32) -> usize {
    let room = MAX_ACTORS.saturating_sub(gallery.actors.len());
    let n = usize::from(count).min(room);
    let centre = from + Quat::from_rotation_y(yaw) * Vec3::new(0., 0., 350.);
    let radius = if n <= 1 {
        0.
    } else {
        60. * n as f32 / std::f32::consts::PI
    };
    for k in 0..n {
        let angle = k as f32 / n.max(1) as f32 * std::f32::consts::TAU;
        let at = centre + Vec3::new(angle.sin() * radius, 0., angle.cos() * radius);
        gallery.queue_summon(entry, at, yaw + std::f32::consts::PI);
    }
    n
}

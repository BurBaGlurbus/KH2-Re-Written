//! Bounded package inspection/decoding. Originals stay in memory; the probe can
//! write derived font previews only to guarded private destinations.
//! Layout reference: OpenKH Hed.cs, commit 7a3b945c538d32c6a285128c98aefba093f52ceb.

use serde::Serialize;
use std::{collections::HashSet, io};

pub mod ard;
pub mod area_script_write;
pub mod bar;
pub mod battle_tables;
pub mod bdscript;
pub mod bdscript_write;
pub mod bytes;
pub mod clip_import;
pub mod command_table;
pub mod creations;
pub mod ctd;
pub mod debug_names;
pub mod enemy_actions;
pub mod enemy_pattern;
pub mod event_script;
pub mod event_script_write;
pub mod event_viewer;
pub mod font;
pub mod font_cell;
pub mod game_lists;
pub mod gummi_stage;
pub mod gummi_table;
pub mod hd_asset_scan;
pub mod hd_image;
pub mod image_structure;
pub mod imgd_write;
pub mod inspection;
pub mod item_table;
pub mod journal_table;
pub mod l2d;
pub mod l2d_play;
pub mod limit_file;
pub mod made_story;
pub mod map_write;
pub mod member_table;
pub mod menu_font;
pub mod menu_layout;
pub mod message;
pub mod message_text;
pub mod message_write;
pub mod mission_write;
pub mod mixdata;
pub mod mod_files;
pub mod mod_format;
pub mod model_geometry;
pub mod model_inspection;
pub mod model_inspection_textures;
pub mod model_packets;
pub mod model_pose;
pub mod model_shadow;
pub mod model_skeleton;
pub mod model_texture;
pub mod model_texture_animation;
pub mod model_texture_pixels;
pub mod model_texture_play;
pub mod model_texture_routing;
pub mod motion;
pub mod motion_eval;
pub mod motion_mix;
pub mod motion_trigger;
pub mod movie_cipher;
pub mod name_hash;
pub mod object_collision;
pub mod object_collision_meshes;
pub mod object_effect;
pub mod objentry;
pub mod ogg;
pub mod openkh_names;
pub mod original_payload;
pub mod party_records;
pub mod path_lookup;
pub mod pause_definition;
pub mod probe_source;
pub mod ptya;
pub mod raw_motion;
pub mod replacement_payload;
pub mod report_hash;
pub mod retarget;
pub mod room_collision;
pub mod room_geometry;
pub mod scd;
pub mod shop_table;
pub mod sklt;
pub mod sound_file;
pub mod sprite_sequence;
pub mod table_rows;
pub mod texture_footer;
pub mod tim2;
pub mod unencrypted_payload;
pub mod vif;
pub mod vpu;
pub mod weapon_entry;
pub mod world_map;
pub mod worlds;
pub mod yaml_subset;
pub mod zip_archive;

pub const RECORD_SIZE: usize = 32;
pub const MAX_INDEX_BYTES: usize = 32 * 1024 * 1024;

#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
pub struct HedEntry {
    pub name_hash: [u8; 16],
    pub package_offset: u64,
    pub stored_length: u32,
    pub original_length: u32,
}

#[derive(Debug, Serialize)]
pub struct IndexInventory {
    pub record_count: usize,
    pub duplicate_name_hashes: usize,
    pub unaligned_offsets: usize,
    pub overlapping_ranges: usize,
    pub name_resolution: String,
    pub entries: Vec<HedEntry>,
    /// Each name digest's first ordinal, made on the first lookup
    /// (`first_ordinal`) and shared by every reader of this index.
    #[serde(skip)]
    first_ordinals: FirstOrdinals,
}

/// The digest -> first ordinal map of an index (`IndexInventory::first_ordinal`).
#[derive(Default)]
struct FirstOrdinals(std::sync::OnceLock<std::collections::HashMap<[u8; 16], usize>>);

impl std::fmt::Debug for FirstOrdinals {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("FirstOrdinals")
    }
}

impl IndexInventory {
    /// The first record with name digest `hash`, as a scan from the start
    /// finds it: the map of digests to first ordinals is built on the first
    /// call (an area's open looks up about 1,200 names) and kept.
    pub fn first_ordinal(&self, hash: &[u8; 16]) -> Option<usize> {
        self.first_ordinals
            .0
            .get_or_init(|| {
                let mut map = std::collections::HashMap::with_capacity(self.entries.len());
                for (ordinal, e) in self.entries.iter().enumerate() {
                    map.entry(e.name_hash).or_insert(ordinal);
                }
                map
            })
            .get(hash)
            .copied()
    }
}

#[derive(Debug, Serialize, PartialEq, Eq)]
pub struct AssetHeader {
    pub decompressed_length: u32,
    pub remastered_asset_count: u32,
    pub compression_tag: i32,
    pub creation_date: i32,
}

/// Inspect the public package header structure; payloads remain untouched.
pub fn read_asset_header(bytes: &[u8; 16], stored_length: u32) -> io::Result<AssetHeader> {
    let decompressed = i32::from_le_bytes(bytes[0..4].try_into().unwrap());
    let count = i32::from_le_bytes(bytes[4..8].try_into().unwrap());
    let compression = i32::from_le_bytes(bytes[8..12].try_into().unwrap());
    let date = i32::from_le_bytes(bytes[12..16].try_into().unwrap());
    if decompressed < 0 || count < 0 || compression < -2 {
        return Err(invalid("invalid signed package header field"));
    }
    let table_end = 16u64 + count as u64 * 48;
    let original_stored = if compression >= 0 {
        compression as u64
    } else {
        decompressed as u64
    };
    if table_end + original_stored > stored_length as u64 {
        return Err(invalid(
            "package header/table/original payload exceed indexed range",
        ));
    }
    Ok(AssetHeader {
        decompressed_length: decompressed as u32,
        remastered_asset_count: count as u32,
        compression_tag: compression,
        creation_date: date,
    })
}

fn invalid(message: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message)
}

pub fn read_hed(bytes: &[u8], package_length: u64) -> io::Result<IndexInventory> {
    if bytes.is_empty() || bytes.len() > MAX_INDEX_BYTES || !bytes.len().is_multiple_of(RECORD_SIZE)
    {
        return Err(invalid(
            "HED must contain complete 32-byte records within the 32 MiB inspection limit",
        ));
    }
    let mut entries = Vec::with_capacity(bytes.len() / RECORD_SIZE);
    let mut seen = HashSet::new();
    let mut duplicates = 0;
    let mut unaligned = 0;
    for record in bytes.as_chunks::<RECORD_SIZE>().0 {
        let name_hash = record[..16].try_into().unwrap();
        let offset = i64::from_le_bytes(record[16..24].try_into().unwrap());
        let stored = i32::from_le_bytes(record[24..28].try_into().unwrap());
        let original = i32::from_le_bytes(record[28..32].try_into().unwrap());
        if offset < 0 || stored < 0 || original < 0 {
            return Err(invalid("negative HED offset or length"));
        }
        let offset = offset as u64;
        if offset
            .checked_add(stored as u64)
            .is_none_or(|end| end > package_length)
        {
            return Err(invalid("HED range exceeds the paired package"));
        }
        if !seen.insert(name_hash) {
            duplicates += 1;
        }
        if !offset.is_multiple_of(16) {
            unaligned += 1;
        }
        entries.push(HedEntry {
            name_hash,
            package_offset: offset,
            stored_length: stored as u32,
            original_length: original as u32,
        });
    }
    let mut ranges: Vec<_> = entries
        .iter()
        .filter(|e| e.stored_length != 0)
        .map(|e| (e.package_offset, e.package_offset + e.stored_length as u64))
        .collect();
    ranges.sort_unstable();
    let mut max_end = 0;
    let mut overlaps = 0;
    for (start, end) in ranges {
        if start < max_end {
            overlaps += 1;
        }
        max_end = max_end.max(end);
    }
    Ok(IndexInventory {
        record_count: entries.len(),
        duplicate_name_hashes: duplicates,
        unaligned_offsets: unaligned,
        overlapping_ranges: overlaps,
        name_resolution: "all name hashes retained as unknown; no filename dictionary applied"
            .into(),
        entries,
        first_ordinals: FirstOrdinals::default(),
    })
}

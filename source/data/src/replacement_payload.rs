//! Bounded replacement payloads, located by pinned OpenKH sequential alignment.
//! Declared offsets remain opaque; this is a compatibility sample, not a name map.
use crate::{
    HedEntry,
    original_payload::{MAX_ORIGINAL_BYTES, decode_payload},
    read_asset_header,
};
use serde::Serialize;
use std::io::{self, Read, Seek, SeekFrom};

#[derive(Debug, Clone, Serialize)]
pub struct ReplacementMetadata {
    pub ordinal: u32,
    pub name_bytes: [u8; 32],
    pub declared_offset: i32,
    pub original_asset_offset: i32,
    pub declared_decompressed_length: u32,
    pub compression_tag: i32,
    pub package_offset: u64,
    pub padded_stored_length: u64,
    pub compressed_bytes_consumed: Option<u64>,
    pub uncompressed_padding_retained: bool,
}

pub struct ReplacementSample {
    pub metadata: ReplacementMetadata,
    pub bytes: Vec<u8>,
}

pub fn read_first_replacements<R: Read + Seek>(
    reader: &mut R,
    entry: &HedEntry,
) -> io::Result<Vec<ReplacementSample>> {
    read_replacements(reader, entry, None)
}

/// Read every declared replacement, or reject the container before returning a
/// partial list. Limits apply to count and cumulative padded/output allocation.
/// The exe reads a file's pictures without a count of its own: a menu, a
/// world map object archive or a Gummi file holds more than 64 (title.2ld
/// 84, npack/worldobj.bar 131, gumiblock/tex.bar 132), and a list over the
/// old 64 / 128 MiB bound used to lose the file's whole HD set, so every
/// file takes the map bounds.
pub fn read_all_replacements<R: Read + Seek>(
    reader: &mut R,
    entry: &HedEntry,
) -> io::Result<Vec<ReplacementSample>> {
    read_replacements(reader, entry, Some(Limits::MAP))
}

/// `read_all_replacements` for a field map, whose textures and effects carry
/// more remaster images than a model (hundreds, not 64) under larger, still
/// finite bounds.
pub fn read_map_replacements<R: Read + Seek>(
    reader: &mut R,
    entry: &HedEntry,
) -> io::Result<Vec<ReplacementSample>> {
    read_replacements(reader, entry, Some(Limits::MAP))
}

/// The installed remaster picture of `entry` named `name` (as its record
/// names it, any letter case), read alone: the others are passed over
/// unread. None when the file has no picture of that name. No mod's
/// picture stands in for it.
pub fn read_named_replacement<R: Read + Seek>(
    reader: &mut R,
    entry: &HedEntry,
    name: &str,
) -> io::Result<Option<Vec<u8>>> {
    Ok(
        read_replacements_of(reader, entry, Some(Limits::MAP), Some(name))?
            .pop()
            .map(|sample| sample.bytes),
    )
}

/// The most a mod's changed file may hold when it is read again to place its
/// pictures.
const MOD_FILE_LIMIT: u32 = 512 << 20;

/// Count and cumulative allocation bounds of a complete read.
#[derive(Clone, Copy)]
struct Limits {
    count: u32,
    bytes: u64,
}

impl Limits {
    const INSPECTION: Self = Self {
        count: 64,
        bytes: 128 * 1024 * 1024,
    };
    const MAP: Self = Self {
        count: 1024,
        bytes: 1024 * 1024 * 1024,
    };
}

fn read_replacements<R: Read + Seek>(
    reader: &mut R,
    entry: &HedEntry,
    all: Option<Limits>,
) -> io::Result<Vec<ReplacementSample>> {
    read_replacements_of(reader, entry, all, None)
}

/// [Test aid] `KH2RW_TEST_NO_HD=1`: maps, models and effects are read as if
/// they had no remaster pictures, so their original textures are drawn. (The
/// menus and the HUD have no original to fall back to.) Decoding the
/// pictures is a large part of each load, and a long unattended run
/// (`KH2RW_STORY_SPEED`) loads a thousand parts nobody looks at.
pub fn without_pictures() -> bool {
    static WITHOUT: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *WITHOUT.get_or_init(|| std::env::var_os("KH2RW_TEST_NO_HD").is_some_and(|v| v == "1"))
}

/// `read_replacements`; with `only`, the one installed picture of that name.
fn read_replacements_of<R: Read + Seek>(
    reader: &mut R,
    entry: &HedEntry,
    all: Option<Limits>,
    only: Option<&str>,
) -> io::Result<Vec<ReplacementSample>> {
    let limits = all.unwrap_or(Limits::INSPECTION);
    let invalid = |message| io::Error::new(io::ErrorKind::InvalidData, message);
    // A file a mod adds has the mod's pictures alone, placed as a mod tool
    // places them; the game has none by that name.
    if crate::mod_files::is_added(&entry.name_hash) {
        if only.is_some() {
            return Ok(Vec::new());
        }
        let file = crate::mod_files::added(&entry.name_hash, MOD_FILE_LIMIT);
        return Ok(crate::mod_files::patched_pictures(
            &entry.name_hash,
            file.as_deref(),
            Vec::new(),
            crate::mod_files::PICTURE_LIMIT,
        ));
    }
    let package_end = reader.seek(SeekFrom::End(0))?;
    let indexed_end = entry
        .package_offset
        .checked_add(entry.stored_length as u64)
        .filter(|end| *end <= package_end)
        .ok_or_else(|| invalid("replacement indexed range exceeds package"))?;
    if entry.stored_length < 16 {
        return Err(invalid("replacement missing original header"));
    }
    reader.seek(SeekFrom::Start(entry.package_offset))?;
    let mut seed = [0; 16];
    reader.read_exact(&mut seed)?;
    let header = read_asset_header(&seed, entry.stored_length)?;
    if all.is_some() && header.remastered_asset_count > limits.count {
        return Err(invalid("replacement count exceeds the entry limit"));
    }
    let original_stored = if header.compression_tag >= 0 {
        header.compression_tag as u64
    } else {
        header.decompressed_length as u64
    };
    let mut payload_start =
        entry.package_offset + 16 + header.remastered_asset_count as u64 * 48 + original_stored;
    let mut samples = Vec::new();
    let count = if all.is_some() {
        header.remastered_asset_count
    } else {
        header.remastered_asset_count.min(2)
    };
    let mut total_allocation = 0u64;
    for ordinal in 0..count {
        reader.seek(SeekFrom::Start(
            entry.package_offset + 16 + ordinal as u64 * 48,
        ))?;
        let mut record = [0; 48];
        reader.read_exact(&mut record)?;
        let expected = i32::from_le_bytes(record[40..44].try_into().unwrap());
        let tag = i32::from_le_bytes(record[44..48].try_into().unwrap());
        if expected < 0 || tag < -2 {
            return Err(invalid("invalid replacement size/tag"));
        }
        let stored = if tag >= 0 {
            tag as u64
        } else {
            expected as u64
        };
        let padded = stored.div_ceil(16) * 16;
        if padded > MAX_ORIGINAL_BYTES as u64 || expected as u32 > MAX_ORIGINAL_BYTES {
            return Err(invalid("replacement exceeds 32 MiB inspection limit"));
        }
        let name_bytes: [u8; 32] = record[..32].try_into().unwrap();
        let wanted = only.is_none_or(|name| {
            let end = name_bytes.iter().position(|&b| b == 0).unwrap_or(32);
            String::from_utf8_lossy(&name_bytes[..end])
                .replace('\\', "/")
                .eq_ignore_ascii_case(name)
        });
        // Include both input and output for compressed data, even though the
        // input can be released between entries. Plain output retains padding.
        if wanted {
            total_allocation += padded + if tag >= 0 { expected as u64 } else { 0 };
        }
        if total_allocation > limits.bytes {
            return Err(invalid("replacement allocation exceeds the limit"));
        }
        payload_start = payload_start
            .checked_add(15)
            .ok_or_else(|| invalid("replacement alignment overflow"))?
            / 16
            * 16;
        let payload_end = payload_start
            .checked_add(padded)
            .filter(|end| *end <= indexed_end)
            .ok_or_else(|| invalid("replacement payload exceeds indexed range"))?;
        if !wanted {
            payload_start = payload_end;
            continue;
        }
        reader.seek(SeekFrom::Start(payload_start))?;
        let mut bytes = vec![0; padded as usize];
        reader.read_exact(&mut bytes)?;
        let (bytes, consumed) = decode_payload(&seed, tag, expected as u32, bytes)?;
        samples.push(ReplacementSample {
            metadata: ReplacementMetadata {
                ordinal,
                name_bytes,
                declared_offset: i32::from_le_bytes(record[32..36].try_into().unwrap()),
                original_asset_offset: i32::from_le_bytes(record[36..40].try_into().unwrap()),
                declared_decompressed_length: expected as u32,
                compression_tag: tag,
                package_offset: payload_start,
                padded_stored_length: padded,
                compressed_bytes_consumed: consumed,
                uncompressed_padding_retained: tag < 0,
            },
            bytes,
        });
        payload_start = payload_end;
    }
    // The enabled mods' pictures (`mod_files`), placed as the PC mod tools
    // place them in a patched package. A file the mods change is read
    // again as they leave it, to find where its pictures now are.
    if only.is_none() && crate::mod_files::has_pictures(&entry.name_hash) {
        let changed = if all.is_some() && crate::mod_files::provides(&entry.name_hash) {
            Some(
                crate::original_payload::read_original_limited(reader, entry, MOD_FILE_LIMIT)?
                    .bytes,
            )
        } else {
            None
        };
        samples = crate::mod_files::patched_pictures(
            &entry.name_hash,
            changed.as_deref(),
            samples,
            crate::mod_files::PICTURE_LIMIT,
        );
    }
    Ok(samples)
}

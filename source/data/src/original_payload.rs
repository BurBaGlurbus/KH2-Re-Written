//! Bounded original-payload decoding. Package transform adapted from OpenKH
//! EgsEncryption.cs, commit 7a3b945c538d32c6a285128c98aefba093f52ceb.
//! Copyright 2019-2022 OpenKH Team and Contributors; Apache-2.0, see NOTICE.
//! Changes: Rust byte-wise transform, explicit range/output limits and zlib checks.
use crate::{AssetHeader, HedEntry, read_asset_header};
use flate2::{Decompress, FlushDecompress, Status};
use std::io::{self, Read, Seek, SeekFrom};

pub const MAX_ORIGINAL_BYTES: u32 = 32 * 1024 * 1024;

/// The cap on an enabled mod's own file in place of an installed one or
/// added to the game: a map built from another game's whole room runs past
/// the installed files' 32 MiB. [rewrite design: the original holds every
/// file in memory it has]
pub const MAX_MOD_BYTES: u32 = 256 * 1024 * 1024;

const MASTER: [u8; 256] = [
    0x7E, 0x88, 0x97, 0x55, 0x0B, 0x06, 0xF1, 0x08, 0xEB, 0xBB, 0x14, 0x1C, 0xD8, 0x7A, 0xEC, 0x41,
    0x34, 0xB2, 0xA3, 0x46, 0xEF, 0x6B, 0xFE, 0xE1, 0xCF, 0x53, 0xA5, 0x05, 0x12, 0xD2, 0x8E, 0x52,
    0x4A, 0x80, 0xE9, 0x81, 0xB0, 0xF0, 0xB4, 0x9C, 0xFF, 0x0F, 0x15, 0x13, 0xDA, 0x73, 0x4E, 0x77,
    0xBE, 0xD7, 0x30, 0xE5, 0xF6, 0x5A, 0x11, 0x37, 0x67, 0xBC, 0x83, 0x6F, 0x27, 0x76, 0xD0, 0xCD,
    0x69, 0x0D, 0x2E, 0x51, 0x42, 0x90, 0xB8, 0xB6, 0x4C, 0xAD, 0xCE, 0x5B, 0x1A, 0x1F, 0xF5, 0xAF,
    0x01, 0xF8, 0x5E, 0x3A, 0x6E, 0x68, 0x8B, 0xE8, 0x9F, 0xC9, 0xD9, 0x26, 0x92, 0x29, 0xC8, 0x33,
    0x98, 0x32, 0x54, 0xD4, 0x44, 0x25, 0x66, 0xAC, 0x5F, 0x99, 0x21, 0xE4, 0x8F, 0x1D, 0xC2, 0xD5,
    0xA4, 0x62, 0xF9, 0x02, 0x61, 0xDE, 0x59, 0xE7, 0x07, 0x9A, 0xFA, 0x2F, 0x95, 0x3F, 0x86, 0xD3,
    0x78, 0xA7, 0x75, 0xED, 0xD6, 0x2D, 0x64, 0x87, 0xBD, 0xC7, 0xC1, 0xAA, 0xF2, 0x8C, 0x17, 0xCB,
    0x31, 0x8A, 0xC3, 0xCC, 0x04, 0xEE, 0x6A, 0xAB, 0x5C, 0x22, 0x70, 0xCA, 0x9E, 0x71, 0x6D, 0x85,
    0x45, 0x5D, 0xB9, 0xA9, 0xA6, 0x10, 0x47, 0xFB, 0x82, 0x7D, 0x84, 0x7B, 0xC6, 0xE2, 0x38, 0xFC,
    0x2B, 0x0E, 0x20, 0x9D, 0xC5, 0xF3, 0x39, 0xA8, 0xA0, 0x65, 0x58, 0x43, 0x7C, 0xE3, 0x36, 0x18,
    0x72, 0x49, 0x79, 0xAE, 0xD1, 0x74, 0x40, 0xC4, 0x91, 0x4F, 0x24, 0x63, 0xBF, 0xBA, 0x23, 0x96,
    0x50, 0xB3, 0x57, 0xDF, 0x1E, 0x03, 0x48, 0x7F, 0x35, 0x4D, 0x3E, 0xE6, 0xA1, 0xDD, 0x09, 0x3C,
    0x3D, 0x3B, 0x56, 0x8D, 0x93, 0x2A, 0x9B, 0x4B, 0x0C, 0x28, 0xB1, 0xE0, 0x60, 0x89, 0x19, 0xDB,
    0x2C, 0xF7, 0x6C, 0xB5, 0x1B, 0x94, 0xC0, 0xDC, 0xEA, 0xB7, 0x0A, 0xF4, 0x16, 0xFD, 0xA2, 0x00,
];
const SCRAMBLE: [u8; 10] = [1, 2, 4, 8, 16, 32, 64, 128, 27, 54];

/// The upstream format transform is symmetric; it touches at most 256 bytes.
pub fn transform_prefix(seed: &[u8; 16], data: &mut [u8]) {
    let mut key = [0u8; 176];
    for (i, &value) in seed.iter().enumerate() {
        key[i] = if value == 0 { i as u8 } else { value };
    }
    for i in 0..40 {
        let start = 12 + i * 4;
        let mut frame: [u8; 4] = key[start..start + 4].try_into().unwrap();
        if i % 4 == 0 {
            frame = [
                MASTER[frame[1] as usize] ^ SCRAMBLE[i / 4],
                MASTER[frame[2] as usize],
                MASTER[frame[3] as usize],
                MASTER[frame[0] as usize],
            ];
        }
        for j in 0..4 {
            key[16 + i * 4 + j] = key[i * 4 + j] ^ frame[j];
        }
    }
    for (i, byte) in data.iter_mut().take(256).enumerate() {
        for round in 0..11 {
            *byte ^= key[round * 16 + i % 16];
        }
    }
}

pub struct DecodedOriginal {
    pub header: AssetHeader,
    pub bytes: Vec<u8>,
    /// Bytes consumed by zlib, excluding any padding; None for plain storage.
    pub compressed_bytes_consumed: Option<u64>,
}

pub fn read_original<R: Read + Seek>(
    reader: &mut R,
    entry: &HedEntry,
) -> io::Result<DecodedOriginal> {
    read_original_limited(reader, entry, MAX_ORIGINAL_BYTES)
}

/// `read_original` with an explicit payload cap, for entries that are
/// legitimately larger than the inspection limit (the ambient sound banks).
pub fn read_original_limited<R: Read + Seek>(
    reader: &mut R,
    entry: &HedEntry,
    limit: u32,
) -> io::Result<DecodedOriginal> {
    let invalid = |message| io::Error::new(io::ErrorKind::InvalidData, message);
    // A file an enabled mod adds to the game (`ProbeSource::open_index`
    // lists it): the mod's bytes, with every change made; no package
    // holds anything for it.
    if crate::mod_files::is_added(&entry.name_hash) {
        let bytes = crate::mod_files::added(&entry.name_hash, limit.max(MAX_MOD_BYTES))
            .ok_or_else(|| invalid("the mod's new file could not be read"))?;
        return Ok(DecodedOriginal {
            header: AssetHeader {
                decompressed_length: bytes.len() as u32,
                remastered_asset_count: 0,
                compression_tag: -1,
                creation_date: -1,
            },
            bytes,
            compressed_bytes_consumed: None,
        });
    }
    // Its record with every mod set aside (`mod_files::as_installed`): the
    // installed game has no such file. (The record sits on another file's
    // bytes, which are not this one.)
    if crate::mod_files::listed_added(&entry.name_hash) {
        return Err(io::Error::new(
            io::ErrorKind::NotFound,
            "the installed game has no such file (a mod adds it)",
        ));
    }
    let package_end = reader.seek(SeekFrom::End(0))?;
    if entry.stored_length < 16
        || entry
            .package_offset
            .checked_add(entry.stored_length as u64)
            .is_none_or(|end| end > package_end)
    {
        return Err(invalid("original indexed range exceeds package"));
    }
    reader.seek(SeekFrom::Start(entry.package_offset))?;
    let mut seed = [0; 16];
    reader.read_exact(&mut seed)?;
    let header = read_asset_header(&seed, entry.stored_length)?;
    // An enabled mod's file in place of the installed bytes (`mod_files`),
    // with the mods' edits inside it; the entry's own header is kept for
    // its remastered pictures.
    if let Some(mut bytes) = crate::mod_files::original(&entry.name_hash, limit.max(MAX_MOD_BYTES))
    {
        if let Some(edited) =
            crate::mod_files::edited(&entry.name_hash, &bytes, limit.max(MAX_MOD_BYTES))
        {
            bytes = edited;
        }
        return Ok(DecodedOriginal {
            header: AssetHeader {
                decompressed_length: bytes.len() as u32,
                compression_tag: -1,
                ..header
            },
            bytes,
            compressed_bytes_consumed: None,
        });
    }
    let stored = if header.compression_tag >= 0 {
        header.compression_tag as u32
    } else {
        header.decompressed_length
    };
    if stored > limit || header.decompressed_length > limit {
        return Err(invalid(
            "original stored/output size exceeds the read limit",
        ));
    }
    reader.seek(SeekFrom::Start(
        entry.package_offset + 16 + header.remastered_asset_count as u64 * 48,
    ))?;
    let mut bytes = vec![0; stored as usize];
    reader.read_exact(&mut bytes)?;
    let (bytes, compressed_bytes_consumed) = decode_payload_limited(
        &seed,
        header.compression_tag,
        header.decompressed_length,
        bytes,
        limit,
    )?;
    // The enabled mods' edits inside the installed file.
    if let Some(bytes) = crate::mod_files::edited(&entry.name_hash, &bytes, limit) {
        return Ok(DecodedOriginal {
            header: AssetHeader {
                decompressed_length: bytes.len() as u32,
                compression_tag: -1,
                ..header
            },
            bytes,
            compressed_bytes_consumed: None,
        });
    }
    Ok(DecodedOriginal {
        header,
        bytes,
        compressed_bytes_consumed,
    })
}

/// The first `want` bytes of an entry's original payload, reading and
/// inflating no more than they need: a listing's look at what a file is.
/// The installed bytes only (no mod is applied).
pub fn read_original_prefix<R: Read + Seek>(
    reader: &mut R,
    entry: &HedEntry,
    want: usize,
) -> io::Result<Vec<u8>> {
    let invalid = |message| io::Error::new(io::ErrorKind::InvalidData, message);
    let package_end = reader.seek(SeekFrom::End(0))?;
    if entry.stored_length < 16
        || entry
            .package_offset
            .checked_add(entry.stored_length as u64)
            .is_none_or(|end| end > package_end)
    {
        return Err(invalid("original indexed range exceeds package"));
    }
    reader.seek(SeekFrom::Start(entry.package_offset))?;
    let mut seed = [0; 16];
    reader.read_exact(&mut seed)?;
    let header = read_asset_header(&seed, entry.stored_length)?;
    let tag = header.compression_tag;
    let stored = if tag >= 0 {
        tag as u32
    } else {
        header.decompressed_length
    } as usize;
    // Compressed, a few KiB of the stream hold the first bytes; stored
    // plainly, the transform needs at most its first 256.
    let take = stored.min(if tag >= 0 { 8 << 10 } else { want.max(256) });
    reader.seek(SeekFrom::Start(
        entry.package_offset + 16 + header.remastered_asset_count as u64 * 48,
    ))?;
    let mut bytes = vec![0; take];
    reader.read_exact(&mut bytes)?;
    if tag > -2 {
        transform_prefix(&seed, &mut bytes);
    }
    if tag < 0 {
        bytes.truncate(want);
        return Ok(bytes);
    }
    let mut output = vec![0; want.min(header.decompressed_length as usize)];
    let mut decoder = Decompress::new(true);
    decoder
        .decompress(&bytes, &mut output, FlushDecompress::None)
        .map_err(|_| invalid("invalid original zlib stream"))?;
    output.truncate(decoder.total_out() as usize);
    Ok(output)
}

pub(crate) fn decode_payload(
    seed: &[u8; 16],
    tag: i32,
    expected: u32,
    bytes: Vec<u8>,
) -> io::Result<(Vec<u8>, Option<u64>)> {
    decode_payload_limited(seed, tag, expected, bytes, MAX_ORIGINAL_BYTES)
}

fn decode_payload_limited(
    seed: &[u8; 16],
    tag: i32,
    expected: u32,
    mut bytes: Vec<u8>,
    limit: u32,
) -> io::Result<(Vec<u8>, Option<u64>)> {
    let invalid = |message| io::Error::new(io::ErrorKind::InvalidData, message);
    if tag < -2 || expected > limit || bytes.len() > limit as usize {
        return Err(invalid("payload tag or size exceeds inspection bounds"));
    }
    if tag > -2 {
        transform_prefix(seed, &mut bytes);
    }
    let compressed_bytes_consumed = if tag >= 0 {
        // One extra output byte detects understated lengths without an unbounded stream.
        let mut output = vec![0; expected as usize + 1];
        let mut decoder = Decompress::new(true);
        let status = decoder
            .decompress(&bytes, &mut output, FlushDecompress::Finish)
            .map_err(|_| invalid("invalid original zlib stream/checksum"))?;
        // A stream longer than its header says keeps the header's length:
        // the exe inflates into a buffer of that size and ignores zlib's
        // "buffer full" result (FUN_140107760 / FUN_140107620 around
        // uncompress FUN_1404696f0). Some installed remaster pictures run
        // 12 bytes past their declared length (map/tt14.map -42.dds).
        let overlong = decoder.total_out() > expected as u64;
        if !overlong && (status != Status::StreamEnd || decoder.total_out() != expected as u64) {
            return Err(invalid(
                "original zlib output length/termination differs from header",
            ));
        }
        let consumed = decoder.total_in();
        output.truncate(expected as usize);
        bytes = output;
        Some(consumed)
    } else {
        None
    };
    Ok((bytes, compressed_bytes_consumed))
}

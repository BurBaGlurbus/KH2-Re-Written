//! Inspection of originals explicitly tagged as unencrypted and uncompressed.
use crate::{AssetHeader, HedEntry, read_asset_header};
use std::io::{self, Read, Seek, SeekFrom};

pub const MAX_PLAIN_BYTES: u32 = 32 * 1024 * 1024;

pub struct PlainOriginal {
    pub header: AssetHeader,
    pub bytes: Vec<u8>,
}

/// No transform is applied. All other storage tags are rejected.
pub fn read_plain_original<R: Read + Seek>(
    reader: &mut R,
    entry: &HedEntry,
) -> io::Result<PlainOriginal> {
    let invalid = |message| io::Error::new(io::ErrorKind::InvalidData, message);
    let end = reader.seek(SeekFrom::End(0))?;
    if entry.stored_length < 16
        || entry
            .package_offset
            .checked_add(entry.stored_length as u64)
            .is_none_or(|limit| limit > end)
    {
        return Err(invalid("plain original range exceeds package"));
    }
    reader.seek(SeekFrom::Start(entry.package_offset))?;
    let mut header_bytes = [0; 16];
    reader.read_exact(&mut header_bytes)?;
    let header = read_asset_header(&header_bytes, entry.stored_length)?;
    if header.compression_tag != -2 {
        return Err(invalid(
            "plain inspection requires unencrypted, uncompressed tag -2",
        ));
    }
    if header.decompressed_length > MAX_PLAIN_BYTES {
        return Err(invalid("plain original exceeds 32 MiB inspection limit"));
    }
    let start = entry.package_offset + 16 + header.remastered_asset_count as u64 * 48;
    reader.seek(SeekFrom::Start(start))?;
    let mut bytes = vec![0; header.decompressed_length as usize];
    reader.read_exact(&mut bytes)?;
    Ok(PlainOriginal { header, bytes })
}

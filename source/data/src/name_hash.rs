//! HED name hashes: MD5 of the archive path (e.g. `menu/us/jmemo.2ld`), as
//! the PC build looks entries up. MD5 per RFC 1321.

/// MD5 digest of `bytes` (the save crate's, the one MD5 in the project).
pub use save::md5::md5;

/// The HED name hash of an archive path.
pub fn of_path(path: &str) -> [u8; 16] {
    md5(path.as_bytes())
}

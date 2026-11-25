//! A small ZIP reader and writer for `.kh2mod` files (docs/mods.md): a mod
//! packed into one file is an ordinary ZIP archive, and its files are read
//! straight out of it. [rewrite design: not a format of the original]
//!
//! Reading takes the archive's central directory (ZIP64 included) and one
//! entry at a time, stored or deflated, within a caller's size limit and
//! with the entry's CRC-32 checked. Encrypted entries and other compression
//! methods are refused by name. Writing makes plain deflated (or stored)
//! entries with UTF-8 names, below 4 GiB in all.
use flate2::{Compress, Compression, Decompress, FlushCompress, FlushDecompress, Status};
use std::io::{self, Read, Seek, SeekFrom, Write};

const END: u32 = 0x0605_4b50;
const END64: u32 = 0x0606_4b50;
const LOCATOR64: u32 = 0x0706_4b50;
const CENTRAL: u32 = 0x0201_4b50;
const LOCAL: u32 = 0x0403_4b50;
/// The end record with the longest comment.
const END_SEARCH: u64 = 22 + 65_535;
/// The most a central directory may take here, and the most entries.
const MAX_DIRECTORY: u64 = 64 << 20;
const MAX_ENTRIES: u64 = 200_000;

fn invalid(message: impl Into<String>) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message.into())
}

fn u16_at(b: &[u8], at: usize) -> u16 {
    // Every caller checks the length first, so this is in range.
    crate::bytes::u16_le(b, at).unwrap_or_default()
}

fn u32_at(b: &[u8], at: usize) -> u32 {
    // Every caller checks the length first, so this is in range.
    crate::bytes::u32_le(b, at).unwrap_or_default()
}

fn u64_at(b: &[u8], at: usize) -> u64 {
    // Every caller checks the length first, so this is in range.
    crate::bytes::u64_le(b, at).unwrap_or_default()
}

/// One file of an archive.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    /// Its path in the archive, `/` between its parts.
    pub name: String,
    /// Its size once unpacked.
    pub size: u64,
    method: u16,
    encrypted: bool,
    crc: u32,
    packed: u64,
    header: u64,
}

/// The files of the archive (folders left out), in the directory's order.
pub fn list<R: Read + Seek>(file: &mut R) -> io::Result<Vec<Entry>> {
    let len = file.seek(SeekFrom::End(0))?;
    if len < 22 {
        return Err(invalid("not a ZIP archive"));
    }
    let tail_len = len.min(END_SEARCH);
    file.seek(SeekFrom::Start(len - tail_len))?;
    let mut tail = vec![0; tail_len as usize];
    file.read_exact(&mut tail)?;
    let end = (0..=tail.len() - 22)
        .rev()
        .find(|&i| u32_at(&tail, i) == END)
        .ok_or_else(|| invalid("not a ZIP archive"))?;
    let mut count = u64::from(u16_at(&tail, end + 10));
    let mut size = u64::from(u32_at(&tail, end + 12));
    let mut start = u64::from(u32_at(&tail, end + 16));
    // ZIP64: the locator sits just before the end record.
    if (count == 0xffff || size == 0xffff_ffff || start == 0xffff_ffff)
        && end >= 20
        && u32_at(&tail, end - 20) == LOCATOR64
    {
        let at = u64_at(&tail, end - 20 + 8);
        let mut record = [0; 56];
        file.seek(SeekFrom::Start(at))?;
        file.read_exact(&mut record)?;
        if u32_at(&record, 0) != END64 {
            return Err(invalid("damaged ZIP archive (its ZIP64 record)"));
        }
        count = u64_at(&record, 32);
        size = u64_at(&record, 40);
        start = u64_at(&record, 48);
    }
    if size > MAX_DIRECTORY
        || count > MAX_ENTRIES
        || start.checked_add(size).is_none_or(|e| e > len)
    {
        return Err(invalid("damaged ZIP archive, or one with too many files"));
    }
    file.seek(SeekFrom::Start(start))?;
    let mut directory = vec![0; size as usize];
    file.read_exact(&mut directory)?;
    let mut entries = Vec::new();
    let mut at = 0usize;
    for _ in 0..count {
        if at + 46 > directory.len() || u32_at(&directory, at) != CENTRAL {
            return Err(invalid("damaged ZIP archive (its file list)"));
        }
        let d = &directory[at..];
        let flags = u16_at(d, 8);
        let (name_len, extra_len, comment_len) = (
            usize::from(u16_at(d, 28)),
            usize::from(u16_at(d, 30)),
            usize::from(u16_at(d, 32)),
        );
        let next = 46 + name_len + extra_len + comment_len;
        if next > d.len() {
            return Err(invalid("damaged ZIP archive (its file list)"));
        }
        let mut entry = Entry {
            name: String::from_utf8_lossy(&d[46..46 + name_len]).replace('\\', "/"),
            size: u64::from(u32_at(d, 24)),
            method: u16_at(d, 10),
            encrypted: flags & 1 != 0,
            crc: u32_at(d, 16),
            packed: u64::from(u32_at(d, 20)),
            header: u64::from(u32_at(d, 42)),
        };
        // ZIP64 sizes and offset, in this order, for the fields left at
        // their limit.
        let mut extra = &d[46 + name_len..46 + name_len + extra_len];
        while extra.len() >= 4 {
            let (id, n) = (u16_at(extra, 0), usize::from(u16_at(extra, 2)));
            if 4 + n > extra.len() {
                break;
            }
            if id == 1 {
                let mut values = extra[4..4 + n]
                    .as_chunks::<8>()
                    .0
                    .iter()
                    .map(|c| u64::from_le_bytes(*c));
                for field in [&mut entry.size, &mut entry.packed, &mut entry.header] {
                    if *field == 0xffff_ffff
                        && let Some(v) = values.next()
                    {
                        *field = v;
                    }
                }
            }
            extra = &extra[4 + n..];
        }
        at += next;
        if !entry.name.ends_with('/') && !entry.name.is_empty() {
            entries.push(entry);
        }
    }
    Ok(entries)
}

/// `entry`'s bytes, unpacked and checked, when it is at most `limit` bytes.
pub fn read<R: Read + Seek>(file: &mut R, entry: &Entry, limit: u64) -> io::Result<Vec<u8>> {
    if entry.encrypted {
        return Err(invalid("the archive is password-protected"));
    }
    if entry.size > limit {
        return Err(invalid(format!(
            "{} bytes is over the {limit} byte limit for this file",
            entry.size
        )));
    }
    // Deflate never grows data by more than a few bytes a block.
    if entry.packed > entry.size + entry.size / 1000 + 1024 {
        return Err(invalid("damaged ZIP archive (a file's packed size)"));
    }
    let mut local = [0; 30];
    file.seek(SeekFrom::Start(entry.header))?;
    file.read_exact(&mut local)?;
    if u32_at(&local, 0) != LOCAL {
        return Err(invalid("damaged ZIP archive (a file's header)"));
    }
    let skip = i64::from(u16_at(&local, 26)) + i64::from(u16_at(&local, 28));
    file.seek(SeekFrom::Current(skip))?;
    let mut packed = vec![0; entry.packed as usize];
    file.read_exact(&mut packed)?;
    let bytes = match entry.method {
        0 if entry.packed == entry.size => packed,
        8 => {
            // One byte more than declared shows an understated size.
            let mut out = vec![0; entry.size as usize + 1];
            let mut inflate = Decompress::new(false);
            let status = inflate
                .decompress(&packed, &mut out, FlushDecompress::Finish)
                .map_err(|_| invalid("damaged ZIP archive (a file's packed bytes)"))?;
            if status != Status::StreamEnd || inflate.total_out() != entry.size {
                return Err(invalid("damaged ZIP archive (a file's length)"));
            }
            out.truncate(entry.size as usize);
            out
        }
        0 => return Err(invalid("damaged ZIP archive (a stored file's length)")),
        other => {
            return Err(invalid(format!(
                "packed with a method this game cannot read (method {other}); pack it again as a normal ZIP"
            )));
        }
    };
    if crc32fast::hash(&bytes) != entry.crc {
        return Err(invalid("damaged ZIP archive (a file's checksum)"));
    }
    Ok(bytes)
}

/// Writes an archive file by file; `finish` writes its directory.
pub struct Writer<W: Write> {
    out: W,
    at: u64,
    directory: Vec<u8>,
    count: u16,
}

impl<W: Write> Writer<W> {
    pub fn new(out: W) -> Self {
        Self {
            out,
            at: 0,
            directory: Vec::new(),
            count: 0,
        }
    }

    /// Adds `bytes` as `name` (`/` between its parts), deflated when that
    /// is smaller.
    pub fn add(&mut self, name: &str, bytes: &[u8]) -> io::Result<()> {
        let too_big = || invalid("the archive would pass 4 GiB or 65,535 files");
        let size = u32::try_from(bytes.len()).map_err(|_| too_big())?;
        let name_len =
            u16::try_from(name.len()).map_err(|_| invalid("a file's name is too long"))?;
        if self.count == u16::MAX {
            return Err(too_big());
        }
        let mut packed = Vec::with_capacity(bytes.len() / 2 + 64);
        let mut deflate = Compress::new(Compression::default(), false);
        loop {
            let done = deflate.total_in() as usize;
            packed.reserve(64 << 10);
            let status = deflate
                .compress_vec(&bytes[done..], &mut packed, FlushCompress::Finish)
                .map_err(|e| invalid(e.to_string()))?;
            if status == Status::StreamEnd {
                break;
            }
        }
        let (method, data): (u16, &[u8]) = if packed.len() < bytes.len() {
            (8, &packed)
        } else {
            (0, bytes)
        };
        let packed_size = data.len() as u32;
        let header = u32::try_from(self.at).map_err(|_| too_big())?;
        let crc = crc32fast::hash(bytes);
        // Version 2.0, UTF-8 names, 1980-01-01 00:00.
        let mut fields = Vec::with_capacity(26);
        fields.extend(20u16.to_le_bytes());
        fields.extend(0x0800u16.to_le_bytes());
        fields.extend(method.to_le_bytes());
        fields.extend(0u16.to_le_bytes());
        fields.extend(0x0021u16.to_le_bytes());
        fields.extend(crc.to_le_bytes());
        fields.extend(packed_size.to_le_bytes());
        fields.extend(size.to_le_bytes());
        fields.extend(name_len.to_le_bytes());
        fields.extend(0u16.to_le_bytes());
        self.out.write_all(&LOCAL.to_le_bytes())?;
        self.out.write_all(&fields)?;
        self.out.write_all(name.as_bytes())?;
        self.out.write_all(data)?;
        self.at += 30 + u64::from(name_len) + u64::from(packed_size);
        if self.at > u64::from(u32::MAX) {
            return Err(too_big());
        }
        self.directory.extend(CENTRAL.to_le_bytes());
        self.directory.extend(20u16.to_le_bytes());
        self.directory.extend(&fields);
        // Comment length, disk, internal and external attributes.
        self.directory.extend([0; 10]);
        self.directory.extend(header.to_le_bytes());
        self.directory.extend(name.as_bytes());
        self.count += 1;
        Ok(())
    }

    /// Writes the directory and hands the output back.
    pub fn finish(mut self) -> io::Result<W> {
        let size = u32::try_from(self.directory.len())
            .map_err(|_| invalid("the archive's file list is too long"))?;
        let start = u32::try_from(self.at)
            .map_err(|_| invalid("the archive would pass 4 GiB or 65,535 files"))?;
        self.out.write_all(&self.directory)?;
        self.out.write_all(&END.to_le_bytes())?;
        self.out.write_all(&[0; 4])?;
        self.out.write_all(&self.count.to_le_bytes())?;
        self.out.write_all(&self.count.to_le_bytes())?;
        self.out.write_all(&size.to_le_bytes())?;
        self.out.write_all(&start.to_le_bytes())?;
        self.out.write_all(&[0; 2])?;
        self.out.flush()?;
        Ok(self.out)
    }
}

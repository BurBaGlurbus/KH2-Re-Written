//! The pre-rendered movies' cipher (`Axa::CCipherMovie`, FUN_14013da10).
//!
//! Only a movie's first 256 bytes are ciphered. The executable expands the
//! 16-byte key at 0x1405ae6d8 with AES-128's key schedule (little-endian
//! words, a rotate right by 8, its own S-box at 0x140713540;
//! FUN_140143ce0 / FUN_140144350), then "deciphers" each 16-byte block by
//! XORing it with round keys 10 down to 0 and nothing else
//! (FUN_140144280). So every block is XORed with one 16-byte mask, the XOR
//! of the eleven round keys, and the rest of the file is a plain MP4.
//!
//! The executable writes the deciphered header back into the installed
//! file while the movie plays and ciphers it again afterwards
//! ("AesReCipher Thread", FUN_14013edc0). Here the file is only read: the
//! header is unmasked in memory.
use std::{
    fs::File,
    io::{self, Read, Seek, SeekFrom},
    path::Path,
};

/// The key and S-box in the executable (Steam build 15194255).
const KEY_ADDRESS: u64 = 0x1_405a_e6d8;
const SBOX_ADDRESS: u64 = 0x1_4071_3540;
/// Ciphered bytes at the start of a movie.
pub const CIPHERED: u64 = 0x100;

fn invalid(message: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message)
}

/// The file bytes of virtual address `va` (`len` long) in a PE32+ image.
pub fn image_bytes(exe: &[u8], va: u64, len: usize) -> io::Result<&[u8]> {
    let u16_at = |o: usize| {
        exe.get(o..o + 2)
            .map(|b| u16::from_le_bytes([b[0], b[1]]) as usize)
    };
    let u32_at = |o: usize| {
        exe.get(o..o + 4)
            .map(|b| u32::from_le_bytes(b.try_into().unwrap()) as u64)
    };
    let pe = u32_at(0x3c).ok_or_else(|| invalid("not an executable"))? as usize;
    if exe.get(pe..pe + 4) != Some(b"PE\0\0".as_slice()) {
        return Err(invalid("not a PE image"));
    }
    let sections = u16_at(pe + 6).ok_or_else(|| invalid("truncated PE header"))?;
    let optional = u16_at(pe + 20).ok_or_else(|| invalid("truncated PE header"))?;
    let base = exe
        .get(pe + 24 + 24..pe + 24 + 32)
        .map(|b| u64::from_le_bytes(b.try_into().unwrap()))
        .ok_or_else(|| invalid("truncated PE header"))?;
    let rva = va
        .checked_sub(base)
        .ok_or_else(|| invalid("address below the image"))?;
    let table = pe + 24 + optional;
    for k in 0..sections {
        let s = table + 40 * k;
        let (Some(size), Some(start), Some(raw_size), Some(raw)) = (
            u32_at(s + 8),
            u32_at(s + 12),
            u32_at(s + 16),
            u32_at(s + 20),
        ) else {
            return Err(invalid("truncated section table"));
        };
        if rva >= start && rva + len as u64 <= start + size.max(raw_size) {
            let at = (raw + rva - start) as usize;
            return exe
                .get(at..at + len)
                .ok_or_else(|| invalid("section data outside the file"));
        }
    }
    Err(invalid("address outside every section"))
}

/// FUN_140144350: the AES-128 key schedule over little-endian words with
/// `sbox`; the XOR of the eleven round keys.
pub fn mask(key: &[u8; 16], sbox: &[u8; 256]) -> [u8; 16] {
    const RCON: [u32; 10] = [1, 2, 4, 8, 0x10, 0x20, 0x40, 0x80, 0x1b, 0x36];
    let sub = |w: u32| u32::from_le_bytes(w.to_le_bytes().map(|b| sbox[b as usize]));
    let mut w = [0u32; 44];
    for (i, chunk) in key.as_chunks::<4>().0.iter().enumerate() {
        w[i] = u32::from_le_bytes(*chunk);
    }
    for i in 4..44 {
        let mut t = w[i - 1];
        if i % 4 == 0 {
            t = sub(t.rotate_right(8)) ^ RCON[i / 4 - 1];
        }
        w[i] = w[i - 4] ^ t;
    }
    let mut out = [0u8; 16];
    for round in w.as_chunks::<4>().0 {
        for (k, word) in round.iter().enumerate() {
            for (o, b) in out[4 * k..4 * k + 4].iter_mut().zip(word.to_le_bytes()) {
                *o ^= b;
            }
        }
    }
    out
}

/// The movie mask from the bound executable's key and S-box.
pub fn mask_from_executable(exe: &[u8]) -> io::Result<[u8; 16]> {
    let key: [u8; 16] = image_bytes(exe, KEY_ADDRESS, 16)?.try_into().unwrap();
    let sbox: [u8; 256] = image_bytes(exe, SBOX_ADDRESS, 256)?.try_into().unwrap();
    Ok(mask(&key, &sbox))
}

/// Unmasks `buf`, read from file offset `offset`.
pub fn unmask(mask: &[u8; 16], offset: u64, buf: &mut [u8]) {
    for (i, b) in buf.iter_mut().enumerate() {
        let at = offset + i as u64;
        if at >= CIPHERED {
            break;
        }
        *b ^= mask[(at & 15) as usize];
    }
}

/// A movie file read through the mask: random access, read only.
pub struct Movie {
    file: File,
    len: u64,
    mask: [u8; 16],
    /// False when the header is already plain (a crash of the original
    /// can leave it deciphered; it then reads the file as is).
    ciphered: bool,
}

impl Movie {
    /// Opens a movie and checks its header unmasks to an MP4 `ftyp` box.
    pub fn open(path: &Path, mask: [u8; 16]) -> io::Result<Self> {
        let mut file = File::open(path)?;
        let len = file.metadata()?.len();
        let mut head = [0u8; 8];
        file.read_exact(&mut head)?;
        let ciphered = &head[4..8] != b"ftyp";
        if ciphered {
            unmask(&mask, 0, &mut head);
            if &head[4..8] != b"ftyp" {
                return Err(invalid("movie header does not decipher to an MP4"));
            }
        }
        Ok(Self {
            file,
            len,
            mask,
            ciphered,
        })
    }

    pub fn len(&self) -> u64 {
        self.len
    }

    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// Plain bytes at `offset`.
    pub fn read_at(&mut self, offset: u64, buf: &mut [u8]) -> io::Result<usize> {
        self.file.seek(SeekFrom::Start(offset))?;
        let n = self.file.read(buf)?;
        if self.ciphered {
            unmask(&self.mask, offset, &mut buf[..n]);
        }
        Ok(n)
    }
}

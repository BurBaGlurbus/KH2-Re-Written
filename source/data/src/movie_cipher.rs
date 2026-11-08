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
fn image_bytes(exe: &[u8], va: u64, len: usize) -> io::Result<&[u8]> {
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

#[cfg(test)]
mod tests {
    use super::*;

    /// The AES S-box, worked out (multiplicative inverse in GF(2^8), then
    /// the affine map), to check the schedule against AES's own vectors.
    fn aes_sbox() -> [u8; 256] {
        let mul = |mut a: u8, mut b: u8| {
            let mut p = 0u8;
            while b != 0 {
                if b & 1 != 0 {
                    p ^= a;
                }
                a = (a << 1) ^ if a & 0x80 != 0 { 0x1b } else { 0 };
                b >>= 1;
            }
            p
        };
        let mut s = [0u8; 256];
        for (x, out) in s.iter_mut().enumerate() {
            let inv = (1..=255u8)
                .find(|&y| x != 0 && mul(x as u8, y) == 1)
                .unwrap_or(0);
            let r = |n| inv.rotate_left(n);
            *out = inv ^ r(1) ^ r(2) ^ r(3) ^ r(4) ^ 0x63;
        }
        s
    }

    #[test]
    fn the_schedule_matches_aes_128() {
        // FIPS-197 A.1: key 2b7e1516..., last round key d014f9a8...
        let key = [
            0x2b, 0x7e, 0x15, 0x16, 0x28, 0xae, 0xd2, 0xa6, 0xab, 0xf7, 0x15, 0x88, 0x09, 0xcf,
            0x4f, 0x3c,
        ];
        let sbox = aes_sbox();
        assert_eq!(sbox[0x53], 0xed);
        // With only round key 0 and 10 differing from the XOR of the
        // others, check the whole XOR against one built by hand from the
        // published round keys.
        let rounds: [[u8; 16]; 11] = [
            key,
            hex("a0fafe1788542cb123a339392a6c7605"),
            hex("f2c295f27a96b9435935807a7359f67f"),
            hex("3d80477d4716fe3e1e237e446d7a883b"),
            hex("ef44a541a8525b7fb671253bdb0bad00"),
            hex("d4d1c6f87c839d87caf2b8bc11f915bc"),
            hex("6d88a37a110b3efddbf98641ca0093fd"),
            hex("4e54f70e5f5fc9f384a64fb24ea6dc4f"),
            hex("ead27321b58dbad2312bf5607f8d292f"),
            hex("ac7766f319fadc2128d12941575c006e"),
            hex("d014f9a8c9ee2589e13f0cc8b6630ca6"),
        ];
        let mut want = [0u8; 16];
        for r in rounds {
            for (w, b) in want.iter_mut().zip(r) {
                *w ^= b;
            }
        }
        assert_eq!(mask(&key, &sbox), want);
    }

    fn hex(s: &str) -> [u8; 16] {
        let mut out = [0u8; 16];
        for (i, o) in out.iter_mut().enumerate() {
            *o = u8::from_str_radix(&s[2 * i..2 * i + 2], 16).unwrap();
        }
        out
    }

    #[test]
    fn only_the_header_is_masked() {
        let mask = [0x5a; 16];
        let mut bytes = vec![0u8; 0x110];
        unmask(&mask, 0xf8, &mut bytes[..16]);
        assert_eq!(&bytes[..8], &[0x5a; 8]);
        assert_eq!(&bytes[8..16], &[0; 8]);
    }

    #[test]
    fn a_synthetic_image_gives_its_key_and_box() {
        // A minimal PE32+: one section mapping RVA 0x1000 to file 0x200.
        let mut exe = vec![0u8; 0x600];
        exe[0x3c] = 0x80;
        exe[0x80..0x84].copy_from_slice(b"PE\0\0");
        exe[0x86] = 1; // sections
        exe[0x94] = 0xf0; // size of the optional header
        let base: u64 = 0x1_4000_0000;
        exe[0x98 + 24..0x98 + 32].copy_from_slice(&base.to_le_bytes());
        let s = 0x98 + 0xf0;
        exe[s + 8..s + 12].copy_from_slice(&0x400u32.to_le_bytes());
        exe[s + 12..s + 16].copy_from_slice(&0x1000u32.to_le_bytes());
        exe[s + 16..s + 20].copy_from_slice(&0x400u32.to_le_bytes());
        exe[s + 20..s + 24].copy_from_slice(&0x200u32.to_le_bytes());
        exe[0x210] = 7;
        assert_eq!(image_bytes(&exe, base + 0x1010, 1).unwrap(), &[7]);
        assert!(image_bytes(&exe, base + 0x9000, 1).is_err());
    }
}

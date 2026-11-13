//! The text files of KINGDOM HEARTS HD 1.5+2.5 ReMIX's settings menus
//! (`Image/SettingMenu`'s `<lang>/ctd/ct00100.ctd`): every string the
//! Game Settings overlay and its first-run menu show, keyed by the exe's
//! message ids (`set << 16 | id`, e.g. 0x350100 for Before You Stream...'s
//! body).
//!
//! [Ghidra trace of the collection launcher, private spec
//! launcher-menu-20261107 §3; the KH2 exe's lookup FUN_1404f1280 and
//! FUN_1404f1810] Header: "@CTD", u32 version, u16, u16, u16 box count,
//! u16 entry count, u32 entry table offset, u32 box table offset, u32 text
//! offset. Entry (8 bytes): u16 id, u16 set, u32 whose low 20 bits are the
//! text's offset in the file and whose top bits pick a box. Texts are
//! UTF-16LE up to a 0 unit; line breaks are `\n` and the icon font's
//! glyphs sit in the private-use range (E3D0 the decide key, ...).
use std::collections::HashMap;
use std::io;

const MAGIC: &[u8; 4] = b"@CTD";
/// Text offsets are the low 20 bits of an entry's second word.
const OFFSET_BITS: u32 = 0xF_FFFF;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Ctd {
    texts: HashMap<u32, String>,
}

fn invalid(why: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, why.to_owned())
}

fn u16_at(b: &[u8], o: usize) -> io::Result<u16> {
    b.get(o..o + 2)
        .map(|s| u16::from_le_bytes([s[0], s[1]]))
        .ok_or_else(|| invalid("CTD record short"))
}

fn u32_at(b: &[u8], o: usize) -> io::Result<u32> {
    b.get(o..o + 4)
        .map(|s| u32::from_le_bytes([s[0], s[1], s[2], s[3]]))
        .ok_or_else(|| invalid("CTD record short"))
}

pub fn read(bytes: &[u8]) -> io::Result<Ctd> {
    if bytes.get(..4) != Some(MAGIC.as_slice()) {
        return Err(invalid("not a CTD file"));
    }
    let count = usize::from(u16_at(bytes, 14)?);
    let table = u32_at(bytes, 16)? as usize;
    let mut texts = HashMap::with_capacity(count);
    for k in 0..count {
        let at = table + 8 * k;
        let id = u16_at(bytes, at)?;
        let set = u16_at(bytes, at + 2)?;
        let start = (u32_at(bytes, at + 4)? & OFFSET_BITS) as usize;
        let tail = bytes
            .get(start..)
            .ok_or_else(|| invalid("CTD text past the end"))?;
        let units: Vec<u16> = tail
            .as_chunks::<2>()
            .0
            .iter()
            .map(|c| u16::from_le_bytes(*c))
            .take_while(|&u| u != 0)
            .collect();
        texts.insert(
            u32::from(set) << 16 | u32::from(id),
            String::from_utf16_lossy(&units),
        );
    }
    Ok(Ctd { texts })
}

impl Ctd {
    /// Message `key` (`set << 16 | id`).
    pub fn text(&self, key: u32) -> Option<&str> {
        self.texts.get(&key).map(String::as_str)
    }

    pub fn len(&self) -> usize {
        self.texts.len()
    }

    pub fn is_empty(&self) -> bool {
        self.texts.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A synthetic file: two entries and their texts.
    fn file(entries: &[(u16, u16, &str)]) -> Vec<u8> {
        let table = 0x20usize;
        let mut b = vec![0u8; table + 8 * entries.len()];
        b[..4].copy_from_slice(MAGIC);
        b[4..8].copy_from_slice(&0x1f7u32.to_le_bytes());
        b[14..16].copy_from_slice(&(entries.len() as u16).to_le_bytes());
        b[16..20].copy_from_slice(&(table as u32).to_le_bytes());
        for (k, (id, set, text)) in entries.iter().enumerate() {
            let at = b.len() as u32;
            for u in text.encode_utf16().chain([0]) {
                b.extend_from_slice(&u.to_le_bytes());
            }
            let e = table + 8 * k;
            b[e..e + 2].copy_from_slice(&id.to_le_bytes());
            b[e + 2..e + 4].copy_from_slice(&set.to_le_bytes());
            // A box index in the top bits does not move the text.
            b[e + 4..e + 8].copy_from_slice(&(at | 2 << 20).to_le_bytes());
        }
        b
    }

    #[test]
    fn texts_are_found_by_set_and_id() {
        let b = file(&[(0x0100, 0x35, "Body\nline"), (0x8101, 0x32, "Yes \u{e3d0}")]);
        let c = read(&b).unwrap();
        assert_eq!(c.len(), 2);
        assert_eq!(c.text(0x350100), Some("Body\nline"));
        assert_eq!(c.text(0x328101), Some("Yes \u{e3d0}"));
        assert_eq!(c.text(0x350101), None);
    }

    #[test]
    fn other_files_and_short_tables_are_refused() {
        assert!(read(b"L2D@0500").is_err());
        let mut b = file(&[(1, 0x32, "x")]);
        b[14] = 9;
        assert!(read(&b).is_err());
    }
}

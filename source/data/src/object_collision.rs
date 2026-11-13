//! Model object-collision tables (BAR type 23 in an mdlx), following the
//! public OpenKH ObjectCollision.cs (7a3b945c538d32c6a285128c98aefba093f52ceb):
//! an entry count, padding to 0x40, then 20-byte entries.
use std::io;

pub const HIT: u8 = 2;
/// Target shape (lock-on / talk camera fallback, FUN_1403be230).
pub const TARGET: u8 = 3;
/// Reaction-command shape (FUN_140407de0).
pub const REACTION: u8 = 5;
pub const ATTACK: u8 = 6;
/// Head shape (kind 0x11): camera mode 6's anchor and a script's head
/// position (FUN_1403b58c0).
pub const HEAD: u8 = 0x11;
pub const SPHERE: u8 = 3;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Entry {
    pub group: u8,
    /// HP pool hit (executable: damage index).
    pub parts: u8,
    /// Flinch height selector for HIT entries.
    pub argument: i16,
    pub kind: u8,
    pub shape: u8,
    pub bone: i16,
    pub position: [i16; 3],
    /// Height offset subtracted from the centre's (Y-down) Y.
    pub position_height: i16,
    pub radius: i16,
    pub height: i16,
}

/// The table's default group mask (u32 at +4): the groups whose shapes are
/// on unless a motion or script switches them (FUN_1403ba550's last test).
pub fn default_groups(bytes: &[u8]) -> io::Result<u32> {
    bytes
        .get(4..8)
        .map(|w| u32::from_le_bytes(w.try_into().unwrap()))
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "object collision header"))
}

/// The look bone's shape (FUN_1403e4f90, read as the object is built): its
/// +6 is the bone an event look (and the point look) turns.
pub const LOOK: u8 = 12;

/// FUN_1403e4f90: the first kind-12 entry whose group is on by default
/// (FUN_1403ba550's mask test) gives the look bone; none when the model has
/// no such entry (its object ignores event look-ats).
pub fn look_bone(bytes: &[u8]) -> io::Result<Option<usize>> {
    let groups = default_groups(bytes)?;
    Ok(read(bytes)?
        .into_iter()
        .find(|e| e.kind == LOOK && e.group < 32 && groups >> e.group & 1 != 0)
        .and_then(|e| usize::try_from(e.bone).ok()))
}

pub fn read(bytes: &[u8]) -> io::Result<Vec<Entry>> {
    let invalid = |m| io::Error::new(io::ErrorKind::InvalidData, m);
    let count = bytes
        .get(..4)
        .map(|w| i32::from_le_bytes(w.try_into().unwrap()))
        .ok_or_else(|| invalid("object collision header"))?;
    let count = usize::try_from(count).map_err(|_| invalid("negative collision count"))?;
    if count > 4096 || bytes.len() < 0x40 + count * 20 {
        return Err(invalid("object collision table truncated"));
    }
    let h = |b: &[u8], at: usize| i16::from_le_bytes([b[at], b[at + 1]]);
    Ok((0..count)
        .map(|i| {
            let e = &bytes[0x40 + i * 20..0x40 + (i + 1) * 20];
            Entry {
                group: e[0],
                parts: e[1],
                argument: h(e, 2),
                kind: e[4],
                shape: e[5],
                bone: h(e, 6),
                position: [h(e, 8), h(e, 10), h(e, 12)],
                position_height: h(e, 14),
                radius: h(e, 16),
                height: h(e, 18),
            }
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_synthetic_entries() {
        let mut b = vec![0u8; 0x40];
        b[0] = 1;
        let mut e = [0u8; 20];
        e[0] = 1;
        e[4] = ATTACK;
        e[5] = SPHERE;
        e[6] = 2;
        e[8..10].copy_from_slice(&(-40i16).to_le_bytes());
        e[16] = 40;
        b.extend(e);
        let t = read(&b).unwrap();
        assert_eq!(t[0].position, [-40, 0, 0]);
        assert_eq!((t[0].bone, t[0].radius, t[0].kind), (2, 40, ATTACK));
        assert!(read(&b[..0x40 + 10]).is_err());
    }

    #[test]
    fn the_look_bone_is_the_first_kind_12_entry_on_by_default() {
        let entry = |group: u8, kind: u8, bone: u8| {
            let mut e = [0u8; 20];
            e[0] = group;
            e[4] = kind;
            e[6] = bone;
            e
        };
        let mut b = vec![0u8; 0x40];
        b[0] = 3;
        // Groups 0 and 2 on.
        b[4] = 0b101;
        b.extend(entry(1, LOOK, 0x30));
        b.extend(entry(2, 20, 0x31));
        b.extend(entry(2, LOOK, 0x89));
        assert_eq!(look_bone(&b).unwrap(), Some(0x89));
        b[4] = 0b011;
        assert_eq!(look_bone(&b).unwrap(), Some(0x30));
        b[4] = 0;
        assert_eq!(look_bone(&b).unwrap(), None);
    }
}

//! Readers for the two type-42 (0x2a) entries of the course minigames' data
//! (`minigame/al_14.bar` and `minigame/eh_22.bar` share the layout).
//!
//! Entry 0 "MPOP" = the section list (FUN_14055c3d0 count, FUN_14055c3e0
//! walk). Entry 1 "TIAFPBIN" = the keyed node tree that drives the camera,
//! Sora and the carpet (FUN_140558340 cache, FUN_140558710 evaluation,
//! FUN_1405585e0 world lookup).

use std::fmt;

#[derive(Debug, Clone, PartialEq)]
pub enum ReadError {
    Magic(&'static str),
    /// The file holds no record of this kind.
    Empty(&'static str),
    Short {
        at: usize,
        need: usize,
        have: usize,
    },
    BadNodeSize {
        index: usize,
        size: u32,
    },
}

impl fmt::Display for ReadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ReadError::Magic(m) => write!(f, "missing magic {m}"),
            ReadError::Empty(m) => write!(f, "{m} holds no record"),
            ReadError::Short { at, need, have } => {
                write!(f, "short data at {at:#x}: need {need}, have {have}")
            }
            ReadError::BadNodeSize { index, size } => write!(f, "node {index} has size {size}"),
        }
    }
}

impl std::error::Error for ReadError {}

fn take(d: &[u8], at: usize, n: usize) -> Result<&[u8], ReadError> {
    d.get(at..at + n).ok_or(ReadError::Short {
        at,
        need: n,
        have: d.len(),
    })
}
fn u32_at(d: &[u8], at: usize) -> Result<u32, ReadError> {
    Ok(u32::from_le_bytes(take(d, at, 4)?.try_into().unwrap()))
}
fn i32_at(d: &[u8], at: usize) -> Result<i32, ReadError> {
    Ok(u32_at(d, at)? as i32)
}
fn f32_at(d: &[u8], at: usize) -> Result<f32, ReadError> {
    Ok(f32::from_bits(u32_at(d, at)?))
}

/// One MPOP section, 0x40 bytes plus 12 bytes per extra item.
#[derive(Debug, Clone, PartialEq)]
pub struct Section {
    /// +0x00 first path frame; the escape starts the section here [O 140548400].
    pub start: i32,
    /// +0x04 last path frame; frame >= end + 1.0 moves to the next section [O].
    pub end: i32,
    /// +0x08 node id used for every node lookup in this section (camera = sub 1,
    /// Sora = sub 2, carpet = sub 3). Ids 1 and 5 are the scripted sections
    /// (no steering) [O 140548860, 140548f00].
    pub node_id: u8,
    /// +0x09 always 1 in the installed file; no reader found [U].
    pub unk09: u8,
    /// +0x0a count of 12-byte items after the 0x40 bytes [O 14055c3e0].
    pub extra_count: u8,
    /// +0x0b [U] (0 in the file).
    pub unk0b: u8,
    /// +0x0c..+0x40 not read by any recovered routine [U]. File values:
    /// 80 80 80 00 | 00 ff 00 00 | 1000 | 10000 | zeros (looks like a fog
    /// colour and near/far pair [I]).
    pub rest: [u8; 0x34],
    /// The extra items, raw [U] (none in the installed file).
    pub extras: Vec<[u8; 12]>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Mpop {
    /// +0x04 (1 in the file) [O bytes].
    pub version: u32,
    pub sections: Vec<Section>,
}

// FUN_14055c3d0 (count at +8) and FUN_14055c3e0 (records from +0x10,
// each 0x40 + 12 * byte[+0xa]).
pub fn read_mpop(d: &[u8]) -> Result<Mpop, ReadError> {
    if take(d, 0, 4)? != b"MPOP" {
        return Err(ReadError::Magic("MPOP"));
    }
    let version = u32_at(d, 4)?;
    let count = u32_at(d, 8)? as usize;
    let mut at = 0x10;
    let mut sections = Vec::with_capacity(count.min(4096));
    for _ in 0..count {
        let base = take(d, at, 0x40)?;
        let extra_count = base[0x0a];
        let mut rest = [0u8; 0x34];
        rest.copy_from_slice(&base[0x0c..0x40]);
        let mut extras = Vec::with_capacity(extra_count as usize);
        for i in 0..extra_count as usize {
            let mut e = [0u8; 12];
            e.copy_from_slice(take(d, at + 0x40 + 12 * i, 12)?);
            extras.push(e);
        }
        sections.push(Section {
            start: i32_at(d, at)?,
            end: i32_at(d, at + 4)?,
            node_id: base[8],
            unk09: base[9],
            extra_count,
            unk0b: base[0x0b],
            rest,
            extras,
        });
        at += 0x40 + 12 * extra_count as usize;
    }
    Ok(Mpop { version, sections })
}

/// One key, 0x20 bytes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Key {
    /// +0x00 position as stored; the evaluator negates y and z [O 140558710].
    pub pos: [f32; 3],
    /// +0x0c bit 0: hold this key until the next one (no blend) [O].
    pub flags: u32,
    /// +0x10 Euler X, Y, Z (radians) as stored; y and z negated on use [O].
    pub rot: [f32; 3],
    /// +0x1c key time in path frames [O].
    pub time: f32,
}

/// One node: 0x10-byte header and `count` keys.
#[derive(Debug, Clone, PartialEq)]
pub struct Node {
    /// +0x00 id matched against Section::node_id [O 1405585e0].
    pub id: u8,
    /// +0x01 sub id: 0 tree root/course, 1 camera, 2 Sora, 3 carpet [O/D].
    pub sub: u8,
    /// +0x02 parent node index, 0xff = none [O].
    pub parent: u8,
    /// +0x03 bit 0: rotate about the pivot (0, -100, 0) [O 140558710].
    pub flags: u8,
    /// +0x08 equals the first key time in every node of the file; unread [U].
    pub start_time: f32,
    pub keys: Vec<Key>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Tiaf {
    /// +0x08 (0x401 in the file) [O bytes].
    pub version: u32,
    pub nodes: Vec<Node>,
}

// Layout read by FUN_140558340 (count at +0xc), FUN_140548310 (node walk by
// size at node+0xc) and FUN_140558710 (keys at node+0x10).
pub fn read_tiaf(d: &[u8]) -> Result<Tiaf, ReadError> {
    if take(d, 0, 8)? != b"TIAFPBIN" {
        return Err(ReadError::Magic("TIAFPBIN"));
    }
    let version = u32_at(d, 8)?;
    let count = u32_at(d, 0xc)? as usize;
    let mut at = 0x10;
    let mut nodes = Vec::with_capacity(count.min(4096));
    for index in 0..count {
        let h = take(d, at, 0x10)?;
        let key_count = i32_at(d, at + 4)?.max(0) as usize;
        let start_time = f32_at(d, at + 8)?;
        let size = u32_at(d, at + 0xc)?;
        let mut keys = Vec::with_capacity(key_count.min(1 << 16));
        for k in 0..key_count {
            let o = at + 0x10 + 0x20 * k;
            keys.push(Key {
                pos: [f32_at(d, o)?, f32_at(d, o + 4)?, f32_at(d, o + 8)?],
                flags: u32_at(d, o + 0xc)?,
                rot: [
                    f32_at(d, o + 0x10)?,
                    f32_at(d, o + 0x14)?,
                    f32_at(d, o + 0x18)?,
                ],
                time: f32_at(d, o + 0x1c)?,
            });
        }
        nodes.push(Node {
            id: h[0],
            sub: h[1],
            parent: h[2],
            flags: h[3],
            start_time,
            keys,
        });
        // The last node of the installed file stores size 0; the exe never
        // steps past the last node, so only a zero size there is accepted [D].
        let step = if size == 0 && index + 1 == count {
            0x10 + 0x20 * key_count as u32
        } else {
            size
        };
        if (step as usize) < 0x10 + 0x20 * key_count {
            return Err(ReadError::BadNodeSize { index, size });
        }
        at += step as usize;
    }
    Ok(Tiaf { version, nodes })
}

#[cfg(test)]
pub(crate) mod synth {
    //! Synthetic files built in the tests (no game bytes).
    pub fn mpop(sections: &[(i32, i32, u8)]) -> Vec<u8> {
        let mut d = b"MPOP".to_vec();
        d.extend(1u32.to_le_bytes());
        d.extend((sections.len() as u32).to_le_bytes());
        d.extend(0u32.to_le_bytes());
        for &(s, e, id) in sections {
            let mut r = vec![0u8; 0x40];
            r[0..4].copy_from_slice(&s.to_le_bytes());
            r[4..8].copy_from_slice(&e.to_le_bytes());
            r[8] = id;
            r[9] = 1;
            d.extend(r);
        }
        d
    }

    pub struct N {
        pub id: u8,
        pub sub: u8,
        pub parent: u8,
        pub flags: u8,
        pub keys: Vec<([f32; 3], u32, [f32; 3], f32)>,
    }

    pub fn tiaf(nodes: &[N], zero_last_size: bool) -> Vec<u8> {
        let mut d = b"TIAFPBIN".to_vec();
        d.extend(0x401u32.to_le_bytes());
        d.extend((nodes.len() as u32).to_le_bytes());
        for (i, n) in nodes.iter().enumerate() {
            let size = 0x10 + 0x20 * n.keys.len() as u32;
            d.extend([n.id, n.sub, n.parent, n.flags]);
            d.extend((n.keys.len() as i32).to_le_bytes());
            d.extend(n.keys.first().map_or(0.0f32, |k| k.3).to_le_bytes());
            let stored = if zero_last_size && i + 1 == nodes.len() {
                0
            } else {
                size
            };
            d.extend(stored.to_le_bytes());
            for k in &n.keys {
                for v in k.0 {
                    d.extend(v.to_le_bytes());
                }
                d.extend(k.1.to_le_bytes());
                for v in k.2 {
                    d.extend(v.to_le_bytes());
                }
                d.extend(k.3.to_le_bytes());
            }
        }
        d
    }
}

#[cfg(test)]
mod tests {
    use super::synth::*;
    use super::*;

    #[test]
    fn mpop_reads_sections() {
        let d = mpop(&[(0, 10, 1), (11, 20, 2)]);
        let m = read_mpop(&d).unwrap();
        assert_eq!(m.sections.len(), 2);
        assert_eq!(m.sections[1].start, 11);
        assert_eq!(m.sections[1].node_id, 2);
    }

    #[test]
    fn mpop_extra_items_are_stepped_over() {
        let mut d = mpop(&[(0, 10, 1)]);
        d[0x10 + 0x0a] = 1;
        d.extend([7u8; 12]);
        // second section after the extra item
        d[8] = 2;
        let mut r = vec![0u8; 0x40];
        r[0..4].copy_from_slice(&11i32.to_le_bytes());
        r[8] = 3;
        d.extend(r);
        let m = read_mpop(&d).unwrap();
        assert_eq!(m.sections[0].extras, vec![[7u8; 12]]);
        assert_eq!(m.sections[1].node_id, 3);
    }

    #[test]
    fn mpop_rejects_bad_magic_and_short() {
        assert_eq!(read_mpop(b"XPOP0000"), Err(ReadError::Magic("MPOP")));
        let d = mpop(&[(0, 10, 1)]);
        assert!(matches!(
            read_mpop(&d[..0x30]),
            Err(ReadError::Short { .. })
        ));
    }

    #[test]
    fn tiaf_reads_nodes_and_zero_last_size() {
        let nodes = [
            N {
                id: 1,
                sub: 0,
                parent: 0xff,
                flags: 0,
                keys: vec![([0.0; 3], 1, [0.0; 3], 0.0)],
            },
            N {
                id: 1,
                sub: 1,
                parent: 0,
                flags: 1,
                keys: vec![
                    ([1.0, 2.0, 3.0], 0, [0.0; 3], 0.0),
                    ([4.0, 5.0, 6.0], 0, [0.0; 3], 10.0),
                ],
            },
        ];
        let t = read_tiaf(&tiaf(&nodes, true)).unwrap();
        assert_eq!(t.version, 0x401);
        assert_eq!(t.nodes.len(), 2);
        assert_eq!(t.nodes[1].keys[1].pos, [4.0, 5.0, 6.0]);
        assert_eq!(t.nodes[1].flags, 1);
    }

    #[test]
    fn tiaf_rejects_zero_size_in_the_middle() {
        let nodes = [
            N {
                id: 1,
                sub: 0,
                parent: 0xff,
                flags: 0,
                keys: vec![([0.0; 3], 1, [0.0; 3], 0.0)],
            },
            N {
                id: 1,
                sub: 1,
                parent: 0,
                flags: 0,
                keys: vec![([0.0; 3], 1, [0.0; 3], 0.0)],
            },
        ];
        let mut d = tiaf(&nodes, false);
        d[0x10 + 0xc..0x10 + 0x10].copy_from_slice(&0u32.to_le_bytes());
        assert_eq!(
            read_tiaf(&d),
            Err(ReadError::BadNodeSize { index: 0, size: 0 })
        );
    }
}

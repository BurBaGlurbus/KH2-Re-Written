//! `menu/<lang>/mixdata.bar`: synthesis at the Moogle shops. A BAR of four
//! sub-files the shop loads at every open (FUN_14029f260 → FUN_140300d40);
//! FUN_1402f9b20(file, k) hands out sub-file k: 0 `reci`, 1 `cond`, 2 `leve`,
//! 3 `exp`. Each starts with a 16-byte header (magic, version 3, count at +8)
//! and its records follow.
use std::io;

fn invalid(m: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, m.to_owned())
}

const HEADER: usize = 0x10;

/// A recipe (`MIRE`, 0x20 bytes).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Recipe {
    /// +0: the recipe item (FD rows are "Dummy" items).
    pub id: u16,
    /// +2: 0 taught by the recipe item; 1..3 Free Development 1..3
    /// (synthesis flag bit 0..2).
    pub unlock: u8,
    /// +3: rank 0..3 = C, B, A, S.
    pub rank: u8,
    /// +4: the result, +6: the result with Serenity (0 none).
    pub item: u16,
    pub upgraded: u16,
    /// +8: up to six (material, count); the list ends at the first id <= 0.
    pub materials: Vec<(u16, u16)>,
}

/// A collection list row (`MICO`, 12 bytes).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Condition {
    pub text: u16,
    /// Kind 0: the item given. Kind 1: 0 Free Development 1, 1 FD 2, else
    /// the synthesis flag bit it sets (a shop unlock).
    pub reward: u16,
    /// +4: 0 an item reward, 1 an unlock.
    pub kind: u8,
    /// +5: 0..14 one type; 15 or 16 any; 17 types outside 9..=11; 18 inside.
    pub material_type: u8,
    /// +6: 0..3 one rank; 4 or 5 any.
    pub material_rank: u8,
    /// +7: 0 counts the sum of lifetime counts, else the kinds owned.
    pub count_kinds: u8,
    /// +8: the threshold (>=).
    pub count: i16,
    /// +0xa: the progress flag a shop unlock sets (73..96).
    pub flag: i16,
}

/// A Moogle level (`MILV`, 12 bytes).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Level {
    pub name: u16,
    pub description: u16,
    /// +4: the synthesis flag bit reaching it sets (level 0's is unused).
    pub bit: i32,
    /// +8: EXP needed.
    pub exp: u32,
}

/// `MIEX`, one 16-byte record.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Exp {
    /// EXP per material of rank 0..3.
    pub per_rank: [u16; 4],
    /// Bright Materials' EXP factor.
    pub bright: f32,
    /// The story flag that lets recipes be handed over, and the synthesis
    /// flag bit it sets.
    pub flag: u16,
    pub bit: u16,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct MixData {
    pub recipes: Vec<Recipe>,
    pub conditions: Vec<Condition>,
    pub levels: Vec<Level>,
    pub exp: Exp,
}

/// Sub-file `k`'s records: (count, records).
fn records<'a>(
    bar: &'a [u8],
    table: &crate::bar::BarInventory,
    k: usize,
    magic: &[u8; 4],
    size: usize,
) -> io::Result<Vec<&'a [u8]>> {
    let e = table
        .entries
        .get(k)
        .ok_or_else(|| invalid("mixdata sub-file missing"))?;
    let start = usize::try_from(e.offset).map_err(|_| invalid("mixdata sub-file absent"))?;
    let bytes = bar
        .get(start..start + e.size as usize)
        .ok_or_else(|| invalid("mixdata sub-file truncated"))?;
    if bytes.len() < HEADER || &bytes[..4] != magic {
        return Err(invalid("mixdata sub-file magic"));
    }
    let count = i32::from_le_bytes(bytes[8..12].try_into().unwrap()).max(0) as usize;
    let body = bytes
        .get(HEADER..HEADER + count * size)
        .ok_or_else(|| invalid("mixdata records truncated"))?;
    Ok(body.chunks_exact(size).collect())
}

fn h(r: &[u8], at: usize) -> u16 {
    u16::from_le_bytes([r[at], r[at + 1]])
}

fn w(r: &[u8], at: usize) -> u32 {
    u32::from_le_bytes(r[at..at + 4].try_into().unwrap())
}

pub fn read(bar: &[u8]) -> io::Result<MixData> {
    let table = crate::bar::read_bar(bar)?;
    let recipes = records(bar, &table, 0, b"MIRE", 0x20)?
        .into_iter()
        .map(|r| Recipe {
            id: h(r, 0),
            unlock: r[2],
            rank: r[3],
            item: h(r, 4),
            upgraded: h(r, 6),
            materials: (0..6)
                .map(|k| (h(r, 8 + 4 * k), h(r, 10 + 4 * k)))
                .take_while(|&(m, _)| (m as i16) > 0)
                .collect(),
        })
        .collect();
    let conditions = records(bar, &table, 1, b"MICO", 0xc)?
        .into_iter()
        .map(|r| Condition {
            text: h(r, 0),
            reward: h(r, 2),
            kind: r[4],
            material_type: r[5],
            material_rank: r[6],
            count_kinds: r[7],
            count: h(r, 8) as i16,
            flag: h(r, 0xa) as i16,
        })
        .collect();
    let levels = records(bar, &table, 2, b"MILV", 0xc)?
        .into_iter()
        .map(|r| Level {
            name: h(r, 0),
            description: h(r, 2),
            bit: w(r, 4) as i32,
            exp: w(r, 8),
        })
        .collect();
    let exp = records(bar, &table, 3, b"MIEX", 0x10)?
        .first()
        .map(|r| Exp {
            per_rank: [h(r, 0), h(r, 2), h(r, 4), h(r, 6)],
            bright: f32::from_le_bytes(r[8..12].try_into().unwrap()),
            flag: h(r, 0xc),
            bit: h(r, 0xe),
        })
        .ok_or_else(|| invalid("mixdata exp record missing"))?;
    Ok(MixData {
        recipes,
        conditions,
        levels,
        exp,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sub(magic: &[u8; 4], records: &[Vec<u8>]) -> Vec<u8> {
        let mut b = magic.to_vec();
        b.extend(3u32.to_le_bytes());
        b.extend((records.len() as i32).to_le_bytes());
        b.extend(0u32.to_le_bytes());
        for r in records {
            b.extend(r);
        }
        b
    }

    /// A generated BAR: two recipes, a condition, two levels and the exp row.
    fn synthetic() -> Vec<u8> {
        let mut r0 = vec![0u8; 0x20];
        r0[..2].copy_from_slice(&382u16.to_le_bytes());
        r0[3] = 1;
        r0[4..6].copy_from_slice(&5u16.to_le_bytes());
        r0[6..8].copy_from_slice(&6u16.to_le_bytes());
        r0[8..12].copy_from_slice(&[0x59, 1, 3, 0]);
        r0[12..16].copy_from_slice(&[0x49, 1, 1, 0]);
        let mut r1 = vec![0u8; 0x20];
        r1[..2].copy_from_slice(&453u16.to_le_bytes());
        r1[2] = 1;
        r1[4..6].copy_from_slice(&197u16.to_le_bytes());
        r1[8..12].copy_from_slice(&[0x59, 1, 5, 0]);
        // A 0xffff id ends the list too.
        r1[12..16].copy_from_slice(&[0xff, 0xff, 1, 0]);
        r1[16..20].copy_from_slice(&[0x49, 1, 1, 0]);
        let c = vec![0x6e, 0xbe, 4, 0, 0, 0x10, 5, 1, 5, 0, 73, 0];
        let level = |exp: u32, bit: i32| {
            let mut v = vec![0xd2, 0xbc, 0x64, 0xbe];
            v.extend(bit.to_le_bytes());
            v.extend(exp.to_le_bytes());
            v
        };
        let mut e = vec![2, 0, 3, 0, 4, 0, 5, 0];
        e.extend(2.0f32.to_le_bytes());
        e.extend(0x814u16.to_le_bytes());
        e.extend(10u16.to_le_bytes());
        let files = [
            sub(b"MIRE", &[r0, r1]),
            sub(b"MICO", &[c]),
            sub(b"MILV", &[level(0, -1), level(40, 3)]),
            sub(b"MIEX", &[e]),
        ];
        let mut bar = b"BAR\x01".to_vec();
        bar.extend(4u32.to_le_bytes());
        bar.extend([0u8; 8]);
        let mut at = 16 + 16 * files.len();
        for (f, name) in files.iter().zip([b"reci", b"cond", b"leve", b"exp\0"]) {
            bar.extend(45u16.to_le_bytes());
            bar.extend(0u16.to_le_bytes());
            bar.extend(name);
            bar.extend((at as i32).to_le_bytes());
            bar.extend((f.len() as u32).to_le_bytes());
            at += f.len();
        }
        for f in files {
            bar.extend(f);
        }
        bar
    }

    #[test]
    fn it_reads_every_sub_file() {
        let m = read(&synthetic()).unwrap();
        assert_eq!(m.recipes.len(), 2);
        let r = &m.recipes[0];
        assert_eq!(
            (r.id, r.unlock, r.rank, r.item, r.upgraded),
            (382, 0, 1, 5, 6)
        );
        assert_eq!(r.materials, vec![(345, 3), (329, 1)]);
        assert_eq!(m.recipes[1].materials, vec![(345, 5)]);
        let c = m.conditions[0];
        assert_eq!((c.text, c.reward, c.kind), (0xbe6e, 4, 0));
        assert_eq!(
            (c.material_type, c.material_rank, c.count_kinds),
            (0x10, 5, 1)
        );
        assert_eq!((c.count, c.flag), (5, 73));
        assert_eq!(m.levels[1].exp, 40);
        assert_eq!(m.levels[1].bit, 3);
        assert_eq!(m.levels[0].bit, -1);
        assert_eq!(m.exp.per_rank, [2, 3, 4, 5]);
        assert_eq!((m.exp.bright, m.exp.flag, m.exp.bit), (2.0, 0x814, 10));
    }

    #[test]
    fn it_refuses_a_wrong_magic_or_a_short_file() {
        let mut b = synthetic();
        let at = b.windows(4).position(|w| w == b"MICO").unwrap();
        b[at] = b'X';
        assert!(read(&b).is_err());
        assert!(read(b"BAR\x01").is_err());
    }
}

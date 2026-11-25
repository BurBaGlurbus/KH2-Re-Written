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
    // A short read panics, as the slice index did.
    crate::bytes::u16_le(r, at).expect("mixdata record in range")
}

fn w(r: &[u8], at: usize) -> u32 {
    // A short read panics, as the slice index did.
    crate::bytes::u32_le(r, at).expect("mixdata record in range")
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

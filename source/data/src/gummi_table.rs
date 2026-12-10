//! The Gummi flight's rank and treasure tables (`gumibattle/rank.bin`,
//! `gumibattle/treasure.bin`). Each is u32 version, u32 count and the
//! records from +8 (FUN_14014c780 reads them with the exe's own format
//! strings, "4c 16i 60c" and "2i 4c 1i 16c"). Also the Gummi menu's item
//! records (`gumimenu/menuentry.bar`) and its layout transitions
//! (`gumimenu/<lang>/gumimenu.bar` entry `0004`), and the flight's item table
//! (`gumibattle/item.bin`).

/// A rank.bin record (0x80 bytes): the thresholds of one route and level.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RankRow {
    /// 0..=8.
    pub route: u8,
    /// 1..=3.
    pub level: u8,
    /// What is ranked (FUN_140207400): 0 the medal value, 1 ships
    /// destroyed, 2 the score.
    pub kind: u8,
    /// The value that reaches rank n + 1 is `thresholds[n]`.
    pub thresholds: [i32; 16],
}

/// A treasure.bin record (0x20 bytes).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Treasure {
    /// The obtained bit (save +0x10f60, a bitset of u32 words).
    pub bit: u32,
    pub item: u32,
    pub route: u8,
    /// 1..=3, plus 100 for EX.
    pub level: u8,
    /// 0 for a rank prize, else the treasure's place in the stage.
    pub stage: u8,
    /// The prize slot of a rank prize, 0..=6.
    pub slot: u8,
    pub flag: u32,
}

fn records(bytes: &[u8], size: usize) -> Option<impl Iterator<Item = &[u8]>> {
    let count = u32::from_le_bytes(bytes.get(4..8)?.try_into().ok()?) as usize;
    let body = bytes.get(8..8 + count.checked_mul(size)?)?;
    Some(body.chunks_exact(size))
}

pub fn read_rank(bytes: &[u8]) -> Option<Vec<RankRow>> {
    records(bytes, 0x80)?
        .map(|r| {
            let mut thresholds = [0i32; 16];
            for (k, t) in thresholds.iter_mut().enumerate() {
                *t = i32::from_le_bytes(r[4 + k * 4..8 + k * 4].try_into().ok()?);
            }
            Some(RankRow {
                route: r[0],
                level: r[1],
                kind: r[2],
                thresholds,
            })
        })
        .collect()
}

pub fn read_treasure(bytes: &[u8]) -> Option<Vec<Treasure>> {
    records(bytes, 0x20)?
        .map(|r| {
            let word = |at: usize| u32::from_le_bytes(r[at..at + 4].try_into().unwrap());
            Some(Treasure {
                bit: word(0),
                item: word(4),
                route: r[8],
                level: r[9],
                stage: r[10],
                slot: r[11],
                flag: word(12),
            })
        })
        .collect()
}

/// A `gumibattle/item.bin` record (0x10 bytes; DAT_140af5908, loaded by
/// FUN_1402094d0): an item's id, its name (a `msg/<lang>/gumi.bar` message,
/// FUN_1402093c0) and its kind (+8), which picks its icon message
/// ([`item_icon_message`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GummiItem {
    pub id: u32,
    pub name: u32,
    pub kind: u8,
}

pub fn read_items(bytes: &[u8]) -> Option<Vec<GummiItem>> {
    records(bytes, 0x10)?
        .map(|r| {
            Some(GummiItem {
                id: u32::from_le_bytes(r[0..4].try_into().ok()?),
                name: u32::from_le_bytes(r[4..8].try_into().ok()?),
                kind: r[8],
            })
        })
        .collect()
}

/// FUN_140209340: the icon message (`gumi.bar`) an item's kind draws with;
/// an item missing from the table draws as kind -1.
pub fn item_icon_message(kind: Option<u8>) -> u32 {
    match kind {
        Some(9) => 0x467e,
        Some(10) => 0x467f,
        Some(11) => 0x4681,
        Some(12) => 0x4680,
        _ => 0x467d,
    }
}

/// A `menuentry.bar` record (0x100 bytes, one BAR entry per item id): what
/// one 2D menu item plays (gm::MENUITEM, FUN_140270e80).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MenuEntry {
    pub name: String,
    /// The 2LD it plays from (+0x40), e.g. "gummi_menu_lay".
    pub layout: String,
    /// The layout's sequence and texture (+0x60, +0x64).
    pub sequence: i32,
    pub texture: i32,
    /// Appear, loop and close while selected (+0x68..).
    pub selected: [i32; 3],
    /// Appear, loop and close otherwise (+0x74..).
    pub normal: [i32; 3],
    /// The message drawn at the loop group's IS_ACTIVE anchor (+0x80); -1
    /// none.
    pub text: i32,
}

fn name(bytes: &[u8]) -> String {
    let end = bytes.iter().position(|&b| b == 0).unwrap_or(bytes.len());
    String::from_utf8_lossy(&bytes[..end]).into_owned()
}

fn int(r: &[u8], at: usize) -> i32 {
    // A short read panics, as the slice index did.
    crate::bytes::i32_le(r, at).expect("gummi record in range")
}

impl MenuEntry {
    pub fn read(r: &[u8]) -> Option<Self> {
        let r = r.get(..0x84)?;
        Some(Self {
            name: name(&r[..0x40]),
            layout: name(&r[0x40..0x60]),
            sequence: int(r, 0x60),
            texture: int(r, 0x64),
            selected: [int(r, 0x68), int(r, 0x6c), int(r, 0x70)],
            normal: [int(r, 0x74), int(r, 0x78), int(r, 0x7c)],
            text: int(r, 0x80),
        })
    }
}

/// `menuentry.bar`: the records in BAR order, which is their id.
pub fn read_menu_entries(bar: &[u8]) -> Option<Vec<MenuEntry>> {
    let table = crate::bar::read_bar(bar).ok()?;
    table
        .entries
        .iter()
        .map(|e| {
            let at = usize::try_from(e.offset).ok()?;
            MenuEntry::read(bar.get(at..at + e.size as usize)?)
        })
        .collect()
}

/// A layout transition (FUN_140252e50): going from one menu screen to
/// another plays `scenes[0]`, then the last scene once it ends, and turns the
/// 3D background by `yaw` (clamped to ±2.05 rad) at `speed` a frame.
#[derive(Clone, Debug, PartialEq)]
pub struct Transition {
    pub layout: String,
    /// Screen names ("none", "top", "mission", ...).
    pub from: String,
    pub to: String,
    pub yaw: f32,
    pub speed: f32,
    pub scenes: Vec<i32>,
}

/// `gumimenu.bar` `0004`: u32 count, then 0x80-byte records.
pub fn read_transitions(bytes: &[u8]) -> Option<Vec<Transition>> {
    let count = u32::from_le_bytes(bytes.get(..4)?.try_into().ok()?) as usize;
    let body = bytes.get(4..4 + count.checked_mul(0x80)?)?;
    Some(
        body.as_chunks::<0x80>()
            .0
            .iter()
            .map(|r| Transition {
                layout: name(&r[..0x20]),
                from: name(&r[0x20..0x30]),
                to: name(&r[0x30..0x40]),
                yaw: f32::from_le_bytes(r[0x44..0x48].try_into().unwrap()),
                speed: f32::from_le_bytes(r[0x4c..0x50].try_into().unwrap()),
                scenes: r[0x50..]
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .map(|w| i32::from_le_bytes(*w))
                    .take_while(|&v| v >= 0)
                    .collect(),
            })
            .collect(),
    )
}

/// A digit font (`gumimenu.bar` `0005`, a BAR of six 0x80-byte "MENU"
/// records; FUN_14026aed0): the groups of the digits 0 to 9 on a sequence.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DigitStyle {
    pub layout: String,
    pub sequence: i16,
    pub texture: i16,
    pub digits: [i16; 10],
    /// +0x38 [I: what the width is read from].
    pub extra: i16,
}

pub fn read_digit_styles(bar: &[u8]) -> Option<Vec<DigitStyle>> {
    let table = crate::bar::read_bar(bar).ok()?;
    table
        .entries
        .iter()
        .map(|e| {
            let at = usize::try_from(e.offset).ok()?;
            let r = bar.get(at..at + 0x3a)?;
            let h = |o: usize| i16::from_le_bytes([r[o], r[o + 1]]);
            Some(DigitStyle {
                layout: name(&r[..0x20]),
                sequence: h(0x20),
                texture: h(0x22),
                digits: std::array::from_fn(|k| h(0x24 + 2 * k)),
                extra: h(0x38),
            })
        })
        .collect()
}

/// One `gumibattle/enemyparam.bin` record (64 bytes, "1i 1s 2c 1i 4c 1f 4c
/// 2f 1i 28c"; FUN_1401f27b0 loads it, FUN_1401f2720 finds a record by id).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EnemyParam {
    /// +0: the enemy's object id.
    pub object: i32,
    /// +0x10: the size scale (FUN_140212f80 scales the object by it).
    pub scale: f32,
    /// +0x20: the HP (obj+0x450): 0 never takes damage (FUN_140214190).
    pub hp: i32,
    /// The whole record (the scripts read bytes of it through obj+0x448).
    pub raw: [u8; 64],
}

pub fn read_enemyparam(bytes: &[u8]) -> Option<Vec<EnemyParam>> {
    records(bytes, 0x40)?
        .map(|r| {
            Some(EnemyParam {
                object: i32::from_le_bytes(r.get(0..4)?.try_into().ok()?),
                scale: f32::from_le_bytes(r.get(0x10..0x14)?.try_into().ok()?),
                hp: i32::from_le_bytes(r.get(0x20..0x24)?.try_into().ok()?),
                raw: r.get(..0x40)?.try_into().ok()?,
            })
        })
        .collect()
}

/// FUN_1401fb8b0's sum over a blueprint's blocks of one stat: each block's
/// kind (as `blueprint_hp` finds it) looks up its record of
/// `decogumiparam.bin` (FUN_1402064c0; "2i 11s 2c": the kind at +0, then
/// the stats), whose short at `offset` it adds. +0x12 is the pick-up reach
/// (FUN_140225ce0 into the HP's +0x48). The record size is the file's own
/// ((length - 8) / count). `None` when a block is outside the tables.
pub fn blueprint_stat(
    blueprint: &[u8],
    blockdata: &[u8],
    deco: &[u8],
    offset: usize,
) -> Option<i32> {
    let short = |b: &[u8], at: usize| -> Option<i16> {
        Some(i16::from_le_bytes(b.get(at..at + 2)?.try_into().ok()?))
    };
    let count = usize::try_from(short(blueprint, 8)?).ok()?
        + usize::try_from(short(blueprint, 0xa)?).ok()?;
    let at = u32::from_le_bytes(blueprint.get(0xd8..0xdc)?.try_into().ok()?) as usize;
    let blocks = u32::from_le_bytes(blockdata.get(..4)?.try_into().ok()?) as usize;
    let rows = u32::from_le_bytes(deco.get(4..8)?.try_into().ok()?) as usize;
    let size = deco.len().checked_sub(8)?.checked_div(rows)?;
    let stats: Vec<(i32, i16)> = records(deco, size)?
        .map(|r| {
            Some((
                i32::from_le_bytes(r.get(..4)?.try_into().ok()?),
                short(r, offset)?,
            ))
        })
        .collect::<Option<_>>()?;
    let mut sum = 0i32;
    for k in 0..count {
        let index = usize::from(*blueprint.get(at + 4 * k)?);
        if index >= blocks {
            return None;
        }
        let record = blockdata.get(4 + 0x80 * index..4 + 0x80 * (index + 1))?;
        let kind = i32::from(u16::from_le_bytes(record.get(2..4)?.try_into().ok()?));
        sum += stats
            .iter()
            .find(|r| r.0 == kind)
            .map_or(0, |r| i32::from(r.1));
    }
    Some(sum)
}

/// FUN_14052e5d0: a ship blueprint's HP. The blueprint (a `gumimenu/
/// planset.bin` entry, or a saved ship) counts its blocks at +8 and +0xa
/// and keeps them 4 bytes each from +0xd8's offset; each block's first byte
/// is a record of `gumimenu/gumiblockdata.bin` (0x80 bytes after a u32
/// count; FUN_1405293d0), whose +2 is the block's kind. The kind's
/// `gumibattle/decogumiparam.bin` record (0x40 bytes, FUN_140528c90) has
/// the HP at +4. A block of kind 0x269 makes the HP 1. `None` when a block
/// is outside the tables.
pub fn blueprint_hp(blueprint: &[u8], blockdata: &[u8], deco: &[u8]) -> Option<i32> {
    let short = |b: &[u8], at: usize| -> Option<i16> {
        Some(i16::from_le_bytes(b.get(at..at + 2)?.try_into().ok()?))
    };
    let count = usize::try_from(short(blueprint, 8)?).ok()?
        + usize::try_from(short(blueprint, 0xa)?).ok()?;
    let at = u32::from_le_bytes(blueprint.get(0xd8..0xdc)?.try_into().ok()?) as usize;
    let blocks = u32::from_le_bytes(blockdata.get(..4)?.try_into().ok()?) as usize;
    let kinds: Vec<(i32, i16)> = records(deco, 0x40)?
        .map(|r| {
            Some((
                i32::from_le_bytes(r.get(..4)?.try_into().ok()?),
                short(r, 4)?,
            ))
        })
        .collect::<Option<_>>()?;
    let mut hp = 0i32;
    for k in 0..count {
        let index = usize::from(*blueprint.get(at + 4 * k)?);
        if index >= blocks {
            return None;
        }
        let record = blockdata.get(4 + 0x80 * index..4 + 0x80 * (index + 1))?;
        let kind = i32::from(u16::from_le_bytes(record.get(2..4)?.try_into().ok()?));
        if kind == 0x269 {
            return Some(1);
        }
        hp += kinds
            .iter()
            .find(|r| r.0 == kind)
            .map_or(0, |r| i32::from(r.1));
    }
    Some(hp)
}

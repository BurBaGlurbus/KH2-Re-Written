//! World map tables: the `00progress.bin` entries `wmky`, `wldf`, `epsd`,
//! `wlds`, `link` and `dark`, the `land` entry of `70landing.bar` and
//! `00worldpoint.bin`. Each 00progress / landing table is a `u32` version
//! and a `u32` record count followed by fixed records; the exe's readers
//! (FUN_14038d070, FUN_1403df3c0, FUN_1403f0910, FUN_1403e3a00,
//! FUN_1403f0ff0, FUN_1403f0c90, FUN_1403f14f0) only swap them on
//! big-endian data, and the PC files are little-endian.
use std::io;

fn invalid(what: &'static str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, what)
}

fn u16_at(b: &[u8], at: usize) -> u16 {
    // Records are exact-size chunks, so this is in range.
    crate::bytes::u16_le(b, at).unwrap_or_default()
}

fn u32_at(b: &[u8], at: usize) -> u32 {
    // Records are exact-size chunks, so this is in range.
    crate::bytes::u32_le(b, at).unwrap_or_default()
}

/// The `{u32 version, u32 count}` header and `count` records of `size`
/// bytes from +8.
fn records<'a>(bytes: &'a [u8], size: usize, what: &'static str) -> io::Result<Vec<&'a [u8]>> {
    let count = bytes.get(4..8).map(|w| u32_at(w, 0)).ok_or(invalid(what))? as usize;
    let body = bytes
        .get(8..8 + count.checked_mul(size).ok_or(invalid(what))?)
        .ok_or(invalid(what))?;
    Ok(body.chunks_exact(size).collect())
}

/// A `wmky` record (0x10, "1i 6s"): a world and three `{flagA, flagB}`
/// story flag pairs; the world info panel counts the pairs whose first flag
/// is set (FUN_14038d330) and those with both set (FUN_14038d2c0).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VisitKeys {
    pub world: i32,
    pub pairs: [[u16; 2]; 3],
}

pub fn read_visit_keys(bytes: &[u8]) -> io::Result<Vec<VisitKeys>> {
    Ok(records(bytes, 0x10, "wmky truncated")?
        .into_iter()
        .map(|r| VisitKeys {
            world: u32_at(r, 0) as i32,
            pairs: [0, 1, 2].map(|k| [u16_at(r, 4 + k * 4), u16_at(r, 6 + k * 4)]),
        })
        .collect())
}

/// One world event script operation: `u16 op`, `u16 n`, `n` `u32`
/// arguments (stepped by FUN_1403fc730; FUN_1403deb40 uses each argument's
/// low half).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScriptOp {
    pub op: u16,
    pub args: Vec<u32>,
}

/// A `wldf` record (0x10, "4c 3i"): a world event.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WorldEvent {
    /// +0: event id (bit index of the save's world-event bits).
    pub id: u8,
    /// +1: 1 = not queued while story flag 0x102b is set (FUN_14039ac80).
    pub kind: u8,
    /// +2: order in which queued events play (FUN_14038da10).
    pub priority: u8,
    /// +4: the story flag that queues it (FUN_1403df1b0).
    pub trigger: u32,
    /// +8: the world map event played for it (0: none).
    pub event: u32,
    /// +0xc: script offset from the table start (0: none), decoded.
    pub script: Vec<ScriptOp>,
}

fn read_script(bytes: &[u8], mut at: usize) -> io::Result<Vec<ScriptOp>> {
    let mut ops = Vec::new();
    loop {
        let head = bytes
            .get(at..at + 4)
            .ok_or(invalid("wldf script truncated"))?;
        let op = u16_at(head, 0);
        if op == 0 {
            return Ok(ops);
        }
        let n = u16_at(head, 2) as usize;
        let args = bytes
            .get(at + 4..at + 4 + n * 4)
            .ok_or(invalid("wldf script truncated"))?
            .as_chunks::<4>()
            .0
            .iter()
            .map(|w| u32::from_le_bytes(*w))
            .collect();
        ops.push(ScriptOp { op, args });
        at += 4 + n * 4;
    }
}

pub fn read_world_events(bytes: &[u8]) -> io::Result<Vec<WorldEvent>> {
    records(bytes, 0x10, "wldf truncated")?
        .into_iter()
        .map(|r| {
            let offset = u32_at(r, 0xc) as usize;
            Ok(WorldEvent {
                id: r[0],
                kind: r[1],
                priority: r[2],
                trigger: u32_at(r, 4),
                event: u32_at(r, 8),
                script: if offset == 0 {
                    Vec::new()
                } else {
                    read_script(bytes, offset)?
                },
            })
        })
        .collect()
}

/// An `epsd` record (8, "1s 2c 2s"): an entry of a world's landing-menu
/// list, open while its bit is set in the save's episode bits.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Episode {
    pub bit: u16,
    pub world: u8,
    pub index: u8,
    /// System message ids: the row text and its help line (FUN_140392680).
    pub title: u16,
    pub help: u16,
}

pub fn read_episodes(bytes: &[u8]) -> io::Result<Vec<Episode>> {
    Ok(records(bytes, 8, "epsd truncated")?
        .into_iter()
        .map(|r| Episode {
            bit: u16_at(r, 0),
            world: r[2],
            index: r[3],
            title: u16_at(r, 4),
            help: u16_at(r, 6),
        })
        .collect())
}

/// A `wlds` record (4): where landing on a world without a touched world
/// point arrives, for the world record's landing set (FUN_1403e4190).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DefaultLanding {
    pub world: u8,
    pub set: u8,
    /// An area, or (≥ 0x33) a spawn id resolved by the world's spawn table
    /// (FUN_14039fbc0).
    pub area: u8,
    pub entrance: u8,
}

pub fn read_default_landings(bytes: &[u8]) -> io::Result<Vec<DefaultLanding>> {
    Ok(records(bytes, 4, "wlds truncated")?
        .into_iter()
        .map(|r| DefaultLanding {
            world: r[0],
            set: r[1],
            area: r[2],
            entrance: r[3],
        })
        .collect())
}

/// A condition of a `link` record: `kind` 1 story flag, 2 world-event bit,
/// 3 menu flag; 0 never holds.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Condition {
    pub kind: u16,
    pub id: u16,
}

/// A `link` record (0x3c, "2s 26s 1i"): `result` is set once `need` of the
/// 13 conditions hold (FUN_1403f0ea0).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Link {
    pub result: Condition,
    pub conditions: [Condition; 13],
    pub need: i32,
}

pub fn read_links(bytes: &[u8]) -> io::Result<Vec<Link>> {
    let condition = |r: &[u8], at: usize| Condition {
        kind: u16_at(r, at),
        id: u16_at(r, at + 2),
    };
    Ok(records(bytes, 0x3c, "link truncated")?
        .into_iter()
        .map(|r| Link {
            result: condition(r, 0),
            conditions: std::array::from_fn(|k| condition(r, 4 + k * 4)),
            need: u32_at(r, 0x38) as i32,
        })
        .collect())
}

/// A `dark` record (0x18, "2i 2d"): map draw groups switched on and off
/// for a draw-group set id (FUN_1403f0c00).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DrawGroupSet {
    pub id: i32,
    pub on: u64,
    pub off: u64,
}

pub fn read_draw_group_sets(bytes: &[u8]) -> io::Result<Vec<DrawGroupSet>> {
    Ok(records(bytes, 0x18, "dark truncated")?
        .into_iter()
        .map(|r| DrawGroupSet {
            id: u32_at(r, 0) as i32,
            on: u64::from_le_bytes(r[8..16].try_into().unwrap()),
            off: u64::from_le_bytes(r[16..24].try_into().unwrap()),
        })
        .collect())
}

/// A `land` record (4) of `70landing.bar`: a world point's cell in its
/// world's landing grid (FUN_140394550).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LandingCell {
    pub point: u8,
    pub world: u8,
    /// 1-based grid cell.
    pub cell: u8,
    /// Index of the thumbnail picture.
    pub picture: u8,
}

pub fn read_landing_cells(bytes: &[u8]) -> io::Result<Vec<LandingCell>> {
    Ok(records(bytes, 4, "land truncated")?
        .into_iter()
        .map(|r| LandingCell {
            point: r[0],
            world: r[1],
            cell: r[2],
            picture: r[3],
        })
        .collect())
}

/// A `00worldpoint.bin` record (4): a world point (save point) and where
/// landing on it arrives (FUN_1403f2070). The file has no header; the exe
/// searches 0x36 records (FUN_1403f2030).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WorldPoint {
    pub world: u8,
    pub area: u8,
    pub entrance: u8,
}

/// Records searched by FUN_1403f2030.
pub const WORLD_POINTS: usize = 0x36;

pub fn read_world_points(bytes: &[u8]) -> io::Result<Vec<WorldPoint>> {
    let body = bytes
        .get(..WORLD_POINTS * 4)
        .ok_or(invalid("00worldpoint truncated"))?;
    Ok(body
        .as_chunks::<4>()
        .0
        .iter()
        .map(|r| WorldPoint {
            world: r[0],
            area: r[1],
            entrance: r[2],
        })
        .collect())
}

/// `07localset.bin` (FUN_14039fc50 → `DAT_1429fb4a0`): per world (its n-th
/// BAR type-2 entry) the `{u16 program, u16 area}` records sorted by program
/// that FUN_14039fbc0 bsearches to place a jump by program id.
pub fn read_program_areas(bytes: &[u8]) -> io::Result<Vec<Vec<(u16, u16)>>> {
    let table = crate::bar::read_bar(bytes)?;
    let mut out = Vec::new();
    for e in table.entries.iter().filter(|e| e.entry_type == 2) {
        let body = bytes
            .get(e.offset as usize..e.offset as usize + e.size as usize)
            .ok_or(invalid("07localset entry outside the file"))?;
        let count = body
            .get(4..8)
            .map(|c| i32::from_le_bytes(c.try_into().unwrap()).max(0) as usize)
            .ok_or(invalid("07localset entry truncated"))?;
        let records = body
            .get(8..8 + count * 4)
            .ok_or(invalid("07localset records truncated"))?;
        out.push(
            records
                .as_chunks::<4>()
                .0
                .iter()
                .map(|r| {
                    (
                        u16::from_le_bytes([r[0], r[1]]),
                        u16::from_le_bytes([r[2], r[3]]),
                    )
                })
                .collect(),
        );
    }
    Ok(out)
}

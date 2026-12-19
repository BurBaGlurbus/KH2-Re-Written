//! A Gummi flight's stage file (`gumibattle/gm<route><level>.gbx`,
//! FUN_1401f6f70): "GBX_", u32 0x3c, the rail and the script sections as
//! {u32 offset, u32 bytes}, and the stage map's name at +0x40 (e.g.
//! `gumibattle/gm00.map`, FUN_1401e7d10). The rail (FUN_1401e8070) is 28-byte
//! points: position, rotation in radians and the distance along the rail so
//! far. The script section (FUN_1401efb50) starts with seven
//! {u32 offset, u32 count} table entries, offsets from the section's start.

use std::io;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RailPoint {
    pub position: [f32; 3],
    pub rotation: [f32; 3],
    /// Cumulative distance along the rail.
    pub distance: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Stage {
    /// The stage map's path in the packages.
    pub map: String,
    pub rail: Vec<RailPoint>,
    /// The script section's bytes and its seven tables (offset from the
    /// section's start, record count).
    pub script: Vec<u8>,
    pub tables: [(u32, u32); 7],
}

fn invalid(m: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, m)
}

fn word(b: &[u8], at: usize) -> io::Result<u32> {
    b.get(at..at + 4)
        .map(|w| u32::from_le_bytes([w[0], w[1], w[2], w[3]]))
        .ok_or_else(|| invalid("gbx truncated"))
}

fn float(b: &[u8], at: usize) -> io::Result<f32> {
    word(b, at).map(f32::from_bits)
}

/// The record size of a rail point.
pub const RAIL_POINT: usize = 28;

pub fn read(bytes: &[u8]) -> io::Result<Stage> {
    if bytes.get(..4) != Some(b"GBX_") {
        return Err(invalid("not a gbx"));
    }
    let section = |k: usize| -> io::Result<&[u8]> {
        let at = word(bytes, 8 + 8 * k)? as usize;
        let len = word(bytes, 12 + 8 * k)? as usize;
        bytes
            .get(
                at..at
                    .checked_add(len)
                    .ok_or_else(|| invalid("gbx section overflows"))?,
            )
            .ok_or_else(|| invalid("gbx section outside the file"))
    };
    let rail_bytes = section(0)?;
    if rail_bytes.len() % RAIL_POINT != 0 {
        return Err(invalid("gbx rail is not whole points"));
    }
    let rail = rail_bytes
        .as_chunks::<RAIL_POINT>()
        .0
        .iter()
        .map(|p| {
            Ok(RailPoint {
                position: [float(p, 0)?, float(p, 4)?, float(p, 8)?],
                rotation: [float(p, 12)?, float(p, 16)?, float(p, 20)?],
                distance: float(p, 24)?,
            })
        })
        .collect::<io::Result<Vec<_>>>()?;
    let script = section(1)?.to_vec();
    let mut tables = [(0, 0); 7];
    for (k, t) in tables.iter_mut().enumerate() {
        *t = (word(&script, 8 * k)?, word(&script, 8 * k + 4)?);
    }
    let name = bytes
        .get(0x40..0x60)
        .ok_or_else(|| invalid("gbx truncated"))?;
    let end = name.iter().position(|&b| b == 0).unwrap_or(name.len());
    Ok(Stage {
        map: String::from_utf8_lossy(&name[..end]).into_owned(),
        rail,
        script,
        tables,
    })
}

/// The stage file of a route 0..=8 and level 1..=3 (DAT_1405b4ca1: "abc").
pub fn path(route: u8, level: u8) -> String {
    let letter = ["a", "b", "c"][(level.clamp(1, 3) - 1) as usize];
    format!("gumibattle/gm{route:02}{letter}.gbx")
}

/// Script table 0: a zone (20 bytes, "2s 2f 1s 2c 2s"). FUN_1401ee780 starts
/// the zones in order of `distance` once the stage's distance reaches it,
/// unless `chained` (+0xe), which only another zone's end starts.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Zone {
    pub id: u16,
    /// +2: the id the spawn groups of this zone carry.
    pub group: u16,
    /// +4: the stage distance that starts it.
    pub distance: f32,
    /// +8: the stage distance that ends it (0: none).
    pub end: f32,
    /// +0xc: frames it lasts (0: no limit).
    pub duration: u16,
    pub chained: u8,
    pub flag: u8,
    /// +0x10 / +0x12: the zones its end starts (-1 none).
    pub next: [i16; 2],
}

/// Script table 1: a spawn group (0xb8 bytes). FUN_1401ec470 makes a
/// generator of each group whose `zone` is the zone's `group` and whose
/// difficulty range holds the game's.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SpawnGroup {
    /// +2: the zone's group id.
    pub zone: u16,
    /// +4: frames from the zone's start to its first wave.
    pub delay: u16,
    /// +8, +0x14: where and how the formation stands.
    pub position: [f32; 3],
    pub rotation: [f32; 3],
    /// +0x20: the place is on the rail's frame (FUN_1401eae80).
    pub rail_relative: u8,
    /// +0x21: frames between waves.
    pub wave_pause: u8,
    /// +0x22: waves.
    pub waves: u8,
    /// +0x23, +0x24: the difficulty range (FUN_140151ae0).
    pub difficulty: [u8; 2],
    /// +0x25: no wave starts by itself.
    pub held: u8,
    /// +0x26: the number of sub-generators.
    pub subs: u8,
    /// +0x27: the formation (FUN_1401ea880).
    pub formation: u8,
    /// +0x28: frames between two enemies of a wave.
    pub interval: u8,
    /// +6: the id of the path its enemies follow (script table 2), -1
    /// for none (FUN_1401ec330).
    pub path: i16,
    /// +0x40 + 0x28 k: the three slots' object ids and counts (+4).
    pub slots: [(i32, u8); 3],
    /// Each slot's parameters as an enemy of it gets them at obj+0x200
    /// (FUN_1401ef230 -> FUN_1401e74b0), from the slot's bytes: +0 = +8,
    /// +1 = +0x10, +2 = +0x11, +4 = +0xc, +8 = +0x14, +0xc..+0x14 =
    /// +0x18..+0x20, +0x14..+0x1c = +0x20..+0x28, +0x1c = +5 (a word).
    pub params: [[u8; 32]; 3],
}

/// FUN_1401ef230's block for one 0x28-byte slot.
fn slot_params(slot: &[u8]) -> [u8; 32] {
    let mut p = [0u8; 32];
    p[0] = slot[8];
    p[1] = slot[0x10];
    p[2] = slot[0x11];
    p[4..8].copy_from_slice(&slot[0xc..0x10]);
    p[8..0xc].copy_from_slice(&slot[0x14..0x18]);
    p[0xc..0x1c].copy_from_slice(&slot[0x18..0x28]);
    p[0x1c] = slot[5];
    p
}

impl SpawnGroup {
    /// The enemies of one wave (the slots' counts).
    pub fn wave_size(&self) -> usize {
        self.slots.iter().map(|s| usize::from(s.1)).sum()
    }

    /// The object of the `n`th enemy of a wave (FUN_1401ef230's slot walk).
    pub fn object(&self, mut n: usize) -> Option<i32> {
        for &(object, count) in &self.slots {
            if n < usize::from(count) {
                return Some(object);
            }
            n -= usize::from(count);
        }
        None
    }
}

/// Script table 2: an enemy path (gb::PATH, FUN_1401efb50): a 0x1c-byte
/// header "2s 1i 3f 2i" then its points (0x14 bytes: place, distance along
/// the path, a speed scale) and their up vectors (0xc bytes, at +0x1c plus
/// the header's +0x14).
#[derive(Clone, Debug, PartialEq)]
pub struct Path {
    /// +0: the id spawn groups name (+6).
    pub id: u16,
    /// +4: bit 0 on the rail's frame (FUN_1401ef5b0 -> FUN_1401e7580), bit
    /// 1 the distance walks the curve (FUN_1401ef650).
    pub flags: u32,
    /// +8: added to every place on the path. FUN_1401eb500 also reads it as
    /// the point before the first.
    pub offset: [f32; 3],
    /// (x, y, z, distance, speed scale).
    pub points: Vec<[f32; 5]>,
    pub ups: Vec<[f32; 3]>,
}

/// Script tables 3 to 6: a zone's cue (16 bytes). FUN_1401ec470 makes one
/// object of each cue whose `zone` is the starting zone's `group`:
/// - table 3, gb::CAMERAC (FUN_1401ee3f0): a scripted view turn to `kind`
///   (0 behind, 1 front, 2 and 3 the sides), the opposite turn taken the
///   change's way unless `sub`; within the level range only;
/// - table 4, gb::ALERT (FUN_1401f4370/4320/43c0/4410): the HUD's warning of
///   that turn; within the level range only;
/// - table 5, gb::FADEC: a screen fade, `kind` 0 in or 1 out, `sub` 0 white
///   or 1 black, over `value` (a float) frames;
/// - table 6, gb::EX: effect `kind` at the ship (FUN_140217c20) when not 0,
///   and sound `value` (a u32, FUN_140212650) when above 0.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cue {
    /// +0.
    pub id: u16,
    /// +2: the zone's group id.
    pub zone: u16,
    /// +4.
    pub kind: u8,
    /// +5.
    pub sub: u8,
    /// +6, +7: the level range (FUN_140151ae0), tables 3 and 4.
    pub levels: [u8; 2],
    /// +8.
    pub value: u32,
}

fn table(stage: &Stage, k: usize, size: usize) -> impl Iterator<Item = &[u8]> {
    let (at, count) = stage.tables[k];
    stage
        .script
        .get(at as usize..)
        .unwrap_or(&[])
        .chunks_exact(size)
        .take(count as usize)
}

fn u16_at(b: &[u8], at: usize) -> u16 {
    u16::from_le_bytes([b[at], b[at + 1]])
}

fn f32_at(b: &[u8], at: usize) -> f32 {
    f32::from_le_bytes([b[at], b[at + 1], b[at + 2], b[at + 3]])
}

impl Stage {
    /// Script table 0.
    pub fn zones(&self) -> Vec<Zone> {
        table(self, 0, 20)
            .map(|r| Zone {
                id: u16_at(r, 0),
                group: u16_at(r, 2),
                distance: f32_at(r, 4),
                end: f32_at(r, 8),
                duration: u16_at(r, 0xc),
                chained: r[0xe],
                flag: r[0xf],
                next: [u16_at(r, 0x10) as i16, u16_at(r, 0x12) as i16],
            })
            .collect()
    }

    /// Script table 2 (variable-length records, walked as FUN_1401efb50
    /// does: the next starts 0x1c + 0x20 per point further on).
    pub fn paths(&self) -> Vec<Path> {
        let (mut at, count) = (self.tables[2].0 as usize, self.tables[2].1);
        let s = &self.script;
        let mut out = Vec::new();
        for _ in 0..count {
            let Some(head) = s.get(at..at + 0x1c) else {
                break;
            };
            let n = usize::from(u16_at(head, 2));
            let ups_at = at
                + 0x1c
                + u32::from_le_bytes([head[0x14], head[0x15], head[0x16], head[0x17]]) as usize;
            let (Some(points), Some(ups)) = (
                s.get(at + 0x1c..at + 0x1c + 0x14 * n),
                s.get(ups_at..ups_at + 0xc * n),
            ) else {
                break;
            };
            out.push(Path {
                id: u16_at(head, 0),
                flags: u32::from_le_bytes([head[4], head[5], head[6], head[7]]),
                offset: [f32_at(head, 8), f32_at(head, 0xc), f32_at(head, 0x10)],
                points: points
                    .as_chunks::<0x14>()
                    .0
                    .iter()
                    .map(|p| std::array::from_fn(|k| f32_at(p, 4 * k)))
                    .collect(),
                ups: ups
                    .as_chunks::<0xc>()
                    .0
                    .iter()
                    .map(|p| std::array::from_fn(|k| f32_at(p, 4 * k)))
                    .collect(),
            });
            at += 0x1c + 0x20 * n;
        }
        out
    }

    /// Script table `k` (3 to 6): the zones' cues.
    pub fn cues(&self, k: usize) -> Vec<Cue> {
        table(self, k, 16)
            .map(|r| Cue {
                id: u16_at(r, 0),
                zone: u16_at(r, 2),
                kind: r[4],
                sub: r[5],
                levels: [r[6], r[7]],
                value: u32::from_le_bytes([r[8], r[9], r[10], r[11]]),
            })
            .collect()
    }

    /// Script table 1.
    pub fn spawn_groups(&self) -> Vec<SpawnGroup> {
        table(self, 1, 0xb8)
            .map(|r| SpawnGroup {
                zone: u16_at(r, 2),
                delay: u16_at(r, 4),
                path: u16_at(r, 6) as i16,
                position: [f32_at(r, 8), f32_at(r, 0xc), f32_at(r, 0x10)],
                rotation: [f32_at(r, 0x14), f32_at(r, 0x18), f32_at(r, 0x1c)],
                rail_relative: r[0x20],
                wave_pause: r[0x21],
                waves: r[0x22],
                difficulty: [r[0x23], r[0x24]],
                held: r[0x25],
                subs: r[0x26],
                formation: r[0x27],
                interval: r[0x28],
                slots: std::array::from_fn(|k| {
                    let at = 0x40 + 0x28 * k;
                    (
                        i32::from_le_bytes([r[at], r[at + 1], r[at + 2], r[at + 3]]),
                        r[at + 4],
                    )
                }),
                params: std::array::from_fn(|k| {
                    let at = 0x40 + 0x28 * k;
                    slot_params(&r[at..at + 0x28])
                }),
            })
            .collect()
    }
}

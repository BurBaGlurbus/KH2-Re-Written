//! The Gummi Ship's body built from its plan's blocks (MODEL_GUMI,
//! FUN_140529ac0, called by FUN_1402061d0 for the ship and its two Teeny
//! ships, FUN_1401fa590).
//!
//! Each block of the plan's first list (+0x08 entries at +0xd8) whose
//! table record (`gumimenu/gumiblockdata.bin`) has a kind (+0x08) of 3 or
//! less is a shape of `gumimenu/attachdata.bar`, named at the record's
//! +0x3c. The game places the shape in the plan's 10x10x10 grid with the
//! entry's turn and mirror, welds its corners to those of the blocks in the
//! 26 cells around it, hides the faces two blocks share, and lays the
//! result out as one triangle strip per colour (material) group.
//!
//! The units are the engine's (Y down); a cell is 10 wide.

/// A cell's width (DAT_140623bb4).
pub const CELL: f32 = 10.;
/// Half a cell (DAT_140623b98).
const HALF: f32 = 5.;
/// Corners this close (squared distance, DAT_1406239f8) are one.
const WELD: f32 = 0.1;
/// The strip flag of a corner that draws no triangle.
pub const NO_TRIANGLE: u16 = 0x10;

/// The 26 cells around a cell (DAT_140600520).
const AROUND: [[i32; 3]; 26] = [
    [-1, -1, 1],
    [0, -1, 1],
    [1, -1, 1],
    [-1, 0, 1],
    [0, 0, 1],
    [1, 0, 1],
    [-1, 1, 1],
    [0, 1, 1],
    [1, 1, 1],
    [-1, -1, 0],
    [0, -1, 0],
    [1, -1, 0],
    [-1, 0, 0],
    [1, 0, 0],
    [-1, 1, 0],
    [0, 1, 0],
    [1, 1, 0],
    [-1, -1, -1],
    [0, -1, -1],
    [1, -1, -1],
    [-1, 0, -1],
    [0, 0, -1],
    [1, 0, -1],
    [-1, 1, -1],
    [0, 1, -1],
    [1, 1, -1],
];

/// The six directions a block's turn byte picks from (0..5; 6 and 7 keep
/// the identity's row): DAT_140623cc0, DAT_1405b4a20, DAT_140623cb0,
/// DAT_1405b7220, DAT_140623ce0, DAT_1405abfd0.
const DIRECTIONS: [[f32; 3]; 6] = [
    [0., 1., 0.],
    [0., -1., 0.],
    [1., 0., 0.],
    [-1., 0., 0.],
    [0., 0., 1.],
    [0., 0., -1.],
];

fn u16_at(b: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_le_bytes(b.get(at..at + 2)?.try_into().ok()?))
}

fn i16_at(b: &[u8], at: usize) -> Option<i16> {
    Some(i16::from_le_bytes(b.get(at..at + 2)?.try_into().ok()?))
}

fn u32_at(b: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(b.get(at..at + 4)?.try_into().ok()?))
}

fn f32_at(b: &[u8], at: usize) -> Option<f32> {
    Some(f32::from_le_bytes(b.get(at..at + 4)?.try_into().ok()?))
}

/// A BAR's entries as (name, bytes).
pub fn bar_entries(b: &[u8]) -> Option<Vec<([u8; 4], &[u8])>> {
    if b.get(..3)? != b"BAR" {
        return None;
    }
    let n = usize::try_from(u32_at(b, 4)?).ok()?;
    (0..n)
        .map(|k| {
            let at = 0x10 + k * 0x10;
            let name: [u8; 4] = b.get(at + 4..at + 8)?.try_into().ok()?;
            let (off, size) = (u32_at(b, at + 8)? as usize, u32_at(b, at + 12)? as usize);
            Some((name, b.get(off..off + size)?))
        })
        .collect()
}

/// One corner of the body's strip.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Corner {
    /// Into `Body::positions`.
    pub position: u16,
    /// The shape's normal turned with the block (w = 0).
    pub normal: [f32; 3],
    /// The texture coordinate, 4096 to the texture's width or height.
    pub uv: [i16; 2],
    /// The strip flag: 0x10 none, 0x20 and 0x30 a triangle each way.
    pub flag: u16,
    /// The plan's colour group (0..15), the texture it is drawn with.
    pub material: u8,
}

/// A built body: the welded corners' places and the strip.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Body {
    pub positions: Vec<[f32; 3]>,
    pub strip: Vec<Corner>,
}

impl Body {
    /// The strip's triangles as indices into `strip`, with their material:
    /// a corner flagged 0x20 draws (it, the one two back, the one before),
    /// 0x30 the other way round (the order the map reader takes them in).
    pub fn triangles(&self) -> Vec<(u8, [usize; 3])> {
        let mut out = Vec::new();
        for (i, c) in self.strip.iter().enumerate().skip(2) {
            match c.flag {
                0x20 => out.push((c.material, [i, i - 2, i - 1])),
                0x30 => out.push((c.material, [i, i - 1, i - 2])),
                _ => {}
            }
        }
        out
    }
}

/// A row-vector 4x4 matrix (v' = v * M).
type Matrix = [[f32; 4]; 4];

fn identity() -> Matrix {
    let mut m = [[0.; 4]; 4];
    for (i, row) in m.iter_mut().enumerate() {
        row[i] = 1.;
    }
    m
}

/// FUN_14013f900: v * M.
fn apply(m: &Matrix, v: [f32; 4]) -> [f32; 4] {
    std::array::from_fn(|j| (0..4).map(|i| v[i] * m[i][j]).sum())
}

/// FUN_140142120: a x b.
fn cross(a: [f32; 4], b: [f32; 4]) -> [f32; 4] {
    [
        a[1] * b[2] - b[1] * a[2],
        b[0] * a[2] - a[0] * b[2],
        a[0] * b[1] - b[0] * a[1],
        0.,
    ]
}

/// One side's list of a shape: the corners that meet a neighbour (u16
/// shape corner indices) and its strip records (0x18 bytes each).
struct Side<'a> {
    attach: Vec<u16>,
    records: &'a [u8],
}

/// An `attachdata.bar` shape: +0x00 corner count, +0x04 its offset (four
/// floats each); six sides from +0x08, each (attach count, offset, record
/// count, offset); the body's own list at +0x68.
struct Shape<'a> {
    corners: Vec<[f32; 3]>,
    sides: Vec<Side<'a>>,
}

impl<'a> Shape<'a> {
    fn read(b: &'a [u8]) -> Option<Self> {
        let n = u32_at(b, 0)? as usize;
        let at = u32_at(b, 4)? as usize;
        let corners = (0..n)
            .map(|k| {
                let p = at + k * 0x10;
                Some([f32_at(b, p)?, f32_at(b, p + 4)?, f32_at(b, p + 8)?])
            })
            .collect::<Option<Vec<_>>>()?;
        let sides = (0..7)
            .map(|s| {
                let h = 8 + 16 * s;
                let (an, aat) = (u32_at(b, h)? as usize, u32_at(b, h + 4)? as usize);
                let (rn, rat) = (u32_at(b, h + 8)? as usize, u32_at(b, h + 12)? as usize);
                Some(Side {
                    attach: (0..an)
                        .map(|k| u16_at(b, aat + 2 * k))
                        .collect::<Option<Vec<_>>>()?,
                    records: b.get(rat..rat + rn * 0x18)?,
                })
            })
            .collect::<Option<Vec<_>>>()?;
        Some(Self { corners, sides })
    }
}

/// A side's key for the shared-face test: its welded corners (sorted) and
/// the strip corners it laid down.
struct Key {
    corners: Vec<u16>,
    first: usize,
    count: usize,
}

/// FUN_140529ac0's geometry: the body of `plan` (a plan's bytes, as
/// planinfo.bar or a saved ship keep them) from `blocks`
/// (`gumiblockdata.bin`) and `shapes` (`attachdata.bar`). None when the
/// plan has no blocks, as the game's.
pub fn build(plan: &[u8], blocks: &[u8], shapes: &[u8]) -> Option<Body> {
    let plain = i16_at(plan, 8)?;
    if plain < 1 && i16_at(plan, 0xa)? < 1 {
        return None;
    }
    let shapes = bar_entries(shapes)?;
    let shape = |name: &[u8]| {
        shapes
            .iter()
            .find(|(n, _)| n.as_slice() == name)
            .and_then(|(_, b)| Shape::read(b))
    };
    let block_count = usize::try_from(u32_at(blocks, 0)?).ok()?;
    let record =
        |k: usize| (k < block_count).then(|| blocks.get(4 + k * 0x80..4 + (k + 1) * 0x80))?;
    // The grid's origin: +0x02's low nibbles and the signed bytes at +0x04.
    let centre = u16_at(plan, 2)?;
    let origin: [f32; 3] = std::array::from_fn(|a| {
        let n = i32::from(plan[4 + a] as i8) + i32::from((centre >> (4 * a)) & 0xf);
        HALF - n as f32 * HALF
    });
    let entries = u32_at(plan, 0xd8)? as usize;
    let groups = u32_at(plan, 0xe0)? as usize;

    let mut body = Body::default();
    // Each cell's welded corners, in its block's shape order.
    let mut cells: Vec<Vec<u16>> = vec![Vec::new(); 1000];
    let mut keys: Vec<Key> = Vec::new();
    for group in 0..16u8 {
        for k in 0..plain.max(0) as usize {
            if *plan.get(groups + k)? != group {
                continue;
            }
            let entry = plan.get(entries + 4 * k..entries + 4 * k + 4)?;
            let place = u16::from_le_bytes([entry[2], entry[3]]);
            let cell = [place & 0xf, (place >> 4) & 0xf, (place >> 8) & 0xf].map(i32::from);
            let index = |c: [i32; 3]| {
                c.iter()
                    .all(|v| (0..10).contains(v))
                    .then(|| (c[0] + (c[1] + c[2] * 10) * 10) as usize)
            };
            let Some(own) = index(cell) else {
                continue;
            };
            // FUN_140528fb0 by the entry's record's id finds that record.
            let Some(rec) = record(usize::from(entry[0])) else {
                continue;
            };
            if rec[8] > 3 {
                continue;
            }
            let name = &rec[0x3c..0x40];
            let Some(shape) = shape(name) else {
                continue;
            };

            // The mirror (bits 12..14) scales rows 0..2; an odd count of
            // mirrors turns the strip's winding.
            let mut m = identity();
            let mut flipped = false;
            for (a, row) in m.iter_mut().take(3).enumerate() {
                if place & (0x1000 << a) != 0 {
                    flipped = !flipped;
                    for v in row {
                        *v = -*v;
                    }
                }
            }
            // FUN_1405299a0: the turn (bits 6..7 of +1) picks an offset from
            // the record's +0x28 table (three floats after 8 bytes).
            let turn = usize::from(entry[1] >> 6);
            let off = u32_at(rec, 0x28)?;
            if off != u32::MAX {
                let at = off as usize + 8 + turn * 12;
                for (a, v) in m[3].iter_mut().take(3).enumerate() {
                    *v += f32_at(blocks, at + 4 * a).unwrap_or(0.);
                }
            }
            // Rows 1 and 2 of the turn from +1's bits 3..5 and 0..2; row 0
            // their cross product.
            let mut r = identity();
            if let Some(d) = DIRECTIONS.get(usize::from((entry[1] >> 3) & 7)) {
                r[1] = [d[0], d[1], d[2], 0.];
            }
            if let Some(d) = DIRECTIONS.get(usize::from(entry[1] & 7)) {
                r[2] = [d[0], d[1], d[2], 0.];
            }
            r[0] = cross(r[1], r[2]);
            let mut m: Matrix = std::array::from_fn(|i| apply(&r, m[i]));
            // The cell's place; a block of more than one cell (+9..+0xb)
            // moves by half its turned size less half a cell
            // (FUN_140529470, FUN_1405290d0).
            let mut at: [f32; 3] = std::array::from_fn(|a| cell[a] as f32 * CELL + origin[a]);
            if rec[9..12] != [1, 1, 1] {
                let size = [
                    f32::from(rec[9]) * CELL,
                    f32::from(rec[10]) * CELL,
                    f32::from(rec[11]) * CELL,
                    0.,
                ];
                let s = apply(&m, size);
                for a in 0..3 {
                    at[a] += s[a].abs() * 0.5 - HALF;
                }
            }
            for a in 0..3 {
                m[3][a] += at[a];
            }

            // Weld each corner to one already in a cell around it.
            let mut welded = Vec::with_capacity(shape.corners.len());
            for c in &shape.corners {
                let p = apply(&m, [c[0], c[1], c[2], 1.]);
                let found = AROUND.iter().find_map(|d| {
                    let n = index([cell[0] + d[0], cell[1] + d[1], cell[2] + d[2]])?;
                    cells[n].iter().copied().find(|&i| {
                        let q = body.positions[usize::from(i)];
                        (0..3).map(|a| (p[a] - q[a]).powi(2)).sum::<f32>() <= WELD
                    })
                });
                welded.push(match found {
                    Some(i) => i,
                    None => {
                        body.positions.push([p[0], p[1], p[2]]);
                        u16::try_from(body.positions.len() - 1).ok()?
                    }
                });
            }
            cells[own] = welded.clone();

            for (s, side) in shape.sides.iter().enumerate() {
                let first = body.strip.len();
                for r in side.records.as_chunks::<0x18>().0 {
                    let corner = usize::from(u16_at(r, 0)?);
                    let mut flag = u16_at(r, 2)?;
                    if flipped {
                        flag = match flag {
                            0x20 => 0x30,
                            0x30 => 0x20,
                            f => f,
                        };
                    }
                    let n = apply(&m, [f32_at(r, 8)?, f32_at(r, 12)?, f32_at(r, 16)?, 0.]);
                    body.strip.push(Corner {
                        position: *welded.get(corner)?,
                        normal: [n[0], n[1], n[2]],
                        uv: [i16_at(r, 4)?, i16_at(r, 6)?],
                        flag,
                        material: group,
                    });
                }
                if s < 6 {
                    let mut corners = side
                        .attach
                        .iter()
                        .map(|&c| welded.get(usize::from(c)).copied())
                        .collect::<Option<Vec<_>>>()?;
                    corners.sort_unstable();
                    keys.push(Key {
                        corners,
                        first,
                        count: body.strip.len() - first,
                    });
                }
            }
        }
    }

    // Two sides on the same welded corners face each other: both are
    // hidden, and the later one is not matched again.
    for a in 0..keys.len() {
        if keys[a].corners.is_empty() {
            continue;
        }
        for b in a + 1..keys.len() {
            if keys[b].corners.is_empty() || keys[a].corners != keys[b].corners {
                continue;
            }
            for k in [a, b] {
                let (first, count) = (keys[k].first, keys[k].count);
                for c in &mut body.strip[first..first + count] {
                    c.flag = NO_TRIANGLE;
                }
            }
            keys[b].corners.clear();
        }
    }

    // A corner is dropped when it and the next two draw nothing (the last
    // three always stay), then the trailing ones that draw nothing.
    let n = body.strip.len();
    let none = |i: usize| body.strip.get(i).is_some_and(|c| c.flag == NO_TRIANGLE);
    let kept: Vec<Corner> = (0..n)
        .filter(|&i| i + 3 >= n || !(none(i) && none(i + 1) && none(i + 2)))
        .map(|i| body.strip[i])
        .collect();
    body.strip = kept;
    while body.strip.last().is_some_and(|c| c.flag == NO_TRIANGLE) {
        body.strip.pop();
    }
    Some(body)
}

/// A block of the plan's second list: a part with a model of its own (a
/// gun, an engine, a wing), made as its object (FUN_1402061d0 loads each
/// with FUN_1401e23d0; FUN_140205c20 makes and places it).
#[derive(Clone, Debug, PartialEq)]
pub struct Part {
    /// The object's id (`50gumientry.bin`), the record's +0x02.
    pub object: u16,
    /// Its place on the ship, a row-vector matrix in the plan's grid
    /// (FUN_14052e940).
    pub matrix: [[f32; 4]; 4],
    /// The colour group whose texture it takes (+0xe0 table,
    /// FUN_14052e420).
    pub group: u8,
    /// An odd count of mirrors (FUN_14052fc70): its faces turn round.
    pub mirrored: bool,
}

/// The plan's second-list parts (+0x0a entries after the first list's),
/// each placed as FUN_14052e940 does: the turn from +1's bits 0..5, the
/// mirror (bits 12..14) scaling rows 0..2, then at the cell (times 10)
/// plus half the turned size, plus the turn offset of +1's bits 6..7
/// turned, less the grid's origin (+0x02's nibbles and +0x04..+0x06, five
/// each).
pub fn parts(plan: &[u8], blocks: &[u8]) -> Option<Vec<Part>> {
    let first = usize::try_from(i16_at(plan, 8)?.max(0)).ok()?;
    let count = usize::try_from(i16_at(plan, 0xa)?.max(0)).ok()?;
    let block_count = usize::try_from(u32_at(blocks, 0)?).ok()?;
    let entries = u32_at(plan, 0xd8)? as usize;
    let groups = u32_at(plan, 0xe0)? as usize;
    let centre = u16_at(plan, 2)?;
    let origin: [f32; 3] = std::array::from_fn(|a| {
        let n = i32::from(plan[4 + a] as i8) + i32::from((centre >> (4 * a)) & 0xf);
        -(n as f32) * HALF
    });
    let mut out = Vec::with_capacity(count);
    for k in first..first + count {
        let entry = plan.get(entries + 4 * k..entries + 4 * k + 4)?;
        let index = usize::from(entry[0]);
        if index >= block_count {
            continue;
        }
        let rec = blocks.get(4 + index * 0x80..4 + (index + 1) * 0x80)?;
        let place = u16::from_le_bytes([entry[2], entry[3]]);
        // FUN_1402566b0: rows 1 and 2 from +1's bits 3..5 and 0..2, row 0
        // their cross product.
        let mut m = identity();
        if let Some(d) = DIRECTIONS.get(usize::from((entry[1] >> 3) & 7)) {
            m[1] = [d[0], d[1], d[2], 0.];
        }
        if let Some(d) = DIRECTIONS.get(usize::from(entry[1] & 7)) {
            m[2] = [d[0], d[1], d[2], 0.];
        }
        m[0] = cross(m[1], m[2]);
        // FUN_1405299a0's offset for the turn of bits 6..7, turned.
        let mut offset = [0.; 4];
        let off = u32_at(rec, 0x28)?;
        if off != u32::MAX {
            let at = off as usize + 8 + usize::from(entry[1] >> 6) * 12;
            for (a, v) in offset.iter_mut().take(3).enumerate() {
                *v = f32_at(blocks, at + 4 * a).unwrap_or(0.);
            }
            offset = apply(&m, offset);
        }
        let mut mirrors = 0;
        for (a, row) in m.iter_mut().take(3).enumerate() {
            if place & (0x1000 << a) != 0 {
                mirrors += 1;
                for v in row {
                    *v = -*v;
                }
            }
        }
        let size = [
            f32::from(rec[9]) * CELL,
            f32::from(rec[10]) * CELL,
            f32::from(rec[11]) * CELL,
            0.,
        ];
        let half = apply(&m, size);
        let cell = [place & 0xf, (place >> 4) & 0xf, (place >> 8) & 0xf];
        for a in 0..3 {
            m[3][a] = f32::from(cell[a]) * CELL + half[a].abs() * 0.5 + offset[a] + origin[a];
        }
        out.push(Part {
            object: u16_at(rec, 2)?,
            matrix: m,
            group: *plan.get(groups + k)?,
            mirrored: mirrors % 2 == 1,
        });
    }
    Some(out)
}

/// The plan's colour `group`'s texture: the CLUT (`gumiblock/tex.bar`'s
/// "clt" entry) and pixel (its "pxl" entry) indices at +0x12 and +0x13 of
/// the group's 4-byte entry at +0x10 (FUN_14052b4e0).
pub fn material(plan: &[u8], group: u8) -> Option<(u8, u8)> {
    let at = 0x10 + 4 * usize::from(group);
    Some((*plan.get(at + 2)?, *plan.get(at + 3)?))
}

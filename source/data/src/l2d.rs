//! L2D (`L2D@0500`): the 2D layouts of KINGDOM HEARTS HD 1.5+2.5 ReMIX's own
//! launcher and settings menus (`setting_1525.l2d`, `initialsetting.l2d`,
//! `launcher.l2d`). One file holds packs (a texture page with its sprites,
//! parts, groups and animated sequences) and a layout section (layouts of
//! nodes, each node one sequence of one pack, with text slots).
//!
//! Layout as `SettingMenu::CD2LayData::Load` (0x140139200) and
//! `CD2SeqData::Load` (0x140142ad0) of `KINGDOM HEARTS HD 1.5+2.5
//! Launcher.exe` read it [Ghidra trace, private spec launcher-menu-20261107]:
//!
//! - header: `L2D@`, `0500`, date, author; +0x20 pack count, +0x24 pack
//!   table offset, +0x28 `LY2@` offset, +0x2C file size; pack offsets are
//!   relative to the table.
//! - `SQ2P` pack: +0x10 `SP2@`, +0x14 `SQ2@`, +0x18 `TIM2` offsets (relative
//!   to the pack's tag).
//! - `SP2@`: sprites (24 bytes: u16 u0 v0 u1 v1, four corner RGBA), parts
//!   (12: s16 x0 y0 x1 y1, u16 sprite, u16 flags), groups (4: u16 count,
//!   u16 first part).
//! - `SQ2@`: sequences (16), anims (16, eight per sequence), layers (28),
//!   keys (12), and a u16 id per sequence.
//! - `LY2@`: layouts (16), nodes (32), text slots (16), a UTF-16 string pool
//!   and a u16 id per layout.
//!
//! Offsets inside a section are relative to its tag. The code finds
//! layouts, sequences and nodes by id.
use std::io;

fn invalid(why: impl Into<String>) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, why.into())
}

/// Little-endian reads with bounds checks.
struct At<'a>(&'a [u8]);

impl At<'_> {
    fn bytes(&self, o: usize, n: usize) -> io::Result<&[u8]> {
        self.0
            .get(
                o..o.checked_add(n)
                    .ok_or_else(|| invalid("L2D offset overflow"))?,
            )
            .ok_or_else(|| invalid("L2D data past the end"))
    }
    fn u8(&self, o: usize) -> io::Result<u8> {
        Ok(self.bytes(o, 1)?[0])
    }
    fn i8(&self, o: usize) -> io::Result<i8> {
        Ok(self.u8(o)? as i8)
    }
    fn u16(&self, o: usize) -> io::Result<u16> {
        let b = self.bytes(o, 2)?;
        Ok(u16::from_le_bytes([b[0], b[1]]))
    }
    fn i16(&self, o: usize) -> io::Result<i16> {
        Ok(self.u16(o)? as i16)
    }
    fn u32(&self, o: usize) -> io::Result<u32> {
        let b = self.bytes(o, 4)?;
        Ok(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }
    fn i32(&self, o: usize) -> io::Result<i32> {
        Ok(self.u32(o)? as i32)
    }
    fn f32(&self, o: usize) -> io::Result<f32> {
        Ok(f32::from_bits(self.u32(o)?))
    }
    /// `base + rel`, refusing negative or out-of-file results.
    fn off(&self, base: usize, rel: i32) -> io::Result<usize> {
        let o = base as i64 + i64::from(rel);
        if o < 0 || o as usize > self.0.len() {
            return Err(invalid("L2D section offset outside the file"));
        }
        Ok(o as usize)
    }
    fn tag(&self, o: usize, tag: &[u8; 4]) -> io::Result<()> {
        if self.bytes(o, 4)? != tag {
            return Err(invalid(format!(
                "L2D: {} expected",
                String::from_utf8_lossy(tag)
            )));
        }
        Ok(())
    }
}

/// Most records of one kind accepted (the largest real file has 1264
/// layers).
const MAX_RECORDS: u32 = 1 << 16;

fn count(at: &At, o: usize) -> io::Result<usize> {
    let n = at.u32(o)?;
    if n > MAX_RECORDS {
        return Err(invalid("L2D record count too large"));
    }
    Ok(n as usize)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Sprite {
    /// Texels: u0, v0, u1, v1.
    pub uv: [u16; 4],
    /// Corner colours (top left, top right, bottom left, bottom right), RGBA
    /// with 0x80 = 1.0.
    pub colors: [[u8; 4]; 4],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Part {
    /// Logical units relative to the layer: x0, y0, x1, y1.
    pub rect: [i16; 4],
    pub sprite: u16,
    pub flags: u16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Group {
    pub parts: u16,
    pub first: u16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Sequence {
    pub id: u16,
    pub first_anim: i32,
    pub anims: i16,
    pub priority: i8,
}

/// One of a sequence's eight states (0 idle, 1 appear, 2 disappear, 4
/// selected, 5 decided).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Anim {
    /// Last frame; -1 for a still state.
    pub end: i32,
    pub loop_start: i32,
    pub first_layer: i32,
    /// 1 plays once, 0 loops forever, more loops that many times.
    pub loop_count: i16,
    pub layers: i16,
}

/// The twelve animated channels of a layer.
pub mod channel {
    pub const VISIBLE: usize = 0;
    pub const X: usize = 1;
    pub const Y: usize = 2;
    pub const Z: usize = 3;
    pub const OFFSET_X: usize = 4;
    pub const OFFSET_Y: usize = 5;
    pub const ROTATE_Y: usize = 6;
    pub const ROTATE_X: usize = 7;
    pub const ROTATE_Z: usize = 8;
    pub const SCALE_X: usize = 9;
    pub const SCALE_Y: usize = 10;
    pub const COLOR: usize = 11;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Layer {
    /// The layer's own last frame (-1: still).
    pub end: i32,
    /// The sprite group it draws (-1: none).
    pub group: i16,
    pub first_key: i16,
    /// Keys per channel, stored channel after channel from `first_key`.
    pub counts: [i8; 12],
    /// Low 7 bits: 0 transform, 1 sprite group, 2 text slot; bit 7 starts
    /// hidden.
    pub kind: u8,
    pub blend: u8,
    pub flags: u8,
    pub draw: u8,
    pub depth: i8,
}

impl Layer {
    pub fn kind(&self) -> u8 {
        self.kind & 0x7f
    }
    pub fn hidden(&self) -> bool {
        self.kind & 0x80 != 0
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Key {
    pub frame: f32,
    /// The value's bits: a float, or for the visible and colour channels a
    /// u32 (colour bytes R, G, B, A).
    pub value: u32,
    pub mode: u8,
    pub params: [u8; 3],
}

impl Key {
    pub fn float(&self) -> f32 {
        f32::from_bits(self.value)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Pack {
    pub sprites: Vec<Sprite>,
    pub parts: Vec<Part>,
    pub groups: Vec<Group>,
    pub sequences: Vec<Sequence>,
    pub anims: Vec<Anim>,
    pub layers: Vec<Layer>,
    pub keys: Vec<Key>,
    /// Where the pack's TIM2 texture page starts in the file.
    pub texture_at: usize,
}

impl Pack {
    pub fn sequence(&self, id: u16) -> Option<usize> {
        self.sequences.iter().position(|s| s.id == id)
    }

    /// Anim `state` of sequence `index`.
    pub fn anim(&self, index: usize, state: usize) -> Option<&Anim> {
        let s = self.sequences.get(index)?;
        if state >= s.anims.max(0) as usize {
            return None;
        }
        self.anims.get(usize::try_from(s.first_anim).ok()? + state)
    }

    /// The layers of `anim`.
    pub fn layers_of(&self, anim: &Anim) -> &[Layer] {
        let (Ok(first), Ok(n)) = (
            usize::try_from(anim.first_layer),
            usize::try_from(anim.layers),
        ) else {
            return &[];
        };
        self.layers.get(first..first + n).unwrap_or(&[])
    }

    /// The keys of `layer`'s channel `c`.
    pub fn keys_of(&self, layer: &Layer, c: usize) -> &[Key] {
        let Ok(mut at) = usize::try_from(layer.first_key) else {
            return &[];
        };
        for k in 0..c {
            at += layer.counts[k].max(0) as usize;
        }
        let n = layer.counts[c].max(0) as usize;
        self.keys.get(at..at + n).unwrap_or(&[])
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Layout {
    pub id: u16,
    pub first_node: i32,
    pub nodes: i16,
    pub priority: i8,
    pub x: i16,
    pub y: i16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Node {
    pub id: u16,
    pub pack: i16,
    /// Index of the sequence within its pack.
    pub sequence: i16,
    pub priority: u8,
    pub text_count: i32,
    pub first_text: i32,
    /// Index within the layout (-1: the layout itself).
    pub parent: i16,
    pub x: i16,
    pub y: i16,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TextSlot {
    /// The pool's placeholder (the menus write their own text over it).
    pub text: String,
    /// RGBA bytes, 0x80 = 1.0.
    pub color: [u8; 4],
    pub size: i8,
    pub font: u8,
    pub align: u8,
    pub edge: u8,
    /// Message id (0: the pool string).
    pub message: i32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct L2d {
    pub packs: Vec<Pack>,
    pub layouts: Vec<Layout>,
    pub nodes: Vec<Node>,
    pub texts: Vec<TextSlot>,
}

impl L2d {
    pub fn layout(&self, id: u16) -> Option<&Layout> {
        self.layouts.iter().find(|l| l.id == id)
    }

    /// The nodes of `layout`.
    pub fn nodes_of(&self, layout: &Layout) -> &[Node] {
        let (Ok(first), Ok(n)) = (
            usize::try_from(layout.first_node),
            usize::try_from(layout.nodes),
        ) else {
            return &[];
        };
        self.nodes.get(first..first + n).unwrap_or(&[])
    }

    /// Node `id` of layout `layout`, by its index within the layout.
    pub fn node(&self, layout: u16, id: u16) -> Option<(usize, &Node)> {
        let l = self.layout(layout)?;
        self.nodes_of(l)
            .iter()
            .enumerate()
            .find(|(_, n)| n.id == id)
    }

    /// Node `index`'s position in its layout: its own offset, its parents'
    /// and the layout's (0x14013bbd0).
    pub fn node_position(&self, layout: &Layout, index: usize) -> [f32; 2] {
        let nodes = self.nodes_of(layout);
        let mut p = [f32::from(layout.x), f32::from(layout.y)];
        let mut at = Some(index);
        let mut guard = 0;
        while let Some(i) = at
            && let Some(n) = nodes.get(i)
            && guard < nodes.len()
        {
            p[0] += f32::from(n.x);
            p[1] += f32::from(n.y);
            at = usize::try_from(n.parent).ok();
            guard += 1;
        }
        p
    }
}

fn read_pack(at: &At, po: usize) -> io::Result<Pack> {
    at.tag(po, b"SQ2P")?;
    let sp = at.off(po, at.i32(po + 0x10)?)?;
    let sq = at.off(po, at.i32(po + 0x14)?)?;
    let tm = at.off(po, at.i32(po + 0x18)?)?;
    at.tag(sp, b"SP2@")?;
    at.tag(sq, b"SQ2@")?;
    at.tag(tm, b"TIM2")?;
    let table = |base: usize, o: usize| -> io::Result<(usize, usize)> {
        Ok((count(at, base + o)?, at.off(base, at.i32(base + o + 4)?)?))
    };
    let (n, o) = table(sp, 0x10)?;
    let sprites = (0..n)
        .map(|k| {
            let s = o + 24 * k;
            let mut colors = [[0; 4]; 4];
            for (c, corner) in colors.iter_mut().enumerate() {
                corner.copy_from_slice(at.bytes(s + 8 + 4 * c, 4)?);
            }
            Ok(Sprite {
                uv: [at.u16(s)?, at.u16(s + 2)?, at.u16(s + 4)?, at.u16(s + 6)?],
                colors,
            })
        })
        .collect::<io::Result<_>>()?;
    let (n, o) = table(sp, 0x18)?;
    let parts = (0..n)
        .map(|k| {
            let s = o + 12 * k;
            Ok(Part {
                rect: [at.i16(s)?, at.i16(s + 2)?, at.i16(s + 4)?, at.i16(s + 6)?],
                sprite: at.u16(s + 8)?,
                flags: at.u16(s + 10)?,
            })
        })
        .collect::<io::Result<_>>()?;
    let (n, o) = table(sp, 0x20)?;
    let groups = (0..n)
        .map(|k| {
            Ok(Group {
                parts: at.u16(o + 4 * k)?,
                first: at.u16(o + 4 * k + 2)?,
            })
        })
        .collect::<io::Result<_>>()?;
    let (nseq, oseq) = table(sq, 0x10)?;
    let ids = at.u32(sq + 0x34)?;
    let sequences = (0..nseq)
        .map(|k| {
            let s = oseq + 16 * k;
            let id = if ids == 0 {
                k as u16
            } else {
                at.u16(sq + ids as usize + 2 * k)?
            };
            Ok(Sequence {
                id,
                first_anim: at.i32(s)?,
                anims: at.i16(s + 4)?,
                priority: at.i8(s + 6)?,
            })
        })
        .collect::<io::Result<_>>()?;
    let (n, o) = table(sq, 0x18)?;
    let anims = (0..n)
        .map(|k| {
            let s = o + 16 * k;
            Ok(Anim {
                end: at.i32(s)?,
                loop_start: at.i32(s + 4)?,
                first_layer: at.i32(s + 8)?,
                loop_count: at.i16(s + 12)?,
                layers: at.i16(s + 14)?,
            })
        })
        .collect::<io::Result<_>>()?;
    let (n, o) = table(sq, 0x20)?;
    let layers: Vec<Layer> = (0..n)
        .map(|k| {
            let s = o + 0x1c * k;
            let mut counts = [0i8; 12];
            for (c, v) in counts.iter_mut().enumerate() {
                *v = at.i8(s + 8 + c)?;
            }
            Ok(Layer {
                end: at.i32(s)?,
                group: at.i16(s + 4)?,
                first_key: at.i16(s + 6)?,
                counts,
                kind: at.u8(s + 0x14)?,
                blend: at.u8(s + 0x15)?,
                flags: at.u8(s + 0x16)?,
                draw: at.u8(s + 0x17)?,
                depth: at.i8(s + 0x18)?,
            })
        })
        .collect::<io::Result<_>>()?;
    // The count at +0x28 is not always the table's length: in
    // setting_1525.l2d's pack 1 the layers index keys past it (the sliders'
    // sequence 121 from key 1643 of a count of 947). The table runs to the
    // last key a layer uses; keys past the count are read while the file
    // holds them [installed-build observation].
    let (n, o) = table(sq, 0x28)?;
    let used = layers
        .iter()
        .filter_map(|l: &Layer| {
            let first = usize::try_from(l.first_key).ok()?;
            Some(first + l.counts.iter().map(|&c| c.max(0) as usize).sum::<usize>())
        })
        .max()
        .unwrap_or(0)
        .min(MAX_RECORDS as usize);
    let key = |k: usize| -> io::Result<Key> {
        let s = o + 12 * k;
        Ok(Key {
            frame: at.f32(s)?,
            value: at.u32(s + 4)?,
            mode: at.u8(s + 8)?,
            params: [at.u8(s + 9)?, at.u8(s + 10)?, at.u8(s + 11)?],
        })
    };
    let mut keys = (0..n).map(key).collect::<io::Result<Vec<_>>>()?;
    for k in n..used {
        match key(k) {
            Ok(v) => keys.push(v),
            Err(_) => break,
        }
    }
    Ok(Pack {
        sprites,
        parts,
        groups,
        sequences,
        anims,
        layers,
        keys,
        texture_at: tm,
    })
}

fn utf16_at(at: &At, o: usize) -> io::Result<String> {
    let mut units = Vec::new();
    let mut p = o;
    loop {
        let u = at.u16(p)?;
        if u == 0 || units.len() >= 4096 {
            break;
        }
        units.push(u);
        p += 2;
    }
    Ok(String::from_utf16_lossy(&units))
}

pub fn read(b: &[u8]) -> io::Result<L2d> {
    let at = At(b);
    at.tag(0, b"L2D@")?;
    let npacks = count(&at, 0x20)?;
    let table = at.u32(0x24)? as usize;
    let ly = at.u32(0x28)? as usize;
    let packs = (0..npacks)
        .map(|p| read_pack(&at, at.off(table, at.i32(table + 4 * p)?)?))
        .collect::<io::Result<Vec<_>>>()?;
    at.tag(ly, b"LY2@")?;
    let table = |o: usize| -> io::Result<(usize, usize)> {
        Ok((count(&at, ly + o)?, at.off(ly, at.i32(ly + o + 4)?)?))
    };
    let (nlay, olay) = table(0x10)?;
    let ids = at.u32(ly + 0x3c)?;
    let layouts: Vec<Layout> = (0..nlay)
        .map(|k| {
            let s = olay + 16 * k;
            let id = if ids == 0 {
                k as u16
            } else {
                at.u16(ly + ids as usize + 2 * k)?
            };
            Ok(Layout {
                id,
                first_node: at.i32(s + 4)?,
                nodes: at.i16(s + 8)?,
                priority: at.i8(s + 10)?,
                x: at.i16(s + 12)?,
                y: at.i16(s + 14)?,
            })
        })
        .collect::<io::Result<_>>()?;
    // The +0x20 count is not the node count (it matches the layouts'); the
    // nodes are the ranges the layouts name [installed-build observation].
    let o = at.off(ly, at.i32(ly + 0x24)?)?;
    let n = layouts
        .iter()
        .map(|l: &Layout| (l.first_node.max(0) as usize).saturating_add(l.nodes.max(0) as usize))
        .max()
        .unwrap_or(0);
    if n > MAX_RECORDS as usize {
        return Err(invalid("L2D node count too large"));
    }
    let nodes = (0..n)
        .map(|k| {
            let s = o + 32 * k;
            Ok(Node {
                id: at.u16(s + 0x1a)?,
                pack: at.i16(s + 4)?,
                sequence: at.i16(s + 6)?,
                priority: at.u8(s + 0xb)?,
                text_count: at.i32(s + 0xc)?,
                first_text: at.i32(s + 0x10)?,
                parent: at.i16(s + 0x14)?,
                x: at.i16(s + 0x16)?,
                y: at.i16(s + 0x18)?,
            })
        })
        .collect::<io::Result<_>>()?;
    let (n, o) = table(0x28)?;
    let pool = at.off(ly, at.i32(ly + 0x34)?)?;
    let texts = (0..n)
        .map(|k| {
            let s = o + 16 * k;
            let message = at.i32(s + 12)?;
            let text = if message == 0 {
                utf16_at(&at, at.off(pool, at.i32(s)?)?)?
            } else {
                String::new()
            };
            let mut color = [0; 4];
            color.copy_from_slice(at.bytes(s + 4, 4)?);
            Ok(TextSlot {
                text,
                color,
                size: at.i8(s + 8)?,
                font: at.u8(s + 9)?,
                align: at.u8(s + 10)?,
                edge: at.u8(s + 11)?,
                message,
            })
        })
        .collect::<io::Result<_>>()?;
    Ok(L2d {
        packs,
        layouts,
        nodes,
        texts,
    })
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    fn put(b: &mut Vec<u8>, o: usize, v: &[u8]) {
        if b.len() < o + v.len() {
            b.resize(o + v.len(), 0);
        }
        b[o..o + v.len()].copy_from_slice(v);
    }

    /// A synthetic L2D: one pack (one sprite, part, group, one sequence id 7
    /// with one anim of two layers, two keys), one layout id 50 of a root
    /// node and a child node with a text slot.
    pub(crate) fn synthetic() -> Vec<u8> {
        let mut b = Vec::new();
        put(&mut b, 0, b"L2D@0500");
        put(&mut b, 0x20, &1u32.to_le_bytes());
        put(&mut b, 0x24, &0x40u32.to_le_bytes());
        // Pack at 0x50 (table entry relative to 0x40).
        put(&mut b, 0x40, &0x10u32.to_le_bytes());
        let po = 0x50;
        put(&mut b, po, b"SQ2P");
        let (sp, sq, tm) = (0x100usize, 0x200usize, 0x400usize);
        put(&mut b, po + 0x10, &((sp - po) as i32).to_le_bytes());
        put(&mut b, po + 0x14, &((sq - po) as i32).to_le_bytes());
        put(&mut b, po + 0x18, &((tm - po) as i32).to_le_bytes());
        put(&mut b, sp, b"SP2@");
        for (o, n, at) in [(0x10, 1u32, 0x30i32), (0x18, 1, 0x48), (0x20, 1, 0x54)] {
            put(&mut b, sp + o, &n.to_le_bytes());
            put(&mut b, sp + o + 4, &at.to_le_bytes());
        }
        // Sprite: uv (2,4)-(10,20), corners 0x80 grey, full alpha.
        put(&mut b, sp + 0x30, &[2, 0, 4, 0, 10, 0, 20, 0]);
        for c in 0..4 {
            put(&mut b, sp + 0x38 + 4 * c, &[0x80, 0x80, 0x80, 0x80]);
        }
        // Part: rect (-4,-8)-(4,8), sprite 0.
        put(
            &mut b,
            sp + 0x48,
            &[0xfc, 0xff, 0xf8, 0xff, 4, 0, 8, 0, 0, 0, 0, 0],
        );
        put(&mut b, sp + 0x54, &[1, 0, 0, 0]);
        put(&mut b, sq, b"SQ2@");
        for (o, n, at) in [
            (0x10, 1u32, 0x40i32),
            (0x18, 1, 0x50),
            (0x20, 2, 0x60),
            (0x28, 2, 0xa0),
        ] {
            put(&mut b, sq + o, &n.to_le_bytes());
            put(&mut b, sq + o + 4, &at.to_le_bytes());
        }
        put(&mut b, sq + 0x34, &0xc0u32.to_le_bytes());
        put(&mut b, sq + 0xc0, &7u16.to_le_bytes());
        // Sequence: first anim 0, one anim.
        put(&mut b, sq + 0x40, &[0, 0, 0, 0, 1, 0, 0, 0]);
        // Anim: end 30, loop start 0, first layer 0, loop 0, two layers.
        put(&mut b, sq + 0x50, &30i32.to_le_bytes());
        put(&mut b, sq + 0x58, &0i32.to_le_bytes());
        put(&mut b, sq + 0x5c, &[0, 0, 2, 0]);
        // Layer 0: transform, keys 0..2 on channel X.
        put(&mut b, sq + 0x60, &30i32.to_le_bytes());
        put(&mut b, sq + 0x64, &(-1i16).to_le_bytes());
        put(&mut b, sq + 0x66, &0i16.to_le_bytes());
        put(&mut b, sq + 0x68 + channel::X, &[2]);
        // Layer 1: group 0, hidden at the start.
        put(&mut b, sq + 0x7c, &(-1i32).to_le_bytes());
        put(&mut b, sq + 0x80, &0i16.to_le_bytes());
        put(&mut b, sq + 0x82, &2i16.to_le_bytes());
        put(&mut b, sq + 0x7c + 0x14, &[0x81, 1]);
        // Keys: x 0 at frame 0, x 10 at frame 30.
        put(&mut b, sq + 0xa0, &0f32.to_le_bytes());
        put(&mut b, sq + 0xa4, &0f32.to_le_bytes());
        put(&mut b, sq + 0xac, &30f32.to_le_bytes());
        put(&mut b, sq + 0xb0, &10f32.to_le_bytes());
        put(&mut b, tm, b"TIM2");
        // Layouts at 0x500.
        let ly = 0x500;
        put(&mut b, 0x28, &(ly as u32).to_le_bytes());
        put(&mut b, ly, b"LY2@");
        for (o, n, at) in [(0x10, 1u32, 0x40i32), (0x20, 1, 0x50), (0x28, 1, 0x90)] {
            put(&mut b, ly + o, &n.to_le_bytes());
            put(&mut b, ly + o + 4, &at.to_le_bytes());
        }
        put(&mut b, ly + 0x34, &0xa0i32.to_le_bytes());
        put(&mut b, ly + 0x3c, &0xb0u32.to_le_bytes());
        put(&mut b, ly + 0xb0, &50u16.to_le_bytes());
        // Layout: first node 0, two nodes, at (5, 6).
        put(&mut b, ly + 0x44, &[0, 0, 0, 0, 2, 0, 0, 0, 5, 0, 6, 0]);
        // Node 0: id 1, root at (100, -20).
        put(&mut b, ly + 0x50 + 0x14, &(-1i16).to_le_bytes());
        put(&mut b, ly + 0x50 + 0x16, &100i16.to_le_bytes());
        put(&mut b, ly + 0x50 + 0x18, &(-20i16).to_le_bytes());
        put(&mut b, ly + 0x50 + 0x1a, &1u16.to_le_bytes());
        // Node 1: id 9, child of node 0 at (3, 4), one text slot.
        put(&mut b, ly + 0x70 + 0xc, &1i32.to_le_bytes());
        put(&mut b, ly + 0x70 + 0x14, &0i16.to_le_bytes());
        put(&mut b, ly + 0x70 + 0x16, &3i16.to_le_bytes());
        put(&mut b, ly + 0x70 + 0x18, &4i16.to_le_bytes());
        put(&mut b, ly + 0x70 + 0x1a, &9u16.to_le_bytes());
        // Text: pool string "Hi", white, size 12, align 3.
        put(&mut b, ly + 0x90, &0i32.to_le_bytes());
        put(&mut b, ly + 0x94, &[0x80, 0x80, 0x80, 0xff, 12, 3, 3, 1]);
        put(&mut b, ly + 0xa0, &[b'H', 0, b'i', 0, 0, 0]);
        b.resize(ly + 0xc0, 0);
        b
    }

    #[test]
    fn a_synthetic_file_reads_back() {
        let l = read(&synthetic()).unwrap();
        let p = &l.packs[0];
        assert_eq!(p.sprites[0].uv, [2, 4, 10, 20]);
        assert_eq!(p.parts[0].rect, [-4, -8, 4, 8]);
        assert_eq!(p.groups[0], Group { parts: 1, first: 0 });
        assert_eq!(p.sequence(7), Some(0));
        let anim = *p.anim(0, 0).unwrap();
        assert_eq!((anim.end, anim.layers), (30, 2));
        let layers = p.layers_of(&anim);
        assert_eq!(layers[1].kind(), 1);
        assert!(layers[1].hidden());
        let x = p.keys_of(&layers[0], channel::X);
        assert_eq!(x.len(), 2);
        assert_eq!(x[1].float(), 10.);
        assert!(p.keys_of(&layers[0], channel::Y).is_empty());
        assert_eq!(p.texture_at, 0x400);
        let layout = *l.layout(50).unwrap();
        let (i, node) = l.node(50, 9).unwrap();
        assert_eq!(node.parent, 0);
        assert_eq!(l.node_position(&layout, i), [108., -10.]);
        assert_eq!(l.texts[0].text, "Hi");
        assert_eq!(l.texts[0].align, 3);
    }

    #[test]
    fn keys_past_the_count_are_read_when_layers_use_them() {
        let mut b = synthetic();
        // The key table's count says 1; layer 0 uses keys 0 and 1.
        put(&mut b, 0x200 + 0x28, &1u32.to_le_bytes());
        let l = read(&b).unwrap();
        let p = &l.packs[0];
        let anim = *p.anim(0, 0).unwrap();
        let x = p.keys_of(&p.layers_of(&anim)[0], channel::X);
        assert_eq!(x.len(), 2);
        assert_eq!(x[1].float(), 10.);
    }

    #[test]
    fn a_damaged_file_is_refused() {
        let mut b = synthetic();
        b[0x100] = b'X';
        assert!(read(&b).is_err());
        let mut b = synthetic();
        b.truncate(0x300);
        assert!(read(&b).is_err());
        assert!(read(b"L2D@").is_err());
    }
}

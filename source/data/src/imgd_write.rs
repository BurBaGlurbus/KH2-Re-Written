//! Writing the game's PS2-format pictures for OpenKH mods' picture methods
//! (docs/mods.md): `imgd` (one picture from a PNG), `imgz` (pictures of an
//! IMGZ pack replaced or added by place) and `fac` (pictures laid end to
//! end on 0x800-byte steps).
//! [rewrite design; the format rules are OpenKH's]
//!
//! Follows OpenKH at commit 41ac7b5fc542e92aa56b6b9b89973360877a5d96
//! (Apache-2.0, see NOTICE): OpenKh.Imaging/PngImage.cs (the PNG kinds it
//! reads: 4- and 8-bit palette, 8-bit RGBA; no interlacing), OpenKh.Kh2/
//! Imgd.cs and Imgd.Create.cs (header, palettes, the 4-bit pixel order),
//! Imgz.cs, Ps2.Reform{4,8,32}.cs and Ps2.Repl.cs (the PS2 swizzles and the
//! 8-bit palette order), and CreateImageImd / PatchImageImz in
//! OpenKh.Patcher/PatcherProcessor.cs. As in OpenKH, palette alpha is
//! halved to the PS2's 0..128 while a 32-bit picture's alpha is written as
//! the PNG has it. Pictures of an IMGZ pack a mod leaves alone keep their
//! bytes (OpenKH writes their headers again).
use std::io::{self, Read};

fn invalid(message: impl Into<String>) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message.into())
}

/// GS pixel storage modes the patcher writes.
const PSMCT32: u16 = 0x00;
const PSMT8: u16 = 0x13;
const PSMT4: u16 = 0x14;
const SWIZZLED: i32 = 4;
const HEADER: usize = 0x40;

/// A picture as OpenKH's image classes hand it over: 4-bit indices two to a
/// byte (the first pixel in the high half), 8-bit indices, or RGBA; the
/// palette RGBA with alpha 0..255.
pub struct Picture {
    pub width: usize,
    pub height: usize,
    pub psm: u16,
    pub data: Vec<u8>,
    pub clut: Vec<u8>,
}

fn u32_be(b: &[u8], at: usize) -> io::Result<u32> {
    b.get(at..at + 4)
        .map(|w| u32::from_be_bytes(w.try_into().unwrap()))
        .ok_or_else(|| invalid("the PNG ends early"))
}

/// A PNG of a kind OpenKH reads (PngImage.cs): 4- or 8-bit palette, or
/// 8-bit RGBA, not interlaced.
pub fn read_png(bytes: &[u8]) -> io::Result<Picture> {
    if bytes.get(..8) != Some(&[0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a]) {
        return Err(invalid("not a PNG"));
    }
    let (mut ihdr, mut plte, mut trns, mut idat) = (None, Vec::new(), None, Vec::new());
    let mut at = 8;
    while at + 8 <= bytes.len() {
        let len = u32_be(bytes, at)? as usize;
        let kind = &bytes[at + 4..at + 8];
        let body = bytes
            .get(at + 8..at + 8 + len)
            .ok_or_else(|| invalid("a PNG chunk runs past the file"))?;
        match kind {
            b"IHDR" => ihdr = Some(body.to_vec()),
            b"PLTE" => plte = body.to_vec(),
            b"tRNS" => trns = Some(body.to_vec()),
            b"IDAT" => idat.extend_from_slice(body),
            b"IEND" => break,
            _ => {}
        }
        at += 12 + len;
    }
    let ihdr = ihdr.ok_or_else(|| invalid("the PNG has no IHDR"))?;
    if ihdr.len() < 13 {
        return Err(invalid("the PNG's IHDR is short"));
    }
    let (width, height) = (u32_be(&ihdr, 0)? as usize, u32_be(&ihdr, 4)? as usize);
    let (bits, color, interlace) = (ihdr[8], ihdr[9], ihdr[12]);
    if interlace != 0 {
        return Err(invalid("interlaced PNGs are not supported (as in OpenKH)"));
    }
    if width == 0 || height == 0 || width > 8192 || height > 8192 {
        return Err(invalid("the PNG's size is out of range"));
    }
    let (psm, stride, bpp, colors) = match (bits, color) {
        (4, 3) => (PSMT4, width.div_ceil(2), 1, 16),
        (8, 3) => (PSMT8, width, 1, 256),
        (8, 6) => (PSMCT32, width * 4, 4, 0),
        _ => {
            return Err(invalid(format!(
                "a PNG of {bits}-bit colour type {color} is not supported; OpenKH takes 4- or 8-bit palette PNGs and 8-bit RGBA"
            )));
        }
    };
    let mut raw = Vec::new();
    flate2::read::ZlibDecoder::new(&idat[..])
        .take(((stride + 1) * height) as u64 + 1)
        .read_to_end(&mut raw)?;
    if raw.len() < (stride + 1) * height {
        return Err(invalid("the PNG's pixels end early"));
    }
    let mut data = vec![0u8; stride * height];
    for y in 0..height {
        let filter = raw[y * (stride + 1)];
        let line = &raw[y * (stride + 1) + 1..(y + 1) * (stride + 1)];
        for x in 0..stride {
            let a = if x >= bpp {
                data[y * stride + x - bpp]
            } else {
                0
            };
            let b = if y > 0 { data[(y - 1) * stride + x] } else { 0 };
            let c = if x >= bpp && y > 0 {
                data[(y - 1) * stride + x - bpp]
            } else {
                0
            };
            let add = match filter {
                0 => 0,
                1 => a,
                2 => b,
                3 => ((u16::from(a) + u16::from(b)) / 2) as u8,
                4 => {
                    let p = i16::from(a) + i16::from(b) - i16::from(c);
                    let (pa, pb, pc) = (
                        (p - i16::from(a)).abs(),
                        (p - i16::from(b)).abs(),
                        (p - i16::from(c)).abs(),
                    );
                    if pa <= pb && pa <= pc {
                        a
                    } else if pb <= pc {
                        b
                    } else {
                        c
                    }
                }
                f => return Err(invalid(format!("PNG filter {f} is not supported"))),
            };
            data[y * stride + x] = line[x].wrapping_add(add);
        }
    }
    // PrepareClut: the palette's colours, alpha from tRNS else 255.
    let mut clut = vec![0u8; colors * 4];
    for i in 0..colors {
        if let Some(rgb) = plte.get(i * 3..i * 3 + 3) {
            clut[i * 4..i * 4 + 3].copy_from_slice(rgb);
        }
        clut[i * 4 + 3] = trns.as_ref().and_then(|t| t.get(i)).copied().unwrap_or(255);
    }
    Ok(Picture {
        width,
        height,
        psm,
        data,
        clut,
    })
}

const TBL32BC: [usize; 32] = [
    0, 1, 4, 5, 16, 17, 20, 21, 2, 3, 6, 7, 18, 19, 22, 23, 8, 9, 12, 13, 24, 25, 28, 29, 10, 11,
    14, 15, 26, 27, 30, 31,
];
const TBL32PAO: [usize; 16] = [0, 1, 4, 5, 8, 9, 12, 13, 2, 3, 6, 7, 10, 11, 14, 15];

/// Ps2.Decode32 (`to_linear`) and Encode32: the 32-bit block order.
fn reform32(bin: &[u8], bw: usize, bh: usize, to_linear: bool) -> Vec<u8> {
    let mut out = vec![0u8; bin.len()];
    for i in (0..0x20 * bh).step_by(0x20) {
        for j in (0..0x40 * bw).step_by(0x40) {
            let n3 = 0x2000 * (j / 0x40 + bw * (i / 0x20));
            for k in (0..0x20).step_by(8) {
                for m in (0..0x40).step_by(8) {
                    let n6 = 0x100 * TBL32BC[m / 8 + (k / 8) * 8];
                    for n in 0..4 {
                        for (p, pao) in TBL32PAO.iter().enumerate() {
                            let x = j + m + p % 8;
                            let y = i + k + 2 * n + p / 8;
                            let linear = 4 * (x + 0x40 * bw * y);
                            let block = 4 * pao + 0x40 * n + n6 + n3;
                            let (to, from) = if to_linear {
                                (linear, block)
                            } else {
                                (block, linear)
                            };
                            if let (Some(src), true) =
                                (bin.get(from..from + 4), to + 4 <= out.len())
                            {
                                out[to..to + 4].copy_from_slice(src);
                            }
                        }
                    }
                }
            }
        }
    }
    out
}

const TBL8BC: [usize; 32] = TBL32BC;
#[rustfmt::skip]
const TBL8C0: [usize; 64] = [
    0x00, 0x04, 0x10, 0x14, 0x20, 0x24, 0x30, 0x34, 0x02, 0x06, 0x12, 0x16, 0x22, 0x26, 0x32, 0x36,
    0x08, 0x0c, 0x18, 0x1c, 0x28, 0x2c, 0x38, 0x3c, 0x0a, 0x0e, 0x1a, 0x1e, 0x2a, 0x2e, 0x3a, 0x3e,
    0x21, 0x25, 0x31, 0x35, 0x01, 0x05, 0x11, 0x15, 0x23, 0x27, 0x33, 0x37, 0x03, 0x07, 0x13, 0x17,
    0x29, 0x2d, 0x39, 0x3d, 0x09, 0x0d, 0x19, 0x1d, 0x2b, 0x2f, 0x3b, 0x3f, 0x0b, 0x0f, 0x1b, 0x1f,
];
#[rustfmt::skip]
const TBL8C1: [usize; 64] = [
    0x20, 0x24, 0x30, 0x34, 0x00, 0x04, 0x10, 0x14, 0x22, 0x26, 0x32, 0x36, 0x02, 0x06, 0x12, 0x16,
    0x28, 0x2c, 0x38, 0x3c, 0x08, 0x0c, 0x18, 0x1c, 0x2a, 0x2e, 0x3a, 0x3e, 0x0a, 0x0e, 0x1a, 0x1e,
    0x01, 0x05, 0x11, 0x15, 0x21, 0x25, 0x31, 0x35, 0x03, 0x07, 0x13, 0x17, 0x23, 0x27, 0x33, 0x37,
    0x09, 0x0d, 0x19, 0x1d, 0x29, 0x2d, 0x39, 0x3d, 0x0b, 0x0f, 0x1b, 0x1f, 0x2b, 0x2f, 0x3b, 0x3f,
];

/// Ps2.Decode8 (`to_linear`) and Encode8.
fn reform8(bin: &[u8], bw: usize, bh: usize, to_linear: bool) -> Vec<u8> {
    let mut out = vec![0u8; bin.len()];
    for i in (0..0x40 * bh).step_by(0x40) {
        for j in (0..0x80 * bw).step_by(0x80) {
            let n3 = 0x2000 * (j / 0x80 + bw * (i / 0x40));
            for k in (0..0x40).step_by(0x10) {
                for m in (0..0x80).step_by(0x10) {
                    let n6 = 0x100 * TBL8BC[m / 0x10 + 8 * (k / 0x10)];
                    for n in 0..4 {
                        let table = if n & 1 == 0 { &TBL8C0 } else { &TBL8C1 };
                        for (p, t) in table.iter().enumerate() {
                            let block = n3 + n6 + 0x40 * n + t;
                            let linear =
                                (j + m + p % 0x10) + 0x80 * bw * (i + k + 4 * n + p / 0x10);
                            let (to, from) = if to_linear {
                                (linear, block)
                            } else {
                                (block, linear)
                            };
                            if let (Some(v), true) = (bin.get(from), to < out.len()) {
                                out[to] = *v;
                            }
                        }
                    }
                }
            }
        }
    }
    out
}

#[rustfmt::skip]
const TBL4BC: [usize; 32] = [
    0, 2, 8, 10, 1, 3, 9, 11, 4, 6, 12, 14, 5, 7, 13, 15,
    16, 18, 24, 26, 17, 19, 25, 27, 20, 22, 28, 30, 21, 23, 29, 31,
];
#[rustfmt::skip]
const TBL4COL0: [usize; 128] = [
    0x00, 0x20, 0x80, 0xa0, 0x100, 0x120, 0x180, 0x1a0, 0x08, 0x28, 0x88, 0xa8, 0x108, 0x128, 0x188, 0x1a8,
    0x10, 0x30, 0x90, 0xb0, 0x110, 0x130, 0x190, 0x1b0, 0x18, 0x38, 0x98, 0xb8, 0x118, 0x138, 0x198, 0x1b8,
    0x40, 0x60, 0xc0, 0xe0, 0x140, 0x160, 0x1c0, 0x1e0, 0x48, 0x68, 0xc8, 0xe8, 0x148, 0x168, 0x1c8, 0x1e8,
    0x50, 0x70, 0xd0, 0xf0, 0x150, 0x170, 0x1d0, 0x1f0, 0x58, 0x78, 0xd8, 0xf8, 0x158, 0x178, 0x1d8, 0x1f8,
    0x104, 0x124, 0x184, 0x1a4, 0x04, 0x24, 0x84, 0xa4, 0x10c, 0x12c, 0x18c, 0x1ac, 0x0c, 0x2c, 0x8c, 0xac,
    0x114, 0x134, 0x194, 0x1b4, 0x14, 0x34, 0x94, 0xb4, 0x11c, 0x13c, 0x19c, 0x1bc, 0x1c, 0x3c, 0x9c, 0xbc,
    0x144, 0x164, 0x1c4, 0x1e4, 0x44, 0x64, 0xc4, 0xe4, 0x14c, 0x16c, 0x1cc, 0x1ec, 0x4c, 0x6c, 0xcc, 0xec,
    0x154, 0x174, 0x1d4, 0x1f4, 0x54, 0x74, 0xd4, 0xf4, 0x15c, 0x17c, 0x1dc, 0x1fc, 0x5c, 0x7c, 0xdc, 0xfc,
];
#[rustfmt::skip]
const TBL4COL1: [usize; 128] = [
    0x100, 0x120, 0x180, 0x1a0, 0x00, 0x20, 0x80, 0xa0, 0x108, 0x128, 0x188, 0x1a8, 0x08, 0x28, 0x88, 0xa8,
    0x110, 0x130, 0x190, 0x1b0, 0x10, 0x30, 0x90, 0xb0, 0x118, 0x138, 0x198, 0x1b8, 0x18, 0x38, 0x98, 0xb8,
    0x140, 0x160, 0x1c0, 0x1e0, 0x40, 0x60, 0xc0, 0xe0, 0x148, 0x168, 0x1c8, 0x1e8, 0x48, 0x68, 0xc8, 0xe8,
    0x150, 0x170, 0x1d0, 0x1f0, 0x50, 0x70, 0xd0, 0xf0, 0x158, 0x178, 0x1d8, 0x1f8, 0x58, 0x78, 0xd8, 0xf8,
    0x04, 0x24, 0x84, 0xa4, 0x104, 0x124, 0x184, 0x1a4, 0x0c, 0x2c, 0x8c, 0xac, 0x10c, 0x12c, 0x18c, 0x1ac,
    0x14, 0x34, 0x94, 0xb4, 0x114, 0x134, 0x194, 0x1b4, 0x1c, 0x3c, 0x9c, 0xbc, 0x11c, 0x13c, 0x19c, 0x1bc,
    0x44, 0x64, 0xc4, 0xe4, 0x144, 0x164, 0x1c4, 0x1e4, 0x4c, 0x6c, 0xcc, 0xec, 0x14c, 0x16c, 0x1cc, 0x1ec,
    0x54, 0x74, 0xd4, 0xf4, 0x154, 0x174, 0x1d4, 0x1f4, 0x5c, 0x7c, 0xdc, 0xfc, 0x15c, 0x17c, 0x1dc, 0x1fc,
];

/// Ps2.Decode4 (`to_linear`) and Encode4. Linear data has the first pixel
/// of a byte in its high half.
fn reform4(bin: &[u8], bw: usize, bh: usize, to_linear: bool) -> Vec<u8> {
    let mut out = vec![0u8; bin.len()];
    for i in (0..0x80 * bh).step_by(0x80) {
        for j in (0..0x80 * bw).step_by(0x80) {
            let n3 = 0x2000 * (j / 0x80 + bw * (i / 0x80));
            for k in (0..0x80).step_by(0x10) {
                for m in (0..0x80).step_by(0x20) {
                    let n6 = 0x100 * TBL4BC[m / 0x20 + 4 * (k / 0x10)];
                    for n in 0..4 {
                        let table = if n & 1 == 0 { &TBL4COL0 } else { &TBL4COL1 };
                        for (p, t) in table.iter().enumerate() {
                            let block = n3 + n6 + 0x40 * n + t / 8;
                            let block_shift = t % 8;
                            let linear =
                                (j + m + p % 0x20) + 0x80 * bw * (i + k + 4 * n + p / 0x20);
                            let linear_shift = if linear & 1 == 0 { 4 } else { 0 };
                            let (to, to_shift, from, from_shift) = if to_linear {
                                (linear / 2, linear_shift, block, block_shift)
                            } else {
                                (block, block_shift, linear / 2, linear_shift)
                            };
                            let (Some(v), true) = (bin.get(from), to < out.len()) else {
                                continue;
                            };
                            let nibble = (v >> from_shift) & 15;
                            // Encode4 writes only at shifts 0 and 4.
                            if to_shift == 0 || to_shift == 4 {
                                out[to] = (out[to] & !(15 << to_shift)) | (nibble << to_shift);
                            }
                        }
                    }
                }
            }
        }
    }
    out
}

/// The 8-bit palette's PS2 order (Ps2.Repl).
fn repl(x: usize) -> usize {
    (x & 231) | if x & 16 != 0 { 8 } else { 0 } | if x & 8 != 0 { 16 } else { 0 }
}

fn swap_nibbles(data: &[u8]) -> Vec<u8> {
    data.iter().map(|b| b.rotate_left(4)).collect()
}

/// The picture as an IMGD (Imgd.Create, then Write).
pub fn imgd(picture: &Picture, swizzled: bool) -> Vec<u8> {
    let (w, h) = (picture.width, picture.height);
    let psm = picture.psm;
    let flags = 3 | if swizzled { SWIZZLED } else { 0 };
    let data = match (swizzled, psm) {
        (true, PSMT4) => reform32(
            &reform4(&picture.data, w / 128, h / 128, false),
            w / 128,
            h / 128,
            true,
        ),
        (true, PSMT8) => reform32(
            &reform8(&picture.data, w / 128, h / 64, false),
            w / 128,
            h / 64,
            true,
        ),
        _ => picture.data.clone(),
    };
    let ps2_alpha = |a: u8| u16::from(a).div_ceil(2) as u8;
    let clut = match psm {
        PSMT4 | PSMT8 => {
            let count = if psm == PSMT4 { 16 } else { 256 };
            let mut clut = vec![0u8; count * 4];
            for i in 0..(picture.clut.len() / 4).min(count) {
                let to = if psm == PSMT8 { repl(i) } else { i };
                clut[to * 4..to * 4 + 3].copy_from_slice(&picture.clut[i * 4..i * 4 + 3]);
                clut[to * 4 + 3] = ps2_alpha(picture.clut[i * 4 + 3]);
            }
            clut
        }
        _ => Vec::new(),
    };
    write_imgd(w, h, psm, flags, &data, &clut)
}

/// Imgd.Write: the header worked out from the picture, then its pixels
/// (a 4-bit picture not swizzled has the first pixel of a byte in the low
/// half) and palette.
fn write_imgd(w: usize, h: usize, psm: u16, flags: i32, data: &[u8], clut: &[u8]) -> Vec<u8> {
    let pow = |v: usize| -> i16 {
        let mut p = 1;
        while v > 1 << p {
            p += 1;
        }
        p
    };
    let mut out = Vec::with_capacity(HEADER + data.len() + clut.len());
    let push32 = |out: &mut Vec<u8>, v: i32| out.extend(v.to_le_bytes());
    let push16 = |out: &mut Vec<u8>, v: u16| out.extend(v.to_le_bytes());
    out.extend(b"IMGD");
    push32(&mut out, 0x100);
    push32(&mut out, HEADER as i32);
    push32(&mut out, data.len() as i32);
    push32(&mut out, (HEADER + data.len()) as i32);
    push32(&mut out, clut.len() as i32);
    push32(&mut out, -1);
    push16(&mut out, w as u16);
    push16(&mut out, h as u16);
    push16(&mut out, pow(w) as u16);
    push16(&mut out, pow(h) as u16);
    push16(&mut out, (w / 64) as u16);
    push16(&mut out, psm);
    push32(&mut out, -1);
    push16(&mut out, if psm == PSMT4 { 8 } else { 16 });
    push16(&mut out, if psm == PSMT4 { 2 } else { 16 });
    push16(&mut out, 1);
    push16(&mut out, if psm == PSMCT32 { 19 } else { 0 });
    // IT_RGBA 3, IT_CLUT4 4, IT_CLUT8 5; CT_ABGR8 3.
    push16(
        &mut out,
        match psm {
            PSMT4 => 4,
            PSMT8 => 5,
            _ => 3,
        },
    );
    push16(&mut out, if psm == PSMCT32 { 0 } else { 3 });
    push32(&mut out, 0);
    push32(&mut out, flags);
    if psm == PSMT4 && flags & SWIZZLED == 0 {
        out.extend(swap_nibbles(data));
    } else {
        out.extend(data);
    }
    out.extend(clut);
    out
}

struct Imgd {
    w: usize,
    h: usize,
    psm: u16,
    flags: i32,
    data: Vec<u8>,
    clut: Vec<u8>,
}

fn read_imgd(b: &[u8]) -> io::Result<Imgd> {
    if b.len() < HEADER || &b[..4] != b"IMGD" {
        return Err(invalid("not an IMGD picture"));
    }
    let i32_at = |at: usize| i32::from_le_bytes(b[at..at + 4].try_into().unwrap());
    let u16_at = |at: usize| u16::from_le_bytes([b[at], b[at + 1]]);
    let slice = |at: i32, len: i32| -> io::Result<Vec<u8>> {
        let (at, len) = (usize::try_from(at), usize::try_from(len));
        match (at, len) {
            (Ok(at), Ok(len)) => b
                .get(at..at + len)
                .map(<[u8]>::to_vec)
                .ok_or_else(|| invalid("the IMGD's data runs past its end")),
            _ => Err(invalid("the IMGD's offsets are negative")),
        }
    };
    let psm = u16_at(0x26);
    let flags = i32_at(0x3c);
    let data = slice(i32_at(0x08), i32_at(0x0c))?;
    Ok(Imgd {
        w: usize::from(u16_at(0x1c)),
        h: usize::from(u16_at(0x1e)),
        psm,
        flags,
        data: if psm == PSMT4 && flags & SWIZZLED == 0 {
            swap_nibbles(&data)
        } else {
            data
        },
        clut: slice(i32_at(0x10), i32_at(0x14))?,
    })
}

/// An IMGD read and written again (a mod's `.imd` source, as OpenKH
/// rewrites it).
pub fn normalize(bytes: &[u8]) -> io::Result<Vec<u8>> {
    let p = read_imgd(bytes)?;
    Ok(write_imgd(p.w, p.h, p.psm, p.flags, &p.data, &p.clut))
}

/// The picture an IMGD holds, as OpenKH's Imgd.GetData / GetClut give it
/// (for checking that `imgd` writes it back), and whether it is swizzled.
pub fn picture(bytes: &[u8]) -> io::Result<(Picture, bool)> {
    let p = read_imgd(bytes)?;
    let swizzled = p.flags & SWIZZLED != 0;
    let (w, h) = (p.w, p.h);
    let data = match (swizzled, p.psm) {
        (true, PSMT8) => reform8(
            &reform32(&p.data, w / 128, h / 64, false),
            w / 128,
            h / 64,
            true,
        ),
        (true, PSMT4) => reform4(
            &reform32(&p.data, w / 128, h / 128, false),
            w / 128,
            h / 128,
            true,
        ),
        _ => p.data.clone(),
    };
    let from_ps2 = |a: u8| (u16::from(a) * 2).min(255) as u8;
    let clut = match p.psm {
        PSMT4 | PSMT8 => {
            let count = if p.psm == PSMT4 { 16 } else { 256 };
            let mut clut = vec![0u8; count * 4];
            for i in 0..count {
                let from = if p.psm == PSMT8 { repl(i) } else { i };
                if let Some(c) = p.clut.get(from * 4..from * 4 + 4) {
                    clut[i * 4..i * 4 + 3].copy_from_slice(&c[..3]);
                    clut[i * 4 + 3] = from_ps2(c[3]);
                }
            }
            clut
        }
        PSMCT32 => Vec::new(),
        other => return Err(invalid(format!("pixel format {other:#x} is not supported"))),
    };
    Ok((
        Picture {
            width: w,
            height: h,
            psm: p.psm,
            data,
            clut,
        },
        swizzled,
    ))
}

/// The picture an IMGD holds as straight RGBA, with its width and height:
/// what is drawn for a picture with no HD one kept for it (a mod's picture
/// made for the PS2 game).
pub fn rgba(bytes: &[u8]) -> io::Result<(u32, u32, Vec<u8>)> {
    let (p, _) = picture(bytes)?;
    let count = p.width * p.height;
    let mut out = Vec::with_capacity(count * 4);
    let colour = |index: usize| -> [u8; 4] {
        p.clut
            .get(index * 4..index * 4 + 4)
            .map_or([0; 4], |c| [c[0], c[1], c[2], c[3]])
    };
    match p.psm {
        PSMT8 => {
            for &index in p.data.iter().take(count) {
                out.extend(colour(usize::from(index)));
            }
        }
        PSMT4 => {
            for k in 0..count {
                let byte = p.data.get(k / 2).copied().unwrap_or(0);
                out.extend(colour(usize::from(if k % 2 == 0 {
                    byte >> 4
                } else {
                    byte & 15
                })));
            }
        }
        // (R, G, B and the PS2's alpha, 0x80 opaque.)
        _ => {
            for c in p.data.as_chunks::<4>().0.iter().take(count) {
                out.extend([c[0], c[1], c[2], (u16::from(c[3]) * 2).min(255) as u8]);
            }
        }
    }
    out.resize(count * 4, 0);
    Ok((p.width as u32, p.height as u32, out))
}

/// A mod's picture source as an IMGD: a PNG made into one, or an IMGD
/// read and written again (CreateImageImd).
pub fn from_source(bytes: &[u8], swizzled: bool) -> io::Result<Vec<u8>> {
    if bytes.starts_with(b"\x89PNG") {
        Ok(imgd(&read_png(bytes)?, swizzled))
    } else if bytes.starts_with(b"IMGD") {
        normalize(bytes)
    } else {
        Err(invalid("a picture source must be a PNG or an IMGD"))
    }
}

/// An IMGZ pack's pictures (offsets and lengths after a 16-byte header).
pub fn imgz_pictures(old: &[u8]) -> Vec<Vec<u8>> {
    if old.len() < 16 || &old[..4] != b"IMGZ" {
        return Vec::new();
    }
    let i32_at = |at: usize| {
        old.get(at..at + 4)
            .map(|w| i32::from_le_bytes(w.try_into().unwrap()))
    };
    let (Some(table), Some(count)) = (i32_at(8), i32_at(12)) else {
        return Vec::new();
    };
    (0..count.clamp(0, 4096) as usize)
        .filter_map(|i| {
            let at = usize::try_from(table).ok()? + i * 8;
            let (offset, len) = (i32_at(at)?, i32_at(at + 4)?);
            let start = usize::try_from(offset).ok()?;
            old.get(start..start + usize::try_from(len).ok()?)
                .map(<[u8]>::to_vec)
        })
        .collect()
}

/// The IMGZ pack `old` with `pictures` (place given or not, IMGD bytes)
/// put in: a source with a place over 0 goes there, the others after the
/// one before them, from the first (PatchImageImz); past the end, added.
pub fn patch_imgz(old: &[u8], pictures: &[(i64, Vec<u8>)]) -> Vec<u8> {
    let mut images = imgz_pictures(old);
    let mut index = 0usize;
    for (place, picture) in pictures {
        if *place > 0 {
            index = *place as usize;
        }
        if images.len() <= index {
            images.push(picture.clone());
        } else {
            images[index] = picture.clone();
        }
        index += 1;
    }
    let mut out = Vec::new();
    out.extend(b"IMGZ");
    out.extend(0x100i32.to_le_bytes());
    out.extend(0x10i32.to_le_bytes());
    out.extend((images.len() as i32).to_le_bytes());
    let base = (16 + images.len() * 8).next_multiple_of(16);
    let mut at = base;
    for image in &images {
        out.extend((at as i32).to_le_bytes());
        out.extend((image.len() as i32).to_le_bytes());
        at += image.len();
    }
    out.resize(base, 0);
    for image in &images {
        out.extend(image);
    }
    out
}

/// Pictures end to end, each padded to a 0x800-byte step (Imgd.WriteAsFac).
pub fn fac(pictures: &[Vec<u8>]) -> Vec<u8> {
    let mut out = Vec::new();
    for picture in pictures {
        out.extend(picture);
        out.resize(out.len().next_multiple_of(0x800), 0);
    }
    out
}

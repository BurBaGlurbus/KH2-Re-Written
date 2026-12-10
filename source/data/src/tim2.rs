//! TIM2 pictures as KINGDOM HEARTS HD 1.5+2.5 ReMIX's PC menus store them
//! (the collection launcher's L2D layouts and `font/*.tm2`): one picture per
//! header, decoded to RGBA8.
//!
//! [installed-build observation] Every picture the launcher menus use is a
//! single-picture TIM2 whose 48-byte picture header follows the 16-byte
//! file header; colours are stored R, G, B, A with alpha 0..255.
use std::io;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Picture {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

fn invalid(why: impl Into<String>) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, why.into())
}

fn u16_at(b: &[u8], o: usize) -> io::Result<u16> {
    crate::bytes::or_invalid(crate::bytes::u16_le(b, o), "TIM2 header past the end")
}

fn u32_at(b: &[u8], o: usize) -> io::Result<u32> {
    crate::bytes::or_invalid(crate::bytes::u32_le(b, o), "TIM2 header past the end")
}

/// Largest side accepted.
const MAX_SIDE: u32 = 4096;

/// The picture whose `TIM2` magic is at `at` in `b`.
pub fn read(b: &[u8], at: usize) -> io::Result<Picture> {
    decode(b, at, false, None)
}

/// The picture at `at` with its palette put in order as the GS stores a
/// 256-colour palette (CSM1, the palette type's bit 0x80 clear: in each 32
/// colours the third eight and the second trade places), as Birth by
/// Sleep's model pictures are [OpenKH OpenKh.Imaging/Tm2.cs SortClut,
/// commit 41ac7b5, Apache-2.0; see NOTICE].
pub fn read_sorted(b: &[u8], at: usize) -> io::Result<Picture> {
    decode(b, at, true, None)
}

/// `read_sorted` of other pixels in the picture's own format and palette,
/// `width` by `height` (a Birth by Sleep face's frame, `bbs_txa`).
pub fn read_sorted_with(b: &[u8], at: usize, pixels: &[u8], width: u32, height: u32) -> io::Result<Picture> {
    decode(b, at, true, Some((pixels, width, height)))
}

fn decode(b: &[u8], at: usize, sort: bool, other: Option<(&[u8], u32, u32)>) -> io::Result<Picture> {
    if b.get(at..at + 4) != Some(b"TIM2") {
        return Err(invalid("not a TIM2 picture"));
    }
    let q = at + 16;
    let clut_size = u32_at(b, q + 4)? as usize;
    let image_size = u32_at(b, q + 8)? as usize;
    let header_size = usize::from(u16_at(b, q + 12)?);
    let colours = usize::from(u16_at(b, q + 14)?);
    let kind = *b.get(q + 19).ok_or_else(|| invalid("TIM2 header"))?;
    let csm1 = sort && colours == 256 && b.get(q + 18).is_some_and(|t| t & 0x80 == 0);
    let (mut w, mut h) = (u32::from(u16_at(b, q + 20)?), u32::from(u16_at(b, q + 22)?));
    if w == 0 || h == 0 || w > MAX_SIDE || h > MAX_SIDE {
        return Err(invalid("TIM2 picture size"));
    }
    let start = q + header_size;
    let mut pixels = b
        .get(start..start + image_size)
        .ok_or_else(|| invalid("TIM2 pixels past the end"))?;
    if let Some((p, ow, oh)) = other {
        (pixels, w, h) = (p, ow, oh);
    }
    let clut = b
        .get(start + image_size..start + image_size + clut_size)
        .ok_or_else(|| invalid("TIM2 palette past the end"))?;
    let n = (w * h) as usize;
    let palette = |i: usize| -> io::Result<[u8; 4]> {
        let i = if csm1 {
            (i & !0x18) | ((i & 0x08) << 1) | ((i & 0x10) >> 1)
        } else {
            i
        };
        if i >= colours {
            return Err(invalid("TIM2 palette index past the palette"));
        }
        clut.get(i * 4..i * 4 + 4)
            .map(|c| [c[0], c[1], c[2], c[3]])
            .ok_or_else(|| invalid("TIM2 palette past the end"))
    };
    let short = || invalid("TIM2 pixels short");
    let mut rgba = Vec::with_capacity(n * 4);
    match kind {
        // 4-bit indexed: the low nibble is the left pixel.
        4 => {
            for k in 0..n {
                let byte = *pixels.get(k / 2).ok_or_else(short)?;
                let i = if k % 2 == 0 { byte & 15 } else { byte >> 4 };
                rgba.extend(palette(usize::from(i))?);
            }
        }
        5 => {
            for k in 0..n {
                rgba.extend(palette(usize::from(*pixels.get(k).ok_or_else(short)?))?);
            }
        }
        3 => rgba.extend_from_slice(pixels.get(..n * 4).ok_or_else(short)?),
        2 => {
            for k in 0..n {
                let p = pixels.get(k * 3..k * 3 + 3).ok_or_else(short)?;
                rgba.extend([p[0], p[1], p[2], 255]);
            }
        }
        1 => {
            for k in 0..n {
                let v = u16_at(pixels, k * 2)?;
                let c = |s: u16| (((v >> s) & 31) as u32 * 255 / 31) as u8;
                rgba.extend([c(0), c(5), c(10), if v & 0x8000 != 0 { 255 } else { 0 }]);
            }
        }
        k => return Err(invalid(format!("TIM2 picture type {k}"))),
    }
    Ok(Picture {
        width: w,
        height: h,
        rgba,
    })
}

/// The picture made `width` by `height` (a Birth by Sleep face frame
/// scaled to its HD picture's size).
pub fn scaled(p: Picture, width: u32, height: u32) -> Picture {
    if (p.width, p.height) == (width, height) {
        return p;
    }
    let rgba = image::RgbaImage::from_raw(p.width, p.height, p.rgba)
        .map(|i| image::imageops::resize(&i, width, height, image::imageops::FilterType::Triangle).into_raw())
        .unwrap_or_else(|| vec![0; (width * height * 4) as usize]);
    Picture { width, height, rgba }
}

/// Every picture in `b` (an L2D holds several), up to `limit`, in order.
pub fn all(b: &[u8], limit: usize) -> io::Result<Vec<Picture>> {
    let mut out = Vec::new();
    let mut from = 0;
    while out.len() < limit
        && let Some(found) = b[from..].windows(4).position(|w| w == b"TIM2")
    {
        let at = from + found;
        out.push(read(b, at)?);
        from = at + 4;
    }
    Ok(out)
}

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
    b.get(o..o + 2)
        .map(|s| u16::from_le_bytes([s[0], s[1]]))
        .ok_or_else(|| invalid("TIM2 header past the end"))
}

fn u32_at(b: &[u8], o: usize) -> io::Result<u32> {
    b.get(o..o + 4)
        .map(|s| u32::from_le_bytes([s[0], s[1], s[2], s[3]]))
        .ok_or_else(|| invalid("TIM2 header past the end"))
}

/// Largest side accepted.
const MAX_SIDE: u32 = 4096;

/// The picture whose `TIM2` magic is at `at` in `b`.
pub fn read(b: &[u8], at: usize) -> io::Result<Picture> {
    if b.get(at..at + 4) != Some(b"TIM2") {
        return Err(invalid("not a TIM2 picture"));
    }
    let q = at + 16;
    let clut_size = u32_at(b, q + 4)? as usize;
    let image_size = u32_at(b, q + 8)? as usize;
    let header_size = usize::from(u16_at(b, q + 12)?);
    let colours = usize::from(u16_at(b, q + 14)?);
    let kind = *b.get(q + 19).ok_or_else(|| invalid("TIM2 header"))?;
    let (w, h) = (u32::from(u16_at(b, q + 20)?), u32::from(u16_at(b, q + 22)?));
    if w == 0 || h == 0 || w > MAX_SIDE || h > MAX_SIDE {
        return Err(invalid("TIM2 picture size"));
    }
    let start = q + header_size;
    let pixels = b
        .get(start..start + image_size)
        .ok_or_else(|| invalid("TIM2 pixels past the end"))?;
    let clut = b
        .get(start + image_size..start + image_size + clut_size)
        .ok_or_else(|| invalid("TIM2 palette past the end"))?;
    let n = (w * h) as usize;
    let palette = |i: usize| -> io::Result<[u8; 4]> {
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

#[cfg(test)]
mod tests {
    use super::*;

    /// A synthetic TIM2: one picture of `kind` with the given pixels and
    /// palette.
    fn tim2(kind: u8, w: u16, h: u16, pixels: &[u8], clut: &[u8], colours: u16) -> Vec<u8> {
        let mut b = b"TIM2".to_vec();
        b.extend([4, 0, 1, 0]);
        b.extend([0; 8]);
        let header = 48u16;
        let total = u32::from(header) + pixels.len() as u32 + clut.len() as u32;
        b.extend(total.to_le_bytes());
        b.extend((clut.len() as u32).to_le_bytes());
        b.extend((pixels.len() as u32).to_le_bytes());
        b.extend(header.to_le_bytes());
        b.extend(colours.to_le_bytes());
        b.extend([0, 1, 0, kind]);
        b.extend(w.to_le_bytes());
        b.extend(h.to_le_bytes());
        b.resize(16 + 48, 0);
        b.extend(pixels);
        b.extend(clut);
        b
    }

    #[test]
    fn true_colour_and_indexed_pictures_decode() {
        let px = [1, 2, 3, 4, 5, 6, 7, 8];
        let p = read(&tim2(3, 2, 1, &px, &[], 0), 0).unwrap();
        assert_eq!((p.width, p.height, p.rgba), (2, 1, px.to_vec()));
        let clut = [10, 20, 30, 255, 40, 50, 60, 128];
        let p = read(&tim2(4, 2, 1, &[0x10], &clut, 2), 0).unwrap();
        assert_eq!(p.rgba, [10, 20, 30, 255, 40, 50, 60, 128]);
    }

    #[test]
    fn every_picture_of_a_container_is_found() {
        let mut b = b"L2D@pad.".to_vec();
        b.extend(tim2(3, 1, 1, &[1, 1, 1, 1], &[], 0));
        b.extend(tim2(3, 1, 1, &[2, 2, 2, 2], &[], 0));
        let all = all(&b, 8).unwrap();
        assert_eq!(all.len(), 2);
        assert_eq!(all[1].rgba, [2; 4]);
    }

    #[test]
    fn a_bad_header_or_short_data_is_refused() {
        assert!(read(b"TIM3", 0).is_err());
        let mut b = tim2(3, 2, 2, &[0; 16], &[], 0);
        b.truncate(b.len() - 4);
        assert!(read(&b, 0).is_err());
        let palette_too_small = tim2(5, 1, 1, &[3], &[0; 8], 2);
        assert!(read(&palette_too_small, 0).is_err());
    }
}

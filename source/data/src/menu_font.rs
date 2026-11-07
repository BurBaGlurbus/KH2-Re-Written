//! The menu font of KINGDOM HEARTS HD 1.5+2.5 ReMIX's launcher menus
//! (`<lang>/font/menufont.inf`, `.cod`, `.tm2`): a glyph sheet of fixed
//! cells, with each glyph's code, cell and advance.
//!
//! [Ghidra trace of the collection launcher, private spec
//! launcher-menu-20261107 §4] `.inf` (16 bytes): u16 glyph count, u16
//! sheet width, u16 sheet height, u8 cell width, u8 cell height. `.cod`:
//! 8 bytes per glyph, u16 UTF-16 code, u16 x, u16 y (the cell's corner in
//! the sheet), u8 0, u8 advance in cell pixels. No glyph for the space.
//! Text layout (0x140143f30): a glyph is drawn `size` wide and `size *
//! cell_h / cell_w` tall; the pen moves `advance * size / cell_w` plus the
//! letter spacing; a space moves `((size - 2) * size / cell_w) / 2` plus the
//! spacing; UVs are inset one texel.
use std::collections::HashMap;
use std::io;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Glyph {
    pub x: u16,
    pub y: u16,
    pub advance: u8,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MenuFont {
    pub sheet: [u16; 2],
    pub cell: [u8; 2],
    pub glyphs: HashMap<char, Glyph>,
}

fn invalid(why: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, why.to_owned())
}

pub fn read(inf: &[u8], cod: &[u8]) -> io::Result<MenuFont> {
    let u16_at = |b: &[u8], o: usize| -> io::Result<u16> {
        b.get(o..o + 2)
            .map(|s| u16::from_le_bytes([s[0], s[1]]))
            .ok_or_else(|| invalid("menu font record short"))
    };
    let count = usize::from(u16_at(inf, 0)?);
    let sheet = [u16_at(inf, 2)?, u16_at(inf, 4)?];
    let cell = [
        *inf.get(6)
            .ok_or_else(|| invalid("menu font header short"))?,
        *inf.get(7)
            .ok_or_else(|| invalid("menu font header short"))?,
    ];
    if cell.contains(&0) || sheet.contains(&0) {
        return Err(invalid("menu font cell or sheet size of zero"));
    }
    if cod.len() < count * 8 {
        return Err(invalid("menu font codes shorter than the glyph count"));
    }
    let mut glyphs = HashMap::with_capacity(count);
    for k in 0..count {
        let o = 8 * k;
        let code = u16_at(cod, o)?;
        let (x, y) = (u16_at(cod, o + 2)?, u16_at(cod, o + 4)?);
        if x as u32 + cell[0] as u32 > sheet[0] as u32
            || y as u32 + cell[1] as u32 > sheet[1] as u32
        {
            return Err(invalid("menu font glyph outside the sheet"));
        }
        if let Some(c) = char::from_u32(u32::from(code)) {
            glyphs.insert(
                c,
                Glyph {
                    x,
                    y,
                    advance: cod[o + 7],
                },
            );
        }
    }
    Ok(MenuFont {
        sheet,
        cell,
        glyphs,
    })
}

/// One glyph placed by `MenuFont::layout`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placed {
    /// Top left, from the line's start.
    pub at: [f32; 2],
    /// Width and height.
    pub size: [f32; 2],
    /// Texels u0, v0, u1, v1 (inset one texel).
    pub uv: [f32; 4],
}

impl MenuFont {
    /// The line height of `size`.
    pub fn line_height(&self, size: f32) -> f32 {
        size * f32::from(self.cell[1]) / f32::from(self.cell[0])
    }

    /// The glyphs of `text` at `size` with `spacing` between letters, and
    /// the width of the widest line. Lines end at '\n' (`line_gap` apart);
    /// characters the font lacks are left out.
    pub fn layout(&self, text: &str, size: f32, spacing: f32, line_gap: f32) -> (Vec<Placed>, f32) {
        let cw = f32::from(self.cell[0]);
        let line = self.line_height(size);
        let (mut x, mut y, mut widest) = (0f32, 0f32, 0f32);
        let mut out = Vec::new();
        for c in text.chars() {
            match c {
                '\r' => {}
                '\n' => {
                    widest = widest.max(x);
                    x = 0.;
                    y += line + line_gap;
                }
                ' ' | '\u{3000}' => x += ((size - 2.) * size / cw) / 2. + spacing,
                c => {
                    let Some(g) = self.glyphs.get(&c) else {
                        continue;
                    };
                    out.push(Placed {
                        at: [x, y],
                        size: [size, line],
                        uv: [
                            f32::from(g.x) + 1.,
                            f32::from(g.y) + 1.,
                            f32::from(g.x) + cw,
                            f32::from(g.y) + f32::from(self.cell[1]),
                        ],
                    });
                    x += f32::from(g.advance) * size / cw + spacing;
                }
            }
        }
        (out, widest.max(x))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn font() -> MenuFont {
        let mut inf = vec![2, 0, 0, 1, 0, 1, 32, 32];
        inf.resize(16, 0);
        let mut cod = Vec::new();
        cod.extend([b'A', 0, 0, 0, 0, 0, 0, 20]);
        cod.extend([b'i', 0, 32, 0, 0, 0, 0, 7]);
        read(&inf, &cod).unwrap()
    }

    #[test]
    fn glyphs_read_and_lay_out_as_the_launcher_does() {
        let f = font();
        assert_eq!(
            f.glyphs[&'A'],
            Glyph {
                x: 0,
                y: 0,
                advance: 20
            }
        );
        // Size 16 on 32-pixel cells: 'A' advances 20 * 16 / 32 + 1 = 11.
        let (glyphs, width) = f.layout("Ai", 16., 1., 6.);
        assert_eq!(glyphs.len(), 2);
        assert_eq!(glyphs[1].at, [11., 0.]);
        assert_eq!(glyphs[1].uv, [33., 1., 64., 32.]);
        assert_eq!(width, 11. + 3.5 + 1.);
        // A space: ((16 - 2) * 16 / 32) / 2 + 1 = 4.5; a new line moves
        // down a line and the gap.
        let (glyphs, _) = f.layout("A A\nA", 16., 1., 6.);
        assert_eq!(glyphs[1].at, [15.5, 0.]);
        assert_eq!(glyphs[2].at, [0., 22.]);
        // Unknown characters are left out.
        assert_eq!(f.layout("?", 16., 1., 6.).0.len(), 0);
    }

    #[test]
    fn a_glyph_outside_its_sheet_is_refused() {
        let mut inf = vec![1, 0, 32, 0, 32, 0, 32, 32];
        inf.resize(16, 0);
        assert!(read(&inf, &[b'A', 0, 1, 0, 0, 0, 0, 8]).is_err());
        assert!(read(&inf, &[b'A', 0]).is_err());
    }
}

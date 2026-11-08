//! dk::Radar (vtable 0x1405b2340): the navigation map in the field HUD's
//! top right corner. FUN_14017a470 makes it at HUD start-up from the area
//! map's radar picture that the area script's op 0x0e names (99: none);
//! FUN_1403a17f0 loads `radar.tm2` (frame pieces and the Kingdom Key
//! cursor) once.
//!
//! The picture (a map BAR type-0x0a entry) is a TIM2 whose picture header
//! carries the radar's own numbers: +0x10/+0x14 the pixel of the world
//! origin relative to the picture's centre (i32), +0x24/+0x26 the size,
//! +0x28/+0x30 the view, +0x38 the scale; world units per pixel are
//! scale × 100 / 512 (FUN_14018ba70, FUN_14017a470).
//!
//! The square is 96 × 96 at (x + 400, 16 + stack), x = 85 on a 16:9 frame
//! (0 on 4:3). FUN_14017a790 places the 80 × 80 background, the four 8-unit
//! edges and corners; FUN_140179fe0 draws them, the picture clipped to the
//! square and the cursor rotated by the player's heading, every piece at
//! colour (128, 128, 128) and alpha 0x60. The picture scrolls with the
//! player within `view / 2 − 48` of its origin; past that (always, for the
//! 96-pixel views of the shipped maps) it stays and the cursor moves.
//! Nothing else (enemies, chests) is marked.
//!
//! Drawn only while the save's config bit 3 (Navigation Map) is set, a
//! player exists and no forced battle runs (FUN_1402e53b0, FUN_1403abd00).
use crate::gauge::Draw;
use crate::hud_slots::{self, HudSlots};
use crate::info_bar::clip_quad;
use data::sprite_sequence::Quad;
use std::io;

/// FUN_14017a470: slot 18, sub-slot 1 (height 0), then 16 below the stack.
const SLOT: usize = 18;
const SUB: usize = 1;
const TOP: i32 = 16;
/// The 16:9 x origin (FUN_14014ea50 gives 0 on a 4:3 window).
pub const WIDE_ORIGIN: f32 = 85.;
/// Byte +0xbe5: every piece's alpha (of 0x80).
const ALPHA: f32 = 0x60 as f32 / 128.;
/// FUN_140160ad0's texture coordinates are 1/16 texel units.
pub const UV_UNIT: f32 = 16.;

/// One radar picture of an area map.
#[derive(Clone, Debug, PartialEq)]
pub struct Picture {
    /// +0x10 / +0x14.
    pub origin: [i32; 2],
    pub size: [u32; 2],
    /// +0x28 / +0x30.
    pub view: [u32; 2],
    /// +0x38: world units per pixel × 512 / 100.
    pub scale: u32,
    /// The picture as RGBA8 (alpha 0..255).
    pub rgba: Vec<u8>,
}

fn u16_at(b: &[u8], o: usize) -> io::Result<u16> {
    b.get(o..o + 2)
        .map(|s| u16::from_le_bytes([s[0], s[1]]))
        .ok_or_else(|| invalid("radar picture truncated"))
}

fn u32_at(b: &[u8], o: usize) -> io::Result<u32> {
    b.get(o..o + 4)
        .map(|s| u32::from_le_bytes([s[0], s[1], s[2], s[3]]))
        .ok_or_else(|| invalid("radar picture truncated"))
}

fn invalid(why: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, why.to_owned())
}

impl Picture {
    /// The picture header's fields and its indexed pixels. The CLUT
    /// follows the pixels with the header's colour count (the usual TIM2
    /// sizes at +0x10/+0x14 hold the origin instead); alpha is 0..0x80.
    pub fn read(b: &[u8]) -> io::Result<Self> {
        if b.get(..4) != Some(b"TIM2") {
            return Err(invalid("radar picture is not a TIM2"));
        }
        let origin = [u32_at(b, 0x10)? as i32, u32_at(b, 0x14)? as i32];
        let image_size = u32_at(b, 0x18)? as usize;
        let header = u16_at(b, 0x1c)? as usize;
        let colours = u16_at(b, 0x1e)? as usize;
        let kind = *b.get(0x23).ok_or_else(|| invalid("radar picture header"))?;
        let size = [u16_at(b, 0x24)? as u32, u16_at(b, 0x26)? as u32];
        if size[0] == 0 || size[1] == 0 || size[0] > 2048 || size[1] > 2048 {
            return Err(invalid("radar picture size"));
        }
        let view = [u32_at(b, 0x28)?, u32_at(b, 0x30)?];
        let scale = u32_at(b, 0x38)?;
        let start = 0x10 + header;
        let pixels = b
            .get(start..start + image_size)
            .ok_or_else(|| invalid("radar pixels truncated"))?;
        let clut = b
            .get(start + image_size..start + image_size + colours * 4)
            .ok_or_else(|| invalid("radar palette truncated"))?;
        let n = (size[0] * size[1]) as usize;
        let index = |k: usize| -> Option<usize> {
            match kind {
                4 => pixels
                    .get(k / 2)
                    .map(|&v| (if k.is_multiple_of(2) { v & 15 } else { v >> 4 }) as usize),
                5 => pixels.get(k).map(|&v| v as usize),
                _ => None,
            }
        };
        let mut rgba = Vec::with_capacity(n * 4);
        for k in 0..n {
            let c = index(k)
                .and_then(|i| clut.get(i * 4..i * 4 + 4))
                .ok_or_else(|| invalid("radar pixel outside the palette"))?;
            rgba.extend([c[0], c[1], c[2], (c[3] as u16 * 2).min(255) as u8]);
        }
        Ok(Self {
            origin,
            size,
            view,
            scale,
            rgba,
        })
    }

    /// +0xbc4: world units per pixel.
    pub fn units_per_pixel(&self) -> f32 {
        self.scale as f32 * 100. * (1. / 512.)
    }
}

/// Where the picture and the cursor go for a player at `p` (game world
/// space): the picture's top left and the cursor's offset from the square's
/// centre (FUN_140179fe0, zoom 1).
pub fn layout(pic: &Picture, p: [f32; 3]) -> ([f32; 2], [f32; 2]) {
    let upp = pic.units_per_pixel();
    let px = pic.origin[0] - (p[0] / upp) as i32;
    let pz = (p[2] / upp) as i32 + pic.origin[1];
    let (hx, hz) = ((pic.view[0] / 2) as i32, (pic.view[1] / 2) as i32);
    let cx = px.clamp(48 - hx, (hx - 48).max(48 - hx));
    let cz = pz.clamp(48 - hz, (hz - 48).max(48 - hz));
    let (w, h) = (pic.size[0] as i32, pic.size[1] as i32);
    (
        [
            (cx - (w / 2 + pic.origin[0]) + 448) as f32,
            (cz - (h / 2 + pic.origin[1]) + 48) as f32,
        ],
        [(cx - px) as f32, (cz - pz) as f32],
    )
}

pub struct Radar {
    pub picture: Picture,
    /// The x origin (85 on 16:9).
    pub origin: f32,
    y: f32,
    whole: i32,
    /// The player's game-world position and heading (atan2(f.x, f.z)) as
    /// last updated; `None` hides the radar.
    player: Option<([f32; 3], f32)>,
}

/// One frame piece: layout rect, uv in 1/16 texels, flip (bit 0
/// horizontal, bit 1 vertical; FUN_140160b00).
struct Piece {
    at: [f32; 2],
    size: [f32; 2],
    uv: [i32; 4],
    flip: u8,
}

/// FUN_140179c20 / FUN_14017a790: the edges (top, bottom, left, right) and
/// the corners (top left, top right, bottom left, bottom right).
fn pieces() -> [Piece; 8] {
    let edge_h = [0x188, 8, 0x1f8, 0x78];
    let edge_v = [8, 8, 0x78, 0x78];
    let corner = [8, 0x88, 0x78, 0xf8];
    let p = |at: [f32; 2], size: [f32; 2], uv: [i32; 4], flip: u8| Piece { at, size, uv, flip };
    [
        p([408., 0.], [80., 8.], edge_h, 0),
        p([408., 88.], [80., 8.], edge_h, 2),
        p([400., 8.], [8., 80.], edge_v, 1),
        p([488., 8.], [8., 80.], edge_v, 0),
        p([400., 0.], [8., 8.], corner, 3),
        p([488., 0.], [8., 8.], corner, 2),
        p([400., 88.], [8., 8.], corner, 1),
        p([488., 88.], [8., 8.], corner, 0),
    ]
}

/// The cursor: an Ft4 of 16 × 16 at uv (0x88, 8)–(0x178, 0xf8).
const CURSOR_UV: [i32; 4] = [0x88, 8, 0x178, 0xf8];

fn colour() -> [[f32; 4]; 4] {
    [[1., 1., 1., ALPHA]; 4]
}

impl Radar {
    /// FUN_14017a470 for `picture` (registering a zero height).
    pub fn new(picture: Picture, origin: f32, slots: &mut HudSlots) -> Self {
        slots.register(SLOT, SUB, 0);
        let y = slots.stack(SLOT, SUB);
        Self {
            picture,
            origin,
            y: y as f32,
            whole: y,
            player: None,
        }
    }

    /// FUN_14017a770, and the player the next draw shows (`None` hides it).
    pub fn update(&mut self, slots: &HudSlots, player: Option<([f32; 3], f32)>) {
        hud_slots::ease(&mut self.y, &mut self.whole, slots.stack(SLOT, SUB));
        self.player = player;
    }

    /// FUN_140179fe0: the frame from `frame_sheet` (radar.tm2, uv in 1/16
    /// texels), the picture from `picture_sheet` (uv in 1/16 texels too)
    /// clipped to the square, then the cursor.
    pub fn draw(&self, frame_sheet: usize, picture_sheet: usize) -> Vec<Draw> {
        let Some((p, heading)) = self.player else {
            return Vec::new();
        };
        let (x, y) = (self.origin, (self.whole + TOP) as f32);
        let mut frame = Vec::new();
        for piece in pieces() {
            let [l, t] = [x + piece.at[0], y + piece.at[1]];
            let [r, b] = [l + piece.size[0], t + piece.size[1]];
            let [mut u0, mut v0, mut u1, mut v1] = piece.uv;
            if piece.flip & 1 != 0 {
                std::mem::swap(&mut u0, &mut u1);
            }
            if piece.flip & 2 != 0 {
                std::mem::swap(&mut v0, &mut v1);
            }
            frame.push(Quad {
                corners: [[l, t], [r, t], [l, b], [r, b]],
                uv: [u0, v0, u1, v1],
                colors: colour(),
                blend: 0,
            });
        }
        let (top_left, shift) = layout(&self.picture, p);
        let [w, h] = self.picture.size.map(|v| v as f32);
        let (l, t) = (x + top_left[0], y + top_left[1]);
        let map = Quad {
            corners: [[l, t], [l + w, t], [l, t + h], [l + w, t + h]],
            uv: [0, 0, (w * UV_UNIT) as i32, (h * UV_UNIT) as i32],
            colors: colour(),
            blend: 0,
        };
        let square = [x + 400., y, x + 496., y + 96.];
        let centre = [x + 448. + shift[0], y + 48. + shift[1]];
        let (s, c) = heading.sin_cos();
        let corner = |dx: f32, dy: f32| [centre[0] + dx * c - dy * s, centre[1] + dx * s + dy * c];
        let cursor = Quad {
            corners: [
                corner(-8., -8.),
                corner(8., -8.),
                corner(-8., 8.),
                corner(8., 8.),
            ],
            uv: CURSOR_UV,
            colors: colour(),
            blend: 0,
        };
        vec![
            Draw::Quads {
                quads: frame,
                z: 0,
                sheet: frame_sheet,
            },
            Draw::Quads {
                quads: clip_quad(&map, square).into_iter().collect(),
                z: 0,
                sheet: picture_sheet,
            },
            Draw::Quads {
                quads: vec![cursor],
                z: 0,
                sheet: frame_sheet,
            },
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn picture() -> Picture {
        Picture {
            origin: [-4, -12],
            size: [512, 512],
            view: [96, 96],
            scale: 300,
            rgba: Vec::new(),
        }
    }

    #[test]
    fn a_96_pixel_view_keeps_the_picture_and_moves_the_cursor() {
        let p = picture();
        assert!((p.units_per_pixel() - 58.59375).abs() < 1e-4);
        // At the world origin the picture's pixel (256, 256) is under the
        // cursor: the picture's left is 448 - 256 + 4 and the cursor sits 4
        // right of and 12 below the centre.
        assert_eq!(layout(&p, [0.; 3]), ([196., -196.], [4., 12.]));
        // Ten pixels of +x move only the cursor, ten of +z move it up.
        let (at, shift) = layout(&p, [585.9375, 0., 585.9375]);
        assert_eq!(at, [196., -196.]);
        assert_eq!(shift, [14., 2.]);
    }

    #[test]
    fn a_wider_view_scrolls_the_picture() {
        let mut p = picture();
        p.view = [296, 296];
        let (at, shift) = layout(&p, [585.9375, 0., 0.]);
        assert_eq!(shift, [0., 0.]);
        assert_eq!(at[0], 182.);
    }

    #[test]
    fn the_picture_header_and_palette_are_read() {
        let mut b = b"TIM2".to_vec();
        b.extend([4, 0, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
        b.extend((-4i32).to_le_bytes());
        b.extend((-12i32).to_le_bytes());
        b.extend(2u32.to_le_bytes());
        b.extend(0x30u16.to_le_bytes());
        b.extend(16u16.to_le_bytes());
        b.extend([0, 1, 3, 4]);
        b.extend(2u16.to_le_bytes());
        b.extend(2u16.to_le_bytes());
        b.extend(96u32.to_le_bytes());
        b.extend([0; 4]);
        b.extend(96u32.to_le_bytes());
        b.extend([0; 4]);
        b.extend(300u32.to_le_bytes());
        b.resize(0x40, 0);
        b.extend([0x10, 0x32]);
        for i in 0..16u8 {
            b.extend([i, i, i, 0x80]);
        }
        let p = Picture::read(&b).unwrap();
        assert_eq!(
            (p.origin, p.size, p.view, p.scale),
            ([-4, -12], [2, 2], [96, 96], 300)
        );
        assert_eq!(&p.rgba[..8], &[0, 0, 0, 255, 1, 1, 1, 255]);
        assert_eq!(&p.rgba[8..], &[2, 2, 2, 255, 3, 3, 3, 255]);
    }
}

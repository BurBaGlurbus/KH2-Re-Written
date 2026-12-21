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
//! colour (128, 128, 128) and alpha 0x60.
//!
//! The background and the frame pieces never show their colour: their
//! packets (FUN_140179c20) set FRAME_1 to 0x00ffffff_000800d8, whose
//! FBMSK masks red, green and blue, so they only write destination alpha
//! (0x60 for the untextured background, PRIM 0x106; 0x60 × the texture's
//! alpha for the pieces, PRIM 0x116, whose gold texels fade outward). The
//! picture (PRIM 0x156) then blends with ALPHA_1 0x54, (Cs − Cd) × Ad + Cd:
//! it shows at 0x60 inside the square and fades out over the 8-unit
//! border, a soft dark square with no gold edge. The picture scrolls with the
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
    data::bytes::or_invalid(data::bytes::u16_le(b, o), "radar picture truncated")
}

fn u32_at(b: &[u8], o: usize) -> io::Result<u32> {
    data::bytes::or_invalid(data::bytes::u32_le(b, o), "radar picture truncated")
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
    /// `radar.tm2`'s alpha, for the destination alpha its pieces write.
    frame: Option<FrameAlpha>,
    /// [Rewrite] Marks a code mod put on the map (`map_marker`): each its
    /// place in the game's world space and its colour (0..1).
    pub marks: Vec<([f32; 3], [f32; 4])>,
}

/// `radar.tm2`'s alpha plane (0..1, 0x80 = 1) and its texels per 1/16
/// original texel.
struct FrameAlpha {
    alpha: Vec<f32>,
    size: [usize; 2],
    texel_scale: f32,
}

impl FrameAlpha {
    /// Bilinear alpha at `uv` (1/16 original texels), clamped to the edge.
    fn sample(&self, uv: [f32; 2]) -> f32 {
        let [w, h] = self.size;
        let (u, v) = (
            uv[0] * self.texel_scale - 0.5,
            uv[1] * self.texel_scale - 0.5,
        );
        let (x0, y0) = (u.floor(), v.floor());
        let (fx, fy) = (u - x0, v - y0);
        let at = |x: f32, y: f32| {
            let x = (x.max(0.) as usize).min(w - 1);
            let y = (y.max(0.) as usize).min(h - 1);
            self.alpha[y * w + x]
        };
        let top = at(x0, y0) + (at(x0 + 1., y0) - at(x0, y0)) * fx;
        let bottom = at(x0, y0 + 1.) + (at(x0 + 1., y0 + 1.) - at(x0, y0 + 1.)) * fx;
        top + (bottom - top) * fy
    }
}

/// The destination alpha weight (of 0x60) at `p`, relative to the square's
/// top left: 1 over the background, the frame piece's texture alpha over
/// the border (texture coordinates spread over the piece, then flipped).
fn border_weight(frame: &FrameAlpha, p: [f32; 2]) -> f32 {
    let inside = |v: f32| (8. ..=88.).contains(&v);
    if inside(p[0] - 400.) && inside(p[1]) {
        return 1.;
    }
    let Some(piece) = pieces().into_iter().find(|piece| {
        (piece.at[0]..=piece.at[0] + piece.size[0]).contains(&p[0])
            && (piece.at[1]..=piece.at[1] + piece.size[1]).contains(&p[1])
    }) else {
        return 0.;
    };
    let [mut u0, mut v0, mut u1, mut v1] = piece.uv.map(|v| v as f32);
    if piece.flip & 1 != 0 {
        std::mem::swap(&mut u0, &mut u1);
    }
    if piece.flip & 2 != 0 {
        std::mem::swap(&mut v0, &mut v1);
    }
    let fx = (p[0] - piece.at[0]) / piece.size[0];
    let fy = (p[1] - piece.at[1]) / piece.size[1];
    frame.sample([u0 + (u1 - u0) * fx, v0 + (v1 - v0) * fy])
}

/// Where the picture is cut along one axis of the square (relative to its
/// top left at `start`): the border at the original texel centres, the
/// background in one span.
fn cuts(start: f32) -> Vec<f32> {
    let band = |from: f32| (0..8).map(move |k| start + from + k as f32 * 8. / 7.);
    band(0.).chain(band(88.)).collect()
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
            frame: None,
            marks: Vec::new(),
        }
    }

    /// [Rewrite] The mods' marks as squares of a plain white sheet (any
    /// texel of it), each where its place is on the picture; one outside
    /// the square is left out. Nothing while the radar is hidden.
    pub fn mark_quads(&self) -> Vec<Quad> {
        let Some((p, _)) = self.player else {
            return Vec::new();
        };
        if self.marks.is_empty() {
            return Vec::new();
        }
        let (x, y) = (self.origin, (self.whole + TOP) as f32);
        // The cursor stands at the square's centre plus `shift` for the
        // player's place; a mark stands by its place's difference from his,
        // in the picture's pixels (as `layout` places the picture).
        let (_, shift) = layout(&self.picture, p);
        let upp = self.picture.units_per_pixel();
        let centre = [x + 448. + shift[0], y + 48. + shift[1]];
        let square = [x + 404., y + 4., x + 492., y + 92.];
        self.marks
            .iter()
            .filter_map(|&(q, colour)| {
                let at = [
                    centre[0] + (q[0] - p[0]) / upp,
                    centre[1] + (p[2] - q[2]) / upp,
                ];
                let inside = (square[0]..=square[2]).contains(&at[0])
                    && (square[1]..=square[3]).contains(&at[1]);
                inside.then(|| {
                    let (l, t, r, b) = (at[0] - 2.5, at[1] - 2.5, at[0] + 2.5, at[1] + 2.5);
                    Quad {
                        corners: [[l, t], [r, t], [l, b], [r, b]],
                        uv: [0, 0, 1, 1],
                        colors: [colour; 4],
                        blend: 0,
                    }
                })
            })
            .collect()
    }

    /// `radar.tm2` (`rgba` of `size`, `texel_scale` texels per 1/16
    /// original texel): its alpha decides how the picture fades out over
    /// the border. Until then the picture shows at 0x60 in the whole square.
    pub fn set_frame(&mut self, rgba: &[u8], size: [u32; 2], texel_scale: f32) {
        let size = size.map(|v| v as usize);
        if size[0] == 0 || size[1] == 0 || rgba.len() < size[0] * size[1] * 4 {
            return;
        }
        self.frame = Some(FrameAlpha {
            alpha: rgba
                .iter()
                .skip(3)
                .step_by(4)
                .map(|&a| a as f32 / 255.)
                .collect(),
            size,
            texel_scale,
        });
    }

    /// FUN_14017a770, and the player the next draw shows (`None` hides it).
    pub fn update(&mut self, slots: &HudSlots, player: Option<([f32; 3], f32)>) {
        hud_slots::ease(&mut self.y, &mut self.whole, slots.stack(SLOT, SUB));
        self.player = player;
    }

    /// FUN_140179fe0: the picture from `picture_sheet` (uv in 1/16 texels)
    /// clipped to the square, weighted by the destination alpha the
    /// background and frame pieces left (they draw no colour), then the
    /// cursor from `frame_sheet` (radar.tm2, uv in 1/16 texels).
    pub fn draw(&self, frame_sheet: usize, picture_sheet: usize) -> Vec<Draw> {
        let Some((p, heading)) = self.player else {
            return Vec::new();
        };
        let (x, y) = (self.origin, (self.whole + TOP) as f32);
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
        let picture = match &self.frame {
            None => clip_quad(&map, square).into_iter().collect(),
            Some(frame) => {
                let (xs, ys) = (cuts(x + 400.), cuts(y));
                let mut quads = Vec::new();
                for (cy0, cy1) in ys.iter().zip(&ys[1..]) {
                    for (cx0, cx1) in xs.iter().zip(&xs[1..]) {
                        let Some(mut q) = clip_quad(&map, [*cx0, *cy0, *cx1, *cy1]) else {
                            continue;
                        };
                        for (colour, corner) in q.colors.iter_mut().zip(q.corners) {
                            let at = [corner[0] - x, corner[1] - y];
                            colour[3] = ALPHA * border_weight(frame, at);
                        }
                        quads.push(q);
                    }
                }
                quads
            }
        };
        vec![
            Draw::Quads {
                quads: picture,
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

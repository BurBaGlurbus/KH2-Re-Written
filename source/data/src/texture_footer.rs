//! The texture footer of a user's own picture (Mythril Studio's texture
//! animation on an imported look or Keyblade): the chunks a KH2 texture
//! keeps after its CLUTs (OpenKH, "Raw texture", Texture Animation
//! Metadata), `TEXA` patches of animated images over a rectangle, `UVSC`
//! scrolls, `_DMY` padding and the `_KN5` end.
//!
//! Chunk: `char tag[4]; u32 length` then `length` bytes (`_KN5` has no
//! length). TEXA body: `u16 h[12]; i32 slots, animations, images, default`
//! as `model_texture_play` reads it (h0 0x1C, h1 the picture, h3 bits per
//! pixel, h4/h5 the asked numbers' range, h6 animations, h7 images, h8/h9
//! the rectangle's corner, h10/h11 its size); the slot table (u16, the
//! animation + 1 each number asks for, 0 none), the animations' first
//! records (u32), the 8-byte records, then the images, the body padded to
//! 16 bytes and each body 16-byte aligned (a `_DMY` before it when not).
//! UVSC: `u32 index; f32 u, v` (the speeds of the picture `index`, in the
//! units of `SPEED_PER_PIXEL`).
//!
//! [rewrite design: a user's pictures are PNG or JPEG drawn as RGBA, so a
//! patch's images are 32 bits a pixel (`RGBA_BITS`), not indices into the
//! texture's CLUT]
use crate::model_texture_play::{Patch, Record};
use std::io;

/// Bits per pixel of a user's patch images.
pub const RGBA_BITS: u16 = 32;

/// UVSC speed units for one pixel a second (OpenKH: 6,400,000 scrolls 32
/// pixels a second).
pub const SPEED_PER_PIXEL: f32 = 200_000.;

/// The most chunks a footer is read with.
const MOST_CHUNKS: usize = 256;

/// One UV scroll: the picture's index and its speeds.
#[derive(Clone, Debug, PartialEq)]
pub struct Scroll {
    pub index: u32,
    pub u: f32,
    pub v: f32,
}

impl Scroll {
    /// The scroll's speeds in pixels a second.
    pub fn pixels_a_second(&self) -> [f32; 2] {
        [self.u / SPEED_PER_PIXEL, self.v / SPEED_PER_PIXEL]
    }
}

/// A footer's patches (their images RGBA) and scrolls.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Footer {
    pub patches: Vec<Patch>,
    pub scrolls: Vec<Scroll>,
}

fn invalid(message: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message)
}

fn pad(out: &mut Vec<u8>, to: usize) {
    while !out.len().is_multiple_of(to) {
        out.push(0);
    }
}

fn u16s(out: &mut Vec<u8>, words: &[u16]) {
    for w in words {
        out.extend(w.to_le_bytes());
    }
}

/// One TEXA chunk body.
fn texa_body(p: &Patch) -> Vec<u8> {
    let slots = 40usize;
    let slot_bytes = p.id_map.len() * 2;
    let animations = (slots + slot_bytes).next_multiple_of(4);
    let records = animations + p.animations.len() * 4;
    let record_bytes: usize = p.animations.iter().map(|a| a.len() * 8).sum();
    let images = (records + record_bytes).next_multiple_of(16);
    let mut out = Vec::new();
    u16s(
        &mut out,
        &[
            0x1c,
            p.environment as u16,
            0,
            RGBA_BITS,
            p.min_id,
            p.max_id,
            p.animations.len() as u16,
            p.images.len() as u16,
            p.x as u16,
            p.y as u16,
            p.width as u16,
            p.height as u16,
        ],
    );
    let default = p.default_animation.map_or(-1, |d| d as i32);
    for word in [slots as i32, animations as i32, images as i32, default] {
        out.extend(word.to_le_bytes());
    }
    u16s(&mut out, &p.id_map);
    pad(&mut out, 4);
    let mut first = records;
    for a in &p.animations {
        out.extend((first as u32).to_le_bytes());
        first += a.len() * 8;
    }
    for r in p.animations.iter().flatten() {
        let flags = (i32::from(r.control & 15) | (r.jump << 4)) as i16;
        out.extend(flags.to_le_bytes());
        u16s(&mut out, &[r.min_ticks, r.max_ticks, r.image]);
    }
    pad(&mut out, 16);
    for image in &p.images {
        out.extend(image);
    }
    pad(&mut out, 16);
    out
}

/// The footer's bytes: each patch a TEXA chunk, each scroll a UVSC, then
/// `_KN5`.
pub fn write(f: &Footer) -> Vec<u8> {
    let mut out = Vec::new();
    for p in &f.patches {
        // The body starts on 16 bytes.
        if !(out.len() + 8).is_multiple_of(16) {
            out.extend(b"_DMY");
            out.extend(0u32.to_le_bytes());
        }
        let body = texa_body(p);
        out.extend(b"TEXA");
        out.extend((body.len() as u32).to_le_bytes());
        out.extend(body);
    }
    for s in &f.scrolls {
        out.extend(b"UVSC");
        out.extend(12u32.to_le_bytes());
        out.extend(s.index.to_le_bytes());
        out.extend(s.u.to_le_bytes());
        out.extend(s.v.to_le_bytes());
    }
    out.extend(b"_KN5");
    out
}

/// A footer `write` made (or any footer of 32-bit patches): patches of
/// other depths are left out.
pub fn read(bytes: &[u8]) -> io::Result<Footer> {
    let mut f = Footer::default();
    let mut at = 0usize;
    for _ in 0..MOST_CHUNKS {
        let tag = bytes
            .get(at..at + 4)
            .ok_or_else(|| invalid("texture footer ends without _KN5"))?;
        if tag == b"_KN5" {
            return Ok(f);
        }
        let length = bytes
            .get(at + 4..at + 8)
            .map(|b| u32::from_le_bytes(b.try_into().unwrap()) as usize)
            .ok_or_else(|| invalid("texture footer chunk cut short"))?;
        let body = bytes
            .get(at + 8..at + 8 + length)
            .ok_or_else(|| invalid("texture footer chunk runs past the footer"))?;
        match tag {
            b"TEXA" => f
                .patches
                .extend(crate::model_texture_play::read_rgba_body(body)?),
            b"UVSC" if body.len() >= 12 => {
                let word =
                    |i: usize| u32::from_le_bytes(body[i * 4..i * 4 + 4].try_into().unwrap());
                f.scrolls.push(Scroll {
                    index: word(0),
                    u: f32::from_bits(word(1)),
                    v: f32::from_bits(word(2)),
                });
            }
            _ => {}
        }
        at += 8 + length;
    }
    Err(invalid("texture footer has too many chunks"))
}

/// How a patch plays its images.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Play {
    /// The picture's own pixels for a random wait, then the images there
    /// and back (a blink), over and over.
    Blink { wait: [u16; 2], ticks: u16 },
    /// The images in turn, each `ticks` (to `most`, at random), over and
    /// over.
    Loop { ticks: u16, most: u16 },
    /// The images in turn once, the last one kept.
    Once { ticks: u16 },
}

/// The frame records of one animation of `images` images.
pub fn records(play: Play, images: u16) -> Vec<Record> {
    let show = |image: u16, low: u16, high: u16| Record {
        control: 0,
        jump: 0,
        min_ticks: low,
        max_ticks: high.max(low),
        image,
    };
    let mut out = Vec::new();
    match play {
        Play::Blink { wait, ticks } => {
            out.push(Record {
                control: 1,
                jump: 0,
                min_ticks: wait[0],
                max_ticks: wait[1].max(wait[0]),
                image: 0,
            });
            let there: Vec<u16> = (0..images)
                .chain((0..images.saturating_sub(1)).rev())
                .collect();
            out.extend(there.into_iter().map(|i| show(i, ticks, ticks)));
        }
        Play::Loop { ticks, most } => out.extend((0..images).map(|i| show(i, ticks, most))),
        Play::Once { ticks } => out.extend((0..images).map(|i| show(i, ticks, ticks))),
    }
    if out.is_empty() {
        out.push(Record {
            control: 1,
            jump: 0,
            min_ticks: 60,
            max_ticks: 60,
            image: 0,
        });
    }
    let back = -(out.len() as i32);
    out.push(match play {
        Play::Once { .. } => Record {
            control: 3,
            jump: 0,
            min_ticks: 0,
            max_ticks: 0,
            image: 0,
        },
        _ => Record {
            control: 2,
            jump: back,
            min_ticks: 0,
            max_ticks: 0,
            image: 0,
        },
    });
    out
}

/// One patch of `images` (RGBA, `width * height` each) over picture
/// `picture` at `x, y`, playing `play`: always (its idle animation) when
/// `asked` is empty, else only while the game asks for one of `asked`
/// (a motion's face numbers, as the game's own faces answer them).
#[allow(clippy::too_many_arguments)]
pub fn patch(
    picture: usize,
    [x, y, width, height]: [u32; 4],
    images: Vec<Vec<u8>>,
    play: Play,
    asked: &[u16],
) -> Patch {
    let (min_id, max_id) = match (asked.iter().min(), asked.iter().max()) {
        (Some(&lo), Some(&hi)) => (lo, hi),
        _ => (0, 0),
    };
    let id_map = (min_id..=max_id)
        .map(|n| u16::from(asked.contains(&n)))
        .collect();
    Patch {
        environment: picture,
        min_id,
        max_id,
        x,
        y,
        width,
        height,
        id_map,
        animations: vec![records(play, images.len() as u16)],
        images,
        default_animation: asked.is_empty().then_some(0),
        chunk: 0..0,
    }
}

/// A PNG picture as RGBA: its width, height and pixels.
pub fn decode(bytes: &[u8]) -> Option<(u32, u32, Vec<u8>)> {
    let picture = image::load_from_memory(bytes).ok()?.into_rgba8();
    let (w, h) = picture.dimensions();
    Some((w, h, picture.into_raw()))
}

/// A frame picture made into a patch's image of `rect` (`x, y, width,
/// height`) over a picture of `picture` (width, height): the rectangle cut
/// out of a frame the picture's size, a frame the rectangle's size as it
/// is, any other size scaled to it.
pub fn fit(frame: (u32, u32, Vec<u8>), picture: (u32, u32), rect: [u32; 4]) -> Vec<u8> {
    let (fw, fh, pixels) = frame;
    let [x, y, w, h] = rect;
    let at = |px: u32, py: u32| -> [u8; 4] {
        let i = ((py * fw + px) * 4) as usize;
        pixels
            .get(i..i + 4)
            .map_or([0; 4], |p| [p[0], p[1], p[2], p[3]])
    };
    let mut out = Vec::with_capacity((w * h * 4) as usize);
    for row in 0..h {
        for col in 0..w {
            let pixel = if (fw, fh) == picture {
                at(x + col, y + row)
            } else if (fw, fh) == (w, h) {
                at(col, row)
            } else {
                at(col * fw / w.max(1), row * fh / h.max(1))
            };
            out.extend(pixel);
        }
    }
    out
}

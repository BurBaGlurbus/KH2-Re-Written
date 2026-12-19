//! Playable TEXA texture animation of a model's `tim_` chunk: the id map,
//! the per-animation frame records and the replacement image strip that a
//! script's `SeqTextureAnim` (0x19) selects by number (exe kn::TEXAnmWork,
//! FUN_1401c0130 / FUN_1401c06b0 / FUN_1401c0750; private screen-spec 5).
//!
//! Chunk body: `u16 h[12]; i32 id_map, animations, pixels, default`.
//! h1 = texture environment, h3 = bits per pixel (8 here), h4/h5 = id range,
//! h6 = animation count, h7 = image count, h8/h9 = destination x/y in the
//! texture, h10/h11 = image size. Frame record (8 bytes): `i16 flags,
//! u16 dur_min, u16 dur_max, u16 image`; low nibble of flags 0 = show the
//! image, 1 = show no image: the draw patches the texture only for a record
//! whose nibble is 0 (FUN_1401bfe60 gives no pixels otherwise), so the
//! texture's own pixels show; 2 = jump `flags >> 4` records, 3 = stop.
//! Either lasts a random time in `dur_min..=dur_max` (FUN_14019bed0 in
//! FUN_1401c0310 and FUN_1401c0750; the exe draws from the unseeded CRT
//! `rand`, so a blink's period is not reproducible; the midpoint stands
//! in).
use crate::model_texture;
use std::io;

const MAX_RECORDS: usize = 4096;

/// One frame record of an animation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Record {
    pub control: u8,
    /// Signed record offset of a jump (control 2).
    pub jump: i32,
    pub min_ticks: u16,
    pub max_ticks: u16,
    pub image: u16,
}

/// What a texture animation node shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shown {
    /// Image `n` of the patch's strip over the texture.
    Image(u16),
    /// No patch: the texture's own pixels.
    Texture,
}

/// One TEXA chunk: a patch rectangle of one texture and its animations.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Patch {
    pub environment: usize,
    pub min_id: u16,
    pub max_id: u16,
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
    pub id_map: Vec<u16>,
    pub animations: Vec<Vec<Record>>,
    /// 8-bit palette indices, `width * height` per image.
    pub images: Vec<Vec<u8>>,
    /// The model's default (idle) animation, when it names one.
    pub default_animation: Option<usize>,
    /// Where the chunk lies in its texture, tag to end (`read_patches`; empty
    /// from `read_body` alone). The remaster's strip of the patch's images
    /// is the picture made for a place inside it.
    pub chunk: std::ops::Range<usize>,
}

fn invalid(message: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message)
}

fn u16_at(body: &[u8], offset: usize) -> io::Result<u16> {
    crate::bytes::or_invalid(
        crate::bytes::u16_le(body, offset),
        "TEXA field outside its chunk",
    )
}

fn offset_at(body: &[u8], at: usize) -> io::Result<usize> {
    let raw = body
        .get(at..at + 4)
        .map(|b| i32::from_le_bytes(b.try_into().unwrap()))
        .ok_or_else(|| invalid("TEXA header short"))?;
    usize::try_from(raw).map_err(|_| invalid("negative TEXA pointer"))
}

/// Parses one TEXA chunk body; `None` for depths other than 8 bits.
pub fn read_body(body: &[u8]) -> io::Result<Option<Patch>> {
    read_depth(body, 8, 1)
}

/// Parses one TEXA chunk body of 32-bit images (`data::texture_footer`,
/// a user's RGBA picture's): each image is `width * height` RGBA pixels;
/// `None` for other depths.
pub fn read_rgba_body(body: &[u8]) -> io::Result<Option<Patch>> {
    read_depth(body, 32, 4)
}

fn read_depth(body: &[u8], depth: u16, bytes_per_pixel: usize) -> io::Result<Option<Patch>> {
    let h = |i: usize| u16_at(body, i * 2);
    if body.len() < 40 {
        return Err(invalid("short TEXA header"));
    }
    if h(3)? != depth {
        return Ok(None);
    }
    let (min_id, max_id) = (h(4)?, h(5)?);
    let animation_count = h(6)? as usize;
    let image_count = h(7)? as usize;
    let (width, height) = (h(10)? as u32, h(11)? as u32);
    if max_id < min_id || animation_count > 1024 || image_count > 1024 {
        return Err(invalid("TEXA counts outside bounds"));
    }
    let id_map_at = offset_at(body, 24)?;
    let animations_at = offset_at(body, 28)?;
    let pixels_at = offset_at(body, 32)?;
    let default = crate::bytes::or_invalid(
        crate::bytes::i32_le(body, 36),
        "TEXA field outside its chunk",
    )?;
    let id_map = (0..=(max_id - min_id) as usize)
        .map(|i| u16_at(body, id_map_at + i * 2))
        .collect::<io::Result<Vec<_>>>()?;
    let mut animations = Vec::with_capacity(animation_count);
    for a in 0..animation_count {
        let first = offset_at(body, animations_at + a * 4)?;
        let mut records = Vec::new();
        loop {
            let at = first + records.len() * 8;
            let raw = body
                .get(at..at + 8)
                .ok_or_else(|| invalid("TEXA frame record outside its chunk"))?;
            let flags = i16::from_le_bytes([raw[0], raw[1]]);
            let control = (flags & 15) as u8;
            let record = Record {
                control,
                jump: (flags >> 4) as i32,
                min_ticks: u16::from_le_bytes([raw[2], raw[3]]),
                max_ticks: u16::from_le_bytes([raw[4], raw[5]]),
                image: u16::from_le_bytes([raw[6], raw[7]]),
            };
            records.push(record);
            if control == 3 || (control == 2 && record.jump <= 0) {
                break;
            }
            if records.len() >= MAX_RECORDS {
                return Err(invalid("TEXA animation has no terminating record"));
            }
        }
        animations.push(records);
    }
    let size = (width * height) as usize * bytes_per_pixel;
    let mut images = Vec::with_capacity(image_count);
    for i in 0..image_count {
        let start = pixels_at + i * size;
        images.push(
            body.get(start..start + size)
                .ok_or_else(|| invalid("TEXA image outside its chunk"))?
                .to_vec(),
        );
    }
    let default_animation = usize::try_from(default)
        .ok()
        .filter(|&d| d < animation_count);
    Ok(Some(Patch {
        environment: h(1)? as usize,
        min_id,
        max_id,
        x: h(8)? as u32,
        y: h(9)? as u32,
        width,
        height,
        id_map,
        animations,
        images,
        default_animation,
        chunk: 0..0,
    }))
}

/// Every 8-bit TEXA chunk of a `tim_` payload.
pub fn read_patches(bytes: &[u8]) -> io::Result<Vec<Patch>> {
    let layout = model_texture::read_layout(bytes)?;
    let mut patches = Vec::new();
    for chunk in layout.footer.iter().filter(|c| &c.tag == b"TEXA") {
        let start = chunk.offset + 8;
        let body = bytes
            .get(start..start + chunk.length)
            .ok_or_else(|| invalid("TEXA chunk exceeds the texture"))?;
        patches.extend(read_body(body)?.map(|patch| Patch {
            chunk: chunk.offset..start + chunk.length,
            ..patch
        }));
    }
    Ok(patches)
}

impl Patch {
    /// The animation a script number selects (`id_map` is 1-based).
    pub fn animation_for(&self, number: u16) -> Option<usize> {
        if number < self.min_id || number > self.max_id {
            return None;
        }
        match self.id_map[(number - self.min_id) as usize] {
            0 => None,
            n => Some(n as usize - 1),
        }
        .filter(|&a| a < self.animations.len())
    }

    /// What an animation shows `ticks` after it started: a patch image, or
    /// the texture's own pixels for a record that carries none. Random
    /// durations take their midpoint.
    pub fn shown_at(&self, animation: usize, ticks: f32) -> Option<Shown> {
        self.shown_with(animation, ticks, |r, _| {
            (r.min_ticks as f32 + r.max_ticks as f32) / 2.
        })
    }

    /// `shown_at` with each record's duration drawn from its range: the
    /// same `seed` gives the same durations at any `ticks`, so a time can be
    /// asked in any order. (The exe draws from the CRT `rand` as it plays.)
    pub fn shown_at_seeded(&self, animation: usize, ticks: f32, seed: u64) -> Option<Shown> {
        self.shown_with(animation, ticks, |r, step| {
            let (low, high) = (r.min_ticks.min(r.max_ticks), r.min_ticks.max(r.max_ticks));
            // splitmix64 of the seed and the step.
            let mut z = seed.wrapping_add(step.wrapping_mul(0x9e37_79b9_7f4a_7c15));
            z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
            z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
            z ^= z >> 31;
            (u64::from(low) + z % (u64::from(high - low) + 1)) as f32
        })
    }

    fn shown_with(
        &self,
        animation: usize,
        ticks: f32,
        mut duration: impl FnMut(&Record, u64) -> f32,
    ) -> Option<Shown> {
        let records = self.animations.get(animation)?;
        let (mut index, mut t) = (0usize, 0f32);
        let mut shown = None;
        let mut idle_steps = 0usize;
        for step in 0..1_000_000u64 {
            let r = records.get(index)?;
            match r.control {
                0 | 1 => {
                    let d = duration(r, step);
                    shown = Some(if r.control == 0 {
                        Shown::Image(r.image)
                    } else {
                        Shown::Texture
                    });
                    if d > 0. {
                        idle_steps = 0;
                        if ticks < t + d {
                            return shown;
                        }
                        t += d;
                    } else {
                        idle_steps += 1;
                        if idle_steps > records.len() * 2 {
                            return shown;
                        }
                    }
                    index += 1;
                }
                2 => {
                    let next = index as i64 + r.jump as i64;
                    if next < 0 || next as usize >= records.len() {
                        return shown;
                    }
                    idle_steps += 1;
                    if idle_steps > records.len() * 2 {
                        return shown;
                    }
                    index = next as usize;
                }
                _ => return shown,
            }
        }
        shown
    }

    /// The patch's rectangle of a decoded RGBA texture of `texture_width`,
    /// row by row: the texture's own pixels there, kept so `restore` can put
    /// them back.
    pub fn copy_texture(&self, rgba: &[u8], texture_width: u32) -> Vec<u8> {
        self.copy_texture_at(rgba, texture_width, 1)
    }

    /// `copy_texture` on a texture `scale` times the original's size.
    pub fn copy_texture_at(&self, rgba: &[u8], texture_width: u32, scale: u32) -> Vec<u8> {
        let line = (self.width * scale * 4) as usize;
        let mut out = Vec::with_capacity(line * (self.height * scale) as usize);
        for row in 0..self.height * scale {
            let from = (((self.y * scale + row) * texture_width + self.x * scale) * 4) as usize;
            match rgba.get(from..from + line) {
                Some(pixels) => out.extend_from_slice(pixels),
                None => out.resize(out.len() + line, 0),
            }
        }
        out
    }

    /// Puts `copy_texture`'s pixels back.
    pub fn restore(&self, rgba: &mut [u8], texture_width: u32, own: &[u8]) {
        self.restore_at(rgba, texture_width, own, 1);
    }

    /// Where image `image` lies in the strip, in the exe's units: the
    /// strip's logical size and the image's corner. The exe loads a chunk's
    /// images as one picture `width` by `height * image count`
    /// (FUN_1401a26e0) and copies image `n` from `(0, n * height)`
    /// (FUN_1401bfd80 gives the height back as the picture's height over
    /// the image count). G_MN800's strip (544 by 4032, two columns of its
    /// 136 by 144 images at twice the size) is the one the exe lays out
    /// otherwise: FUN_1401d0320 halves its size into the logical one and
    /// puts the images past 2048 rows into the second column.
    fn strip_place(&self, image: u16, strip_size: (u32, u32)) -> ((u64, u64), (u64, u64)) {
        let (width, height) = (u64::from(self.width), u64::from(self.height));
        let count = self.images.len().max(1) as u64;
        let n = u64::from(image);
        if strip_size.1 == 0xfc0 && (width, height) == (0x88, 0x90) {
            let logical = (u64::from(strip_size.0) / 2, u64::from(strip_size.1) / 2);
            let corner = if (n + 1) * height > 0x800 {
                (width, (n - 0x800 / height) * height)
            } else {
                (0, n * height)
            };
            return (logical, corner);
        }
        ((width, height * count), (0, n * height))
    }

    /// Paints image `image` of a strip (the remaster's picture of the
    /// chunk's images, `strip_size` RGBA) onto a texture `scale` times the
    /// original's size. The exe copies the image's rectangle of the strip
    /// in logical units (`strip_place`), which the PC maps onto the
    /// picture by its real size over its logical size in each direction,
    /// then onto the patch. A strip with a row for every image at a
    /// multiple of the patch is a plain cut. One with fewer or more rows
    /// than images (P_EX330, P_MU000_RTN, N_MU050_RTN...) is cut into
    /// image-count equal slices all the same, so a slice need not match
    /// one of its rows.
    pub fn paint_strip(
        &self,
        rgba: &mut [u8],
        texture_width: u32,
        image: u16,
        strip: &[u8],
        strip_size: (u32, u32),
        scale: u32,
    ) {
        let (strip_width, strip_height) = (u64::from(strip_size.0), u64::from(strip_size.1));
        let (width, height) = (
            u64::from(self.width * scale),
            u64::from(self.height * scale),
        );
        let ((logical_width, logical_height), (left, top)) = self.strip_place(image, strip_size);
        if width == 0 || height == 0 || strip_width == 0 || strip_height == 0 {
            return;
        }
        if logical_width == 0 || logical_height == 0 {
            return;
        }
        let (patch_width, patch_height) = (u64::from(self.width), u64::from(self.height));
        // Each target texel takes the strip texel under its centre: logical
        // x = left + (c + 1/2) * patch width / width, real = logical * real
        // size / logical size.
        let columns: Vec<usize> = (0..width)
            .map(|c| {
                let x = ((2 * left * width + (2 * c + 1) * patch_width) * strip_width
                    / (2 * width * logical_width))
                    .min(strip_width - 1);
                (x * 4) as usize
            })
            .collect();
        for row in 0..height {
            let y = ((2 * top * height + (2 * row + 1) * patch_height) * strip_height
                / (2 * height * logical_height))
                .min(strip_height - 1);
            let from = (y * strip_width * 4) as usize;
            let to = ((u64::from(self.y * scale) + row) * u64::from(texture_width)
                + u64::from(self.x * scale)) as usize
                * 4;
            let (Some(dst), Some(src)) = (
                rgba.get_mut(to..to + (width * 4) as usize),
                strip.get(from..from + (strip_width * 4) as usize),
            ) else {
                continue;
            };
            for (d, &c) in dst.as_chunks_mut::<4>().0.iter_mut().zip(&columns) {
                d.copy_from_slice(&src[c..c + 4]);
            }
        }
    }

    /// `restore` for `copy_texture_at`'s pixels.
    pub fn restore_at(&self, rgba: &mut [u8], texture_width: u32, own: &[u8], scale: u32) {
        let line = (self.width * scale * 4) as usize;
        for row in 0..self.height * scale {
            let to = (((self.y * scale + row) * texture_width + self.x * scale) * 4) as usize;
            let from = row as usize * line;
            if let (Some(dst), Some(src)) =
                (rgba.get_mut(to..to + line), own.get(from..from + line))
            {
                dst.copy_from_slice(src);
            }
        }
    }

    /// The image index an animation shows `ticks` after it started
    /// (random durations take their midpoint). A record without an image
    /// counts as its image field here; `shown_at` tells the two apart.
    pub fn image_at(&self, animation: usize, ticks: f32) -> Option<u16> {
        let records = self.animations.get(animation)?;
        let (mut index, mut t) = (0usize, 0f32);
        let mut shown = None;
        let mut idle_steps = 0usize;
        for _ in 0..1_000_000 {
            let r = records.get(index)?;
            match r.control {
                0 | 1 => {
                    let d = if r.control == 1 {
                        (r.min_ticks as f32 + r.max_ticks as f32) / 2.
                    } else {
                        r.min_ticks as f32
                    };
                    shown = Some(r.image);
                    if d > 0. {
                        idle_steps = 0;
                        if ticks < t + d {
                            return shown;
                        }
                        t += d;
                    } else {
                        idle_steps += 1;
                        if idle_steps > records.len() * 2 {
                            return shown;
                        }
                    }
                    index += 1;
                }
                2 => {
                    let next = index as i64 + r.jump as i64;
                    if next < 0 || next as usize >= records.len() {
                        return shown;
                    }
                    idle_steps += 1;
                    if idle_steps > records.len() * 2 {
                        return shown;
                    }
                    index = next as usize;
                }
                _ => return shown,
            }
        }
        shown
    }

    /// Writes one image into a decoded RGBA texture of `texture_width`
    /// through the model's palette (`clut_rgba` = 256 RGBA entries).
    pub fn paint(&self, rgba: &mut [u8], texture_width: u32, image: u16, clut_rgba: &[u8]) {
        let Some(pixels) = self.images.get(image as usize) else {
            return;
        };
        for row in 0..self.height {
            for col in 0..self.width {
                let index = pixels[(row * self.width + col) as usize] as usize;
                let to = (((self.y + row) * texture_width + self.x + col) * 4) as usize;
                if let (Some(dst), Some(src)) = (
                    rgba.get_mut(to..to + 4),
                    clut_rgba.get(index * 4..index * 4 + 4),
                ) {
                    dst.copy_from_slice(src);
                }
            }
        }
    }
}

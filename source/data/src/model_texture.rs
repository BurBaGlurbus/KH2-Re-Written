//! Bounded public model-texture layout and CLUT profile. Pixel swizzle,
//! HD routing, installed materials and animation remain unqualified.
//! Adapted from OpenKH ModelTexture/Tm2/Ps2 at the pin recorded in NOTICE.
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::io;
pub const PROFILE: &str = "openkh_model_texture_layout_clut_v1";
const MAX_BYTES: usize = 32 * 1024 * 1024;
const MAX_IMAGE_READ_BYTES: usize = 128 * 1024 * 1024;
#[derive(Debug, Serialize)]
pub struct Transfer {
    pub words: Vec<u32>,
    pub destination_base: u32,
    pub upload_psm: u32,
    pub data_offset: i32,
    pub quad_word_count: u32,
}
#[derive(Debug, Serialize)]
pub struct Environment {
    pub words: [u64; 20],
    pub address: [u32; 6],
    pub tex0: [u32; 12],
}
impl Environment {
    /// The page's texels the environment's CLAMP register lets it read: x,
    /// y, width, height. REGION_CLAMP (2) keeps MINU..=MAXU, REGION_REPEAT
    /// (3) the first MINU + 1 texels (the mask); REPEAT and CLAMP read the
    /// whole page (`visual::room::EnvRegion`, draw-01 §4.6).
    pub fn region_crop(&self) -> [u32; 4] {
        let [wms, wmt, minu, maxu, minv, maxv] = self.address;
        let (w, h) = (1u32 << self.tex0[3].min(10), 1u32 << self.tex0[4].min(10));
        let axis = |mode: u32, min: u32, max: u32, size: u32| match mode {
            2 if max >= min && max < size => (min, max - min + 1),
            3 if min < size => (0, min + 1),
            _ => (0, size),
        };
        let (x, cw) = axis(wms, minu, maxu, w);
        let (y, ch) = axis(wmt, minv, maxv, h);
        [x, y, cw, ch]
    }
}
#[derive(Debug, Serialize)]
pub struct ImageView {
    pub environment_ordinal: usize,
    pub transfer_ordinal: usize,
    pub width: u32,
    pub height: u32,
    pub indexed_bits_per_pixel: u32,
    pub upload_psm: u32,
    pub data_offset: usize,
    /// The stored bytes: the declared size, or less when the image is
    /// taller than its upload (the rest decodes as zeros).
    pub data_length: usize,
    pub stored_data_sha256: String,
    pub relative_clut_base: i32,
    pub clut_entry_offset: u32,
    pub clut_source_indices: Vec<usize>,
    pub clut_rgba: Vec<[u8; 4]>,
}
#[derive(Debug, Serialize)]
pub struct FooterChunk {
    pub offset: usize,
    pub tag: [u8; 4],
    pub length: usize,
    pub payload_sha256: String,
    pub uv_scroll_words: Option<[u32; 3]>,
}
#[derive(Debug, Serialize)]
pub struct TextureLayout {
    pub profile: &'static str,
    pub header_words: [i32; 9],
    pub disabled: bool,
    pub offset_data: Vec<u8>,
    pub transfers: Vec<Transfer>,
    pub environments: Vec<Environment>,
    pub picture_sha256: Option<String>,
    pub palette_sha256: Option<String>,
    pub images: Vec<ImageView>,
    pub footer: Vec<FooterChunk>,
    pub pixel_swizzle_decoded: bool,
    pub runtime_verified: bool,
}
fn invalid(message: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message)
}
fn range(bytes: &[u8], offset: usize, length: usize) -> io::Result<&[u8]> {
    let end = offset
        .checked_add(length)
        .ok_or_else(|| invalid("texture range overflow"))?;
    bytes
        .get(offset..end)
        .ok_or_else(|| invalid("texture range outside payload"))
}
fn hash(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}
fn bits(word: u64, position: usize, length: usize) -> u32 {
    ((word >> position) & ((1 << length) - 1)) as u32
}
fn clut_index(index: usize, cbp: usize, csa: usize) -> usize {
    (index & 7)
        + (index & 8) * 8
        + (index & 16) / 2
        + (index & !31) * 4
        + (cbp & 7) * 4
        + (cbp & 8) * 128
        + (cbp & 16) * 2
        + (cbp & !31) * 64
        + (csa & 1) * 8
        + (csa & 14) * 64
}
/// A set of a texture entry: its offset in the entry and its bytes.
pub type TextureSet<'a> = (usize, &'a [u8]);

/// The texture sets of a model's texture entry, each with its offset in the
/// entry. An ordinary entry is one set. An entry whose first word is -1 is a
/// container: the count of sets, then each set's offset; every set is a
/// whole texture with its own header (Hades' two skins, which the event
/// record 0x21 fades between). None for an ordinary entry.
pub fn sets(bytes: &[u8]) -> io::Result<Option<Vec<TextureSet<'_>>>> {
    let word = |at: usize| -> io::Result<i32> {
        Ok(i32::from_le_bytes(range(bytes, at, 4)?.try_into().unwrap()))
    };
    if word(0)? != -1 {
        return Ok(None);
    }
    let count = word(4)?;
    if !(1..=16).contains(&count) {
        return Err(invalid("model texture container count outside 1..16"));
    }
    let mut offsets = Vec::new();
    for k in 0..count as usize {
        let at = word(8 + k * 4)?;
        if at < 8 + count * 4
            || at as usize >= bytes.len()
            || offsets.last().is_some_and(|&last| at as usize <= last)
        {
            return Err(invalid("model texture container offsets unordered"));
        }
        offsets.push(at as usize);
    }
    Ok(Some(
        offsets
            .iter()
            .enumerate()
            .map(|(k, &at)| {
                let end = offsets.get(k + 1).copied().unwrap_or(bytes.len());
                (at, &bytes[at..end])
            })
            .collect(),
    ))
}

pub fn read_layout(bytes: &[u8]) -> io::Result<TextureLayout> {
    if bytes.len() > MAX_BYTES {
        return Err(invalid("model texture exceeds 32 MiB"));
    }
    let header = range(bytes, 0, 36)?;
    let header_words =
        std::array::from_fn(|i| i32::from_le_bytes(header[i * 4..i * 4 + 4].try_into().unwrap()));
    let mut result = TextureLayout {
        profile: PROFILE,
        header_words,
        disabled: false,
        offset_data: Vec::new(),
        transfers: Vec::new(),
        environments: Vec::new(),
        picture_sha256: None,
        palette_sha256: None,
        images: Vec::new(),
        footer: Vec::new(),
        pixel_swizzle_decoded: false,
        runtime_verified: false,
    };
    if header_words[0] == -1 {
        result.disabled = true;
        return Ok(result);
    }
    if header_words[0] != 0
        || !(0..=1_048_576).contains(&header_words[1])
        || !(1..=4096).contains(&header_words[2])
        || !(1..=4096).contains(&header_words[3])
        || header_words[4..].iter().any(|&v| v < 36)
    {
        return Err(invalid("unsupported model texture header"));
    }
    let [
        _,
        colors,
        transfers,
        environments,
        map,
        transfer_base,
        environment_base,
        picture_base,
        palette_base,
    ] = header_words.map(|v| v as usize);
    // (A rewrite map with more pictures than a byte names holds two bytes
    // a texture: `map_write::WIDE_PICTURES`.)
    let wide = transfers > crate::map_write::WIDE_PICTURES;
    let named = if wide { environments * 2 } else { environments };
    if map + named > transfer_base
        || transfer_base + (transfers + 1) * 144 > environment_base
        || environment_base + environments * 160 > picture_base
        || picture_base > palette_base
    {
        return Err(invalid("model texture tables overlap or are unordered"));
    }
    result.offset_data = range(bytes, map, named)?.to_vec();
    let picture = range(bytes, picture_base, palette_base - picture_base)?;
    let palette = range(bytes, palette_base, colors * 4)?;
    result.picture_sha256 = Some(hash(picture));
    result.palette_sha256 = Some(hash(palette));
    for ordinal in 0..=transfers {
        let raw = range(bytes, transfer_base + ordinal * 144, 144)?;
        let words: [u32; 36] =
            std::array::from_fn(|i| u32::from_le_bytes(raw[i * 4..i * 4 + 4].try_into().unwrap()));
        let bitblt = u64::from_le_bytes(raw[32..40].try_into().unwrap());
        result.transfers.push(Transfer {
            words: words.to_vec(),
            destination_base: bits(bitblt, 32, 14),
            upload_psm: bits(bitblt, 56, 6),
            data_offset: words[29] as i32,
            quad_word_count: words[24] & 0x7fff,
        });
    }
    let mut image_read_bytes = 0usize;
    for ordinal in 0..environments {
        let raw = range(bytes, environment_base + ordinal * 160, 160)?;
        let words =
            std::array::from_fn(|i| u64::from_le_bytes(raw[i * 8..i * 8 + 8].try_into().unwrap()));
        let address = [(0, 2), (2, 2), (4, 10), (14, 10), (24, 10), (34, 10)]
            .map(|(p, l)| bits(words[16], p, l));
        let tex0 = [
            (0, 14),
            (14, 6),
            (20, 6),
            (26, 4),
            (30, 4),
            (34, 1),
            (35, 2),
            (37, 14),
            (51, 4),
            (55, 1),
            (56, 5),
            (61, 3),
        ]
        .map(|(p, l)| bits(words[14], p, l));
        result.environments.push(Environment {
            words,
            address,
            tex0,
        });
        let transfer_ordinal = if wide {
            usize::from(u16::from_le_bytes([
                result.offset_data[ordinal * 2],
                result.offset_data[ordinal * 2 + 1],
            ]))
        } else {
            result.offset_data[ordinal] as usize
        };
        let transfer = result
            .transfers
            .get(transfer_ordinal + 1)
            .ok_or_else(|| invalid("texture map outside transfer array"))?;
        let width = 1u32 << tex0[3];
        let height = 1u32 << tex0[4];
        let indexed_bits_per_pixel = match tex0[2] {
            19 => 8,
            20 => 4,
            _ => return Err(invalid("texture PSM outside indexed public profile")),
        };
        let data_length = width as usize * height as usize / (8 / indexed_bits_per_pixel) as usize;
        image_read_bytes = image_read_bytes
            .checked_add(data_length)
            .filter(|&total| total <= MAX_IMAGE_READ_BYTES)
            .ok_or_else(|| invalid("cumulative texture image reads exceed 128 MiB"))?;
        let data_offset = usize::try_from(transfer.data_offset)
            .map_err(|_| invalid("negative texture image pointer"))?;
        // A texture taller than its upload whose declared size runs past the
        // payload (WM_SYMBOL_CA: 128x256 over 1536 quadwords) keeps the
        // bytes its transfer uploads; the decoder zero-fills the rest, as
        // OpenKH's GetData does.
        let available = bytes.len().saturating_sub(data_offset);
        let data_length = if data_length <= available {
            data_length
        } else {
            data_length.min(transfer.quad_word_count as usize * 16)
        };
        if data_length == 0 {
            return Err(invalid("texture image has no uploaded bytes"));
        }
        let data = range(bytes, data_offset, data_length)?;
        let relative_clut_base = tex0[7] as i32 - result.transfers[0].destination_base as i32;
        let cbp = usize::try_from(relative_clut_base)
            .map_err(|_| invalid("negative relative CLUT pointer"))?;
        let count = if indexed_bits_per_pixel == 4 { 16 } else { 256 };
        let mut clut_source_indices = Vec::new();
        let mut clut_rgba = Vec::new();
        for index in 0..count {
            let src = clut_index(index, cbp, tex0[10] as usize);
            let color = range(palette, src * 4, 4)?;
            clut_source_indices.push(src);
            clut_rgba.push([color[0], color[1], color[2], color[3].saturating_mul(2)]);
        }
        result.images.push(ImageView {
            environment_ordinal: ordinal,
            transfer_ordinal,
            width,
            height,
            indexed_bits_per_pixel,
            upload_psm: transfer.upload_psm,
            data_offset,
            data_length,
            stored_data_sha256: hash(data),
            relative_clut_base,
            clut_entry_offset: tex0[10],
            clut_source_indices,
            clut_rgba,
        });
    }
    let mut cursor = palette_base + palette.len();
    // (Zero bytes where a chunk would start are padding: tool-made textures
    // are padded out with them, sometimes for kilobytes. They are passed
    // over eight at a time, as a reader skipping unknown empty chunks
    // would; fewer than a chunk's header at the very end is padding too.)
    while cursor < bytes.len() {
        let left = &bytes[cursor..];
        if left.len() >= 8 && left[..8] == [0; 8] {
            cursor += 8;
            continue;
        }
        if left.len() < 8 && left.iter().all(|&b| b == 0) {
            break;
        }
        if result.footer.len() >= 4096 {
            return Err(invalid("texture footer chunk count exceeds limit"));
        }
        let tag: [u8; 4] = range(bytes, cursor, 4)?.try_into().unwrap();
        let (start, length) = if &tag == b"_KN5" {
            (cursor + 4, bytes.len() - cursor - 4)
        } else {
            let length = i32::from_le_bytes(range(bytes, cursor + 4, 4)?.try_into().unwrap());
            if length < 0 {
                return Err(invalid("negative texture footer chunk length"));
            }
            (cursor + 8, length as usize)
        };
        let payload = range(bytes, start, length)?;
        let uv_scroll_words = if &tag == b"UVSC" {
            let raw = range(payload, 0, 12)?;
            Some(std::array::from_fn(|i| {
                u32::from_le_bytes(raw[i * 4..i * 4 + 4].try_into().unwrap())
            }))
        } else {
            None
        };
        result.footer.push(FooterChunk {
            offset: cursor,
            tag,
            length,
            payload_sha256: hash(payload),
            uv_scroll_words,
        });
        cursor = start + length;
    }
    Ok(result)
}

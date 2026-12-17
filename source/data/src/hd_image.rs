//! Bounded HD texture samples. Pixels are stored-channel straight RGBA8, with
//! no color-profile transform or claim about installed shader interpretation.
use image::{ImageFormat, ImageReader, Limits};
use serde::{Deserialize, Serialize};
use std::io::{self, Cursor, Write};

/// (The installed pictures are at most 32 MiB stored and 64 MiB decoded;
/// the bounds leave room for a mod's `mod_files::PICTURE_LIMIT` picture.)
const MAX_INPUT: usize = 160 * 1024 * 1024;
const MAX_RGBA: u64 = 256 * 1024 * 1024;

#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum HdImageFormat {
    Png,
    DdsBc3,
    DdsBgra8,
    /// Any other DDS a mod brings (`decode_other_dds`).
    DdsOther,
}

/// Explicit CPU arithmetic; neither profile qualifies installed GPU behavior.
/// PNG uses the pinned image codec; BGRA8 always records its byte-swap profile.
#[derive(Debug, Default, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum HdPixelDecodeProfile {
    #[default]
    #[serde(rename = "image_0_25_10_stored_rgba8")]
    Image02510StoredRgba8,
    #[serde(rename = "bc3_normalized_nearest_rgba8_v1")]
    Bc3NormalizedNearestRgba8V1,
    #[serde(rename = "legacy_dds_bgra8_straight_rgba8_v1")]
    LegacyDdsBgra8StraightRgba8V1,
    #[serde(rename = "other_dds_top_level_rgba8_v1")]
    OtherDdsTopLevelRgba8V1,
}

pub struct DecodedHdImage {
    pub format: HdImageFormat,
    pub pixel_decode_profile: HdPixelDecodeProfile,
    pub width: u32,
    pub height: u32,
    pub encoded_length: usize,
    pub storage_padding: usize,
    pub pixels_rgba: Vec<u8>,
}

pub const BC3_MIP_LAYOUT_PROFILE: &str = "legacy_dds_bc3_mip_chain_v1";
#[derive(Debug, Clone, Serialize)]
pub struct Bc3MipLevelLayout {
    pub ordinal: u32,
    pub width: u32,
    pub height: u32,
    pub encoded_offset: usize,
    pub encoded_length: usize,
}
#[derive(Debug, Serialize)]
pub struct Bc3MipLayout {
    pub profile: &'static str,
    pub header_words: [u32; 31],
    pub encoded_length: usize,
    pub storage_padding: usize,
    pub rgba_byte_count: usize,
    pub levels: Vec<Bc3MipLevelLayout>,
    pub runtime_verified: bool,
}
pub struct DecodedBc3MipChain {
    pub layout: Bc3MipLayout,
    pub pixel_decode_profile: HdPixelDecodeProfile,
    pub levels_rgba: Vec<Vec<u8>>,
}

fn invalid(message: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message)
}
fn unsupported(message: &str) -> io::Error {
    io::Error::new(io::ErrorKind::Unsupported, message)
}
/// The longest side an HD image may have: the 2D texture limit of the
/// D3D11 feature levels the PC exe asks for (11_1, 11_0; FUN_14013ef00).
/// Some installed textures are tall strips (Mulan's 192 x 7296, a Pride
/// Lands lion's 704 x 8960); the total size stays bounded by the RGBA
/// limits. A device that takes less halves the image when it is made
/// (`visual::texture_limit`).
pub const MAX_SIDE: u32 = 16384;

fn dimensions(width: u32, height: u32) -> io::Result<()> {
    if width == 0 || height == 0 || width > MAX_SIDE || height > MAX_SIDE {
        return Err(invalid("HD image dimensions exceed the inspection bounds"));
    }
    Ok(())
}

fn png_length(bytes: &[u8]) -> io::Result<usize> {
    let mut cursor = 8usize;
    let mut has_data = false;
    let mut data_ended = false;
    let mut has_palette = false;
    while cursor < bytes.len() {
        let header = bytes
            .get(cursor..cursor + 8)
            .ok_or_else(|| invalid("truncated PNG chunk"))?;
        let length = u32::from_be_bytes(header[..4].try_into().unwrap()) as usize;
        let end = cursor
            .checked_add(12)
            .and_then(|v| v.checked_add(length))
            .filter(|end| *end <= bytes.len())
            .ok_or_else(|| invalid("PNG chunk exceeds source"))?;
        let kind = &header[4..8];
        if !kind.iter().all(u8::is_ascii_alphabetic) || !kind[2].is_ascii_uppercase() {
            return Err(invalid("invalid PNG chunk type"));
        }
        if crc32fast::hash(&bytes[cursor + 4..end - 4])
            != u32::from_be_bytes(bytes[end - 4..end].try_into().unwrap())
        {
            return Err(invalid("PNG chunk checksum mismatch"));
        }
        if cursor == 8 {
            if kind != b"IHDR" || length != 13 {
                return Err(invalid("PNG must start with a 13-byte IHDR"));
            }
            dimensions(
                u32::from_be_bytes(bytes[16..20].try_into().unwrap()),
                u32::from_be_bytes(bytes[20..24].try_into().unwrap()),
            )?;
            if bytes[24] == 16 {
                return Err(unsupported(
                    "16-bit PNG channels require a lossless higher-depth representation",
                ));
            }
        } else if kind == b"IHDR" {
            return Err(invalid("duplicate PNG IHDR"));
        }
        match kind {
            b"acTL" | b"fcTL" | b"fdAT" => {
                return Err(unsupported("animated PNG is not a static HD texture"));
            }
            b"IDAT" => {
                if data_ended {
                    return Err(invalid("non-contiguous PNG image data"));
                }
                has_data = true;
            }
            b"IEND" => {
                // The picture ends at its first end chunk, as the PC exes'
                // PNG reader takes it: Birth by Sleep's fruit menu
                // (`arc/menu/40_fruit.arc`) has whole image data, an end
                // chunk, then 166 bytes of an older copy and a second one.
                if length != 0 || !has_data {
                    return Err(invalid("invalid PNG end"));
                }
                return Ok(end);
            }
            b"IHDR" => {}
            b"PLTE" => {
                if has_palette
                    || has_data
                    || length == 0
                    || length > 768
                    || !length.is_multiple_of(3)
                {
                    return Err(invalid("invalid PNG palette length/order"));
                }
                has_palette = true;
            }
            _ if kind[0].is_ascii_uppercase() => {
                return Err(unsupported("unknown critical PNG chunk"));
            }
            _ => {}
        }
        if has_data && kind != b"IDAT" {
            data_ended = true;
        }
        cursor = end;
    }
    Err(invalid("PNG end chunk is missing"))
}

fn dds_layout(bytes: &[u8]) -> io::Result<(HdImageFormat, usize)> {
    if bytes.len() < 128 {
        return Err(invalid("truncated DDS header"));
    }
    let value = |offset| u32::from_le_bytes(bytes[offset..offset + 4].try_into().unwrap());
    if value(4) != 124 || value(76) != 32 || value(8) & 0x1007 != 0x1007 {
        return Err(invalid("invalid DDS header sizes/required flags"));
    }
    let (width, height) = (value(16), value(12));
    dimensions(width, height)?;
    if value(112) != 0 || value(24) > 1 || value(28) > 1 || value(108) & 0x1000 == 0 {
        return Err(unsupported(
            "HD inspection requires single-level 2D legacy DDS",
        ));
    }
    if value(80) == 0x41 && value(84) == 0 {
        if value(88) != 32
            || [value(92), value(96), value(100), value(104)]
                != [0x00ff_0000, 0x0000_ff00, 0x0000_00ff, 0xff00_0000]
            // The pitch flag (0x8) is required unless the header carries
            // only the required flags; character face sheets (obj/*.a.us)
            // omit it while still storing the tight pitch.
            || (value(8) & 0x100f != 0x100f && value(8) != 0x1007)
            || value(8) & !0x2100f != 0
            || value(20) != width * 4
            || value(108) != 0x1000
            || value(116) != 0
            || value(120) != 0
        {
            return Err(unsupported(
                "BGRA8 DDS inspection requires exact masks and tightly packed rows",
            ));
        }
        let expected = 128 + width as usize * height as usize * 4;
        if bytes.len() != expected {
            return Err(invalid("BGRA8 DDS base-level length differs"));
        }
        return Ok((HdImageFormat::DdsBgra8, expected));
    }
    if value(80) & 4 == 0 || &bytes[84..88] != b"DXT5" {
        return Err(unsupported("DDS pixel format outside BC3/BGRA8 profile"));
    }
    if !width.is_multiple_of(4) || !height.is_multiple_of(4) {
        return Err(unsupported(
            "the pinned BC3 decoder requires complete 4x4 dimensions",
        ));
    }
    let expected = 128 + width as usize / 4 * (height as usize / 4) * 16;
    if bytes.len() != expected {
        return Err(invalid(
            "DDS base-level length differs or extra surfaces are present",
        ));
    }
    Ok((HdImageFormat::DdsBc3, expected))
}

/// `declared_length` comes from validated replacement metadata. Uncompressed
/// alignment bytes remain an opaque source span; their values are not guessed.
pub fn decode_hd_image(bytes: &[u8], declared_length: usize) -> io::Result<DecodedHdImage> {
    decode_hd_image_with_profile(bytes, declared_length, HdPixelDecodeProfile::default())
}

/// Common admission bounds precede either CPU decoder. The override applies
/// only to BC3; the result records the decoder actually used for each image.
pub fn decode_hd_image_with_profile(
    bytes: &[u8],
    declared_length: usize,
    dds_profile: HdPixelDecodeProfile,
) -> io::Result<DecodedHdImage> {
    // The installed game's pictures are of two DDS layouts and PNG, read
    // under tight rules; a mod's picture can be any DDS the PC game's own
    // loader takes, read by `decode_other_dds` when those rules refuse it.
    decode_installed_kinds(bytes, declared_length, dds_profile)
        .or_else(|refused| decode_other_dds(bytes, declared_length).map_err(|_| refused))
}

fn decode_installed_kinds(
    bytes: &[u8],
    declared_length: usize,
    dds_profile: HdPixelDecodeProfile,
) -> io::Result<DecodedHdImage> {
    let (bytes, storage_padding) = logical_hd_input(bytes, declared_length)?;
    let (format, codec, encoded_length) = if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        (HdImageFormat::Png, ImageFormat::Png, png_length(bytes)?)
    } else if bytes.starts_with(b"DDS ") {
        let (format, length) = dds_layout(bytes)?;
        (format, ImageFormat::Dds, length)
    } else {
        return Err(unsupported("unknown HD image signature"));
    };
    decode_single_hd_image(
        bytes,
        storage_padding,
        format,
        codec,
        encoded_length,
        dds_profile,
    )
}

/// The top level of a DDS outside the installed game's two layouts, as
/// mods make them: DXT1, DXT3 or DXT5 blocks (any size, with or without
/// smaller levels after it, with or without the newer `DX10` header), or
/// plain pixels of 8 to 32 bits by the header's channel masks. Bytes after
/// the top level (smaller levels, padding) are passed over. A DXT5 picture
/// with a full set of smaller levels gives the pixels
/// `decode_bc3_mip_chain` gives for its first level.
/// [rewrite design: block arithmetic as `normalized_bc3_blocks`]
fn decode_other_dds(bytes: &[u8], declared_length: usize) -> io::Result<DecodedHdImage> {
    if let Ok(mut chain) = decode_bc3_mip_chain(bytes, declared_length)
        && let Some(level) = chain.layout.levels.first()
    {
        return Ok(DecodedHdImage {
            format: HdImageFormat::DdsBc3,
            pixel_decode_profile: chain.pixel_decode_profile,
            width: level.width,
            height: level.height,
            encoded_length: chain.layout.encoded_length,
            storage_padding: chain.layout.storage_padding,
            pixels_rgba: chain.levels_rgba.swap_remove(0),
        });
    }
    if bytes.len() > MAX_INPUT {
        return Err(invalid("HD image exceeds the input limit"));
    }
    if bytes.len() < 128 || !bytes.starts_with(b"DDS ") {
        return Err(unsupported("not a DDS"));
    }
    let value = |offset: usize| u32::from_le_bytes(bytes[offset..offset + 4].try_into().unwrap());
    let (width, height) = (value(16), value(12));
    dimensions(width, height)?;
    let (w, h) = (width as usize, height as usize);
    if (w * h * 4) as u64 > MAX_RGBA {
        return Err(invalid("HD image exceeds the RGBA limit"));
    }
    enum Kind {
        /// Blocks: 1 (DXT1), 2 (DXT3), 3 (DXT5).
        Blocks(u8),
        /// Plain pixels: bits each, and the red, green, blue, alpha masks.
        Plain(usize, [u32; 4]),
    }
    let pixel_flags = value(80);
    let (kind, data_at) = if pixel_flags & 4 != 0 {
        match &bytes[84..88] {
            b"DXT1" => (Kind::Blocks(1), 128),
            b"DXT2" | b"DXT3" => (Kind::Blocks(2), 128),
            b"DXT4" | b"DXT5" => (Kind::Blocks(3), 128),
            b"DX10" if bytes.len() >= 148 => {
                let kind = match value(128) {
                    70..=72 => Kind::Blocks(1),
                    73..=75 => Kind::Blocks(2),
                    76..=78 => Kind::Blocks(3),
                    27..=32 => Kind::Plain(32, [0xff, 0xff00, 0x00ff_0000, 0xff00_0000]),
                    87 | 90 | 91 => Kind::Plain(32, [0x00ff_0000, 0xff00, 0xff, 0xff00_0000]),
                    88 | 92 | 93 => Kind::Plain(32, [0x00ff_0000, 0xff00, 0xff, 0]),
                    _ => return Err(unsupported("this DDS pixel format is not read")),
                };
                (kind, 148)
            }
            _ => return Err(unsupported("this DDS pixel format is not read")),
        }
    } else {
        let bits = value(88) as usize;
        if ![8, 16, 24, 32].contains(&bits) {
            return Err(unsupported("this DDS pixel size is not read"));
        }
        let alpha = if pixel_flags & 1 != 0 { value(104) } else { 0 };
        // (Grey pictures give their one channel as red.)
        let grey = pixel_flags & 0x2_0000 != 0 && pixel_flags & 0x40 == 0;
        let masks = if grey {
            [value(92), value(92), value(92), alpha]
        } else {
            [value(92), value(96), value(100), alpha]
        };
        (Kind::Plain(bits, masks), 128)
    };
    let data = &bytes[data_at..];
    let nearest = |value: u32, divisor: u32| ((value + divisor / 2) / divisor) as u8;
    let mut rgba = vec![0u8; w * h * 4];
    match kind {
        Kind::Plain(bits, masks) => {
            let size = bits / 8;
            if data.len() < w * h * size {
                return Err(invalid("the DDS ends before its last pixel"));
            }
            for (pixel, out) in data.chunks_exact(size).zip(rgba.as_chunks_mut::<4>().0) {
                let mut word = [0u8; 4];
                word[..size].copy_from_slice(pixel);
                let word = u32::from_le_bytes(word);
                for (channel, mask) in masks.into_iter().enumerate() {
                    out[channel] = if mask == 0 {
                        if channel == 3 { 255 } else { 0 }
                    } else {
                        let shift = mask.trailing_zeros();
                        let most = mask >> shift;
                        nearest(((word & mask) >> shift) * 255, most)
                    };
                }
            }
        }
        Kind::Blocks(kind) => {
            let block = if kind == 1 { 8 } else { 16 };
            let across = w.div_ceil(4);
            if data.len() < across * h.div_ceil(4) * block {
                return Err(invalid("the DDS ends before its last block"));
            }
            for (index, bytes) in data
                .chunks_exact(block)
                .take(across * h.div_ceil(4))
                .enumerate()
            {
                let colour = &bytes[block - 8..];
                let first = u32::from(u16::from_le_bytes([colour[0], colour[1]]));
                let second = u32::from(u16::from_le_bytes([colour[2], colour[3]]));
                // DXT1 with the first colour not above the second has three
                // colours and a clear one.
                let four = kind != 1 || first > second;
                let mut colours = [[0u8; 4]; 4];
                for (channel, (mask, shift)) in [(31, 11), (63, 5), (31, 0)].into_iter().enumerate()
                {
                    let (a, b) = ((first >> shift) & mask, (second >> shift) & mask);
                    colours[0][channel] = nearest(a * 255, mask);
                    colours[1][channel] = nearest(b * 255, mask);
                    if four {
                        colours[2][channel] = nearest((2 * a + b) * 255, 3 * mask);
                        colours[3][channel] = nearest((a + 2 * b) * 255, 3 * mask);
                    } else {
                        colours[2][channel] = nearest((a + b) * 255, 2 * mask);
                    }
                }
                for (selector, colour) in colours.iter_mut().enumerate() {
                    colour[3] = if four || selector < 3 { 255 } else { 0 };
                }
                let selectors = u32::from_le_bytes(colour[4..8].try_into().unwrap());
                let mut alphas = [255u8; 8];
                if kind == 3 {
                    alphas[0] = bytes[0];
                    alphas[1] = bytes[1];
                    let (divisor, end) = if bytes[0] > bytes[1] { (7, 8) } else { (5, 6) };
                    for (selector, alpha) in alphas.iter_mut().enumerate().take(end).skip(2) {
                        *alpha = nearest(
                            (divisor + 1 - selector as u32) * u32::from(bytes[0])
                                + (selector as u32 - 1) * u32::from(bytes[1]),
                            divisor,
                        );
                    }
                    if end == 6 {
                        alphas[6] = 0;
                    }
                }
                let mut alpha_bits = [0u8; 8];
                alpha_bits[..6].copy_from_slice(&bytes[2..8]);
                let alpha_bits = u64::from_le_bytes(alpha_bits);
                for p in 0..16 {
                    let (x, y) = ((index % across) * 4 + p % 4, (index / across) * 4 + p / 4);
                    if x >= w || y >= h {
                        continue;
                    }
                    let mut pixel = colours[((selectors >> (2 * p)) & 3) as usize];
                    match kind {
                        2 => {
                            let nibble = (bytes[p / 2] >> (4 * (p % 2))) & 15;
                            pixel[3] = nibble * 17;
                        }
                        3 => pixel[3] = alphas[((alpha_bits >> (3 * p)) & 7) as usize],
                        _ => {}
                    }
                    rgba[(y * w + x) * 4..(y * w + x) * 4 + 4].copy_from_slice(&pixel);
                }
            }
        }
    }
    Ok(DecodedHdImage {
        format: HdImageFormat::DdsOther,
        pixel_decode_profile: HdPixelDecodeProfile::OtherDdsTopLevelRgba8V1,
        width,
        height,
        encoded_length: bytes.len(),
        storage_padding: 0,
        pixels_rgba: rgba,
    })
}

fn logical_hd_input(bytes: &[u8], declared_length: usize) -> io::Result<(&[u8], usize)> {
    if bytes.len() > MAX_INPUT {
        return Err(invalid("HD image exceeds the input limit"));
    }
    if declared_length == 0
        || declared_length > bytes.len()
        || bytes.len() - declared_length > 15
        || (bytes.len() != declared_length && bytes.len() != declared_length.next_multiple_of(16))
    {
        return Err(invalid(
            "HD image logical length/padded storage range is inconsistent",
        ));
    }
    Ok((&bytes[..declared_length], bytes.len() - declared_length))
}

fn decode_single_hd_image(
    bytes: &[u8],
    storage_padding: usize,
    format: HdImageFormat,
    codec: ImageFormat,
    encoded_length: usize,
    dds_profile: HdPixelDecodeProfile,
) -> io::Result<DecodedHdImage> {
    if format == HdImageFormat::DdsBgra8 {
        let width = u32::from_le_bytes(bytes[16..20].try_into().unwrap());
        let height = u32::from_le_bytes(bytes[12..16].try_into().unwrap());
        let pixels_rgba = bytes[128..]
            .as_chunks::<4>()
            .0
            .iter()
            .flat_map(|&[b, g, r, a]| [r, g, b, a])
            .collect();
        return Ok(DecodedHdImage {
            format,
            pixel_decode_profile: HdPixelDecodeProfile::LegacyDdsBgra8StraightRgba8V1,
            width,
            height,
            encoded_length,
            storage_padding,
            pixels_rgba,
        });
    }
    if format == HdImageFormat::DdsBc3
        && dds_profile == HdPixelDecodeProfile::LegacyDdsBgra8StraightRgba8V1
    {
        return Err(unsupported("BGRA8 profile cannot select a BC3 decoder"));
    }
    if format == HdImageFormat::DdsBc3
        && dds_profile == HdPixelDecodeProfile::Bc3NormalizedNearestRgba8V1
    {
        let width = u32::from_le_bytes(bytes[16..20].try_into().unwrap());
        let height = u32::from_le_bytes(bytes[12..16].try_into().unwrap());
        return Ok(DecodedHdImage {
            format,
            pixel_decode_profile: dds_profile,
            width,
            height,
            encoded_length,
            storage_padding,
            pixels_rgba: normalized_bc3_blocks(&bytes[128..], width as usize, height as usize),
        });
    }
    let mut limits = Limits::default();
    limits.max_image_width = Some(MAX_SIDE);
    limits.max_image_height = Some(MAX_SIDE);
    limits.max_alloc = Some(MAX_RGBA);
    let mut reader = ImageReader::with_format(Cursor::new(&bytes[..encoded_length]), codec);
    reader.limits(limits);
    let pixels = reader
        .decode()
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?
        .into_rgba8();
    let (width, height) = pixels.dimensions();
    Ok(DecodedHdImage {
        format,
        pixel_decode_profile: HdPixelDecodeProfile::Image02510StoredRgba8,
        width,
        height,
        encoded_length,
        storage_padding,
        pixels_rgba: pixels.into_raw(),
    })
}

/// Explicit full-chain admission; the ordinary single-image route still rejects
/// mip chains. Raw count/header words are retained; excessive counts never clamp.
pub fn read_bc3_mip_layout(bytes: &[u8], declared_length: usize) -> io::Result<Bc3MipLayout> {
    let (bytes, storage_padding) = logical_hd_input(bytes, declared_length)?;
    if bytes.len() < 128 || !bytes.starts_with(b"DDS ") {
        return Err(invalid("BC3 mip chain requires a complete DDS header"));
    }
    let header_words = std::array::from_fn(|i| {
        u32::from_le_bytes(bytes[4 + i * 4..8 + i * 4].try_into().unwrap())
    });
    let word = |offset: usize| header_words[offset / 4 - 1];
    let (mut width, mut height) = (word(16), word(12));
    dimensions(width, height)?;
    let count = word(28).max(1);
    let maximum = u32::BITS - width.max(height).leading_zeros();
    if word(4) != 124
        || word(76) != 32
        || word(80) != 4
        || &bytes[84..88] != b"DXT5"
        || word(8) & 0x81007 != 0x81007
        || word(8) & !0xa1007 != 0
        || word(24) > 1
        || word(112) != 0
        || word(116) != 0
        || word(120) != 0
        || count > maximum
        || (count > 1 && (word(8) & 0x20000 == 0 || word(108) != 0x401008))
        || (count == 1 && word(108) != 0x1000)
    {
        return Err(unsupported(
            "BC3 mip header outside bounded legacy 2D profile",
        ));
    }
    let mut layout = Bc3MipLayout {
        profile: BC3_MIP_LAYOUT_PROFILE,
        header_words,
        encoded_length: bytes.len(),
        storage_padding,
        rgba_byte_count: 0,
        levels: Vec::new(),
        runtime_verified: false,
    };
    let mut offset = 128;
    for ordinal in 0..count {
        let length = width.div_ceil(4) as usize * height.div_ceil(4) as usize * 16;
        if ordinal == 0 && word(20) as usize != length {
            return Err(invalid("BC3 mip base linear size differs"));
        }
        layout.rgba_byte_count += width as usize * height as usize * 4;
        if layout.rgba_byte_count > MAX_RGBA as usize {
            return Err(invalid("BC3 mip cumulative RGBA exceeds 64 MiB"));
        }
        layout.levels.push(Bc3MipLevelLayout {
            ordinal,
            width,
            height,
            encoded_offset: offset,
            encoded_length: length,
        });
        offset += length;
        width = (width / 2).max(1);
        height = (height / 2).max(1);
    }
    if offset != bytes.len() {
        return Err(invalid(
            "BC3 mip chain length differs or extra surfaces exist",
        ));
    }
    Ok(layout)
}

pub fn decode_bc3_mip_chain(
    bytes: &[u8],
    declared_length: usize,
) -> io::Result<DecodedBc3MipChain> {
    let layout = read_bc3_mip_layout(bytes, declared_length)?;
    let levels_rgba = layout
        .levels
        .iter()
        .map(|level| {
            normalized_bc3_blocks(
                &bytes[level.encoded_offset..level.encoded_offset + level.encoded_length],
                level.width as usize,
                level.height as usize,
            )
        })
        .collect();
    Ok(DecodedBc3MipChain {
        layout,
        pixel_decode_profile: HdPixelDecodeProfile::Bc3NormalizedNearestRgba8V1,
        levels_rgba,
    })
}

// Public BC3 layout/normalized interpolation, followed by nearest UNORM8.
// Qualification: T024 pinned DirectXTex methods + WIC, finite scalar corpus.
// Called only after bounded single-level or complete-chain admission, preserving hidden
// RGB and straight alpha. No gamma transform, premultiplication or filtering.
fn normalized_bc3_blocks(bytes: &[u8], width: usize, height: usize) -> Vec<u8> {
    let nearest = |value: u32, divisor: u32| ((value + divisor / 2) / divisor) as u8;
    let mut rgba = vec![0; width * height * 4];
    for (block_index, block) in bytes.as_chunks::<16>().0.iter().enumerate() {
        let first = u16::from_le_bytes(block[8..10].try_into().unwrap()) as u32;
        let second = u16::from_le_bytes(block[10..12].try_into().unwrap()) as u32;
        let mut colors = [[0u8; 3]; 4];
        for (channel, (mask, shift)) in [(31, 11), (63, 5), (31, 0)].into_iter().enumerate() {
            let (a, b) = ((first >> shift) & mask, (second >> shift) & mask);
            for (selector, (n, m, divisor)) in [(1, 0, 1), (0, 1, 1), (2, 1, 3), (1, 2, 3)]
                .into_iter()
                .enumerate()
            {
                colors[selector][channel] = nearest((n * a + m * b) * 255, divisor * mask);
            }
        }
        let mut alphas = [0u8; 8];
        alphas[..2].copy_from_slice(&block[..2]);
        let (divisor, end) = if block[0] > block[1] { (7, 8) } else { (5, 6) };
        for (selector, alpha) in alphas.iter_mut().enumerate().take(end).skip(2) {
            *alpha = nearest(
                (divisor + 1 - selector as u32) * block[0] as u32
                    + (selector as u32 - 1) * block[1] as u32,
                divisor,
            );
        }
        if end == 6 {
            alphas[7] = 255;
        }
        let colors_index = u32::from_le_bytes(block[12..16].try_into().unwrap());
        let mut alpha_bytes = [0u8; 8];
        alpha_bytes[..6].copy_from_slice(&block[2..8]);
        let alphas_index = u64::from_le_bytes(alpha_bytes);
        for p in 0..16 {
            let x = (block_index % width.div_ceil(4)) * 4 + p % 4;
            let y = (block_index / width.div_ceil(4)) * 4 + p / 4;
            if x >= width || y >= height {
                continue;
            }
            let position = (y * width + x) * 4;
            rgba[position..position + 3]
                .copy_from_slice(&colors[((colors_index >> (p * 2)) & 3) as usize]);
            rgba[position + 3] = alphas[((alphas_index >> (p * 3)) & 7) as usize];
        }
    }
    rgba
}

impl DecodedHdImage {
    pub fn write_preview(&self, writer: &mut impl Write) -> io::Result<()> {
        crate::font::write_rgba_preview(
            writer,
            self.width as usize,
            self.height as usize,
            &self.pixels_rgba,
        )
    }
}

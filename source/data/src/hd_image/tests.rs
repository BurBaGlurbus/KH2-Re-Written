use super::*;
use image::{ExtendedColorType, ImageEncoder, codecs::png::PngEncoder};

fn decode(bytes: &[u8]) -> io::Result<DecodedHdImage> {
    decode_hd_image(bytes, bytes.len())
}

fn png() -> Vec<u8> {
    let mut bytes = Vec::new();
    PngEncoder::new(&mut bytes)
        .write_image(
            &[1, 2, 3, 0, 200, 100, 50, 128],
            2,
            1,
            ExtendedColorType::Rgba8,
        )
        .unwrap();
    bytes
}
fn chunk(kind: &[u8; 4], data: &[u8]) -> Vec<u8> {
    let mut bytes = (data.len() as u32).to_be_bytes().to_vec();
    bytes.extend(kind);
    bytes.extend(data);
    bytes.extend(crc32fast::hash(&bytes[4..]).to_be_bytes());
    bytes
}
pub(crate) fn dds() -> Vec<u8> {
    let mut bytes = vec![0; 144];
    bytes[..4].copy_from_slice(b"DDS ");
    for (offset, value) in [
        (4, 124u32),
        (8, 0x81007),
        (12, 4),
        (16, 4),
        (20, 16),
        (28, 1),
        (76, 32),
        (80, 4),
        (108, 0x1000),
    ] {
        bytes[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
    }
    bytes[84..88].copy_from_slice(b"DXT5");
    bytes[128] = 255;
    bytes[136..138].copy_from_slice(&0xf800u16.to_le_bytes());
    bytes
}

fn bgra() -> Vec<u8> {
    let mut bytes = dds();
    for (offset, value) in [
        (8, 0x2100fu32),
        (12, 2),
        (16, 3),
        (20, 12),
        (80, 0x41),
        (84, 0),
        (88, 32),
        (92, 0x00ff_0000),
        (96, 0x0000_ff00),
        (100, 0xff),
        (104, 0xff00_0000),
    ] {
        bytes[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
    }
    bytes.truncate(128);
    bytes.extend([
        3, 6, 9, 0, 10, 20, 30, 1, 40, 50, 60, 127, 70, 80, 90, 128, 100, 110, 120, 254, 130, 140,
        150, 255,
    ]);
    bytes
}

fn mip_dds(mut width: u32, mut height: u32, count: u32) -> Vec<u8> {
    let mut bytes = dds();
    for (offset, value) in [
        (8, if count > 1 { 0xa1007 } else { 0x81007 }),
        (12, height),
        (16, width),
        (20, width.div_ceil(4) * height.div_ceil(4) * 16),
        (28, count),
        (108, if count > 1 { 0x401008 } else { 0x1000 }),
    ] {
        bytes[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
    }
    bytes.truncate(128);
    for ordinal in 0..count.max(1) {
        for block in 0..width.div_ceil(4) * height.div_ceil(4) {
            let mut data = [0u8; 16];
            data[0] = 255;
            let color = if (block + ordinal).is_multiple_of(2) {
                0xf800u16
            } else {
                0x07e0
            };
            data[8..10].copy_from_slice(&color.to_le_bytes());
            // Alternating endpoint colors across columns exposes clipping/row stride.
            data[10..12].copy_from_slice(&0x001fu16.to_le_bytes());
            data[12..16].copy_from_slice(&0x44444444u32.to_le_bytes());
            bytes.extend(data);
        }
        width = (width / 2).max(1);
        height = (height / 2).max(1);
    }
    bytes
}

#[test]
fn bc3_complete_chain_retains_layout_and_clips_partial_blocks() {
    let source = mip_dds(5, 7, 3);
    let chain = decode_bc3_mip_chain(&source, source.len()).unwrap();
    assert_eq!(chain.layout.rgba_byte_count, (35 + 6 + 1) * 4);
    assert_eq!(chain.layout.header_words[6], 3);
    assert!(!chain.layout.runtime_verified);
    assert_eq!(
        chain.pixel_decode_profile,
        HdPixelDecodeProfile::Bc3NormalizedNearestRgba8V1
    );
    let shapes: Vec<_> = chain
        .layout
        .levels
        .iter()
        .map(|m| {
            (
                m.ordinal,
                m.width,
                m.height,
                m.encoded_offset,
                m.encoded_length,
            )
        })
        .collect();
    assert_eq!(
        shapes,
        [(0, 5, 7, 128, 64), (1, 2, 3, 192, 16), (2, 1, 1, 208, 16)]
    );
    for (mip, pixels) in chain.layout.levels.iter().zip(&chain.levels_rgba) {
        assert_eq!(pixels.len(), mip.width as usize * mip.height as usize * 4);
        for y in 0..mip.height {
            for x in 0..mip.width {
                let block = y / 4 * mip.width.div_ceil(4) + x / 4;
                let expected = if x % 2 == 1 {
                    [0, 0, 255, 255]
                } else if (block + mip.ordinal).is_multiple_of(2) {
                    [255, 0, 0, 255]
                } else {
                    [0, 255, 0, 255]
                };
                let position = (y * mip.width + x) as usize * 4;
                assert_eq!(&pixels[position..position + 4], &expected);
            }
        }
    }
    assert!(decode(&source).is_err());
}

#[test]
fn bc3_mip_header_counts_lengths_surfaces_and_padding_are_strict() {
    let source = mip_dds(4, 4, 3);
    assert_eq!(
        read_bc3_mip_layout(&source, source.len())
            .unwrap()
            .levels
            .len(),
        3
    );
    for (offset, word) in [
        (4, 123u32),
        (76, 31),
        (80, 5),
        (8, 0x81007),
        (8, 0x8a1007),
        (20, 32),
        (24, 2),
        (28, 4),
        (28, 2),
        (108, 0x1000),
        (112, 0x200),
        (116, 1),
        (120, 1),
        (16, 4097),
        (12, 0),
    ] {
        let mut changed = source.clone();
        changed[offset..offset + 4].copy_from_slice(&word.to_le_bytes());
        assert!(
            read_bc3_mip_layout(&changed, changed.len()).is_err(),
            "offset {offset}, word {word}"
        );
    }
    for length in [0, 127, source.len() - 1, source.len() + 1] {
        assert!(read_bc3_mip_layout(&source, length).is_err());
    }
    let mut extra = source.clone();
    extra.push(0);
    assert!(read_bc3_mip_layout(&extra, extra.len()).is_err());
    let mut single = mip_dds(1, 1, 0);
    let layout = read_bc3_mip_layout(&single, single.len()).unwrap();
    assert_eq!(layout.header_words[6], 0);
    assert_eq!(layout.levels.len(), 1);
    let logical = single.len();
    single.resize(logical + 16, 0xa5);
    assert!(read_bc3_mip_layout(&single, logical).is_err());
    let mut misaligned = source.clone();
    misaligned.truncate(source.len() - 1);
    misaligned.resize(source.len(), 0xa5);
    assert!(read_bc3_mip_layout(&misaligned, source.len() - 1).is_err());
}

#[test]
fn bc3_mip_cumulative_budget_rejects_before_pixel_decode() {
    // A valid compressed chain fits the source bound but RGBA expansion does not.
    let source = mip_dds(4096, 4096, 13);
    assert!(source.len() < MAX_INPUT);
    assert_eq!(
        decode_bc3_mip_chain(&source, source.len())
            .err()
            .unwrap()
            .to_string(),
        "BC3 mip cumulative RGBA exceeds 64 MiB"
    );
}

#[test]
fn bgra_rows_preserve_channels_hidden_rgb_and_storage_padding() {
    let mut source = bgra();
    let length = source.len();
    source.resize(length.next_multiple_of(16), 0xa5);
    for requested in [
        HdPixelDecodeProfile::default(),
        HdPixelDecodeProfile::Bc3NormalizedNearestRgba8V1,
        HdPixelDecodeProfile::LegacyDdsBgra8StraightRgba8V1,
    ] {
        let image = decode_hd_image_with_profile(&source, length, requested).unwrap();
        assert_eq!(image.format, HdImageFormat::DdsBgra8);
        assert_eq!(
            image.pixel_decode_profile,
            HdPixelDecodeProfile::LegacyDdsBgra8StraightRgba8V1
        );
        assert_eq!(
            (
                image.width,
                image.height,
                image.encoded_length,
                image.storage_padding
            ),
            (3, 2, length, 8)
        );
        assert_eq!(
            image.pixels_rgba,
            [
                9, 6, 3, 0, 30, 20, 10, 1, 60, 50, 40, 127, 90, 80, 70, 128, 120, 110, 100, 254,
                150, 140, 130, 255
            ]
        );
    }
}

#[test]
fn bgra_rejects_unknown_masks_pitch_flags_levels_surfaces_and_lengths() {
    let source = bgra();
    for (offset, value) in [
        (4, 123u32),
        (76, 31),
        (80, 0x40),
        (80, 0x45),
        (84, 1),
        (88, 24),
        (92, 0xff),
        (96, 0xff),
        (100, 0xff0000),
        (104, 0),
        (8, 0x21007),
        (8, 0x82100f),
        (20, 16),
        (24, 2),
        (28, 2),
        (108, 0x401008),
        (112, 0x200),
        (116, 1),
        (120, 1),
        (16, 4097),
        (12, 0),
    ] {
        let mut data = source.clone();
        data[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
        assert!(decode(&data).is_err(), "offset {offset}, word {value}");
    }
    assert!(decode(&source[..source.len() - 1]).is_err());
    // Required flags only, with the tight pitch still stored.
    let mut no_pitch_flag = source.clone();
    no_pitch_flag[8..12].copy_from_slice(&0x1007u32.to_le_bytes());
    assert!(decode(&no_pitch_flag).is_ok());
    let mut extra = source;
    extra.push(0);
    assert!(decode(&extra).is_err());
}

#[test]
fn bgra_selection_cannot_silently_choose_bc3_arithmetic() {
    let requested = HdPixelDecodeProfile::LegacyDdsBgra8StraightRgba8V1;
    let source = dds();
    assert_eq!(
        decode_hd_image_with_profile(&source, source.len(), requested)
            .err()
            .unwrap()
            .kind(),
        io::ErrorKind::Unsupported
    );
    let source = png();
    assert_eq!(
        decode_hd_image_with_profile(&source, source.len(), requested)
            .unwrap()
            .pixel_decode_profile,
        HdPixelDecodeProfile::default()
    );
}

#[test]
fn png_preserves_straight_samples_and_separates_storage_padding() {
    let mut bytes = png();
    let encoded = bytes.len();
    bytes.resize(encoded.next_multiple_of(16), 0xab);
    let decoded = decode_hd_image(&bytes, encoded).unwrap();
    assert_eq!(decoded.format, HdImageFormat::Png);
    assert_eq!(
        (
            decoded.width,
            decoded.height,
            decoded.encoded_length,
            decoded.storage_padding
        ),
        (2, 1, encoded, bytes.len() - encoded)
    );
    assert_eq!(decoded.pixels_rgba, [1, 2, 3, 0, 200, 100, 50, 128]);
    assert!(decode_hd_image(&bytes, bytes.len() + 1).is_err());
    bytes.extend([0; 16]);
    assert!(decode_hd_image(&bytes, encoded).is_err());
}

#[test]
fn png_rejects_crc_truncation_animation_unknown_critical_and_oversized_headers() {
    let source = png();
    for prefix in [0, 7, 15, 32, source.len() - 1] {
        assert!(decode(&source[..prefix]).is_err());
    }
    let mut corrupt = source.clone();
    corrupt[29] ^= 1;
    assert!(decode(&corrupt).is_err());
    for kind in [b"acTL", b"ABCD"] {
        let mut bytes = source[..33].to_vec();
        bytes.extend(chunk(kind, &[0; 8]));
        bytes.extend(&source[33..]);
        assert_eq!(
            decode(&bytes).err().unwrap().kind(),
            io::ErrorKind::Unsupported
        );
    }
    let mut oversized = source.clone();
    oversized[16..20].copy_from_slice(&(MAX_SIDE + 1).to_be_bytes());
    let crc = crc32fast::hash(&oversized[12..29]);
    oversized[29..33].copy_from_slice(&crc.to_be_bytes());
    assert!(decode(&oversized).is_err());
    let mut high_depth = source;
    high_depth[24] = 16;
    let crc = crc32fast::hash(&high_depth[12..29]);
    high_depth[29..33].copy_from_slice(&crc.to_be_bytes());
    assert_eq!(
        decode(&high_depth).err().unwrap().kind(),
        io::ErrorKind::Unsupported
    );
}

#[test]
fn bc3_block_and_container_admission_are_separate() {
    let source = dds();
    let decoded = decode(&source).unwrap();
    assert_eq!(
        (decoded.width, decoded.height, decoded.storage_padding),
        (4, 4, 0)
    );
    assert_eq!(decoded.pixels_rgba, [255, 0, 0, 255].repeat(16));
    assert!(decode(&source[..143]).is_err());
    let mut tail = source.clone();
    tail.push(0);
    assert!(decode(&tail).is_err());
    for (offset, value) in [
        (4, 123u32),
        (12, 0),
        (16, u32::MAX),
        (28, 2),
        (112, 0x200),
        (16, 3),
    ] {
        let mut bytes = source.clone();
        bytes[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
        assert!(decode(&bytes).is_err());
    }
    let mut unknown = source;
    unknown[84..88].copy_from_slice(b"DX10");
    assert_eq!(
        decode(&unknown).err().unwrap().kind(),
        io::ErrorKind::Unsupported
    );
}

#[test]
fn explicit_bc3_profile_distinguishes_endpoint_and_alpha_quantization() {
    let mut bytes = dds();
    bytes[128] = 1;
    bytes[129] = 0;
    let mut indices = 0u64;
    for p in 0..16 {
        indices |= (p as u64 % 8) << (p * 3);
    }
    bytes[130..136].copy_from_slice(&indices.to_le_bytes()[..6]);
    bytes[136..138].copy_from_slice(&(3u16 << 11).to_le_bytes());
    bytes[138..140].copy_from_slice(&(3u16 << 11).to_le_bytes());
    let legacy = decode(&bytes).unwrap();
    let normalized = decode_hd_image_with_profile(
        &bytes,
        bytes.len(),
        HdPixelDecodeProfile::Bc3NormalizedNearestRgba8V1,
    )
    .unwrap();
    assert_eq!(&legacy.pixels_rgba[8..12], &[24, 0, 0, 0]);
    assert_eq!(&normalized.pixels_rgba[8..12], &[25, 0, 0, 1]);
    assert_eq!(
        legacy.pixel_decode_profile,
        HdPixelDecodeProfile::Image02510StoredRgba8
    );
    assert_eq!(
        normalized.pixel_decode_profile,
        HdPixelDecodeProfile::Bc3NormalizedNearestRgba8V1
    );
}

#[test]
fn normalized_bc3_preserves_four_colors_hidden_rgb_and_equal_alpha_branch() {
    let mut bytes = dds();
    bytes[128..144].copy_from_slice(&[
        0, 0, 0x88, 0xc6, 0xfa, 0x88, 0xc6, 0xfa, 0, 0, 0, 0xf8, 0xe4, 0xe4, 0xe4, 0xe4,
    ]);
    let normalized = decode_hd_image_with_profile(
        &bytes,
        bytes.len(),
        HdPixelDecodeProfile::Bc3NormalizedNearestRgba8V1,
    )
    .unwrap();
    for (p, pixel) in normalized.pixels_rgba.as_chunks::<4>().0.iter().enumerate() {
        assert_eq!(
            *pixel,
            [
                [0, 0, 0, 0],
                [255, 0, 0, 0],
                [85, 0, 0, 0],
                [170, 0, 0, 0],
                [0, 0, 0, 0],
                [255, 0, 0, 0],
                [85, 0, 0, 0],
                [170, 0, 0, 255]
            ][p % 8]
        );
    }
}

#[test]
fn profiles_share_admission_and_png_always_reports_its_actual_decoder() {
    let profile = HdPixelDecodeProfile::Bc3NormalizedNearestRgba8V1;
    let mut bytes = png();
    let logical = bytes.len();
    bytes.resize(logical.next_multiple_of(16), 0xab);
    let legacy = decode_hd_image(&bytes, logical).unwrap();
    let overridden = decode_hd_image_with_profile(&bytes, logical, profile).unwrap();
    assert_eq!(legacy.pixels_rgba, overridden.pixels_rgba);
    assert_eq!(
        overridden.pixel_decode_profile,
        HdPixelDecodeProfile::default()
    );
    let mut invalid_dds = dds();
    invalid_dds[28..32].copy_from_slice(&2u32.to_le_bytes());
    for bytes in [&invalid_dds[..], &invalid_dds[..143], b"unknown".as_slice()] {
        let legacy = decode_hd_image(bytes, bytes.len()).err().unwrap();
        let normalized = decode_hd_image_with_profile(bytes, bytes.len(), profile)
            .err()
            .unwrap();
        assert_eq!(legacy.kind(), normalized.kind());
    }
    assert!(serde_json::from_str::<HdPixelDecodeProfile>("\"unqualified_gpu\"").is_err());
}

//! Source-bound HUD sheets: a SEQD sequence and the HD replacement of its
//! IMGD, e.g. the gauge from `field2d/<lang>/<world>0field.2dd` or a
//! character face from `obj/<model>.a.<lang>`.
use data::{
    bar, hd_image, image_structure, original_payload, probe_source::ProbeSource,
    replacement_payload, sprite_sequence,
};
use std::io;

pub struct Sheet {
    pub sequence: sprite_sequence::Sequence,
    /// Straight RGBA of the HD replacement for the IMGD.
    pub texture_rgba: Vec<u8>,
    pub texture_size: [u32; 2],
    /// HD texels per original texel.
    pub texel_scale: u32,
}

impl Sheet {
    /// The sheet painted anew with a made world's own picture
    /// (`data::worlds::Own`): its shapes stay, its texture is the picture,
    /// as it is when it is a whole number of times the sheet's size, else
    /// made the size of the picture it stands for. False: the picture does
    /// not read as one, and the sheet is as it was.
    pub fn repaint(&mut self, picture: &data::worlds::Picture) -> bool {
        let scale = self.texel_scale.max(1);
        let base = [self.texture_size[0] / scale, self.texture_size[1] / scale];
        let Some((painted, times)) = picture.fitted(base, scale) else {
            return false;
        };
        self.texture_size = painted.size;
        self.texture_rgba = painted.rgba;
        self.texel_scale = times;
        true
    }
}

const IMGD: u16 = 24;
const SEQD: u16 = 25;

/// Reads the named sequence and its IMGD from the archive at
/// (`index`, `ordinal`, `name_hash`). The archive's IMGD replacements are
/// the last ones, in IMGD order (other textures, such as effect TIM2s, come
/// first); the matching one must be an integer upscale.
pub fn load(
    source: &ProbeSource,
    index: &str,
    ordinal: usize,
    name_hash: [u8; 16],
    name: &[u8; 4],
) -> Result<Sheet, Box<dyn std::error::Error>> {
    load_nth(source, index, ordinal, name_hash, name, None)
}

/// `load` for archives that hold several sheets of one name (a mission's
/// two `ed_?` ends): the `nth` IMGD and SEQD of that name, in BAR order.
/// `None` asks for the only one.
pub fn load_nth(
    source: &ProbeSource,
    index: &str,
    ordinal: usize,
    name_hash: [u8; 16],
    name: &[u8; 4],
    nth: Option<usize>,
) -> Result<Sheet, Box<dyn std::error::Error>> {
    // (A mod's archive without this sheet, or with one that does not read,
    // leaves the game's own in use.)
    data::mod_files::or_installed(&name_hash, &String::from_utf8_lossy(name), || {
        load_nth_as_read(source, index, ordinal, name_hash, name, nth)
    })
}

fn load_nth_as_read(
    source: &ProbeSource,
    index: &str,
    ordinal: usize,
    name_hash: [u8; 16],
    name: &[u8; 4],
    nth: Option<usize>,
) -> Result<Sheet, Box<dyn std::error::Error>> {
    let invalid = |m: &str| io::Error::new(io::ErrorKind::InvalidData, m.to_owned());
    let mut checked = source.open_index(index)?;
    let entry = checked
        .inventory
        .entries
        .get(ordinal)
        .filter(|e| e.name_hash == name_hash)
        .ok_or("HUD archive entry mismatch")?;
    let archive = original_payload::read_original(&mut checked.reader, entry)?.bytes;
    let replacements = replacement_payload::read_all_replacements(&mut checked.reader, entry)?;
    checked.verify_unchanged()?;
    let table = bar::read_bar(&archive)?;
    let slice = |e: &bar::BarEntry| -> io::Result<&[u8]> {
        archive
            .get(e.offset as usize..e.offset as usize + e.size as usize)
            .ok_or_else(|| invalid("BAR entry exceeds archive"))
    };
    let images: Vec<_> = table
        .entries
        .iter()
        .filter(|e| e.entry_type == IMGD)
        .collect();
    let image_slot = images
        .iter()
        .enumerate()
        .filter(|(_, e)| &e.name_bytes == name)
        .nth(nth.unwrap_or(0))
        .map(|(k, _)| k)
        .ok_or("HUD IMGD absent")?;
    let sequences: Vec<_> = table
        .entries
        .iter()
        .filter(|e| e.entry_type == SEQD && &e.name_bytes == name)
        .collect();
    let seq_entry = match (nth, sequences.as_slice()) {
        (None, [one]) => *one,
        (Some(k), all) => *all.get(k).ok_or("HUD sequence absent")?,
        _ => return Err("expected one HUD sequence".into()),
    };
    let sequence = sprite_sequence::read(slice(seq_entry)?)?;
    let header = image_structure::read_imgd_header(slice(images[image_slot])?)?;
    let decode = |hd: &replacement_payload::ReplacementSample| {
        hd_image::decode_hd_image(&hd.bytes, hd.metadata.declared_decompressed_length as usize)
            .map(|d| (d.width, d.height, d.pixels_rgba))
    };
    // The replacement made from this IMGD names it: its original asset
    // offset (flag 0x2000_0000 for a BAR member) lies inside the entry.
    let entry = images[image_slot];
    let own = replacements.iter().find(|r| {
        let at = u64::from(r.metadata.original_asset_offset as u32 & 0x0fff_ffff);
        let (from, size) = (entry.offset as u32 as u64, entry.size as u32 as u64);
        (from..from + size).contains(&at)
    });
    // A file an enabled mod changes keeps an HD picture for this IMGD only
    // where one names it: the pictures the game keeps for its own file are
    // not taken by their place in the list.
    let modded = data::mod_files::provides(&name_hash) || data::mod_files::is_added(&name_hash);
    let hd_pixels = |indexed: &replacement_payload::ReplacementSample| -> Result<(u32, u32, Vec<u8>), Box<dyn std::error::Error>> {
      match decode(indexed) {
        Ok(d) => Ok(d),
        // Some archives (a limit file) keep other replacements (a sound
        // bank) after the images: the IMGDs' replacements are then the run
        // of consecutive replacements that upscale every IMGD, in order, by
        // one integer scale.
        Err(e) => {
            let sizes = images
                .iter()
                .map(|i| {
                    let h = image_structure::read_imgd_header(slice(i)?)?;
                    Ok((u32::from(h.width), u32::from(h.height)))
                })
                .collect::<io::Result<Vec<_>>>()?;
            let decoded: Vec<_> = replacements.iter().map(|r| decode(r).ok()).collect();
            let fits = |k: usize| {
                let first = decoded[k].as_ref()?;
                let scale = first.0.checked_div(sizes.first()?.0).filter(|s| *s > 0)?;
                sizes
                    .iter()
                    .enumerate()
                    .all(|(j, &(w, h))| {
                        decoded
                            .get(k + j)
                            .and_then(Option::as_ref)
                            .is_some_and(|d| d.0 == w * scale && d.1 == h * scale)
                    })
                    .then_some(())
            };
            let start = (0..=replacements.len().saturating_sub(images.len()))
                .rev()
                .find(|&k| fits(k).is_some())
                .ok_or(e)?;
            Ok(replacements
                .get(start + image_slot)
                .and_then(|r| decode(r).ok())
                .ok_or("HUD IMGD absent")?)
        }
      }
    };
    let hd = || -> Result<(u32, u32, Vec<u8>), Box<dyn std::error::Error>> {
        let indexed = match own {
            Some(own) => own,
            None if modded => return Err("no HD picture is kept for this IMGD".into()),
            None => {
                let first_image = replacements
                    .len()
                    .checked_sub(images.len())
                    .ok_or("fewer HD replacements than IMGDs")?;
                &replacements[first_image + image_slot]
            }
        };
        hd_pixels(indexed)
    };
    let (width, height, rgba) = match hd() {
        Ok(d) => d,
        // The IMGD's own pixels, as the PC game draws a picture with no HD
        // one kept for it (a mod's sheet made for the PS2 game).
        Err(e) if modded => data::imgd_write::rgba(slice(images[image_slot])?).map_err(|_| e)?,
        Err(e) => return Err(e),
    };
    let (w, h) = (header.width as u32, header.height as u32);
    if w == 0 || h == 0 {
        return Err("HUD IMGD has no size".into());
    }
    let scale = width / w;
    let (width, height, rgba, scale) = if scale > 0 && width == w * scale && height == h * scale {
        (width, height, rgba, scale)
    } else {
        // A mod's HD picture of another size (the game scales it to the
        // IMGD's frame): resampled to the nearest whole multiple, so the
        // sheet's frames still land on it.
        let scale = ((width as f32 / w as f32).round() as u32).clamp(1, 16);
        let rgba = resample(&rgba, width, height, w * scale, h * scale);
        (w * scale, h * scale, rgba, scale)
    };
    Ok(Sheet {
        sequence,
        texture_size: [width, height],
        texture_rgba: rgba,
        texel_scale: scale,
    })
}

/// `rgba` (`from_w` x `from_h`) at `to_w` x `to_h`, by bilinear filtering.
pub(crate) fn resample(rgba: &[u8], from_w: u32, from_h: u32, to_w: u32, to_h: u32) -> Vec<u8> {
    let (fw, fh) = (from_w.max(1) as usize, from_h.max(1) as usize);
    let texel = |x: usize, y: usize, c: usize| -> f32 {
        f32::from(
            rgba.get((x.min(fw - 1) + y.min(fh - 1) * fw) * 4 + c)
                .copied()
                .unwrap_or(0),
        )
    };
    let mut out = Vec::with_capacity(to_w as usize * to_h as usize * 4);
    for y in 0..to_h as usize {
        let sy = ((y as f32 + 0.5) * fh as f32 / to_h as f32 - 0.5).max(0.0);
        let (y0, ty) = (sy.floor() as usize, sy.fract());
        for x in 0..to_w as usize {
            let sx = ((x as f32 + 0.5) * fw as f32 / to_w as f32 - 0.5).max(0.0);
            let (x0, tx) = (sx.floor() as usize, sx.fract());
            for c in 0..4 {
                let top = texel(x0, y0, c) * (1.0 - tx) + texel(x0 + 1, y0, c) * tx;
                let bottom = texel(x0, y0 + 1, c) * (1.0 - tx) + texel(x0 + 1, y0 + 1, c) * tx;
                out.push((top * (1.0 - ty) + bottom * ty).round() as u8);
            }
        }
    }
    out
}

/// Sora's starting HP and MP from the battle archive's PLRP table (public
/// OpenKH 00battle layout: 128-byte entries after an 8-byte header; id u16,
/// character u8, HP u8, MP u8). Entry id 0 of character 1 (Sora).
pub fn starting_stats(plrp: &[u8]) -> Result<(i32, i32), Box<dyn std::error::Error>> {
    starting_stats_of(plrp, 1)
}

/// The same row for another character (2 Donald, 3 Goofy).
pub fn starting_stats_of(
    plrp: &[u8],
    character: u8,
) -> Result<(i32, i32), Box<dyn std::error::Error>> {
    let count = u32::from_le_bytes(plrp.get(4..8).ok_or("PLRP header")?.try_into()?) as usize;
    if plrp.len() < 8 + count * 128 {
        return Err("PLRP table truncated".into());
    }
    (0..count)
        .map(|i| &plrp[8 + i * 128..8 + i * 128 + 5])
        .find(|e| u16::from_le_bytes([e[0], e[1]]) == 0 && e[2] == character)
        .map(|e| (e[3] as i32, e[4] as i32))
        .ok_or_else(|| "PLRP entry absent".into())
}

/// System font: the HD replacement of fontimage.bar's 'sys' plane and the
/// 'sys' width table from fontinfo.bar (one byte per glyph).
pub struct SystemFont {
    pub rgba: Vec<u8>,
    pub size: [u32; 2],
    /// HD texels per original font texel (original plane 512 wide).
    pub texel_scale: u32,
    pub widths: Vec<u8>,
}

fn read_entry(
    source: &ProbeSource,
    index: &str,
    ordinal: usize,
    name_hash: [u8; 16],
    replacements: bool,
) -> Result<(Vec<u8>, Vec<replacement_payload::ReplacementSample>), Box<dyn std::error::Error>> {
    let mut checked = source.open_index(index)?;
    let entry = checked
        .inventory
        .entries
        .get(ordinal)
        .filter(|e| e.name_hash == name_hash)
        .ok_or("archive entry mismatch")?;
    let archive = original_payload::read_original(&mut checked.reader, entry)?.bytes;
    let hd = if replacements {
        replacement_payload::read_all_replacements(&mut checked.reader, entry)?
    } else {
        Vec::new()
    };
    checked.verify_unchanged()?;
    Ok((archive, hd))
}

fn named<'a>(
    archive: &'a [u8],
    kind: u16,
    name: &[u8; 4],
) -> Result<&'a [u8], Box<dyn std::error::Error>> {
    let table = bar::read_bar(archive)?;
    let e = table
        .entries
        .iter()
        .find(|e| e.entry_type == kind && &e.name_bytes == name)
        .ok_or("BAR entry absent")?;
    archive
        .get(e.offset as usize..e.offset as usize + e.size as usize)
        .ok_or_else(|| "BAR entry exceeds archive".into())
}

/// `image` = msg/<lang>/fontimage.bar, `info` = msg/<lang>/fontinfo.bar,
/// as (index, ordinal, name hash). The font planes (type 36) are replaced
/// in archive order; 'sys' is the first.
pub fn load_system_font(
    source: &ProbeSource,
    image: (&str, usize, [u8; 16]),
    info: (&str, usize, [u8; 16]),
) -> Result<SystemFont, Box<dyn std::error::Error>> {
    load_font(source, image, info, b"sys\0")
}

/// Any font plane of fontimage.bar (e.g. 'sys', 'evt') with its width
/// table of the same name in fontinfo.bar.
pub fn load_font(
    source: &ProbeSource,
    image: (&str, usize, [u8; 16]),
    info: (&str, usize, [u8; 16]),
    plane: &[u8; 4],
) -> Result<SystemFont, Box<dyn std::error::Error>> {
    load_fonts(source, image, info, &[plane])
        .pop()
        .expect("one plane asked for")
}

/// `load_font` for several planes of the same archives: fontimage.bar (with
/// its HD planes) and fontinfo.bar are read once, each plane decoded on its
/// own; each answer is what `load_font` would give for that plane.
pub fn load_fonts(
    source: &ProbeSource,
    image: (&str, usize, [u8; 16]),
    info: (&str, usize, [u8; 16]),
    planes: &[&[u8; 4]],
) -> Vec<Result<SystemFont, Box<dyn std::error::Error>>> {
    type Read = Result<(Vec<u8>, Vec<data::replacement_payload::ReplacementSample>), String>;
    let images: Read =
        read_entry(source, image.0, image.1, image.2, true).map_err(|e| e.to_string());
    let mut infos: Option<Result<Vec<u8>, String>> = None;
    planes
        .iter()
        .map(|plane| -> Result<SystemFont, Box<dyn std::error::Error>> {
            let (images, hd) = images.as_ref().map_err(|e| e.clone())?;
            let planes: Vec<_> = bar::read_bar(images)?
                .entries
                .into_iter()
                .filter(|e| e.entry_type == 36)
                .collect();
            let slot = planes
                .iter()
                .position(|e| &e.name_bytes == *plane)
                .ok_or("font plane absent")?;
            if hd.len() != planes.len() {
                return Err("font HD replacements do not match the planes".into());
            }
            let decoded = hd_image::decode_hd_image(
                &hd[slot].bytes,
                hd[slot].metadata.declared_decompressed_length as usize,
            )?;
            let scale = decoded.width / 512;
            if scale == 0 || decoded.width != 512 * scale {
                return Err("system font HD plane is not an integer upscale".into());
            }
            let infos = infos
                .get_or_insert_with(|| {
                    read_entry(source, info.0, info.1, info.2, false)
                        .map(|(bytes, _)| bytes)
                        .map_err(|e| e.to_string())
                })
                .as_ref()
                .map_err(|e| e.clone())?;
            let widths = named(infos, 2, plane)?.to_vec();
            Ok(SystemFont {
                size: [decoded.width, decoded.height],
                rgba: decoded.pixels_rgba,
                texel_scale: scale,
                widths,
            })
        })
        .collect()
}

/// The message window art: the first SEQD of msg/<lang>/fontinfo.bar
/// ('md_m', FUN_1403e2230) and the 'md_m' IMGD of the world message bar
/// (FUN_1403adc10), whose IMGD replacements come last in IMGD order.
pub fn load_window_sheet(
    source: &ProbeSource,
    info: (&str, usize, [u8; 16]),
    world: (&str, usize, [u8; 16]),
) -> Result<Sheet, Box<dyn std::error::Error>> {
    let (infos, _) = read_entry(source, info.0, info.1, info.2, false)?;
    let table = bar::read_bar(&infos)?;
    let e = table
        .entries
        .iter()
        .find(|e| e.entry_type == SEQD)
        .ok_or("window SEQD absent")?;
    let sequence = sprite_sequence::read(
        infos
            .get(e.offset as usize..e.offset as usize + e.size as usize)
            .ok_or("window SEQD exceeds archive")?,
    )?;
    let (archive, hd) = read_entry(source, world.0, world.1, world.2, true)?;
    let table = bar::read_bar(&archive)?;
    let images: Vec<_> = table
        .entries
        .iter()
        .filter(|e| e.entry_type == IMGD)
        .collect();
    let slot = images
        .iter()
        .position(|e| &e.name_bytes == b"md_m" && e.size > 0)
        .ok_or("window IMGD absent")?;
    let image = images[slot];
    let header = image_structure::read_imgd_header(
        archive
            .get(image.offset as usize..image.offset as usize + image.size as usize)
            .ok_or("window IMGD exceeds archive")?,
    )?;
    let first = hd
        .len()
        .checked_sub(images.len())
        .ok_or("fewer HD replacements than IMGDs")?;
    let r = &hd[first + slot];
    let decoded =
        hd_image::decode_hd_image(&r.bytes, r.metadata.declared_decompressed_length as usize)?;
    let (w, h) = (header.width as u32, header.height as u32);
    let scale = decoded.width / w;
    if scale == 0 || decoded.width != w * scale || decoded.height != h * scale {
        return Err("window HD image is not an integer upscale".into());
    }
    Ok(Sheet {
        sequence,
        texture_size: [decoded.width, decoded.height],
        texture_rgba: decoded.pixels_rgba,
        texel_scale: scale,
    })
}

/// The world whose column of a 19-wide table answers for `world`: a world a
/// mod added has the colours of the world its recipe names for them
/// (`data::worlds`).
fn table_world(world: usize) -> usize {
    usize::from(data::worlds::asset(
        u8::try_from(world).unwrap_or(u8::MAX),
        data::worlds::Asset::Colours,
    ))
}

/// 03system 'ftst' text colour: after {u32 1, u32 count}, 0x50-byte records
/// {u32 id, u32 colour[19 worlds]} (FUN_1403ea860); PS2 0xAABBGGRR.
pub fn ftst_colour(
    system: &[u8],
    id: u32,
    world: usize,
) -> Result<u32, Box<dyn std::error::Error>> {
    let world = table_world(world);
    let table = bar::read_bar(system)?;
    let e = table
        .entries
        .iter()
        .find(|e| &e.name_bytes == b"ftst")
        .ok_or("ftst absent")?;
    let d = system
        .get(e.offset as usize..e.offset as usize + e.size as usize)
        .ok_or("ftst exceeds archive")?;
    let word = |at: usize| {
        d.get(at..at + 4)
            .map(|w| u32::from_le_bytes(w.try_into().unwrap()))
    };
    // Header: u32 version (1), u32 record count.
    let count = word(4).ok_or("ftst header")? as usize;
    (0..count)
        .find(|&k| word(8 + k * 0x50) == Some(id))
        .and_then(|k| word(8 + k * 0x50 + 4 + world * 4))
        .ok_or_else(|| "ftst colour absent".into())
}

/// Every 03system `ftst` colour of a world by id (FUN_1403ea860), for the
/// text's code 0x04.
pub fn ftst_palette(
    system: &[u8],
    world: usize,
) -> Result<crate::dialogue::Palette, Box<dyn std::error::Error>> {
    let world = table_world(world);
    let table = bar::read_bar(system)?;
    let e = table
        .entries
        .iter()
        .find(|e| &e.name_bytes == b"ftst")
        .ok_or("ftst absent")?;
    let d = system
        .get(e.offset as usize..e.offset as usize + e.size as usize)
        .ok_or("ftst exceeds archive")?;
    let word = |at: usize| {
        d.get(at..at + 4)
            .map(|w| u32::from_le_bytes(w.try_into().unwrap()))
    };
    let count = word(4).ok_or("ftst header")? as usize;
    Ok((0..count)
        .filter_map(|k| Some((word(8 + k * 0x50)?, word(8 + k * 0x50 + 4 + world * 4)?)))
        .collect())
}

/// Encoded strings of a message archive (e.g. msg/<lang>/sys.bar) by id &
/// 0x7fff, up to the terminating zero.
/// Messages by id from a message archive; `None` for an absent id.
pub fn load_messages_optional(
    source: &ProbeSource,
    index: &str,
    ordinal: usize,
    name_hash: [u8; 16],
    ids: &[u32],
) -> Result<Vec<Option<Vec<u8>>>, Box<dyn std::error::Error>> {
    let (archive, _) = read_entry(source, index, ordinal, name_hash, false)?;
    let table = bar::read_bar(&archive)?;
    let e = table
        .entries
        .iter()
        .find(|e| e.entry_type == 2)
        .ok_or("message table absent")?;
    let d = archive
        .get(e.offset as usize..e.offset as usize + e.size as usize)
        .ok_or("message table exceeds archive")?;
    let word = |at: usize| -> Result<u32, Box<dyn std::error::Error>> {
        Ok(u32::from_le_bytes(
            d.get(at..at + 4)
                .ok_or("message table truncated")?
                .try_into()?,
        ))
    };
    if word(0)? != 1 {
        return Err("message table header".into());
    }
    let count = word(4)? as usize;
    ids.iter()
        .map(|&id| {
            for k in 0..count {
                if word(8 + k * 8)? & 0x7fff == id & 0x7fff {
                    let start = word(12 + k * 8)? as usize;
                    let rest = d.get(start..).ok_or("message offset outside table")?;
                    // The terminator is a 0 in code position: a code's
                    // parameters (e.g. 0x07's colour) may hold zeros.
                    let mut end = 0;
                    loop {
                        match rest.get(end) {
                            None => return Err("unterminated message".into()),
                            Some(0) => break,
                            Some(&b) if b < 0x20 => end += crate::dialogue::code_length(b),
                            Some(_) => end += 1,
                        }
                    }
                    return Ok(Some(rest[..end.min(rest.len())].to_vec()));
                }
            }
            Ok(None)
        })
        .collect()
}

pub fn load_messages(
    source: &ProbeSource,
    index: &str,
    ordinal: usize,
    name_hash: [u8; 16],
    ids: &[u32],
) -> Result<Vec<Vec<u8>>, Box<dyn std::error::Error>> {
    load_messages_optional(source, index, ordinal, name_hash, ids)?
        .into_iter()
        .zip(ids)
        .map(|(m, id)| m.ok_or_else(|| format!("message {id:#x} absent").into()))
        .collect()
}

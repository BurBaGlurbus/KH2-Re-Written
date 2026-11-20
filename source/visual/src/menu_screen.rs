//! Source-bound 2LD menus (`menu/<lang>/*.2ld`): a BAR with an IMGZ (type
//! 29) of IMGDs and a LAYD (type 28), plus the PKG entry's HD replacements
//! `<LANG>_<name>_2ld<N>.png`. N below the IMGD count replaces that IMGD;
//! higher N are alternates the exe swaps in (e.g. title image 8's device
//! glyph variants, FUN_14012eb70).
use data::{
    bar, hd_image, image_structure, menu_layout, original_payload,
    probe_source::ProbeSource,
    replacement_payload,
    sprite_sequence::{self, Modifiers},
};

pub const IMGZ: u16 = 29;
pub const LAYD: u16 = 28;
pub const IMGD: u16 = 24;

/// An HD image and its texels per original sequence texel.
pub struct Texture {
    pub rgba: Vec<u8>,
    pub size: [u32; 2],
    pub texel_scale: f32,
}

pub struct Menu2ld {
    pub layout: menu_layout::Layout,
    /// Original IMGD sizes, by image index.
    pub image_sizes: Vec<[u32; 2]>,
    /// Every replacement by its number N (`..._2ld<N>.png`).
    pub replacements: Vec<Option<Texture>>,
}

impl Menu2ld {
    /// The replacement N drawn as image `image` (scaled to that IMGD).
    pub fn texture_for(&self, image: usize, n: usize) -> Option<(&Texture, f32)> {
        let t = self.replacements.get(n)?.as_ref()?;
        let w = self.image_sizes.get(image)?[0];
        Some((t, t.size[0] as f32 / w as f32))
    }
}

/// Number N of a `..._2ld<N>.png` (or `.dds`) replacement name.
fn replacement_number(name: &[u8; 32]) -> Option<usize> {
    let end = name.iter().position(|&b| b == 0).unwrap_or(32);
    let name = std::str::from_utf8(&name[..end]).ok()?;
    let stem = name
        .strip_suffix(".png")
        .or_else(|| name.strip_suffix(".dds"))?;
    // A 2LD inside a BAR (gumimenu.bar) names its pictures `..._bar<N>`.
    let digits = stem
        .rsplit_once("_2ld")
        .or_else(|| stem.rsplit_once("_bar"))?
        .1;
    digits.parse().ok()
}

/// A 2LD of bare IMGDs (e.g. `menu/jm_world.2ld`, `menu/jm_top_<code>.2ld`):
/// each IMGD's HD replacement, the last replacements in IMGD order.
pub fn load_images(
    source: &ProbeSource,
    index: &str,
    ordinal: usize,
    name_hash: [u8; 16],
) -> Result<Vec<Texture>, Box<dyn std::error::Error>> {
    let mut checked = source.open_index(index)?;
    let entry = checked
        .inventory
        .entries
        .get(ordinal)
        .filter(|e| e.name_hash == name_hash)
        .ok_or("2LD archive entry mismatch")?;
    let archive = original_payload::read_original(&mut checked.reader, entry)?.bytes;
    // A face file holds more images than one model's limit (jmface_heart: 69).
    let hd = replacement_payload::read_map_replacements(&mut checked.reader, entry)?;
    checked.verify_unchanged()?;
    let table = bar::read_bar(&archive)?;
    let images: Vec<_> = table
        .entries
        .iter()
        .filter(|e| e.entry_type == IMGD)
        .collect();
    // A mod's archive with fewer HD pictures than images (made for the PS2
    // game, or with some pictures only): each image takes the HD picture
    // that names it, else its own pixels, as the PC game draws one.
    if hd.len() < images.len()
        && (data::mod_files::provides(&name_hash) || data::mod_files::is_added(&name_hash))
    {
        return images
            .iter()
            .map(|e| {
                let imgd = archive
                    .get(e.offset as usize..e.offset as usize + e.size as usize)
                    .ok_or("2LD entry exceeds archive")?;
                let own = hd.iter().find(|r| {
                    let at = u64::from(r.metadata.original_asset_offset as u32 & 0x0fff_ffff);
                    let (from, size) = (e.offset as u32 as u64, u64::from(e.size));
                    (from..from + size).contains(&at)
                });
                let header = image_structure::read_imgd_header(imgd)?;
                let (w, h) = (header.width as u32, header.height as u32);
                if let Some(d) = own.and_then(|r| {
                    hd_image::decode_hd_image(
                        &r.bytes,
                        r.metadata.declared_decompressed_length as usize,
                    )
                    .ok()
                }) && w > 0
                    && h > 0
                {
                    let scale = ((d.width as f32 / w as f32).round() as u32).clamp(1, 16);
                    return Ok(Texture {
                        size: [w * scale, h * scale],
                        rgba: crate::hud::resample(
                            &d.pixels_rgba,
                            d.width,
                            d.height,
                            w * scale,
                            h * scale,
                        ),
                        texel_scale: scale as f32,
                    });
                }
                let (width, height, rgba) = data::imgd_write::rgba(imgd)?;
                Ok(Texture {
                    size: [width, height],
                    rgba,
                    texel_scale: 1.0,
                })
            })
            .collect();
    }
    let first = hd
        .len()
        .checked_sub(images.len())
        .ok_or("fewer HD replacements than IMGDs")?;
    // The HD files are stored in name order (`-10` before `-2`): put them
    // back in image order by their number.
    let mut files: Vec<_> = hd[first..].iter().collect();
    let number = |r: &replacement_payload::ReplacementSample| -> Option<usize> {
        let name = &r.metadata.name_bytes;
        let end = name.iter().position(|&b| b == 0).unwrap_or(name.len());
        let stem = std::str::from_utf8(&name[..end]).ok()?;
        let stem = stem.rsplit_once('.')?.0;
        stem.rsplit_once('-')?.1.parse().ok()
    };
    if files.iter().all(|r| number(r).is_some()) {
        files.sort_by_key(|r| number(r));
    }
    images
        .iter()
        .zip(files)
        .map(|(e, r)| {
            let imgd = archive
                .get(e.offset as usize..e.offset as usize + e.size as usize)
                .ok_or("2LD entry exceeds archive")?;
            let h = image_structure::read_imgd_header(imgd)?;
            let (w, h) = (h.width as u32, h.height as u32);
            let d = hd_image::decode_hd_image(
                &r.bytes,
                r.metadata.declared_decompressed_length as usize,
            )?;
            if w == 0 || h == 0 {
                return Err("2LD image has no size".into());
            }
            let scale = d.width / w;
            if scale == 0 || d.width != w * scale || d.height != h * scale {
                // A mod's HD picture of another size (the game scales it
                // to the original's frame): resampled to the nearest whole
                // multiple, as the field HUD's are (`hud::load_nth`).
                let scale = ((d.width as f32 / w as f32).round() as u32).clamp(1, 16);
                return Ok(Texture {
                    size: [w * scale, h * scale],
                    rgba: crate::hud::resample(
                        &d.pixels_rgba,
                        d.width,
                        d.height,
                        w * scale,
                        h * scale,
                    ),
                    texel_scale: scale as f32,
                });
            }
            Ok(Texture {
                size: [d.width, d.height],
                rgba: d.pixels_rgba,
                texel_scale: scale as f32,
            })
        })
        .collect()
}

/// `load_images` for the archive at `path` (found by its name hash); None
/// when the index has no such path.
pub fn load_images_named(
    source: &ProbeSource,
    index: &str,
    path: &str,
) -> Result<Option<Vec<Texture>>, Box<dyn std::error::Error>> {
    let hash = data::name_hash::of_path(path);
    let ordinal = source
        .open_index(index)?
        .inventory
        .entries
        .iter()
        .position(|e| e.name_hash == hash);
    ordinal
        .map(|o| load_images(source, index, o, hash))
        .transpose()
}
/// An image file found by its path's name hash, as its HD replacement:
/// a bare IMGD (`itempic/item-000.imd`) or a BAR whose first IMGD is the
/// picture (`menu/us/at_020_r.bar`, `menu/us/jm_photo/tt11.bin`). None
/// when the index has no such path.
/// A file's original bytes by its path.
pub fn load_file(
    source: &ProbeSource,
    index: &str,
    path: &str,
) -> Result<Vec<u8>, Box<dyn std::error::Error>> {
    let hash = data::name_hash::of_path(path);
    let mut checked = source.open_index(index)?;
    let entry = checked
        .inventory
        .entries
        .iter()
        .find(|e| e.name_hash == hash)
        .ok_or_else(|| format!("{path} not in {index}"))?
        .clone();
    let file = original_payload::read_original(&mut checked.reader, &entry)?.bytes;
    checked.verify_unchanged()?;
    Ok(file)
}

pub fn load_imgd(
    source: &ProbeSource,
    index: &str,
    path: &str,
) -> Result<Option<Texture>, Box<dyn std::error::Error>> {
    let hash = data::name_hash::of_path(path);
    let mut checked = source.open_index(index)?;
    let Some(entry) = checked
        .inventory
        .entries
        .iter()
        .find(|e| e.name_hash == hash)
    else {
        return Ok(None);
    };
    let file = original_payload::read_original(&mut checked.reader, entry)?.bytes;
    let hd = replacement_payload::read_all_replacements(&mut checked.reader, entry)?;
    checked.verify_unchanged()?;
    let imgd: &[u8] = if file.starts_with(b"IMGD") {
        &file
    } else {
        let table = bar::read_bar(&file)?;
        let e = table
            .entries
            .iter()
            .find(|e| e.entry_type == IMGD && e.size > 0)
            .ok_or("image file without an IMGD")?;
        file.get(e.offset as usize..e.offset as usize + e.size as usize)
            .ok_or("IMGD exceeds its file")?
    };
    let h = image_structure::read_imgd_header(imgd)?;
    // A mod's picture with no HD one (made for the PS2 game, or a new item's
    // picture brought alone): its own pixels, as the PC game draws it.
    let Some(r) = hd.last() else {
        if data::mod_files::provides(&hash) || data::mod_files::is_added(&hash) {
            let (width, height, rgba) = data::imgd_write::rgba(imgd)?;
            return Ok(Some(Texture {
                size: [width, height],
                rgba,
                texel_scale: 1.0,
            }));
        }
        return Err("IMGD without HD replacement".into());
    };
    let d = hd_image::decode_hd_image(&r.bytes, r.metadata.declared_decompressed_length as usize)?;
    let w = h.width as u32;
    if w == 0 || h.height == 0 {
        return Err("IMGD has no size".into());
    }
    let scale = d.width / w;
    if scale == 0 || d.width != w * scale || d.height != h.height as u32 * scale {
        // (A mod's HD picture of another size, resampled as a 2LD's is.)
        let scale = ((d.width as f32 / w as f32).round() as u32).clamp(1, 16);
        let to = [w * scale, h.height as u32 * scale];
        return Ok(Some(Texture {
            size: to,
            rgba: crate::hud::resample(&d.pixels_rgba, d.width, d.height, to[0], to[1]),
            texel_scale: scale as f32,
        }));
    }
    Ok(Some(Texture {
        size: [d.width, d.height],
        rgba: d.pixels_rgba,
        texel_scale: scale as f32,
    }))
}
pub fn load(
    source: &ProbeSource,
    index: &str,
    ordinal: usize,
    name_hash: [u8; 16],
) -> Result<Menu2ld, Box<dyn std::error::Error>> {
    load_layout(source, index, ordinal, name_hash, 0)
}

/// `load` for the `nth` LAYD of a 2LD that holds several (save.2ld has one
/// for the save point menu and one for the load list).
pub fn load_layout(
    source: &ProbeSource,
    index: &str,
    ordinal: usize,
    name_hash: [u8; 16],
    nth: usize,
) -> Result<Menu2ld, Box<dyn std::error::Error>> {
    let mut checked = source.open_index(index)?;
    let entry = checked
        .inventory
        .entries
        .get(ordinal)
        .filter(|e| e.name_hash == name_hash)
        .ok_or("2LD archive entry mismatch")?;
    let archive = original_payload::read_original(&mut checked.reader, entry)?.bytes;
    let hd = replacement_payload::read_all_replacements(&mut checked.reader, entry)?;
    checked.verify_unchanged()?;
    build(&archive, &hd, nth)
}

/// `load` for a 2LD held in a BAR's entry named `entry` (e.g.
/// `gumimenu/us/gumimenu.bar` `0000`, "gummi_menu_lay"); the BAR carries the
/// pictures.
pub fn load_entry_layout(
    source: &ProbeSource,
    index: &str,
    ordinal: usize,
    name_hash: [u8; 16],
    entry: [u8; 4],
) -> Result<Menu2ld, Box<dyn std::error::Error>> {
    let mut checked = source.open_index(index)?;
    let e = checked
        .inventory
        .entries
        .get(ordinal)
        .filter(|e| e.name_hash == name_hash)
        .ok_or("BAR archive entry mismatch")?;
    let outer = original_payload::read_original(&mut checked.reader, e)?.bytes;
    let hd = replacement_payload::read_all_replacements(&mut checked.reader, e)?;
    checked.verify_unchanged()?;
    let table = bar::read_bar(&outer)?;
    let inner = table
        .entries
        .iter()
        .find(|t| t.name_bytes == entry)
        .and_then(|t| outer.get(t.offset as usize..t.offset as usize + t.size as usize))
        .ok_or("BAR entry absent")?;
    build(inner, &hd, 0)
}

/// The BAR type of the 2LD an object's archive holds as one entry.
pub const OBJECT_2LD: u16 = 46;

/// `load` for the 2LD an object's archive (`obj/<model>.a.us`) holds as one
/// entry of type 46 (Peter Pan's, FUN_1403a6420). [I] The file's remastered
/// pictures are numbered `-<N>` through every image of the file in order;
/// the 2LD's are taken as the last of them, and an image without one of
/// its size is drawn from its original 8-bit IMGD.
pub fn load_object_layout(
    source: &ProbeSource,
    index: &str,
    ordinal: usize,
    name_hash: [u8; 16],
) -> Result<Menu2ld, Box<dyn std::error::Error>> {
    let mut checked = source.open_index(index)?;
    let e = checked
        .inventory
        .entries
        .get(ordinal)
        .filter(|e| e.name_hash == name_hash)
        .ok_or("object archive entry mismatch")?;
    let outer = original_payload::read_original(&mut checked.reader, e)?.bytes;
    let hd = replacement_payload::read_all_replacements(&mut checked.reader, e)?;
    checked.verify_unchanged()?;
    let table = bar::read_bar(&outer)?;
    let inner = table
        .entries
        .iter()
        .find(|t| t.entry_type == OBJECT_2LD)
        .and_then(|t| outer.get(t.offset as usize..t.offset as usize + t.size as usize))
        .ok_or("the object archive holds no 2LD")?;
    let inner_table = bar::read_bar(inner)?;
    let slice = |kind: u16| -> Result<&[u8], Box<dyn std::error::Error>> {
        let e = inner_table
            .entries
            .iter()
            .find(|e| e.entry_type == kind)
            .ok_or("2LD entry absent")?;
        inner
            .get(e.offset as usize..e.offset as usize + e.size as usize)
            .ok_or_else(|| "2LD entry exceeds archive".into())
    };
    let layout = menu_layout::read_layd(slice(LAYD)?)?;
    let imgds = menu_layout::read_imgz(slice(IMGZ)?)?;
    let image_sizes = imgds
        .iter()
        .copied()
        .map(|imgd| {
            image_structure::read_imgd_header(imgd).map(|h| [h.width as u32, h.height as u32])
        })
        .collect::<Result<Vec<_>, _>>()?;
    let mut numbered: Vec<(usize, &replacement_payload::ReplacementSample)> = hd
        .iter()
        .filter_map(|r| {
            let name = &r.metadata.name_bytes;
            let end = name.iter().position(|&b| b == 0).unwrap_or(32);
            let text = std::str::from_utf8(&name[..end]).ok()?;
            let stem = text
                .strip_suffix(".dds")
                .or_else(|| text.strip_suffix(".png"))?;
            Some((stem.strip_prefix('-')?.parse().ok()?, r))
        })
        .collect();
    numbered.sort_by_key(|n| n.0);
    let tail = numbered.len().saturating_sub(imgds.len());
    let mut replacements = Vec::new();
    for (k, (imgd, size)) in imgds.iter().zip(&image_sizes).enumerate() {
        let remastered = numbered
            .get(tail + k)
            .and_then(|(_, r)| {
                hd_image::decode_hd_image(
                    &r.bytes,
                    r.metadata.declared_decompressed_length as usize,
                )
                .ok()
            })
            .filter(|d| {
                let scale = d.width.checked_div(size[0]).unwrap_or(0);
                scale > 0 && [d.width, d.height] == [size[0] * scale, size[1] * scale]
            });
        replacements.push(Some(match remastered {
            Some(d) => Texture {
                texel_scale: (d.width / size[0]) as f32,
                size: [d.width, d.height],
                rgba: d.pixels_rgba,
            },
            None => {
                let d = image_structure::decode_imgd_indexed8_linear(imgd)?;
                Texture {
                    size: [d.header.width as u32, d.header.height as u32],
                    rgba: d.pixels_rgba,
                    texel_scale: 1.,
                }
            }
        }));
    }
    Ok(Menu2ld {
        layout,
        image_sizes,
        replacements,
    })
}

/// `load`, where an image without an HD replacement is drawn from its
/// original 8-bit IMGD (the Theater's chapter pictures, the ending's).
pub fn load_with_originals(
    source: &ProbeSource,
    index: &str,
    ordinal: usize,
    name_hash: [u8; 16],
) -> Result<Menu2ld, Box<dyn std::error::Error>> {
    let mut checked = source.open_index(index)?;
    let e = checked
        .inventory
        .entries
        .get(ordinal)
        .filter(|e| e.name_hash == name_hash)
        .ok_or("2LD archive entry mismatch")?;
    let archive = original_payload::read_original(&mut checked.reader, e)?.bytes;
    let hd = replacement_payload::read_all_replacements(&mut checked.reader, e)?;
    checked.verify_unchanged()?;
    build_with(&archive, &hd, 0, true)
}

fn build(
    archive: &[u8],
    hd: &[replacement_payload::ReplacementSample],
    nth: usize,
) -> Result<Menu2ld, Box<dyn std::error::Error>> {
    build_with(archive, hd, nth, false)
}

fn build_with(
    archive: &[u8],
    hd: &[replacement_payload::ReplacementSample],
    nth: usize,
    originals: bool,
) -> Result<Menu2ld, Box<dyn std::error::Error>> {
    let table = bar::read_bar(archive)?;
    let slice = |kind: u16| -> Result<&[u8], Box<dyn std::error::Error>> {
        let e = table
            .entries
            .iter()
            .filter(|e| e.entry_type == kind)
            .nth(if kind == LAYD { nth } else { 0 })
            .ok_or("2LD entry absent")?;
        archive
            .get(e.offset as usize..e.offset as usize + e.size as usize)
            .ok_or_else(|| "2LD entry exceeds archive".into())
    };
    let layout = menu_layout::read_layd(slice(LAYD)?)?;
    let imgds = menu_layout::read_imgz(slice(IMGZ)?)?;
    let image_sizes = imgds
        .iter()
        .copied()
        .map(|imgd| {
            image_structure::read_imgd_header(imgd).map(|h| [h.width as u32, h.height as u32])
        })
        .collect::<Result<Vec<_>, _>>()?;
    let mut replacements: Vec<Option<Texture>> = Vec::new();
    // A language-less 2LD (menu/eventviewer.2ld) names its shared pictures
    // `-<N>.png` and keeps one copy per language of the rest: the US copy
    // wins, the other languages are skipped.
    let mut us = Vec::new();
    for r in hd {
        let name = &r.metadata.name_bytes;
        let end = name.iter().position(|&b| b == 0).unwrap_or(32);
        let text = std::str::from_utf8(&name[..end]).unwrap_or("");
        let n = match replacement_number(name) {
            Some(n) => n,
            None if originals => match text
                .strip_prefix('-')
                .and_then(|t| t.strip_suffix(".png"))
                .and_then(|t| t.parse().ok())
            {
                Some(n) => n,
                None => continue,
            },
            None => continue,
        };
        if originals
            && ["FR_", "GR_", "IT_", "SP_"]
                .iter()
                .any(|l| text.starts_with(l))
        {
            continue;
        }
        if originals && us.contains(&n) && !text.starts_with("US_") {
            continue;
        }
        if text.starts_with("US_") {
            us.push(n);
        }
        // (A picture that does not decode leaves its image to its own
        // pixels, below.)
        let Ok(decoded) =
            hd_image::decode_hd_image(&r.bytes, r.metadata.declared_decompressed_length as usize)
        else {
            continue;
        };
        if replacements.len() <= n {
            replacements.resize_with(n + 1, || None);
        }
        replacements[n] = Some(Texture {
            size: [decoded.width, decoded.height],
            rgba: decoded.pixels_rgba,
            texel_scale: 1.,
        });
    }
    if originals {
        if replacements.len() < image_sizes.len() {
            replacements.resize_with(image_sizes.len(), || None);
        }
        for (k, imgd) in imgds.iter().enumerate() {
            if replacements[k].is_none()
                && let Ok(d) = image_structure::decode_imgd_indexed8_linear(imgd)
            {
                replacements[k] = Some(Texture {
                    size: [d.header.width as u32, d.header.height as u32],
                    rgba: d.pixels_rgba,
                    texel_scale: 1.,
                });
            }
        }
    }
    // An image with no HD picture kept for it (a mod's menu made for the
    // PS2 game) draws from its own pixels, as the PC game draws one.
    if !originals {
        if replacements.len() < image_sizes.len() {
            replacements.resize_with(image_sizes.len(), || None);
        }
        for (k, imgd) in imgds.iter().enumerate() {
            if replacements[k].is_none()
                && let Ok((width, height, rgba)) = data::imgd_write::rgba(imgd)
            {
                replacements[k] = Some(Texture {
                    size: [width, height],
                    rgba,
                    texel_scale: 1.,
                });
            }
        }
    }
    for (k, size) in image_sizes.iter().enumerate() {
        if originals && replacements.get(k).is_none_or(Option::is_none) {
            continue;
        }
        let t = replacements
            .get_mut(k)
            .and_then(Option::as_mut)
            .ok_or("2LD image without HD replacement")?;
        let scale = t.size[0] / size[0];
        if scale == 0 || t.size != [size[0] * scale, size[1] * scale] {
            if originals && size[0] > 0 {
                // A picture drawn whole (the Theater's chapter pictures):
                // its scale from the width alone.
                t.texel_scale = t.size[0] as f32 / size[0] as f32;
                continue;
            }
            if size[0] == 0 || size[1] == 0 {
                return Err("2LD image has no size".into());
            }
            // (A mod's picture of another size, as above.)
            let scale = ((t.size[0] as f32 / size[0] as f32).round() as u32).clamp(1, 16);
            let to = [size[0] * scale, size[1] * scale];
            t.rgba = crate::hud::resample(&t.rgba, t.size[0], t.size[1], to[0], to[1]);
            t.size = to;
            t.texel_scale = scale as f32;
            continue;
        }
        t.texel_scale = scale as f32;
    }
    Ok(Menu2ld {
        layout,
        image_sizes,
        replacements,
    })
}

/// One run of quads on one image (FUN_1401948c0 binds an image per prop).
#[derive(Clone, Debug, PartialEq)]
pub struct Batch {
    pub image: usize,
    pub quads: Vec<sprite_sequence::Quad>,
}

/// A layout task's draw (FUN_1401948c0): each shown prop's sequence frame at
/// the prop position plus `offset`, in layout units.
pub fn draw(menu: &Menu2ld, task: &menu_layout::LayoutTask, offset: [i32; 2]) -> Vec<Batch> {
    if task.dead {
        return Vec::new();
    }
    let l = &menu.layout;
    task.player
        .visible(l, offset)
        .map(|(prop, player, origin)| Batch {
            image: prop.texture,
            quads: l.sequences[prop.sequence].quads(player, origin, &Modifiers::default()),
        })
        .collect()
}

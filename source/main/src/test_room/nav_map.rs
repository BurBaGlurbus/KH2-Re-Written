//! The navigation map's files (dk::Radar, `visual::radar`): `radar.tm2`
//! (FUN_1403a17f0) and the area map's radar pictures, the map BAR's type
//! 0x0a entries in order (FUN_140161390: the map's picture table at +0xb0,
//! indexed by the area script's op 0x0e [I: the table holds the type 0x0a
//! entries in BAR order]). Each draws from its remaster image: the
//! replacement whose original asset offset (BAR member flag 0x2000_0000)
//! lies in the entry.
//!
//! The pieces' texture coordinates are 1/16 texels of the original picture,
//! so each texture's scale is (remaster width / original width) / 16.
use data::{bar, hd_image, path_lookup::Library, probe_source::ProbeSource};
use visual::menu_screen::Texture;
use visual::radar::{Picture, UV_UNIT};

/// Op 0x0e's "no radar".
pub const NONE: u32 = 99;
const PICTURE_TYPE: u16 = 0x0a;

/// One loaded radar: its picture and the frame's.
pub struct Loaded {
    pub picture: Picture,
    pub texture: Texture,
    pub frame: Texture,
}

/// The remaster image made from bytes `from..from + size` of the asset.
fn remaster(
    replacements: &[data::replacement_payload::ReplacementSample],
    from: usize,
    size: usize,
) -> Option<(u32, u32, Vec<u8>)> {
    let r = replacements.iter().find(|r| {
        let at = (r.metadata.original_asset_offset as u32 & 0x0fff_ffff) as usize;
        (from..from + size).contains(&at)
    })?;
    let d = hd_image::decode_hd_image(&r.bytes, r.metadata.declared_decompressed_length as usize)
        .ok()?;
    Some((d.width, d.height, d.pixels_rgba))
}

/// `radar.tm2`: its remaster image, else the original (alpha 0..0x80
/// doubled).
fn frame(library: &mut Library) -> Option<Texture> {
    let bytes = library.read("radar.tm2").ok()?;
    let picture = data::tim2::read(&bytes, 0).ok()?;
    let replacements = library.read_replacements("radar.tm2").unwrap_or_default();
    if let Some((w, h, rgba)) =
        remaster(&replacements, 0, usize::MAX >> 1).filter(|(w, _, _)| *w >= picture.width)
    {
        return Some(Texture {
            rgba,
            size: [w, h],
            texel_scale: w as f32 / picture.width as f32 / UV_UNIT,
        });
    }
    let mut rgba = picture.rgba;
    for a in rgba.iter_mut().skip(3).step_by(4) {
        *a = (*a as u16 * 2).min(255) as u8;
    }
    Some(Texture {
        rgba,
        size: [picture.width, picture.height],
        texel_scale: 1. / UV_UNIT,
    })
}

/// The radar of `map/<code><area>.map` picture `index`, or None (no
/// picture, or index 99).
pub fn load(source: &ProbeSource, code: &str, area: u8, index: u32) -> Option<Loaded> {
    if index == NONE {
        return None;
    }
    let mut library = Library::open(source).ok()?;
    let name = format!("map/{code}{area:02}.map");
    let map = library.read(&name).ok()?;
    let table = bar::read_bar(&map).ok()?;
    let entry = table
        .entries
        .iter()
        .filter(|e| e.entry_type == PICTURE_TYPE)
        .nth(index as usize)?;
    let (from, size) = (entry.offset as usize, entry.size as usize);
    let picture = Picture::read(map.get(from..from + size)?).ok()?;
    let replacements = library.read_map_replacements(&name).unwrap_or_default();
    let texture = match remaster(&replacements, from, size) {
        Some((w, h, rgba)) => Texture {
            texel_scale: w as f32 / picture.size[0] as f32 / UV_UNIT,
            rgba,
            size: [w, h],
        },
        None => Texture {
            rgba: picture.rgba.clone(),
            size: picture.size,
            texel_scale: 1. / UV_UNIT,
        },
    };
    Some(Loaded {
        picture,
        texture,
        frame: frame(&mut library)?,
    })
}

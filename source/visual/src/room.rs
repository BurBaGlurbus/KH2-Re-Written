//! Source-bound room loading shared by the room preview and test room.
use bevy::mesh::Indices;
use bevy::{
    asset::RenderAssetUsages,
    image::{ImageAddressMode, ImageFilterMode, ImageSampler, ImageSamplerDescriptor},
    mesh::VertexAttributeValues,
    prelude::*,
    render::render_resource::{Extent3d, PrimitiveTopology, TextureDimension, TextureFormat},
};
use data::{
    bar,
    model_texture_pixels::{self, DecodedTexture},
    original_payload,
    probe_source::ProbeSource,
    replacement_payload::ReplacementSample,
    room_collision,
    room_geometry::{self, RoomModel},
};
use std::{fs::File, io::Read, path::Path};

pub struct Room {
    /// BAR entry name: MAP, SK0 or SK1.
    pub name: [u8; 3],
    pub model: RoomModel,
    pub textures: Vec<DecodedTexture>,
    /// Per texture (same order), its HD remaster image of the environment's
    /// region when exactly one replacement matches it (the PC draws that one).
    pub hd: Vec<Option<DecodedTexture>>,
    /// Per texture (same order), the HD image's smaller mip levels after
    /// its full-size one (`hd`'s pixels), each half the last down to 1 x 1:
    /// the DDS file's own chain, or box-filtered from the full level when
    /// the file's chain is not one this reader decodes. Empty without HD.
    pub hd_mips: Vec<Vec<Vec<u8>>>,
    /// Per texture (same order), the HD image kept as its file's BC3
    /// blocks for the opt-in compressed upload
    /// (`texture_limit::compressed_maps`); `hd` is then None for it. All
    /// None by default.
    pub hd_bc3: Vec<Option<Bc3Image>>,
    /// Per chunk, the background group bit of its DOCT group (FUN_140186380
    /// entry byte +1), or `NO_GROUP` for models without a DOCT (sky).
    pub chunk_bits: Vec<u8>,
    /// Texture region per environment ordinal (CLAMP register, §4.6).
    pub regions: std::collections::HashMap<usize, EnvRegion>,
    /// UV-scroll records of the texture footer: (index, u speed, v speed)
    /// in counts per tick (draw-01 §7).
    pub uv_scroll: Vec<(u32, f32, f32)>,
    /// TEXA texture animations of the bank (draw-02 section 1).
    pub texa: Vec<Texa>,
    /// Per texture (same order), its picture already on the GPU, put there
    /// ahead of the door by the area read-ahead (`upload_ahead`); None for
    /// one the room's spawn uploads. Empty for a room decoded at its door.
    pub uploaded: Vec<Option<Handle<Image>>>,
}

/// A TEXA chunk: sprites of a sheet swapped into an environment's texture
/// by a frame script (draw-02 section 1.1).
#[derive(Clone, Debug)]
pub struct Texa {
    /// Target environment ordinal.
    pub env: usize,
    /// Destination in the environment's full texture and sprite size.
    pub x: u32,
    pub y: u32,
    pub w: u32,
    pub h: u32,
    /// RGBA sprites (`w * h * 4` bytes each).
    pub sprites: Vec<Vec<u8>>,
    /// Frames from the default group: ctrl, duration min, max, sprite.
    pub frames: Vec<[u16; 4]>,
    /// Index of the group's first frame.
    pub start: usize,
}

impl Texa {
    /// Reads a TEXA payload; the sprites decode through `clut` (RGBA of
    /// the environment's palette).
    pub fn read(p: &[u8], clut: &[u8]) -> Option<Self> {
        let u16_at = |o: usize| Some(u16::from_le_bytes(p.get(o..o + 2)?.try_into().ok()?));
        let u32_at = |o: usize| Some(u32::from_le_bytes(p.get(o..o + 4)?.try_into().ok()?));
        let env = u16_at(2)? as usize;
        let stride = u16_at(4)? as usize;
        let bpp = u16_at(6)? as usize;
        let sprite_count = u16_at(0xe)? as usize;
        let (x, y) = ((u16_at(0x10)? & 0xfff) as u32, u16_at(0x12)? as u32);
        let (w, h) = (u16_at(0x14)? as u32, u16_at(0x16)? as u32);
        let group_table = u32_at(0x1c)? as usize;
        let pixel_off = u32_at(0x20)? as usize;
        let default_group = u32_at(0x24)? as usize;
        if !matches!(bpp, 4 | 8) || w == 0 || h == 0 || sprite_count == 0 || sprite_count > 64 {
            return None;
        }
        let bytes_per_sprite = h as usize * bpp * w as usize / 8;
        let mut sprites = Vec::with_capacity(sprite_count);
        for s in 0..sprite_count {
            let raw =
                p.get(pixel_off + s * bytes_per_sprite..pixel_off + (s + 1) * bytes_per_sprite)?;
            let mut rgba = Vec::with_capacity((w * h * 4) as usize);
            for i in 0..(w * h) as usize {
                let index = if bpp == 8 {
                    raw[i] as usize
                } else {
                    // Linear raster, first texel in the low nibble [I].
                    ((raw[i / 2] >> if i % 2 == 0 { 0 } else { 4 }) & 15) as usize
                };
                rgba.extend_from_slice(clut.get(index * 4..index * 4 + 4)?);
            }
            sprites.push(rgba);
        }
        let first = u32_at(group_table + default_group * 4)? as usize;
        let frame_size = 8 + 2 * stride;
        // Frames run from the group start up to the pixel data.
        let count = pixel_off.checked_sub(first)? / frame_size;
        let frames = (0..count)
            .map(|i| {
                let o = first + i * frame_size;
                Some([u16_at(o)?, u16_at(o + 2)?, u16_at(o + 4)?, u16_at(o + 6)?])
            })
            .collect::<Option<Vec<_>>>()?;
        (!frames.is_empty()).then_some(Texa {
            env,
            x,
            y,
            w,
            h,
            sprites,
            frames,
            start: 0,
        })
    }
}

/// One TEXA worker's frame state machine (FUN_1401c0310).
#[derive(Clone, Debug, Default)]
pub struct TexaPlayer {
    cur: Option<usize>,
    started: bool,
    skip: bool,
    elapsed: f32,
    dur: f32,
}

impl TexaPlayer {
    /// One 60 Hz tick; returns the sprite index to show while the current
    /// frame displays one (ctrl nibble 0).
    pub fn tick(&mut self, t: &Texa) -> Option<usize> {
        if !self.started {
            self.started = true;
            self.skip = true;
            self.elapsed = 0.;
            self.cur = Some(t.start);
            self.dur = t.frames[t.start][1] as f32;
        }
        let jump = |c: u16| ((c as i16) >> 4) as isize;
        if let Some(c) = self.cur {
            let ctrl = t.frames[c][0];
            if ctrl & 0xf == 3 {
                return None;
            }
            if ctrl & 0xf == 2 {
                self.cur = (c as isize + jump(ctrl)).try_into().ok();
            }
        }
        if self.skip {
            self.skip = false;
        } else {
            self.elapsed += 1.;
            while self.dur <= self.elapsed {
                self.elapsed -= self.dur;
                let Some(c) = self.cur else { break };
                let mut next = c + 1;
                if next >= t.frames.len() {
                    return None;
                }
                let n = t.frames[next][0];
                if n & 0xf == 2 {
                    let Ok(j) = usize::try_from(next as isize + jump(n)) else {
                        return None;
                    };
                    next = j;
                } else if n & 0xf == 3 {
                    self.cur = Some(next);
                    return None;
                }
                self.cur = Some(next);
                let f = t.frames.get(next)?;
                self.dur = f[1] as f32;
            }
        }
        let c = self.cur?;
        let f = t.frames.get(c)?;
        (f[0] & 0xf == 0).then_some(f[3] as usize)
    }
}

/// Copies sprite `s` into a cropped environment image with the exe's
/// 1-texel border rule (rows 0 and h-1 keep the static texture).
pub fn texa_upload(
    t: &Texa,
    s: usize,
    crop_origin: [u32; 2],
    width: u32,
    height: u32,
    data: &mut [u8],
) {
    let Some(sprite) = t.sprites.get(s) else {
        return;
    };
    let (dx, dy) = (
        t.x.saturating_sub(crop_origin[0]),
        t.y.saturating_sub(crop_origin[1]),
    );
    for row in 1..t.h.saturating_sub(1) {
        let y = dy + row;
        if y >= height {
            break;
        }
        let w = t.w.min(width.saturating_sub(dx)) as usize;
        let src = (row * t.w) as usize * 4;
        let dst = ((y * width + dx) as usize) * 4;
        if dst + w * 4 <= data.len() {
            data[dst..dst + w * 4].copy_from_slice(&sprite[src..src + w * 4]);
        }
    }
}

/// A texture environment's CLAMP-register region (draw-01 §4.6): the exe
/// samples a cropped copy through TexScale; WMS/WMT 0 and 3 wrap, 1 and 2
/// clamp.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EnvRegion {
    /// Cropped rectangle in texels: x, y, width, height.
    pub crop: [u32; 4],
    /// uv' = uv * scale + offset (TexScale xy, zw without scroll).
    pub scale: [f32; 2],
    pub offset: [f32; 2],
    pub wrap: [bool; 2],
    /// regionW / texW and regionH / texH for UV scrolling.
    pub scroll_ratio: [f32; 2],
}

impl EnvRegion {
    /// From the CLAMP register fields and the texture size.
    pub fn new(wms: u32, wmt: u32, [minu, maxu, minv, maxv]: [u32; 4], [w, h]: [u32; 2]) -> Self {
        let axis = |mode: u32, min: u32, max: u32, size: u32| -> (u32, u32, f32, f32, bool) {
            match mode {
                2 if max >= min && max < size => {
                    let len = max - min + 1;
                    let s = size as f32 / len as f32;
                    (min, len, s, -(min as f32 / size as f32) * s, false)
                }
                3 if min < size => {
                    let len = min + 1;
                    (0, len, size as f32 / len as f32, 0., true)
                }
                0 => (0, size, 1., 0., true),
                _ => (0, size, 1., 0., false),
            }
        };
        let (x, w2, sx, ox, wu) = axis(wms, minu, maxu, w);
        let (y, h2, sy, oy, wv) = axis(wmt, minv, maxv, h);
        Self {
            crop: [x, y, w2, h2],
            scale: [sx, sy],
            offset: [ox, oy],
            wrap: [wu, wv],
            scroll_ratio: [(minu + 1) as f32 / w as f32, (minv + 1) as f32 / h as f32],
        }
    }

    /// The cropped RGBA copy of a decoded texture.
    pub fn crop_rgba(&self, t: &DecodedTexture) -> (u32, u32, Vec<u8>) {
        let [x, y, w, h] = self.crop;
        if (x, y, w, h) == (0, 0, t.width, t.height) {
            return (t.width, t.height, t.pixels_rgba.clone());
        }
        let mut out = Vec::with_capacity((w * h * 4) as usize);
        for row in y..y + h {
            let start = ((row * t.width + x) * 4) as usize;
            out.extend_from_slice(&t.pixels_rgba[start..start + (w * 4) as usize]);
        }
        (w, h, out)
    }
}

/// Uploads with the exe's sampler: linear filtering and the region's
/// address modes. Only an image that is `animated` (its texels rewritten
/// later) keeps a copy of its pixels in main memory.
pub fn region_image(
    width: u32,
    height: u32,
    pixels: Vec<u8>,
    wrap: [bool; 2],
    animated: bool,
    images: &mut Assets<Image>,
) -> Handle<Image> {
    let handle = if animated {
        rgba_image(width, height, pixels, images)
    } else {
        static_rgba_image(width, height, pixels, images)
    };
    if let Some(mut image) = images.get_mut(&handle) {
        let mode = |w: bool| {
            if w {
                ImageAddressMode::Repeat
            } else {
                ImageAddressMode::ClampToEdge
            }
        };
        image.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
            address_mode_u: mode(wrap[0]),
            address_mode_v: mode(wrap[1]),
            mag_filter: ImageFilterMode::Linear,
            min_filter: ImageFilterMode::Linear,
            ..default()
        });
    }
    handle
}

/// A chunk with no DOCT group: always drawn.
pub const NO_GROUP: u8 = 0xff;

/// Whether a chunk with background group bit `bit` draws under `mask`
/// (draw-01 §2.4: the group is enabled iff `bit < 64 && mask >> bit & 1`).
pub fn chunk_visible(bit: u8, mask: u64) -> bool {
    bit == NO_GROUP || (bit < 64 && mask >> bit & 1 != 0)
}

/// The group bit of every DOCT entry (BAR type 5, 0x1c-byte groups at the
/// offset in header word +0x1c, size in +0x20).
fn doct_bits(doct: &[u8]) -> Option<Vec<u8>> {
    if doct.get(..4)? != b"DOCT" {
        return None;
    }
    let word = |o: usize| -> Option<usize> {
        Some(u32::from_le_bytes(doct.get(o..o + 4)?.try_into().ok()?) as usize)
    };
    let (off, bytes) = (word(0x1c)?, word(0x20)?);
    (0..bytes / 0x1c)
        .map(|i| doct.get(off + i * 0x1c + 1).copied())
        .collect()
}
pub struct LoadedRoom {
    pub rooms: Vec<Room>,
    pub frame_points: Vec<Vec3>,
    pub inspection_ground: Option<f32>,
    /// Collision display triangles in scene coordinates (pinned MapStudio
    /// GenerateVertex conversion).
    pub collision_triangles: Vec<CollisionTriangle>,
    /// Camera collision (BAR type 11, COCT layout) triangles in scene
    /// coordinates.
    pub camera_triangles: Vec<[Vec3; 3]>,
    /// The same camera collision as full COCT records (planes and surface
    /// attributes), for the executable's camera ray.
    pub camera_collisions: Vec<room_collision::RoomCollision>,
    /// The map's type-14 environment record.
    pub environment: Option<Environment>,
    /// The map's COL_ collision (type 15): the light index under a
    /// character (`actor_light`).
    pub light_floor: Option<room_collision::RoomCollision>,
    /// The map's point lights (type 27, `actor_light::read_point_lights`).
    pub point_lights: Option<Vec<u8>>,
}

/// Type-14 environment record (draw-01 §8.1, FUN_14016fa90).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Environment {
    /// Screen clear colour (+0x00).
    pub clear: [u8; 3],
    /// The light table (+0x04, 16 RGBA entries, FUN_14016f650).
    pub lights: [[u8; 4]; 16],
    /// Fog colour (+0x44) and near/far/min/max floats (+0x48..0x58).
    pub fog: crate::area_fog::FogParams,
}

impl Environment {
    pub fn read(d: &[u8]) -> Option<Self> {
        let f = |o: usize| Some(f32::from_le_bytes(d.get(o..o + 4)?.try_into().ok()?));
        let (near, far, min, mut max) = (f(0x48)?, f(0x4c)?, f(0x50)?, f(0x54)?);
        if max == 0. {
            max = 255.;
        }
        let b = d.get(..0x58)?;
        Some(Environment {
            clear: [b[0], b[1], b[2]],
            lights: std::array::from_fn(|k| {
                let o = 4 + 4 * k;
                [b[o], b[o + 1], b[o + 2], b[o + 3]]
            }),
            fog: crate::area_fog::FogParams {
                colour: [b[0x44], b[0x45], b[0x46]],
                near,
                far,
                min,
                max,
            },
        })
    }
}

pub struct CollisionTriangle {
    pub polygon: usize,
    /// Raw COCT surface flags word (public labels: bit 0 partyStand,
    /// bit 4 partyCollide).
    pub surface_flags: u32,
    pub corners: [Vec3; 3],
}

/// Pinned MapStudio CollisionModel.GenerateVertex display conversion.
fn scene_point(bits: [u32; 4]) -> Vec3 {
    let [x, y, z, _] = bits.map(f32::from_bits);
    Vec3::new(x, -y, -z)
}

pub fn load_rooms(
    source: &ProbeSource,
    selection: &Path,
) -> Result<LoadedRoom, Box<dyn std::error::Error>> {
    let mut bytes = Vec::new();
    File::open(selection)?
        .take(1048577)
        .read_to_end(&mut bytes)?;
    if bytes.len() > 1048576 {
        return Err("room selection too large".into());
    }
    let value: serde_json::Value = serde_json::from_slice(&bytes)?;
    let items = value["selections"]
        .as_array()
        .ok_or("room selection absent")?;
    if value["schema_version"] != 1
        || value["source_content_identity"] != source.content_identity()
        || items.len() != 1
    {
        return Err("one source-bound room selection required".into());
    }
    let item = &items[0];
    let mut index = source.open_index(item["index"].as_str().ok_or("room index absent")?)?;
    let ordinal = usize::try_from(item["ordinal"].as_u64().ok_or("room ordinal absent")?)?;
    let entry = index
        .inventory
        .entries
        .get(ordinal)
        .ok_or("room entry absent")?;
    if serde_json::to_value(entry.name_hash)? != item["name_hash"] {
        return Err("room identity mismatch".into());
    }
    let archive = original_payload::read_original(&mut index.reader, entry)?;
    let replacements = data::replacement_payload::read_map_replacements(&mut index.reader, entry)
        .unwrap_or_default();
    let ground = item
        .get("inspection_ground_polygon")
        .map(|p| p.as_u64().ok_or("inspection polygon ordinal invalid"))
        .transpose()?;
    let room = load_room_archive(&archive.bytes, ground, &replacements)?;
    index.verify_unchanged()?;
    Ok(room)
}

/// Decodes a map archive (`map/<world><nn>.map`): its map models with their
/// textures, the type-6 collision and the type-11 camera collision.
/// `inspection_ground` optionally names a horizontal collision polygon
/// whose height is reported for inspection framing.
pub fn load_room_archive(
    bytes: &[u8],
    inspection_ground_polygon: Option<u64>,
    replacements: &[ReplacementSample],
) -> Result<LoadedRoom, Box<dyn std::error::Error>> {
    let table = bar::read_bar(bytes)?;
    let mut rooms = Vec::new();
    let mut frame_points = Vec::new();
    let mut inspection_ground = None;
    let mut collision_triangles = Vec::new();
    for entry in table
        .entries
        .iter()
        .filter(|e| e.entry_type == 6 && e.offset > 0 && e.size > 0)
    {
        let collision = room_collision::read(
            &bytes[entry.offset as usize..entry.offset as usize + entry.size as usize],
        )?;
        frame_points.extend(collision.vertex_bits.iter().map(|&p| scene_point(p)));
        for (polygon, [a, b, c]) in collision.triangle_indices()? {
            let attribute = collision.polygons[polygon].attribute;
            let surface_flags = usize::try_from(attribute)
                .ok()
                .and_then(|i| collision.attributes.get(i))
                .copied()
                .ok_or("collision surface flags index outside table")?;
            collision_triangles.push(CollisionTriangle {
                polygon,
                surface_flags,
                corners: [a, b, c].map(|i| scene_point(collision.vertex_bits[i as usize])),
            });
        }
        if let Some(polygon) = inspection_ground_polygon {
            if inspection_ground.is_some() {
                return Err("inspection ground polygon ambiguous across collision blocks".into());
            }
            let ordinal = usize::try_from(polygon)?;
            let polygon = collision
                .polygons
                .get(ordinal)
                .ok_or("inspection ground polygon absent")?;
            let heights: Vec<_> = polygon
                .vertices
                .iter()
                .filter(|&&i| i >= 0)
                .map(|&i| -f32::from_bits(collision.vertex_bits[i as usize][1]))
                .collect();
            if heights.len() < 3 || heights.iter().any(|&y| !y.is_finite() || y != heights[0]) {
                return Err(
                    "inspection grounding requires an explicitly selected horizontal polygon"
                        .into(),
                );
            }
            inspection_ground = Some(heights[0]);
        }
    }
    let mut camera_triangles = Vec::new();
    let mut camera_collisions = Vec::new();
    for entry in table
        .entries
        .iter()
        .filter(|e| e.entry_type == 11 && e.offset > 0 && e.size > 0)
    {
        let collision = room_collision::read(
            &bytes[entry.offset as usize..entry.offset as usize + entry.size as usize],
        )?;
        for (_, corners) in collision.triangle_indices()? {
            camera_triangles.push(corners.map(|i| scene_point(collision.vertex_bits[i as usize])));
        }
        camera_collisions.push(collision);
    }
    let mut rgba_bytes = 0;
    for entry in table
        .entries
        .iter()
        .filter(|e| e.entry_type == 4 && e.offset > 0 && e.size > 0)
    {
        let payload = &bytes[entry.offset as usize..entry.offset as usize + entry.size as usize];
        if payload.get(0x90..0x94) != Some(2u32.to_le_bytes().as_slice()) {
            continue;
        }
        let model = room_geometry::read(payload)?;
        // The DOCT (the BAR's last type-5 entry) binds to the model named
        // MAP only; its entry i is rendering group i [draw-01 §2].
        // [rewrite design] A room made from a game room (Mythril Studio's
        // room maker, `creator::map`) holds a second map model, `PRT`,
        // with a draw table of its own name: each model binds to its own.
        let made = entry.name_bytes == *b"PRT\0";
        let mut chunk_bits = vec![NO_GROUP; model.chunks.len()];
        if (entry.name_bytes[..3] == *b"MAP" || made)
            && let Some(doct) = table
                .entries
                .iter()
                .rfind(|e| e.entry_type == 5 && e.size > 0 && (e.name_bytes == *b"PRT\0") == made)
                .and_then(|e| bytes.get(e.offset as usize..e.offset as usize + e.size as usize))
                .and_then(doct_bits)
            && doct.len() == model.rendering_groups.len()
        {
            for (g, chunks) in model.rendering_groups.iter().enumerate() {
                for &c in chunks {
                    if let Some(b) = chunk_bits.get_mut(c as usize) {
                        *b = doct[g];
                    }
                }
            }
        }
        let textures: Vec<_> = table
            .entries
            .iter()
            .filter(|e| {
                e.entry_type == 7 && e.name_bytes == entry.name_bytes && e.offset > 0 && e.size > 0
            })
            .collect();
        if textures.len() != 1 {
            return Err("room requires unique same-name texture block".into());
        }
        let entry = textures[0];
        let bank = &bytes[entry.offset as usize..entry.offset as usize + entry.size as usize];
        let textures = model_texture_pixels::decode_images(bank)?;
        let mut regions = std::collections::HashMap::new();
        let mut uv_scroll = Vec::new();
        let mut texa = Vec::new();
        if let Ok(layout) = data::model_texture::read_layout(bank) {
            for f in &layout.footer {
                if let Some([i, u, v]) = f.uv_scroll_words {
                    uv_scroll.push((i, f32::from_bits(u), f32::from_bits(v)));
                }
                if &f.tag == b"TEXA"
                    && let Some(payload) = bank.get(f.offset + 8..f.offset + 8 + f.length)
                    && payload.len() >= 4
                {
                    let env = u16::from_le_bytes([payload[2], payload[3]]) as usize;
                    if let Some(t) = textures.iter().find(|t| t.environment_ordinal == env)
                        && let Some(t) = Texa::read(payload, &t.clut_rgba)
                    {
                        texa.push(t);
                    }
                }
            }
            for (ordinal, env) in layout.environments.iter().enumerate() {
                let (w, h) = (1u32 << env.tex0[3], 1u32 << env.tex0[4]);
                let a = env.address;
                regions.insert(
                    ordinal,
                    EnvRegion::new(a[0], a[1], [a[2], a[3], a[4], a[5]], [w, h]),
                );
            }
        }
        let (hd, hd_mips, hd_bc3) = hd_textures(
            bank,
            entry.offset as usize,
            &textures,
            &regions,
            replacements,
        );
        rgba_bytes += textures.iter().map(|t| t.pixels_rgba.len()).sum::<usize>();
        if rgba_bytes > 128 * 1024 * 1024 {
            return Err("room textures exceed cumulative limit".into());
        }
        rooms.push(Room {
            name: [
                entry.name_bytes[0],
                entry.name_bytes[1],
                entry.name_bytes[2],
            ],
            model,
            textures,
            hd,
            hd_mips,
            hd_bc3,
            chunk_bits,
            regions,
            uv_scroll,
            texa,
            uploaded: Vec::new(),
        });
    }
    if rooms.is_empty() {
        return Err("no decoded room model".into());
    }
    if frame_points.is_empty() || frame_points.iter().any(|p| !p.is_finite()) {
        return Err("finite collision area required for scene framing".into());
    }
    Ok(LoadedRoom {
        rooms,
        frame_points,
        inspection_ground,
        collision_triangles,
        camera_triangles,
        camera_collisions,
        environment: table
            .entries
            .iter()
            .find(|e| e.entry_type == 14 && e.size >= 0x58)
            .and_then(|e| bytes.get(e.offset as usize..e.offset as usize + e.size as usize))
            .and_then(Environment::read),
        light_floor: table
            .entries
            .iter()
            .find(|e| e.entry_type == 15 && e.size > 0)
            .and_then(|e| bytes.get(e.offset as usize..e.offset as usize + e.size as usize))
            .and_then(|b| room_collision::read(b).ok()),
        point_lights: table
            .entries
            .iter()
            .find(|e| e.entry_type == 27 && e.size >= 8)
            .and_then(|e| bytes.get(e.offset as usize..e.offset as usize + e.size as usize))
            .map(<[u8]>::to_vec),
    })
}

/// Each environment's HD remaster image: the replacement that alone matches
/// its base texture (`model_texture_routing`, the rule the model textures
/// use). A map's image holds only the environment's region, already cropped,
/// at the original size or a whole multiple of it (true colour where the
/// original is indexed), with its smaller mip levels. The images decode on
/// several threads.
fn hd_textures(
    bank: &[u8],
    bank_offset: usize,
    textures: &[DecodedTexture],
    regions: &std::collections::HashMap<usize, EnvRegion>,
    replacements: &[ReplacementSample],
) -> HdTextures {
    let none = || {
        (
            textures.iter().map(|_| None).collect::<Vec<_>>(),
            textures.iter().map(|_| Vec::new()).collect(),
            textures.iter().map(|_| None).collect(),
        )
    };
    // The replacements of this bank's bytes.
    let inside: Vec<&ReplacementSample> = replacements
        .iter()
        .filter(|r| {
            let at = (r.metadata.original_asset_offset & 0x1fff_ffff) as usize;
            (bank_offset..bank_offset + bank.len()).contains(&at)
        })
        .collect();
    if inside.is_empty() {
        return none();
    }
    let metadata: Vec<_> = inside.iter().map(|r| r.metadata.clone()).collect();
    let Ok(links) = data::model_texture_routing::read_links(bank, bank_offset, &metadata) else {
        return none();
    };
    let chosen: Vec<Option<&ReplacementSample>> = textures
        .iter()
        .map(|t| {
            let target = links.ordered_targets.iter().find(|x| {
                matches!(x.kind, data::model_texture_routing::TargetKind::Base)
                    && x.environment_ordinal == t.environment_ordinal
            })?;
            if target.matching_replacement_ordinals.len() != 1
                || links
                    .duplicate_candidate_offsets
                    .contains(&target.candidate_original_asset_offset)
            {
                return None;
            }
            let ordinal = target.matching_replacement_ordinals[0];
            inside
                .iter()
                .copied()
                .find(|r| r.metadata.ordinal == ordinal)
        })
        .collect();
    let compressed = crate::texture_limit::compressed_maps();
    let decoded = crate::par::map_indexed(textures.len(), |i| {
        let t = &textures[i];
        let Some(r) = chosen[i] else {
            return Ok::<_, ()>(None);
        };
        // The image is the environment's region (its CLAMP crop), at the
        // original size or a whole multiple of it.
        let [.., cw, ch] = regions
            .get(&t.environment_ordinal)
            .map_or([0, 0, t.width, t.height], |r| r.crop);
        let whole = |width: u32, height: u32| {
            let k = width / cw.max(1);
            k >= 1 && width == cw * k && height == ch * k
        };
        // Opt-in: the file's BC3 blocks as they are, decoded by the GPU.
        if compressed && let Some(blocks) = bc3_blocks(r) {
            return Ok(whole(blocks.width, blocks.height).then_some(HdImage::Blocks(blocks)));
        }
        let Some((width, height, mut levels)) = mip_levels(r) else {
            return Ok(None);
        };
        let pixels_rgba = levels.remove(0);
        Ok(whole(width, height).then(|| {
            let texture = DecodedTexture {
                environment_ordinal: t.environment_ordinal,
                width,
                height,
                indexed_bits_per_pixel: 0,
                upload_psm: 0,
                packed_indices: Vec::new(),
                clut_rgba: Vec::new(),
                pixels_rgba,
            };
            HdImage::Pixels(texture, levels)
        }))
    });
    match decoded {
        Ok(images) => {
            let (mut hd, mut mips, mut blocks) = (Vec::new(), Vec::new(), Vec::new());
            for d in images {
                let (t, m, b) = match d {
                    Some(HdImage::Pixels(t, m)) => (Some(t), m, None),
                    Some(HdImage::Blocks(b)) => (None, Vec::new(), Some(b)),
                    None => (None, Vec::new(), None),
                };
                hd.push(t);
                mips.push(m);
                blocks.push(b);
            }
            (hd, mips, blocks)
        }
        Err(()) => none(),
    }
}

/// Per texture: the decoded HD image, its smaller levels, and the image
/// kept as BC3 blocks (`Room::hd`, `hd_mips`, `hd_bc3`).
type HdTextures = (
    Vec<Option<DecodedTexture>>,
    Vec<Vec<Vec<u8>>>,
    Vec<Option<Bc3Image>>,
);

/// One environment's HD image as `hd_textures` hands it on.
enum HdImage {
    /// Decoded here: the full-size image and its smaller levels.
    Pixels(DecodedTexture, Vec<Vec<u8>>),
    /// Kept as the file's BC3 blocks (`compressed_maps`).
    Blocks(Bc3Image),
}

/// A map HD image kept as its DDS file (a whole DXT5 / BC3 chain), for the
/// opt-in compressed upload (`bc3_region_image`).
/// [rewrite design: the GPU's BC3 decoder can round texels differently from
/// `data::hd_image`'s CPU decode, so this is off unless asked for]
pub struct Bc3Image {
    pub width: u32,
    pub height: u32,
    /// Mip levels, full size first, down to 1 x 1.
    pub levels: u32,
    /// The replacement's bytes as read and its declared length.
    pub file: Vec<u8>,
    pub declared_length: usize,
    /// Where the blocks of every level lie in `file`: each level in turn,
    /// 16 bytes a 4 x 4 block (a level under 4 a side is one block).
    pub blocks: std::ops::Range<usize>,
}

/// `r` kept as it is when it is a whole BC3 chain a GPU takes as it is: a
/// full size of whole 4 x 4 blocks with smaller levels. Anything else
/// (plain-pixel files, single levels, odd sizes) is decoded as before.
/// Whether this device takes it is decided when it is uploaded, so a load
/// gives the same result whenever the device appears.
fn bc3_blocks(r: &ReplacementSample) -> Option<Bc3Image> {
    let length = r.metadata.declared_decompressed_length as usize;
    let layout = data::hd_image::read_bc3_mip_layout(&r.bytes, length).ok()?;
    let (first, last) = (layout.levels.first()?, layout.levels.last()?);
    if layout.levels.len() < 2 || !first.width.is_multiple_of(4) || !first.height.is_multiple_of(4)
    {
        return None;
    }
    Some(Bc3Image {
        width: first.width,
        height: first.height,
        levels: layout.levels.len() as u32,
        file: r.bytes.clone(),
        declared_length: length,
        blocks: first.encoded_offset..last.encoded_offset + last.encoded_length,
    })
}

/// Every mip level of a replacement, full size first. The installed map
/// images are DDS files with their whole chain (DXT5, or plain pixels in a
/// few); the PC samples that chain (`map_sampler`). A chain this reader
/// does not decode (the plain-pixel files) gets box-filtered levels from
/// the full-size one [rewrite approximation of the file's own levels].
fn mip_levels(r: &ReplacementSample) -> Option<(u32, u32, Vec<Vec<u8>>)> {
    let length = r.metadata.declared_decompressed_length as usize;
    if let Ok(chain) = data::hd_image::decode_bc3_mip_chain(&r.bytes, length) {
        let level = chain.layout.levels.first()?;
        return Some((level.width, level.height, chain.levels_rgba));
    }
    let d = data::hd_image::decode_hd_image(&r.bytes, length).ok()?;
    let levels = box_mips(d.width, d.height, d.pixels_rgba);
    Some((d.width, d.height, levels))
}

/// `pixels` (RGBA8, `width` x `height`) and each level below it down to
/// 1 x 1, every texel the mean of the 2 x 2 above it (a side already 1
/// stays 1).
pub fn box_mips(width: u32, height: u32, pixels: Vec<u8>) -> Vec<Vec<u8>> {
    let (mut w, mut h) = (width as usize, height as usize);
    let mut levels = vec![pixels];
    while w > 1 || h > 1 {
        let (nw, nh) = ((w / 2).max(1), (h / 2).max(1));
        let above = levels.last().expect("a level");
        let mut out = vec![0u8; nw * nh * 4];
        for y in 0..nh {
            for x in 0..nw {
                let xs = [2 * x, (2 * x + 1).min(w - 1)];
                let ys = [2 * y, (2 * y + 1).min(h - 1)];
                for c in 0..4 {
                    let sum: u32 = ys
                        .iter()
                        .flat_map(|&sy| xs.iter().map(move |&sx| (sy * w + sx) * 4 + c))
                        .map(|i| u32::from(above[i]))
                        .sum();
                    out[(y * nw + x) * 4 + c] = ((sum + 2) / 4) as u8;
                }
            }
        }
        levels.push(out);
        (w, h) = (nw, nh);
    }
    levels
}

/// The exe's map sampler: program 13 (the map's, draw-01 §4.5) has flag
/// word bit 1 clear, which picks the anisotropic one of its two samplers
/// (FUN_1401121d0: index `(u * 2 | v) * 2 | !flags >> 1 & 1`), made in
/// FUN_140124060 as D3D12 filter 0x55 ANISOTROPIC, MaxAnisotropy 4, LOD
/// 0..FLT_MAX, bias 0, address WRAP or CLAMP by the region.
pub fn map_sampler(wrap: [bool; 2]) -> ImageSampler {
    let mode = |w: bool| {
        if w {
            ImageAddressMode::Repeat
        } else {
            ImageAddressMode::ClampToEdge
        }
    };
    let mut sampler = ImageSamplerDescriptor {
        address_mode_u: mode(wrap[0]),
        address_mode_v: mode(wrap[1]),
        ..default()
    };
    sampler.set_anisotropic_filter(4);
    ImageSampler::Descriptor(sampler)
}

/// The sampler of a rewrite map's picture drawn texel by texel
/// (`data::map_write::SHARP`): the nearest texel, repeated or clamped as
/// the map's own sampler does.
/// [rewrite design: the original smooths every map picture]
pub fn sharp_sampler(wrap: [bool; 2]) -> ImageSampler {
    let mode = |w: bool| {
        if w {
            ImageAddressMode::Repeat
        } else {
            ImageAddressMode::ClampToEdge
        }
    };
    ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: mode(wrap[0]),
        address_mode_v: mode(wrap[1]),
        ..ImageSamplerDescriptor::nearest()
    })
}

/// A map HD image with its mip levels (`levels`, full size first, as
/// `mip_levels` gives them) on the exe's map sampler. The pixels live only
/// on the GPU. An image longer than the device takes goes through
/// `static_rgba_image` (halved to fit, one level).
///
/// The levels are borrowed and copied once, straight into the one packed
/// chain the upload takes (full size first, then each smaller level, the
/// same bytes as before), so a caller that keeps its own pixels does not
/// clone them into owned levels first.
pub fn mipped_region_image(
    width: u32,
    height: u32,
    levels: &[&[u8]],
    wrap: [bool; 2],
    images: &mut Assets<Image>,
) -> Handle<Image> {
    let side = crate::texture_limit::max_side();
    if width > side || height > side || levels.len() < 2 {
        return region_image(width, height, levels[0].to_vec(), wrap, false, images);
    }
    let count = levels.len() as u32;
    let mut chain = Vec::with_capacity(levels.iter().map(|l| l.len()).sum());
    for level in levels {
        chain.extend_from_slice(level);
    }
    let mut image = Image::new_uninit(
        Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD,
    );
    image.texture_descriptor.mip_level_count = count;
    image.data = Some(chain);
    image.sampler = map_sampler(wrap);
    images.add(image)
}

/// `mipped_region_image` for a map image kept as BC3 blocks
/// (`compressed_maps`): the GPU decodes the blocks, on the same map
/// sampler, and they live only on the GPU. A device without BC texture
/// compression, or one the image is too large for, gets the CPU decode and
/// `mipped_region_image` as with the setting off.
pub fn bc3_region_image(
    image: &Bc3Image,
    wrap: [bool; 2],
    images: &mut Assets<Image>,
) -> Handle<Image> {
    let side = crate::texture_limit::max_side();
    if (!crate::texture_limit::device_bc() || image.width > side || image.height > side)
        && let Ok(chain) = data::hd_image::decode_bc3_mip_chain(&image.file, image.declared_length)
    {
        let levels: Vec<&[u8]> = chain.levels_rgba.iter().map(Vec::as_slice).collect();
        return mipped_region_image(image.width, image.height, &levels, wrap, images);
    }
    let mut out = Image::new_uninit(
        Extent3d {
            width: image.width,
            height: image.height,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        TextureFormat::Bc3RgbaUnormSrgb,
        RenderAssetUsages::RENDER_WORLD,
    );
    out.texture_descriptor.mip_level_count = image.levels;
    out.data = Some(image.file[image.blocks.clone()].to_vec());
    out.sampler = map_sampler(wrap);
    images.add(out)
}

/// Bits of a chunk's descriptor (header word 1's high half) that only a
/// rewrite map sets, for pictures drawn texel by texel or chunks drawn from
/// one side; their pictures are left to the spawn.
const MADE_MAP_FLAGS: u16 = 0xc000;

/// [rewrite design, T1360] Puts picture `i` of `part` on the GPU as the
/// room's spawn would (its HD image with its mip chain, else the cropped
/// region, both on the same sampler), for a room read ahead of its door, so
/// the door does not upload it. Returns the handle and the bytes uploaded;
/// None for a picture the spawn makes itself: a TEXA-animated one (its
/// texels change), an opt-in BC3 one and a rewrite map's flagged one.
pub fn upload_ahead(
    part: &Room,
    i: usize,
    images: &mut Assets<Image>,
) -> Option<(Handle<Image>, u64)> {
    let t = part.textures.get(i)?;
    let env = t.environment_ordinal;
    let made = part.model.chunks.iter().any(|c| {
        c.texture_index == env as i16 && (c.header_words[1] >> 16) as u16 & MADE_MAP_FLAGS != 0
    });
    if made
        || part.texa.iter().any(|x| x.env == env)
        || part.hd_bc3.get(i).is_some_and(Option::is_some)
    {
        return None;
    }
    let r = part.regions.get(&env).copied().unwrap_or(EnvRegion::new(
        0,
        0,
        [0; 4],
        [t.width, t.height],
    ));
    if let Some(hd) = part.hd.get(i).and_then(Option::as_ref) {
        let mut levels = vec![hd.pixels_rgba.as_slice()];
        levels.extend(part.hd_mips.get(i).into_iter().flatten().map(Vec::as_slice));
        let bytes = levels.iter().map(|l| l.len() as u64).sum();
        return Some((
            mipped_region_image(hd.width, hd.height, &levels, r.wrap, images),
            bytes,
        ));
    }
    let (w, h, px) = r.crop_rgba(t);
    let bytes = px.len() as u64;
    Some((region_image(w, h, px, r.wrap, false, images), bytes))
}

pub fn upload(texture: &DecodedTexture, images: &mut Assets<Image>) -> Handle<Image> {
    rgba_image(
        texture.width,
        texture.height,
        texture.pixels_rgba.clone(),
        images,
    )
}

pub fn rgba_image(
    width: u32,
    height: u32,
    pixels: Vec<u8>,
    images: &mut Assets<Image>,
) -> Handle<Image> {
    // Longer than the device takes: halved to fit (crate::texture_limit).
    let (width, height, pixels) = crate::texture_limit::fit(width, height, pixels);
    let mut image = Image::new(
        Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        pixels,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::MAIN_WORLD | RenderAssetUsages::RENDER_WORLD,
    );
    image.sampler = ImageSampler::nearest();
    images.add(image)
}

/// An image a camera renders into. The GPU clears it; no zeroed copy of its
/// pixels stays in memory.
pub fn render_target(width: u32, height: u32, format: TextureFormat) -> Image {
    let mut image = Image::new_target_texture(width, height, format, None);
    image.data = None;
    // A resized target starts empty: a camera draws it again that frame. (A
    // copy of the old texture would need COPY_SRC, and fail without it.)
    image.copy_on_resize = false;
    image
}

/// `rgba_image` for a texture that never changes after upload: the pixels
/// live only on the GPU (no copy kept in the main world).
/// `static_rgba_image`'s sampler, for UVs past the image's edge.
pub fn repeating_nearest() -> ImageSampler {
    ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: ImageAddressMode::Repeat,
        address_mode_v: ImageAddressMode::Repeat,
        ..ImageSamplerDescriptor::nearest()
    })
}

pub fn static_rgba_image(
    width: u32,
    height: u32,
    pixels: Vec<u8>,
    images: &mut Assets<Image>,
) -> Handle<Image> {
    let (width, height, pixels) = crate::texture_limit::fit(width, height, pixels);
    let mut image = Image::new(
        Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        pixels,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD,
    );
    image.sampler = ImageSampler::nearest();
    images.add(image)
}

pub fn mesh(positions: Vec<[f32; 3]>, uvs: Vec<[f32; 2]>, colors: Vec<[f32; 4]>) -> Mesh {
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::MAIN_WORLD | RenderAssetUsages::RENDER_WORLD,
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uvs)
    .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colors)
}

/// `mesh` for triangles that never change after upload (a map's chunks):
/// the vertices live only on the GPU. Its bounds are taken in the frame it
/// is added, before the main world lets go of it.
pub fn static_mesh(positions: Vec<[f32; 3]>, uvs: Vec<[f32; 2]>, colors: Vec<[f32; 4]>) -> Mesh {
    let mut mesh = mesh(positions, uvs, colors);
    mesh.asset_usage = RenderAssetUsages::RENDER_WORLD;
    mesh
}

/// A model part's triangles, where `corners` names each corner's model vertex:
/// a corner sharing its vertex, UV and colour with an earlier one shares its
/// mesh vertex, in the same triangle order. `set_positions` takes this mesh's
/// positions corner by corner, as it does a plain one's.
pub fn part_mesh(
    corners: &[u32],
    positions: Vec<[f32; 3]>,
    uvs: Vec<[f32; 2]>,
    colors: Vec<[f32; 4]>,
) -> Mesh {
    let mut known = bevy::platform::collections::HashMap::with_capacity(corners.len() / 2);
    let mut indices = Vec::with_capacity(corners.len());
    let (mut p, mut u, mut c) = (Vec::new(), Vec::new(), Vec::new());
    for (corner, &vertex) in corners.iter().enumerate() {
        let key = (
            vertex,
            uvs[corner].map(f32::to_bits),
            colors[corner].map(f32::to_bits),
        );
        let index = *known.entry(key).or_insert_with(|| {
            p.push(positions[corner]);
            u.push(uvs[corner]);
            c.push(colors[corner]);
            p.len() as u32 - 1
        });
        indices.push(index);
    }
    mesh(p, u, c).with_inserted_indices(Indices::U32(indices))
}

/// Coloured line segments (two vertices per segment) for debug overlays.
pub fn line_mesh(positions: Vec<[f32; 3]>, colors: Vec<[f32; 4]>) -> Mesh {
    let uvs = vec![[0., 0.]; positions.len()];
    Mesh::new(
        PrimitiveTopology::LineList,
        RenderAssetUsages::MAIN_WORLD | RenderAssetUsages::RENDER_WORLD,
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uvs)
    .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colors)
}

/// Updates an animated part without replacing its CPU vertex allocation.
/// The caller still obtains the mesh through `Assets::get_mut`, so Bevy's
/// normal asset change tracking and GPU upload path are preserved.
/// Sets a triangle list's positions, UVs and colours unless the mesh
/// already holds them (an unchanged mesh is not uploaded again).
pub fn set_triangles(
    meshes: &mut Assets<Mesh>,
    id: impl Into<AssetId<Mesh>>,
    positions: Vec<[f32; 3]>,
    uvs: Vec<[f32; 2]>,
    colors: Vec<[f32; 4]>,
) {
    let id = id.into();
    if let Some(mesh) = meshes.get(id)
        && let (
            Some(VertexAttributeValues::Float32x3(p)),
            Some(VertexAttributeValues::Float32x2(u)),
            Some(VertexAttributeValues::Float32x4(c)),
        ) = (
            mesh.attribute(Mesh::ATTRIBUTE_POSITION),
            mesh.attribute(Mesh::ATTRIBUTE_UV_0),
            mesh.attribute(Mesh::ATTRIBUTE_COLOR),
        )
        && *p == positions
        && *u == uvs
        && *c == colors
    {
        return;
    }
    if let Some(mut mesh) = meshes.get_mut(id) {
        mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
        mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, uvs);
        mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, colors);
    }
}

/// Sets a mesh's positions unless it already holds them: an unchanged
/// mesh is not marked modified, so it is not uploaded again (skinned
/// actors are re-posed every frame but change once per tick).
pub fn set_positions<I>(meshes: &mut Assets<Mesh>, id: impl Into<AssetId<Mesh>>, positions: I)
where
    I: IntoIterator<Item = [f32; 3]>,
    I::IntoIter: Clone,
{
    let id = id.into();
    let positions = positions.into_iter();
    if let Some(mesh) = meshes.get(id)
        && let Some(VertexAttributeValues::Float32x3(held)) =
            mesh.attribute(Mesh::ATTRIBUTE_POSITION)
        && match mesh.indices() {
            Some(Indices::U32(corners)) => corners
                .iter()
                .map(|&v| held[v as usize])
                .eq(positions.clone()),
            _ => held.iter().copied().eq(positions.clone()),
        }
    {
        return;
    }
    // The same number of vertices: only their bytes need to reach the GPU.
    if crate::mesh_upload::active()
        && let Some(mesh) = meshes.get_mut_untracked(id)
    {
        if let Some(indices) = mesh.remove_indices() {
            let written = write_corners(mesh, &indices, positions);
            mesh.insert_indices(indices);
            if written {
                crate::mesh_upload::changed(id);
            }
            return;
        }
        if let Some(VertexAttributeValues::Float32x3(held)) =
            mesh.attribute_mut(Mesh::ATTRIBUTE_POSITION)
            && held.len() == exact_len(&positions)
        {
            held.splice(.., positions);
            crate::mesh_upload::changed(id);
            return;
        }
    }
    if let Some(mut mesh) = meshes.get_mut(id) {
        update_positions(&mut mesh, positions);
    }
}

/// Sets a mesh's vertex colours unless it already holds them, as
/// [`set_positions`] does its positions.
pub fn set_colors(meshes: &mut Assets<Mesh>, id: impl Into<AssetId<Mesh>>, colors: Vec<[f32; 4]>) {
    let id = id.into();
    let held = meshes
        .get(id)
        .and_then(|m| m.attribute(Mesh::ATTRIBUTE_COLOR));
    let mut same_size = false;
    if let Some(VertexAttributeValues::Float32x4(held)) = held {
        if *held == colors {
            return;
        }
        same_size = held.len() == colors.len();
    }
    if same_size
        && crate::mesh_upload::active()
        && let Some(mesh) = meshes.get_mut_untracked(id)
    {
        mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, colors);
        crate::mesh_upload::changed(id);
        return;
    }
    if let Some(mut mesh) = meshes.get_mut(id) {
        mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, colors);
    }
}

/// How many items `positions` yields: its exact size hint when it has one
/// (the callers' `map`s over slices do), else a count of a clone of it.
fn exact_len(positions: &(impl Iterator<Item = [f32; 3]> + Clone)) -> usize {
    match positions.size_hint() {
        (lower, Some(upper)) if lower == upper => lower,
        _ => positions.clone().count(),
    }
}

/// Sets each corner's vertex in an indexed mesh. False, and nothing written,
/// when the mesh is not `part_mesh`'s or the number of corners differs.
fn write_corners(
    mesh: &mut Mesh,
    indices: &Indices,
    positions: impl Iterator<Item = [f32; 3]> + Clone,
) -> bool {
    let (Indices::U32(corners), Some(VertexAttributeValues::Float32x3(held))) =
        (indices, mesh.attribute_mut(Mesh::ATTRIBUTE_POSITION))
    else {
        return false;
    };
    if corners.len() != exact_len(&positions) {
        return false;
    }
    for (&vertex, position) in corners.iter().zip(positions) {
        held[vertex as usize] = position;
    }
    true
}

pub fn update_positions(mesh: &mut Mesh, positions: impl IntoIterator<Item = [f32; 3]>) {
    if let Some(indices) = mesh.remove_indices() {
        let positions: Vec<_> = positions.into_iter().collect();
        write_corners(mesh, &indices, positions.iter().copied());
        mesh.insert_indices(indices);
        return;
    }
    if let Some(VertexAttributeValues::Float32x3(values)) =
        mesh.attribute_mut(Mesh::ATTRIBUTE_POSITION)
    {
        values.splice(.., positions);
    } else {
        mesh.insert_attribute(
            Mesh::ATTRIBUTE_POSITION,
            positions.into_iter().collect::<Vec<_>>(),
        );
    }
}

/// Generated arena geometry (not game data): textured triangles in scene
/// coordinates with a tiling texture.
pub struct ArenaMesh {
    pub positions: Vec<[f32; 3]>,
    pub uvs: Vec<[f32; 2]>,
    pub colors: Vec<[f32; 4]>,
    pub texture: (u32, u32, Vec<u8>),
}

/// COCT-style surface flags used by the controller (public labels).
pub const ARENA_FLOOR: u32 = 1;
pub const ARENA_WALL: u32 = 1 << 4;

/// A square test arena centred on the origin: a tiled floor at y = 0 and
/// four walls. Collision and camera collision come from the same triangles.
pub fn arena(half_size: f32, wall_height: f32, tile: f32) -> (LoadedRoom, ArenaMesh) {
    let mut collision_triangles = Vec::new();
    let mut camera_triangles = Vec::new();
    let mut positions = Vec::new();
    let mut uvs = Vec::new();
    let mut colors = Vec::new();
    let mut quad = |c: [Vec3; 4], uv: [[f32; 2]; 4], shade: f32, flags: u32, camera: bool| {
        for tri in [[0usize, 1, 2], [0, 2, 3]] {
            for &i in &tri {
                positions.push(c[i].to_array());
                uvs.push(uv[i]);
                colors.push([shade, shade, shade, 1.]);
            }
            let corners = tri.map(|i| c[i]);
            collision_triangles.push(CollisionTriangle {
                polygon: collision_triangles.len(),
                surface_flags: flags,
                corners,
            });
            if camera {
                camera_triangles.push(corners);
            }
        }
    };
    let n = (2. * half_size / tile).ceil().max(1.) as i32;
    let cell = 2. * half_size / n as f32;
    for ix in 0..n {
        for iz in 0..n {
            let (x0, z0) = (-half_size + ix as f32 * cell, -half_size + iz as f32 * cell);
            let (x1, z1) = (
                -half_size + (ix + 1) as f32 * cell,
                -half_size + (iz + 1) as f32 * cell,
            );
            let shade = if (ix + iz) % 2 == 0 { 1. } else { 0.92 };
            quad(
                [
                    Vec3::new(x0, 0., z0),
                    Vec3::new(x0, 0., z1),
                    Vec3::new(x1, 0., z1),
                    Vec3::new(x1, 0., z0),
                ],
                [[0., 0.], [0., 1.], [1., 1.], [1., 0.]],
                shade,
                ARENA_FLOOR,
                false,
            );
        }
    }
    let h = wall_height;
    let s = half_size;
    let walls = [
        [Vec3::new(-s, 0., -s), Vec3::new(s, 0., -s)],
        [Vec3::new(s, 0., -s), Vec3::new(s, 0., s)],
        [Vec3::new(s, 0., s), Vec3::new(-s, 0., s)],
        [Vec3::new(-s, 0., s), Vec3::new(-s, 0., -s)],
    ];
    for [a, b] in walls {
        let segments = ((b - a).length() / tile).round().max(1.) as i32;
        for k in 0..segments {
            let p0 = a.lerp(b, k as f32 / segments as f32);
            let p1 = a.lerp(b, (k + 1) as f32 / segments as f32);
            quad(
                [p0, p0 + Vec3::Y * h, p1 + Vec3::Y * h, p1],
                [[0., 1.], [0., 0.], [1., 0.], [1., 1.]],
                0.7,
                ARENA_WALL,
                true,
            );
        }
    }
    // Tile texture: dark slate with a lighter border and centre mark.
    let size = 128u32;
    let mut rgba = Vec::with_capacity((size * size * 4) as usize);
    for y in 0..size {
        for x in 0..size {
            let edge = x < 3 || y < 3 || x >= size - 3 || y >= size - 3;
            let mark = (x as i32 - 64).abs() < 2 && (y as i32 - 64).abs() < 10
                || (y as i32 - 64).abs() < 2 && (x as i32 - 64).abs() < 10;
            let c: [u8; 3] = if edge {
                [150, 170, 200]
            } else if mark {
                [110, 125, 150]
            } else {
                [58, 66, 84]
            };
            rgba.extend_from_slice(&[c[0], c[1], c[2], 255]);
        }
    }
    let frame_points = vec![Vec3::new(-s, 0., -s), Vec3::new(s, h, s)];
    (
        LoadedRoom {
            rooms: Vec::new(),
            frame_points,
            inspection_ground: Some(0.),
            collision_triangles,
            camera_triangles,
            camera_collisions: Vec::new(),
            environment: None,
            light_floor: None,
            point_lights: None,
        },
        ArenaMesh {
            positions,
            uvs,
            colors,
            texture: (size, size, rgba),
        },
    )
}

/// The chunks' draw order in the alpha pass (FUN_1401b91e0, FUN_1401b8e50,
/// FUN_1401cf5e0): sorted by layer, then the batch key; equal keys in a run form
/// a batch; the batches draw in order of their lowest chunk index, each one's
/// chunks ascending. Returns each chunk's place in that order. `descriptor`
/// gives a chunk's (texture, f6, f8, fa, fc); `group` its DOCT group byte.
pub fn draw_order(
    descriptors: &[(u16, u16, u16, i16, u16)],
    group: &[u8],
    isolated: &[u16],
) -> Vec<u32> {
    let key = |c: usize| {
        let (texture, f6, _, fa, fc) = descriptors[c];
        let class = if fc & 0x40 != 0 {
            2
        } else {
            u32::from(fc >> 7 & 1)
        };
        u32::from(texture)
            | if fa != 0 { 0x20000 } else { 0 }
            | (u32::from(fc & 0x3f) << 2 | u32::from(f6 & 1)) << 16
            | class << 24
            | u32::from(group.get(c).copied().unwrap_or(0xff) & 0x3f) << 26
    };
    let layer = |c: usize| {
        let (_, _, f8, fa, _) = descriptors[c];
        u32::from(fa as u16) << 16 | u32::from(f8)
    };
    let mut sorted: Vec<usize> = (0..descriptors.len()).collect();
    sorted.sort_by_key(|&c| (layer(c), key(c), c));
    let mut batches: Vec<Vec<usize>> = Vec::new();
    let mut run = 0;
    for c in sorted {
        let k = key(c);
        if batches.is_empty() || k != run || isolated.contains(&((run & 0xffff) as u16)) {
            run = k;
            batches.push(vec![c]);
        } else if let Some(last) = batches.last_mut() {
            last.push(c);
        }
    }
    batches.sort_by_key(|b| b[0]);
    let mut order = vec![0; descriptors.len()];
    for (place, c) in batches.iter().flatten().enumerate() {
        order[*c] = place as u32;
    }
    order
}

/// FUN_1401b91e0's texture sets: batches that hold one chunk, recognised by the
/// model's header (the TT map with one: tt07).
pub fn isolated_textures(chunks: usize, words: [u32; 8]) -> &'static [u16] {
    let (a, b) = (words[5] as u16, (words[5] >> 16) as u16);
    if (chunks, a, b, words[6], words[7]) == (0x76e, 0x99, 0x351, 0x7700, 0x99c4) {
        &[4, 0x22]
    } else {
        &[]
    }
}

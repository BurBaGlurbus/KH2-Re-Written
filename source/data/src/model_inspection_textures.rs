//! Explicit texture/UV inspection choices; no installed material or animation.
use crate::{
    hd_image::{self, HdPixelDecodeProfile},
    model_geometry::Geometry,
    model_texture_routing::{self, PartTextureRoute, TargetKind, TextureLinks},
    replacement_payload::ReplacementSample,
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::io;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum TextureMode {
    PartColors,
    OriginalIndexed,
    ExactHdBase,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum UvProfile {
    #[serde(rename = "openkh_kkdf2_integer_truncated_uv_v1")]
    Kkdf2IntegerTruncated,
    #[serde(rename = "openkh_legacy_signed16_uv_on_kkdf2_topology_v1")]
    LegacySigned16OnKkdf2Topology,
}
impl UvProfile {
    fn components(self, [u, v]: [i32; 2]) -> [u32; 2] {
        [u, v].map(|word| match self {
            Self::Kkdf2IntegerTruncated => ((word / 16) as f32 / 256.0).to_bits(),
            Self::LegacySigned16OnKkdf2Topology => (word as u16 as i16 as f32 / 4096.0).to_bits(),
        })
    }
}
#[derive(Serialize)]
pub struct UvRoutes {
    pub profile: UvProfile,
    pub parts: Vec<PartTextureRoute>,
}

/// Only UV expressions vary. The qualified Kkdf2 positions/topology stay intact.
pub fn read_uv_routes(
    payload: &[u8],
    geometry: &Geometry,
    environments: usize,
    profiles: &[UvProfile],
) -> io::Result<Vec<UvRoutes>> {
    if profiles.is_empty()
        || profiles.len() > 2
        || (profiles.len() == 2 && profiles[0] == profiles[1])
    {
        return Err(invalid("UV profiles must be explicit and distinct"));
    }
    let groups = crate::model_packets::read_packet_groups(payload)?;
    let mut pools: Vec<_> = profiles.iter().map(|_| Vec::new()).collect();
    let mut ordinal = 0;
    for group in groups
        .iter()
        .filter(|g| g.block_offset == geometry.block_offset)
    {
        for (packet_ordinal, packet) in group.packets.iter().enumerate() {
            let data = packet
                .vpu_data
                .as_ref()
                .ok_or_else(|| invalid("UV inspection requires type-1 root packets"))?;
            let part = geometry
                .parts
                .get(ordinal)
                .ok_or_else(|| invalid("extra UV packet"))?;
            if part.group_ordinal != group.group_ordinal
                || part.packet_ordinal != packet_ordinal
                || part.uv_bits.len() != data.strips.len()
                || part
                    .uv_base
                    .checked_add(data.strips.len())
                    .is_none_or(|n| n > 262_144)
            {
                return Err(invalid("UV packet/geometry identity or budget differs"));
            }
            for (profile, pool) in profiles.iter().zip(&mut pools) {
                if part.uv_base != pool.len() {
                    return Err(invalid("UV packet bases are not contiguous"));
                }
                pool.extend(data.strips.iter().map(|v| profile.components([v[0], v[1]])));
            }
            ordinal += 1;
        }
    }
    if ordinal != geometry.parts.len() {
        return Err(invalid("UV packet count differs"));
    }
    profiles
        .iter()
        .zip(pools)
        .map(|(&profile, pool)| {
            Ok(UvRoutes {
                profile,
                parts: model_texture_routing::associate_geometry_with_uv_pool(
                    geometry,
                    environments,
                    &pool,
                )?,
            })
        })
        .collect()
}

#[derive(Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ImageIdentity {
    Original { environment_ordinal: usize },
    Replacement { replacement_ordinal: u32 },
}
#[derive(Serialize)]
pub struct TextureLevel {
    pub width: u32,
    pub height: u32,
    pub pixels_rgba_sha256: String,
    #[serde(skip_serializing)]
    pub pixels_rgba: Vec<u8>,
}
impl TextureLevel {
    fn new(width: u32, height: u32, pixels_rgba: Vec<u8>) -> Self {
        Self {
            width,
            height,
            pixels_rgba_sha256: format!("{:x}", Sha256::digest(&pixels_rgba)),
            pixels_rgba,
        }
    }
}
#[derive(Serialize)]
pub struct TextureImage {
    pub identity: ImageIdentity,
    pub pixel_decode_profile: serde_json::Value,
    pub mip_layout: Option<hd_image::Bc3MipLayout>,
    pub levels: Vec<TextureLevel>,
}
#[derive(Serialize)]
pub struct InspectionTextures {
    pub texture_bar_ordinal: usize,
    pub modes: Vec<TextureMode>,
    pub images: Vec<TextureImage>,
    pub links: TextureLinks,
    /// Playable TEXA patches with the palette of the texture they paint.
    #[serde(skip)]
    pub play: Vec<TexturePlay>,
    /// The second set of a texture container (`model_texture::sets`): the
    /// model's other skin, with the same environments. An event's texture
    /// fade (0x21) shows it over the first.
    #[serde(skip)]
    pub second: Option<std::sync::Arc<InspectionTextures>>,
}
/// A TEXA patch and the CLUT (256 RGBA entries) of its target environment.
pub struct TexturePlay {
    pub patch: crate::model_texture_play::Patch,
    pub clut_rgba: Vec<u8>,
    /// The remaster's strip of the patch's images: the page's multiple of
    /// the original (`page_multiple`) and the strip's image in the set. The
    /// exe loads the chunk's images as one picture keyed at their pixels
    /// (FUN_1401a26e0 → FUN_1401a37a0), so the strip is the picture made
    /// for a place inside the patch's own chunk, whatever its size; image
    /// `n` is the `n`-th of image-count equal slices of it
    /// (`Patch::paint_strip`), even where the strip has fewer or more rows
    /// than the PS2 images.
    pub strip: Option<(u32, usize)>,
}
fn invalid(message: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message)
}
fn reserve(bytes: &mut usize, additional: usize) -> io::Result<()> {
    *bytes = bytes
        .checked_add(additional)
        .filter(|&n| n <= 1024 * 1024 * 1024)
        .ok_or_else(|| invalid("inspection texture cumulative RGBA exceeds 1 GiB"))?;
    Ok(())
}
/// How an admitted replacement decodes: a BC3 mip chain, or one image of
/// the admitted size.
enum Admitted {
    Chain,
    Single(u32, u32),
    /// A replacement that is no picture this reader takes (a mod's file of
    /// another kind under a picture's name, or one past the budget): its
    /// texture draws from the original pixels.
    Skip,
}

/// A replacement's header checks and its share of the RGBA budget.
fn admit(replacement: &ReplacementSample, total_rgba: &mut usize) -> io::Result<Admitted> {
    let bytes = &replacement.bytes;
    let declared = replacement.metadata.declared_decompressed_length as usize;
    let count = bytes
        .get(28..32)
        .map(|v| u32::from_le_bytes(v.try_into().unwrap()));
    // (A picture with smaller levels that is not the installed kind of
    // chain, as mods bring them, is taken by its first level alone.)
    if bytes.starts_with(b"DDS ")
        && count.is_some_and(|n| n > 1)
        && let Ok(layout) = hd_image::read_bc3_mip_layout(bytes, declared)
    {
        reserve(total_rgba, layout.rgba_byte_count)?;
        return Ok(Admitted::Chain);
    }
    let (width, height) = if bytes.starts_with(b"DDS ") && bytes.len() >= 128 {
        (
            u32::from_le_bytes(bytes[16..20].try_into().unwrap()),
            u32::from_le_bytes(bytes[12..16].try_into().unwrap()),
        )
    } else if bytes.starts_with(b"\x89PNG\r\n\x1a\n") && bytes.len() >= 33 {
        (
            u32::from_be_bytes(bytes[16..20].try_into().unwrap()),
            u32::from_be_bytes(bytes[20..24].try_into().unwrap()),
        )
    } else {
        return Err(invalid(
            "replacement texture header is incomplete or unknown",
        ));
    };
    if !(1..=hd_image::MAX_SIDE).contains(&width) || !(1..=hd_image::MAX_SIDE).contains(&height) {
        return Err(invalid(&format!(
            "replacement inspection dimensions outside bound ({width}x{height})"
        )));
    }
    reserve(total_rgba, width as usize * height as usize * 4)?;
    Ok(Admitted::Single(width, height))
}

/// Decodes an admitted replacement.
fn decode_admitted_one(
    replacement: &ReplacementSample,
    plan: &Admitted,
) -> io::Result<TextureImage> {
    let bytes = &replacement.bytes;
    let declared = replacement.metadata.declared_decompressed_length as usize;
    let (levels, mip_layout, pixel_decode_profile) = match *plan {
        Admitted::Chain => {
            let chain = hd_image::decode_bc3_mip_chain(bytes, declared)?;
            let levels = chain
                .layout
                .levels
                .iter()
                .zip(chain.levels_rgba)
                .map(|(m, p)| TextureLevel::new(m.width, m.height, p))
                .collect();
            (
                levels,
                Some(chain.layout),
                serde_json::to_value(chain.pixel_decode_profile)?,
            )
        }
        Admitted::Skip => return Err(invalid("replacement is not a picture this reader takes")),
        Admitted::Single(width, height) => {
            let decoded = hd_image::decode_hd_image_with_profile(
                bytes,
                declared,
                HdPixelDecodeProfile::Bc3NormalizedNearestRgba8V1,
            )?;
            if decoded.width != width
                || decoded.height != height
                || decoded.pixels_rgba.len() != width as usize * height as usize * 4
            {
                return Err(invalid("decoded texture differs from allocation admission"));
            }
            (
                vec![TextureLevel::new(width, height, decoded.pixels_rgba)],
                None,
                serde_json::to_value(decoded.pixel_decode_profile)?,
            )
        }
    };
    Ok(TextureImage {
        identity: ImageIdentity::Replacement {
            replacement_ordinal: replacement.metadata.ordinal,
        },
        pixel_decode_profile,
        mip_layout,
        levels,
    })
}

/// `decode_admitted_one` of each planned replacement (the first
/// `plans.len()`), on up to eight threads, in replacement order.
fn decode_admitted(
    replacements: &[impl std::borrow::Borrow<ReplacementSample> + Sync],
    plans: &[Admitted],
) -> Vec<io::Result<TextureImage>> {
    let threads = plans.len().min(8);
    // A code mod built on this crate (wasm) has no threads.
    if threads <= 1 || cfg!(target_family = "wasm") {
        return plans
            .iter()
            .enumerate()
            .map(|(i, plan)| decode_admitted_one(replacements[i].borrow(), plan))
            .collect();
    }
    let mut out: Vec<Option<io::Result<TextureImage>>> = (0..plans.len()).map(|_| None).collect();
    std::thread::scope(|scope| {
        let workers: Vec<_> = (0..threads)
            .map(|t| {
                scope.spawn(move || {
                    (t..plans.len())
                        .step_by(threads)
                        .map(|i| (i, decode_admitted_one(replacements[i].borrow(), &plans[i])))
                        .collect::<Vec<_>>()
                })
            })
            .collect();
        for worker in workers {
            for (i, image) in worker.join().expect("texture decode thread") {
                out[i] = Some(image);
            }
        }
    });
    out.into_iter()
        .map(|o| o.expect("every plan decoded"))
        .collect()
}

/// Read original environments and EVERY replacement, retaining complete chains.
/// The most images a model may hold, its replacements counted: M_EX500_GM's
/// run past 64.
const MAX_TEXTURES: usize = 256;

/// Global expansion is admitted before pixels allocate; raw headers alone do
/// not authorize a format. Existing decoders still perform their full admission.
pub fn read_textures(
    payload: &[u8],
    asset_offset: usize,
    texture_bar_ordinal: usize,
    replacements: &[impl std::borrow::Borrow<ReplacementSample> + Sync],
    modes: &[TextureMode],
    total_rgba: &mut usize,
) -> io::Result<InspectionTextures> {
    let mut first = read_texture_set(
        payload,
        asset_offset,
        texture_bar_ordinal,
        replacements,
        modes,
        total_rgba,
        0,
    )?;
    if texture_set_count(payload) > 1 {
        first.second = read_texture_set(
            payload,
            asset_offset,
            texture_bar_ordinal,
            replacements,
            modes,
            total_rgba,
            1,
        )
        .ok()
        .map(std::sync::Arc::new);
    }
    Ok(first)
}

/// The sets a texture entry holds: 1 unless it is a container
/// (`model_texture::sets`).
pub fn texture_set_count(payload: &[u8]) -> usize {
    crate::model_texture::sets(payload)
        .ok()
        .flatten()
        .map_or(1, |sets| sets.len())
}

/// `read_textures` for set `set` of the entry: a container's set is read as
/// a texture of its own, with the replacements made for its bytes.
pub fn read_texture_set(
    payload: &[u8],
    asset_offset: usize,
    texture_bar_ordinal: usize,
    replacements: &[impl std::borrow::Borrow<ReplacementSample> + Sync],
    modes: &[TextureMode],
    total_rgba: &mut usize,
    set: usize,
) -> io::Result<InspectionTextures> {
    let Some(sets) = crate::model_texture::sets(payload)? else {
        if set != 0 {
            return Err(invalid("texture set outside an ordinary entry"));
        }
        return read_one_set(
            payload,
            asset_offset,
            texture_bar_ordinal,
            replacements,
            modes,
            total_rgba,
        );
    };
    let &(at, bytes) = sets
        .get(set)
        .ok_or_else(|| invalid("texture set outside its container"))?;
    let start = asset_offset + at;
    let inside: Vec<&ReplacementSample> = replacements
        .iter()
        .map(std::borrow::Borrow::borrow)
        .filter(|r| {
            let made_for = (r.metadata.original_asset_offset & 0x1fff_ffff) as usize;
            (start..start + bytes.len()).contains(&made_for)
        })
        .collect();
    read_one_set(
        bytes,
        start,
        texture_bar_ordinal,
        &inside,
        modes,
        total_rgba,
    )
}

fn read_one_set(
    payload: &[u8],
    asset_offset: usize,
    texture_bar_ordinal: usize,
    replacements: &[impl std::borrow::Borrow<ReplacementSample> + Sync],
    modes: &[TextureMode],
    total_rgba: &mut usize,
) -> io::Result<InspectionTextures> {
    let layout = crate::model_texture::read_layout(payload)?;
    if layout.images.is_empty() || layout.images.len() + replacements.len() > MAX_TEXTURES {
        return Err(invalid(&format!(
            "inspection texture count {} + {} outside 1..{MAX_TEXTURES}",
            layout.images.len(),
            replacements.len()
        )));
    }
    let original_bytes: usize = layout
        .images
        .iter()
        .map(|i| i.width as usize * i.height as usize * 4)
        .sum();
    reserve(total_rgba, original_bytes)?;
    let metadata: Vec<_> = replacements
        .iter()
        .map(|r| r.borrow().metadata.clone())
        .collect();
    let links = model_texture_routing::read_links(payload, asset_offset, &metadata)?;
    let decoded = crate::model_texture_pixels::decode_images(payload)?;
    let play = crate::model_texture_play::read_patches(payload)?
        .into_iter()
        .filter_map(|patch| {
            let target = decoded
                .iter()
                .find(|d| d.environment_ordinal == patch.environment)?;
            (target.indexed_bits_per_pixel == 8
                && patch.x + patch.width <= target.width
                && patch.y + patch.height <= target.height)
                .then(|| TexturePlay {
                    clut_rgba: target.clut_rgba.clone(),
                    patch,
                    strip: None,
                })
        })
        .collect::<Vec<_>>();
    let mut images: Vec<_> = decoded
        .into_iter()
        .map(|i| TextureImage {
            identity: ImageIdentity::Original {
                environment_ordinal: i.environment_ordinal,
            },
            pixel_decode_profile: crate::model_texture_pixels::PROFILE.into(),
            mip_layout: None,
            levels: vec![TextureLevel::new(i.width, i.height, i.pixels_rgba)],
        })
        .collect();
    // Each replacement is admitted in order against the budget from its
    // header alone; the admitted ones then decode on several threads. One
    // that is not admitted or does not decode has no image here, and the
    // texture it was for binds its original pixels (`bind_hd_or_original`):
    // the installed pictures all decode, a mod's may not.
    let plans: Vec<Admitted> = replacements
        .iter()
        .map(|replacement| admit(replacement.borrow(), total_rgba).unwrap_or(Admitted::Skip))
        .collect();
    images.extend(decode_admitted(replacements, &plans).into_iter().flatten());
    // Each patch's strip: the picture made for its chunk. The exe takes
    // whatever picture the chunk's images have, whatever its size, and cuts
    // it by the image count (`Patch::paint_strip`); its multiple is the
    // page's, found once the pages are fitted below.
    let strip_images: Vec<Option<usize>> = play
        .iter()
        .map(|p| {
            let (from, to) = (
                asset_offset + p.patch.chunk.start,
                asset_offset + p.patch.chunk.end,
            );
            let ordinal = metadata.iter().find_map(|m| {
                let at = (m.original_asset_offset as u32 & 0xff_ffff) as usize;
                (from..to).contains(&at).then_some(m.ordinal)
            })?;
            images
                .iter()
                .position(|i| {
                    matches!(i.identity, ImageIdentity::Replacement { replacement_ordinal } if replacement_ordinal == ordinal)
                })
                .filter(|&index| {
                    let level = &images[index].levels[0];
                    level.width > 0 && level.height > 0
                })
        })
        .collect();
    let mut set = InspectionTextures {
        texture_bar_ordinal,
        modes: modes.to_vec(),
        images,
        links,
        play,
        second: None,
    };
    // A remaster picture made for an environment's CLAMP region only (Sora's
    // crown, B_EX240's, M_EX680's, every map object's) goes into its page,
    // so the model's UVs, which address the page, find it.
    let crops: Vec<_> = layout
        .environments
        .iter()
        .enumerate()
        .map(|(ordinal, env)| (ordinal, env.region_crop()))
        .collect();
    set.fit_hd_regions(&crops);
    for (play, index) in strip_images.into_iter().enumerate() {
        let environment = set.play[play].patch.environment;
        if let (Some(index), Some(k)) = (index, set.page_multiple(environment)) {
            set.play[play].strip = Some((k, index));
        }
    }
    Ok(set)
}

#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum BindingStatus {
    PartColors,
    OriginalIndexed,
    ExactHdBase,
    UnmatchedHdBase,
    AmbiguousHdBase,
}
#[derive(Serialize)]
pub struct TextureBinding {
    pub status: BindingStatus,
    pub image_index: Option<usize>,
    pub environment_ordinal: usize,
}
impl InspectionTextures {
    /// The environment's HD replacement when exactly one replacement matches
    /// it (as `ExactHdBase` binds), else its original image: the PC draws
    /// the remastered texture where the install has one.
    pub fn bind_hd_or_original(&self, environment: usize) -> io::Result<TextureBinding> {
        if let Ok(binding) = self.bind(environment, TextureMode::ExactHdBase)
            && binding.status == BindingStatus::ExactHdBase
        {
            return Ok(binding);
        }
        self.bind(environment, TextureMode::OriginalIndexed)
    }

    /// How many times the original's size the environment's page is drawn
    /// (`bind_hd_or_original`; 1 for the original), when it is a whole
    /// multiple of it in both directions.
    pub fn page_multiple(&self, environment: usize) -> Option<u32> {
        let original = self
            .bind(environment, TextureMode::OriginalIndexed)
            .ok()?
            .image_index?;
        let original = self.images.get(original)?.levels.first()?;
        let page = self.bind_hd_or_original(environment).ok()?.image_index?;
        let page = self.images.get(page)?.levels.first()?;
        let k = page.width.checked_div(original.width)?;
        (k >= 1 && page.width == original.width * k && page.height == original.height * k)
            .then_some(k)
    }

    /// Fits region-sized remaster images to their pages. A map object's
    /// replacement holds only its environment's region (`crops`: x, y,
    /// width, height in the original's texels), at the original size or a
    /// whole multiple `k`; it becomes the original page scaled by `k` with
    /// the region replaced, so the model's UVs address it unchanged. An image
    /// that is neither the region nor the page at a whole multiple (the
    /// region tried first) is replaced by the original's pixels.
    pub fn fit_hd_regions(&mut self, crops: &[(usize, [u32; 4])]) {
        for &(environment, [x, y, cw, ch]) in crops {
            let (Ok(hd), Ok(sd)) = (
                self.bind(environment, TextureMode::ExactHdBase),
                self.bind(environment, TextureMode::OriginalIndexed),
            ) else {
                continue;
            };
            let (Some(hd), Some(sd)) = (hd.image_index, sd.image_index) else {
                continue;
            };
            let page = &self.images[sd].levels[0];
            let region = &self.images[hd].levels[0];
            let (pw, ph) = (page.width, page.height);
            let (rw, rh) = (region.width, region.height);
            // An environment that reads its whole page draws its picture
            // whole, whatever its scale.
            if [x, y, cw, ch] == [0, 0, pw, ph] {
                continue;
            }
            let whole_of = |w: u32, h: u32| {
                let k = rw / w.max(1);
                (k >= 1 && rw == w * k && rh == h * k).then_some(k)
            };
            // The region first: a map's images all match their region.
            let fitted = match whole_of(cw, ch) {
                Some(k) if x + cw <= pw && y + ch <= ph => {
                    let (w, h) = (pw * k, ph * k);
                    let mut pixels = vec![0u8; (w * h * 4) as usize];
                    for py in 0..h {
                        for px in 0..w {
                            let inside = (x * k..(x + cw) * k).contains(&px)
                                && (y * k..(y + ch) * k).contains(&py);
                            let from = if inside {
                                let (u, v) = (px - x * k, py - y * k);
                                &region.pixels_rgba[((v * rw + u) * 4) as usize..][..4]
                            } else {
                                let (u, v) = (px / k, py / k);
                                &page.pixels_rgba[((v * pw + u) * 4) as usize..][..4]
                            };
                            let to = ((py * w + px) * 4) as usize;
                            pixels[to..to + 4].copy_from_slice(from);
                        }
                    }
                    TextureLevel::new(w, h, pixels)
                }
                _ if whole_of(pw, ph).is_some() => continue,
                _ => TextureLevel::new(pw, ph, page.pixels_rgba.clone()),
            };
            self.images[hd].levels = vec![fitted];
            self.images[hd].mip_layout = None;
        }
    }

    pub fn bind(&self, environment: usize, mode: TextureMode) -> io::Result<TextureBinding> {
        let mut binding = TextureBinding {
            status: BindingStatus::PartColors,
            image_index: None,
            environment_ordinal: environment,
        };
        match mode {
            TextureMode::PartColors => {}
            TextureMode::OriginalIndexed => {
                binding.status = BindingStatus::OriginalIndexed;
                binding.image_index=self.images.iter().position(|i|matches!(i.identity,ImageIdentity::Original {environment_ordinal} if environment_ordinal==environment));
                if binding.image_index.is_none() {
                    return Err(invalid("original environment image missing"));
                }
            }
            TextureMode::ExactHdBase => {
                let target = self
                    .links
                    .ordered_targets
                    .iter()
                    .find(|t| {
                        matches!(t.kind, TargetKind::Base) && t.environment_ordinal == environment
                    })
                    .ok_or_else(|| invalid("base texture target missing"))?;
                // Two pictures recorded for the one offset (B_CA040's pairs)
                // are one picture to the exe, which takes the first entry
                // of its list keyed there (FUN_14012aa20): the first here.
                binding.status = if target.matching_replacement_ordinals.is_empty() {
                    BindingStatus::UnmatchedHdBase
                } else if self
                    .links
                    .duplicate_candidate_offsets
                    .contains(&target.candidate_original_asset_offset)
                {
                    BindingStatus::AmbiguousHdBase
                } else {
                    BindingStatus::ExactHdBase
                };
                if binding.status == BindingStatus::ExactHdBase {
                    let ordinal = target.matching_replacement_ordinals[0];
                    binding.image_index=self.images.iter().position(|i|matches!(i.identity,ImageIdentity::Replacement {replacement_ordinal} if replacement_ordinal==ordinal));
                    if binding.image_index.is_none() {
                        return Err(invalid("exact replacement image missing"));
                    }
                }
            }
        }
        Ok(binding)
    }
}

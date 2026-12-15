//! The longest 2D texture side the GPU device takes, and fitting an image to
//! it. The PC exe asks D3D11 for feature level 11_1 or 11_0
//! (FUN_14013ef00), whose 2D textures reach 16384 texels a side, and some
//! remastered model textures are taller than wgpu's default 8192 (a Pride
//! Lands lion's is 704 x 8960). The device here takes its adapter's limits;
//! an image longer than the device allows is halved until it fits.
use bevy::prelude::*;
use bevy::render::{RenderApp, renderer::RenderDevice};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

/// The device's `max_texture_dimension_2d`; 0 until the render device is
/// known, which reads as wgpu's default.
static MAX_SIDE: AtomicU32 = AtomicU32::new(0);

/// Whether the device has `TEXTURE_COMPRESSION_BC`; false until known.
static BC: AtomicBool = AtomicBool::new(false);

/// Opt-in, off by default: `KH2RW_BC3_MAPS=1` uploads the map HD images
/// that are whole BC3 chains as the file's blocks, decoded by the GPU,
/// instead of decoding them to RGBA here (`room::bc3_region_image`). Less
/// CPU work at load and a quarter of the GPU memory for those images, but
/// the GPU's BC3 decoder may round texels differently from the CPU decode,
/// so the picture is not guaranteed the same. A device without BC texture
/// compression falls back to the CPU decode at upload.
/// [rewrite design: not the exe's upload path]
pub fn compressed_maps() -> bool {
    crate::env::var("KH2RW_BC3_MAPS") == Some("1")
}

/// Whether the render device has `TEXTURE_COMPRESSION_BC` (false until it
/// is known).
pub fn device_bc() -> bool {
    BC.load(Ordering::Relaxed)
}

/// wgpu's default 2D texture limit, used before the device is known.
pub const DEFAULT_SIDE: u32 = 8192;

/// The longest 2D texture side the device takes.
pub fn max_side() -> u32 {
    match MAX_SIDE.load(Ordering::Relaxed) {
        0 => DEFAULT_SIDE,
        n => n,
    }
}

/// Reads the render device's limit once the renderer is built.
pub struct TextureLimitPlugin;

impl Plugin for TextureLimitPlugin {
    fn build(&self, _app: &mut App) {}

    fn finish(&self, app: &mut App) {
        if let Some(device) = app
            .get_sub_app(RenderApp)
            .and_then(|r| r.world().get_resource::<RenderDevice>())
        {
            let side = device.limits().max_texture_dimension_2d;
            MAX_SIDE.store(side, Ordering::Relaxed);
            let bc = device
                .features()
                .contains(bevy::render::render_resource::WgpuFeatures::TEXTURE_COMPRESSION_BC);
            BC.store(bc, Ordering::Relaxed);
            if crate::env::var("KH2RW_BC3_MAPS") == Some("1") {
                eprintln!("{}", serde_json::json!({"event":"bc3_maps","device_bc":bc}));
            }
            eprintln!(
                "{}",
                serde_json::json!({"event":"texture_limit","max_texture_dimension_2d":side})
            );
        }
    }
}

/// `width` x `height` RGBA8 pixels made to fit `limit` a side: each halving
/// averages 2 x 2 texels (an odd last row or column keeps its own texels).
/// An image that already fits comes back unchanged.
pub fn fit_to(width: u32, height: u32, pixels: Vec<u8>, limit: u32) -> (u32, u32, Vec<u8>) {
    let (mut w, mut h, mut px) = (width, height, pixels);
    while (w > limit || h > limit) && (w > 1 || h > 1) {
        let (nw, nh) = (w.div_ceil(2), h.div_ceil(2));
        let mut out = vec![0u8; nw as usize * nh as usize * 4];
        for y in 0..nh {
            for x in 0..nw {
                let xs = [2 * x, (2 * x + 1).min(w - 1)];
                let ys = [2 * y, (2 * y + 1).min(h - 1)];
                for c in 0..4 {
                    let mut sum = 0u32;
                    for &sy in &ys {
                        for &sx in &xs {
                            sum += u32::from(px[(sy as usize * w as usize + sx as usize) * 4 + c]);
                        }
                    }
                    out[(y as usize * nw as usize + x as usize) * 4 + c] = (sum / 4) as u8;
                }
            }
        }
        (w, h, px) = (nw, nh, out);
    }
    (w, h, px)
}

/// `fit_to` the device's limit.
pub fn fit(width: u32, height: u32, pixels: Vec<u8>) -> (u32, u32, Vec<u8>) {
    fit_to(width, height, pixels, max_side())
}

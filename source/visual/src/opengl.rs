//! What wgpu's OpenGL backend lacks that the renderer otherwise uses, read
//! by the passes that work around it. Set once at start-up from the device
//! (`main::early_renderer`), before any camera or pipeline.
//!
//! - No texture view formats: the cameras composite in linear light
//!   (`effect_draw::gamma_blending`).
//! - GLSL cannot `textureLoad` a depth texture: `lens_probe` binds the depth
//!   as an unfilterable float texture.
//! - GPU-skinned models drew see-through there: `skin::enabled` keeps them on
//!   the CPU path.
use std::sync::atomic::{AtomicBool, Ordering};

static OPENGL: AtomicBool = AtomicBool::new(false);

pub fn set(on: bool) {
    OPENGL.store(on, Ordering::Relaxed);
}

/// Whether the device is wgpu's OpenGL backend.
pub fn on() -> bool {
    OPENGL.load(Ordering::Relaxed)
}

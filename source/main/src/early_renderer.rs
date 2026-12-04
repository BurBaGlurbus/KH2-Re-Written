//! The GPU device and queue created on a thread of their own while the game
//! data decodes. Bevy otherwise creates them in `RenderPlugin`'s build, about
//! a second spent after the decode, before the first frame.
//!
//! Bevy's own settings (`WgpuSettings::default()`, which reads the `WGPU_*`
//! environment overrides), allocating for memory use rather than speed: this
//! game's GPU data is small and rarely changes. The adapter is requested
//! without the window's surface, which does not exist yet. If the thread
//! fails, `RenderPlugin` creates the device itself with the same settings.
//!
//! [Rewrite] The Graphics page's Graphics API (`Settings::graphics_api`)
//! limits the adapter to DirectX 12, Vulkan or OpenGL; `WGPU_BACKEND` still
//! overrides it. When the chosen API has no adapter or its device fails, the
//! device is made again on Auto (every API), so the setting never stops the
//! game from starting. On OpenGL the renderer works around what the backend
//! lacks (`visual::opengl`, `opengl_device`).
use bevy::prelude::*;
use bevy::render::{
    Render, RenderApp, RenderPlugin,
    renderer::{RenderAdapterInfo, initialize_renderer},
    settings::{Backends, MemoryHints, RenderCreation, RenderResources, WgpuSettings},
    view::window::{ExtractedWindows, create_surfaces},
};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::thread::JoinHandle;
use visual::settings::{GRAPHICS_APIS, Settings};

pub struct EarlyRenderer(JoinHandle<Option<RenderResources>>);

impl EarlyRenderer {
    /// Starts the device on `api` (an index into `GRAPHICS_APIS`, 0 Auto).
    pub fn start(api: u8) -> Self {
        Self(std::thread::spawn(move || {
            let chosen = backends_of(api);
            let first = create(&gpu_settings(chosen)).and_then(opengl_device);
            // Auto was tried already, or WGPU_BACKEND chose for the run.
            if first.is_some() || chosen.is_none() || Backends::from_env().is_some() {
                return first;
            }
            eprintln!(
                "GPU: {} could not start; using Auto",
                GRAPHICS_APIS[api as usize]
            );
            create(&gpu_settings(None)).and_then(opengl_device)
        }))
    }

    /// The render plugin using the early device, or creating its own.
    pub fn plugin(self) -> RenderPlugin {
        match self.0.join() {
            Ok(Some(resources)) => {
                let info = &resources.2;
                eprintln!(
                    "GPU: {} ({:?}, created during the load)",
                    info.name, info.backend
                );
                if is_opengl(&resources) {
                    visual::opengl::set(true);
                    eprintln!("GPU: OpenGL: the cameras blend in linear light");
                }
                RenderPlugin {
                    render_creation: RenderCreation::Manual(resources),
                    ..Default::default()
                }
            }
            _ => RenderPlugin {
                render_creation: RenderCreation::Automatic(Box::new(gpu_settings(None))),
                ..Default::default()
            },
        }
    }
}

/// The device on `settings`, or None when no adapter or device came of it
/// (Bevy panics then; the panic's message is printed).
fn create(settings: &WgpuSettings) -> Option<RenderResources> {
    let backends = settings.backends?;
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        bevy::tasks::block_on(initialize_renderer(backends, None, settings))
    }))
    .ok()
}

/// [Rewrite] A minimized window keeps its swapchain on DirectX 12. Bevy
/// sizes a minimized window's surface 1 x 1 and reconfigures it; on DirectX
/// 12 the swapchain's ResizeBuffers failed there (DXGI_ERROR_INVALID_CALL)
/// and Bevy quit, while ordinary resizes and Vulkan were fine (T1160). The
/// surface keeps its last size instead until the window comes back.
pub struct MinimizedSwapchainPlugin;

impl Plugin for MinimizedSwapchainPlugin {
    fn build(&self, app: &mut App) {
        if let Some(render_app) = app.get_sub_app_mut(RenderApp) {
            render_app.add_systems(Render, keep_minimized_size.before(create_surfaces));
        }
    }
}

/// Each window's last size above 1 x 1.
fn keep_minimized_size(
    info: Option<Res<RenderAdapterInfo>>,
    mut windows: ResMut<ExtractedWindows>,
    mut sizes: Local<HashMap<Entity, [u32; 2]>>,
) {
    if info.is_none_or(|i| Backends::from(i.backend) != Backends::DX12) {
        return;
    }
    for (entity, w) in windows.windows.iter_mut() {
        let size = [w.physical_width, w.physical_height];
        match sizes.get(entity) {
            Some(&[width, height]) if size == [1, 1] => {
                w.physical_width = width;
                w.physical_height = height;
                w.size_changed = false;
            }
            _ if size != [1, 1] => {
                sizes.insert(*entity, size);
            }
            _ => {}
        }
    }
}

/// Whether the device is wgpu's OpenGL backend, which has no texture view
/// formats: the cameras' sRGB compositing and the HUD canvas's plain view
/// need them (Bevy stopped at the first frame), so the renderer takes its
/// OpenGL paths (`visual::opengl`).
fn is_opengl(resources: &RenderResources) -> bool {
    Backends::from(resources.2.backend) == Backends::GL
}

/// An OpenGL device made again with fewer storage textures per shader
/// stage than Bevy's screen-space ambient occlusion needs (5), so that
/// plugin stays unloaded: its depth preprocess gathers from a comparison
/// sampler, which GLSL refuses, and Bevy quit while compiling it. The game
/// never uses it. Other devices are kept as they are; None when the second
/// device fails.
fn opengl_device(resources: RenderResources) -> Option<RenderResources> {
    if !is_opengl(&resources) {
        return Some(resources);
    }
    let mut limits = resources.3.limits();
    if limits.max_storage_textures_per_shader_stage < 5 {
        return Some(resources);
    }
    limits.max_storage_textures_per_shader_stage = 4;
    let mut settings = gpu_settings(Some(Backends::GL));
    // WGPU_BACKEND may have named more than OpenGL.
    settings.backends = Some(Backends::GL);
    settings.constrained_limits = Some(limits);
    drop(resources);
    create(&settings)
}

/// The wgpu backend of a `GRAPHICS_APIS` index (None: Auto).
fn backends_of(api: u8) -> Option<Backends> {
    match api {
        1 => Some(Backends::DX12),
        2 => Some(Backends::VULKAN),
        3 => Some(Backends::GL),
        _ => None,
    }
}

/// The Graphics API saved in the settings file the first part reads (as
/// the title and the rooms find it: beside the part's configuration, else
/// in the data folder; `KH2RW_SETTINGS_FILE` first). Unattended runs keep
/// the defaults unless that variable names a file.
pub fn saved_api(program: &str, args: &[PathBuf], unattended: bool) -> u8 {
    let file = std::env::var_os("KH2RW_SETTINGS_FILE")
        .map(PathBuf::from)
        .or_else(|| {
            (!unattended).then(|| {
                let config = (program != "launcher")
                    .then(|| args.get(2))
                    .flatten()
                    .filter(|a| !a.to_string_lossy().starts_with("--"));
                config
                    .map(|c| c.parent().unwrap_or(Path::new(".")).to_path_buf())
                    .unwrap_or_else(crate::launcher::install::data_dir)
                    .join("kh2fm-settings.json")
            })
        });
    file.map_or(0, |f| Settings::load(&f).graphics_api)
}

/// The GPU allocator takes memory from the driver in blocks and keeps a block
/// while anything in it lives; the driver commits system memory for each
/// block. `MemoryUsage`'s blocks grow to 64 MiB, so after loads and area
/// changes a third of what was reserved held nothing (418 of 604 MiB in use
/// in Twilight Town). Blocks of 4 to 8 MiB (larger textures get their own)
/// reserve 430 to 475 MiB there; frame times did not change.
///
/// `chosen` limits the backends unless `WGPU_BACKEND` names them.
fn gpu_settings(chosen: Option<Backends>) -> WgpuSettings {
    const MIB: u64 = 1 << 20;
    let mut settings = WgpuSettings {
        memory_hints: MemoryHints::Manual {
            suballocated_device_memory_block_size: 4 * MIB..8 * MIB,
        },
        ..Default::default()
    };
    if let Some(chosen) = chosen
        && Backends::from_env().is_none()
    {
        settings.backends = Some(chosen);
    }
    settings
}

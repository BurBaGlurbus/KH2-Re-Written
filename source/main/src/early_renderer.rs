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
//! limits the adapter to DirectX 12 or Vulkan; `WGPU_BACKEND` still
//! overrides it. When the chosen API (or the variable's) has no adapter or
//! its device fails, the device is made again on Auto, so neither stops the
//! game from starting. OpenGL is not built in (burba removed it; T1161
//! reverted), so `WGPU_BACKEND=gl` lands on Auto that way.
use bevy::prelude::*;
use bevy::render::{
    Render, RenderApp, RenderPlugin,
    renderer::{RenderAdapterInfo, initialize_renderer},
    settings::{
        Backends, InstanceFlags, MemoryHints, RenderCreation, RenderResources, WgpuSettings,
    },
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
        let setting = GRAPHICS_APIS.get(api as usize).copied().unwrap_or("Auto");
        crash_report::set_detail("Graphics API setting", setting);
        if let Ok(backend) = std::env::var("WGPU_BACKEND") {
            crash_report::set_detail("WGPU_BACKEND", backend);
        }
        Self(std::thread::spawn(move || {
            let chosen = backends_of(api);
            let first = create(&gpu_settings(chosen));
            let from_env = Backends::from_env().is_some();
            // Auto was tried already.
            if first.is_some() || (chosen.is_none() && !from_env) {
                return first;
            }
            let name = if from_env {
                format!(
                    "WGPU_BACKEND={}",
                    std::env::var("WGPU_BACKEND").unwrap_or_default()
                )
            } else {
                GRAPHICS_APIS[api as usize].to_owned()
            };
            eprintln!("GPU: {name} could not start; using Auto");
            create(&auto_settings())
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
                crash_report::set_detail(
                    "GPU",
                    format!(
                        "{} ({:?}, {:?}; driver {} {})",
                        info.name, info.backend, info.device_type, info.driver, info.driver_info
                    ),
                );
                RenderPlugin {
                    render_creation: RenderCreation::Manual(resources),
                    ..Default::default()
                }
            }
            _ => {
                crash_report::set_detail(
                    "GPU",
                    "made by Bevy on Auto (the early device did not start)",
                );
                RenderPlugin {
                    render_creation: RenderCreation::Automatic(Box::new(auto_settings())),
                    ..Default::default()
                }
            }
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

/// The wgpu backend of a `GRAPHICS_APIS` index (None: Auto).
fn backends_of(api: u8) -> Option<Backends> {
    match api {
        1 => Some(Backends::DX12),
        2 => Some(Backends::VULKAN),
        _ => None,
    }
}

/// The settings saved in the file the first part reads (as the title and
/// the rooms find it: beside the part's configuration, else in the data
/// folder; `KH2RW_SETTINGS_FILE` first): its Graphics API, window size and
/// Screen Mode. Unattended runs keep the defaults (None) unless that
/// variable names a file.
pub fn saved_settings(program: &str, args: &[PathBuf], unattended: bool) -> Option<Settings> {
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
    file.map(|f| Settings::load(&f))
}

/// The GPU allocator takes memory from the driver in blocks and keeps a block
/// while anything in it lives; the driver commits system memory for each
/// block. `MemoryUsage`'s blocks grow to 64 MiB, so after loads and area
/// changes a third of what was reserved held nothing (418 of 604 MiB in use
/// in Twilight Town). Blocks of 4 to 8 MiB (larger textures get their own)
/// reserve 430 to 475 MiB there; frame times did not change.
///
/// Blocks of 8 to 32 MiB since T1360, by the owner's choice of smoother
/// battles over memory: with 4 to 8 MiB a battle made and freed a host
/// block about 90 times, each free 1 to 3 ms on a quiet PC and up to 75 to
/// 166 ms with the CPU loaded. With the larger blocks, frames over 50 ms in
/// a loaded battle fell from 41 and 38 to 31 and 26; the GPU peak is 40 MiB
/// higher in a battle and up to 120 MiB in a room.
///
/// `chosen` limits the backends unless `WGPU_BACKEND` names them.
fn gpu_settings(chosen: Option<Backends>) -> WgpuSettings {
    const MIB: u64 = 1 << 20;
    let mut settings = WgpuSettings {
        memory_hints: MemoryHints::Manual {
            suballocated_device_memory_block_size: 8 * MIB..32 * MIB,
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

/// Auto whatever `WGPU_BACKEND` says: every backend built in, with the
/// DirectX 12 validation flag Bevy drops for a run limited to others.
fn auto_settings() -> WgpuSettings {
    let mut settings = gpu_settings(None);
    settings.backends = Some(Backends::all());
    settings
        .instance_flags
        .insert(InstanceFlags::VALIDATION_INDIRECT_CALL);
    settings
}

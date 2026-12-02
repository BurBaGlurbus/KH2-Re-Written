//! The GPU device and queue created on a thread of their own while the game
//! data decodes. Bevy otherwise creates them in `RenderPlugin`'s build, about
//! a second spent after the decode, before the first frame.
//!
//! Bevy's own settings (`WgpuSettings::default()`, which reads the `WGPU_*`
//! environment overrides), allocating for memory use rather than speed: this
//! game's GPU data is small and rarely changes. The adapter is requested
//! without the window's surface, which does not exist yet. If the thread
//! fails, `RenderPlugin` creates the device itself with the same settings.
use bevy::render::{
    RenderPlugin,
    renderer::initialize_renderer,
    settings::{MemoryHints, RenderCreation, RenderResources, WgpuSettings},
};
use std::thread::JoinHandle;

pub struct EarlyRenderer(JoinHandle<Option<RenderResources>>);

impl EarlyRenderer {
    pub fn start() -> Self {
        Self(std::thread::spawn(|| {
            let settings = gpu_settings();
            let backends = settings.backends?;
            Some(bevy::tasks::block_on(initialize_renderer(
                backends, None, &settings,
            )))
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
                RenderPlugin {
                    render_creation: RenderCreation::Manual(resources),
                    ..Default::default()
                }
            }
            _ => RenderPlugin {
                render_creation: RenderCreation::Automatic(Box::new(gpu_settings())),
                ..Default::default()
            },
        }
    }
}

/// The GPU allocator takes memory from the driver in blocks and keeps a block
/// while anything in it lives; the driver commits system memory for each
/// block. `MemoryUsage`'s blocks grow to 64 MiB, so after loads and area
/// changes a third of what was reserved held nothing (418 of 604 MiB in use
/// in Twilight Town). Blocks of 4 to 8 MiB (larger textures get their own)
/// reserve 430 to 475 MiB there; frame times did not change.
fn gpu_settings() -> WgpuSettings {
    const MIB: u64 = 1 << 20;
    WgpuSettings {
        memory_hints: MemoryHints::Manual {
            suballocated_device_memory_block_size: 4 * MIB..8 * MIB,
        },
        ..Default::default()
    }
}

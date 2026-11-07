//! `KH2RW_GPU_PASSES=1`: every 300 frames, the GPU time of each render pass
//! and the see-through pass's shader counts on stderr (Bevy's render
//! diagnostics, which add timestamp queries, so only on request). A
//! measuring aid for frame cost.
use bevy::diagnostic::DiagnosticsStore;
use bevy::prelude::*;

pub struct GpuPassesPlugin;

impl Plugin for GpuPassesPlugin {
    fn build(&self, app: &mut App) {
        if std::env::var_os("KH2RW_GPU_PASSES").is_none() {
            return;
        }
        app.add_plugins(bevy::render::diagnostic::RenderDiagnosticsPlugin)
            .add_systems(Last, report);
    }
}

fn report(store: Res<DiagnosticsStore>, mut frame: Local<u64>) {
    *frame += 1;
    if !frame.is_multiple_of(300) {
        return;
    }
    let mut rows: Vec<(String, f64)> = store
        .iter()
        .filter(|d| {
            let p = d.path().as_str();
            p.ends_with("elapsed_gpu") || p.ends_with("shader_invocations")
        })
        .filter_map(|d| Some((d.path().as_str().to_owned(), d.average()?)))
        .collect();
    rows.sort_by(|a, b| a.0.cmp(&b.0));
    eprintln!("GPU passes at frame {}:", *frame);
    for (path, value) in rows {
        eprintln!("  {value:.3} {path}");
    }
}
